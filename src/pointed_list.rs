//! `PointedList`: a list in a popover, to go from one thing to another by looking at it. Each row
//! has a small picture, a name, a second line if it needs one, and what stands at its end; one is
//! the current one, with a check. The list says **which row is pointed at, and when none is any
//! more**, so that an application shows the thing while the list is open and takes it back.
//!
//! [`PointedList::on_change`] is told one [`Pointing`] at a time:
//!
//! - [`At`](Pointing::At) a row, once, when the pointer moves onto it or a key goes to it. From a
//!   row to the next one there is no [`Left`](Pointing::Left) between the two;
//! - [`Left`](Pointing::Left), once, when what was pointed at no longer is: the pointer left the
//!   rows, another text is searched, the row went, or the list closed without a choice;
//! - how it closed: [`Chosen`](Pointing::Chosen), which no `Left` comes before,
//!   [`Escaped`](Pointing::Escaped) or [`Outside`](Pointing::Outside).
//!
//! A pointer at rest points at nothing: a list that opens, scrolls or changes under it says
//! nothing until it moves.
//!
//! The list opens with the current row in sight and the keys on it. Up, Down, Home and End go from
//! row to row, Enter chooses, Escape closes; the Menu key or Shift+F10 opens the row's menu. A
//! letter goes to the next row whose name begins with what was typed in the last second, case and
//! accents aside, and the same letter again to the next such row; a space goes on with a name being
//! typed. Past [`SEARCHED_PAST`] rows a [`SearchField`] stands above them instead, which has the
//! caret: what does not match folds away over [`PANEL`], the keys are on the best match (a name
//! that begins with the text, then a word of one that does, then the first), and Home and End are
//! the text's once there is one. Escape clears the text, then closes. Closed, the
//! keyboard is back where it was.
//!
//! Every row is built on every frame while the list is open, which suits some dozens of them.
//!
//! Its parts, for a test: the list `<id>-menu` over `<id>-backdrop`, its [`ScrollArea`]
//! `<id>-list`, its search `<id>-search`, a row `<id>-<key>`, its picture `<id>-<key>-picture`, and
//! `<id>-no-match`. In [`seen`](crate::seen): how far a row is lit, `<id>-<key>-active`, has its
//! ring, `<id>-<key>-ring`, is the current one, `<id>-<key>-check`, and how far its picture has
//! faded in, `<id>-<key>-picture`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::base::input::{InputState, MoveEnd, MoveHome};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AccessibleAction, AnyElement, App, AppContext as _, Bounds, Context, DispatchPhase, ElementId,
    Entity, FocusHandle, Focusable as _, ImageSource, InteractiveElement, IntoElement, Keystroke,
    MouseButton, MouseExitEvent, MouseMoveEvent, ObjectFit, ParentElement, Pixels, Point,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    StyledImage as _, TestSupportExt, WeakEntity, Window, canvas, div, img, point, px,
};

use crate::a11y::Says as _;
use crate::dropdown::{
    Align, Dismissal, Handler, ListAnchor, Width, list_overlay_under, list_overlay_with,
};
use crate::field::follow_theme;
use crate::fuzzy;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::fade;
use crate::listing::{Item, Listing, Placement};
use crate::look::{Shaped as _, Surface, look};
use crate::menu::{MENU_HINT, Menu, opens_menu};
use crate::motion::{ENTER, HOVER, Motion, PANEL};
use crate::popover::{Shape, Toggle};
use crate::reveal::presence;
use crate::scroll_area::ScrollArea;
use crate::search_field::SearchField;
use crate::seen;
use crate::theme::palette;
use crate::tokens::{Round, apart, hover_over};
use crate::typography::{FontRole, Type as _};

/// A list of more rows than this has a search.
pub const SEARCHED_PAST: usize = 9;
/// How wide a list is unless it is told.
const WIDTH: Pixels = px(286.);
/// The least height of a row, and the size of its picture.
const ROW: Pixels = px(46.);
const PICTURE: (Pixels, Pixels) = (px(48.), px(36.));
/// The tallest the rows grow before they scroll: nine of them and the top of the next.
const LIST_MAX: Pixels = px(424.);
/// What the list's frame takes beside its rows, and the margin it keeps from the window's edge.
const LIST_FRAME: Pixels = px(24.);
/// The space between the search field and the rows.
const SEARCH_GAP: Pixels = px(4.);
/// How soon a letter must follow the one before to go on with the same name.
const TYPED_WITHIN: Duration = Duration::from_secs(1);

