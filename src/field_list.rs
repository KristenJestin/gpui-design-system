//! `FieldList`: several values of one field, a line each (the addresses of a person). The first is
//! the main one: it says so, and each other has the button that makes it the first. One is added
//! under them and takes the caret, one is removed by its cross. A single line is a plain field:
//! there is no first among one, and nothing to remove.
//!
//! A line that comes unfolds, one that is removed folds away, and the one made the first slides to
//! its place as the others make room, over [`PANEL`](crate::motion::PANEL); what the lines gain
//! once they are two unfolds beside them.
//!
//! It is an entity, which holds the texts: [`values`](FieldList::values) are those that are not
//! empty, in order, and [`FieldListEvent::Changed`] says the user changed them. Its label is a
//! [`Field`](crate::Field)'s, drawn above it.
//!
//! Its parts, for a test: the list `<id>`, its lines `<id>-<n>` numbered as they came, from 0, each
//! with its text `<id>-<n>-text`, its button `<id>-<n>-first` (its words once it is the first) and its
//! cross `<id>-<n>-remove`, and the button `<id>-add`.

use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, ElementId, Entity, EventEmitter, Focusable as _,
    InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString, Styled,
    Subscription, TestSupportExt, WeakEntity, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::field::follow_theme;
use crate::icons::Icon;
use crate::ids::part;
use crate::in_place::take_focus;
use crate::listing::{Item, Listing};
use crate::reveal::{changing, sideways};
use crate::text_field::TextField;
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

/// The space under each line, which comes and goes with it.
const GAP: f32 = 8.;

/// The user changed the values: a line was written in, added, removed or made the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldListEvent {
    Changed,
}

/// What the list says, in the application's words; the default is in English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldListWords {
    /// At the end of the first line, once there are two.
    pub first: SharedString,
    /// The button of each other line.
    pub make_first: SharedString,
    /// The cross of a line.
    pub remove: SharedString,
    /// The button that adds a line.
    pub add: SharedString,
    /// An example of a value.
    pub placeholder: SharedString,
}

impl Default for FieldListWords {
    fn default() -> Self {
        Self {
            first: "First".into(),
            make_first: "Make first".into(),
            remove: "Remove".into(),
            add: "Add another".into(),
            placeholder: SharedString::default(),
        }
    }
}

struct Line {
    key: usize,
    input: Entity<InputState>,
    _changes: Subscription,
}

pub struct FieldList {
    id: SharedString,
    label: SharedString,
    words: FieldListWords,
    lines: Vec<Line>,
    /// How many lines there have been: the next one's number.
    made: usize,
    /// The lines as they are drawn, those that fold away included.
    listing: Listing<Entity<InputState>>,
}

impl EventEmitter<FieldListEvent> for FieldList {}

impl FieldList {
    /// The list `id` of `values`, each a value of what `label` says ("Address"). With none, it has one
    /// empty line.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        values: impl IntoIterator<Item = SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut list = Self {
            id: id.into(),
            label: label.into(),
            words: FieldListWords::default(),
            lines: Vec::new(),
            made: 0,
            listing: Listing::default().at_rest(),
        };
        for value in values {
            list.push(value, window, cx);
        }
        if list.lines.is_empty() {
            list.push(SharedString::default(), window, cx);
        }
        list
    }

    pub fn words(mut self, words: FieldListWords) -> Self {
        self.words = words;
        self
    }

    /// The values that are not empty, the first one first, without the spaces around them.
    pub fn values(&self, cx: &App) -> Vec<SharedString> {
        self.lines
            .iter()
            .map(|line| line.input.read(cx).value().trim().to_owned())
            .filter(|value| !value.is_empty())
            .map(SharedString::from)
            .collect()
    }

    fn push(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        if !value.is_empty() {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let changes = cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.emit(FieldListEvent::Changed);
            }
        });
        self.lines.push(Line {
            key: self.made,
            input,
            _changes: changes,
        });
        self.made += 1;
    }

    /// An empty line under the others, the caret in it.
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.push(SharedString::default(), window, cx);
        if let Some(line) = self.lines.last() {
            take_focus(&line.input, window, cx);
        }
        cx.emit(FieldListEvent::Changed);
        cx.notify();
    }

    fn remove(&mut self, key: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.at(key).filter(|_| self.lines.len() > 1) else {
            return;
        };
        let gone = self.lines.remove(at);
        // The keyboard was on the line that goes: it is given to the one that takes its place.
        let had = gone.input.focus_handle(cx).contains_focused(window, cx);
        if had || window.last_input_was_keyboard() {
            take_focus(&self.lines[at.min(self.lines.len() - 1)].input, window, cx);
        }
        cx.emit(FieldListEvent::Changed);
        cx.notify();
    }

    fn make_first(&mut self, key: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.at(key).filter(|at| *at > 0) else {
            return;
        };
        let line = self.lines.remove(at);
        // The button that was pressed is no more.
        if window.last_input_was_keyboard() {
            take_focus(&line.input, window, cx);
        }
        self.lines.insert(0, line);
        cx.emit(FieldListEvent::Changed);
        cx.notify();
    }

    fn at(&self, key: usize) -> Option<usize> {
        self.lines.iter().position(|line| line.key == key)
    }
}

