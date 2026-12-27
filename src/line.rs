//! A line that is carried: taken by the pointer and followed everywhere, moved by the keys and by
//! an accessibility client, within a least and a most. [`Split`](crate::Split) and
//! [`Curtain`](crate::Curtain) draw it each their way; what it does is here.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::accesskit::ActionData;
use gpui_kit::{
    AccessibleAction, AnyElement, App, Bounds, Context, CursorStyle, DispatchPhase, Div, ElementId,
    Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Stateful, Styled, TestSupportExt,
    Window, canvas, deferred, div,
};

use crate::a11y::{Says as _, asked_where_placed};
use crate::layer;
use crate::motion::{Motion, PANEL};
use crate::split::SplitPane;

/// What Shift makes of an arrow, in steps.
const LARGE: f32 = 10.;

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub min: f32,
    pub max: f32,
}

impl Limits {
    /// The least wins over the most.
    pub fn fit(self, value: f32) -> f32 {
        value.min(self.max).max(self.min)
    }
}

/// What is told of the value asked for, and whether it is where it ended.
pub(crate) type OnAsk = Rc<dyn Fn(f32, bool, &mut Window, &mut App) + 'static>;

/// What the line is, as given at each frame.
pub(crate) struct Given {
    pub value: f32,
    pub limits: Limits,
    /// What an arrow adds or takes away.
    pub step: f32,
    /// What two clicks give back.
    pub usual: Option<f32>,
    /// Which way it goes, and which way grows the value.
    pub axis: SplitPane,
    /// The value is a share of the width the line is in, not pixels.
    pub share: bool,
    pub on_ask: Option<OnAsk>,
}

struct Drag {
    /// Where the pointer was as it took the line, and the value then.
    from: f32,
    value: f32,
    /// What had the focus before the line took it for the drag.
    focus: Option<FocusHandle>,
    /// The last value asked for since, if any.
    asked: Option<f32>,
}

/// What the line remembers between frames.
pub(crate) struct Line {
    focus: FocusHandle,
    given: Given,
    /// Where the line is drawn, on its way to where it is asked.
    at: Motion,
    drag: Option<Drag>,
    /// An arrow asked for a value and its `Done` is still to come.
    going: bool,
    /// Where what holds the line is in the window.
    frame: Rc<Cell<Bounds<Pixels>>>,
}

/// The line as this frame draws it.
pub(crate) struct Drawn {
    pub line: Entity<Line>,
    pub at: f32,
    pub dragging: bool,
    pub focus: FocusHandle,
    pub frame: Rc<Cell<Bounds<Pixels>>>,
}

impl Line {
    /// The line kept under `key`, brought to what is `given` now.
    pub fn keep(key: ElementId, given: Given, window: &mut Window, cx: &mut App) -> Drawn {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let at = given.limits.fit(given.value);
        let first = Given {
            on_ask: None,
            ..given
        };
        let line = window.use_keyed_state(key, cx, |window, cx| {
            // The state goes with the line: one no longer drawn ends what was going on.
            cx.on_release_in(window, |line: &mut Line, window, cx| {
                line.end(window, cx);
                if let Some(asked) = line.drag.take().and_then(|drag| drag.asked) {
                    line.tell(line.given.limits.fit(asked), true, window, cx);
                }
            })
            .detach();
            Line {
                focus: cx.focus_handle(),
                given: first,
                at: Motion::settled(at),
                drag: None,
                going: false,
                frame: Rc::default(),
            }
        });
        let (at, running, dragging, focus, frame) = line.update(cx, |line, _| {
            let before = line.value();
            let changed = line.given.value != given.value;
            line.given = given;
            let to = line.value();
            if changed && line.drag.is_none() {
                line.at.animate(to, PANEL, now, reduce);
            } else if to != before || line.drag.is_some() || reduce {
                line.at = Motion::settled(to);
            }
            (
                line.at.value(now),
                line.at.is_running(now),
                line.drag.is_some(),
                line.focus.clone().tab_stop(true),
                line.frame.clone(),
            )
        });
        if running {
            window.request_animation_frame();
        }
        Drawn {
            line,
            at,
            dragging,
            focus,
            frame,
        }
    }

    fn tell(&self, value: f32, done: bool, window: &mut Window, cx: &mut App) {
        if let Some(on_ask) = self.given.on_ask.clone() {
            on_ask(value, done, window, cx);
        }
    }

    /// The value as it stands: what the application gave, within the limits.
    fn value(&self) -> f32 {
        self.given.limits.fit(self.given.value)
    }

    /// Asks for `to` by a key or a client; whether it was another value.
    fn ask(&mut self, to: f32, done: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let to = self.given.limits.fit(to);
        if to == self.value() {
            return false;
        }
        self.going = !done;
        cx.notify();
        self.tell(to, done, window, cx);
        // An application that keeps it gives it back on its next frame; until then, the next
        // step counts from it.
        self.given.value = to;
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.at.animate(to, PANEL, now, reduce);
        true
    }

    /// The arrows are let go.
    fn end(&mut self, window: &mut Window, cx: &mut App) {
        if std::mem::take(&mut self.going) {
            self.tell(self.value(), true, window, cx);
        }
    }