/// What a [`PointedList`] tells its owner. A row is said by its index among the rows given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointing {
    /// This row is pointed at: show it.
    At(usize),
    /// None is any more: take back what was shown.
    Left,
    /// The list closed on this row, which may be the current one: keep it.
    Chosen(usize),
    /// Escape closed it, without a choice.
    Escaped,
    /// A click outside, the trigger again or a navigation closed it, without a choice.
    Outside,
}

type OnChange = Rc<dyn Fn(Pointing, &mut Window, &mut App) + 'static>;
type Draw = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>;
type Trigger = Box<dyn FnOnce(bool, Toggle, &mut Window, &mut App) -> AnyElement + 'static>;

/// One row of a [`PointedList`].
#[derive(Clone)]
pub struct PointedRow {
    key: SharedString,
    name: SharedString,
    line: Option<SharedString>,
    picture: Option<ImageSource>,
    trailing: Option<Draw>,
    menu: Option<Entity<Menu>>,
}

impl PointedRow {
    /// The row `<list id>-<key>`: `key` stays the same while it is the same row.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            line: None,
            picture: None,
            trailing: None,
            menu: None,
        }
    }

    /// A second line, fainter. It is searched too.
    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        self.line = Some(line.into());
        self
    }

    /// Its picture, 48 by 36, cut to fill it. One that is not there yet (`None`) keeps its place, and
    /// fades in over [`PANEL`] when it comes.
    pub fn picture(mut self, picture: Option<impl Into<ImageSource>>) -> Self {
        self.picture = picture.map(Into::into);
        self
    }

    /// What stands at its end: a mark, a button. A click on it is a click on the row too: a button
    /// there stops it (`cx.stop_propagation()`).
    pub fn trailing<E: IntoElement>(
        mut self,
        draw: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.trailing = Some(Rc::new(move |window, cx| {
            draw(window, cx).into_any_element()
        }));
        self
    }

    /// Its menu: a "⋯" button at its end while it is pointed at, or nothing drawn for a
    /// [`Menu::context`]. A right click opens it too, and the Menu key or Shift+F10. The row stays
    /// pointed at while its menu is open.
    pub fn menu(mut self, menu: Entity<Menu>) -> Self {
        self.menu = Some(menu);
        self
    }
}

/// What the list remembers between frames.
struct Open {
    open: bool,
    fade: Motion,
    trigger: Rc<Cell<Bounds<Pixels>>>,
    /// The list's own focus, and the trigger's.
    focus: FocusHandle,
    trigger_focus: FocusHandle,
    /// The size of a split button that is the trigger.
    shape: Shape,
    /// What had the keyboard as it opened.
    before: Option<FocusHandle>,
    /// The row the keys are on, and the one the owner was last told.
    active: Option<SharedString>,
    told: Option<SharedString>,
    /// The pointer, not a key, is what points.
    by_pointer: bool,
    /// Where the pointer was last seen, and whether the event under way moved it.
    pointer: Option<Point<Pixels>>,
    moved: bool,
    scroll: ScrollHandle,
    /// The list has just opened: the current row is to be brought into sight.
    reveal: bool,
    /// Until when the row the keys are on is kept in sight, as the rows around it fold and unfold for a
    /// text that was typed.
    settling: Option<Instant>,
    rows: Listing<PointedRow>,
    count: usize,
    search: Entity<InputState>,
    searched: bool,
    query: SharedString,
    /// What was typed to go to a name, and when its last letter was.
    typed: String,
    typed_at: Option<Instant>,
    /// The tallest the rows have been since the list opened.
    tall: Pixels,
    menu_open: bool,
    on_change: Option<OnChange>,
}

