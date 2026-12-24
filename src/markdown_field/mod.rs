//! `MarkdownField`: a Markdown text read and written in the same place, with no mode to enter. It
//! is drawn as a page (titles in their sizes, lists, tables, code); a click puts the caret in it,
//! and what is typed goes into its Markdown where the caret is. What is not touched stays as its
//! author wrote it.
//!
//! The application keeps nothing of it: [`text`](MarkdownField::text) gives the Markdown,
//! [`MarkdownFieldEvent::Changed`] says that the user changed it, and
//! [`set_text`](MarkdownField::set_text) puts another in place, the caret and the place read
//! staying where they are. A long text builds the passages in sight.
//!
//! Around its passages, which [`passages`](MarkdownField::passages) lists: a line in the margin
//! ([`set_marked`](MarkdownField::set_marked)), a fill that fades
//! ([`set_lit`](MarkdownField::set_lit)), an element of the application under one
//! ([`set_under`](MarkdownField::set_under)).
//!
//! The caret does not blink: a text at rest asks for no frame.

mod source;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::base::text::TextViewStyle;
use gpui_kit::base::text::editor_host::{
    BlockNode, CodeBlock, FlowPosition, InlineNode, LeafGeometry, LinkMark, Paragraph,
    RenderContext, TextMark, collect_leaf_geometry,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, FontWeight, GlobalElementId,
    HighlightStyle, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId,
    ListAlignment, ListOffset, ListState, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, UTF16Selection, WeakEntity, Window, div,
    fill, list, point, px, size,
};

pub use source::PassageKind;
use source::{Line, Spot, Text};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::interact::{fade, hoverable};
use crate::look::{Radius, Shaped as _, Side, look};
use crate::motion::{Motion, PANEL};
use crate::reveal::presence;
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

/// The size of its text and the height of a line, in its size.
const SIZE: f32 = 15.;
const LINE: f32 = 1.65;
/// How far what an item holds is from its mark.
const UNDER: f32 = 22.;
/// The widest its column gets, its padding included, and that padding.
const COLUMN: f32 = 728.;
const PADDING: f32 = 32.;
/// How far the line of a marked passage is from its words.
const MARGIN: f32 = 16.;
/// How far the fill of a passage goes past its words.
const AROUND: f32 = 5.;
/// The changes undone at most.
const UNDONE: usize = 200;

/// What the field says to what holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownFieldEvent {
    /// The user changed the text.
    Changed,
    /// It scrolled: another title may be the one read.
    Scrolled,
}

impl EventEmitter<MarkdownFieldEvent> for MarkdownField {}

/// A passage of the text, as the application sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub kind: PassageKind,
    /// Its words, without their marks.
    pub words: String,
    /// Where it is written in [`MarkdownField::text`].
    pub source: Range<usize>,
}

type Under = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Highlighter = Rc<dyn Fn(&str, &str, &App) -> Vec<(Range<usize>, HighlightStyle)>>;
type OnLink = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A passage as it is drawn: its number keeps what it is through a change of the others.
struct Row {
    id: u64,
    line: Line,
}

/// Where the words in sight were drawn last, by their row's number and their leaf.
type Placed = Rc<RefCell<HashMap<u64, LeafGeometry>>>;

/// The leaves of a row keep their numbers together.
const LEAVES: u64 = 256;

pub struct MarkdownField {
    id: SharedString,
    label: SharedString,
    text: Text,
    rows: Vec<Row>,
    next: u64,
    list: ListState,
    focus: FocusHandle,
    me: WeakEntity<Self>,
    editable: bool,
    placed: Placed,
    /// Where the caret goes back to across lines shorter than it was.
    column: Option<Pixels>,
    selecting: bool,
    /// What a keyboard is composing, in the source.
    composing: Option<Range<usize>>,
    undo: Vec<Text>,
    redo: Vec<Text>,
    /// The last change was a letter typed after another: both are undone at once.
    typing: bool,
    marked: HashSet<usize>,
    marked_label: SharedString,
    lit: HashSet<usize>,
    under: Vec<(usize, SharedString, Under)>,
    /// What was under a passage last, drawn while it folds away.
    leaving: Vec<(usize, SharedString, Under)>,
    /// When what came under one last did: it unfolds then, not as it is scrolled to.
    came: Vec<(SharedString, Instant)>,
    highlighter: Option<Highlighter>,
    on_link: Option<OnLink>,
    glide: Option<(Motion, f32, f32)>,
}

