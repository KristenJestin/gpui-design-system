//! A text cut in its middle, or broken over two lines, on GPUI's test platform, whose text system
//! measures every glyph the same.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::CutText;
use gpui_design_system::motion::{HOVER, TOOLTIP};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    div, px, size,
};

const NAME: &str = "A very long name of a photograph taken by the sea_08";

struct Host {
    width: f32,
    two: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = CutText::new("name", NAME).keep("_08");
        let name = if self.two { name.two_lines() } else { name };
        div().flex().flex_col().w(px(self.width)).child(name)
    }
}

fn host(
    width: f32,
    two: bool,
    cx: &mut TestAppContext,
) -> (gpui_kit::Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host { width, two });
    cx.simulate_resize(size(px(900.), px(700.)));
    draw(cx);
    (view, cx)
}

/// Its room is learnt on one frame and followed on the next.
fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.update(|window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }
}

fn said(id: &str, cx: &mut VisualTestContext) -> Option<String> {
    let id = id.to_owned();
    cx.update(|window, _| {
        window
            .try_find(id)
            .and_then(|found| found.label().map(str::to_owned))
    })
}

#[gpui_kit::test]
fn a_text_with_no_room_keeps_its_end_and_says_itself_whole(cx: &mut TestAppContext) {
    let (view, cx) = host(160., false, cx);
    let shown = said("name-shown", cx).unwrap();
    assert!(
        shown.starts_with("A ") && shown.ends_with("…_08"),
        "{shown}"
    );
    assert_eq!(said("name", cx).as_deref(), Some(NAME));
    cx.update(|window, cx| window.hover("name", cx));
    advance(cx, TOOLTIP + HOVER * 2);
    assert_eq!(said("name-tooltip", cx).as_deref(), Some(NAME));
    assert_eq!(pending_frames(cx), 0);

    // Room again: whole, and no tooltip.
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.width = 800.;
            cx.notify();
        })
    });
    draw(cx);
    assert_eq!(said("name-shown", cx).as_deref(), Some(NAME));
    assert_eq!(said("name-tooltip", cx), None);
}

#[gpui_kit::test]
fn a_text_broken_over_two_lines_is_twice_as_high(cx: &mut TestAppContext) {
    let (view, cx) = host(800., true, cx);
    let one = cx.update(|window, _| window.find("name").bounds().size.height);
    assert_eq!(said("name-second", cx), None);
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.width = 240.;
            cx.notify();
        })
    });
    draw(cx);
    let two = cx.update(|window, _| window.find("name").bounds().size.height);
    assert!((two - one * 2.).abs() < px(1.), "{two:?} of {one:?}");
    let second = said("name-second", cx).unwrap();
    assert!(second.ends_with("_08"), "{second}");
}
