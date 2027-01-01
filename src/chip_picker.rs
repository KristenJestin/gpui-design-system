//! `RemovableChip`, a tag that can be taken away, and `ChipPicker`, a multi-select whose value is
//! an ordered list of keys, shown as chips with a search field after them.
//!
//! A chip unfolds sideways and fades in when it is added (its height and the gap around it going
//! with it, so that the row grows and the chips after it slide) and folds away when it is
//! removed. Its fill fades over [`HOVER`] as the pointer enters it, and its remove button is the
//! kit's icon button, which says "Remove <label>" in its tooltip.
//!
//! The picker keeps nothing of its value: the application gives the keys that are chosen and is
//! told, through `on_change`, the list a click or a key asks for. Under the chips, a search field
//! (the caller's `InputState`, as [`SearchField`](crate::SearchField) takes it) opens a menu of
//! what is not chosen yet, filtered by what is typed ([`fuzzy`](crate::fuzzy)), best match first.
//! The menu opens when the field gets the caret or text, below the field or above it when the
//! window has no room, over the dialog it may be in, and stays open after an add so that several
//! can be added in a row.
//!
//! Keys, in the field: the arrows move the mark in the menu, Enter adds the marked item, Escape
//! closes the menu (and nothing around it), Backspace in an empty field removes the last chip.
//!
//! Its parts, for a test: the picker `<id>`, its label `<id>-label`, the count `<id>-count`, the
//! line that says nothing is chosen `<id>-none` (its words `<id>-none-text`), the chips
//! `<id>-chip-<key>` (each with `<id>-chip-<key>-remove`), the field `<id>-search`, the menu
//! `<id>-menu`, its items `<id>-item-<key>` and the line of an empty menu `<id>-empty`.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Context, ElementId, Entity, Focusable as _,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, RenderOnce,
    Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription,
    TestSupportExt, Window, canvas, div, px,
};

use crate::a11y::Says as _;
use crate::button::{Button, tipped};
use crate::color::mix;
use crate::cut::probed;
use crate::dropdown::{Align, Handler, MenuItem, Width, list_overlay};
use crate::fuzzy;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::listing::Listing;
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::motion::{ENTER, HOVER, Motion, PANEL};
use crate::picture::{Picture, side_in};
use crate::reveal::{Shown, drive, presence};
use crate::search_field::SearchField;
use crate::theme::palette;
use crate::tokens::{Round, apart};
use crate::typography::{FontRole, Type as _, room};

type OnRemove = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type OnChange = Rc<dyn Fn(Vec<SharedString>, &mut Window, &mut App) + 'static>;

/// The space after a chip and under it, which comes and goes with it.
const GAP: f32 = 6.;
/// The widest a chip grows: a longer label is cut with an ellipsis.
const CHIP_MAX: f32 = 240.;
/// The tallest the menu grows before it scrolls.
const MENU_MAX: f32 = 272.;

/// A tag that can be taken away: its label, an optional detail in the faint ink and a button that
/// removes it. It is the element `<id>`, labelled with its label and detail.
///
/// In a chip too narrow for both, the detail is cut first; a label too wide by itself is cut too.
/// While either is, the two are said whole in a tooltip, `<id>-words-tooltip`.
///
/// A chip first drawn unfolds and fades in over [`PANEL`](crate::motion::PANEL), as it folds away
/// and fades out when it is no longer [`present`](Self::present); the owner builds it on every
/// frame, also while it folds away. [`at_rest`](Self::at_rest) draws it whole from its first
/// frame, for the chips a screen opens with.
///
/// One of a list that is edited in place opens what it stands for ([`on_open`](Self::on_open)), and
/// the one being worked on has a stronger outline ([`under_way`](Self::under_way)).
#[derive(IntoElement)]
pub struct RemovableChip {
    id: ElementId,
    label: SharedString,
    detail: Option<SharedString>,
    picture: Option<Picture>,
    present: bool,
    rest: bool,
    under_way: Option<bool>,
    on_open: Option<OnRemove>,
    on_remove: Option<OnRemove>,
}

