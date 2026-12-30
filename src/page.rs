//! What a page is made of: its header ([`PageHeader`]), its sections ([`Section`]) and the line
//! an empty list is ([`EmptyLine`]) and what a page with nothing to show is ([`EmptyState`]).
//!
//! A page's column is [`space::COLUMN`](crate::space::COLUMN) wide at most, with
//! [`space::XXL`](crate::space::XXL) around it and between its sections.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::cut::tipped_when_cut;
use crate::icons::{Icon, icon};
use crate::ids::part as part_of;
use crate::interact::text_region;
use crate::look::{Shaped as _, Surface};
use crate::menu::Menu;
use crate::reveal::enter;
use crate::tag::Tag;
use crate::theme::palette;
use crate::tokens::{Round, tokens};
use crate::typography::{FontRole, Type};

/// The most text buttons a page header holds; the rest goes in its "⋯".
pub const MAX_HEADER_ACTIONS: usize = 2;

type OnClick = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

struct Action {
    id: ElementId,
    label: SharedString,
    leading: Option<Icon>,
    on_click: OnClick,
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.into()),
    }
}

/// A page's header: a breadcrumb back, the title with its path beside it, and on the title's line
/// at most two secondary buttons and one "⋯" menu for the rest (a destructive action is a
/// "Remove…" of that menu, never a button). Chips or a line can go under the title.
#[derive(IntoElement)]
pub struct PageHeader {
    id: ElementId,
    title: SharedString,
    path: Option<SharedString>,
    crumb: Option<AnyElement>,
    below: Vec<AnyElement>,
    actions: Vec<Action>,
    more: Option<Entity<Menu>>,
}

impl PageHeader {
    /// The header `id`, its title `<id>-title`, its path `<id>-path`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            path: None,
            crumb: None,
            below: Vec::new(),
            actions: Vec::new(),
            more: None,
        }
    }

    /// Mono, faint, beside the title: the folder the page is about.
    pub fn path(mut self, path: impl Into<SharedString>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Above the title: the way back to the page this one belongs to (`harbor /`).
    pub fn crumb(mut self, crumb: impl IntoElement) -> Self {
        self.crumb = Some(crumb.into_any_element());
        self
    }

    /// Under the title: chips, a line.
    pub fn below(mut self, element: impl IntoElement) -> Self {
        self.below.push(element.into_any_element());
        self
    }

    /// A secondary button on the title's line. A third is a defect: it panics; it belongs in
    /// [`PageHeader::more`].
    pub fn action(
        mut self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        leading: Option<Icon>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        assert!(
            self.actions.len() < MAX_HEADER_ACTIONS,
            "a page header holds at most two actions; the others go in its \"⋯\" menu"
        );
        self.actions.push(Action {
            id: id.into(),
            label: label.into(),
            leading,
            on_click: Rc::new(on_click),
        });
        self
    }

    /// The "⋯" at the end of the title's line: every other action, "Remove…" last.
    pub fn more(mut self, menu: Entity<Menu>) -> Self {
        self.more = Some(menu);
        self
    }
}

impl RenderOnce for PageHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let actions = self.actions.into_iter().map(|action| {
            let on_click = action.on_click.clone();
            let button = Button::secondary(action.id, action.label)
                .on_click(move |_, window, cx| on_click(window, cx));
            match action.leading {
                Some(glyph) => button.leading(glyph),
                None => button,
            }
        });
        let title = div()
            .id(part(&self.id, "title"))
            .named(Role::Heading, self.title.clone())
            .aria_level(1)
            .text_lines(FontRole::Title, 22., 30.)
            .semibold()
            .title_text()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(self.title.clone());
        // A title cut with an ellipsis says itself whole under the pointer.
        let title = tipped_when_cut(title, self.title, window, cx);
        let path = self.path.map(|path| {
            let line = div()
                .id(part(&self.id, "path"))
                .says(path.clone())
                .mono(12.)
                .text_color(p.faint)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .min_w_0()
                .child(path.clone());
            tipped_when_cut(line, path, window, cx)
        });
        let line = div()
            .flex()
            .items_center()
            .when_some(tokens().height().header, |d, least| d.min_h(least))
            .gap(px(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(10.))
                    .child(title)
                    .children(path),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .children(actions)
                    .children(self.more),
            );
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .text_color(p.text)
            .ui_text()
            .when_some(self.crumb, |d, crumb| {
                d.child(
                    div()
                        .mb(px(2.))
                        .text_in(FontRole::Ui, 13.)
                        .text_color(p.faint)
                        .child(crumb),
                )
            })
            .child(line)
            .when(!self.below.is_empty(), |d| {
                d.child(
                    div()
                        .mt(px(10.))
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(self.below),
                )
            })
            .test_support()
    }
}

