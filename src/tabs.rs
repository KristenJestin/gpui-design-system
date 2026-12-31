//! `Tabs`: the row of names that switches a page between its sections, one of them chosen and
//! shown alone. Unlike [`Segmented`] (two to four short words that switch a mode), it takes as
//! many tabs as a page has sections, each with a count when it lists something. The chosen one is
//! marked by a bar under it that slides to the one clicked over [`PANEL`], widening or narrowing
//! to its words, while the inks fade along it; each tab fades its hover. A tab's count scales and
//! fades in when it appears and out when it goes (an empty count is no count), the tab widening and
//! narrowing with it, and its number fades in again when it changes.
//!
//! A tab may have an icon ([`Tabs::icon`]) and a cross that closes it ([`Tabs::closable`]). The
//! cross, the middle button and the Delete key ask [`Tabs::on_close`]: the application closes the
//! tab and says which one is chosen next. A tab that comes grows in, one that goes shrinks out
//! (over [`PANEL`]) and the marker slides with them. A name wider than 180 px is cut and said
//! whole in a tooltip. Tabs never shrink: without the room they scroll sideways, the chosen
//! one brought into sight.
//!
//! A tab with something not kept in it ([`Tabs::unkept`]) has a dot where its cross is: under the
//! pointer the dot fades into the cross, which can be pressed there also before it is seen. A tab
//! without a cross has the dot in its end padding. Either way the tab keeps its width. The words
//! given with it are the tab's description, and follow the name in the tooltip of a cut one.
//!
//! The tabs are one stop of the Tab key: the arrows choose the one before or after, round the
//! ends, Home and End the first and the last, Delete closes the chosen one, and the focus stays on
//! the tabs, on the one chosen next. A press leaves the focus where it was.
//!
//! [`Segmented`]: crate::Segmented

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AccessibleAction, AnyElement, App, ElementId, FocusHandle, Font, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Point, RenderOnce, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, TextRun, Window, canvas, div,
    point, px,
};

use crate::a11y::{Says as _, asked_where_placed};
use crate::button::Button;
use crate::color::mix;
use crate::cut::tipped_when_cut;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::listing::Listing;
use crate::look::{Radius, Shaped as _, Side, Surface, Which, look};
use crate::menu::{MENU_HINT, opens_menu};
use crate::motion::{Motion, PANEL, SWAP_FROM};
use crate::reveal::changed;
use crate::scroll_strip::keeps_wheel;
use crate::theme::palette;
use crate::tokens::Round;
use crate::typography::{FontRole, Type, control_font, drawn, mono_font};

/// What a counted tab remembers between frames: the count it last said (it keeps saying it while
/// it leaves) and how present it is, 0 to 1.
struct Counted {
    text: SharedString,
    presence: Motion,
}

type OnChoose = Box<dyn Fn(usize, &mut Window, &mut App) + 'static>;
type OnClose = Box<dyn Fn(usize, &mut Window, &mut App) + 'static>;
type OnMenu = Box<dyn Fn(usize, Point<Pixels>, &mut Window, &mut App) + 'static>;

/// The widest a tab's name is drawn: a longer one is cut and said whole in a tooltip.
const MAX_NAME: f32 = 180.;
/// A tab's icon and the space after it.
const ICON: f32 = 14.;
const ICON_GAP: f32 = 6.;
/// Between a tab's words and its cross, and between the cross and the tab's end.
const CLOSE_GAP: f32 = 4.;
/// The dot of a tab that is not kept: small enough for the end padding of a tab without a cross.
const DOT: f32 = 6.;

pub(crate) const TEXT: f32 = 12.5;
pub(crate) const COUNT: f32 = 11.;
/// Between a tab's name and its count, once the count has arrived.
const GAP: f32 = 6.;
const BAR: f32 = 2.;

#[derive(Clone)]
struct Tab {
    key: SharedString,
    label: SharedString,
    count: Option<SharedString>,
    icon: Option<Icon>,
    closable: bool,
    unkept: Option<SharedString>,
}

impl Tab {
    fn new(key: SharedString, label: SharedString, count: Option<SharedString>) -> Self {
        Self {
            key,
            label,
            count,
            icon: None,
            closable: false,
            unkept: None,
        }
    }
}

