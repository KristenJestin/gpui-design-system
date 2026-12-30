//! `Excerpt`: a text that is edited elsewhere: its first lines, and the button that opens what edits
//! it. It has four lines at most and is as tall as the ones it has; another text fades in, the
//! excerpt easing to its height over [`PANEL`](crate::motion::PANEL). Without a text, a word says
//! there is none.
//!
//! It is a part of a [`Card`](crate::Card), as a [`SettingRow`](crate::SettingRow) is. A screen reader
//! is told the whole text. Its parts, for a test: `<id>` and its text `<id>-text`.

use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::ids::part;
use crate::reveal::{changing, growing};
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

/// The most lines it shows.
const LINES: usize = 4;

#[derive(IntoElement)]
pub struct Excerpt {
    id: ElementId,
    label: SharedString,
    text: SharedString,
    none: SharedString,
    action: Option<AnyElement>,
}

impl Excerpt {
    /// The first lines of `text`, which `label` names to a screen reader.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            text: text.into(),
            none: "Nothing yet.".into(),
            action: None,
        }
    }

    /// What is said while the text is empty.
    pub fn none(mut self, words: impl Into<SharedString>) -> Self {
        self.none = words.into();
        self
    }

    /// The button that opens what edits it.
    pub fn action(mut self, button: Button) -> Self {
        self.action = Some(button.into_any_element());
        self
    }
}

impl RenderOnce for Excerpt {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let is_empty = self.text.trim().is_empty();
        let (text, ink) = match is_empty {
            true => (self.none, p.faint),
            false => (self.text, p.text),
        };
        let text_id = part(&self.id, "text");
        let words = changing(part(&self.id, "fade"), text, move |text| {
            div()
                .id(text_id)
                .says(text.clone())
                .text_lines(FontRole::Ui, 13., 20.)
                .text_color(ink)
                .line_clamp(LINES)
                .text_ellipsis()
                .child(text)
                .test_support()
                .into_any_element()
        });
        div()
            .id(self.id.clone())
            .named(Role::Group, self.label)
            .w_full()
            .px(px(14.))
            .py(px(12.))
            .flex()
            .items_start()
            .gap(px(12.))
            .ui_text()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    // On the middle of the button's words, however few its lines.
                    .pt(px(5.))
                    .child(growing(part(&self.id, "grown"), words)),
            )
            .children(self.action.map(|action| div().flex_none().child(action)))
            .test_support()
    }
}
