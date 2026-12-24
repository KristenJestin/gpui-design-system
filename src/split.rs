//! `Split`: two panes and the line between them, which is dragged to change the size of one of
//! them: its width side by side, its height one above the other. The other pane takes what is
//! left.
//!
//! The size is the application's, given at each frame with a least and a most, and told of what
//! is asked by [`on_resize`](Split::on_resize): [`SplitChange::Changing`] while the line is
//! dragged or an arrow is held, then one [`SplitChange::Done`], which is what to keep. What is
//! asked never leaves the limits. A size given outside them (a window that became smaller) is
//! drawn within them and nothing is said, so that the application's own size is there again once
//! there is room. Should the most be under the least (no room for the least of both panes), the
//! least wins: the sized pane keeps it and the other one gives way.
//!
//! The line is as wide as the look's border, and what takes the pointer is wider, over both panes
//! and without moving them: the cursor says it. While it is dragged the pointer is followed
//! everywhere, nothing else of the window takes it, and a release outside of the window ends the
//! drag. Escape gives back the size from before.
//!
//! The line is one stop of the Tab key: the arrows move it by a step (Shift: ten), Home and End go
//! to the least and the most, and two clicks give the usual size back when there is one. A size
//! the hand did not drag (a key, two clicks, the application's own change) is reached over
//! [`PANEL`], or at once with reduced motion; a drag, and limits that change, are followed at once.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::accesskit::ActionData;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AccessibleAction, AnyElement, App, Bounds, Context, CursorStyle, DispatchPhase, ElementId,
    FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Orientation, ParentElement, Pixels, Point, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, deferred,
    div, px,
};

use crate::a11y::{Says as _, asked_where_placed};
use crate::color::mix;
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::layer;
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PANEL};
use crate::theme::palette;

/// How wide what takes the pointer is, around the line.
const GRAB: f32 = 9.;
/// What an arrow moves the line by, unless told; with Shift, [`LARGE`] times that.
const STEP: f32 = 10.;
const LARGE: f32 = 10.;

/// A change of the size asked for, with the size it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitChange {
    /// The line is still moving: dragged, or an arrow held.
    Changing(Pixels),
    /// Where it ended: what to keep.
    Done(Pixels),
}

impl SplitChange {
    pub fn size(self) -> Pixels {
        match self {
            Self::Changing(size) | Self::Done(size) => size,
        }
    }
}

/// Which pane the size is that of, and so how the two are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitPane {
    /// The one on the left, the two side by side.
    #[default]
    Left,
    /// The one on the right, the two side by side.
    Right,
    /// The one above, the two one above the other.
    Above,
    /// The one below, the two one above the other.
    Below,
}

impl SplitPane {
    fn stacked(self) -> bool {
        matches!(self, Self::Above | Self::Below)
    }

    /// Whether it comes after the line, which then grows it by going back.
    fn after(self) -> bool {
        matches!(self, Self::Right | Self::Below)
    }

    fn along(self, at: Point<Pixels>) -> f32 {
        f32::from(if self.stacked() { at.y } else { at.x })
    }

    /// What `key` does to the size, in steps.
    fn steps(self, key: &str) -> Option<f32> {
        let forth = match (self.stacked(), key) {
            (false, "right") | (true, "down") => 1.,
            (false, "left") | (true, "up") => -1.,
            _ => return None,
        };
        Some(if self.after() { -forth } else { forth })
    }
}

type OnResize = Rc<dyn Fn(SplitChange, &mut Window, &mut App) + 'static>;

#[derive(Clone, Copy)]
struct Limits {
    min: f32,
    max: f32,
}

impl Limits {
    /// The least wins over the most.
    fn fit(self, size: f32) -> f32 {
        size.min(self.max).max(self.min)
    }
}

#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    label: SharedString,
    size: Pixels,
    min: Pixels,
    max: Option<Pixels>,
    usual: Option<Pixels>,
    step: Pixels,
    sized: SplitPane,
    pane: Option<AnyElement>,
    rest: Option<AnyElement>,
    on_resize: Option<OnResize>,
}

