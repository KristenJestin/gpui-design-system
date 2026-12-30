//! `FollowFocus`: what a column scrolls, brought into sight as the Tab key goes through it. The
//! stop that has the focus is glided to over [`PANEL`] when it is out of sight, once for each time
//! the focus moves; a scroll of the user's stops the glide. A [`Modal`](crate::Modal) holds its
//! body in one; a column that scrolls by itself in a large dialog is wrapped in its own.
//!
//! GPUI says where nothing that has the focus is. Each stop of the kit says it as it is laid out
//! ([`stop`]), to the column it is in, which reads it once its content is laid out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, ScrollHandle, Styled, Window, canvas, point, px,
};

use crate::ids::part;
use crate::motion::{Motion, PANEL};
use crate::space;
use crate::through::Through;
use crate::tokens::lasting;

thread_local! {
    /// Where the stop that has the focus is, once it is laid out, until the column it is in is.
    static AT: Cell<Option<Stop>> = const { Cell::new(None) };
}

/// A stop that has the focus.
#[derive(Clone, Copy)]
struct Stop {
    bounds: Bounds<Pixels>,
    /// Its place in a list whose order it changes: it goes to another with the focus on it.
    place: Option<usize>,
}

/// Says where the element it is a child of is, while `focused`: drawn as nothing.
pub(crate) fn stop(focused: bool) -> Option<AnyElement> {
    stop_at(focused, None)
}

