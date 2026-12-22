//! Tab and Shift+Tab over the text fields: each is one stop, left both ways. On GPUI's test
//! platform, under gpui-kit's root, which moves the focus.

mod common;

use common::init;
use gpui_design_system::{Button, TokenField, text_input};
use gpui_kit::base::Root;
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};

struct Page {
    before: FocusHandle,
    title: Entity<InputState>,
    draft: Entity<TokenField>,
    after: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(400.))
            .child(Button::quiet("before", "Before").track_focus(&self.before))
            .child(
                text_input(div().id("title-text"), &self.title, "Title", window, cx)
                    .child(Input::new(&self.title)),
            )
            .child(self.draft.clone())
            .child(Button::quiet("after", "After").track_focus(&self.after))
    }
}

#[gpui_kit::test]
fn each_text_field_is_one_stop_left_both_ways(cx: &mut TestAppContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            before: cx.focus_handle().tab_stop(true),
            title: cx.new(|cx| InputState::new(window, cx)),
            draft: cx.new(|cx| {
                let draft = TokenField::new("draft", window, cx).label("Message");
                // One that grows with its lines leaves Tab to the focus; a plain one indents.
                let input = draft.input().clone();
                input.update(cx, |input, cx| input.set_auto_grow(1, 4, cx));
                draft
            }),
            after: cx.focus_handle().tab_stop(true),
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    cx.update(|window, cx| window.render_frame(cx));
    let stops = page.read_with(cx, |page, cx| {
        [
            page.before.clone(),
            page.title.focus_handle(cx),
            page.draft.read(cx).input().focus_handle(cx),
            page.after.clone(),
        ]
    });
    let on = |cx: &mut gpui_kit::VisualTestContext| {
        cx.update(|window, _| stops.iter().position(|stop| stop.is_focused(window)))
    };

    cx.update(|window, cx| window.focus(&stops[0], cx));
    for at in 1..stops.len() {
        cx.update(|window, cx| window.press("tab", cx));
        assert_eq!(on(cx), Some(at), "Tab");
    }
    for at in (0..stops.len() - 1).rev() {
        cx.update(|window, cx| window.press("shift-tab", cx));
        assert_eq!(on(cx), Some(at), "Shift+Tab");
    }
}