/// `f` on the list, if it is still there.
fn on_list(
    list: &WeakEntity<FieldList>,
    f: impl Fn(&mut FieldList, &mut Window, &mut Context<FieldList>) + 'static,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static {
    let list = list.clone();
    move |_, window, cx| {
        list.update(cx, |list, cx| f(list, window, cx)).ok();
    }
}

impl Render for FieldList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let id = ElementId::Name(self.id.clone());
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.listing.sync(
            self.lines
                .iter()
                .map(|line| (line.key.to_string(), line.input.clone())),
            now,
            reduce,
        );
        let several = self.lines.len() > 1;
        let this = cx.entity().downgrade();
        let first = self.lines.first().map(|line| line.key.to_string());
        let rows: Vec<_> = self
            .listing
            .rows()
            .map(|row| (row.key.to_owned(), row.value.clone(), row.placement))
            .collect();
        let count = rows.len();
        let mut drawn = Vec::with_capacity(count);
        for (at, (key, input, placement)) in rows.into_iter().enumerate() {
            let number: usize = key.parse().unwrap_or_default();
            let row = part(&id, &key);
            let is_first = first.as_ref() == Some(&key);
            let shown = several && !placement.is_gone();
            let words = match is_first {
                true => self.words.first.clone(),
                false => self.words.make_first.clone(),
            };
            let first_id = part(&row, "first");
            let make = on_list(&this, move |list, window, cx| {
                list.make_first(number, window, cx)
            });
            // The button turns into the word it asked for.
            let mark = changing(part(&row, "mark"), words, move |words| match is_first {
                true => div()
                    .id(first_id)
                    .says(words.clone())
                    .px(px(9.))
                    .text_in(FontRole::Ui, 12.)
                    .text_color(p.faint)
                    .whitespace_nowrap()
                    .child(words)
                    .test_support()
                    .into_any_element(),
                false => Button::quiet(first_id, words)
                    .own_stop()
                    .on_click(make)
                    .into_any_element(),
            });
            let mark = sideways(part(&row, "mark-shown"), shown, mark, window, cx);
            let remove = on_list(&this, move |list, window, cx| {
                list.remove(number, window, cx)
            });
            let remove = Button::icon(part(&row, "remove"), Icon::Close, self.words.remove.clone())
                .own_stop()
                .on_click(remove);
            let remove = div().pl(px(6.)).child(remove);
            let remove = sideways(part(&row, "remove-shown"), shown, remove, window, cx);
            let label = match several {
                true => format!("{} {}", self.label, at + 1).into(),
                false => self.label.clone(),
            };
            let mut field = TextField::new(row.clone(), &input, label)
                .placeholder(self.words.placeholder.clone());
            if let Some(mark) = mark {
                field = field.trailing(mark);
            }
            let line = div()
                .pb(px(GAP))
                .flex()
                .items_center()
                .child(div().flex_1().min_w_0().child(field))
                .children(remove);
            drawn.push(Item::new(part(&row, "line"), placement, line));
        }
        let one_more = on_list(&this, |list, window, cx| list.add(window, cx));
        let add = Button::quiet(part(&id, "add"), self.words.add.clone())
            .leading(Icon::Plus)
            .own_stop()
            .on_click(one_more);
        div()
            .id(id)
            .named(Role::Group, self.label.clone())
            .w_full()
            .flex()
            .flex_col()
            .children(drawn)
            .child(div().flex().child(add))
            .test_support()
    }
}
