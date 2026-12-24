//! `growing`: a block that eases to its content's height, on GPUI's test platform.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::growing;
use gpui_design_system::motion::PANEL;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, VisualTestContext,
    Window, div, px,
};

struct Host {
    content: f32,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.))
            .child(growing("block", div().h(px(self.content))))
    }
}

fn height(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.find("block").bounds().size.height)
}

#[gpui_kit::test]
fn a_content_left_with_no_height_asks_for_no_frame(cx: &mut TestAppContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(|_, _| Host { content: 40. });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    for (content, kept) in [(0., 40.), (80., 80.)] {
        view.update(cx, |host, cx| {
            host.content = content;
            cx.notify();
        });
        cx.update(|window, cx| window.render_frame(cx));
        advance(cx, PANEL * 2);
        assert_eq!(height(cx), px(kept));
        assert_eq!(pending_frames(cx), 0, "at rest with {content}");
    }
}