/// What the tabs remember between frames.
struct Kept {
    /// The tabs drawn, those that are leaving included.
    tabs: Listing<Tab>,
    /// How present each tab is, 0 to 1.
    presence: HashMap<String, Motion>,
    started: bool,
    chosen: Option<String>,
    /// The marker's way from where it was (`from`) to the chosen tab, 0 to 1.
    slide: Motion,
    from: (f32, f32),
    /// Where the marker was last drawn: its left and its width.
    at: (f32, f32),
    /// The chosen tab last brought into sight.
    revealed: Option<String>,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    label: SharedString,
    tabs: Vec<Tab>,
    chosen: usize,
    on_choose: Option<OnChoose>,
    on_close: Option<OnClose>,
    on_menu: Option<OnMenu>,
}

impl Tabs {
    /// `label` says what the tabs switch (their accessible name); each tab is `<id>-<key>`, its
    /// count `<id>-<key>-count`, its name when cut `<id>-<key>-name`, its icon `<id>-<key>-icon`,
    /// its cross `<id>-<key>-close`, its dot `<id>-<key>-dot`, the marker `<id>-marker`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, chosen: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tabs: Vec::new(),
            chosen,
            on_choose: None,
            on_close: None,
            on_menu: None,
        }
    }

    pub fn tab(mut self, key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        self.tabs.push(Tab::new(key.into(), label.into(), None));
        self
    }

    /// A tab whose section lists something: its count follows its name. An empty `count` is no
    /// count: it scales and fades out, and scales and fades in again with the next one.
    pub fn counted(
        mut self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        count: impl Into<SharedString>,
    ) -> Self {
        self.tabs
            .push(Tab::new(key.into(), label.into(), Some(count.into())));
        self
    }

    /// An icon before the name of the tab just added.
    pub fn icon(mut self, glyph: Icon) -> Self {
        if let Some(tab) = self.tabs.last_mut() {
            tab.icon = Some(glyph);
        }
        self
    }

    /// The tab just added has a cross, and closes by it, by the middle button and by Delete.
    pub fn closable(mut self) -> Self {
        if let Some(tab) = self.tabs.last_mut() {
            tab.closable = true;
        }
        self
    }

    /// Something in the tab just added is not kept, `words` saying what ("changes not kept"):
    /// a dot says it, where the cross of a closable tab is. `None` when all is kept.
    pub fn unkept(mut self, words: Option<SharedString>) -> Self {
        if let Some(tab) = self.tabs.last_mut() {
            tab.unkept = words;
        }
        self
    }

    /// Called with the index of a closable tab the person asked to close. The application removes
    /// it and says which one is chosen from then on.
    pub fn on_close(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    /// Called with the index of the tab whose menu is asked for, and where to open it (see
    /// [`Menu::open_at`]): at the pointer for a right click, under the tab for the Menu key and
    /// Shift+F10 on the chosen one. A tab that is not chosen stays so.
    ///
    /// [`Menu::open_at`]: crate::Menu::open_at
    pub fn on_menu(
        mut self,
        f: impl Fn(usize, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }

    /// Called with the index of the tab clicked or reached by a key, when it is not the chosen
    /// one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Box::new(f));
        self
    }
}