/// [`stop`] for one that is moved while it has the focus, by its `place`: it is followed there.
pub(crate) fn stop_at(focused: bool, place: Option<usize>) -> Option<AnyElement> {
    focused.then(|| {
        let said = move |bounds| AT.set(Some(Stop { bounds, place }));
        canvas(move |bounds, _, _| said(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0()
            .into_any_element()
    })
}

/// `element` laid out and drawn as it is, `f` told where the stop in it that has the focus is, if it
/// has one.
pub(crate) fn told_stop(
    element: impl IntoElement,
    f: impl FnOnce(Option<Bounds<Pixels>>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Through::new(element).prepaint(move |element, window, cx| {
        let around = AT.take();
        element.prepaint(window, cx);
        let stop = AT.get();
        f(stop.map(|stop| stop.bounds), window, cx);
        AT.set(stop.or(around));
    })
}

/// `element`, still without children, holds a stop of its owner's that says nothing of where it is
/// (a text field of gpui-kit): it is `element` that is brought into sight.
pub(crate) fn holds_stop<E: InteractiveElement + ParentElement>(
    element: E,
    id: ElementId,
    window: &mut Window,
    cx: &mut App,
) -> E {
    // On a page it would take the focus of a press meant for what holds it.
    if !crate::held::any(window, cx) {
        return element;
    }
    let focus = window
        .use_keyed_state(id, cx, |_, cx: &mut Context<FocusHandle>| cx.focus_handle())
        .read(cx)
        .clone();
    let within = focus.contains_focused(window, cx);
    element
        .track_focus(&focus)
        // It only knows what is in it: a press beside the field leaves the focus where it is.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .children(stop(within))
}

/// `column`, which `scroll` scrolls, laid out and drawn as it is.
#[derive(IntoElement)]
pub struct FollowFocus {
    id: ElementId,
    scroll: ScrollHandle,
    column: AnyElement,
}

impl FollowFocus {
    /// `column` is the element that tracks `scroll`, `id` its own.
    pub fn new(id: impl Into<ElementId>, scroll: &ScrollHandle, column: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            scroll: scroll.clone(),
            column: column.into_any_element(),
        }
    }
}

/// A column on its way to what it shows: the stop that has the focus, a line that was found.
pub(crate) struct Glide {
    /// What had the focus when the column was last laid out, and its place.
    focus: Option<FocusHandle>,
    place: Option<usize>,
    /// The focus moved, and where it went was not said yet.
    waits: bool,
    running: bool,
    motion: Motion,
    from: Pixels,
    /// Where it last put the column: anywhere else, the user scrolled.
    at: Pixels,
    to: Pixels,
    /// What it goes to is still on its own way, or what it is in unfolds: until when it is looked at,
    /// and for how many frames at least.
    until: Option<Instant>,
    frames: usize,
}

impl Glide {
    pub(crate) fn new() -> Self {
        Self {
            focus: None,
            place: None,
            waits: false,
            running: false,
            motion: Motion::settled(1.0),
            from: px(0.),
            at: px(0.),
            to: px(0.),
            until: None,
            frames: 0,
        }
    }

    /// Moves the column on, and says whether another frame is needed.
    pub(crate) fn step(&mut self, scroll: &ScrollHandle, cx: &App) -> bool {
        let here = scroll.offset();
        if !self.running {
            return false;
        }
        if (here.y - self.at).abs() > px(1.) {
            // The user has it.
            (self.running, self.until, self.frames) = (false, None, 0);
            return false;
        }
        let now = cx.background_executor().now();
        let before = self.at;
        self.at = self.from + (self.to - self.from) * self.motion.value(now);
        scroll.set_offset(point(here.x, self.at));
        // The layout that follows may still move its end: it is over once a frame changed nothing.
        self.running = self.motion.is_running(now) || self.at != before;
        self.running
    }

    fn start(&mut self, here: Pixels, cx: &App) {
        (self.from, self.at, self.running) = (here, here, true);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.motion
            .play(0.0, 1.0, Duration::ZERO, PANEL, now, reduce);
    }

    /// What it goes to may not be where it ends for as long as a panel moves: [`aim`](Self::aim) is
    /// then told of it in each layout.
    pub(crate) fn watch(&mut self, cx: &App) {
        let now = cx.background_executor().now();
        self.until = (!cx.reduce_motion()).then(|| now + lasting(PANEL));
        (self.frames, self.running) = (3, false);
    }

    /// The column is laid out, and what is watched is shown at the offset `to` now: the column goes
    /// there. Whether another frame is needed.
    pub(crate) fn aim(&mut self, to: Pixels, scroll: &ScrollHandle, cx: &App) -> bool {
        self.to = to;
        let here = scroll.offset().y;
        let watched = self.is_watching();
        self.frames = self.frames.saturating_sub(1);
        let now = cx.background_executor().now();
        self.until = self.until.filter(|until| now < *until);
        if watched && !self.running && (to - here).abs() > px(0.5) {
            self.start(here, cx);
        }
        self.running || self.is_watching()
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    fn is_watching(&self) -> bool {
        self.frames > 0 || self.until.is_some()
    }

    /// The column is laid out, `stop` being the one in it that has the focus. Whether another frame
    /// is needed.
    fn look(
        &mut self,
        stop: Option<Stop>,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &App,
    ) -> bool {
        let focus = window.focused(cx);
        if focus != self.focus {
            (self.focus, self.waits, self.running) = (focus, true, false);
            (self.until, self.frames) = (None, 0);
            self.place = stop.and_then(|stop| stop.place);
        } else if let Some(stop) = stop
            && stop.place != self.place
        {
            self.place = stop.place;
            self.watch(cx);
        }
        let looks = self.waits || self.running || self.is_watching();
        let Some(stop) = stop.filter(|_| looks) else {
            return false;
        };
        // One that unfolds moves its own end.
        let to = in_sight(stop.bounds, scroll, window.last_input_was_keyboard());
        if self.is_watching() {
            self.waits = false;
            return self.aim(to, scroll, cx);
        }
        self.to = to;
        let here = scroll.offset().y;
        if !std::mem::take(&mut self.waits) || to == here {
            return false;
        }
        self.start(here, cx);
        true
    }
}

/// The offset that shows `stop`, the closest to the one now.
fn in_sight(stop: Bounds<Pixels>, scroll: &ScrollHandle, keyboard: bool) -> Pixels {
    let (view, here) = (scroll.bounds(), scroll.offset().y);
    // What is pressed never moves under the pointer.
    if !keyboard && view.intersects(&stop) {
        return here;
    }
    let first = view.top() - stop.top() + space::LG;
    let last = view.bottom() - stop.bottom() - space::LG;
    // One taller than the column shows its start.
    let by = px(0.).min(last).max(first);
    (here + by).clamp(-scroll.max_offset().y.max(px(0.)), px(0.))
}

impl RenderOnce for FollowFocus {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let glide = window
            .use_keyed_state(part(&self.id, "follow"), cx, |_, _| {
                Rc::new(RefCell::new(Glide::new()))
            })
            .read(cx)
            .clone();
        let scroll = self.scroll;
        if glide.borrow_mut().step(&scroll, cx) {
            window.request_animation_frame();
        }
        Through::new(self.column).prepaint(move |column, window, cx| {
            let around = AT.take();
            column.prepaint(window, cx);
            let stop = AT.get();
            if glide.borrow_mut().look(stop, &scroll, window, cx) {
                window.request_animation_frame();
            }
            // A column in a column: the one around follows too.
            AT.set(stop.or(around));
        })
    }
}