impl Focusable for MarkdownField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl MarkdownField {
    /// The field `id` on `text`: its passages `<id>-<n>`, the line in the margin of one
    /// `<id>-<n>-mark`. `label` is its name for an accessibility client.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(600.));
        let field = cx.entity().downgrade();
        list.set_scroll_handler(move |_, _, cx| {
            field
                .update(cx, |_, cx| cx.emit(MarkdownFieldEvent::Scrolled))
                .ok();
        });
        let mut made = Self {
            id: id.into(),
            label: label.into(),
            text: Text::new(text),
            rows: Vec::new(),
            next: 0,
            list,
            focus: cx.focus_handle().tab_stop(true),
            me: cx.entity().downgrade(),
            editable: true,
            placed: Placed::default(),
            column: None,
            selecting: false,
            composing: None,
            undo: Vec::new(),
            redo: Vec::new(),
            typing: false,
            marked: HashSet::new(),
            marked_label: SharedString::default(),
            lit: HashSet::new(),
            under: Vec::new(),
            leaving: Vec::new(),
            came: Vec::new(),
            highlighter: None,
            on_link: None,
            glide: None,
        };
        made.follow();
        made
    }

    /// How a block of code is inked, by its text and its language.
    pub fn highlighter(
        mut self,
        f: impl Fn(&str, &str, &App) -> Vec<(Range<usize>, HighlightStyle)> + 'static,
    ) -> Self {
        self.highlighter = Some(Rc::new(f));
        self
    }

    /// What a click on a link does; the system opens it otherwise.
    pub fn on_link(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_link = Some(Rc::new(f));
        self
    }

    /// The Markdown, without the empty line the caret may stand on.
    pub fn text(&self) -> String {
        self.text.settled()
    }

    /// Puts `text` in place of what it says, not as a change of the user's: the caret stays in
    /// its passage, and what is read where it is. What was undone before is of another text.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text.settled() == text {
            return;
        }
        let lines: Vec<Line> = self.rows.iter().map(|row| row.line.clone()).collect();
        let spots = [self.text.caret, self.text.anchor].map(|at| self.text.spot(&lines, at));
        let was: Vec<u64> = self.rows.iter().map(|row| row.id).collect();
        self.text = Text::new(text);
        self.follow();
        let places = spots.map(|spot| self.kept(&was, spot));
        (self.text.caret, self.text.anchor) = (places[0], places[1]);
        (self.undo, self.redo) = (Vec::new(), Vec::new());
        (self.typing, self.composing, self.column) = (false, None, None);
        cx.notify();
    }

    /// Where a spot among the rows `was` is now: in the same passage, or the one at its place.
    fn kept(&self, was: &[u64], spot: Spot) -> usize {
        let id = was.get(spot.line);
        let line = self.rows.iter().position(|row| Some(&row.id) == id);
        let line = line.unwrap_or(spot.line.min(self.rows.len().saturating_sub(1)));
        let Some(row) = self.rows.get(line) else {
            return 0;
        };
        let leaf = spot.leaf.min(row.line.leaves.len().saturating_sub(1));
        let Some(text) = row.line.leaves.get(leaf).map(|leaf| &leaf.text) else {
            return row.line.source.start;
        };
        let mut at = spot.at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        self.written(Spot { line, leaf, at })
    }

    /// Whether the user writes in it; they read and copy it otherwise.
    pub fn set_editable(&mut self, editable: bool, cx: &mut Context<Self>) {
        if self.editable != editable {
            self.editable = editable;
            cx.notify();
        }
    }

    /// Its passages, in order.
    pub fn passages(&self) -> impl Iterator<Item = Passage> + '_ {
        self.rows.iter().map(|row| Passage {
            kind: row.line.kind,
            words: words_of(&row.line),
            source: row.line.source.clone(),
        })
    }

    /// The passages with a line in their margin, which `label` says.
    pub fn set_marked(
        &mut self,
        marked: HashSet<usize>,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if self.marked != marked {
            (self.marked, self.marked_label) = (marked, label.into());
            cx.notify();
        }
    }

    /// The passages that are filled, what is new for a moment.
    pub fn set_lit(&mut self, lit: HashSet<usize>, cx: &mut Context<Self>) {
        if self.lit != lit {
            self.lit = lit;
            cx.notify();
        }
    }

    /// What is drawn under some passages: the passage, a name of its own, what draws it. One that
    /// is new unfolds, one that is gone folds away.
    pub fn set_under(&mut self, under: Vec<(usize, SharedString, Under)>, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.came = (under.iter())
            .filter(|(_, name, _)| !self.under.iter().any(|(_, kept, _)| kept == name))
            .map(|(_, name, _)| (name.clone(), now))
            .collect();
        let gone = std::mem::take(&mut self.under).into_iter();
        self.leaving = gone
            .filter(|(_, name, _)| !under.iter().any(|(_, kept, _)| kept == name))
            .collect();
        for (at, ..) in self.leaving.iter().chain(&under) {
            let at = (*at).min(self.rows.len().saturating_sub(1));
            if at < self.rows.len() {
                self.list.remeasure_items(at..at + 1);
            }
        }
        self.under = under;
        cx.notify();
    }

    /// Brings a passage under the top: it glides there when it knows how far it is.
    pub fn go_to(&mut self, passage: usize, cx: &mut Context<Self>) {
        let (now, reduce) = (cx.background_executor().now(), cx.reduce_motion());
        match self.list.bounds_for_item(passage) {
            Some(bounds) => {
                let mut motion = Motion::settled(0.);
                motion.animate(1., PANEL, now, reduce);
                let distance = bounds.top() - self.list.viewport_bounds().top();
                self.glide = Some((motion, f32::from(distance), 0.));
            }
            None => self.list.scroll_to(ListOffset {
                item_ix: passage,
                offset_in_item: px(0.),
            }),
        }
        cx.notify();
    }

    /// Back to its first passage, at once.
    pub fn to_start(&mut self, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset::default());
        cx.notify();
    }

    /// How far the top of a passage is under the top of what is in sight; none when it is above
    /// it, or not drawn yet.
    pub fn top_of(&self, passage: usize) -> Option<Pixels> {
        let bounds = self.list.bounds_for_item(passage)?;
        Some(bounds.top() - self.list.viewport_bounds().top())
    }

    /// The first passage in sight.
    pub fn first_in_sight(&self) -> usize {
        self.list.logical_scroll_top().item_ix
    }

    /// Reads the passages again after a change of the text: those that look the same stay the
    /// ones they were, measured already.
    fn follow(&mut self) {
        let lines = match self.editable {
            true => self.text.lines(),
            false => source::lines(&self.text.source, None),
        };
        let was = std::mem::take(&mut self.rows);
        let (old, new) = (was.len(), lines.len());
        let same = |(row, line): &(&Row, &Line)| row.line.looks_like(line);
        let first = was.iter().zip(&lines).take_while(same).count();
        let ends = was[first..].iter().rev().zip(lines[first..].iter().rev());
        let last = ends.take_while(same).count();
        // One passage for one: it changed, and is still it.
        let changed = old == new;
        self.rows = lines
            .into_iter()
            .enumerate()
            .map(|(at, line)| {
                let id = match at {
                    at if at < first || changed => Some(was[at].id),
                    at if at >= new - last => Some(was[at + old - new].id),
                    _ => None,
                };
                let id = id.unwrap_or_else(|| {
                    self.next += 1;
                    self.next
                });
                Row { id, line }
            })
            .collect();
        match old {
            0 => self.list.reset(new),
            _ => self.list.splice(first..old - last, new - last - first),
        }
    }

    fn lines(&self) -> Vec<Line> {
        self.rows.iter().map(|row| row.line.clone()).collect()
    }

    fn spot(&self) -> Spot {
        self.text.spot(&self.lines(), self.text.caret)
    }

    fn written(&self, spot: Spot) -> usize {
        self.text.written(&self.lines(), spot)
    }

    fn letters(&self, spot: Spot) -> &str {
        let row = self.rows.get(spot.line);
        let leaf = row.and_then(|row| row.line.leaves.get(spot.leaf));
        leaf.map_or("", |leaf| &leaf.text)
    }

    fn key_of(&self, spot: Spot) -> Option<u64> {
        let row = self.rows.get(spot.line)?;
        Some(row.id * LEAVES + spot.leaf as u64)
    }

    fn place_of(&self, spot: Spot) -> Option<LeafGeometry> {
        self.placed.borrow().get(&self.key_of(spot)?).cloned()
    }

    /// A change the user makes: kept to be undone, drawn, and said.
    fn change(&mut self, typing: bool, act: impl FnOnce(&mut Text), cx: &mut Context<Self>) {
        if !self.editable {
            return;
        }
        let before = self.text.clone();
        act(&mut self.text);
        if self.text.source != before.source {
            if !(typing && self.typing) {
                self.undo.push(before);
                let past = self.undo.len().saturating_sub(UNDONE);
                self.undo.drain(..past);
            }
            self.redo.clear();
            self.typing = typing;
            self.drawn_again(cx);
        } else if self.text != before {
            self.moved(cx);
        }
    }

    fn drawn_again(&mut self, cx: &mut Context<Self>) {
        self.follow();
        self.column = None;
        self.reveal();
        cx.emit(MarkdownFieldEvent::Changed);
        cx.notify();
    }

    fn step_back(&mut self, forth: bool, cx: &mut Context<Self>) {
        let (from, to) = match forth {
            true => (&mut self.redo, &mut self.undo),
            false => (&mut self.undo, &mut self.redo),
        };
        if let Some(text) = from.pop().filter(|_| self.editable) {
            to.push(std::mem::replace(&mut self.text, text));
            self.typing = false;
            self.drawn_again(cx);
        }
    }

    /// The caret moved: an empty line it left is nothing.
    fn moved(&mut self, cx: &mut Context<Self>) {
        self.typing = false;
        let spots = [self.text.caret, self.text.anchor].map(|at| {
            let lines = self.lines();
            self.text.spot(&lines, at)
        });
        let before = self.rows.len();
        self.follow();
        if self.rows.len() == before {
            let places = spots.map(|spot| self.written(spot));
            // A blank typed at an end is drawn only while the caret is after it.
            self.text.caret = places[0].min(self.text.source.len());
            self.text.anchor = places[1].min(self.text.source.len());
        }
        self.reveal();
        cx.notify();
    }

    fn reveal(&self) {
        let spot = self.spot();
        if spot.line < self.rows.len() {
            self.list.scroll_to_reveal_item(spot.line);
        }
    }

    /// Puts the caret at `spot`, what is selected going on to it with `select`.
    fn put(&mut self, mut spot: Spot, select: bool, cx: &mut Context<Self>) {
        // An empty line the caret leaves is nothing.
        let settled = self.text.settled();
        let empty = self.spot().line;
        if settled != self.text.source && spot.line != empty {
            self.text = Text::new(settled);
            self.follow();
            spot.line -= usize::from(spot.line > empty);
            self.text.anchor = self.written(spot);
        }
        self.text.caret = self.written(spot);
        if !select {
            self.text.anchor = self.text.caret;
        }
        self.composing = None;
        self.moved(cx);
    }

    /// The leaf before or after `spot`, past the passages that have none.
    fn beside(&self, spot: Spot, forth: bool) -> Option<Spot> {
        let leaves = self.rows.iter().enumerate().flat_map(|(line, row)| {
            (0..row.line.leaves.len()).map(move |leaf| Spot { line, leaf, at: 0 })
        });
        let here = (spot.line, spot.leaf);
        let mut found = None;
        for other in leaves {
            let there = (other.line, other.leaf);
            if forth && there > here {
                return Some(other);
            }
            if !forth && there < here {
                found = Some(other);
            }
        }
        found
    }

    fn sideways(&self, spot: Spot, forth: bool, word: bool) -> Spot {
        let text = self.letters(spot);
        if forth && spot.at < text.len() {
            return Spot {
                at: source::after(text, spot.at, word),
                ..spot
            };
        }
        if !forth && spot.at > 0 {
            return Spot {
                at: source::before(text, spot.at, word),
                ..spot
            };
        }
        match self.beside(spot, forth) {
            Some(next) if forth => next,
            Some(last) => Spot {
                at: self.letters(last).len(),
                ..last
            },
            None => spot,
        }
    }

    /// A line up or down, as near as it can to where the caret was.
    fn vertical(&mut self, spot: Spot, down: bool) -> Spot {
        let Some(place) = self.place_of(spot) else {
            return self.sideways(spot, down, false);
        };
        let height = place.line_height();
        let caret = place.position_for_index(spot.at);
        let x = *self.column.get_or_insert(caret.x);
        let bounds = place.bounds();
        let y = match down {
            true => caret.y + height * 1.5,
            false => caret.y - height * 0.5,
        };
        if y > bounds.top() && y < bounds.bottom() {
            let at = place.index_for_position(point(x, y));
            return Spot { at, ..spot };
        }
        // In a table, the same column of the next row.
        let mut next = spot;
        loop {
            let Some(found) = self.beside(next, down) else {
                let at = if down { self.letters(spot).len() } else { 0 };
                return Spot { at, ..spot };
            };
            next = found;
            let row = &self.rows[next.line].line;
            let column = spot.leaf.min(row.leaves.len().saturating_sub(1));
            if next.line != spot.line && next.leaf == column {
                break;
            }
        }
        let at = match self.place_of(next) {
            Some(place) => {
                let bounds = place.bounds();
                let half = place.line_height() * 0.5;
                let y = if down {
                    bounds.top() + half
                } else {
                    bounds.bottom() - half
                };
                place.index_for_position(point(x, y))
            }
            None if down => 0,
            None => self.letters(next).len(),
        };
        Spot { at, ..next }
    }

    /// The start or the end of the line the caret is on.
    fn line_end(&self, spot: Spot, end: bool) -> Spot {
        let at = match self.place_of(spot) {
            Some(place) => {
                let bounds = place.bounds();
                let y = place.position_for_index(spot.at).y + place.line_height() * 0.5;
                let x = if end {
                    bounds.right() + px(1.)
                } else {
                    bounds.left() - px(1.)
                };
                place.index_for_position(point(x, y))
            }
            None if end => self.letters(spot).len(),
            None => 0,
        };
        Spot { at, ..spot }
    }

    /// The letter nearest to a point of the window, among the words in sight.
    fn at_point(&self, at: Point<Pixels>) -> Option<Spot> {
        let placed = self.placed.borrow();
        let away = |bounds: &Bounds<Pixels>| {
            let past = |from: Pixels, to: Pixels, at: Pixels| (from - at).max(at - to).max(px(0.));
            (
                past(bounds.top(), bounds.bottom(), at.y),
                past(bounds.left(), bounds.right(), at.x),
            )
        };
        let mut near: Option<((Pixels, Pixels), Spot)> = None;
        for (line, row) in self.rows.iter().enumerate() {
            for leaf in 0..row.line.leaves.len() {
                let Some(place) = placed.get(&(row.id * LEAVES + leaf as u64)) else {
                    continue;
                };
                let far = away(&place.bounds());
                if near.as_ref().is_none_or(|(nearest, _)| far < *nearest) {
                    let at = place.index_for_position(at);
                    near = Some((far, Spot { line, leaf, at }));
                }
            }
        }
        near.map(|(_, spot)| spot)
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spot) = self.at_point(event.position) else {
            return;
        };
        window.focus(&self.focus, cx);
        self.column = None;
        match event.click_count {
            2 => {
                let text = self.letters(spot);
                let start = source::before(text, source::after(text, spot.at, true), true);
                let end = source::after(text, start, true);
                self.put(Spot { at: start, ..spot }, false, cx);
                self.put(Spot { at: end, ..spot }, true, cx);
            }
            3.. => {
                let end = self.letters(spot).len();
                self.put(Spot { at: 0, ..spot }, false, cx);
                self.put(Spot { at: end, ..spot }, true, cx);
            }
            _ => {
                self.put(spot, event.modifiers.shift, cx);
                self.selecting = true;
            }
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke.modifiers;
        let (select, word) = (keys.shift, keys.control || keys.alt);
        let command = keys.secondary(cx);
        let spot = self.spot();
        let key = event.keystroke.key.as_str();
        let up_down = matches!(key, "up" | "down");
        if !up_down {
            self.column = None;
        }
        let selected = !self.text.selected().is_empty();
        match key {
            // What is selected gives way to its end.
            "left" | "right" if selected && !select && !word => {
                let selected = self.text.selected();
                let to = if key == "left" {
                    selected.start
                } else {
                    selected.end
                };
                (self.text.caret, self.text.anchor) = (to, to);
                self.moved(cx);
            }
            "left" | "right" => {
                let to = self.sideways(spot, key == "right", word);
                self.put(to, select, cx);
            }
            "up" | "down" if !command => {
                let to = self.vertical(spot, key == "down");
                let column = self.column;
                self.put(to, select, cx);
                self.column = column;
            }
            "home" | "end" => {
                let end = key == "end";
                let to = match (command, end) {
                    (false, _) => self.line_end(spot, end),
                    (true, false) => Spot {
                        line: 0,
                        leaf: 0,
                        at: 0,
                    },
                    (true, true) => self.end(),
                };
                self.put(to, select, cx);
            }
            "a" if command => {
                self.put(
                    Spot {
                        line: 0,
                        leaf: 0,
                        at: 0,
                    },
                    false,
                    cx,
                );
                let end = self.end();
                self.put(end, true, cx);
            }
            "c" | "x" if command => {
                if !selected {
                    return;
                }
                let copied = self.text.copied(&self.lines());
                cx.write_to_clipboard(ClipboardItem::new_string(copied));
                if key == "x" {
                    self.change(
                        false,
                        |text| {
                            text.delete();
                        },
                        cx,
                    );
                }
            }
            "v" if command => {
                if let Some(words) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let words = words.trim_end_matches('\n').to_owned();
                    self.change(false, |text| text.insert(&words), cx);
                }
            }
            "z" if command => self.step_back(select, cx),
            "y" if command => self.step_back(true, cx),
            "backspace" => self.change(false, |text| text.backspace(word), cx),
            "delete" => self.change(false, |text| text.forward(word), cx),
            "enter" if !command => self.change(false, Text::enter, cx),
            "escape" if self.focus.is_focused(window) && selected => {
                self.text.anchor = self.text.caret;
                self.moved(cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn end(&self) -> Spot {
        let last = self
            .rows
            .iter()
            .rposition(|row| !row.line.leaves.is_empty());
        let line = last.unwrap_or_default();
        let leaf = self.rows.get(line).map_or(0, |row| row.line.leaves.len());
        let spot = Spot {
            line,
            leaf: leaf.saturating_sub(1),
            at: 0,
        };
        Spot {
            at: self.letters(spot).len(),
            ..spot
        }
    }

    /// The selection of each leaf in sight, to be painted behind its words.
    fn selection(&self, cx: &App) -> HashMap<u64, Vec<(Range<usize>, gpui_kit::Hsla)>> {
        let mut found: HashMap<u64, Vec<_>> = HashMap::new();
        let p = palette(cx);
        let lines = self.lines();
        let mut ranges = Vec::new();
        ranges.extend(self.composing.clone().map(|range| (range, p.hover)));
        let selected = self.text.selected();
        ranges.extend((!selected.is_empty()).then_some((selected, p.sel)));
        for (range, ground) in ranges {
            let from = self.text.spot(&lines, range.start);
            let to = self.text.spot(&lines, range.end);
            for (line, row) in self
                .rows
                .iter()
                .enumerate()
                .take(to.line + 1)
                .skip(from.line)
            {
                for (leaf, held) in row.line.leaves.iter().enumerate() {
                    let here = (line, leaf);
                    if here < (from.line, from.leaf) || here > (to.line, to.leaf) {
                        continue;
                    }
                    let start = if here == (from.line, from.leaf) {
                        from.at
                    } else {
                        0
                    };
                    let end = match here == (to.line, to.leaf) {
                        true => to.at,
                        false => held.text.len(),
                    };
                    let key = row.id * LEAVES + leaf as u64;
                    found.entry(key).or_default().push((start..end, ground));
                }
            }
        }
        found
    }

    fn row(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let Some(row) = self.rows.get(at) else {
            return div().into_any_element();
        };
        let part = |name: &str| ElementId::Name(format!("{}-{}{name}", self.id, row.id).into());
        let line = &row.line;
        let above = gap(at.checked_sub(1).map(|at| &self.rows[at].line), line);
        let context = self.context(line, cx);
        let words = |leaf: usize, window: &mut Window, cx: &mut App| {
            let held = &line.leaves[leaf];
            let key = row.id * LEAVES + leaf as u64;
            let node = match line.kind {
                PassageKind::Code => {
                    let language = line.language.clone().map(SharedString::from);
                    let block = CodeBlock::from_code(held.text.clone(), language);
                    BlockNode::CodeBlock(block.with_leaf_key(key))
                }
                _ => BlockNode::Paragraph(paragraph(held).with_leaf_key(key)),
            };
            let alone = FlowPosition::at(&[&node], 0, true);
            node.render_with_id(part(&format!("-words-{leaf}")), alone, &context, window, cx)
        };
        let body = div().text_lines(FontRole::Ui, SIZE, SIZE * LINE);
        let content = match line.kind {
            PassageKind::Rule => div()
                .h(look().border)
                .w_full()
                .bg(p.line2)
                .into_any_element(),
            PassageKind::Title(level) => {
                let (size, height) = title_size(level);
                body.text_lines(FontRole::Ui, size, size * height)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words(0, window, cx))
                    .into_any_element()
            }
            PassageKind::Item => {
                let mark = match (line.checked, line.number) {
                    (Some(done), _) => icon(if done { Icon::Check } else { Icon::Minus })
                        .size(px(12.))
                        .text_color(p.faint)
                        .into_any_element(),
                    (None, Some(number)) => div()
                        .text_color(p.faint)
                        .child(format!("{number}."))
                        .into_any_element(),
                    (None, None) => div()
                        .size(px(5.))
                        .corners(Radius::Full)
                        .bg(p.faint)
                        .into_any_element(),
                };
                body.flex()
                    .child(
                        div()
                            .flex_none()
                            .w(px(UNDER))
                            .h(px(SIZE * LINE))
                            .flex()
                            .items_center()
                            .child(mark),
                    )
                    .child(div().flex_1().min_w_0().child(words(0, window, cx)))
                    .into_any_element()
            }
            PassageKind::Row { head } => body
                .flex()
                .w_full()
                .text_lines(FontRole::Ui, if head { 12.5 } else { 14. }, 21.)
                .when(head, |d| d.text_color(p.faint))
                .edge(Side::Bottom, p.line)
                .children((0..line.leaves.len()).map(|leaf| {
                    let right = line.right.get(leaf).copied().unwrap_or_default();
                    div()
                        .flex_1()
                        .min_w_0()
                        .py(px(8.))
                        .pr(px(12.))
                        .flex()
                        .when(right, |d| d.justify_end())
                        // An empty cell is still somewhere to write.
                        .child(div().min_w(px(8.)).child(words(leaf, window, cx)))
                }))
                .into_any_element(),
            PassageKind::Raw => div()
                .mono(12.)
                .text_color(p.mute)
                .child(words(0, window, cx))
                .into_any_element(),
            PassageKind::Code => words(0, window, cx),
            PassageKind::Paragraph => body.child(words(0, window, cx)).into_any_element(),
        };
        let content = div()
            .relative()
            .ml(px(UNDER * line.level as f32))
            .when(line.quoted, |d| {
                d.pl(px(18.)).text_color(p.mute).child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.))
                        .bg(p.line2),
                )
            })
            .child(content);

        let marked = self.marked.contains(&at);
        let mark = fade(part("-marked"), marked, PANEL, window, cx);
        let lit = fade(part("-lit"), self.lit.contains(&at), PANEL, window, cx);
        let editable = self.editable && line.kind != PassageKind::Rule;
        let (run, ground, hover) = (p.run, p.run_bg, p.hover);
        let table = matches!(line.kind, PassageKind::Row { .. });
        let id = ElementId::Name(format!("{}-{at}", self.id).into());
        let label = self.marked_label.clone();
        let mark_id = ElementId::Name(format!("{}-{at}-mark", self.id).into());
        let passage = hoverable(div().id(id).relative(), move |d, t| {
            let t = if editable && !table { t } else { 0. };
            let around = |ground| {
                let past = if table { px(0.) } else { px(-AROUND) };
                div()
                    .absolute()
                    .top(past)
                    .bottom(past)
                    .left(past)
                    .right(past)
                    .corners(px(5.))
                    .bg(ground)
            };
            d.when(t > 0. || lit > 0., |d| {
                d.child(around(mix(hover.opacity(t), ground, lit)))
            })
            .when(mark > 0., |d| {
                d.child(
                    div()
                        .id(mark_id)
                        .absolute()
                        .left(px(-MARGIN))
                        .top(px(3.))
                        .bottom(px(3.))
                        .w(px(2.))
                        .corners(px(1.))
                        .bg(run.opacity(mark))
                        .when(marked, |d| d.says(label))
                        .test_support(),
                )
            })
            .child(content)
        });
        let last = at + 1 == self.rows.len();
        let now = cx.background_executor().now();
        let here = |under: &&(usize, SharedString, Under)| {
            under.0 == at || (last && under.0 >= self.rows.len())
        };
        let under: Vec<AnyElement> = (self.under.iter().filter(here).map(|under| (true, under)))
            .chain(self.leaving.iter().filter(here).map(|under| (false, under)))
            .map(|(there, (_, name, draw))| {
                let new = self
                    .came
                    .iter()
                    .any(|(came, at)| came == name && now.saturating_duration_since(*at) < PANEL);
                let drawn = draw(window, cx);
                let id = ElementId::Name(format!("{}-under-{name}", self.id).into());
                // Its own: a press in it is not one in the text.
                let kept = div()
                    .occlude()
                    .cursor_default()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(drawn);
                presence(id, there, kept)
                    .entering(there && new)
                    .space(px(12.))
                    .into_any_element()
            })
            .collect();
        div()
            .w_full()
            .flex()
            .justify_center()
            .pt(px(above))
            .when(last, |d| d.pb(px(48.)))
            .child(
                div()
                    .w_full()
                    .max_w(px(COLUMN))
                    .px(px(PADDING))
                    .child(passage)
                    .children(under),
            )
            .into_any_element()
    }

    fn context(&self, line: &Line, cx: &App) -> RenderContext {
        let p = palette(cx);
        let ink = match (line.kind, line.quoted) {
            (PassageKind::Row { head: true }, _) => p.faint,
            (PassageKind::Raw, _) | (_, true) => p.mute,
            _ => p.text,
        };
        let style = TextViewStyle::default()
            .with_foreground(ink)
            .with_muted_foreground(p.mute)
            .with_link(p.text)
            .with_selection(p.sel)
            .with_border(p.line)
            .with_code_background(p.card2)
            .with_code_block(gpui_kit::StyleRefinement::default().mono(12.))
            .with_inline_code(HighlightStyle {
                color: Some(ink),
                background_color: Some(p.card2),
                ..Default::default()
            })
            .with_dark(p.bg.l < 0.5);
        let mut context = RenderContext::new(style);
        if let (Some(ink), Some(language), Some(leaf)) =
            (&self.highlighter, &line.language, line.leaves.first())
        {
            let inks = ink(&leaf.text, language, cx);
            context = context.with_code_block_highlighter(move |_| inks.clone());
        }
        let field = self.me.clone();
        context.on_link_click(move |url, _, window, cx| {
            let asked = field.read_with(cx, |field, _| field.on_link.clone());
            match asked.ok().flatten() {
                Some(open) => open(url, window, cx),
                None => cx.open_url(url),
            }
        })
    }
}

