//! The editor of code, on GPUI's test platform, under gpui-kit's root, which moves the focus.

mod common;

use common::init;
use gpui_design_system::{Button, CodeEditor};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement, ParentElement,
    Render, Styled, TestAppContext, Window, div, px,
};

struct Page {
    before: FocusHandle,
    code: Entity<CodeEditor>,
    after: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(400.))
            .flex()
            .flex_col()
            .child(Button::quiet("before", "Before").track_focus(&self.before))
            .child(div().h(px(200.)).child(self.code.clone()))
            .child(Button::quiet("after", "After").track_focus(&self.after))
    }
}

#[gpui_kit::test]
fn the_keys_go_to_the_text_and_come_back(cx: &mut TestAppContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            before: cx.focus_handle().tab_stop(true),
            code: cx.new(|cx| CodeEditor::new("one\ntwo", window, cx)),
            after: cx.focus_handle().tab_stop(true),
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    cx.update(|window, cx| window.render_frame(cx));
    let (before, text, after) = page.read_with(cx, |page, cx| {
        (
            page.before.clone(),
            page.code.focus_handle(cx),
            page.after.clone(),
        )
    });
    let value = |cx: &mut gpui_kit::VisualTestContext| {
        page.read_with(cx, |page, cx| page.code.read(cx).text(cx))
    };

    cx.update(|window, cx| window.focus(&before, cx));
    cx.update(|window, cx| window.press("tab", cx));
    assert!(cx.update(|window, _| text.is_focused(window)), "Tab enters");

    cx.simulate_input("x");
    cx.update(|window, cx| window.press("tab", cx));
    assert!(cx.update(|window, _| text.is_focused(window)), "Tab stays");
    assert!(value(cx).contains('\t'), "Tab writes one: {:?}", value(cx));

    cx.update(|window, cx| window.press("escape", cx));
    assert!(!cx.update(|window, _| text.is_focused(window)), "Escape");
    cx.update(|window, cx| window.press("tab", cx));
    assert!(
        cx.update(|window, _| after.is_focused(window)),
        "Tab goes on"
    );
    cx.update(|window, cx| window.press("shift-tab", cx));
    assert!(
        cx.update(|window, _| text.is_focused(window)),
        "Shift+Tab comes back"
    );
}