impl Split {
    /// The split `id` whose sized pane is `size` wide (high, one above the other): its line
    /// `<id>-line`, what takes the pointer `<id>-handle`, its panes `<id>-pane` (the sized one)
    /// and `<id>-rest`. `label` is what an accessibility client calls the line: what it sizes.
    /// Give it a size: it fills what holds it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, size: Pixels) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size,
            min: px(0.),
            max: None,
            usual: None,
            step: px(STEP),
            sized: SplitPane::Left,
            pane: None,
            rest: None,
            on_resize: None,
        }
    }

    /// The pane the size is that of.
    pub fn pane(mut self, pane: impl IntoElement) -> Self {
        self.pane = Some(pane.into_any_element());
        self
    }

    /// The other pane, which takes what is left.
    pub fn rest(mut self, rest: impl IntoElement) -> Self {
        self.rest = Some(rest.into_any_element());
        self
    }

    /// Where the sized pane is: on the left unless told.
    pub fn sized(mut self, sized: SplitPane) -> Self {
        self.sized = sized;
        self
    }

    /// The least the sized pane can be (0 unless told).
    pub fn min(mut self, min: Pixels) -> Self {
        self.min = min;
        self
    }

    /// The most it can be: what the window has, less the least of the other pane.
    pub fn max(mut self, max: Pixels) -> Self {
        self.max = Some(max);
        self
    }

    /// The size two clicks on the line give back.
    pub fn usual(mut self, usual: Pixels) -> Self {
        self.usual = Some(usual);
        self
    }

    /// What an arrow adds or takes away (10 px unless told).
    pub fn step(mut self, step: Pixels) -> Self {
        self.step = step;
        self
    }

    pub fn on_resize(mut self, f: impl Fn(SplitChange, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }
}

struct Drag {
    /// Where the pointer was as it took the line, and the size then.
    from: f32,
    size: f32,
    /// What had the focus before the line took it for the drag.
    focus: Option<FocusHandle>,
    /// The last size asked for since, if any.
    asked: Option<f32>,
}

/// What the split remembers between frames.
struct State {
    focus: FocusHandle,
    /// The size the application gave last.
    given: f32,
    /// Where the line is drawn, on its way to where it is asked.
    at: Motion,
    limits: Limits,
    sized: SplitPane,
    step: f32,
    usual: Option<f32>,
    on_resize: Option<OnResize>,
    drag: Option<Drag>,
    /// An arrow asked for a size and its `Done` is still to come.
    going: bool,
    /// Where the split is in the window.
    frame: Rc<Cell<Bounds<Pixels>>>,
}

impl State {
    fn tell(&self, change: SplitChange, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(on_resize) = self.on_resize.clone() {
            on_resize(change, window, cx);
        }
    }

    /// The size as it stands: what the application gave, within the limits.
    fn size(&self) -> f32 {
        self.limits.fit(self.given)
    }

    /// Asks for `to` by a key or a client; whether it was another size.
    fn ask(&mut self, to: f32, done: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let to = self.limits.fit(to);
        if to == self.size() {
            return false;
        }
        self.going = !done;
        cx.notify();
        let change = if done {
            SplitChange::Done(px(to))
        } else {
            SplitChange::Changing(px(to))
        };
        self.tell(change, window, cx);
        // An application that keeps it gives it back on its next frame; until then, the next
        // step counts from it.
        self.given = to;
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.at.animate(to, PANEL, now, reduce);
        true
    }

    /// The arrows are let go.
    fn end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.going) {
            self.tell(SplitChange::Done(px(self.size())), window, cx);
        }
    }

    /// The hand is at `at`: the line goes with it.
    fn follow(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        let last = drag.asked.unwrap_or(drag.size);
        let gone = self.sized.along(at) - drag.from;
        let gone = if self.sized.after() { -gone } else { gone };
        let to = self.limits.fit(drag.size + gone);
        if to == last {
            return;
        }
        if let Some(drag) = &mut self.drag {
            drag.asked = Some(to);
        }
        self.hold(to);
        cx.notify();
        self.tell(SplitChange::Changing(px(to)), window, cx);
    }

    /// The line is at `to` with no way to go.
    fn hold(&mut self, to: f32) {
        self.given = to;
        self.at = Motion::settled(to);
    }

    fn take(&mut self, from: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.end(window, cx);
        let size = self.size();
        self.at = Motion::settled(size);
        let focus = window.focused(cx);
        window.focus(&self.focus, cx);
        self.drag = Some(Drag {
            from: self.sized.along(from),
            size,
            focus,
            asked: None,
        });
        cx.notify();
    }

    /// Ends the drag, giving the focus back.
    fn let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Drag> {
        let drag = self.drag.take()?;
        match &drag.focus {
            Some(focus) => window.focus(focus, cx),
            None => window.blur(cx),
        }
        cx.notify();
        Some(drag)
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(asked) = self.let_go(window, cx).and_then(|drag| drag.asked) {
            let size = self.limits.fit(asked);
            self.tell(SplitChange::Done(px(size)), window, cx);
        }
    }

    /// Escape during a drag: the size from before, reached as by a key.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.let_go(window, cx) else {
            return false;
        };
        if drag.asked.is_some() {
            self.ask(drag.size, true, window, cx);
        }
        true
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            return self.cancel(window, cx);
        }
        let modifiers = event.keystroke.modifiers;
        if self.drag.is_some() || modifiers.control || modifiers.alt || modifiers.platform {
            return false;
        }
        if let Some(steps) = self.sized.steps(key) {
            let large = if modifiers.shift { LARGE } else { 1. };
            self.ask(self.size() + steps * large * self.step, false, window, cx);
            return true;
        }
        let end = match key {
            "home" => self.limits.min,
            "end" if self.limits.max.is_finite() => self.limits.max,
            _ => return false,
        };
        self.ask(end, true, window, cx);
        true
    }
}