impl Open {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A list no longer drawn points at nothing.
        cx.on_release_in(window, |s, window, cx| {
            if s.told.take().is_some()
                && let Some(on_change) = s.on_change.take()
            {
                on_change(Pointing::Left, window, cx);
            }
        })
        .detach();
        Self {
            open: false,
            fade: Motion::settled(0.0),
            trigger: Rc::default(),
            focus: cx.focus_handle(),
            trigger_focus: cx.focus_handle(),
            shape: Shape::default(),
            before: None,
            active: None,
            told: None,
            by_pointer: false,
            pointer: None,
            moved: false,
            scroll: ScrollHandle::new(),
            reveal: false,
            settling: None,
            rows: Listing::default(),
            count: 0,
            search: cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                follow_theme(&mut input, cx);
                input
            }),
            searched: false,
            query: SharedString::default(),
            typed: String::new(),
            typed_at: None,
            tall: px(0.),
            menu_open: false,
            on_change: None,
        }
    }

    /// Where the keyboard is while the list is open.
    fn home(&self, cx: &App) -> FocusHandle {
        match self.searched {
            true => self.search.focus_handle(cx),
            false => self.focus.clone(),
        }
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.before = window.focused(cx);
        self.active = None;
        self.by_pointer = false;
        // Where it is as the list opens is where it rests.
        self.pointer = Some(window.mouse_position());
        // A new scroll: the last one measured the list where it was then.
        self.scroll = ScrollHandle::new();
        self.reveal = true;
        self.rows = Listing::default().at_rest();
        self.searched = self.count > SEARCHED_PAST;
        self.query = SharedString::default();
        self.typed.clear();
        self.typed_at = None;
        self.tall = px(0.);
        self.search.update(cx, |input, cx| input.clean(window, cx));
        window.focus(&self.home(cx), cx);
        cx.notify();
    }

    fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        let before = self.before.take();
        // What took the keyboard meanwhile keeps it.
        if self.focus.contains_focused(window, cx) {
            window.focus(before.as_ref().unwrap_or(&self.trigger_focus), cx);
        }
        cx.notify();
    }
}

/// What the pointer and the keys do to the rows of a frame.
#[derive(Clone)]
struct Hand {
    state: Entity<Open>,
    keys: Rc<Vec<SharedString>>,
    /// Which rows match what is searched.
    found: Rc<Vec<bool>>,
}

/// A [`Hand`] kept past the frame, by the screen or among the open overlays: it does not hold the
/// state of a list that is gone, which would never tell that it left.
struct WeakHand {
    state: WeakEntity<Open>,
    keys: Rc<Vec<SharedString>>,
    found: Rc<Vec<bool>>,
}

impl WeakHand {
    fn close(&self, how: Pointing, window: &mut Window, cx: &mut App) {
        let Some(state) = self.state.upgrade() else {
            return;
        };
        let (keys, found) = (self.keys.clone(), self.found.clone());
        Hand { state, keys, found }.close(how, window, cx);
    }
}

impl Hand {
    fn downgrade(&self) -> WeakHand {
        WeakHand {
            state: self.state.downgrade(),
            keys: self.keys.clone(),
            found: self.found.clone(),
        }
    }

    /// Points at the row `at`, or at none, and tells it when it changed.
    fn point(&self, at: Option<usize>, by_pointer: bool, window: &mut Window, cx: &mut App) {
        let key = at.map(|at| self.keys[at].clone());
        let on_change = self.state.update(cx, |s, cx| {
            if !s.open {
                return None;
            }
            s.by_pointer = by_pointer;
            if s.told == key {
                return None;
            }
            s.active = key.clone();
            s.told = key;
            cx.notify();
            s.on_change.clone()
        });
        if let Some(on_change) = on_change {
            on_change(at.map_or(Pointing::Left, Pointing::At), window, cx);
        }
    }

    /// Closes the list and says how: without a choice, nothing is pointed at any more.
    fn close(&self, how: Pointing, window: &mut Window, cx: &mut App) {
        if !matches!(how, Pointing::Chosen(_)) {
            self.point(None, false, window, cx);
        }
        let on_change = self.state.update(cx, |s, cx| {
            if !s.open {
                return None;
            }
            s.told = None;
            s.hide(window, cx);
            s.on_change.clone()
        });
        if let Some(on_change) = on_change {
            on_change(how, window, cx);
        }
    }

    /// The row the keys are on.
    fn active(&self, cx: &App) -> Option<usize> {
        let active = self.state.read(cx).active.as_ref()?;
        let at = self.keys.iter().position(|key| key == active)?;
        self.found[at].then_some(at)
    }

    /// Goes where `key` says among the rows that match, and brings that one into sight.
    fn step(&self, key: &str, window: &mut Window, cx: &mut App) {
        let (found, at) = (&self.found, self.active(cx));
        let next = match key {
            "home" => found.iter().position(|found| *found),
            "end" => found.iter().rposition(|found| *found),
            "down" => (at.map_or(0, |at| at + 1)..found.len()).find(|next| found[*next]),
            _ => (0..at.unwrap_or(found.len()))
                .rev()
                .find(|next| found[*next]),
        };
        let Some(next) = next.or(at) else {
            return;
        };
        self.go(next, window, cx);
    }

