//! `Face`: round eyes on a chosen head, whose expression follows a state. Each expression draws
//! at each size; a change animates; with reduced motion it cross-fades between stills; a still
//! face is at rest once its change is over, an alive one keeps its idle life; a new head morphs
//! from the old. On GPUI's test platform. The geometry (nothing leaves the head, the glints, the
//! prototype's numbers) is held by the unit tests of `src/face`.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::color::hex;
use gpui_design_system::face::{Expression, Face, FaceSize, Head};
use gpui_design_system::seen::{colour, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, Hsla, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

const SIZES: [(FaceSize, f32); 4] = [
    (FaceSize::Tiny, 16.),
    (FaceSize::Small, 22.),
    (FaceSize::Medium, 40.),
    (FaceSize::Large, 128.),
];

struct Faced {
    head: Head,
    expression: Expression,
    alive: bool,
}

impl Render for Faced {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let face = Face::new("face", self.head, teal(), self.expression).size(FaceSize::Medium);
        div()
            .p(px(10.))
            .child(if self.alive { face.alive() } else { face })
    }
}

fn teal() -> Hsla {
    hex(0x2ec4b6)
}

fn faced(
    expression: Expression,
    alive: bool,
    reduce: bool,
    cx: &mut TestAppContext,
) -> (Entity<Faced>, &mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let (view, cx) = cx.add_window_view(move |_, _| Faced {
        head: Head::Squircle,
        expression,
        alive,
    });
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn show(view: &Entity<Faced>, expression: Expression, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |faced, cx| {
            faced.expression = expression;
            cx.notify();
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn progress() -> f32 {
    seen("face").expect("the face was drawn")
}

/// How many of `steps` frames of 16 ms asked for another frame.
fn frames_asked(steps: usize, cx: &mut VisualTestContext) -> usize {
    let mut asked = 0;
    for _ in 0..steps {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        if pending_frames(cx) > 0 {
            asked += 1;
        }
    }
    asked
}

struct Every;

impl Render for Every {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .children(SIZES.map(|(face_size, side)| {
                div().flex().children(Expression::ALL.map(|expression| {
                    Face::new(
                        format!("face-{side}-{}", expression.name()),
                        Head::Egg,
                        teal(),
                        expression,
                    )
                    .size(face_size)
                }))
            }))
    }
}

#[gpui_kit::test]
fn each_expression_draws_at_each_size(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Every);
    cx.simulate_resize(size(px(1600.), px(800.)));
    cx.update(|window, cx| window.render_frame(cx));
    for (_, side) in SIZES {
        for expression in Expression::ALL {
            let id = format!("face-{side}-{}", expression.name());
            let bounds = cx
                .update(|window, _| window.try_find(id.clone()).map(|found| found.bounds()))
                .unwrap_or_else(|| panic!("{id} is drawn"));
            assert_eq!(
                (bounds.size.width, bounds.size.height),
                (px(side), px(side)),
                "{id} is a square of its size"
            );
            assert_eq!(seen(id.clone()), Some(1.0), "{id} is simply there");
            assert!(
                colour(format!("{id}-head")).is_some(),
                "{id} painted its head"
            );
        }
    }
}

#[gpui_kit::test]
fn a_change_animates(cx: &mut TestAppContext) {
    let (view, cx) = faced(Expression::Thinking, false, false, cx);
    assert_eq!(progress(), 1.0, "a first expression is simply there");
    assert_eq!(pending_frames(cx), 0, "it did not start from nothing");

    show(&view, Expression::Done, cx);
    advance(cx, Duration::from_millis(200));
    let partway = progress();
    assert!(0.0 < partway && partway < 1.0, "partway: {partway}");
    assert!(pending_frames(cx) > 0, "frames while it changes");

    advance(cx, Duration::from_millis(1500));
    assert_eq!(progress(), 1.0, "there once the change is over");
}

#[gpui_kit::test]
fn the_offline_head_is_greyed(cx: &mut TestAppContext) {
    let (view, cx) = faced(Expression::Thinking, false, false, cx);
    let lively = colour("face-head").expect("a head");
    show(&view, Expression::Offline, cx);
    advance(cx, Duration::from_millis(2000));
    let offline = colour("face-head").expect("a head");
    assert!(
        offline.s < lively.s * 0.5,
        "offline is grey: {offline:?} from {lively:?}"
    );
    assert!(offline.a < 0.6, "and dim: {offline:?}");
}

#[gpui_kit::test]
fn reduced_motion_jumps_or_cross_fades(cx: &mut TestAppContext) {
    let (view, cx) = faced(Expression::Thinking, true, true, cx);
    assert_eq!(seen("face-fade"), Some(1.0), "nothing to fade from");
    assert_eq!(pending_frames(cx), 0, "no idle life with reduced motion");

    show(&view, Expression::Error, cx);
    assert_eq!(progress(), 1.0, "the new expression is a still, at once");
    advance(cx, Duration::from_millis(200));
    let fading = seen("face-fade").expect("a cross-fade");
    assert!(0.0 < fading && fading < 1.0, "cross-fading: {fading}");

    advance(cx, Duration::from_millis(400));
    assert_eq!(seen("face-fade"), Some(1.0));
    assert_eq!(pending_frames(cx), 0, "at rest once faded");
    assert_eq!(frames_asked(300, cx), 0, "and no blink, no life after");
}

#[gpui_kit::test]
fn a_still_face_is_at_rest_after_its_change(cx: &mut TestAppContext) {
    // Asleep never blinks: once asleep, a still face asks for no frame at all.
    let (view, cx) = faced(Expression::Thinking, false, false, cx);
    show(&view, Expression::Asleep, cx);
    advance(cx, Duration::from_millis(1700));
    assert_eq!(progress(), 1.0);
    assert_eq!(pending_frames(cx), 0, "at rest after its change");
    assert_eq!(frames_asked(400, cx), 0, "and stays at rest");

    // Thinking blinks: frames only for the blinks, which still come.
    show(&view, Expression::Thinking, cx);
    advance(cx, Duration::from_millis(1000));
    let mut blinked = 0.0f32;
    let mut asked = 0;
    let steps = 600;
    for _ in 0..steps {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        if pending_frames(cx) > 0 {
            asked += 1;
        }
        blinked = blinked.max(seen("face-blink").unwrap_or(0.0));
    }
    assert!(blinked > 0.9, "a still face still blinks: {blinked}");
    assert!(
        asked < steps / 4,
        "frames only while it blinks: {asked} of {steps}"
    );
}

#[gpui_kit::test]
fn an_alive_face_keeps_its_idle_life(cx: &mut TestAppContext) {
    let (_, cx) = faced(Expression::Asleep, true, false, cx);
    assert_eq!(frames_asked(120, cx), 120, "it breathes on every frame");
}

#[gpui_kit::test]
fn a_still_face_loading_keeps_its_wave(cx: &mut TestAppContext) {
    let (_, cx) = faced(Expression::Loading, false, false, cx);
    assert_eq!(frames_asked(120, cx), 120, "loading is the indicator");
}

#[gpui_kit::test]
fn a_new_head_morphs_from_the_old(cx: &mut TestAppContext) {
    let (view, cx) = faced(Expression::Busy, false, false, cx);
    assert_eq!(seen("face-head"), Some(1.0));
    cx.update(|_, cx| {
        view.update(cx, |faced, cx| {
            faced.head = Head::Cloud;
            cx.notify();
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, Duration::from_millis(200));
    let morphing = seen("face-head").expect("a head");
    assert!(0.0 < morphing && morphing < 1.0, "morphing: {morphing}");
    advance(cx, Duration::from_millis(400));
    assert_eq!(seen("face-head"), Some(1.0));
}