impl RenderOnce for Split {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let limits = Limits {
            min: f32::from(self.min).max(0.),
            max: self.max.map_or(f32::INFINITY, f32::from),
        };
        let given = f32::from(self.size);
        let sized = self.sized;
        let step = f32::from(self.step);
        let usual = self.usual.map(f32::from);
        let on_resize = self.on_resize;
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let state = window.use_keyed_state(part(&self.id, "split"), cx, |_, cx| State {
            focus: cx.focus_handle(),
            given,
            at: Motion::settled(limits.fit(given)),
            limits,
            sized,
            step,
            usual,
            on_resize: None,
            drag: None,
            going: false,
            frame: Rc::default(),
        });
        let (drawn, running, dragging, focus, frame) = state.update(cx, |state, _| {
            let before = state.size();
            let changed = state.given != given;
            state.given = given;
            state.limits = limits;
            state.sized = sized;
            state.step = step;
            state.usual = usual;
            state.on_resize = on_resize;
            let to = state.size();
            if changed && state.drag.is_none() {
                state.at.animate(to, PANEL, now, reduce);
            } else if to != before || state.drag.is_some() || reduce {
                state.at = Motion::settled(to);
            }
            (
                state.at.value(now),
                state.at.is_running(now),
                state.drag.is_some(),
                state.focus.clone().tab_stop(true),
                state.frame.clone(),
            )
        });
        if running {
            {
                eprintln!("raf {}:{}", file!(), line!());
                window.request_animation_frame();
            }
        }

        let stacked = sized.stacked();
        let border = look().border;
        let cursor = if stacked {
            CursorStyle::ResizeUpDown
        } else {
            CursorStyle::ResizeLeftRight
        };
        let pane = |name: &str, content: Option<AnyElement>| {
            div()
                .id(part(&self.id, name))
                .flex()
                .flex_col()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .children(content)
        };
        let first = pane("pane", self.pane)
            .flex_none()
            .map(|d| match stacked {
                true => d.w_full().h(px(drawn)),
                false => d.h_full().w(px(drawn)),
            })
            .test_support();
        let second = pane("rest", self.rest)
            .flex_1()
            .map(|d| match stacked {
                true => d.w_full(),
                false => d.h_full(),
            })
            .test_support();
        // The room the line takes between the two; it is drawn by the handle, over them.
        let room = div().flex_none().map(|d| match stacked {
            true => d.w_full().h(border),
            false => d.h_full().w(border),
        });
        let mut parts = vec![
            first.into_any_element(),
            room.into_any_element(),
            second.into_any_element(),
        ];
        if sized.after() {
            parts.reverse();
        }

