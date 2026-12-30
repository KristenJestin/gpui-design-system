//! `SettingRow`: a whole line of a card of settings: what is set, a sentence on what it means, and
//! its control at the end. The words wrap, they are never cut: in a card too narrow for both, the
//! control goes under them. A sentence that changes fades to the new one over
//! [`HOVER`](crate::motion::HOVER).
//!
//! A switch may unfold the lines that only mean something while it is on
//! ([`SettingRow::unfolds`]), under it.
//!
//! It is a part of a [`Card`](crate::Card): one in each of its [`Block`](crate::Block)s, which draw
//! the lines between them.
//!
//! Its parts, for a test: the row `<id>`, its name `<id>-name`, its sentence `<id>-line` and
//! what it unfolds `<id>-body`.

use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::ids::part;
use crate::look::look;
use crate::reveal::{changing, presence};
use crate::theme::palette;
use crate::tokens::tokens;
use crate::typography::{FontRole, Type as _};

/// The room the words keep beside the control, which goes under them when it leaves less.
const WORDS: f32 = 140.;

#[derive(IntoElement)]
pub struct SettingRow {
    id: ElementId,
    name: SharedString,
    line: Option<SharedString>,
    leading: Option<AnyElement>,
    controls: Vec<AnyElement>,
    under: Option<(bool, Vec<AnyElement>)>,
}

impl SettingRow {
    /// The line `id` of what is called `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            line: None,
            leading: None,
            controls: Vec::new(),
            under: None,
        }
    }

    /// What it means, or what it is now, under the name.
    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        self.line = Some(line.into());
        self
    }

    /// A mark before the words: an icon, a picture.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// What sets it, at the end of the line; several stand side by side. It says its own name to a
    /// screen reader, as a [`Switch`](crate::Switch) that is `unlabelled` does.
    pub fn control(mut self, element: impl IntoElement) -> Self {
        self.controls.push(element.into_any_element());
        self
    }

    /// The `lines` under it while `open` (its switch is on): they unfold and fold away over
    /// [`PANEL`](crate::motion::PANEL), a line drawn over each. Give them all the time.
    pub fn unfolds(
        mut self,
        open: bool,
        lines: impl IntoIterator<Item = impl IntoElement>,
    ) -> Self {
        let lines = lines.into_iter().map(IntoElement::into_any_element);
        self.under = Some((open, lines.collect()));
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let name = div()
            .id(part(&self.id, "name"))
            .says_again(self.name.clone())
            .text_lines(FontRole::Ui, 13.5, 20.)
            .medium()
            .text_color(p.text)
            .child(self.name.clone())
            .test_support();
        let line_id = part(&self.id, "line");
        let line = self.line.map(|line| {
            changing(part(&self.id, "line-fade"), line, move |line| {
                div()
                    .id(line_id)
                    .says(line.clone())
                    .text_lines(FontRole::Ui, 12.5, 18.)
                    .text_color(p.mute)
                    .child(line)
                    .test_support()
                    .into_any_element()
            })
        });
        let controls = (!self.controls.is_empty()).then(|| {
            div()
                .flex_none()
                .max_w_full()
                .ml_auto()
                .flex()
                .items_center()
                .gap(px(6.))
                .children(self.controls)
        });
        let under = self.under.map(|(open, lines)| {
            let lines = lines.into_iter().map(|line| {
                let over = div().h(look().border).mx(px(14.)).bg(p.line);
                div().flex().flex_col().child(over).child(line)
            });
            let lines = div().flex().flex_col().children(lines);
            presence(part(&self.id, "body"), open, lines)
        });
        let row = div()
            .id(self.id)
            .named(Role::Group, self.name)
            .w_full()
            .min_h(tokens().height().setting.unwrap_or(px(52.)))
            .px(px(14.))
            .py(px(8.))
            .flex()
            .flex_wrap()
            .items_center()
            .content_center()
            .gap_x(px(12.))
            .gap_y(px(6.))
            .ui_text()
            .children(self.leading.map(|leading| div().flex_none().child(leading)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(WORDS))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(name)
                    .children(line),
            )
            .children(controls)
            .test_support();
        div().w_full().flex().flex_col().child(row).children(under)
    }
}