/// A section of a page: a 30 px title row (its title, a count when it is a list, a mark and its
/// buttons on the right), one sentence that says what it is for, what goes under them, then its
/// content 12 px under.
#[derive(IntoElement)]
pub struct Section {
    id: ElementId,
    title: SharedString,
    count: Option<SharedString>,
    tag: Option<SharedString>,
    sentence: Option<SharedString>,
    trailing: Option<AnyElement>,
    actions: Vec<AnyElement>,
    under: Vec<AnyElement>,
    content: Vec<AnyElement>,
}

impl Section {
    /// The section `id`, its title `<id>-title`, its sentence `<id>-sentence`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            count: None,
            tag: None,
            sentence: None,
            trailing: None,
            actions: Vec::new(),
            under: Vec::new(),
            content: Vec::new(),
        }
    }

    /// How many it lists (or "1 running"), mono and faint after the title.
    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    /// A small bordered mono tag after the title: where a text comes from ("The app's
    /// default"). It is the element `<id>-tag`.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// What the section is for, in one sentence.
    pub fn sentence(mut self, sentence: impl Into<SharedString>) -> Self {
        self.sentence = Some(sentence.into());
        self
    }

    /// A button on the right of the title row: a secondary to add, a quiet for a lesser action.
    pub fn action(mut self, button: Button) -> Self {
        self.actions.push(button.into_any_element());
        self
    }

    /// Content at the right end of the title row, before its buttons: a mark of what the section
    /// applies to, as [`Field::trailing`](crate::Field::trailing) is on a field's label line.
    pub fn trailing(mut self, content: impl IntoElement) -> Self {
        self.trailing = Some(content.into_any_element());
        self
    }

    /// Content under the title and its sentence, with no gap of its own: what it holds brings
    /// its own space, so that a line that unfolds and folds away leaves the section as it was.
    pub fn under(mut self, content: impl IntoElement) -> Self {
        self.under.push(content.into_any_element());
        self
    }
}

impl ParentElement for Section {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Section {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        // A title and a tag are what a person named: cut with an ellipsis (the whole text in a
        // tooltip) so that the count and the buttons stay inside the page.
        let title = tipped_when_cut(
            div()
                .id(part(&self.id, "title"))
                .named(Role::Heading, self.title.clone())
                .aria_level(2)
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_in(FontRole::Title, 13.5)
                .semibold()
                .title_text()
                .child(self.title.clone()),
            self.title,
            window,
            cx,
        );
        let tag = self.tag.map(|tag| Tag::new(part(&self.id, "tag"), tag));
        let head = div()
            .min_h(px(30.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(title)
            .when_some(self.count, |d, count| {
                d.child(
                    div()
                        .id(part(&self.id, "count"))
                        .says(count.clone())
                        .mono(11.)
                        .text_color(p.faint)
                        .child(count)
                        .test_support(),
                )
            })
            .children(tag)
            .child(div().flex_1())
            .children(
                self.trailing
                    .map(|trailing| div().flex_none().child(trailing)),
            )
            .children(self.actions);
        let sentence = self.sentence.map(|sentence| {
            div()
                .id(part(&self.id, "sentence"))
                .says(sentence.clone())
                .mt(px(6.))
                .max_w(px(640.))
                .text_in(FontRole::Ui, 13.)
                .text_color(p.mute)
                .child(sentence)
                .test_support()
        });
        // One block: what goes under the title brings its own space, the section's gap none.
        let top = div()
            .flex()
            .flex_col()
            .child(head)
            .children(sentence)
            .children(self.under);
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_color(p.text)
            .ui_text()
            .child(top)
            .children(self.content)
    }
}

/// What an empty list is: one dashed line saying what to add and why, with the button that adds
/// it when the section's header does not have it.
#[derive(IntoElement)]
pub struct EmptyLine {
    id: ElementId,
    glyph: Icon,
    text: SharedString,
    action: Option<AnyElement>,
    in_card: bool,
}

impl EmptyLine {
    pub fn new(id: impl Into<ElementId>, glyph: Icon, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            glyph,
            text: text.into(),
            action: None,
            in_card: false,
        }
    }

    /// The only line of a card, which is its frame: it has none of its own.
    pub fn in_card(mut self) -> Self {
        self.in_card = true;
        self
    }