impl RemovableChip {
    /// The chip `id`, its remove button `<id>-remove`, whose tooltip says "Remove <label>".
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            picture: None,
            present: true,
            rest: false,
            under_way: None,
            on_open: None,
            on_remove: None,
        }
    }

    /// A second part in the faint ink: what the label stands for.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// A picture of the application's before the label, `<id>-leading`.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// Whether the chip is there: it folds away when this turns false and unfolds when it turns
    /// true again.
    pub fn present(mut self, present: bool) -> Self {
        self.present = present;
        self
    }

    /// Whole from its first frame, with no entrance.
    pub fn at_rest(mut self) -> Self {
        self.rest = true;
        self
    }

    /// Its words are a button, `<id>-open`, with a chevron: its click opens what the chip stands
    /// for. The words and the remove button are then each a stop of the Tab key, until the chip
    /// folds away.
    pub fn on_open(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Whether it is the one under way: an outline in the accent, twice as thick, fades in over
    /// [`PANEL`](crate::motion::PANEL) and moves nothing. Say it of every chip of the list.
    pub fn under_way(mut self, under_way: bool) -> Self {
        self.under_way = Some(under_way);
        self
    }

    /// Called when the remove button is clicked.
    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RemovableChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rest = self.rest;
        let state = window.use_keyed_state(part(&self.id, "presence"), cx, move |_, _| {
            Shown::new(Motion::settled(if rest { 1.0 } else { 0.0 }))
        });
        let at = drive(&state, self.present, window, cx);
        // Gone, and nothing of it left to draw.
        if !self.present && !at.running {
            return div().hidden().into_any_element();
        }
        let p = palette(cx);
        let look = look();
        // The button keeps its whole height inside the border.
        let height = room(
            room(look.sizes.icon_button, FontRole::Mono, 12.),
            FontRole::Ui,
            11.,
        ) + look.border * 2.;
        let accessible: SharedString = match &self.detail {
            Some(detail) => format!("{} {detail}", self.label).into(),
            None => self.label.clone(),
        };
        // The name says which chip it is: it keeps its width and the detail gives way, until the
        // name alone is too wide and is cut too.
        let name = div()
            .id(part(&self.id, "label"))
            .flex_none()
            .max_w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(self.label.clone());
        let (name, seen) = probed(name, self.label.clone(), window, cx);
        let mut cut = seen.cut;
        let detail = self.detail.map(|detail| {
            let element = div()
                .id(part(&self.id, "detail"))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_in(FontRole::Ui, 11.)
                .text_color(p.faint)
                .child(detail.clone());
            let (element, seen) = probed(element, detail, window, cx);
            cut |= seen.cut;
            element.test_support()
        });
        let side = side_in(f32::from(height));
        let leading = part(&self.id, "leading");
        let picture = self
            .picture
            .map(|picture| picture.seat(leading, side, window, cx));
        // One tooltip for both, over the words: a detail with no room left cannot be hovered.
        let words = div()
            .id(part(&self.id, "words"))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .children(picture)
            .child(name.test_support())
            .children(detail);
        let words = match cut {
            true => {
                tipped(words, accessible.clone(), f32::from(height), window, cx).into_any_element()
            }
            false => words.into_any_element(),
        };
        let opens = self.on_open.is_some();
        // One that leaves and is a stop of the Tab key is asked nothing more.
        let on_remove = self.on_remove.filter(|_| self.present || !opens);
        let remove = Button::icon(
            part(&self.id, "remove"),
            Icon::Close,
            format!("Remove {}", self.label),
        )
        .when(opens && self.present, Button::own_stop)
        .when_some(on_remove, |button, on_remove| {
            button.on_click(move |event, window, cx| on_remove(event, window, cx))
        });
        let words = match self.on_open {
            Some(on_open) => {
                let opener = Opener {
                    id: part(&self.id, "open"),
                    name: accessible.clone(),
                    words,
                    on_open: self.present.then_some(on_open),
                };
                div().min_w_0().flex_1().h_full().child(opener)
            }
            None => div().min_w_0().flex_1().child(words),
        };
        let mut content: Vec<AnyElement> = vec![
            words.into_any_element(),
            div().flex_none().child(remove).into_any_element(),
        ];
        let on = self.under_way.map_or(0.0, |on| {
            let id = part(&self.id, "under-way");
            let on = fade(id.clone(), on, PANEL, window, cx);
            crate::seen::note(&id, on);
            on
        });
        if on > 0.0 {
            // Two lines of the look's width over the chip's own, which keeps its size.
            let outline = |inset: Pixels, radius: Radius| {
                div()
                    .absolute()
                    .inset(inset)
                    .surface(Surface::new(radius).line(p.acc.opacity(on)))
                    .into_any_element()
            };
            content.push(outline(-look.border, Round::Control.or(px(7.))));
            content.push(outline(px(0.), Round::Control.or(px(7.)).grown(-1.)));
        }
        let body = div()
            .id(part(&self.id, "body"))
            .max_w(px(CHIP_MAX))
            .h(height)
            .when(!opens, |d| d.pl(look.sizes.chip_padding))
            .flex()
            .items_center()
            .gap(px(2.))
            .mono(12.);
        // The fill is one step away from the button's own hover, which it must not hide.
        let body = hoverable(body, move |d, t| {
            let ground = mix(p.field, p.card, t);
            let ground = if on > 0.0 {
                mix(ground, p.sel, on)
            } else {
                ground
            };
            d.surface(
                Surface::new(Round::Control.or(px(7.)))
                    .fill(ground)
                    .line(mix(p.line2, p.focus_line, t)),
            )
            .text_color(p.text)
            .children(content)
        });
        // The chip's own width, measured whole, is what it unfolds from and folds to.
        let measured = at.width.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, _, _| measured.set(bounds.size.width),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let whole = div()
            .relative()
            .flex_none()
            .child(body)
            .child(measure)
            .into_any_element();
        let outer = div()
            .id(self.id)
            .named(Role::ListItem, accessible)
            .when_some(self.under_way, |d, on| d.aria_selected(on))
            .flex()
            .flex_none();
        let t = at.t;
        if self.present && !at.running {
            return outer
                .mr(px(GAP))
                .mb(px(GAP))
                .child(whole)
                .test_support()
                .into_any_element();
        }
        // The gap around it unfolds with it: a row that was empty has no gap to jump to.
        outer
            .w(at.width.get() * t)
            .h(height * t)
            .mr(px(GAP * t))
            .mb(px(GAP * t))
            .overflow_hidden()
            .opacity(t)
            .child(whole)
            .test_support()
            .into_any_element()
    }
}

