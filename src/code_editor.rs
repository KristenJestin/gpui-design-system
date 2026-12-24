//! `CodeEditor`: a text of code that is edited, over the editing engine of gpui-base.

use gpui_kit::base::input::{Editor, EditorState, Escape, TabSize};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Window, div,
};

use crate::field::follow_theme;

pub struct CodeEditor {
    state: Entity<EditorState>,
    /// What has the focus once Escape left the text.
    out: FocusHandle,
}

impl CodeEditor {
    pub fn new(text: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = text.into();
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .soft_wrap(false)
                .folding(false)
                .searchable(false)
                .auto_close(false)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: true,
                })
                .default_value(text);
            follow_theme(&mut state, cx);
            state
        });
        Self {
            state,
            out: cx.focus_handle(),
        }
    }

    /// The text being edited.
    pub fn text(&self, cx: &App) -> SharedString {
        self.state.read(cx).value()
    }
}

impl Focusable for CodeEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Render for CodeEditor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let out = self.out.clone();
        div()
            .size_full()
            .on_action(move |_: &Escape, window, cx| window.focus(&out, cx))
            .child(Editor::new(&self.state))
            .child(div().track_focus(&self.out))
    }
}