/// The width of `words` set in `face` at `size`.
fn width_of(words: &SharedString, face: Font, size: f32, window: &Window) -> f32 {
    let run = TextRun {
        len: words.len(),
        font: face,
        color: gpui_kit::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(words.clone(), px(size), &[run], None)
            .width,
    )
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let sizes = look().sizes;
        let height = f32::from(sizes.tab);
        let pad = f32::from(sizes.tab_padding);
        let cross = f32::from(sizes.icon_button);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let kept = window.use_keyed_state(part(&self.id, "kept"), cx, |_, cx| Kept {
            tabs: Listing::default(),
            presence: HashMap::new(),
            started: false,
            chosen: None,
            slide: Motion::settled(1.),
            from: (0., 0.),
            at: (0., 0.),
            revealed: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        });
        let given = self.tabs;
        // The key of the chosen one: an index past the end is the last one's.
        let chosen_key: Option<String> = given
            .get(self.chosen.min(given.len().saturating_sub(1)))
            .map(|tab| tab.key.to_string());
        let chosen = self.chosen.min(given.len().saturating_sub(1));
        // The tabs to draw, those that leave included, each with whether it leaves and how
        // present it is.
        let rows: Vec<(Tab, bool, f32)> = kept.update(cx, |kept, _| {
            kept.tabs.sync(
                given.into_iter().map(|tab| (tab.key.to_string(), tab)),
                now,
                reduce,
            );
            let started = std::mem::replace(&mut kept.started, true);
            let mut presence = std::mem::take(&mut kept.presence);
            kept.tabs
                .rows()
                .map(|row| {
                    let gone = row.placement.is_gone();
                    let target = if gone { 0. } else { 1. };
                    let mut motion = presence.remove(row.key).unwrap_or_else(|| {
                        let mut motion = Motion::settled(if started { 0. } else { 1. });
                        motion.animate(1., PANEL, now, reduce);
                        motion
                    });
                    if motion.target() != target {
                        motion.animate(target, PANEL, now, reduce);
                    }
                    kept.presence.insert(row.key.to_owned(), motion);
                    (row.value.clone(), gone, motion.value(now))
                })
                .collect()
        });
        let coming = kept
            .read(cx)
            .presence
            .values()
            .any(|motion| motion.is_running(now));
        // A counted tab's count: what it says, how present it is, how wide it is at full size and
        // how far its number has faded back in.
        let counts: Vec<Option<Count>> = rows
            .iter()
            .map(|(tab, ..)| {
                let given = tab.count.as_ref()?;
                let target = if given.is_empty() { 0. } else { 1. };
                let state = window.use_keyed_state(
                    part(&self.id, &format!("{}-count", tab.key)),
                    cx,
                    |_, _| Counted {
                        text: given.clone(),
                        presence: Motion::settled(target),
                    },
                );
                let (text, presence) = state.update(cx, |counted, _| {
                    if !given.is_empty() {
                        counted.text = given.clone();
                    }
                    if counted.presence.target() != target {
                        counted.presence.animate(target, PANEL, now, reduce);
                    }
                    (counted.text.clone(), counted.presence)
                });
                if presence.is_running(now) {
                    window.request_animation_frame();
                }
                let presence = presence.value(now);
                (presence > 0.).then(|| {
                    let id =
                        ElementId::Name(format!("{}-{}-count", id_text(&self.id), tab.key).into());
                    Count {
                        width: width_of(&text, mono_font(), drawn(FontRole::Mono, COUNT), window),
                        fade: changed(&id, &text, window, cx),
                        id,
                        text,
                        presence,
                    }
                })
            })
            .collect();
        // Each tab is as wide as its icon, its name, the part of its count that has arrived and its
        // cross: whole, then as much of that as it is present.
        let names: Vec<f32> = rows
            .iter()
            .map(|(tab, ..)| {
                let text = drawn(FontRole::Control, TEXT);
                width_of(&tab.label, control_font(), text, window)
            })
            .collect();
        let wholes: Vec<f32> = rows
            .iter()
            .zip(&counts)
            .zip(&names)
            .map(|(((tab, ..), count), name)| {
                let count = count
                    .as_ref()
                    .map_or(0., |count| (GAP + count.width) * count.presence);
                let glyph = tab.icon.map_or(0., |_| ICON + ICON_GAP);
                let end = if tab.closable {
                    CLOSE_GAP + cross + CLOSE_GAP
                } else {
                    pad
                };
                (pad + glyph + name.min(MAX_NAME) + count + end).ceil()
            })
            .collect();
        let widths: Vec<f32> = wholes
            .iter()
            .zip(&rows)
            .map(|(whole, (.., presence))| whole * presence)
            .collect();
        let lefts: Vec<f32> = widths
            .iter()
            .scan(0., |left, width| {
                let at = *left;
                *left += width;
                Some(at)
            })
            .collect();
        let total: f32 = widths.iter().sum();
        // The marker goes from where it was to the chosen tab, wherever that one is by now.
        let target = rows
            .iter()
            .position(|(tab, gone, _)| !gone && chosen_key.as_deref() == Some(&*tab.key))
            .map_or((0., 0.), |at| (lefts[at], widths[at]));
        let (mark, slide, scroll, focus) = kept.update(cx, |kept, _| {
            if kept.chosen != chosen_key {
                if kept.chosen.is_some() {
                    kept.from = kept.at;
                    kept.slide.play(0., 1., Duration::ZERO, PANEL, now, reduce);
                }
                kept.chosen = chosen_key.clone();
            }
            let part = kept.slide.value(now);
            let lerp = |a: f32, b: f32| a + (b - a) * part;
            kept.at = (lerp(kept.from.0, target.0), lerp(kept.from.1, target.1));
            if part >= 1. {
                kept.at = target;
            }
            (kept.at, kept.slide, kept.scroll.clone(), kept.focus.clone())
        });
        let moving = coming || slide.is_running(now);
        if moving {
            window.request_animation_frame();
        }
        let (mark_left, mark_width) = mark;
        // The chosen one is kept in sight while it moves; the person's own scroll is left alone
        // otherwise.
        let view = f32::from(scroll.bounds().size.width);
        let revealed = kept.read(cx).revealed.clone();
        if chosen_key.is_some() && view > 0. && (moving || revealed != chosen_key) {
            let scrolled = -f32::from(scroll.offset().x);
            let to = scrolled
                .min(mark_left)
                .max(mark_left + mark_width - view)
                .max(0.);
            scroll.set_offset(point(px(-to), scroll.offset().y));
            if !moving {
                kept.update(cx, |kept, _| kept.revealed = chosen_key.clone());
            }
        }
        // Without the room, a frame more brings the chosen one into sight, once it is measured.
        // With no width at all there is no sight to bring it into: no frame would end the wait.
        let measure = {
            let (kept, key, scroll) = (kept.clone(), chosen_key.clone(), scroll.clone());
            canvas(
                |_, _, _| (),
                move |bounds, (), window, cx| {
                    let cut = total > f32::from(bounds.size.width) + 0.5;
                    let seen = scroll.bounds().size.width > px(0.);
                    if cut && seen && key.is_some() && kept.read(cx).revealed != key {
                        window.request_animation_frame();
                    }
                },
            )
            .absolute()
            .size_full()
        };
        let on_choose: Option<Arc<OnChoose>> = self.on_choose.map(Arc::new);
        let on_close: Option<Arc<OnClose>> = self.on_close.map(Arc::new);
        let on_menu: Option<Arc<OnMenu>> = self.on_menu.map(Arc::new);
        // The bottom left of a tab in the window, wherever the row is scrolled to.
        let under = {
            let scroll = scroll.clone();
            move |left: f32| {
                let row = scroll.bounds();
                point(row.left() + scroll.offset().x + px(left), row.bottom())
            }
        };
        let live: Vec<bool> = rows
            .iter()
            .filter(|(_, gone, _)| !gone)
            .map(|(tab, ..)| tab.closable)
            .collect();
        let name = |key: &SharedString, tail: Option<&'static str>| {
            let base = format!("{}-{key}", id_text(&self.id));
            match tail {
                Some(tail) => ElementId::Name(format!("{base}-{tail}").into()),
                None => ElementId::Name(base.into()),
            }
        };
        let mut index = 0;
        let mut tabs: Vec<AnyElement> = Vec::new();
        for (row, ((tab, gone, presence), count)) in rows.iter().zip(counts).enumerate() {
            let gone = *gone;
            // Its index among those the application gave; a tab that leaves has none.
            let at = (!gone).then(|| {
                index += 1;
                index - 1
            });
            // How much of the tab the marker is under: the inks fade along its way.
            let over =
                (mark_left + mark_width).min(lefts[row] + widths[row]) - mark_left.max(lefts[row]);
            let near = (over / mark_width.max(widths[row]).max(1.)).clamp(0., 1.);
            let id = name(&tab.key, None);
            let glyph = tab.icon.map(|glyph| (name(&tab.key, Some("icon")), glyph));
            let cut = names[row] > MAX_NAME;
            // How far the dot is in: it fades when the tab starts or stops being kept, and a tab
            // that leaves keeps the one it had.
            let dot_id = name(&tab.key, Some("dot"));
            let dotted = fade(dot_id.clone(), tab.unkept.is_some(), PANEL, window, cx);
            let words = if cut {
                let words = div()
                    .id(name(&tab.key, Some("name")))
                    .flex_none()
                    .w(px(MAX_NAME))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(tab.label.clone());
                // Only its first line says whether the name is cut.
                let said = match &tab.unkept {
                    Some(more) => format!("{}\n{more}", tab.label).into(),
                    None => tab.label.clone(),
                };
                tipped_when_cut(words, said, window, cx)
            } else {
                tab.label.clone().into_any_element()
            };
            let count = count.map(|count| {
                // It grows from `SWAP_FROM` of its size, and takes its place and its gap as it
                // does. In a face with a pixel grid it keeps to its multiples.
                let scale = SWAP_FROM + (1. - SWAP_FROM) * count.presence;
                div()
                    .id(count.id)
                    .says(count.text.clone())
                    .flex_none()
                    .flex()
                    .justify_center()
                    .whitespace_nowrap()
                    .ml(px(GAP * count.presence))
                    .w(px(count.width * count.presence))
                    .opacity(count.presence * count.fade)
                    .mono(COUNT * scale)
                    .child(count.text)
                    .test_support()
                    .into_any_element()
            });
            let close = tab.closable.then(|| {
                match (at, &on_close) {
                    (Some(at), Some(on_close)) => {
                        let on_close = on_close.clone();
                        Button::icon(
                            name(&tab.key, Some("close")),
                            Icon::Close,
                            format!("Close {}", tab.label),
                        )
                        // The tabs are one stop of the Tab key, in a dialog too.
                        .no_stop()
                        .on_click(move |_, window, cx| {
                            // Not a click on the tab.
                            cx.stop_propagation();
                            on_close(at, window, cx);
                        })
                        .into_any_element()
                    }
                    // A tab that leaves says nothing and closes nothing.
                    _ => div()
                        .w(px(cross))
                        .flex()
                        .justify_center()
                        .child(icon(Icon::Close).text_color(p.mute))
                        .into_any_element(),
                }
            });
            let closable = tab.closable;
            let cross_id = name(&tab.key, Some("cross"));
            // The words go in after the fill, which the hover paints. They keep the tab's whole
            // width, which clips them while it grows or shrinks.
            let content = div()
                .flex_none()
                .w(px(wholes[row]))
                .h_full()
                .flex()
                .items_center()
                .pl(px(pad))
                .when(!tab.closable, |d| d.pr(px(pad)))
                .justify_center()
                .relative();
            let mut element = div()
                .id(id)
                .flex_none()
                .w(px(widths[row]))
                .h(px(height - BAR))
                .flex()
                .items_center()
                .whitespace_nowrap()
                .when(*presence < 1., |d| d.overflow_hidden().opacity(*presence))
                .ui_face()
                .control_face()
                .text_in(FontRole::Control, TEXT);
            if let Some(at) = at {
                element = element
                    .named(Role::Tab, tab.label.clone())
                    .aria_selected(at == chosen)
                    .when_some(tab.unkept.clone(), |d, words| d.aria_description(words));
                if let Some(on_close) = on_close.clone().filter(|_| tab.closable) {
                    element = element.on_aux_click(move |event, window, cx| {
                        if event.is_middle_click() {
                            cx.stop_propagation();
                            on_close(at, window, cx);
                        }
                    });
                }
                if let Some(on_menu) = on_menu.clone() {
                    let (asked, under, left) = (on_menu.clone(), under.clone(), lefts[row]);
                    element = asked_where_placed(
                        element,
                        window,
                        AccessibleAction::ShowContextMenu,
                        move |_, window, cx| asked(at, under(left), window, cx),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        move |event, window, cx| {
                            cx.stop_propagation();
                            // It leaves the focus where it was, as any press on the tabs.
                            window.prevent_default();
                            on_menu(at, event.position, window, cx);
                        },
                    );
                }
                element = match on_choose.clone().filter(|_| at != chosen) {
                    Some(on_choose) => element
                        .cursor_pointer()
                        .clicked(window, move |_, window, cx| on_choose(at, window, cx)),
                    None => element.idle(false),
                };
            }
            tabs.push(
                hoverable(element, move |d, hover| {
                    let ink = mix(mix(p.faint, p.text, hover), p.text, near);
                    // An svg takes no colour from what is around it: it is given the words' one.
                    let glyph = glyph.map(|(id, glyph)| {
                        crate::seen::note_colour(&id, ink);
                        div()
                            .id(id)
                            .flex_none()
                            .mr(px(ICON_GAP))
                            .child(icon(glyph).size(px(ICON)).text_color(ink))
                            .test_support()
                    });
                    // Under the pointer the dot of a closable tab gives its place to the cross,
                    // which is there to be pressed all along.
                    let shown = if closable {
                        dotted * (1. - hover)
                    } else {
                        dotted
                    };
                    let dot = (dotted > 0.).then(|| {
                        crate::seen::note_colour(&dot_id, ink);
                        // GPUI cannot scale an element: it grows inside a box of its full size.
                        let size = DOT * (SWAP_FROM + (1. - SWAP_FROM) * dotted);
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .w(px(DOT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(shown)
                            .child(
                                div()
                                    .id(dot_id.clone())
                                    .flex_none()
                                    .size(px(size))
                                    .surface(Surface::full().fill(ink))
                                    .test_support(),
                            )
                    });
                    crate::seen::note(&dot_id, shown);
                    let (close, dot) = match close {
                        Some(close) => {
                            crate::seen::note(&cross_id, 1. - shown);
                            let slot = div()
                                .flex_none()
                                .relative()
                                .ml(px(CLOSE_GAP))
                                .mr(px(CLOSE_GAP))
                                .child(div().opacity(1. - shown).child(close))
                                .children(dot.map(|dot| dot.left(px((cross - DOT) / 2.))));
                            (Some(slot), None)
                        }
                        None => (None, dot.map(|dot| dot.right(px((pad - DOT) / 2.)))),
                    };
                    d.surface(
                        Surface::new(Round::Small.or(px(6.)))
                            .at(Which::Top)
                            .fill(p.hover.opacity(hover * (1. - near))),
                    )
                    .text_color(ink)
                    .child(
                        content
                            .children(glyph)
                            .child(words)
                            .children(count)
                            .children(close)
                            .children(dot),
                    )
                })
                .into_any_element(),
            );
        }
        let focus = focus.tab_stop(on_choose.is_some() && !live.is_empty());
        let (ring, ring_ink) = focus_ring(&self.id, &focus, window, cx);
        let (watch, on_wheel) = keeps_wheel(&scroll, window.line_height());
        let mut list = div()
            .id(self.id.clone())
            .named(Role::TabList, self.label.clone())
            .relative()
            .w_full()
            .h(px(height))
            .flex()
            .items_start()
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .on_scroll(on_wheel)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when(on_menu.is_some(), |d| d.aria_description(MENU_HINT))
            .children(tabs)
            .child(
                div()
                    .id(part(&self.id, "marker"))
                    .absolute()
                    .bottom_0()
                    .left(px(mark_left))
                    .w(px(mark_width))
                    .h(px(BAR))
                    .surface(Surface::new(Radius::Px(px(2.))).at(Which::Top).fill(p.acc))
                    .test_support(),
            )
            .children(crate::follow::stop(focus.is_focused(window)));
        if ring > 0. {
            // Inside the tab, where the row's own edges do not cut it, moving with the marker.
            list = list.child(
                div()
                    .absolute()
                    .top(px(1.))
                    .left(px(mark_left + 1.))
                    .w(px((mark_width - 2.).max(0.)))
                    .h(px(height - BAR - 2.))
                    .surface(Surface::new(Round::Small.or(px(6.))).ring(ring_ink.opacity(ring))),
            );
        }
        if !live.is_empty() {
            let count = live.len();
            let chosen_left = rows
                .iter()
                .zip(&lefts)
                .filter(|((_, gone, _), _)| !gone)
                .nth(chosen)
                .map_or(0., |(_, left)| *left);
            list = list.on_key_down(move |event, window, cx| {
                if let Some(on_menu) = on_menu.as_ref().filter(|_| opens_menu(&event.keystroke)) {
                    cx.stop_propagation();
                    on_menu(chosen, under(chosen_left), window, cx);
                    return;
                }
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let to = match event.keystroke.key.as_str() {
                    "left" | "up" => (chosen + count - 1) % count,
                    "right" | "down" => (chosen + 1) % count,
                    "home" => 0,
                    "end" => count - 1,
                    "delete" => {
                        if let Some(on_close) = on_close.as_ref().filter(|_| live[chosen]) {
                            cx.stop_propagation();
                            on_close(chosen, window, cx);
                        }
                        return;
                    }
                    _ => return,
                };
                if let Some(on_choose) = &on_choose {
                    cx.stop_propagation();
                    if to != chosen {
                        on_choose(to, window, cx);
                    }
                }
            });
        }
        // The rule under the tabs is the wrapper's border.
        div()
            .relative()
            .w_full()
            .edge(Side::Bottom, p.line)
            .child(
                list.test_support()
                    // After `test_support`, which tells a test only of a focus given from there
                    // on.
                    .track_focus(&focus),
            )
            .child(measure)
            .child(watch)
    }
}

/// A counted tab's count as it is drawn in one frame.
struct Count {
    id: ElementId,
    text: SharedString,
    /// 0 to 1: how far it has scaled in.
    presence: f32,
    /// Its width at full size.
    width: f32,
    /// 1 at rest, lower while a changed number fades back in.
    fade: f32,
}

/// The text of a named id, for the ids of the parts.
fn id_text(id: &ElementId) -> String {
    match id {
        ElementId::Name(name) => name.to_string(),
        other => format!("{other:?}"),
    }
}