/// The size of a title of a page and the height of its lines, in its size.
pub fn title_size(level: u8) -> (f32, f32) {
    match level {
        1 => (26., 1.25),
        2 => (18., 1.35),
        _ => (15., 1.35),
    }
}

/// The room over a passage: the larger of what the one before leaves and what it takes.
fn gap(before: Option<&Line>, line: &Line) -> f32 {
    use PassageKind::{Item, Row, Title};
    let Some(before) = before else {
        return 32.;
    };
    let under = match (before.kind, line.kind) {
        (Row { .. }, Row { head: false }) => return 0.,
        (Item, Item) => return 6.,
        (Title(1), _) => 12.,
        (Title(2), _) => 8.,
        (Title(_), _) => 4.,
        (Row { .. }, _) => 16.,
        _ => 12.,
    };
    let over: f32 = match line.kind {
        Title(1 | 2) => 32.,
        Title(_) => 24.,
        PassageKind::Code | PassageKind::Rule | Row { .. } => 8.,
        _ => 0.,
    };
    over.max(under)
}

fn words_of(line: &Line) -> String {
    let words: Vec<&str> = line.leaves.iter().map(|leaf| leaf.text.trim()).collect();
    words.join(" ")
}

fn paragraph(leaf: &source::Leaf) -> Paragraph {
    let mut made = Paragraph::default();
    let marks = leaf.styles.iter().map(|(range, style)| {
        let mark = TextMark {
            bold: style.bold,
            italic: style.italic,
            strikethrough: style.struck,
            code: style.code,
            link: style.link.clone().map(|url| LinkMark {
                url: url.into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        (range.clone(), mark)
    });
    made.push(InlineNode::new(leaf.text.clone()).marks(marks.collect()));
    made
}

/// The list of the passages: it notes where their words are drawn, paints the caret over them and
/// takes what is typed and pressed.
struct Page {
    field: Entity<MarkdownField>,
    list: AnyElement,
}

impl Element for Page {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.list.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let field = self.field.read(cx);
        let (selection, placed) = (field.selection(cx), field.placed.clone());
        let (_, found) = collect_leaf_geometry(selection, || self.list.prepaint(window, cx));
        *placed.borrow_mut() = found;
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Before the passages: a press on what is among them (a link, what is under one) is told
        // to it first.
        let field = self.field.downgrade();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if !phase.bubble() || event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            field
                .update(cx, |field, cx| {
                    if field.selecting
                        && let Some(spot) = field.at_point(event.position)
                    {
                        field.put(spot, true, cx);
                    }
                })
                .ok();
        });
        let field = self.field.downgrade();
        window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
            field.update(cx, |field, _| field.selecting = false).ok();
        });
        self.list.paint(window, cx);
        let field = self.field.read(cx);
        let (focus, editable) = (field.focus.clone(), field.editable);
        if !focus.is_focused(window) || !editable {
            return;
        }
        let spot = field.spot();
        if let Some(place) = field.place_of(spot) {
            let at = place.position_for_index(spot.at);
            let height = place.caret_height();
            let top = at.y + (place.line_height() - height) * 0.5;
            let caret = Bounds::new(point(at.x, top), size(px(1.5), height));
            window.with_content_mask(Some(gpui_kit::ContentMask { bounds }), |window| {
                window.paint_quad(fill(caret, palette(cx).text));
            });
        }
        let handler = ElementInputHandler::new(bounds, self.field.clone());
        window.handle_input(&focus, handler, cx);
    }
}

