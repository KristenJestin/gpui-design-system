//! The dot an icon button carries on its corner: its kind, the hollow ring, how it comes, goes
//! and changes (scale and fade over `PANEL`), and no frame once it is at rest.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{Badge, Button, DotKind, Icon, palette, seen};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Entity, Hsla, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};

struct Host {
    dot: Option<DotKind>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(20.)).child(
            div().w(px(28.)).child(
                // A dot that is left out fades out: the button is not told it is gone.
                Button::icon("bell", Icon::Bell, "Notifications")
                    .when_some(self.dot, |button, kind| button.badge(Badge::dot(kind))),
            ),
        )
    }
}

fn host(dot: Option<DotKind>, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host { dot });
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn show(view: &Entity<Host>, dot: Option<DotKind>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.dot = dot;
            cx.notify()
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn fill() -> Hsla {
    seen::colour("bell-dot-fill").expect("a dot was drawn")
}

fn ring() -> Hsla {
    seen::colour("bell-dot-ring").expect("a dot was drawn")
}

#[gpui_kit::test]
fn a_dot_says_its_kind_and_cross_fades_to_another(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(DotKind::Run), cx);
    let p = cx.update(|_, cx| palette(cx));
    assert_eq!(fill(), p.run);

    // Each kind is a palette colour.
    for (kind, colour) in [
        (DotKind::Ok, p.ok),
        (DotKind::Needs, p.wait),
        (DotKind::Ink, p.text),
        (DotKind::Run, p.run),
    ] {
        show(&view, Some(kind), cx);
        advance(cx, PANEL * 2);
        assert_eq!(fill(), colour, "{kind:?}");
    }

    // Changing kind moves the colour over PANEL: part way, then there.
    show(&view, Some(DotKind::Ok), cx);
    advance(cx, PANEL / 2);
    let mid = fill();
    assert!(mid != p.run && mid != p.ok, "between the two: {mid:?}");
    advance(cx, PANEL * 2);
    assert_eq!(fill(), p.ok);
    assert_eq!(pending_frames(cx), 0);

    // It sits on the button's corner and is 8 px.
    let (dot, button) = (bounds("bell-dot", cx).unwrap(), bounds("bell", cx).unwrap());
    assert_eq!((dot.size.width, dot.size.height), (px(8.), px(8.)));
    assert!(
        dot.left() >= button.center().x && dot.bottom() <= button.center().y + px(2.),
        "{dot:?} on the corner of {button:?}"
    );
    assert!(dot.right() <= button.right() && dot.top() >= button.top());
}

#[gpui_kit::test]
fn a_dot_scales_and_fades_in_and_out(cx: &mut TestAppContext) {
    let (view, cx) = host(None, cx);
    assert!(bounds("bell-dot", cx).is_none(), "no dot, nothing drawn");

    show(&view, Some(DotKind::Run), cx);
    advance(cx, PANEL / 4);
    let coming = bounds("bell-dot", cx).unwrap().size.width;
    let part = seen::seen("bell-dot").unwrap();
    assert!(
        coming < px(8.) && part > 0.0 && part < 1.0,
        "{coming:?} {part}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(bounds("bell-dot", cx).unwrap().size.width, px(8.));
    assert_eq!(seen::seen("bell-dot"), Some(1.0));

    show(&view, None, cx);
    advance(cx, PANEL / 4);
    let leaving = seen::seen("bell-dot").unwrap();
    assert!(leaving > 0.0 && leaving < 1.0, "{leaving}");
    assert!(
        bounds("bell-dot", cx).is_some(),
        "still drawn while it fades"
    );
    advance(cx, PANEL * 2);
    assert!(bounds("bell-dot", cx).is_none(), "gone once it has faded");
}

#[gpui_kit::test]
fn a_hollow_dot_is_a_ring(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(DotKind::Hollow), cx);
    let p = cx.update(|_, cx| palette(cx));
    assert_eq!(ring(), p.text, "a ring of ink");
    assert_eq!(fill().a, 0.0, "with nothing inside");
    assert_eq!(bounds("bell-dot", cx).unwrap().size.width, px(8.));

    // A filled dot has no ring, and the two cross-fade.
    show(&view, Some(DotKind::Run), cx);
    advance(cx, PANEL / 2);
    let (inside, edge) = (fill().a, ring().a);
    assert!(inside > 0.0 && inside < 1.0 && edge > 0.0 && edge < 1.0);
    advance(cx, PANEL * 2);
    assert_eq!((fill(), ring().a), (p.run, 0.0));
}

#[gpui_kit::test]
fn a_dot_redraws_nothing_at_rest(cx: &mut TestAppContext) {
    let (view, cx) = host(None, cx);
    assert_eq!(pending_frames(cx), 0, "no dot");
    show(&view, Some(DotKind::Needs), cx);
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "a dot");
    show(&view, None, cx);
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "a dot that has gone");
}

#[gpui_kit::test]
fn with_reduced_motion_a_dot_jumps(cx: &mut TestAppContext) {
    let (view, cx) = host(None, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let p = cx.update(|_, cx| palette(cx));

    show(&view, Some(DotKind::Run), cx);
    assert_eq!(seen::seen("bell-dot"), Some(1.0), "in at once");
    assert_eq!(bounds("bell-dot", cx).unwrap().size.width, px(8.));
    assert_eq!(fill(), p.run);

    // Another kind, filled or hollow: the colours are there at once.
    show(&view, Some(DotKind::Ok), cx);
    assert_eq!(fill(), p.ok);
    show(&view, Some(DotKind::Hollow), cx);
    assert_eq!((fill().a, ring()), (0.0, p.text));

    show(&view, None, cx);
    assert!(bounds("bell-dot", cx).is_none(), "gone at once");
    assert_eq!(pending_frames(cx), 0);
}