    /// The hand is at `at`: the line goes with it.
    fn follow(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        let last = drag.asked.unwrap_or(drag.value);
        let gone = self.given.axis.along(at) - drag.from;
        let gone = if self.given.axis.after() { -gone } else { gone };
        let gone = match self.given.share {
            true => gone / f32::from(self.frame.get().size.width).max(1.),
            false => gone,
        };
        let to = self.given.limits.fit(drag.value + gone);
        if to == last {
            return;
        }
        if let Some(drag) = &mut self.drag {
            drag.asked = Some(to);
        }
        // The line is there with no way to go.
        self.given.value = to;
        self.at = Motion::settled(to);
        cx.notify();
        self.tell(to, false, window, cx);
    }

    fn take(&mut self, from: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.end(window, cx);
        let value = self.value();
        self.at = Motion::settled(value);
        let focus = window.focused(cx);
        window.focus(&self.focus, cx);
        self.drag = Some(Drag {
            from: self.given.axis.along(from),
            value,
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
            self.tell(self.given.limits.fit(asked), true, window, cx);
        }
    }

    /// Escape during a drag: the value from before, reached as by a key.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.let_go(window, cx) else {
            return false;
        };
        if drag.asked.is_some() {
            self.ask(drag.value, true, window, cx);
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
        if let Some(steps) = self.given.axis.steps(key) {
            let large = if modifiers.shift { LARGE } else { 1. };
            let to = self.value() + steps * large * self.given.step;
            self.ask(to, false, window, cx);
            return true;
        }
        let end = match key {
            "home" => self.given.limits.min,
            "end" if self.given.limits.max.is_finite() => self.given.limits.max,
            _ => return false,
        };
        self.ask(end, true, window, cx);
        true
    }
}

/// Gives `handle`, what takes the pointer around the line, everything that moves it: the press
/// and its two clicks, the keys, and what an accessibility client asks. A client counts `unit`
/// for a value of 1 (a share is said as a percentage).
pub(crate) fn wired(
    handle: Stateful<Div>,
    line: &Entity<Line>,
    unit: f32,
    window: &mut Window,
) -> Stateful<Div> {
    let (keys, released, pressed) = (line.clone(), line.clone(), line.clone());
    let take = move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
        // The focus stays where it was, unless the line is dragged.
        window.prevent_default();
        cx.stop_propagation();
        pressed.update(cx, |line, cx| match line.given.usual {
            Some(usual) if event.click_count == 2 => {
                line.ask(usual, true, window, cx);
            }
            _ => line.take(event.position, window, cx),
        });
    };
    let mut handle = handle
        .block_mouse_except_scroll()
        .on_mouse_down(MouseButton::Left, take)
        .on_key_down(move |event, window, cx| {
            if keys.update(cx, |line, cx| line.key(event, window, cx)) {
                cx.stop_propagation();
            }
        })
        .on_key_up(move |_, window, cx| {
            released.update(cx, |line, cx| line.end(window, cx));
        });
    for (action, steps) in [
        (AccessibleAction::Increment, 1.),
        (AccessibleAction::Decrement, -1.),
    ] {
        let line = line.clone();
        handle = handle.asked(window, action, move |window, cx| {
            line.update(cx, |line, cx| {
                line.ask(line.value() + steps * line.given.step, true, window, cx);
            });
        });
    }
    let line = line.clone();
    asked_where_placed(
        handle,
        window,
        AccessibleAction::SetValue,
        move |data, window, cx| {
            let said = match data {
                Some(ActionData::NumericValue(said)) => Some(*said),
                Some(ActionData::Value(text)) => text.trim().parse().ok(),
                _ => None,
            };
            if let Some(said) = said.filter(|said: &f64| said.is_finite()) {
                line.update(cx, |line, cx| {
                    line.ask(said as f32 / unit, true, window, cx);
                });
            }
        },
    )
}

/// The canvas, laid over what holds the line, which says where that is and, while the line is
/// held, follows the pointer at the window's level: the line is only where it was taken.
pub(crate) fn followed(drawn: &Drawn, cursor: CursorStyle) -> impl IntoElement + use<> {
    let (line, seen, dragging) = (drawn.line.clone(), drawn.frame.clone(), drawn.dragging);
    canvas(
        move |bounds, _, _| seen.set(bounds),
        move |_, _, window, _| {
            // The release is heard whatever was painted: a press and its release can both
            // come before the next paint.
            let upping = line.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    upping.update(cx, |line, cx| {
                        line.follow(event.position, window, cx);
                        line.release(window, cx);
                    });
                }
            });
            if !dragging {
                return;
            }
            window.set_window_cursor_style(cursor);
            let moving = line.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                moving.update(cx, |line, cx| {
                    // The button came up where nothing told of it.
                    if event.pressed_button != Some(MouseButton::Left) {
                        line.release(window, cx);
                    } else {
                        line.follow(event.position, window, cx);
                    }
                });
            });
        },
    )
    .absolute()
    .size_full()
}

/// Over the whole window while the line is held, so that nothing else takes the pointer.
pub(crate) fn sheet(id: ElementId, drawn: &Drawn, window: &Window) -> Option<AnyElement> {
    drawn.dragging.then(|| {
        let origin = drawn.frame.get().origin;
        let window_size = window.viewport_size();
        deferred(
            div()
                .id(id)
                .absolute()
                .top(-origin.y)
                .left(-origin.x)
                .w(window_size.width)
                .h(window_size.height)
                .occlude()
                .test_support(),
        )
        .with_priority(layer::DRAG)
        .into_any_element()
    })
}
