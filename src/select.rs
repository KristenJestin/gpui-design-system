//! `Select`: one option among a list that may grow, more than four, or with long labels (a
//! tracker, a forge, a setup step's kind or place). A 34 px field showing the chosen option; a
//! click opens its list, which fades in while rising, each option with its title and one line,
//! the chosen one with a check that fades along it. Picking one closes the list; so do Escape and
//! a click outside it.
//!
//! Given a focus ([`Select::track_focus`]), the closed select is a stop of the Tab key with the
//! kit's ring, Enter, Space, Down and Up open it, and closing its list leaves it the keyboard. A
//! key of the application's opens it through a [`SelectOpener`] ([`Select::opened_by`]); closed,
//! the keyboard is then back where it was before. Tab in an open list closes it and goes on from
//! the select.
//!
//! A long list stops at about eight rows, and short of the window's edge, and scrolls inside
//! ([`ScrollArea`], `<id>-list`): it opens scrolled to the chosen option. The arrows move the
//! active option, whose fill moves over [`HOVER`], and keep it in view; Enter picks it. A closed
//! select with the focus opens on an arrow, Enter or Space.
//!
//! A list too long to look through is searched ([`Select::searchable`]): the kit's
//! [`SearchField`] stands above the options, `<id>-search`, and has the caret as the list opens.
//! What is typed is looked for in the options' titles and in their groups' names; what does not
//! match folds away over [`PANEL`], its group's name too once none of the group is left, and
//! unfolds as it comes back. The first match is the active one, the arrows go from match to
//! match, and `<id>-no-match` says when there is none. The list keeps the height it opened with, so
//! that it stays where it is. Escape clears the text, then closes the list.
//!
//! A searched list may also add what is typed ([`Select::on_add`]): while no option has exactly
//! that name, case and accents aside, a last line, `<id>-add`, says `Add “…”`. A click on it, or
//! Enter once the arrows are on it (they are when nothing else matches), tells the application the
//! text, trimmed. It may refuse with a sentence, which unfolds under the line, `<id>-add-refused`,
//! until the text changes.
//!
//! Several things chosen at once may not agree ([`Select::mixed`]): the field says the
//! application's word for it, no option is checked and picking any one reports it.
//!
//! A compact select ([`Select::compact`]) is a pill 24 px high that shows the value alone, as a
//! row of a list holds it: its fill and ink follow the option chosen, each option giving its
//! [`Tone`], and move to the next one's over [`PANEL`] when the choice changes. Its list is the
//! same, as wide as its longest option's words, whose sentences it shows.
//!
//! Several options, or all of them ([`Select::several`]): the list stays open while one ticks, its
//! first line, `<id>-all`, meaning all. Enter, Space and a click tick the active option.
//!
//! The fields a chosen option needs are the form's: drawn under the select with
//! [`presence`](crate::presence), they unfold when the option is chosen and fold away when another
//! is.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle,
    Focusable as _, Hsla, InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, WeakEntity, Window, actions, canvas, div, point, px,
};

use crate::a11y::Says as _;
use crate::button::FOCUS_GAP;
use crate::color::mix;
use crate::colour_picker::well;
use crate::dropdown::{Align, Handler, ListAnchor, Width, list_overlay, list_overlay_under};
use crate::field::follow_theme;
use crate::fuzzy;
use crate::icons::{Icon, icon};
use crate::interact::{fade, focus_ring, hoverable, selectable};
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::motion::{ENTER, HOVER, Motion, PANEL};
use crate::picture::{PICTURE, Picture, place, side_in};
use crate::reveal::{changed, growing, presence, presence_of};
use crate::scroll_area::ScrollArea;
use crate::search_field::SearchField;
use crate::theme::{Palette, palette};
use crate::tokens::{Round, apart, hover_over, icon_side, lasting, paint, tokens};
use crate::typography::{FontRole, Type as _, drawn_line, lowered, room};

/// The least width of the list of a compact select, whose pill may be narrower than its words.
const COMPACT_LIST: f32 = 220.;
/// What the list's own padding and border add to its options, side to side.
const LIST_SIDES: f32 = 10.;
/// The tallest a list grows before it scrolls: eight options of one line.
const LIST_MAX: f32 = 8. * 30.;
/// What the list's frame takes beside its options (its padding, its gaps to the field, its border)
/// and the margin it keeps from the window's edge.
const LIST_FRAME: f32 = 24.;
/// The space between the search field of a list and its options.
const SEARCH_GAP: f32 = 4.;
/// The round mark of an option that has a colour.
const SWATCH: f32 = 12.;
/// No option is the active one: a mixed choice, before an arrow is pressed.
const NONE: usize = usize::MAX;
/// The key context of a select whose list is open: Tab there is the select's before it moves on.
const OPEN_CONTEXT: &str = "KitSelectOpen";

actions!(kit_select, [Leave]);

/// Binds the keys of an open list. The kit's `init` calls it.
pub(crate) fn install(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Leave, Some(OPEN_CONTEXT)),
        KeyBinding::new("shift-tab", Leave, Some(OPEN_CONTEXT)),
    ]);
}

/// Opens a [`Select`] from a key or an action of the application's. The screen keeps one, gives
/// it to the select ([`Select::opened_by`]) and calls [`open`](Self::open). It is one value for
/// one select.
#[derive(Clone, Default)]
pub struct SelectOpener(Rc<RefCell<Option<WeakEntity<Open>>>>);

impl SelectOpener {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the select's list, the keyboard in it (in its search field when it has one). Closed,
    /// the keyboard is back where it is now. Nothing happens while the select is disabled, not
    /// drawn, behind a dialog or open already.
    pub fn open(&self, window: &mut Window, cx: &mut App) {
        let state = self.0.borrow().as_ref().and_then(WeakEntity::upgrade);
        if let Some(state) = state {
            state.update(cx, |s, cx| s.open_for_application(window, cx));
        }
    }
}

