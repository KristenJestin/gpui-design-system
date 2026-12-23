//! `ProgressRing`, around an icon button and alone. Around one it eases to each new share over
//! `PANEL`, never goes back, folds away once it is full, and draws no frame at rest.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{Button, Icon, ProgressRing, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};

struct Host {
    share: f32,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(20.)).child(
            div().w(px(28.)).child(
                Button::icon("get", Icon::Bell, "Download")
                    .ring(ProgressRing::new("transfer", self.share)),
            ),
        )
    }
}

fn host(share: f32, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host { share });
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn read(view: &Entity<Host>, share: f32, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.share = share;
            cx.notify()
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn shown() -> f32 {
    seen::seen("transfer").expect("a ring was drawn")
}

fn folded_in() -> f32 {
    seen::seen("transfer-fold").expect("a ring was drawn")
}

#[gpui_kit::test]
fn a_progress_ring_eases_to_its_share_and_folds_away_at_the_end(cx: &mut TestAppContext) {
    let (view, cx) = host(0.2, cx);
    // First drawn, it is simply at its share, around the button.
    assert_eq!(shown(), 0.2);
    assert_eq!(
        bounds("transfer", cx),
        bounds("get", cx),
        "around the button"
    );
    assert_eq!(pending_frames(cx), 0, "it did not start from nothing");

    // A new share is reached over PANEL, ease-out.
    read(&view, 0.8, cx);
    advance(cx, PANEL / 2);
    let mid = shown();
    assert!(mid > 0.2 && mid < 0.8, "between the two shares: {mid}");
    assert!(mid > 0.5, "ease-out is past half way at half time: {mid}");
    advance(cx, PANEL / 4);
    assert!(shown() > mid, "and keeps going");

    // A reading below the one shown is a late one: it never goes back.
    read(&view, 0.3, cx);
    advance(cx, PANEL * 2);
    assert!((shown() - 0.8).abs() < 1e-4, "{}", shown());
    assert_eq!(folded_in(), 1.0, "still all there before the end");

    // At the end it is full, and then it folds away.
    read(&view, 1.0, cx);
    advance(cx, PANEL / 2);
    assert!(
        shown() > 0.8 && shown() < 1.0,
        "on its way to full: {}",
        shown()
    );
    assert_eq!(folded_in(), 1.0, "it folds only once it is full");
    advance(cx, PANEL / 2 + PANEL / 4);
    assert_eq!(shown(), 1.0);
    advance(cx, PANEL / 8);
    let folding = folded_in();
    assert!(folding > 0.0 && folding < 1.0, "folding: {folding}");
    assert!(
        bounds("transfer", cx).is_some(),
        "still drawn while it folds"
    );
    advance(cx, PANEL * 2);
    assert!(bounds("transfer", cx).is_none(), "gone once it has folded");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_progress_ring_redraws_nothing_at_rest(cx: &mut TestAppContext) {
    let (view, cx) = host(0.4, cx);
    assert_eq!(pending_frames(cx), 0, "a ring at 40 %");
    read(&view, 0.6, cx);
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "a ring that has eased");
    read(&view, 1.0, cx);
    advance(cx, PANEL * 4);
    assert_eq!(pending_frames(cx), 0, "a ring that has folded away");
}

#[gpui_kit::test]
fn with_reduced_motion_a_progress_ring_jumps(cx: &mut TestAppContext) {
    let (view, cx) = host(0.2, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));

    read(&view, 0.8, cx);
    assert_eq!(shown(), 0.8, "the arc is at its share at once");
    assert_eq!(pending_frames(cx), 0, "with nothing to animate");

    read(&view, 1.0, cx);
    cx.update(|window, cx| window.render_frame(cx));
    assert!(
        bounds("transfer", cx).is_none(),
        "and the ring is gone at once"
    );
    assert_eq!(pending_frames(cx), 0);
}

/// Rings alone: one of a known share, one of none.
struct Alone {
    share: f32,
}

impl Render for Alone {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .child(ProgressRing::new("known", self.share))
            .child(ProgressRing::unknown("unknown").size(px(32.)))
    }
}

fn alone(share: f32, reduce: bool, cx: &mut TestAppContext) -> &mut VisualTestContext {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let (_, cx) = cx.add_window_view(move |_, _| Alone { share });
    cx.update(|window, cx| window.render_frame(cx));
    cx
}

fn noted(id: &'static str) -> f32 {
    seen::seen(id).expect("a ring was drawn")
}

#[gpui_kit::test]
fn a_ring_alone_is_the_size_of_a_line_or_the_size_given(cx: &mut TestAppContext) {
    let cx = alone(0.5, false, cx);
    assert_eq!(bounds("known", cx).unwrap().size.width, px(14.));
    assert_eq!(bounds("unknown", cx).unwrap().size.width, px(32.));
}

#[gpui_kit::test]
fn a_full_ring_alone_stays(cx: &mut TestAppContext) {
    let cx = alone(1.0, false, cx);
    advance(cx, PANEL * 4);
    assert!(bounds("known", cx).is_some());
    assert_eq!(noted("known-fold"), 1.0);
}

#[gpui_kit::test]
fn a_ring_of_no_known_share_turns(cx: &mut TestAppContext) {
    let cx = alone(0.5, false, cx);
    let start = noted("unknown-turn");
    advance(cx, PANEL);
    assert!(noted("unknown-turn") != start, "it turns");
    assert!(pending_frames(cx) > 0);
}

#[gpui_kit::test]
fn with_reduced_motion_a_ring_stands_still_and_beats(cx: &mut TestAppContext) {
    let cx = alone(0.5, true, cx);
    assert_eq!(noted("unknown-lit"), 1.0);
    assert_eq!(pending_frames(cx), 0, "no frame is asked for");
    advance(cx, std::time::Duration::from_millis(900));
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(noted("unknown-lit"), 0.0, "dimmed");
    assert_eq!(noted("unknown-turn"), 0.0, "and still");
    advance(cx, std::time::Duration::from_millis(800));
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(noted("unknown-lit"), 1.0, "lit again");
}