    pub fn action(mut self, button: Button) -> Self {
        self.action = Some(button.into_any_element());
        self
    }
}

impl RenderOnce for EmptyLine {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        div()
            .id(self.id)
            .named(Role::Group, self.text.clone())
            .flex()
            .items_center()
            .gap(px(12.))
            .map(|d| match self.in_card {
                true => d
                    .min_h(tokens().height().setting.unwrap_or(px(52.)))
                    .px(px(14.))
                    .py(px(10.)),
                false => d
                    .p(px(16.))
                    .surface(Surface::new(Round::Card.or(px(12.))).line(p.line2).dashed()),
            })
            .ui_text()
            .text_in(FontRole::Ui, 13.)
            .text_color(p.mute)
            .child(icon(self.glyph).text_color(p.faint))
            .child(div().flex_1().min_w_0().child(self.text))
            .children(self.action)
            .test_support()
    }
}

/// What a page or a panel with nothing to show is: an icon, a title, up to two lines and up to two
/// buttons, in the middle of the room it is given. In a room too small for it, it starts at the
/// top and scrolls. Its parts arrive one after another; [`EmptyLine`] is the one line of an empty
/// list inside a page.
///
/// Its parts, for a test: `<id>` (the room), `<id>-icon`, `<id>-title`, `<id>-line-<n>` from 0 and
/// `<id>-actions`.
#[derive(IntoElement)]
pub struct EmptyState {
    id: ElementId,
    glyph: Icon,
    title: SharedString,
    lines: Vec<SharedString>,
    is_selectable: bool,
    actions: Vec<AnyElement>,
}

impl EmptyState {
    pub fn new(id: impl Into<ElementId>, glyph: Icon, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            glyph,
            title: title.into(),
            lines: Vec::new(),
            is_selectable: false,
            actions: Vec::new(),
        }
    }

    /// Its lines are selected with the pointer, to be copied: for what someone looks up or passes
    /// on, as an error. The window needs the `Root` of gpui-kit, as for any selectable text.
    pub fn selectable(mut self) -> Self {
        self.is_selectable = true;
        self
    }

    /// A line of text under the title, one or two; a third is a defect: it panics.
    pub fn line(mut self, text: impl Into<SharedString>) -> Self {
        assert!(
            self.lines.len() < 2,
            "an empty state says at most two lines"
        );
        self.lines.push(text.into());
        self
    }

    /// A button under the text, one or two; a third is a defect: it panics.
    pub fn action(mut self, button: Button) -> Self {
        assert!(
            self.actions.len() < 2,
            "an empty state offers at most two actions"
        );
        self.actions.push(button.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let part = |name: &str| part_of(&self.id, name);
        let glyph = div()
            .id(part("icon"))
            .flex()
            .justify_center()
            .child(icon(self.glyph).size(px(32.)).text_color(p.faint))
            .test_support();
        let is_selectable = self.is_selectable;
        let title = div()
            .id(part("title"))
            .says_again(self.title.clone())
            .text_in(FontRole::Title, 15.)
            .medium()
            .child(self.title.clone())
            .test_support();
        let lines: Vec<_> = self
            .lines
            .into_iter()
            .enumerate()
            .map(|(n, line)| {
                let id = part(&format!("line-{n}"));
                if !is_selectable {
                    let line = div().id(id).says(line.clone()).child(line).test_support();
                    return line.into_any_element();
                }
                let text = SelectableText::new(part(&format!("line-{n}-text")), line.clone())
                    .document_order(n as u64)
                    .selection_color(p.sel);
                // A selection does not know of centred lines: the box is as wide as its words,
                // and is centred instead.
                let words = text_region(id).says(line).min_w_0().text_left().child(text);
                div()
                    .flex()
                    .justify_center()
                    .child(words.test_support())
                    .into_any_element()
            })
            .collect();
        let actions = (!self.actions.is_empty()).then(|| {
            div()
                .id(part("actions"))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(8.))
                .pt(px(6.))
                .children(self.actions)
                .test_support()
        });
        // The margins centre it while there is room and give way when there is none: centring
        // by the parent would cut its top off.
        let column = div()
            .flex()
            .flex_col()
            .flex_none()
            .my_auto()
            .mx_auto()
            .w_full()
            .max_w(px(420.))
            .p(px(24.))
            .gap(px(8.))
            .text_center()
            .child(enter(part("enter-icon"), 0, glyph))
            .child(enter(part("enter-title"), 1, title))
            .when(!lines.is_empty(), |d| {
                d.child(enter(
                    part("enter-lines"),
                    2,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .text_color(p.mute)
                        .text_in(FontRole::Ui, 13.)
                        .children(lines),
                ))
            })
            .children(actions.map(|actions| enter(part("enter-actions"), 3, actions)));
        div()
            .id(self.id.clone())
            .named(Role::Group, self.title)
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .text_color(p.text)
            .ui_text()
            .child(column)
            .test_support()
    }
}