/// How the pill of a compact select is drawn for the option chosen: a fill, an ink and a border,
/// all read from the palette of now so that they follow the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Tone {
    /// The field's own look: the value says nothing more than itself.
    Outline,
    /// A quiet fill: a value that is the rule.
    Quiet,
    /// What is on, allowed, done.
    Ok,
    /// The strongest fill, the accent: the value that asks for attention.
    Strong,
    /// What waits for the user.
    Wait,
    /// What is refused or failed.
    Fail,
}

impl Tone {
    pub fn fill(self, p: &Palette) -> Hsla {
        match self {
            Self::Outline => p.field,
            Self::Quiet => p.card2,
            Self::Ok => p.ok_bg,
            Self::Strong => p.acc,
            Self::Wait => p.wait_bg,
            Self::Fail => p.fail_bg,
        }
    }

    pub fn ink(self, p: &Palette) -> Hsla {
        match self {
            Self::Outline => p.mute,
            Self::Quiet => p.text,
            Self::Ok => p.ok,
            Self::Strong => p.on_acc,
            Self::Wait => p.wait_ink(),
            Self::Fail => p.fail,
        }
    }

    fn line(self, p: &Palette) -> Hsla {
        match self {
            Self::Outline => p.field_line,
            other => other.fill(p),
        }
    }
}

/// The three colours of a pill. Not [`tint`](crate::tint): that one fades whenever its target
/// colour changes, a theme's cross-fade included, which would lag a frame behind the window's own.
/// A pill fades only when its tone changes, so it is keyed on the [`Tone`] and mixes the palette
/// of now.
#[derive(Clone, Copy)]
struct Shades {
    fill: Hsla,
    ink: Hsla,
    line: Hsla,
}

impl Shades {
    fn of(tone: Tone, p: &Palette) -> Self {
        Self {
            fill: tone.fill(p),
            ink: tone.ink(p),
            line: tone.line(p),
        }
    }

    fn toward(self, to: Self, t: f32) -> Self {
        // At rest the colours are exactly the tone's, not a mix that rounds a hair away from it.
        if t >= 1.0 {
            return to;
        }
        Self {
            fill: mix(self.fill, to.fill, t),
            ink: mix(self.ink, to.ink, t),
            line: mix(self.line, to.line, t),
        }
    }
}

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;
type OnTick = Rc<dyn Fn(Vec<usize>, &mut Window, &mut App) + 'static>;
type OnAdd = Rc<dyn Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static>;

/// One option: what it is called and, when its name does not say it, one line.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption {
    key: SharedString,
    pub(crate) title: SharedString,
    leading: Option<Icon>,
    tint: Option<Hsla>,
    swatch: Option<Hsla>,
    picture: Option<Picture>,
    pub(crate) line: Option<SharedString>,
    group: Option<SharedString>,
    tone: Option<Tone>,
}

impl SelectOption {
    /// The option `<select id>-<key>`.
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            leading: None,
            tint: None,
            swatch: None,
            picture: None,
            line: None,
            group: None,
            tone: None,
        }
    }

    /// An icon before the title, in the list and on the field when this option is chosen: it is
    /// `<select id>-<key>-leading` in the list and `<select id>-leading` on the field, to the tests.
    pub fn leading(mut self, glyph: Icon) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// The leading icon in `tint` instead of the faint ink (a machine's colour).
    pub fn tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }

    /// A round mark filled with `colour` before the title, in place of an icon, for an option that is
    /// a colour or stands for one. A thin line around it keeps a colour near the background's in
    /// sight. It has the ids of [`leading`](Self::leading).
    pub fn swatch(mut self, colour: Hsla) -> Self {
        self.swatch = Some(colour);
        self
    }

    /// A picture of the application's before the title, in place of an icon: the same in the list and
    /// on the field. It has the ids of [`leading`](Self::leading).
    ///
    /// In a list where some options have a picture, a mark or an icon, the titles of the others
    /// line up with theirs.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        self.line = Some(line.into());
        self
    }

    /// How a compact select's pill is drawn while this option is chosen ([`Tone::Outline`] when
    /// it gives none).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn key(&self) -> SharedString {
        self.key.clone()
    }

    /// The group it belongs to: the list says the group's name, `<select id>-group-<n>`, above
    /// the first option of each group.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// What is before the title: the picture, `side` px, else the round mark, else the icon.
    pub(crate) fn before(
        &self,
        id: ElementId,
        side: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let p = &palette(cx);
        if let Some(picture) = &self.picture {
            return Some(picture.seat(id, side, window, cx));
        }
        if let Some(colour) = self.swatch {
            let mark = well(id, px(SWATCH), Radius::Px(px(SWATCH / 2.)), colour, 1., p);
            return Some(mark.into_any_element());
        }
        self.leading.map(|glyph| {
            let ink = self.tint.unwrap_or(p.faint);
            crate::seen::note_colour(&id, ink);
            icon(glyph)
                .size(px(14. * glyph.scale()))
                .text_color(ink)
                .into_any_element()
        })
    }

    /// The side of what is before the title.
    fn side(&self) -> Pixels {
        match (&self.picture, self.swatch, self.leading) {
            (Some(_), ..) => PICTURE,
            (None, Some(_), _) => px(SWATCH),
            (None, None, Some(glyph)) => px(14. * glyph.scale()),
            (None, None, None) => px(0.),
        }
    }
}

/// The side of the place every option of a list keeps before its title, so that the titles start at
/// the same place: none when no option has anything there.
pub(crate) fn place_of(options: &[SelectOption]) -> Pixels {
    options
        .iter()
        .map(SelectOption::side)
        .fold(px(0.), |most, side| most.max(side))
}

/// What a select remembers between frames: whether its list is open, its fade, where the field
/// is, the option the arrows are on and how far the list is scrolled.
struct Open {
    open: bool,
    fade: Motion,
    field: Rc<Cell<Bounds<Pixels>>>,
    focus: FocusHandle,
    active: usize,
    /// The option active as the list opens.
    start: usize,
    disabled: bool,
    /// The application opened the list: what had the keyboard then, if anything did.
    before: Option<Option<FocusHandle>>,
    scroll: ScrollHandle,
    /// The list has just opened and is to be scrolled to the chosen option.
    reveal: bool,
    /// The text of a searchable list, what it said in the last frame, and the tallest the options
    /// have been since the list opened.
    search: Option<Entity<InputState>>,
    query: SharedString,
    tall: Pixels,
    /// The last text offered to be added, which its line says while it folds away.
    adding: SharedString,
    /// Why the application refused it, and when.
    refused: Option<(SharedString, Instant)>,
    /// A compact select's pill: where its colours came from, the tone they go to and how far.
    from: Shades,
    to: Tone,
    tone: Motion,
}