        let line_id = part(&self.id, "line");
        let held = fade(part(&self.id, "held"), dragging, HOVER, window, cx);
        let (ring, ring_ink) = focus_ring(&self.id, &focus, window, cx);
        let grab = px(GRAB).max(border);
        let aside = px(drawn) - (grab - border) / 2.;
        let (keys, released, pressed) = (state.clone(), state.clone(), state.clone());
        let take = move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
            // The focus stays where it was, unless the line is dragged.
            window.prevent_default();
            cx.stop_propagation();
            pressed.update(cx, |state, cx| match state.usual {
                Some(usual) if event.click_count == 2 => {
                    state.ask(usual, true, window, cx);
                }
                _ => state.take(event.position, window, cx),
            });
        };
        let mut handle = div()
            .id(part(&self.id, "handle"))
            .named(Role::Splitter, self.label.clone())
            .aria_orientation(if stacked {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            })
            .aria_numeric_value(f64::from(limits.fit(given)))
            .aria_min_numeric_value(f64::from(limits.min))
            .aria_numeric_value_step(f64::from(step))
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .block_mouse_except_scroll()
            .map(|d| match (sized, stacked) {
                (SplitPane::Left, _) => d.top_0().bottom_0().left(aside).w(grab),
                (SplitPane::Right, _) => d.top_0().bottom_0().right(aside).w(grab),
                (SplitPane::Above, _) => d.left_0().right_0().top(aside).h(grab),
                (SplitPane::Below, _) => d.left_0().right_0().bottom(aside).h(grab),
            })
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, take)
            .on_key_down(move |event, window, cx| {
                if keys.update(cx, |state, cx| state.key(event, window, cx)) {
                    cx.stop_propagation();
                }
            })
            .on_key_up(move |_, window, cx| {
                released.update(cx, |state, cx| state.end(window, cx));
            });
        if limits.max.is_finite() {
            handle = handle.aria_max_numeric_value(f64::from(limits.fit(limits.max)));
        }
        for (action, steps) in [
            (AccessibleAction::Increment, 1.),
            (AccessibleAction::Decrement, -1.),
        ] {
            let state = state.clone();
            handle = handle.asked(window, action, move |window, cx| {
                state.update(cx, |state, cx| {
                    state.ask(state.size() + steps * state.step, true, window, cx);
                });
            });
        }
        let handle = {
            let state = state.clone();
            asked_where_placed(
                handle,
                window,
                AccessibleAction::SetValue,
                move |data, window, cx| {
                    let size = match data {
                        Some(ActionData::NumericValue(size)) => Some(*size),
                        Some(ActionData::Value(text)) => text.trim().parse().ok(),
                        _ => None,
                    };
                    if let Some(size) = size.filter(|size: &f64| size.is_finite()) {
                        state.update(cx, |state, cx| {
                            state.ask(size as f32, true, window, cx);
                        });
                    }
                },
            )
        };
        let handle = hoverable(handle, move |d, hover| {
            let on = hover.max(held);
            let ink = mix(p.line, p.mute, on);
            crate::seen::note(&line_id, on);
            crate::seen::note_colour(&line_id, ink);
            let line = div().id(line_id).bg(ink).map(|d| match stacked {
                true => d.w_full().h(border),
                false => d.h_full().w(border),
            });
            d.surface(Surface::new(px(4.)).line(ring_ink.opacity(ring)))
                .child(line.test_support())
        })
        .track_focus(Some(focus));

        // The pointer is followed at the window's level: the line is only where it was taken.
        let listening = {
            let state = state.clone();
            let seen = frame.clone();
            canvas(
                move |bounds, _, _| seen.set(bounds),
                move |_, _, window, _| {
                    if !dragging {
                        return;
                    }
                    window.set_window_cursor_style(cursor);
                    let moving = state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        moving.update(cx, |state, cx| {
                            // The button came up where nothing told of it.
                            if event.pressed_button != Some(MouseButton::Left) {
                                state.release(window, cx);
                            } else {
                                state.follow(event.position, window, cx);
                            }
                        });
                    });
                    let upping = state.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            upping.update(cx, |state, cx| {
                                state.follow(event.position, window, cx);
                                state.release(window, cx);
                            });
                        }
                    });
                },
            )
            .absolute()
            .size_full()
        };
        // Over the whole window while the line is held, so that nothing else takes the pointer.
        let sheet = dragging.then(|| {
            let origin = frame.get().origin;
            let window_size = window.viewport_size();
            deferred(
                div()
                    .id(part(&self.id, "sheet"))
                    .absolute()
                    .top(-origin.y)
                    .left(-origin.x)
                    .w(window_size.width)
                    .h(window_size.height)
                    .occlude()
                    .test_support(),
            )
            .with_priority(layer::DRAG)
        });

        div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .flex()
            .when(stacked, |d| d.flex_col())
            .overflow_hidden()
            .children(parts)
            .child(listening)
            .child(handle)
            .children(sheet)
            .test_support()
    }
}