/// The words of a chip as the button that opens what it stands for; inert without `on_open`.
#[derive(IntoElement)]
struct Opener {
    id: ElementId,
    name: SharedString,
    words: AnyElement,
    on_open: Option<OnRemove>,
}

impl RenderOnce for Opener {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let focus = window
            .use_keyed_state(part(&self.id, "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(self.on_open.is_some());
        let (ring, ink) = focus_ring(&self.id, &focus, window, cx);
        let stop = crate::follow::stop(focus.is_focused(window));
        let hover_id = part(&self.id, "hover");
        let mut button = div()
            .id(self.id)
            .named(Role::Button, self.name)
            .relative()
            .min_w_0()
            .h_full()
            .pl(look().sizes.chip_padding)
            .pr(px(5.))
            .flex()
            .items_center()
            .gap(px(5.));
        button = match self.on_open {
            Some(on_open) => button
                .cursor_pointer()
                .clicked(window, move |event, window, cx| on_open(event, window, cx)),
            None => button.idle(false),
        };
        let words = self.words;
        hoverable(button, move |d, t| {
            crate::seen::note(&hover_id, t);
            d.surface(Surface::new(Round::Small.or(px(6.))).fill(p.hover.opacity(t)))
                .child(words)
                .child(
                    icon(Icon::Chevron)
                        .size(px(12.))
                        .text_color(mix(p.mute, p.text, t)),
                )
                .children((ring > 0.0).then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        .surface(Surface::new(Round::Small.or(px(6.))).ring(ink.opacity(ring)))
                }))
                .children(stop)
        })
        .track_focus(Some(focus))
    }
}

/// One thing the picker offers: its key (what the value holds), its label and an optional detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChipOption {
    key: SharedString,
    label: SharedString,
    detail: Option<SharedString>,
    picture: Option<Picture>,
}