impl Open {
    /// Whether the caret is in the list's search field.
    fn searching(&self, window: &Window, cx: &App) -> bool {
        self.search
            .as_ref()
            .is_some_and(|input| input.focus_handle(cx).is_focused(window))
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.open = true;
        self.active = self.start;
        self.refused = None;
        // A new scroll: the last one measured the list where the field was then, and would scroll
        // it from there.
        self.scroll = ScrollHandle::new();
        self.reveal = true;
        self.tall = px(0.);
        self.query = SharedString::default();
        match self.search.clone() {
            Some(input) => {
                input.update(cx, |input, cx| input.clean(window, cx));
                window.focus(&input.focus_handle(cx), cx);
            }
            None => window.focus(&self.focus, cx),
        }
    }

    fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.open = false;
        let searching = self.searching(window, cx);
        let before = self.before.take();
        // What took the keyboard meanwhile keeps it.
        if !searching && !self.focus.is_focused(window) {
            return;
        }
        match before {
            Some(Some(before)) => window.focus(&before, cx),
            Some(None) => window.blur(cx),
            // The search field goes with the list: the arrows open it again.
            None if searching => window.focus(&self.focus, cx),
            None => {}
        }
    }

    fn open_for_application(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let behind = crate::held::top(window, cx)
            .is_some_and(|dialog| !dialog.contains(&self.focus, window));
        if self.disabled || self.open || behind {
            return;
        }
        self.before = Some(window.focused(cx));
        self.show(window, cx);
    }
}

#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    options: Vec<SelectOption>,
    chosen: usize,
    fit: bool,
    compact: bool,
    width: Option<Pixels>,
    disabled: bool,
    searchable: Option<SharedString>,
    on_choose: Option<OnChoose>,
    mixed: Option<SharedString>,
    on_add: Option<OnAdd>,
    /// The options ticked, for a select of several: their indexes in what the application gave.
    several: Option<Vec<usize>>,
    on_tick: Option<OnTick>,
    adding: bool,
    focus: Option<FocusHandle>,
    opener: Option<SelectOpener>,
    under: Option<ListAnchor>,
}

impl Select {
    /// The field `id`, its list `<id>-menu`, each option `<id>-<key>`; `chosen` is an index of
    /// `options`.
    pub fn new(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = SelectOption>,
        chosen: usize,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().collect(),
            chosen,
            fit: false,
            compact: false,
            width: None,
            disabled: false,
            searchable: None,
            on_choose: None,
            mixed: None,
            on_add: None,
            several: None,
            on_tick: None,
            adding: false,
            focus: None,
            opener: None,
            under: None,
        }
    }

    /// Several of `options`, those at the indexes `chosen`, or all of them, which `all` says ("Every
    /// album") when none is: the field says the first two and how many more, on as many lines as
    /// they need. The list stays open while one ticks; its first line is `all`, which unticks the
    /// others. [`on_change`](Self::on_change) is told the options ticked. Each option is
    /// `<id>-option-<key>`.
    pub fn several(
        id: impl Into<ElementId>,
        all: impl Into<SharedString>,
        options: impl IntoIterator<Item = SelectOption>,
        chosen: impl IntoIterator<Item = usize>,
    ) -> Self {
        let all = SelectOption::new("all", all);
        let mut select = Self::new(id, [all].into_iter().chain(options), 0);
        // One the list no longer has is neither shown nor given back.
        let there = 0..select.options.len() - 1;
        select.several = Some(chosen.into_iter().filter(|at| there.contains(at)).collect());
        select
    }

    /// Called with the indexes of the options ticked in a select of [`several`](Self::several), in
    /// the order they were; none of them means all.
    pub fn on_change(mut self, f: impl Fn(Vec<usize>, &mut Window, &mut App) + 'static) -> Self {
        self.on_tick = Some(Rc::new(f));
        self
    }

    /// What adds one of `options` to a list: a quiet button with a "+" that says `label`, and opens
    /// the same list. None is the chosen one.
    pub(crate) fn adding(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = SelectOption>,
    ) -> Self {
        let mut select = Self::new(id, options, 0).mixed(label);
        select.adding = true;
        select
    }

    /// A pill 24 px high instead of a field 34 px high, for a select inside a row: its width is
    /// its words', or the `width` given, and its list is as wide as its options need. Its fill and
    /// ink follow the chosen option's [`Tone`].
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// As wide as its words (at least 220 px) instead of its column's width.
    pub fn fit(mut self) -> Self {
        self.fit = true;
        self
    }

    /// Exactly `width` wide, its list too: a narrow select beside another.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Faded, and a click does nothing: turning it on fades it over [`HOVER`] and a list that was
    /// open closes, and it takes no focus. A test reads how far it is enabled with
    /// [`seen`](crate::seen) under `<id>-root`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A search field above the options, for a list too long to look through; `label` says what it
    /// searches ("Search countries").
    pub fn searchable(mut self, label: impl Into<SharedString>) -> Self {
        self.searchable = Some(label.into());
        self
    }

    /// A [`searchable`](Self::searchable) list also adds what is typed when no option has that
    /// name: `add` is told the text, trimmed. `Ok` closes the list; `Err` is a sentence shown
    /// there, the list staying open.
    pub fn on_add(
        mut self,
        add: impl Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        self.on_add = Some(Rc::new(add));
        self
    }

    /// Several things are chosen and do not agree: the field says `word`, the chosen index is not
    /// read, no option is checked, and picking any one calls [`on_choose`](Self::on_choose).
    pub fn mixed(mut self, word: impl Into<SharedString>) -> Self {
        self.mixed = Some(word.into());
        self
    }

    /// The select is what `focus` is on: closed, it is a stop of the Tab key, Enter, Space, Down
    /// and Up open it, and closing its list leaves it the keyboard. While the keyboard is on it, a
    /// ring stands around it, fading over [`HOVER`]. A disabled one is no stop.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// `opener` opens this select from a key or an action of the application's.
    pub fn opened_by(mut self, opener: &SelectOpener) -> Self {
        self.opener = Some(opener.clone());
        self
    }

    /// The list opens under `anchor`'s element, and the select draws no field of its own (see
    /// [`ListAnchor`]); `None` leaves it as it is.
    pub fn under(mut self, anchor: Option<&ListAnchor>) -> Self {
        self.under = anchor.cloned();
        self
    }

    /// Called with the index of the option picked, when it is not the chosen one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }
}

