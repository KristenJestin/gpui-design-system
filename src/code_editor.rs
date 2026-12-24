//! `CodeEditor`: a text of code that is edited, over the editing engine of gpui-base.

use std::ops::Range;

use gpui_kit::base::input::{Editor, EditorState, TabSize};
use gpui_kit::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Pixels, Render, SharedString, Styled,
    TestSupportExt, Window, div,
};

use crate::colouring::{Coloured, LineState};
use crate::field::follow_theme;
use crate::icons::Icon;
use crate::ids::part;
use crate::select::Tone;
use crate::syntax::Ink;

/// What happened to a [`CodeEditor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeEvent {
    /// The person changed the text.
    Changed,
    /// The caret is on another line, as they are numbered.
    CaretLine(usize),
    /// `Escape` left the text.
    Left,
}

/// A line that stands out: washed in a tone, with a sign beside its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineMark {
    pub line: usize,
    pub tone: Tone,
    pub sign: Icon,
}

impl LineMark {
    pub fn new(line: usize, tone: Tone, sign: Icon) -> Self {
        Self { line, tone, sign }
    }
}

pub struct CodeEditor {
    id: ElementId,
    state: Entity<EditorState>,
}

impl EventEmitter<CodeEvent> for CodeEditor {}

impl CodeEditor {
    pub fn new(
        id: impl Into<ElementId>,
        _: impl Into<SharedString>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
            id: id.into(),
            state,
        }
    }

    pub fn set_colouring(
        &mut self,
        _: impl Fn(&str, LineState) -> Coloured + 'static,
        _: &mut Context<Self>,
    ) {
    }

    /// The text being edited.
    pub fn text(&self, cx: &App) -> SharedString {
        self.state.read(cx).value()
    }

    pub fn set_text(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        self.state
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    pub fn set_saved(&mut self, _: impl Into<SharedString>, _: &mut Context<Self>) {}

    pub fn differs(&self) -> bool {
        false
    }

    pub fn set_read_only(&mut self, _: bool, _: &mut Context<Self>) {}

    pub fn set_marks(&mut self, _: impl IntoIterator<Item = LineMark>, _: &mut Context<Self>) {}

    pub fn line(&self, cx: &App) -> usize {
        self.state.read(cx).cursor_position().line as usize + 1
    }

    pub fn go_to_line(&mut self, _: usize, _: &mut Context<Self>) {}

    #[doc(hidden)]
    pub fn inks(&self, _: usize) -> Vec<(Range<usize>, Ink)> {
        Vec::new()
    }

    #[doc(hidden)]
    pub fn view(&self, cx: &App) -> Option<(usize, Pixels)> {
        let state = self.state.read(cx);
        let offset = state.scroll_offset();
        let row = (-offset.y / state.line_height()?).round() as usize;
        Some((row + 1, -offset.x))
    }
}

impl Focusable for CodeEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Render for CodeEditor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(part(&self.id, "text"))
            .size_full()
            .child(Editor::new(&self.state))
            .test_support()
    }
}
