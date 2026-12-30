//! `QuoteChip`, a passage of a text taken into a field to be answered, and `QuoteBlock`, a passage
//! drawn as a block quote that can be clicked.
//!
//! A chip is a full-width line above a field: a quote icon, the passage's first words on one line
//! (cut with an ellipsis, the passage in the tooltip once it is cut), a chevron, and a remove
//! button (the kit's icon button, "Remove quote"). A click on the line calls `on_toggle` with the
//! state it asks for; while `open`, the slot the application gives (a field for the answer)
//! unfolds under the line and folds away when it closes. The line's fill and ink fade over
//! [`HOVER`](crate::motion::HOVER), the chevron turns over [`PANEL`](crate::motion::PANEL). The chip
//! does not come and go by itself: chips that are added and removed are the rows of a
//! [`Listing`](crate::Listing).
//!
//! A block is the whole passage, wrapped inside its frame, in the muted ink after a bar on its
//! left. With `on_click`, its fill fades in and its bar takes the accent under the pointer, over
//! `HOVER`.
//!
//! Parts, for a test: the chip `<id>`, its line `<id>-line` (it says its hover, 0 to 1), its words
//! `<id>-words`, its chevron `<id>-chevron`, its remove button `<id>-remove`, its slot `<id>-slot`;
//! the block `<id>` (it says its hover), its text `<id>-text`.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::color::mix;
use crate::cut::tipped_when_cut;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::hoverable;
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::reveal::presence;
use crate::seen;
use crate::space;
use crate::theme::palette;
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _, room};
use crate::unfolding::chevron;

type OnToggle = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The width of a block's bar.
const BAR: f32 = 3.;

/// The most of a passage a chip's tooltip says: the rest is the application's to show.
const TIP_CHARS: usize = 240;

/// The passage on one line, its runs of white space made one space, cut at `most` characters
/// with an ellipsis.
fn one_line(passage: &str, most: usize) -> String {
    let words = passage.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", words[..at].trim_end()),
        None => words,
    }
}

/// A passage taken into a field to be answered: see the [module](self).
#[derive(IntoElement)]
pub struct QuoteChip {
    id: ElementId,
    passage: SharedString,
    open: bool,
    slot: Option<AnyElement>,
    on_toggle: Option<OnToggle>,
    on_remove: Option<OnClick>,
}

impl QuoteChip {
    /// The chip `id` of `passage`, folded.
    pub fn new(id: impl Into<ElementId>, passage: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            passage: passage.into(),
            open: false,
            slot: None,
            on_toggle: None,
            on_remove: None,
        }
    }

    /// Whether its slot is unfolded.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What unfolds under the line while it is open: a field for the answer.
    pub fn slot(mut self, element: impl IntoElement) -> Self {
        self.slot = Some(element.into_any_element());
        self
    }

    /// Called with the state a click on the line asks for.
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called when the remove button is clicked.
    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for QuoteChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let look = look();
        let open = self.open;
        // The remove button keeps its whole height inside the border.
        let height = room(look.sizes.icon_button, FontRole::Ui, 12.5) + look.border * 2.;
        let first = one_line(&self.passage, usize::MAX);
        let words = tipped_when_cut(
            div()
                .id(part(&self.id, "words"))
                .min_w_0()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(first),
            one_line(&self.passage, TIP_CHARS),
            window,
            cx,
        );
        let remove = Button::icon(part(&self.id, "remove"), Icon::Close, "Remove quote").when_some(
            self.on_remove,
            |button, on_remove| {
                button.on_click(move |event, window, cx| on_remove(event, window, cx))
            },
        );
        let remove_slot = part(&self.id, "remove-slot");
        let chevron = chevron(part(&self.id, "chevron"), open, window, cx);
        let line_id = part(&self.id, "line");
        let mut line = div()
            .id(line_id.clone())
            .named(
                Role::Button,
                format!("Quote: {}", one_line(&self.passage, TIP_CHARS)),
            )
            .aria_expanded(open)
            .w_full()
            .h(height)
            .pl(space::step(space::SM))
            .flex()
            .items_center()
            .gap(space::step(space::SM))
            .text_in(FontRole::Ui, 12.5);
        if let Some(on_toggle) = self.on_toggle {
            line = line
                .cursor_pointer()
                .unfolds(window, open, move |window, cx| on_toggle(!open, window, cx));
        }
        let note = line_id.clone();
        let line = hoverable(line, move |d, t| {
            seen::note(&note, t);
            d.surface(
                Surface::new(Round::Control.or(px(7.)))
                    .fill(mix(p.field, p.card, t))
                    .line(mix(p.line2, p.focus_line, t)),
            )
            .text_color(mix(p.mute, p.text, t))
            .child(icon(Icon::Quote).size(px(12.)).text_color(p.faint))
            .child(words)
            .child(chevron.ink(mix(p.faint, p.text, t)))
            // The line under it does not open: stopped around the button, so that the button's
            // own release still lands.
            .child(
                div()
                    .id(remove_slot)
                    .flex_none()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(remove),
            )
        });
        div()
            .id(self.id.clone())
            .w_full()
            .flex()
            .flex_col()
            .child(line)
            .child(presence(
                part(&self.id, "slot"),
                open,
                div()
                    .w_full()
                    .pt(space::step(space::XS))
                    .children(self.slot),
            ))
            .test_support()
    }
}

/// A passage drawn as a block quote, which may be clicked: see the [module](self).
#[derive(IntoElement)]
pub struct QuoteBlock {
    id: ElementId,
    passage: SharedString,
    label: Option<SharedString>,
    on_click: Option<OnClick>,
}

impl QuoteBlock {
    /// The block `id` of `passage`.
    pub fn new(id: impl Into<ElementId>, passage: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            passage: passage.into(),
            label: None,
            on_click: None,
        }
    }

    /// What a click on it does, for the accessible label: "Show where it was written".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called when it is clicked.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for QuoteBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let clickable = self.on_click.is_some();
        let label = match &self.label {
            Some(label) => format!("{label}: {}", one_line(&self.passage, TIP_CHARS)),
            None => one_line(&self.passage, TIP_CHARS),
        };
        let text = div()
            .id(part(&self.id, "text"))
            .min_w_0()
            .flex_1()
            .says(self.passage.clone())
            .child(self.passage.clone())
            .test_support();
        let mut block = div()
            .id(self.id.clone())
            .named(
                match clickable {
                    true => Role::Button,
                    false => Role::Blockquote,
                },
                label,
            )
            .w_full()
            .min_w_0()
            .flex()
            .gap(space::step(space::SM))
            .p(space::step(space::XS));
        if let Some(on_click) = self.on_click {
            block = block
                .cursor_pointer()
                .clicked(window, move |event, window, cx| on_click(event, window, cx));
        }
        let note = self.id.clone();
        hoverable(block, move |d, t| {
            let t = if clickable { t } else { 0.0 };
            seen::note(&note, t);
            d.surface(Surface::new(Round::Small.or(px(4.))).fill(p.hover.opacity(t)))
                .text_color(mix(p.mute, p.text, t * 0.5))
                .child(
                    div()
                        .flex_none()
                        .w(px(BAR))
                        .corners(Radius::Px(px(BAR)))
                        .bg(mix(p.line2, p.acc, t)),
                )
                .child(text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::one_line;

    #[test]
    fn a_passage_on_one_line_is_its_words_cut_with_an_ellipsis() {
        assert_eq!(one_line("  Which\n\n port   now? ", 99), "Which port now?");
        assert_eq!(one_line("one two three", 7), "one two…");
        assert_eq!(one_line("été là", 3), "été…");
    }
}
