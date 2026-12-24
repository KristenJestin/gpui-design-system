//! `Field`: a control with its label above it, a hint under it and its own error under that. A
//! text field always has one: the placeholder is only an example of a value, never its label.
//!
//! The error is the form's own validation (a field left empty, a name taken): it unfolds under
//! its field and folds away when it goes. The result of an action is a toast, not an error here.
//! A warning is the same line in the wait colour, for a value that is accepted and still deserves
//! a word.

use std::sync::Arc;

use gpui_kit::base::input::{InputBaseState, InputEditorStyle, InputModeKind};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::cut::tipped_when_cut;
use crate::follow::holds_stop;
use crate::look::fit;
use crate::reveal::presence_of;
use crate::space;
use crate::syntax::syntax;
use crate::theme::{Colours, palette};

/// The style of a text field in the palette of now: its ink and placeholder, its selection and
/// its caret, the accent as the focus ring is.
pub fn field_style(cx: &App) -> InputEditorStyle {
    let p = palette(cx);
    InputEditorStyle {
        foreground: p.text,
        muted_foreground: p.faint,
        selection: p.run.opacity(0.35),
        caret: p.acc,
        ..Default::default()
    }
}

/// The style of a text of code in the palette of now, on a card: a field's, and the line of the
/// caret, as far as `lit` (0 to 1) says the text has the focus.
pub(crate) fn code_style(lit: f32, cx: &App) -> InputEditorStyle {
    let p = palette(cx);
    InputEditorStyle {
        // Opaque: the numbers of the lines are drawn on it, over what scrolls sideways.
        background: p.card,
        border: p.line,
        editor_active_line: Some(p.card2.opacity(lit)),
        editor_gutter_background: Some(p.card),
        highlight_styles: Arc::new(syntax(cx)),
        ..field_style(cx)
    }
}

/// What [`follow_theme`] styles: a text field of gpui-kit, or a probe in a test.
pub trait StyledField {
    fn set_field_style(&mut self, style: InputEditorStyle);
}

impl<M: InputModeKind> StyledField for InputBaseState<M> {
    fn set_field_style(&mut self, style: InputEditorStyle) {
        self.set_editor_style(style);
    }
}

/// Gives `field` the style of the palette now and again each time the palette changes, a frame
/// at a time through the theme's cross-fade, so that it fades with the window. Every text field
/// of the window is made through this, never with an `InputEditorStyle` of its own.
pub fn follow_theme<T: StyledField + 'static>(field: &mut T, cx: &mut Context<T>) {
    field.set_field_style(field_style(cx));
    cx.observe_global::<Colours>(|field, cx| field.set_field_style(field_style(cx)))
        .detach();
}

#[derive(IntoElement)]
pub struct Field {
    id: ElementId,
    label: SharedString,
    optional: bool,
    trailing: Option<AnyElement>,
    control: AnyElement,
    hint: Option<SharedString>,
    hint_mono: bool,
    error: Option<SharedString>,
    warning: Option<SharedString>,
}

impl Field {
    /// `control` labelled `label`: the field `id`, its label `<id>-label`, its hint `<id>-hint`,
    /// its error `<id>-error` and its warning `<id>-warning`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        control: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            optional: false,
            trailing: None,
            control: control.into_any_element(),
            hint: None,
            hint_mono: false,
            error: None,
            warning: None,
        }
    }

    /// "optional", faint, after the label.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// `content` at the right end of the label line, on its baseline: a mark of where the value
    /// comes from, its way back. The label gives way to it (it is cut with an ellipsis, and says
    /// itself whole when cut) and the line keeps its height whatever it holds, so the control never
    /// moves when it comes, changes or goes.
    pub fn trailing(mut self, content: impl IntoElement) -> Self {
        self.trailing = Some(content.into_any_element());
        self
    }

    /// One line under the control: what the value is used for.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The hint in the mono face: what the value becomes (`branch harbor/login-fix`).
    pub fn hint_mono(mut self) -> Self {
        self.hint_mono = true;
        self
    }

    /// The form's own complaint about this value, under it until it changes.
    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.error = error;
        self
    }

    /// A word about a value that is accepted, under the control like an error but in the wait
    /// colour: it unfolds and folds away as the value changes.
    pub fn warning(mut self, warning: Option<SharedString>) -> Self {
        self.warning = warning;
        self
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.into()),
    }
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use crate::typography::{FontRole, Type as _, drawn_line, room};
        let p = palette(cx);
        let name = self.label.clone();
        let text = tipped_when_cut(
            div()
                .id(part(&self.id, "label-text"))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(self.label.clone()),
            self.label.clone(),
            window,
            cx,
        );
        let label = div()
            .id(part(&self.id, "label"))
            .says_again(self.label)
            .min_w_0()
            .flex()
            .items_baseline()
            .gap(px(4.))
            .text_lines(FontRole::Ui, 12.5, 18.)
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(text)
            .when(self.optional, |d| {
                d.child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(p.faint)
                        .child("optional"),
                )
            })
            .test_support();
        // One line high whatever the trailing content is: the control below never moves.
        let label = div()
            .flex()
            .items_baseline()
            .gap(space::SM)
            .h(room(
                fit(px(18.), drawn_line(FontRole::Ui, 12.5, 18.)),
                FontRole::Mono,
                11.,
            ))
            .child(label)
            .children(
                self.trailing
                    .map(|trailing| div().flex_none().ml_auto().child(trailing)),
            );
        let hint = self.hint.map(|hint| {
            let line = div()
                .id(part(&self.id, "hint"))
                .says(hint.clone())
                .text_lines(FontRole::Ui, 12., 17.)
                .text_color(p.faint);
            let line = if self.hint_mono { line.mono(12.) } else { line };
            line.child(hint).test_support()
        });
        let error_id = part(&self.id, "error");
        let error = presence_of(part(&self.id, "error-fold"), self.error, move |error| {
            div()
                .id(error_id)
                .named(Role::Alert, error.clone())
                .text_lines(FontRole::Ui, 12., 17.)
                .text_color(p.fail)
                .child(error)
                .test_support()
                .into_any_element()
        })
        .space(px(6.));
        let warning_id = part(&self.id, "warning");
        let warning = presence_of(
            part(&self.id, "warning-fold"),
            self.warning,
            move |warning| {
                div()
                    .id(warning_id)
                    .named(Role::Status, warning.clone())
                    .text_lines(FontRole::Ui, 12., 17.)
                    .text_color(p.wait)
                    .child(warning)
                    .test_support()
                    .into_any_element()
            },
        )
        .space(px(6.));
        let holds = part(&self.id, "holds-stop");
        let control = holds_stop(div().flex().flex_col(), holds, window, cx).child(self.control);
        // The label, the control and the hint gap 6 px; the error and the warning bring their own.
        div()
            .id(self.id)
            .named(Role::Group, name)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(label)
                    .child(control)
                    .children(hint),
            )
            .child(error)
            .child(warning)
    }
}
