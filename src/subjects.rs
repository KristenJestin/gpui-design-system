//! `Subjects`: the list of what the pages beside it are about (the pages of the settings), in groups. A
//! [`KeyList`] whose arrows go from one to another: one stop of the Tab key, over the names of the groups.
//! A subject may be inside another, set in under it, and one that is turned off says it in a word,
//! its ink fading over [`PANEL`].
//!
//! With a line under each, and moved from the field over it ([`Subjects::moved_by`]), it is also the list
//! of what a search found.
//!
//! Its parts, for a test: the list `<id>`, its subjects `<id>-subject-<key>`, each with the word it
//! says `<id>-subject-<key>-word`, and the names of its groups `<id>-group-<n>` from 0.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled, TestSupportExt,
    Window, div, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{fade, selectable};
use crate::key_list::{KeyList, ListKeys};
use crate::look::{Shaped as _, Surface};
use crate::motion::PANEL;
use crate::theme::{palette, radius};
use crate::tokens::{Round, icon_side, tokens};
use crate::typography::{FontRole, Type as _};

type OnChoose = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

/// How far a subject inside another is set in.
const INSIDE: f32 = 24.;
/// How much of its ink one that is off keeps.
const OFF: f32 = 0.55;

/// One subject: what it is called, and what it says of itself.
pub struct Subject {
    key: SharedString,
    name: SharedString,
    leading: Option<Icon>,
    line: Option<SharedString>,
    inside: bool,
    off: Option<SharedString>,
}

impl Subject {
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            leading: None,
            line: None,
            inside: false,
            off: None,
        }
    }

    pub fn leading(mut self, glyph: Icon) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// A line under the name: where a result was found.
    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        self.line = Some(line.into());
        self
    }

    /// It is a part of the subject above it.
    pub fn inside(mut self) -> Self {
        self.inside = true;
        self
    }

    /// What it is about is turned off, which `word` says; `None` while it is on.
    pub fn off(mut self, word: Option<SharedString>) -> Self {
        self.off = word;
        self
    }
}

enum Part {
    Group(SharedString),
    Subject(Subject),
}

#[derive(IntoElement)]
pub struct Subjects {
    id: ElementId,
    label: SharedString,
    scroll: ScrollHandle,
    max_height: Option<Pixels>,
    parts: Vec<Part>,
    chosen: Option<SharedString>,
    keys: Option<ListKeys>,
    on_choose: Option<OnChoose>,
    on_open: Option<OnChoose>,
}

