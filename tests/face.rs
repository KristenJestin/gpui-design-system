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
    Context, Entity, Hsla, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px, size,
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

/// Each face of `ids`, still or alive, thinking.
struct Pair {
    ids: [&'static str; 2],
    alive: bool,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let alive = self.alive;
        div().flex().children(self.ids.map(|id| {
            let face = Face::new(id, Head::Circle, teal(), Expression::Thinking);
            if alive { face.alive() } else { face }
        }))
    }
}

/// Steps of 16 ms over `steps`: whether each asked for a frame, and what `read` saw after it.
fn watch(steps: usize, read: impl Fn() -> f32, cx: &mut VisualTestContext) -> Vec<(bool, f32)> {
    (0..steps)
        .map(|_| {
            cx.executor().advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            let asked = pending_frames(cx) > 0;
            (asked, read())
        })
        .collect()
}

/// When each blink began, in steps: where the lid leaves 0.
fn blink_starts(seen_lids: &[(bool, f32)]) -> Vec<usize> {
    (1..seen_lids.len())
        .filter(|&i| seen_lids[i].1 > 0.0 && seen_lids[i - 1].1 == 0.0)
        .collect()
}

#[gpui_kit::test]
fn blinks_happen_at_irregular_intervals(cx: &mut TestAppContext) {
    let (_, cx) = faced(Expression::Thinking, false, false, cx);
    // A minute of a still face.
    let lids = watch(3750, || seen("face-blink").unwrap_or(0.0), cx);
    let starts = blink_starts(&lids);
    assert!(starts.len() >= 8, "it blinks: {starts:?}");
    let gaps: Vec<usize> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    let (shortest, longest) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
    assert!(
        longest - shortest > 60,
        "never on a beat: gaps of {gaps:?} steps"
    );
}

#[gpui_kit::test]
fn a_still_face_draws_no_frame_between_blinks(cx: &mut TestAppContext) {
    let (_, cx) = faced(Expression::Thinking, false, false, cx);
    let lids = watch(3750, || seen("face-blink").unwrap_or(0.0), cx);
    assert!(!blink_starts(&lids).is_empty(), "it blinks");
    for (i, (asked, _)) in lids.iter().enumerate() {
        // A blink asks for the frame that starts it and the one that ends it, and a double
        // blink for the 120 ms (8 frames) between its two.
        let blinking = lids[i.saturating_sub(8)..(i + 3).min(lids.len())]
            .iter()
            .any(|(_, lid)| *lid > 0.0);
        assert!(
            !asked || blinking,
            "a frame asked at step {i}, out of a blink"
        );
    }
}

#[gpui_kit::test]
fn two_faces_seeded_differently_are_not_in_step(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Pair {
        ids: ["one", "two"],
        alive: true,
    });
    cx.update(|window, cx| window.render_frame(cx));
    let both = || {
        let read = |id: &'static str| seen(id).unwrap_or(f32::NAN);
        (
            read("one-tilt"),
            read("two-tilt"),
            read("one-blink"),
            read("two-blink"),
        )
    };
    let mut tilts = Vec::new();
    let mut blinks = (Vec::new(), Vec::new());
    for i in 0..1250 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        cx.update(|window, cx| window.simulate_next_frame(cx));
        let (one, two, blink_one, blink_two) = both();
        if i % 25 == 0 {
            tilts.push((one, two));
        }
        blinks.0.push((false, blink_one));
        blinks.1.push((false, blink_two));
    }
    assert!(
        tilts
            .iter()
            .all(|(one, two)| one.is_finite() && two.is_finite()),
        "each notes its tilt"
    );
    let apart = tilts
        .iter()
        .filter(|(one, two)| (one - two).abs() > 0.05)
        .count();
    assert!(
        apart > tilts.len() * 3 / 4,
        "the heads move apart: {tilts:?}"
    );
    let one_tilts: Vec<f32> = tilts.iter().map(|t| t.0).collect();
    let swing = one_tilts.iter().fold(f32::MIN, |a, &b| a.max(b))
        - one_tilts.iter().fold(f32::MAX, |a, &b| a.min(b));
    assert!(swing > 0.5, "a head moves: {swing}");
    assert_ne!(
        blink_starts(&blinks.0),
        blink_starts(&blinks.1),
        "nor blink together"
    );
}

/// A row of a list, named `row`, whose face has the same local id as every other row's.
struct Row {
    row: &'static str,
}

impl Render for Row {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id(self.row).child(Face::new(
            "face",
            Head::Circle,
            teal(),
            Expression::Thinking,
        ))
    }
}

#[gpui_kit::test]
fn faces_with_the_same_local_id_in_different_rows_are_not_in_step(cx: &mut TestAppContext) {
    init(cx);
    // `seen` knows a face by its local id: one row at a time, each over the same 20 s from its
    // first frame.
    let mut starts = Vec::new();
    for row in ["row-one", "row-two"] {
        let (_, cx) = cx.add_window_view(move |_, _| Row { row });
        cx.update(|window, cx| window.render_frame(cx));
        let lids = watch(1250, || seen("face-blink").unwrap_or(0.0), cx);
        starts.push(blink_starts(&lids));
    }
    assert!(!starts[0].is_empty(), "the first blinks: {starts:?}");
    assert_ne!(starts[0], starts[1], "the rows blink at their own times");
}

#[gpui_kit::test]
fn a_still_face_woken_before_its_blink_is_woken_again(cx: &mut TestAppContext) {
    init(cx);
    // A timer may wake a face a rounding before its blink is due: it must be set again, for
    // every seed, and not leave the face still for good.
    for row in ["a", "b", "c", "d", "e", "f"] {
        let (_, cx) = cx.add_window_view(move |_, _| Row { row });
        cx.update(|window, cx| window.render_frame(cx));
        let lids = watch(1250, || seen("face-blink").unwrap_or(0.0), cx);
        let starts = blink_starts(&lids);
        assert!(starts.len() >= 3, "row {row} keeps blinking: {starts:?}");
    }
}
