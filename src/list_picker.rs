//! `ListPicker`: a list one adds to: what was picked among several things, a line each with its
//! sentence and its cross, and the button under them that opens the list of the others. It is what a
//! [`ChipPicker`](crate::ChipPicker) is, for things that need more than a word.
//!
//! The value is the application's, a list of keys in the order they were added: it is told the new
//! one. A line unfolds as it comes and folds away as it goes over [`PANEL`](crate::motion::PANEL); the
//! frame does with the first and the last one, and a sentence takes its place while there is none.
//! The button folds away once nothing is left to add.
//!
//! Its parts, for a test: the picker `<id>`, its lines `<id>-line-<key>` (each with `<id>-line-<key>-remove`),
//! what is said while there is none `<id>-none`, and the button `<id>-add`, whose list is a
//! [`Select`]'s: `<id>-add-menu`, its options `<id>-add-option-<key>`.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::icons::Icon;
use crate::ids::part;
use crate::listing::{Item, Listing};
use crate::look::{Shaped as _, Surface, look};
use crate::picture::place;
use crate::reveal::presence;
use crate::select::{Select, SelectOption, place_of};
use crate::setting::SettingRow;
use crate::space;
use crate::theme::{palette, radius};
use crate::tokens::{Round, card_line};
use crate::typography::{FontRole, Type as _};

type Removes = Rc<dyn Fn(&str) -> SharedString>;
type OnChange = Rc<dyn Fn(Vec<SharedString>, &mut Window, &mut App) + 'static>;

struct Picked {
    lines: Listing<SelectOption>,
    add: FocusHandle,
    /// The cross of the line that was added last, which has the keyboard once nothing is left to add.
    last: FocusHandle,
}

#[derive(IntoElement)]
pub struct ListPicker {
    id: ElementId,
    label: SharedString,
    options: Vec<SelectOption>,
    chosen: Vec<SharedString>,
    add: SharedString,
    none: SharedString,
    removes: Removes,
    on_change: Option<OnChange>,
}

impl ListPicker {
    /// The picker `id`, named `label` to a screen reader: a [`Field`](crate::Field) draws it above.
    /// `chosen` is the value, the keys of `options` in the order they were added.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = SelectOption>,
        chosen: impl IntoIterator<Item = SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().collect(),
            chosen: chosen.into_iter().collect(),
            add: "Add".into(),
            none: "None".into(),
            removes: Rc::new(|name| format!("Remove {name}").into()),
            on_change: None,
        }
    }

    /// What the button that adds one says ("Add a guest").
    pub fn adds(mut self, words: impl Into<SharedString>) -> Self {
        self.add = words.into();
        self
    }

    /// What it means that there is none, in a sentence.
    pub fn none(mut self, words: impl Into<SharedString>) -> Self {
        self.none = words.into();
        self
    }

    /// What the cross of a line says, from its name: "Remove <name>" unless told.
    pub fn removes<W: Into<SharedString>>(mut self, words: impl Fn(&str) -> W + 'static) -> Self {
        self.removes = Rc::new(move |name| words(name).into());
        self
    }

    /// Called with the whole new list of keys when a line is removed or added.
    pub fn on_change(
        mut self,
        f: impl Fn(Vec<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ListPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let state = window.use_keyed_state(part(&id, "picked"), cx, |_, cx| Picked {
            lines: Listing::default().at_rest(),
            add: cx.focus_handle(),
            last: cx.focus_handle(),
        });
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let (options, chosen) = (self.options, self.chosen);
        let picked = chosen.iter().map(|key| {
            let known = options.iter().find(|option| option.key() == *key);
            let option = known
                .cloned()
                .unwrap_or_else(|| SelectOption::new(key.clone(), key.clone()));
            (key.to_string(), option)
        });
        let (lines, focus, last) = state.update(cx, |state, _| {
            state.lines.sync(picked, now, reduce);
            let lines: Vec<_> = state
                .lines
                .rows()
                .map(|row| (row.value.clone(), row.placement))
                .collect();
            (lines, state.add.clone(), state.last.clone())
        });
        let last_key = chosen.last().cloned();
        let seat = place_of(&options);
        let rows: Vec<_> = lines
            .into_iter()
            .enumerate()
            .map(|(at, (option, placement))| {
                let row = part(&id, &format!("line-{}", option.key()));
                let is_last = last_key.as_ref() == Some(&option.key());
                let (key, chosen) = (option.key(), chosen.clone());
                let (on_change, focus) = (self.on_change.clone(), focus.clone());
                let take_out = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    let mut next = chosen.clone();
                    next.retain(|kept| *kept != key);
                    // The cross goes with its line: the keyboard goes to what adds one.
                    if window.last_input_was_keyboard() {
                        let focus = focus.clone();
                        window.defer(cx, move |window, cx| window.focus(&focus, cx));
                    }
                    if let Some(on_change) = on_change.as_ref().filter(|_| next != chosen) {
                        on_change(next, window, cx);
                    }
                };
                let remove = Button::icon(
                    part(&row, "remove"),
                    Icon::Close,
                    (self.removes)(&option.title),
                )
                .own_stop()
                .when(is_last, |button| button.track_focus(&last))
                .on_click(take_out);
                let mut line = SettingRow::new(row.clone(), option.title.clone()).control(remove);
                if let Some(sentence) = option.line.clone() {
                    line = line.line(sentence);
                }
                if seat > px(0.) {
                    let mark = option.before(part(&row, "leading"), seat, window, cx);
                    line = line.leading(place(seat, mark));
                }
                let over = (at > 0).then(|| div().h(look().border).bg(p.line));
                let content = div().flex().flex_col().children(over).child(line);
                Item::new(part(&row, "item"), placement, content)
            })
            .collect();
        let frame = div()
            .id(part(&id, "lines"))
            .w_full()
            .surface(
                Surface::new(Round::Card.or(radius::CARD))
                    .fill(p.card)
                    .line(card_line(&p)),
            )
            .children(rows)
            .test_support();
        let none = div()
            .id(part(&id, "none"))
            .says(self.none.clone())
            .text_lines(FontRole::Ui, 12.5, 18.)
            .text_color(p.mute)
            .child(self.none)
            .test_support();
        let left: Vec<_> = options
            .into_iter()
            .filter(|option| !chosen.contains(&option.key()))
            .collect();
        let is_left = !left.is_empty();
        let keys: Vec<_> = left.iter().map(SelectOption::key).collect();
        let is_empty = chosen.is_empty();
        let on_change = self.on_change;
        let add = Select::adding(part(&id, "add"), self.add, left)
            .track_focus(&focus)
            .on_choose(move |at, window, cx| {
                if let (Some(key), Some(on_change)) = (keys.get(at), &on_change) {
                    let next = chosen.iter().cloned().chain([key.clone()]).collect();
                    // The button goes with the last one: the keyboard goes to the cross of its line.
                    if keys.len() == 1 {
                        let last = last.clone();
                        window.defer(cx, move |window, cx| window.focus(&last, cx));
                    }
                    on_change(next, window, cx);
                }
            });
        div()
            .id(id.clone())
            .named(Role::Group, self.label)
            .w_full()
            .flex()
            .flex_col()
            .child(presence(part(&id, "frame"), !is_empty, frame))
            .child(presence(part(&id, "none-shown"), is_empty, none))
            .child(presence(part(&id, "add-shown"), is_left, add).space(space::step(space::SM)))
            .test_support()
    }
}
