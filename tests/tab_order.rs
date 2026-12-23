//! Tab and Shift+Tab over the text fields: each is one stop, left both ways. On GPUI's test
//! platform, under gpui-kit's root, which moves the focus. And the ring of a button the Tab key
//! reached.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::HOVER;
use gpui_design_system::seen::seen;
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

struct Two(FocusHandle, FocusHandle);

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(400.))
            .child(Button::primary("one", "One").track_focus(&self.0))
            .child(Button::quiet("two", "Two").track_focus(&self.1))
    }
}

#[gpui_kit::test]
fn a_button_the_keyboard_is_on_shows_its_ring(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let stop = |cx: &mut gpui_kit::App| cx.focus_handle().tab_stop(true);
        let page = cx.new(|cx| Two(stop(cx), stop(cx)));
        Root::new(page, window, cx)
    });
    cx.update(|window, cx| window.click("one", cx));
    advance(cx, HOVER * 2);
    assert_eq!(
        cx.update(|window, _| window.find("one").focused()),
        Some(true)
    );
    assert_eq!(seen("one-focus-ring"), Some(0.0), "the pointer shows none");

    cx.update(|window, cx| window.press("tab", cx));
    advance(cx, HOVER / 3);
    let part = seen("two-focus-ring").unwrap();
    assert!(0.0 < part && part < 1.0, "it fades in: {part}");
    advance(cx, HOVER * 2);
    assert_eq!(seen("two-focus-ring"), Some(1.0));

    cx.update(|window, cx| window.press("shift-tab", cx));
    advance(cx, HOVER / 3);
    let part = seen("two-focus-ring").unwrap();
    assert!(0.0 < part && part < 1.0, "and out: {part}");
    advance(cx, HOVER * 2);
    assert_eq!(seen("one-focus-ring"), Some(1.0));
    assert_eq!(seen("two-focus-ring"), Some(0.0));
    assert_eq!(pending_frames(cx), 0);
}