impl ChipOption {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            detail: None,
            picture: None,
        }
    }

    /// A picture of the application's before the label, in the menu and on the chip. Where some of
    /// the menu's have one, the labels of the others start at the same place.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// A second, fainter line in the menu and a faint part on the chip.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// What a picker remembers between frames.
struct Picker {
    open: bool,
    /// The index, among what the menu lists, that the keys are on.
    marked: usize,
    fade: Motion,
    /// The field's width, which the menu takes.
    width: Rc<Cell<Pixels>>,
    scroll: ScrollHandle,
    /// The chips, so that one that left is still drawn while it folds away.
    chips: Listing<ChipOption>,
    /// The last count above zero, drawn while the count fades out.
    count: usize,
    /// Whether the caret was in the field in the last frame: it opens the menu as it arrives.
    focused: bool,
    _watch: Subscription,
}

impl Picker {
    fn new(input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            marked: 0,
            fade: Motion::settled(0.0),
            width: Rc::new(Cell::new(px(240.))),
            scroll: ScrollHandle::new(),
            chips: Listing::default().at_rest(),
            count: 0,
            focused: false,
            // Any change of the text opens the menu on its first item.
            _watch: cx.subscribe_in(input, window, |picker, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    picker.open = true;
                    picker.marked = 0;
                    cx.notify();
                }
            }),
        }
    }
}

#[derive(IntoElement)]
pub struct ChipPicker {
    id: ElementId,
    label: SharedString,
    input: Entity<InputState>,
    options: Vec<ChipOption>,
    chosen: Vec<SharedString>,
    placeholder: SharedString,
    on_change: Option<OnChange>,
}