    /// Points at the row `at` and brings it into sight.
    fn go(&self, at: usize, window: &mut Window, cx: &mut App) {
        let s = self.state.read(cx);
        let slot = s.rows.rows().position(|row| row.key == &*self.keys[at]);
        if let Some(slot) = slot {
            s.scroll.scroll_to_item(slot);
        }
        self.point(Some(at), false, window, cx);
    }

    /// Adds `text` to what was typed in the last second and goes to the next row whose name begins
    /// so, if any. A space that begins nothing is not taken: whether `text` was.
    fn letter(&self, text: &str, window: &mut Window, cx: &mut App) -> bool {
        let now = cx.background_executor().now();
        let typed = self.state.update(cx, |s, _| {
            if s.typed_at
                .is_none_or(|at| now.duration_since(at) >= TYPED_WITHIN)
            {
                s.typed.clear();
            }
            if s.typed.is_empty() && text.trim().is_empty() {
                return None;
            }
            s.typed.push_str(text);
            s.typed_at = Some(now);
            Some(s.typed.clone())
        });
        let Some(typed) = typed else {
            return false;
        };
        let at = self.active(cx);
        let mut letters = typed.chars().map(String::from);
        let first = letters.next().unwrap_or_default();
        let again = letters.all(|letter| fuzzy::same_name(&letter, &first));
        // The same letter again goes on to the next name that begins with it; a longer beginning
        // may still be the row the keys are on.
        let (wanted, from) = match again {
            true => (first, at.map_or(0, |at| at + 1)),
            false => (typed, at.unwrap_or(0)),
        };
        let s = self.state.read(cx);
        let begins = |at: usize| {
            let key = &*self.keys[at];
            let row = s.rows.rows().find(|row| row.key == key);
            row.is_some_and(|row| fuzzy::begins(&row.value.name, &wanted))
        };
        let count = self.keys.len();
        let next = (0..count)
            .map(|step| (from + step) % count)
            .find(|at| self.found[*at] && begins(*at));
        if let Some(next) = next {
            self.go(next, window, cx);
        }
        true
    }

    /// The pointer is at `to`, wherever that is in the window: off the rows, it points at none.
    fn moved(&self, to: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let left = self.state.update(cx, |s, _| {
            s.moved = s.pointer != Some(to);
            s.pointer = Some(to);
            s.moved && s.by_pointer && !s.menu_open && !s.scroll.bounds().contains(&to)
        });
        if left {
            self.point(None, true, window, cx);
        }
    }

    /// The pointer left the window.
    fn gone(&self, window: &mut Window, cx: &mut App) {
        let left = self.state.update(cx, |s, _| {
            s.pointer = None;
            s.by_pointer && !s.menu_open
        });
        if left {
            self.point(None, true, window, cx);
        }
    }

