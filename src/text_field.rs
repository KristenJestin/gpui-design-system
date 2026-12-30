//! `TextField`: the frame of a text the user writes, one line of it or a long one. A long one
//! starts a few lines high and grows with what is written, over [`PANEL`](crate::motion::PANEL),
//! up to a number of lines past which it scrolls. Its border moves to the focus colour over
//! [`HOVER`] as the pointer enters it or the focus does.
//!
//! Its label is a [`Field`](crate::Field)'s, drawn above it. The text is the caller's: a state it
//! made and styled with [`follow_theme`](crate::follow_theme), as every text field's is. Tab leaves
//! it, a long one too.
//!
//! Its parts, for a test: the frame `<id>` and the text in it `<id>-text`.

use gpui_kit::base::input::{
    Input, InputBaseState, InputModeKind, InputState, Textarea, TextareaState,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, EntityId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::{Says as _, text_input};
use crate::color::mix;
use crate::ids::part;
use crate::interact::{fade, hoverable};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::HOVER;
use crate::reveal::growing;
use crate::search_field::Watch;
use crate::theme::palette;
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _};

/// The space above and below a long text.
const AROUND: f32 = 8.;

enum Text {
    Line(Entity<InputState>),
    Long(Entity<TextareaState>),
}

#[derive(IntoElement)]
pub struct TextField {
    id: ElementId,
    label: SharedString,
    text: Text,
    placeholder: Option<SharedString>,
    rows: (usize, usize),
    trailing: Option<AnyElement>,
}

impl TextField {
    fn with(id: impl Into<ElementId>, label: impl Into<SharedString>, text: Text) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            text,
            placeholder: None,
            rows: (4, 10),
            trailing: None,
        }
    }

    /// The field `id` of one line. `label` is its accessible name.
    pub fn new(
        id: impl Into<ElementId>,
        input: &Entity<InputState>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self::with(id, label, Text::Line(input.clone()))
    }

    /// The field `id` of a long text.
    pub fn long(
        id: impl Into<ElementId>,
        input: &Entity<TextareaState>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self::with(id, label, Text::Long(input.clone()))
    }

    /// An example of what is written there, never its label.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// How many lines a long text has room for when it is empty, and at most: 4 and 10.
    pub fn rows(mut self, least: usize, most: usize) -> Self {
        self.rows = (least, most.max(least));
        self
    }

    /// At the end of the field: a word on what is written, a button of its own.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }
}

fn hint<M: InputModeKind>(
    input: &Entity<InputBaseState<M>>,
    placeholder: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(placeholder) = placeholder
        && input.read(cx).presentation().placeholder() != &placeholder
    {
        input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx)
        });
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let sizes = look().sizes;
        let text = div()
            .id(part(&self.id, "text"))
            .test_support()
            .flex_1()
            .min_w_0();
        let (focused, long, text) = match &self.text {
            Text::Line(input) => {
                let (_, focused) = Watch::over(&self.id, input, window, cx);
                hint(input, self.placeholder, window, cx);
                let text = text_input(text, input, self.label.clone(), window, cx);
                (focused, false, text.child(Input::new(input)))
            }
            Text::Long(input) => {
                let (_, focused) = Watch::over(&self.id, input, window, cx);
                hint(input, self.placeholder, window, cx);
                // Asked once: it is told to its own view.
                let (least, most) = self.rows;
                let grows = window.use_keyed_state(part(&self.id, "rows"), cx, |_, _| {
                    None::<(EntityId, usize, usize)>
                });
                let wanted = Some((input.entity_id(), least, most));
                if *grows.read(cx) != wanted {
                    grows.update(cx, |grows, _| *grows = wanted);
                    input.update(cx, |input, cx| input.set_auto_grow(least, most, cx));
                }
                let text = text_input(text, input, self.label.clone(), window, cx);
                let area = growing(part(&self.id, "grown"), Textarea::new(input));
                (focused, true, text.child(area))
            }
        };
        let ring = fade(part(&self.id, "focus"), focused, HOVER, window, cx);
        let trailing = self.trailing;
        let field = div()
            .id(self.id.clone())
            .named(Role::Group, self.label)
            .w_full()
            .map(|d| match long {
                true => d.min_h(sizes.field).py(px(AROUND)),
                false => d.h(sizes.field),
            })
            .pl(sizes.field_padding)
            .pr(match trailing {
                Some(_) => px(3.),
                None => sizes.field_padding,
            })
            .flex()
            .items_center()
            .gap(px(6.))
            .text_in(FontRole::Ui, 13.)
            .text_color(p.text);
        let ring_id = part(&self.id, "ring");
        // The parts go in after the surface, whose border the hover paints.
        hoverable(field, move |d, hover| {
            let on = hover.max(ring);
            crate::seen::note(&ring_id, on);
            d.surface(
                Surface::new(Round::Control.or(px(8.)))
                    .fill(p.field)
                    .line(mix(p.field_line, p.focus_line, on)),
            )
            .child(text)
            .children(trailing.map(|trailing| div().flex_none().child(trailing)))
        })
    }
}