impl Subjects {
    /// The list `id`, named `label` to a screen reader, at most `max_height` tall and scrolled by
    /// `scroll`, which the screen keeps; with `None` it is as tall as what it is in.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        scroll: &ScrollHandle,
        max_height: impl Into<Option<Pixels>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scroll: scroll.clone(),
            max_height: max_height.into(),
            parts: Vec::new(),
            chosen: None,
            keys: None,
            on_choose: None,
            on_open: None,
        }
    }

    /// A group starts, called `name`.
    pub fn group(mut self, name: impl Into<SharedString>) -> Self {
        self.parts.push(Part::Group(name.into()));
        self
    }

    pub fn subject(mut self, subject: Subject) -> Self {
        self.parts.push(Part::Subject(subject));
        self
    }

    /// The key of the subject that is shown.
    pub fn chosen(mut self, key: Option<SharedString>) -> Self {
        self.chosen = key;
        self
    }

    /// The field that takes `keys` moves the list too, as it moves a
    /// [`KeyList`](crate::KeyList::moved_by).
    pub fn moved_by(mut self, keys: &ListKeys) -> Self {
        self.keys = Some(keys.clone());
        self
    }

    /// Called with the key of the subject that is clicked, or that an arrow goes to.
    pub fn on_choose(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// A click and Enter call this one, and an arrow [`on_choose`](Self::on_choose): in a list of
    /// results the arrows go through them. Enter does in the field that moves the list too.
    pub fn on_open(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Subjects {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let keys: Vec<SharedString> = self
            .parts
            .iter()
            .filter_map(|part| match part {
                Part::Subject(subject) => Some(subject.key.clone()),
                Part::Group(_) => None,
            })
            .collect();
        let at = self
            .chosen
            .as_ref()
            .and_then(|chosen| keys.iter().position(|key| key == chosen));
        let mut list =
            KeyList::new(id.clone(), self.label, &self.scroll, self.max_height).chosen(at);
        if let Some(moves) = &self.keys {
            list = list.moved_by(moves);
        }
        let keys = Rc::new(keys);
        if let Some(on_open) = self.on_open.clone() {
            let keys = keys.clone();
            list = list.on_open(move |n, window, cx| on_open(&keys[n], window, cx));
        }
        if let Some(on_choose) = self.on_choose.clone() {
            list = list.on_choose(move |n, window, cx| on_choose(&keys[n], window, cx));
        }
        let on_click = self.on_open.or(self.on_choose);
        let mut groups = 0;
        for (at, part_of) in self.parts.into_iter().enumerate() {
            list = match part_of {
                Part::Group(name) => {
                    groups += 1;
                    let id = part(&id, &format!("group-{}", groups - 1));
                    list.heading(heading(id, name, at == 0, cx))
                }
                Part::Subject(subject) => {
                    let on = self.chosen.as_ref() == Some(&subject.key);
                    list.child(row(&id, subject, on, on_click.clone(), window, cx))
                }
            };
        }
        list
    }
}

fn heading(id: ElementId, name: SharedString, first: bool, cx: &App) -> AnyElement {
    div()
        .id(id)
        .named(Role::Heading, name.clone())
        .aria_level(2)
        .px(px(10.))
        .pt(px(if first { 4. } else { 14. }))
        .pb(px(4.))
        .text_lines(FontRole::Ui, 12., 17.)
        .medium()
        .text_color(palette(cx).faint)
        .child(name)
        .test_support()
        .into_any_element()
}

fn row(
    list: &ElementId,
    subject: Subject,
    on: bool,
    on_click: Option<OnChoose>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let p = palette(cx);
    let id = part(list, &format!("subject-{}", subject.key));
    let word_id = part(&id, "word");
    let gone = fade(word_id.clone(), subject.off.is_some(), PANEL, window, cx);
    crate::seen::note(&word_id, gone);
    // The word it said last is still read as it fades.
    let said = window.use_keyed_state(part(&id, "said"), cx, |_, _| SharedString::default());
    if let Some(word) = subject.off.clone().filter(|word| said.read(cx) != word) {
        said.update(cx, |said, _| *said = word);
    }
    let word = (gone > 0.).then(|| {
        let word = said.read(cx).clone();
        div()
            .id(word_id)
            .says_again(word.clone())
            .flex_none()
            .text_lines(FontRole::Ui, 12., 18.)
            .text_color(p.faint_over(if on { 1. } else { 0. }))
            .opacity(gone)
            .child(word)
            .test_support()
    });
    let row = div()
        .id(id)
        .named(Role::ListItem, subject.name.clone())
        .aria_selected(on)
        .when_some(subject.off, |d, word| d.aria_description(word))
        .min_h(tokens().height().row.unwrap_or(px(34.)))
        .when(subject.inside, |d| d.ml(px(INSIDE)))
        .px(px(10.))
        .py(px(6.))
        .flex()
        .items_center()
        .gap(px(10.))
        .text_lines(FontRole::Ui, 13., 18.);
    let row = match on_click {
        Some(on_click) => {
            let key = subject.key;
            row.cursor_pointer()
                .clicked(window, move |_, window, cx| on_click(&key, window, cx))
        }
        None => row.idle(false),
    };
    let kept = 1. - (1. - OFF) * gone;
    selectable(row, on, move |d, hover, on| {
        let ink = mix(mix(p.mute, p.text, hover), p.text, on);
        d.surface(Surface::new(Round::Control.or(radius::LIST_ROW)).fill(mix(
            p.hover.opacity(hover),
            p.sel,
            on,
        )))
        .children(subject.leading.map(|glyph| {
            icon(glyph)
                .flex_none()
                .size(px(icon_side(15.) * glyph.scale()))
                .text_color(ink.opacity(kept))
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .opacity(kept)
                .child(div().medium().text_color(ink).child(subject.name))
                .children(subject.line.map(|line| {
                    div()
                        .text_lines(FontRole::Ui, 12., 17.)
                        .text_color(p.faint_over(on))
                        .child(line)
                })),
        )
        .children(word)
    })
    .into_any_element()
}
