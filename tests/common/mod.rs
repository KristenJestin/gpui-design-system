//! What the scenario suites share: the kit initialised, and ways to count frames.
#![allow(dead_code)]

pub mod subpage;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestEventExt as _;
use gpui_kit::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    TestAppContext, VisualTestContext,
};

/// Initialises the kit for an application with its own look and no desktop source.
pub fn init(cx: &mut TestAppContext) {
    init_as(gpui_design_system::Identity::new("Kit"), cx);
}

/// [`init`] for the application `identity`.
pub fn init_as(identity: gpui_design_system::Identity, cx: &mut TestAppContext) {
    cx.update(|cx| gpui_design_system::init(identity, cx));
    cx.run_until_parked();
}

/// [`init`], the kit drawn in `look`.
pub fn init_look(look: gpui_design_system::Look, cx: &mut TestAppContext) {
    let identity = gpui_design_system::Identity::new("Kit");
    cx.update(|cx| gpui_design_system::init_with(identity, look, cx));
    cx.run_until_parked();
}

/// [`init_look`], its type set by `typeset`.
pub fn init_typeset(
    look: gpui_design_system::Look,
    typeset: gpui_design_system::Typeset,
    cx: &mut TestAppContext,
) {
    let identity = gpui_design_system::Identity::new("Kit");
    cx.update(|cx| gpui_design_system::init_with_typeset(identity, look, typeset, cx));
    cx.run_until_parked();
}

/// Counts every time `entity` asks to be redrawn: a timer tick, a state change, an animation
/// frame all go through `notify`.
pub fn count_redraws<T: 'static>(
    entity: &Entity<T>,
    cx: &mut VisualTestContext,
) -> Rc<Cell<usize>> {
    let count = Rc::new(Cell::new(0));
    let seen = count.clone();
    cx.update(|_, cx| {
        cx.observe(entity, move |_, _| seen.set(seen.get() + 1))
            .detach();
    });
    count
}

pub fn advance(cx: &mut VisualTestContext, by: Duration) {
    let step = Duration::from_millis(16);
    let mut gone = Duration::ZERO;
    while gone < by {
        cx.executor().advance_clock(step);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        gone += step;
    }
}

pub fn pending_frames(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| window.simulate_next_frame(cx))
}

/// A press at `from` and a release at `to` in one update: nothing is painted between the two, as
/// for a click shorter than a frame.
pub fn flick(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.pointer_move(from, None, cx);
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position: to,
            modifiers: Modifiers::default(),
            click_count: 1,
        };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    });
}
