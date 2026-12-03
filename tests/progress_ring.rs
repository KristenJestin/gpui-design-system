//! The ring around an icon button that fills with a share: it eases to each new share over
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
