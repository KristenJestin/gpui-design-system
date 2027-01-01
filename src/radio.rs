//! `RadioChoices`: two to four kinds of a thing in a form, each with a line that says what it
//! means (a note is "A file of the folder" or "A text the app keeps"). Sized to their text.
//! The chosen one's ring takes the accent and its dot scales in over [`PANEL`](crate::motion::PANEL);
//! each choice fades its hover.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    App, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::interact::{grow, selectable};
use crate::look::{Radius, Shaped as _, Surface};
use crate::motion::PANEL;
use crate::picture::{PICTURE, Picture, place};
use crate::theme::palette;
use crate::tokens::{Round, apart};
use crate::typography::{FontRole, Type as _, drawn_line, lowered};

/// The most kinds it offers: more is a [`Select`](crate::Select)'s.
pub const MAX_RADIO_CHOICES: usize = 4;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

struct Choice {
    key: SharedString,
    title: SharedString,
    line: SharedString,
    leading: Option<Icon>,
    tint: Option<Hsla>,
    picture: Option<Picture>,
}

#[derive(IntoElement)]
pub struct RadioChoices {
    id: ElementId,
    label: SharedString,
    choices: Vec<Choice>,
    chosen: usize,
    on_choose: Option<OnChoose>,
}

impl RadioChoices {
    /// `label` says what is chosen (its accessible name; the form's [`Field`](crate::Field)
    /// draws it). Each choice is `<id>-<key>`, its dot `<id>-<key>-dot`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            choices: Vec::new(),
            chosen: 0,
            on_choose: None,
        }
    }

    /// A kind: its title and the line that says what it means. More than
    /// [`MAX_RADIO_CHOICES`] is a defect: it panics.
    pub fn choice(
        mut self,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        line: impl Into<SharedString>,
    ) -> Self {
        assert!(
            self.choices.len() < MAX_RADIO_CHOICES,
            "radio choices offer at most four kinds; more is a Select"
        );
        self.choices.push(Choice {
            key: key.into(),
            title: title.into(),
            line: line.into(),
            leading: None,
            tint: None,
            picture: None,
        });
        self
    }

    /// An icon before the last choice's title.
    pub fn leading(mut self, glyph: Icon) -> Self {
        if let Some(choice) = self.choices.last_mut() {
            choice.leading = Some(glyph);
        }
        self
    }

    /// The last choice's icon in `tint` instead of the faint ink (a machine's colour):
    /// `<id>-<key>-leading` says its colour to the tests. The chosen one is marked by its dot.
    pub fn tint(mut self, tint: Hsla) -> Self {
        if let Some(choice) = self.choices.last_mut() {
            choice.tint = Some(tint);
        }
        self
    }

    /// A picture of the application's before the last choice's title, in place of an icon. Where some
    /// choices have one, the titles of the others start at the same place.
    pub fn picture(mut self, picture: Picture) -> Self {
        if let Some(choice) = self.choices.last_mut() {
            choice.picture = Some(picture);
        }
        self
    }

    pub fn chosen(mut self, index: usize) -> Self {
        self.chosen = index;
        self
    }

    /// Called with the index of the choice clicked, when it is not the chosen one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RadioChoices {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let name = |key: &SharedString, part: Option<&str>| {
            let text = match part {
                Some(part) => format!("{key}-{part}"),
                None => key.to_string(),
            };
            match &self.id {
                ElementId::Name(id) => ElementId::Name(format!("{id}-{text}").into()),
                other => ElementId::NamedChild(Arc::new(other.clone()), text.into()),
            }
        };
        let has_pictures = self.choices.iter().any(|choice| choice.picture.is_some());
        // A picture is taller than the line of its title, whose middle the ring keeps.
        let over_line = match has_pictures {
            true => (f32::from(PICTURE) - drawn_line(FontRole::Ui, 13., 20.)).max(0.) / 2.,
            false => 0.,
        };
        let choices = self.choices.iter().enumerate().map(|(index, choice)| {
            let chosen = index == self.chosen;
            let dot_id = name(&choice.key, Some("dot"));
            let grown = grow(dot_id.clone(), chosen, PANEL, window, cx);
            let mut row = div()
                .id(name(&choice.key, None))
                .named(Role::RadioButton, choice.title.clone())
                .aria_selected(chosen)
                .toggled(chosen)
                .flex()
                .items_start()
                .gap(px(10.))
                .pt(px(6.))
                .pb(px(6.))
                .pl(px(6.))
                .pr(px(10.))
                .ml(px(-6.));
            if !chosen && let Some(on_choose) = self.on_choose.clone() {
                row = row
                    .cursor_pointer()
                    .clicked(window, move |_, window, cx| on_choose(index, window, cx));
            } else {
                row = row.idle(false);
            }
            let leading_id = name(&choice.key, Some("leading"));
            let before = match &choice.picture {
                Some(picture) => Some(picture.seat(leading_id, PICTURE, window, cx)),
                None => choice.leading.map(|glyph| {
                    let ink = choice.tint.unwrap_or(p.faint);
                    crate::seen::note_colour(&leading_id, ink);
                    icon(glyph).size(px(12.)).text_color(ink).into_any_element()
                }),
            };
            let before = match has_pictures {
                true => Some(place(PICTURE, before)),
                false => before,
            };
            let title = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_lines(FontRole::Ui, 13., 20.)
                .medium()
                .text_color(p.text)
                .children(before)
                .child(
                    div()
                        .id(name(&choice.key, Some("title")))
                        .says_again(choice.title.clone())
                        .child(choice.title.clone())
                        .test_support(),
                );
            let line = div()
                .id(name(&choice.key, Some("line")))
                .says(choice.line.clone())
                .text_lines(FontRole::Ui, 12., 17.)
                .text_color(p.faint)
                .child(choice.line.clone())
                .test_support();
            let words = div().flex().flex_col().child(title).child(line);
            selectable(row, chosen, move |d, hover, on| {
                let ring = div()
                    .mt(px(2. + over_line + lowered(FontRole::Ui, 13., 20.)))
                    .size(px(16.))
                    .flex_none()
                    .surface(Surface::full().line(mix(p.line2, p.acc, on)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id(dot_id)
                            .size(px(8. * grown))
                            .corners(Radius::Full)
                            .bg(p.acc)
                            .test_support(),
                    );
                d.surface(Surface::new(Round::Control.or(px(8.))).fill(p.hover.opacity(hover)))
                    .child(ring)
                    .child(words)
            })
        });
        div()
            .id(self.id.clone())
            .named(Role::RadioGroup, self.label)
            .flex()
            .flex_col()
            .items_start()
            .gap(px(2.).max(apart()))
            .children(choices)
            .test_support()
    }
}