    /// Listens to the pointer everywhere, whatever is over the list.
    fn watch(self) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let hand = self.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        hand.moved(event.position, window, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        self.gone(window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

/// A list of pictures under the element that opens it: see the [module](self).
#[derive(IntoElement)]
pub struct PointedList {
    id: ElementId,
    label: SharedString,
    rows: Vec<PointedRow>,
    trigger: Trigger,
    current: Option<usize>,
    search: SharedString,
    width: Pixels,
    align: Align,
    under: Option<ListAnchor>,
    on_change: Option<OnChange>,
}

impl PointedList {
    /// The list `id`, named `label` to a screen reader. `trigger` draws the element that opens it,
    /// given whether it is open and the [`Toggle`] its click calls, as a
    /// [`Popover`](crate::Popover)'s: a button with `.expanded(open)`,
    /// `.track_focus(toggle.focus())` and `.on_click(move |_, w, cx| toggle.call(w, cx))`. The
    /// screen may keep the toggle, to open or close the list from a key of its own.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        rows: impl IntoIterator<Item = PointedRow>,
        trigger: impl FnOnce(bool, Toggle, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            rows: rows.into_iter().collect(),
            trigger: Box::new(trigger),
            current: None,
            search: "Search".into(),
            width: WIDTH,
            align: Align::Start,
            under: None,
            on_change: None,
        }
    }

    /// The row that is the current one, if any: it has the check, and the list opens on it. It stays
    /// the application's: what is only pointed at does not change it.
    pub fn current(mut self, current: Option<usize>) -> Self {
        self.current = current;
        self
    }

    /// What the search of a long list says it searches ("Search chairs"), "Search" unless told.
    pub fn search(mut self, label: impl Into<SharedString>) -> Self {
        self.search = label.into();
        self
    }

    /// How wide the list is, 286 px unless told, and less in a narrow window.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// Which edge of the trigger the list lines up with: the left one unless told, or when it would
    /// leave the window.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// The list opens under `anchor`'s element, lined up with its edge, and what `trigger` draws
    /// is not drawn (see [`ListAnchor`]); `None` leaves it as it is.
    pub fn under(mut self, anchor: Option<&ListAnchor>) -> Self {
        self.under = anchor.cloned();
        self
    }

    /// Told what is pointed at, and how the list closes: see [`Pointing`].
    pub fn on_change(mut self, f: impl Fn(Pointing, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for PointedList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let state = window.use_keyed_state(part(&id, "open"), cx, Open::new);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();

        let keys: Rc<Vec<SharedString>> =
            Rc::new(self.rows.iter().map(|row| row.key.clone()).collect());
        let menu_open = self.rows.iter().any(|row| {
            let menu = row.menu.as_ref();
            menu.is_some_and(|menu| menu.read(cx).is_open())
        });
        let input = state.read(cx).search.clone();
        let query = match state.read(cx).open {
            true => input.read(cx).value(),
            // One that closes keeps the rows it had.
            false => state.read(cx).query.clone(),
        };
        // How well each row matches: a name that begins with the text before any other.
        let matches: Vec<Option<(bool, u32)>> = (self.rows.iter())
            .map(|row| {
                let line = row.line.as_deref().unwrap_or_default();
                let found = fuzzy::find(&query, &row.name, line)?;
                Some((fuzzy::begins(&row.name, query.trim()), found.score))
            })
            .collect();
        let found: Rc<Vec<bool>> = Rc::new(matches.iter().map(Option::is_some).collect());
        // Where the keys are while nothing is pointed at.
        let rest = match query.trim().is_empty() {
            true => self.current.filter(|current| *current < keys.len()),
            false => {
                let best = matches.iter().flatten().max();
                best.and_then(|best| matches.iter().position(|it| it.as_ref() == Some(best)))
            }
        };
        let current = self.current.and_then(|current| keys.get(current)).cloned();

        let (left, motion) = state.update(cx, |s, cx| {
            s.on_change = self.on_change;
            s.count = keys.len();
            let was_told = s.told.is_some();
            if s.open {
                // Rows that came while it is open may make it one that is searched.
                if s.count > SEARCHED_PAST && !s.searched {
                    s.searched = true;
                    if s.focus.is_focused(window) {
                        window.focus(&s.home(cx), cx);
                    }
                }
                if s.query != query {
                    s.query = query.clone();
                    s.active = None;
                    s.told = None;
                    s.scroll.set_offset(point(px(0.), px(0.)));
                    s.settling = Some(now + PANEL * 2);
                }
                if s.told.as_ref().is_some_and(|told| !keys.contains(told)) {
                    s.told = None;
                }
                if s.active.as_ref().is_none_or(|key| !keys.contains(key)) {
                    s.active = rest.map(|at| keys[at].clone());
                }
                // A row's menu gives the keyboard back to the list.
                let home = s.home(cx);
                if s.menu_open
                    && !menu_open
                    && s.focus.contains_focused(window, cx)
                    && !home.is_focused(window)
                {
                    window.defer(cx, move |window, cx| window.focus(&home, cx));
                }
            }
            s.menu_open = menu_open;
            let (target, duration) = if s.open { (1.0, ENTER) } else { (0.0, HOVER) };
            if s.fade.target() != target {
                s.fade.animate(target, duration, now, reduce);
            }
            s.fade.settle(now);
            if s.open || s.fade.is_running(now) {
                let rows = self.rows.into_iter();
                s.rows
                    .sync(rows.map(|row| (row.key.to_string(), row)), now, reduce);
            } else {
                s.rows = Listing::default();
            }
            s.tall = s.tall.max(s.scroll.bounds().size.height);
            // A list laid out for the first time has no scroll yet, and GPUI drops the request
            // then: it is asked again until the list has been laid out once.
            s.settling = s.settling.filter(|until| s.open && now < *until);
            if s.open
                && (s.reveal || s.settling.is_some())
                && let Some(active) = &s.active
                && let Some(slot) = s.rows.rows().position(|row| row.key == &**active)
            {
                s.scroll.scroll_to_item(slot);
                s.reveal = s.scroll.bounds().size.height == px(0.);
                if s.reveal || s.settling.is_some() {
                    window.request_animation_frame();
                }
            }
            let left = (was_told && s.told.is_none())
                .then(|| s.on_change.clone())
                .flatten();
            (left, s.fade)
        });
        if let Some(on_change) = left {
            window.defer(cx, move |window, cx| on_change(Pointing::Left, window, cx));
        }
        if motion.is_running(now) {
            window.request_animation_frame();
        }

        let hand = Hand {
            state: state.clone(),
            keys,
            found,
        };
        let s = state.read(cx);
        let (open, focus, searched) = (s.open, s.focus.clone(), s.searched);
        let (active, scroll, tall) = (s.active.clone(), s.scroll.clone(), s.tall);
        let (trigger, trigger_focus) = (s.trigger.clone(), s.trigger_focus.clone());
        let shape = s.shape.clone();
        let rows: Vec<(PointedRow, Placement)> = s
            .rows
            .rows()
            .map(|row| (row.value.clone(), row.placement))
            .collect();

        let (press, was) = (hand.downgrade(), state.downgrade());
        let toggle = Toggle::new(
            move |window, cx| {
                let Some(state) = was.upgrade() else {
                    return;
                };
                if state.read(cx).open {
                    press.close(Pointing::Outside, window, cx);
                } else {
                    state.update(cx, |s, cx| s.show(window, cx));
                }
            },
            trigger_focus,
        )
        .measuring(shape.clone());
        let at = trigger.clone();
        // Drawn elsewhere, the trigger is still built: the application keeps its toggle.
        let built = (self.trigger)(open, toggle, window, cx);
        let root =
            div()
                .id(part(&id, "root"))
                .relative()
                .flex_none()
                .when(self.under.is_none(), |d| {
                    d.child(built).child(
                        canvas(
                            move |bounds, window, _| {
                                // Back from elsewhere while open: the list moves under it.
                                if at.replace(bounds) != bounds && open {
                                    window.request_animation_frame();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                });
        let t = motion.value(now);
        if t == 0.0 && !open {
            return root.test_support();
        }

        let at = match &self.under {
            Some(anchor) => anchor.follow(),
            None => trigger.get(),
        };
        let viewport = window.viewport_size();
        let width = self.width.max(shape.get().width);
        let width = width.min(viewport.width - px(16.));
        // Against the window's right edge, it lines up with the trigger's right edge.
        let align = match self.align {
            Align::Start if at.left() + width > viewport.width && at.right() >= width => Align::End,
            align => align,
        };
        // It opens below the trigger, or above it when there is no room: it is never taller than
        // the larger of the two.
        let above = if searched {
            look().sizes.field + SEARCH_GAP
        } else {
            px(0.)
        };
        let room = (viewport.height - at.bottom()).max(at.top()) - LIST_FRAME - above;
        let gap = apart();
        let most = room.min(LIST_MAX + gap * SEARCHED_PAST as f32).max(ROW);

        let nothing = !query.trim().is_empty() && !hand.found.contains(&true);
        let has_buttons = rows.iter().any(|(row, _)| {
            let menu = row.menu.as_ref();
            menu.is_some_and(|menu| menu.read(cx).has_button())
        });
        let mut items = Vec::with_capacity(rows.len() + 1);
        for (row, placement) in rows {
            let row_id = part(&id, &row.key);
            // One that is folding away is only looked at.
            let index = hand.keys.iter().position(|key| *key == row.key);
            let now = RowNow {
                index,
                active: open && active.as_ref() == Some(&row.key),
                current: current.as_ref() == Some(&row.key),
                has_buttons,
            };
            let shown = index.is_none_or(|index| hand.found[index]);
            // The space between two rows is under each, and folds away with it.
            let drawn = draw_row(&row_id, row, now, &hand, window, cx);
            let drawn = div().pb(gap).child(drawn);
            let folding = presence(part(&row_id, "fold"), shown, drawn);
            items.push(
                div()
                    .flex_none()
                    .child(Item::new(part(&row_id, "item"), placement, folding))
                    .into_any_element(),
            );
        }
        let p = palette(cx);
        let no_match = div()
            .id(part(&id, "no-match"))
            .says("Nothing matches")
            .p(px(10.))
            .text_in(FontRole::Ui, 12.5)
            .text_color(p.faint)
            .child("Nothing matches")
            .test_support();
        items.push(
            div()
                .flex_none()
                .child(presence(part(&id, "no-match-fold"), nothing, no_match))
                .into_any_element(),
        );
        let list = div()
            .flex_none()
            // The last row's space goes into the padding.
            .mb(-gap)
            // As tall as it opened, however few rows match.
            .when(searched, |d| d.min_h(tall.min(most)))
            .child(
                ScrollArea::new(part(&id, "list"), &scroll, most)
                    .role(Role::ListBox)
                    .children(items),
            );
        let search = div().pb(SEARCH_GAP).child(
            SearchField::new(part(&id, "search"), &input, self.search.clone())
                .placeholder(self.search),
        );
        let (keys_hand, home, end) = (hand.clone(), hand.clone(), hand.clone());
        let empty = query.is_empty();
        let panel = div()
            .id(part(&id, "content"))
            .named(Role::Dialog, self.label)
            // A press leaves the keyboard where it is, in the search.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            // Home and End are the text's as soon as there is one.
            .capture_action(move |_: &MoveHome, window, cx| {
                if open && empty {
                    cx.stop_propagation();
                    home.step("home", window, cx);
                }
            })
            .capture_action(move |_: &MoveEnd, window, cx| {
                if open && empty {
                    cx.stop_propagation();
                    end.step("end", window, cx);
                }
            })
            .on_key_down(move |event, window, cx| {
                // The keys are the open menu's.
                if !open || menu_open {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" => keys_hand.close(Pointing::Escaped, window, cx),
                    key @ ("down" | "up") => keys_hand.step(key, window, cx),
                    key @ ("home" | "end") if !searched => keys_hand.step(key, window, cx),
                    "enter" => {
                        if let Some(at) = keys_hand.active(cx) {
                            keys_hand.close(Pointing::Chosen(at), window, cx);
                        }
                    }
                    _ if opens_menu(&event.keystroke) => {
                        let Some(at) = keys_hand.active(cx) else {
                            return;
                        };
                        let s = keys_hand.state.read(cx);
                        let key = &*keys_hand.keys[at];
                        let menu = s
                            .rows
                            .rows()
                            .find(|row| row.key == key)
                            .and_then(|row| row.value.menu.clone());
                        let Some(menu) = menu else {
                            return;
                        };
                        keys_hand.point(Some(at), false, window, cx);
                        menu.update(cx, |menu, cx| menu.open_at(None, window, cx));
                    }
                    // A short list goes to a name by its letters; a long one searches them.
                    _ => {
                        let taken = !searched
                            && typed(&event.keystroke)
                                .is_some_and(|text| keys_hand.letter(text, window, cx));
                        if !taken {
                            return;
                        }
                    }
                }
                cx.stop_propagation();
            })
            .flex()
            .flex_col()
            .when(open, |d| d.child(hand.clone().watch()))
            .child(
                div()
                    .flex_none()
                    .child(presence(part(&id, "search-fold"), searched, search)),
            )
            .child(list)
            .focus_trap(part(&id, "content"), &focus)
            .into_any_element();
        // While it closes, nothing is over the window to take a click.
        let dismiss = open.then(|| {
            let hand = hand.downgrade();
            let close: Handler = Rc::new(move |window: &mut Window, cx: &mut App| {
                hand.close(Pointing::Outside, window, cx)
            });
            Dismissal {
                click: close.clone(),
                navigate: close,
            }
        });
        let list = match &self.under {
            Some(anchor) => list_overlay_under(
                &id,
                anchor,
                Width::Fixed(width),
                vec![panel],
                None,
                dismiss.map(|dismiss| dismiss.click),
                open,
                t,
                window,
                cx,
            )
            .into_any_element(),
            None => list_overlay_with(
                &id,
                f32::from(at.size.height),
                align,
                Width::Fixed(width),
                vec![panel],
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

/// The text `key` writes, when it writes one without Ctrl, Alt or Super.
fn typed(key: &Keystroke) -> Option<&str> {
    let text = key.key_char.as_deref()?;
    let modified = key.modifiers.control || key.modifiers.alt || key.modifiers.platform;
    let writes = !text.is_empty() && !text.chars().any(char::is_control);
    (!modified && writes).then_some(text)
}

/// What a row is in the frame it is drawn for.
#[derive(Clone, Copy)]
struct RowNow {
    /// Its index among the rows given, `None` once it is gone.
    index: Option<usize>,
    active: bool,
    current: bool,
    /// Some row has a menu with a button, whose place every row keeps.
    has_buttons: bool,
}

fn draw_row(
    id: &ElementId,
    row: PointedRow,
    now: RowNow,
    hand: &Hand,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let p = palette(cx);
    let menu_open = row
        .menu
        .as_ref()
        .is_some_and(|menu| menu.read(cx).is_open());
    // The one row that is lit is the one that is pointed at: never one that came under a pointer at
    // rest, as a hover would be.
    let lit_id = part(id, "active");
    let lit = fade(lit_id.clone(), now.active, HOVER, window, cx);
    seen::note(&lit_id, lit);
    let ring_id = part(id, "ring");
    let by_keys = now.active && window.last_input_was_keyboard();
    let ring = fade(ring_id.clone(), by_keys, HOVER, window, cx);
    seen::note(&ring_id, ring);

    let picture_id = part(id, "picture");
    let come = fade(picture_id.clone(), row.picture.is_some(), PANEL, window, cx);
    seen::note(&picture_id, come);
    let mut place = div()
        .id(picture_id)
        .flex_none()
        .w(PICTURE.0)
        .h(PICTURE.1)
        .surface(Surface::new(Round::Small.or(px(5.))).fill(p.card2));
    let picture = row.picture.map(|source| {
        let mut picture = img(source)
            .size_full()
            .object_fit(ObjectFit::Cover)
            .opacity(come);
        // A clip is square: the picture has the corners of its place.
        picture.style().corner_radii = place.style().corner_radii.clone();
        picture
    });
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_lines(FontRole::Ui, 13., 18.)
                .medium()
                .text_color(p.text)
                .child(row.name.clone()),
        )
        .children(row.line.clone().map(|line| {
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_lines(FontRole::Ui, 11.5, 15.)
                .text_color(p.faint)
                .child(line)
        }));
    let check_id = part(id, "check");
    let checked = fade(check_id.clone(), now.current, PANEL, window, cx);
    seen::note(&check_id, checked);
    let check = div()
        .flex_none()
        .size(px(12.))
        .opacity(checked)
        .child(icon(Icon::Check).size(px(12.)).text_color(p.text));
    let trailing = row.trailing.map(|draw| draw(window, cx));

    let (button, context) = match row.menu.clone() {
        Some(menu) if menu.read(cx).has_button() => (Some(menu), None),
        menu => (None, menu),
    };
    let described = match (row.line, context.is_some()) {
        (Some(line), true) => Some(SharedString::from(format!("{line}. {MENU_HINT}"))),
        (None, true) => Some(MENU_HINT.into()),
        (line, false) => line,
    };
    let end = now.has_buttons.then(|| {
        div()
            .id(part(id, "end"))
            .flex_none()
            .w(look().sizes.icon_button)
            .opacity(if menu_open { 1.0 } else { lit })
            // The menu's clicks are its own, not the row's.
            .on_click(|_, _, cx| cx.stop_propagation())
            .children(button)
    });

    let mut element = div()
        .id(id.clone())
        .named(Role::ListBoxOption, row.name)
        .aria_selected(now.active || now.current)
        .toggled(now.current)
        .when(now.active, |d| d.aria_active_descendant())
        .when_some(described, |d, text| d.aria_description(text))
        .relative()
        .w_full()
        .min_h(ROW)
        .py(px(5.))
        .pl(px(5.))
        .pr(px(6.))
        .flex()
        .items_center()
        .gap(px(10.))
        .surface(Surface::new(Round::Control.or(px(6.))).fill(hover_over(&p).opacity(lit)));
    if let Some(index) = now.index.filter(|index| hand.found[*index]) {
        let (enter, choose) = (hand.clone(), hand.clone());
        element = element
            .cursor_pointer()
            .clicked(window, move |_, window, cx| {
                choose.close(Pointing::Chosen(index), window, cx)
            })
            .on_mouse_move(move |_, window, cx| {
                if enter.state.read(cx).moved {
                    enter.point(Some(index), true, window, cx);
                }
            });
        if let Some(menu) = row.menu {
            let (hand, asked) = (hand.clone(), menu.clone());
            element = element
                .cursor_pointer()
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    hand.point(Some(index), true, window, cx);
                    menu.update(cx, |menu, cx| {
                        menu.open_at(Some(event.position), window, cx)
                    });
                })
                .asked(
                    window,
                    AccessibleAction::ShowContextMenu,
                    move |window, cx| {
                        asked.update(cx, |menu, cx| menu.open_at(None, window, cx));
                    },
                );
        }
    }
    element
        .child(place.children(picture).test_support())
        .child(words)
        .children(trailing)
        .child(check)
        .children(end)
        // Where the list of a menu with no button hangs from when a key opens it.
        .children(context.map(|menu| div().absolute().left_0().bottom_0().child(menu)))
        .children((ring > 0.0).then(|| {
            div()
                .absolute()
                .inset_0()
                .surface(Surface::new(Round::Control.or(px(6.))).ring(p.ring_ink().opacity(ring)))
        }))
        .test_support()
        .into_any_element()
}