impl ChipPicker {
    /// The picker `id`, labelled `label` above it. `input` is the field's text, made and styled
    /// with [`follow_theme`](crate::follow_theme) by the caller; `chosen` is the value, the keys
    /// of `options` in the order they were added.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        input: &Entity<InputState>,
        options: impl IntoIterator<Item = ChipOption>,
        chosen: impl IntoIterator<Item = SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            input: input.clone(),
            options: options.into_iter().collect(),
            chosen: chosen.into_iter().collect(),
            placeholder: "Add…".into(),
            on_change: None,
        }
    }

    /// What the field says it adds ("Add a need…").
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Called with the whole new list of keys when a chip is removed or an item is added.
    pub fn on_change(
        mut self,
        f: impl Fn(Vec<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ChipPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let state = window.use_keyed_state(part(&id, "state"), cx, |window, cx| {
            Picker::new(&self.input, window, cx)
        });
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let n = self.chosen.len();
        let chosen = self.chosen;
        let label_of = |key: &SharedString| {
            self.options
                .iter()
                .find(|option| &option.key == key)
                .cloned()
                .unwrap_or_else(|| ChipOption::new(key.clone(), key.clone()))
        };

        // The menu: what is not chosen, the best match first.
        let query = self.input.read(cx).value();
        let mut found: Vec<(u32, &ChipOption)> = self
            .options
            .iter()
            .filter(|option| !chosen.contains(&option.key))
            .filter_map(|option| {
                fuzzy::find(
                    &query,
                    &option.label,
                    option.detail.as_deref().unwrap_or_default(),
                )
                .map(|found| (found.score, option))
            })
            .collect();
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let found: Vec<&ChipOption> = found.into_iter().map(|(_, option)| option).collect();

        let focused = self.input.focus_handle(cx).contains_focused(window, cx);
        let (open, marked, motion, width, scroll, count, rows) = state.update(cx, |s, _| {
            if focused && !s.focused {
                s.open = true;
                s.marked = 0;
            }
            s.focused = focused;
            s.chips.sync(
                chosen.iter().map(|key| (key.to_string(), label_of(key))),
                now,
                reduce,
            );
            let (target, duration) = if s.open { (1.0, ENTER) } else { (0.0, HOVER) };
            if s.fade.target() != target {
                s.fade.animate(target, duration, now, reduce);
            }
            s.fade.settle(now);
            s.marked = s.marked.min(found.len().saturating_sub(1));
            if n > 0 {
                s.count = n;
            }
            let rows: Vec<_> = s
                .chips
                .rows()
                .map(|row| (row.key.to_owned(), row.value.clone(), row.placement))
                .collect();
            (
                s.open,
                s.marked,
                s.fade,
                s.width.clone(),
                s.scroll.clone(),
                s.count,
                rows,
            )
        });
        if motion.is_running(now) {
            window.request_animation_frame();
        }
        let t = motion.value(now);

        let set_open = {
            let state = state.clone();
            move |open: bool, cx: &mut App| {
                state.update(cx, |s, cx| {
                    if s.open != open {
                        s.open = open;
                        s.marked = 0;
                        cx.notify();
                    }
                });
            }
        };
        // Adds a key, empties the field for the next one and leaves the menu as it is.
        let add = {
            let (input, state, chosen, on_change) = (
                self.input.clone(),
                state.clone(),
                chosen.clone(),
                self.on_change.clone(),
            );
            Rc::new(
                move |key: SharedString, window: &mut Window, cx: &mut App| {
                    let mut next = chosen.clone();
                    if !next.contains(&key) {
                        next.push(key);
                    }
                    input.update(cx, |input, cx| input.clean(window, cx));
                    state.update(cx, |s, cx| {
                        s.marked = 0;
                        cx.notify();
                    });
                    if let Some(on_change) = &on_change {
                        on_change(next, window, cx);
                    }
                },
            )
        };
        let remove = {
            let (chosen, on_change) = (chosen.clone(), self.on_change.clone());
            Rc::new(
                move |key: &SharedString, window: &mut Window, cx: &mut App| {
                    let next: Vec<SharedString> =
                        chosen.iter().filter(|kept| *kept != key).cloned().collect();
                    if let Some(on_change) = &on_change {
                        on_change(next, window, cx);
                    }
                },
            )
        };

        // The label above, and the count after it once something is chosen.
        let shown = fade(part(&id, "count-shown"), n > 0, HOVER, window, cx);
        let count = (shown > 0.0).then(|| {
            div()
                .id(part(&id, "count"))
                .says(count.to_string())
                .opacity(shown)
                .mono(12.)
                .text_color(p.faint)
                .child(count.to_string())
                .test_support()
        });
        let header = div()
            .id(part(&id, "label"))
            .says(self.label.clone())
            .pb(px(8.))
            .flex()
            .items_baseline()
            .gap(px(8.))
            .text_lines(FontRole::Ui, 12.5, 18.)
            .medium()
            .text_color(p.text)
            .child(self.label.clone())
            .children(count)
            .test_support();

        // What is chosen, in the order it was added; "None" while nothing is.
        let none = presence(
            part(&id, "none"),
            n == 0,
            div()
                .id(part(&id, "none-text"))
                .says("None")
                .pb(px(8.))
                .text_in(FontRole::Ui, 12.5)
                .text_color(p.faint)
                .child("None")
                .test_support(),
        );
        let chips = rows.into_iter().map(|(key, option, placement)| {
            let remove = remove.clone();
            let kept = SharedString::from(key.clone());
            RemovableChip::new(part(&id, &format!("chip-{key}")), option.label)
                .present(!placement.is_gone())
                .when(placement.is_rest(), |chip| chip.at_rest())
                .when_some(option.detail, |chip, detail| chip.detail(detail))
                .when_some(option.picture, |chip, picture| chip.picture(picture))
                .on_remove(move |_, window, cx| remove(&kept, window, cx))
        });
        let chips = div()
            .id(part(&id, "chips"))
            .named(Role::List, self.label.clone())
            .flex()
            .flex_wrap()
            .items_start()
            .children(chips)
            .test_support();

        // The field, and the menu that hangs from it.
        let measured = width.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, _, _| measured.set(bounds.size.width),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let click_open = set_open.clone();
        let mut field = div()
            .relative()
            .w_full()
            .cursor_text()
            // A click on the field opens a menu that Escape closed, the caret being there already.
            .on_mouse_down(MouseButton::Left, move |_, _, cx| click_open(true, cx))
            .child(
                SearchField::new(part(&id, "search"), &self.input, self.label.clone())
                    .placeholder(self.placeholder),
            )
            .child(measure);
        if t > 0.0 || open {
            let focus = self.input.focus_handle(cx);
            let has_pictures = found.iter().any(|option| option.picture.is_some());
            let items: Vec<AnyElement> = if found.is_empty() {
                let words = if query.trim().is_empty() {
                    "Nothing left to add"
                } else {
                    "Nothing matches"
                };
                vec![
                    div()
                        .id(part(&id, "empty"))
                        .says(words)
                        .p(px(10.))
                        .text_in(FontRole::Ui, 12.5)
                        .text_color(p.faint)
                        .child(words)
                        .test_support()
                        .into_any_element(),
                ]
            } else {
                found
                    .iter()
                    .enumerate()
                    .map(|(at, option)| {
                        let (add, key, focus) = (add.clone(), option.key.clone(), focus.clone());
                        MenuItem::new(
                            part(&id, &format!("item-{}", option.key)),
                            option.label.clone(),
                        )
                        .when_some(option.detail.clone(), |item, detail| item.detail(detail))
                        .when_some(option.picture.clone(), |item, picture| {
                            item.picture(picture)
                        })
                        .when(has_pictures, MenuItem::picture_slot)
                        .marked(at == marked)
                        .on_click(move |window, cx| {
                            add(key.clone(), window, cx);
                            window.focus(&focus, cx);
                        })
                        .into_any_element()
                    })
                    .collect()
            };
            let list = div()
                .id(part(&id, "list"))
                .named(Role::Menu, self.label.clone())
                .max_h(px(MENU_MAX) + apart() * 8.)
                .gap(apart())
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .flex()
                .flex_col()
                .children(items)
                .into_any_element();
            let dismiss: Option<Handler> = open.then(|| {
                let close = set_open.clone();
                Rc::new(move |_: &mut Window, cx: &mut App| close(false, cx)) as Handler
            });
            field = field.child(list_overlay(
                &id,
                f32::from(look().sizes.field),
                Align::Start,
                Width::Fixed(width.get()),
                vec![list],
                None,
                dismiss,
                open,
                t,
                window,
                cx,
            ));
        }

        let found_keys: Vec<SharedString> = found.iter().map(|option| option.key.clone()).collect();
        let (input, key_state, last) = (self.input.clone(), state.clone(), chosen.last().cloned());
        let key_add = add.clone();
        let key_remove = remove.clone();
        let close = set_open.clone();
        div()
            .id(id.clone())
            .named(Role::Group, self.label.clone())
            .w_full()
            .flex()
            .flex_col()
            // The menu is closed before anything around the picker is asked: Escape is the menu's
            // while it is open, even with text in the field, which would clear it first.
            .capture_key_down({
                let close = set_open.clone();
                let state = state.clone();
                move |event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" && state.read(cx).open {
                        cx.stop_propagation();
                        close(false, cx);
                    }
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let (open, marked) = {
                    let s = key_state.read(cx);
                    (s.open, s.marked)
                };
                match event.keystroke.key.as_str() {
                    "down" | "up" if !open => {
                        cx.stop_propagation();
                        close(true, cx);
                    }
                    key @ ("down" | "up") => {
                        cx.stop_propagation();
                        let last_item = found_keys.len().saturating_sub(1);
                        key_state.update(cx, |s, cx| {
                            s.marked = if key == "down" {
                                (marked + 1).min(last_item)
                            } else {
                                marked.saturating_sub(1)
                            };
                            s.scroll.scroll_to_item(s.marked);
                            cx.notify();
                        });
                    }
                    "enter" => {
                        if !open {
                            cx.stop_propagation();
                            close(true, cx);
                        } else if let Some(key) = found_keys.get(marked) {
                            cx.stop_propagation();
                            key_add(key.clone(), window, cx);
                        }
                    }
                    "backspace" if input.read(cx).value().is_empty() => {
                        if let Some(last) = &last {
                            cx.stop_propagation();
                            key_remove(last, window, cx);
                        }
                    }
                    "tab" => close(false, cx),
                    _ => {}
                }
            })
            .child(header)
            .child(none)
            .child(chips)
            .child(field)
            .test_support()
    }
}
