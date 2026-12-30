//! `FollowFocus`: what a column scrolls, brought into sight as the Tab key goes through it. The
//! stop that has the focus is glided to over [`PANEL`] when it is out of sight, once for each time
//! the focus moves; a scroll of the user's stops the glide. A [`Modal`](crate::Modal) holds its
//! body in one; a column that scrolls by itself in a large dialog is wrapped in its own.
//!
//! GPUI says where nothing that has the focus is. Each stop of the kit says it as it is laid out
//! ([`stop`]), to the column it is in, which reads it once its content is laid out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, ScrollHandle, Styled, Window, canvas, point, px,
};

use crate::ids::part;
use crate::motion::{Motion, PANEL};
use crate::space;
use crate::through::Through;

thread_local! {
    /// Where the stop that has the focus is, once it is laid out, until the column it is in is.
    static AT: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
}

/// Says where the element it is a child of is, while `focused`: drawn as nothing.
pub(crate) fn stop(focused: bool) -> Option<AnyElement> {
    focused.then(|| {
        canvas(|bounds, _, _| AT.set(Some(bounds)), |_, _, _, _| {})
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
        f(stop, window, cx);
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
    /// What had the focus when the column was last laid out.
    focus: Option<FocusHandle>,
    /// The focus moved, and where it went was not said yet.
    waits: bool,
    running: bool,
    motion: Motion,
    from: Pixels,
    /// Where it last put the column: anywhere else, the user scrolled.
    at: Pixels,
    to: Pixels,
}

impl Glide {
    pub(crate) fn new() -> Self {
        Self {
            focus: None,
            waits: false,
            running: false,
            motion: Motion::settled(1.0),
            from: px(0.),
            at: px(0.),
            to: px(0.),
        }
    }

    /// Moves the column on, and says whether another frame is needed.
    pub(crate) fn step(&mut self, scroll: &ScrollHandle, cx: &App) -> bool {
        let here = scroll.offset();
        if !self.running || (here.y - self.at).abs() > px(1.) {
            self.running = false;
            return false;
        }
        let now = cx.background_executor().now();
        self.at = self.from + (self.to - self.from) * self.motion.value(now);
        scroll.set_offset(point(here.x, self.at));
        self.running = self.motion.is_running(now);
        self.running
    }

    /// The column is laid out, `stop` being where the stop in it that has the focus is. Whether it
    /// starts to move.
    fn look(
        &mut self,
        stop: Option<Bounds<Pixels>>,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &App,
    ) -> bool {
        let focus = window.focused(cx);
        if focus != self.focus {
            (self.focus, self.waits, self.running) = (focus, true, false);
        }
        let Some(stop) = stop.filter(|_| self.waits || self.running) else {
            return false;
        };
        // One that unfolds moves its own end.
        let to = in_sight(stop, scroll, window.last_input_was_keyboard());
        let starts = std::mem::take(&mut self.waits);
        self.toward(to, starts, scroll, cx)
    }

    /// Goes to the offset `to`, from where the column is when it `starts`; one on its way follows it.
    /// Whether it starts to move.
    pub(crate) fn toward(
        &mut self,
        to: Pixels,
        starts: bool,
        scroll: &ScrollHandle,
        cx: &App,
    ) -> bool {
        self.to = to;
        if !starts {
            return false;
        }
        let here = scroll.offset().y;
        if self.to == here {
            return false;
        }
        (self.from, self.at, self.running) = (here, here, true);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.motion
            .play(0.0, 1.0, Duration::ZERO, PANEL, now, reduce);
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