/// What a select of several says: the names ticked, two at most and how many more, or `all`.
fn several_said(options: &[SelectOption], chosen: &[usize]) -> SharedString {
    // The first option is all of them.
    let names: Vec<&str> = chosen
        .iter()
        .filter_map(|at| options.get(at + 1))
        .map(|option| option.title.as_ref())
        .collect();
    match names.as_slice() {
        [] => options[0].title.clone(),
        [first, second, more @ ..] if !more.is_empty() => {
            format!("{first}, {second} +{}", more.len()).into()
        }
        names => names.join(", ").into(),
    }
}

/// `chosen` once the line `index` of the list is ticked or unticked, the first one being all.
fn ticked(chosen: &[usize], index: usize) -> Vec<usize> {
    let Some(at) = index.checked_sub(1) else {
        return Vec::new();
    };
    let mut next = chosen.to_vec();
    match next.iter().position(|known| *known == at) {
        Some(known) => _ = next.remove(known),
        None => next.push(at),
    }
    next
}

fn part(id: &ElementId, name: &str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.to_owned().into()),
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        // The option checked: none when the choice is mixed.
        let checked = self.mixed.is_none().then_some(self.chosen);
        let want = checked
            .and_then(|chosen| self.options.get(chosen))
            .and_then(|option| option.tone)
            .unwrap_or(Tone::Outline);
        let searchable = self.searchable.is_some();
        let state = window.use_keyed_state(part(&self.id, "open"), cx, |window, cx| Open {
            open: false,
            fade: Motion::settled(0.0),
            field: Rc::new(Cell::new(Bounds::default())),
            focus: cx.focus_handle(),
            active: 0,
            start: 0,
            disabled: false,
            before: None,
            scroll: ScrollHandle::new(),
            reveal: false,
            search: searchable.then(|| {
                cx.new(|cx| {
                    let mut input = InputState::new(window, cx);
                    follow_theme(&mut input, cx);
                    input
                })
            }),
            query: SharedString::default(),
            tall: px(0.),
            adding: SharedString::default(),
            refused: None,
            from: Shades::of(want, &p),
            to: want,
            tone: Motion::settled(1.0),
        });
        if let Some(opener) = &self.opener {
            *opener.0.borrow_mut() = Some(state.downgrade());
        }
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        // Enabled or not is a state: it fades over HOVER instead of switching.
        let enabled = fade(part(&self.id, "enabled"), !self.disabled, HOVER, window, cx);
        // The list's rows: a group's name is one too, above its first option.
        let rows: Vec<usize> = self
            .options
            .iter()
            .enumerate()
            .scan(0, |headers, (index, option)| {
                if option.group.is_some()
                    && (index == 0 || self.options[index - 1].group != option.group)
                {
                    *headers += 1;
                }
                Some(index + *headers)
            })
            .collect();
        let search = state.read(cx).search.clone();
        let query = search
            .as_ref()
            .map(|input| input.read(cx).value())
            .unwrap_or_default();
        let matches: Vec<bool> = self
            .options
            .iter()
            .map(|option| {
                let group = option.group.as_deref().unwrap_or_default();
                search.is_none() || fuzzy::find(&query, &option.title, group).is_some()
            })
            .collect();
        // What is typed, when it can be added: no option has that very name.
        let typed: SharedString = query.trim().to_owned().into();
        let addable = search.is_some() && self.on_add.is_some();
        let adds = addable
            && !typed.is_empty()
            && !self
                .options
                .iter()
                .any(|option| fuzzy::same_name(&option.title, &typed));
        // The line to add is the last one the keys go to, and the last row of the list, after the
        // one that says nothing matches.
        let mut found = matches.clone();
        let mut rows = rows;
        if addable {
            found.push(adds);
            rows.push(rows.last().map_or(1, |row| row + 2));
        }
        let start = match &self.several {
            Some(chosen) => chosen.first().map_or(0, |at| at + 1),
            None if self.mixed.is_some() => NONE,
            None => self.chosen,
        };
        // Ticks the line at an index, or unticks it: nothing closes.
        let tick = self.several.clone().map(|chosen| {
            let on_tick = self.on_tick.clone();
            Rc::new(move |index: usize, window: &mut Window, cx: &mut App| {
                let next = ticked(&chosen, index);
                if let Some(on_tick) = on_tick.as_ref().filter(|_| next != chosen) {
                    on_tick(next, window, cx);
                }
            })
        });
        let (open, motion, field_bounds, focus, marked, scroll, tall, pill) =
            state.update(cx, |s, cx| {
                s.start = start;
                s.disabled = self.disabled;
                if let Some(focus) = &self.focus {
                    // What is not drawn is no stop of the Tab key.
                    s.focus = focus
                        .clone()
                        .tab_stop(!self.disabled && self.under.is_none());
                }
                if self.disabled {
                    s.open = false;
                    // A disabled select takes no focus, and one that had it gives it up.
                    if s.focus.is_focused(window) || s.searching(window, cx) {
                        match s.before.take().flatten() {
                            Some(before) => window.focus(&before, cx),
                            None => window.blur(cx),
                        }
                    }
                }
                // Another text: the list starts again from its first match.
                if s.query != query {
                    s.query = query.clone();
                    s.active = found.iter().position(|found| *found).unwrap_or(0);
                    s.refused = None;
                    s.scroll.set_offset(point(px(0.), px(0.)));
                }
                s.tall = s.tall.max(s.scroll.bounds().size.height);
                let (target, duration) = if s.open { (1.0, ENTER) } else { (0.0, HOVER) };
                if s.fade.target() != target {
                    s.fade.animate(target, duration, now, reduce);
                }
                s.fade.settle(now);
                // A list laid out for the first time has no scroll yet, and GPUI drops the request
                // then: it is asked again until the list has been laid out once.
                // A list with no option has no height to wait for.
                if s.open
                    && s.reveal
                    && let Some(&row) = rows.get(s.active)
                {
                    s.scroll.scroll_to_item(row);
                    s.reveal = s.scroll.bounds().size.height == px(0.);
                    if s.reveal {
                        window.request_animation_frame();
                    }
                }
                if adds {
                    s.adding = typed.clone();
                }
                // The sentence unfolds under the last line: the list follows it down.
                if let Some((_, since)) = &s.refused
                    && s.open
                    && now.saturating_duration_since(*since) < lasting(PANEL) * 2
                {
                    if let Some(&row) = rows.last() {
                        s.scroll.scroll_to_item(row);
                    }
                    window.request_animation_frame();
                }
                if s.to != want {
                    s.from = s.from.toward(Shades::of(s.to, &p), s.tone.value(now));
                    s.to = want;
                    s.tone.play(0.0, 1.0, Duration::ZERO, PANEL, now, reduce);
                }
                s.tone.settle(now);
                let pill = s.from.toward(Shades::of(s.to, &p), s.tone.value(now));
                (
                    s.open,
                    s.fade,
                    s.field.clone(),
                    s.focus.clone(),
                    s.active,
                    s.scroll.clone(),
                    s.tall,
                    (pill, s.tone),
                )
            });
        let (pill, tone) = pill;
        if motion.is_running(now) || (self.compact && tone.is_running(now)) {
            window.request_animation_frame();
        }
        let t = motion.value(now);
        let set_open = {
            let state = state.clone();
            move |open: bool, window: &mut Window, cx: &mut App| {
                state.update(cx, |s, cx| {
                    if open {
                        // Opened from itself: closing leaves it the keyboard.
                        s.before = None;
                        s.show(window, cx);
                    } else {
                        s.hide(window, cx);
                    }
                });
            }
        };
        let chosen = checked.and_then(|chosen| self.options.get(chosen)).cloned();
        let measured = field_bounds.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, window, _| {
                // Back from elsewhere while open: the list takes its width and its place.
                if measured.replace(bounds) != bounds && open {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let compact = self.compact;
        let (adding, several) = (self.adding, self.several.is_some());
        let sizes = look().sizes;
        // The list opens below the field (the pill).
        let field_height = match tokens().height().select {
            Some(height) => room(height, FontRole::Control, 13.),
            None => sizes.field,
        };
        let height = f32::from(match (compact, adding) {
            (true, _) => sizes.pill,
            (_, true) => sizes.button,
            _ => field_height,
        });
        // The field of several is as tall as its words make it.
        let drawn_height = match several {
            true => height.max(f32::from(field_bounds.get().size.height)),
            false => height,
        };
        // A pill with no width of its own is as wide as its words, which it never cuts.
        let sized = adding || compact && self.width.is_none();
        // The chosen option's icon fades in over HOVER when the choice changes, as a picker's label.
        let leading_id = part(&self.id, "leading");
        let leading = chosen.as_ref().and_then(|o| {
            let key = o.key.clone();
            let shown = changed(&leading_id, &key, window, cx);
            let before = o.before(leading_id.clone(), side_in(height), window, cx);
            before.map(|before| {
                crate::seen::note(&leading_id, shown);
                div()
                    .flex_none()
                    .opacity(shown)
                    .child(before)
                    .into_any_element()
            })
        });
        // What the field says: the chosen option's title, or the word for a mixed choice, whose
        // ink moves to the quieter one over HOVER.
        let said = self
            .mixed
            .clone()
            .or_else(|| {
                let several = self.several.as_ref();
                several.map(|chosen| several_said(&self.options, chosen))
            })
            .or_else(|| chosen.as_ref().map(|o| o.title.clone()));
        let mixed = fade(
            part(&self.id, "mixed"),
            self.mixed.is_some(),
            HOVER,
            window,
            cx,
        );
        // Two names at most, each after its picture.
        let pictured = self.several.as_ref().and_then(|ticked| {
            let named: Vec<&SelectOption> = ticked
                .iter()
                .take(2)
                .filter_map(|at| self.options.get(at + 1))
                .collect();
            if !named.iter().any(|option| option.picture.is_some()) {
                return None;
            }
            let more = ticked.len() - named.len();
            let names = named.into_iter().map(|option| {
                let id = part(&self.id, &format!("leading-{}", option.key));
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(option.before(id, side_in(height), window, cx))
                    .child(div().min_w_0().child(option.title.clone()))
                    .into_any_element()
            });
            let names = names.collect::<Vec<_>>();
            let more = (more > 0).then(|| div().child(format!("+{more}")).into_any_element());
            let line = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(10.))
                .gap_y(px(4.))
                .children(names)
                .children(more);
            Some(line.into_any_element())
        });
        let words = match (&said, several && !compact) {
            // Two names may need a second line, which the field makes room for.
            (Some(said), true) => {
                let id = part(&self.id, "words");
                let shown = changed(&id, said, window, cx);
                crate::seen::note(&id, shown);
                let words = div().opacity(shown);
                let words = match pictured {
                    Some(names) => words.py(px(4.)).child(names),
                    None => words.py(px(6.)).child(said.clone()),
                };
                div()
                    .flex_1()
                    .min_w_0()
                    // A field as wide as its words is measured by them.
                    .map(|d| match self.fit && self.width.is_none() {
                        true => d.child(words.id(id).test_support()),
                        false => d.child(growing(id, words)),
                    })
                    .into_any_element()
            }
            _ => div()
                .when(adding, |d| d.medium())
                .when(!sized, |d| d.flex_1().min_w_0().overflow_hidden())
                .whitespace_nowrap()
                .text_ellipsis()
                .when(mixed > 0.0 && !compact, |d| {
                    d.text_color(mix(p.text, p.mute, mixed))
                })
                .children(said.clone())
                .into_any_element(),
        };
        let sign = match (compact, adding) {
            (_, true) => icon(Icon::Plus).size(px(icon_side(14.))).text_color(p.mute),
            (true, _) => icon(Icon::Chevron).size(px(10.)).text_color(pill.ink),
            _ => icon(Icon::Choose).size(px(12.)).text_color(p.faint),
        }
        .into_any_element();
        // The words go in after the surface, whose border the hover paints. A "+" is before them.
        let ends = match adding {
            true => [sign, words],
            false => [words, sign],
        };
        let content: Vec<AnyElement> = [measure.into_any_element()]
            .into_iter()
            .chain(leading)
            .chain(ends)
            .collect();
        let mut field = div()
            .id(self.id.clone())
            .named(
                if adding { Role::Button } else { Role::ComboBox },
                said.unwrap_or_default(),
            )
            .aria_expanded(open)
            // The select's root holds the focus: a client is told it is on the field.
            .when(focus.is_focused(window), |d| d.aria_active_descendant())
            .relative()
            .map(|d| match several {
                true if !compact => d.min_h(px(height)),
                _ => d.h(px(height)),
            })
            .px(if compact {
                sizes.pill_padding
            } else {
                sizes.field_padding
            })
            .flex()
            .items_center()
            .gap(px(if compact { 6. } else { 8. }))
            .control_face()
            .text_in(FontRole::Control, if compact { 11.5 } else { 13. })
            .text_color(if compact { pill.ink } else { p.text });
        let fill = if compact { pill.fill } else { p.field };
        let radius = Round::Control.or(px(if compact { 7. } else { 8. }));
        field = match (self.width, self.fit) {
            (Some(width), _) => field.w(width),
            _ if compact || adding => field.flex_none(),
            (None, true) => field.min_w(px(220.)).max_w_full(),
            (None, false) => field.w_full(),
        };
        if enabled < 1.0 {
            field = field.opacity(0.35 + 0.65 * enabled);
        }
        if self.disabled {
            field = field.idle(true);
        } else {
            let toggle = set_open.clone();
            field = field
                .cursor_pointer()
                .unfolds(window, open, move |window, cx| toggle(!open, window, cx));
        }
        let line = if compact { pill.line } else { p.field_line };
        if compact {
            crate::seen::note_colour(&part(&self.id, "pill"), pill.fill);
        }
        // Under the pointer or open, its fill moves, or its border.
        let field_over = paint(&p, |paints| paints.field_over).filter(|_| !compact);
        let over_card = hover_over(&p);
        let fill_id = part(&self.id, "fill");
        let ring_id = part(&self.id, "ring");
        let field = hoverable(field, move |d, hover| {
            let on = if open { 1.0 } else { hover * enabled };
            if compact {
                crate::seen::note(&ring_id, on);
            }
            let (fill, line) = match field_over {
                // A quiet button's.
                _ if adding => (over_card.opacity(on), over_card.opacity(0.)),
                Some(over) => (mix(fill, over, on), line),
                None => (fill, mix(line, p.focus_line, on)),
            };
            crate::seen::note_colour(&fill_id, fill);
            d.surface(Surface::new(radius).fill(fill).line(line))
                .children(content)
        });
        let close = set_open.clone();
        let root_id = part(&self.id, "root");
        crate::seen::note(&root_id, enabled);
        // Tells the application the typed text; its refusal stays with the list.
        let add = self.on_add.clone().filter(|_| adds).map(|on_add| {
            let (state, close, typed) = (state.clone(), set_open.clone(), typed.clone());
            Rc::new(move |window: &mut Window, cx: &mut App| {
                match on_add(typed.clone(), window, cx) {
                    Ok(()) => close(false, window, cx),
                    Err(why) => state.update(cx, |s, cx| {
                        s.refused = Some((why, cx.background_executor().now()));
                        cx.notify();
                    }),
                }
            }) as Handler
        });
        // Only a select given a focus says where the keyboard is.
        let ring = self.focus.as_ref().and_then(|_| {
            let (shown, ink) = focus_ring(&self.id, &focus, window, cx);
            (shown > 0.0).then(|| {
                div()
                    .absolute()
                    .top(px(-FOCUS_GAP))
                    .left(px(-FOCUS_GAP))
                    .right(px(-FOCUS_GAP))
                    .h(px(drawn_height + 2. * FOCUS_GAP))
                    .surface(Surface::new(radius.grown(FOCUS_GAP)).ring(ink.opacity(shown)))
            })
        });
        let leave = state.clone();
        let (keys, key_choose, key_tick) = (state.clone(), self.on_choose.clone(), tick.clone());
        let (options, last) = (self.options.len(), found.len());
        let (found, key_add, rows_of) = (found.clone(), add.clone(), rows.clone());
        let root = div()
            .id(root_id)
            .role(Role::Group)
            .when(!self.disabled, |d| d.track_focus(&focus))
            .children(crate::follow::stop(focus.is_focused(window)))
            .when(open, |d| d.key_context(OPEN_CONTEXT))
            // The caret leaves with the list closed behind it, from the select's own place: the
            // key then goes on to what moves the focus.
            .on_action(move |_: &Leave, window, cx| {
                leave.update(cx, |s, cx| {
                    if s.open {
                        s.before = None;
                        s.hide(window, cx);
                    }
                });
                cx.propagate();
            })
            .on_key_down(move |event, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if open => close(false, window, cx),
                    "down" | "up" | "enter" | "space" if !open && (last > 0 || addable) => {
                        close(true, window, cx)
                    }
                    key @ ("down" | "up") if open && last > 0 => keys.update(cx, |s, cx| {
                        // No option is active yet, or the options became fewer since.
                        let at = (s.active < last).then_some(s.active);
                        let next = if key == "down" {
                            (at.map_or(0, |at| at + 1)..last).find(|next| found[*next])
                        } else {
                            (0..at.unwrap_or(last)).rev().find(|next| found[*next])
                        };
                        s.active = next.or(at).unwrap_or(NONE);
                        if let Some(&row) = rows_of.get(s.active) {
                            s.scroll.scroll_to_item(row);
                        }
                        cx.notify();
                    }),
                    // A space is the text's in a list that is searched.
                    "space"
                        if open && key_tick.is_some() && !keys.read(cx).searching(window, cx) =>
                    {
                        let active = keys.read(cx).active;
                        if let Some(tick) = key_tick.as_ref().filter(|_| active < options) {
                            tick(active, window, cx);
                        }
                    }
                    "enter" if open => {
                        let active = keys.read(cx).active;
                        if !found.get(active).is_some_and(|found| *found) {
                            cx.stop_propagation();
                            return;
                        }
                        if active == options {
                            if let Some(add) = &key_add {
                                add(window, cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        if let Some(tick) = &key_tick {
                            tick(active, window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        close(false, window, cx);
                        if Some(active) != checked
                            && let Some(on_choose) = &key_choose
                        {
                            on_choose(active, window, cx);
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
            })
            .relative()
            .flex()
            .flex_col()
            .map(|d| match (self.width, self.fit) {
                // Its field is drawn elsewhere: it takes no room.
                _ if self.under.is_some() => d.flex_none(),
                (Some(width), _) => d.flex_none().w(width),
                _ if compact || adding => d.self_start(),
                (None, true) => d.self_start(),
                (None, false) => d.w_full(),
            })
            .when(self.under.is_none(), |d| d.child(field).children(ring));
        if t == 0.0 && !open {
            return root.test_support();
        }
        let on_choose = self.on_choose.clone();
        let over = hover_over(&p);
        let least = tokens().height().row.unwrap_or(px(30.));
        let mut groups = 0;
        let seat = place_of(&self.options);
        let has_pictures = self.options.iter().any(|option| option.picture.is_some());
        // A picture is taller than the line of its title, whose middle it keeps.
        let over_line = (f32::from(seat) - drawn_line(FontRole::Ui, 13., 18.)).max(0.) / 2.;
        let beside = px(if has_pictures { 8. } else { 6. });
        // Every option has the space between two lines under it, which folds away with it; the last
        // one's goes into the list's padding.
        let gap = apart();
        let spaced = |row: AnyElement| div().flex_none().pb(gap).child(row).into_any_element();
        // What does not match what is typed folds away; without a search nothing ever does.
        let folding = |name: String, shown: bool, row: AnyElement| match searchable {
            true => div()
                .flex_none()
                .child(presence(part(&self.id, &name), shown, row))
                .into_any_element(),
            false => row,
        };
        let mut items: Vec<AnyElement> = self
            .options
            .iter()
            .enumerate()
            .flat_map(|(index, option)| {
                let header = option
                    .group
                    .clone()
                    .filter(|group| {
                        index == 0 || self.options[index - 1].group.as_ref() != Some(group)
                    })
                    .map(|group| {
                        groups += 1;
                        let shown = self.options[index..]
                            .iter()
                            .zip(&matches[index..])
                            .take_while(|(option, _)| option.group.as_ref() == Some(&group))
                            .any(|(_, found)| *found);
                        let name = div()
                            .id(part(&self.id, &format!("group-{groups}")))
                            .says(group.clone())
                            .flex_none()
                            .pt(px(if groups == 1 { 4. } else { 8. }))
                            .pb(px(4.))
                            .px(px(10.))
                            .text_in(FontRole::Ui, 11.5)
                            .medium()
                            .text_color(p.faint)
                            .child(group)
                            .test_support()
                            .into_any_element();
                        folding(format!("group-{groups}-fold"), shown, name)
                    });
                // A key of the application's never takes the id of a part.
                let name = match several && index == 0 {
                    true => "all".into(),
                    false if several || adding => format!("option-{}", option.key),
                    false => option.key.to_string(),
                };
                let is_chosen = match &self.several {
                    Some(chosen) if index == 0 => chosen.is_empty(),
                    Some(chosen) => chosen.contains(&(index - 1)),
                    None => Some(index) == checked,
                };
                // The option the arrows are on: its fill moves over HOVER, as a hover's.
                let active = fade(
                    part(&self.id, &format!("{name}-active")),
                    open && index == marked,
                    HOVER,
                    window,
                    cx,
                );
                let (pick, on_choose) = (set_open.clone(), on_choose.clone());
                let tick = tick.clone();
                let item = div()
                    .id(part(&self.id, &name))
                    .named(Role::ListBoxOption, option.title.clone())
                    // The arrows' option is the selected one too, as in a menu; the chosen one is
                    // the one that is checked.
                    .aria_selected(is_chosen || (open && index == marked))
                    .toggled(is_chosen)
                    .relative()
                    .flex_none()
                    .min_h(least)
                    .py(px(6.))
                    .pl(px(30.))
                    .pr(px(10.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .cursor_pointer()
                    // The caret stays in the search field while one ticks.
                    .when(several, |d| {
                        d.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    })
                    .clicked(window, move |_, window, cx| {
                        if let Some(tick) = &tick {
                            return tick(index, window, cx);
                        }
                        pick(false, window, cx);
                        if !is_chosen && let Some(on_choose) = &on_choose {
                            on_choose(index, window, cx);
                        }
                    });
                let before = (seat > px(0.)).then(|| {
                    let id = part(&self.id, &format!("{name}-leading"));
                    place(seat, option.before(id, seat, window, cx))
                });
                // The words go in after the fill, which the hover paints.
                let mut content: Vec<AnyElement> = vec![
                    div()
                        .flex()
                        .items_center()
                        .gap(beside)
                        .text_lines(FontRole::Ui, 13., 18.)
                        .medium()
                        .text_color(p.text)
                        .children(before)
                        .child(
                            div()
                                .id(part(&self.id, &format!("{name}-title")))
                                .says_again(option.title.clone())
                                .min_w_0()
                                .child(option.title.clone())
                                .test_support(),
                        )
                        .into_any_element(),
                ];
                if let Some(line) = &option.line {
                    content.push(
                        div()
                            .id(part(&self.id, &format!("{name}-line")))
                            .says(line.clone())
                            // Under the title, past its picture.
                            .when(has_pictures, |d| d.ml(seat + beside))
                            .text_lines(FontRole::Ui, 11.5, 16.)
                            .text_color(p.faint)
                            .child(line.clone())
                            .test_support()
                            .into_any_element(),
                    );
                }
                let item = selectable(item, is_chosen, move |d, hover, on| {
                    d.surface(
                        Surface::new(Round::Control.or(px(6.)))
                            .fill(over.opacity(hover.max(active))),
                    )
                    .children(content)
                    .child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .top(px(8. + over_line + lowered(FontRole::Ui, 13., 18.)))
                            .opacity(on)
                            .child(icon(Icon::Check).size(px(12.)).text_color(p.text)),
                    )
                })
                .into_any_element();
                // What means all is apart from the others.
                let item = match several && index == 0 {
                    true => div()
                        .flex_none()
                        .child(item)
                        .child(div().my(px(4.)).h(look().border).bg(p.line))
                        .into_any_element(),
                    false => spaced(item),
                };
                let item = folding(format!("{name}-fold"), matches[index], item);
                header.into_iter().chain([item])
            })
            .collect();
        if searchable {
            let none = div()
                .id(part(&self.id, "no-match"))
                .says("Nothing matches")
                .p(px(10.))
                .text_in(FontRole::Ui, 12.5)
                .text_color(p.faint)
                .child("Nothing matches")
                .test_support()
                .into_any_element();
            let shown = !matches.contains(&true) && !adds;
            items.push(folding("no-match-fold".into(), shown, none));
        }
        if addable {
            let (text, refused) = {
                let s = state.read(cx);
                let refused = s.refused.as_ref().map(|(why, _)| why.clone());
                (s.adding.clone(), refused)
            };
            let label = SharedString::from(format!("Add “{text}”"));
            let active = fade(
                part(&self.id, "add-active"),
                open && marked == self.options.len(),
                HOVER,
                window,
                cx,
            );
            let pick = add.clone();
            let line = div()
                .id(part(&self.id, "add"))
                .named(Role::ListBoxOption, label.clone())
                .aria_selected(open && marked == self.options.len())
                .flex_none()
                .min_h(least)
                .py(px(6.))
                .pl(px(30.))
                .pr(px(10.))
                .flex()
                .items_center()
                .cursor_pointer()
                .clicked(window, move |_, window, cx| {
                    if let Some(add) = &pick {
                        add(window, cx);
                    }
                });
            let line = hoverable(line, move |d, hover| {
                d.surface(
                    Surface::new(Round::Control.or(px(6.))).fill(over.opacity(hover.max(active))),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_lines(FontRole::Ui, 13., 18.)
                        .text_color(p.text)
                        .child(label),
                )
            });
            let refused_id = part(&self.id, "add-refused");
            let refused = presence_of(part(&self.id, "add-refusal"), refused, move |why| {
                div()
                    .id(refused_id)
                    .named(Role::Alert, why.clone())
                    .pl(px(30.))
                    .pr(px(10.))
                    .pb(px(6.))
                    .text_lines(FontRole::Ui, 11.5, 16.)
                    .text_color(p.fail)
                    .child(why)
                    .test_support()
                    .into_any_element()
            });
            let line = div()
                .flex()
                .flex_col()
                .child(spaced(line.into_any_element()))
                .child(refused)
                .into_any_element();
            items.push(folding("add-fold".into(), adds, line));
        }
        let dismiss: Option<Handler> = open.then(|| {
            let close = set_open.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| close(false, window, cx)) as Handler
        });
        // Under another element, the list is placed by it, and as wide as a compact one's.
        let field_bounds = match &self.under {
            Some(anchor) => anchor.follow(),
            None => field_bounds.get(),
        };
        let drawn = scroll.bounds().size.width;
        let compact = compact || adding || self.under.is_some();
        let list_width = if compact {
            Width::Fit(px(COMPACT_LIST))
        } else {
            Width::Fixed(field_bounds.size.width)
        };
        // A compact list is wider than its pill: against the window's right edge, it lines up with
        // the pill's right edge instead of leaving it. Laid out, it says how wide its words make it.
        let wide = (drawn + px(LIST_SIDES)).max(px(COMPACT_LIST));
        let align = if compact
            && field_bounds.left() + wide > window.viewport_size().width
            && field_bounds.right() >= wide
        {
            Align::End
        } else {
            Align::Start
        };
        // The list opens below the field, or above it when there is no room: it is never taller
        // than the larger of the two.
        let room = (window.viewport_size().height - field_bounds.bottom()).max(field_bounds.top())
            - px(LIST_FRAME);
        let search = search.zip(self.searchable).map(|(input, label)| {
            div()
                .flex_none()
                .pb(px(SEARCH_GAP))
                .child(
                    SearchField::new(part(&self.id, "search"), &input, label.clone())
                        .placeholder(label),
                )
                .into_any_element()
        });
        let room = match search {
            Some(_) => room - sizes.field - px(SEARCH_GAP),
            None => room,
        };
        let most = room.min(px(LIST_MAX) + gap * 8.).max(px(30.));
        let list = ScrollArea::new(part(&self.id, "list"), &scroll, most)
            .role(Role::ListBox)
            .children(items)
            .into_any_element();
        let list = div()
            .flex_none()
            .mb(-gap)
            // As tall as it opened, however few options are left.
            .when(search.is_some(), |d| d.min_h(tall.min(most)))
            .child(list)
            .into_any_element();
        let items = search.into_iter().chain([list]).collect();
        let list = match &self.under {
            Some(anchor) => list_overlay_under(
                &self.id, anchor, list_width, items, None, dismiss, open, t, window, cx,
            )
            .into_any_element(),
            None => list_overlay(
                &self.id,
                drawn_height,
                align,
                list_width,
                items,
                None,
                dismiss,
                open,
                t,
                window,
                cx,
            )
            .into_any_element(),
        };
        root.child(list).test_support()
    }
}