/// A byte of `text` as the platform counts, in UTF-16, and back.
fn to_utf16(text: &str, at: usize) -> usize {
    text[..at].encode_utf16().count()
}

fn from_utf16(text: &str, at: usize) -> usize {
    let mut units = 0;
    for (byte, letter) in text.char_indices() {
        if units >= at {
            return byte;
        }
        units += letter.len_utf16();
    }
    text.len()
}

/// The platform writes in the leaf the caret is in: its ranges are of that text.
impl EntityInputHandler for MarkdownField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text = self.letters(self.spot());
        let (start, end) = (from_utf16(text, range.start), from_utf16(text, range.end));
        *adjusted = Some(to_utf16(text, start)..to_utf16(text, end));
        Some(text[start..end.max(start)].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let lines = self.lines();
        let (caret, anchor) = (
            self.text.spot(&lines, self.text.caret),
            self.text.spot(&lines, self.text.anchor),
        );
        let text = self.letters(caret);
        let at = to_utf16(text, caret.at);
        let same = (caret.line, caret.leaf) == (anchor.line, anchor.leaf);
        let other = if same { to_utf16(text, anchor.at) } else { at };
        Some(UTF16Selection {
            range: at.min(other)..at.max(other),
            reversed: at < other,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let range = self.composing.clone()?;
        let lines = self.lines();
        let (from, to) = (
            self.text.spot(&lines, range.start),
            self.text.spot(&lines, range.end),
        );
        let text = self.letters(from);
        let same = (from.line, from.leaf) == (to.line, to.leaf);
        same.then(|| to_utf16(text, from.at)..to_utf16(text, to.at))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.composing.take().is_some() {
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        words: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, words, cx);
        self.composing = None;
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        words: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, words, cx);
        let end = self.text.caret;
        self.composing = (!words.is_empty()).then(|| end.saturating_sub(words.len())..end);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let spot = self.spot();
        let place = self.place_of(spot)?;
        let at = |unit| place.position_for_index(from_utf16(self.letters(spot), unit));
        let (from, to) = (at(range.start), at(range.end));
        Some(Bounds::from_corners(
            from,
            point(to.x.max(from.x), to.y + place.line_height()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let spot = self.spot();
        let at = self.place_of(spot)?.index_for_position(at);
        Some(to_utf16(self.letters(spot), at))
    }
}

impl MarkdownField {
    /// Puts `words` in place of a range of the leaf the caret is in, of what is being composed, or
    /// of what is selected.
    fn replace(&mut self, range: Option<Range<usize>>, words: &str, cx: &mut Context<Self>) {
        if !self.editable {
            return;
        }
        let spot = self.spot();
        let range = match range {
            Some(range) => {
                let text = self.letters(spot);
                let (from, to) = (from_utf16(text, range.start), from_utf16(text, range.end));
                let at = |at| self.written(Spot { at, ..spot });
                Some(at(from)..at(to))
            }
            None => self.composing.clone(),
        };
        if let Some(range) = range {
            (self.text.anchor, self.text.caret) = (range.start, range.end);
        }
        // A word is undone at once, with the blank after it.
        let typing = self.text.selected().is_empty() && words.chars().any(|c| !c.is_whitespace());
        let words = words.to_owned();
        self.change(typing, |text| text.insert(&words), cx);
    }
}

impl Render for MarkdownField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if let Some((motion, distance, done)) = self.glide.take() {
            let aim = distance * motion.value(now);
            self.list.scroll_by(px(aim - done));
            cx.emit(MarkdownFieldEvent::Scrolled);
            if motion.is_running(now) {
                self.glide = Some((motion, distance, aim));
                window.request_animation_frame();
            }
        }
        let editable = self.editable;
        let rows = list(
            self.list.clone(),
            cx.processor(|field, at, window, cx| field.row(at, window, cx)),
        )
        .size_full();
        let page = Page {
            field: cx.entity(),
            list: rows.into_any_element(),
        };
        div()
            .id(ElementId::Name(self.id.clone()))
            .named(
                match editable {
                    true => Role::MultilineTextInput,
                    false => Role::Document,
                },
                self.label.clone(),
            )
            .when(window.is_a11y_active(), |d| {
                d.aria_value(self.text.settled())
            })
            .size_full()
            .cursor_text()
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|field, event, window, cx| field.pressed(event, window, cx)),
            )
            .on_key_down(cx.listener(|field, event, window, cx| field.key(event, window, cx)))
            .child(page)
            .test_support()
    }
}
