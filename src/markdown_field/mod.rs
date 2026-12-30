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
//! What the user selected is its own to act on: [`selected`](MarkdownField::selected) gives its
//! Markdown and [`selection_bounds`](MarkdownField::selection_bounds) where it stands, by which a
//! [`FloatingAction`](crate::FloatingAction) is placed.
//!
//! The caret does not blink: a text at rest asks for no frame.

mod source;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::base::markdown_ast as mdast;
use gpui_kit::base::text::TextViewStyle;
use gpui_kit::base::text::editor_host::{
    BlockNode, CodeBlock, FlowPosition, InlineNode, LeafGeometry, LinkMark, Paragraph,
    RenderContext, TextMark, collect_leaf_geometry,
};
use gpui_kit::base::{
    InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext,
    MarkdownPlugin,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId,
    HighlightStyle, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId,
    ListAlignment, ListOffset, ListState, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, UTF16Selection, WeakEntity, Window, div,
    fill, list, point, px, size,
};

pub use source::PassageKind;
use source::{Copied, Leaf, Line, Moment, Spot, Text};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::interact::{fade, hoverable};
use crate::look::{Radius, Shaped as _, Side, Surface, look};
use crate::motion::{Motion, PANEL};
use crate::reveal::presence;
use crate::theme::palette;
use crate::tokens::{Round, lasting};
use crate::typography::{FontRole, Type as _, drawn_line};

/// The size of its text and the height of a line, in its size.
const SIZE: f32 = 15.;
const LINE: f32 = 1.65;
/// How far what an item holds is from its mark.
const UNDER: f32 = 26.;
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

/// A word being composed: where it is, what the text was before it, and a text put in place
/// meanwhile, which waits for its end.
struct Composing {
    at: Range<usize>,
    before: Moment,
    settled: String,
    waiting: Option<String>,
}

/// What the clipboard holds of the field's own beside the words: the mark of the first passage on
/// a line, then the Markdown.
struct Held {
    mark: String,
    markdown: String,
}
const HELD: &str = "markdown-field:";

/// What a link drawn whole takes in the words as they are laid out: one letter of its own.
const WHOLE: usize = '\u{FFFC}'.len_utf8();

/// The place `at` of a leaf's text, in its words as they are laid out.
fn in_geometry(leaf: &Leaf, at: usize) -> usize {
    let whole = leaf.styles.iter().filter(|(_, style)| style.mono);
    whole.fold(at, |found, (range, _)| match at {
        at if at >= range.end => found + WHOLE - range.len(),
        at if at > range.start => found - (at - range.start),
        _ => found,
    })
}

/// Where a leaf is laid out, in the places of its text.
struct Place {
    geometry: LeafGeometry,
    /// Each place a link drawn whole ends at, in both.
    whole: Vec<(Range<usize>, usize)>,
    near: Leaf,
}

impl Place {
    fn new(geometry: LeafGeometry, leaf: &Leaf) -> Place {
        let whole = leaf.styles.iter().filter(|(_, style)| style.mono);
        let whole = whole.map(|(range, _)| (range.clone(), in_geometry(leaf, range.start)));
        Place {
            geometry,
            whole: whole.collect(),
            near: leaf.clone(),
        }
    }

    fn bounds(&self) -> Bounds<Pixels> {
        self.geometry.bounds()
    }

    fn line_height(&self) -> Pixels {
        self.geometry.line_height()
    }

    fn position(&self, at: usize) -> Point<Pixels> {
        self.geometry
            .position_for_index(in_geometry(&self.near, at))
    }

    /// The place nearest to a point.
    fn index(&self, at: Point<Pixels>) -> usize {
        let laid = self.geometry.index_for_position(at);
        let mut found = laid;
        for (range, start) in &self.whole {
            if laid >= start + WHOLE {
                found = found + range.len() - WHOLE;
            } else if laid > *start {
                found = range.end;
            }
        }
        self.near.nearest(found)
    }
}

/// Where the words in sight were drawn last, by their row's number and their leaf.
type Placed = Rc<RefCell<HashMap<u64, LeafGeometry>>>;

/// The leaves of a row keep their numbers together.
const LEAVES: u64 = 256;

pub struct MarkdownField {
    id: SharedString,
    label: SharedString,
    text: Text,
    /// The passages as they were drawn last, and the number of each, which keeps what it is
    /// through a change of the others.
    shown: Vec<Line>,
    ids: Vec<u64>,
    next: u64,
    list: ListState,
    focus: FocusHandle,
    me: WeakEntity<Self>,
    whole_links: Arc<MarkdownExtensions>,
    editable: bool,
    placed: Placed,
    /// Where the caret goes back to across lines shorter than it was.
    column: Option<Pixels>,
    selecting: bool,
    /// The line of the caret is to be brought in sight, and was looked for already.
    reveal: bool,
    sought: bool,
    /// Where the caret goes in the page scrolled to, and whether it selects.
    paged: Option<(Point<Pixels>, bool)>,
    composing: Option<Composing>,
    undo: Vec<Moment>,
    redo: Vec<Moment>,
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
            text: Text::new(text, None),
            shown: Vec::new(),
            ids: Vec::new(),
            next: 0,
            list,
            focus: cx.focus_handle().tab_stop(true),
            me: cx.entity().downgrade(),
            whole_links: Arc::new(MarkdownExtensions::default().plugin(WholeLinks)),
            editable: true,
            placed: Placed::default(),
            column: None,
            selecting: false,
            reveal: false,
            sought: false,
            paged: None,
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

    /// The links whose words `f` takes (a reference, `#12`) are in the fixed-width face.
    pub fn mono_links(mut self, f: impl Fn(&str) -> bool + 'static) -> Self {
        self.text.set_mono(Rc::new(f));
        self.follow();
        self
    }

    /// The Markdown, without the empty line the caret may stand on nor what is being composed.
    pub fn text(&self) -> String {
        if let Some(composing) = &self.composing {
            return composing.settled.clone();
        }
        self.text.settled()
    }

    /// Puts `text` in place of what it says, not as a change of the user's: the caret stays in
    /// its passage, and what is read where it is. The same text changes nothing, what can be
    /// undone included; another is a text of its own, with nothing to undo. While a letter is
    /// composed it waits, and is dropped when the composition changes the text: the application is
    /// told of that change, and has both.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(composing) = &mut self.composing {
            composing.waiting = Some(text.to_owned());
            return;
        }
        if self.text.settled() == text {
            return;
        }
        self.text.set(text);
        (self.undo, self.redo) = (Vec::new(), Vec::new());
        (self.typing, self.column) = (false, None);
        self.follow();
        cx.notify();
    }

    /// Whether the user writes in it; they read and copy it otherwise.
    pub fn set_editable(&mut self, editable: bool, cx: &mut Context<Self>) {
        if self.editable != editable {
            self.editable = editable;
            self.text.set_editable(editable);
            self.follow();
            cx.notify();
        }
    }

    /// Its passages, in order, as [`text`](Self::text) has them: the empty line the caret may
    /// stand on is none.
    pub fn passages(&self) -> impl Iterator<Item = Passage> + '_ {
        self.text.passages().map(|(line, source)| Passage {
            kind: line.kind,
            words: words_of(line),
            source,
        })
    }

    /// The row a passage is drawn in: the empty line made for the caret is one too.
    fn row_of(&self, passage: usize) -> usize {
        let empty = self.text.empty;
        passage + usize::from(empty.is_some_and(|empty| empty <= passage))
    }

    /// The passage a row draws; none for that empty line.
    fn passage_of(&self, row: usize) -> Option<usize> {
        match self.text.empty {
            Some(empty) if empty == row => None,
            Some(empty) if empty < row => Some(row - 1),
            _ => Some(row),
        }
    }

    /// The passages with a line in their margin, which `label` says.
    pub fn set_marked(
        &mut self,
        marked: HashSet<usize>,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let label = label.into();
        if self.marked != marked || (self.marked_label != label && !marked.is_empty()) {
            (self.marked, self.marked_label) = (marked, label);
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
            let at = self.row_of(*at).min(self.ids.len().saturating_sub(1));
            if at < self.ids.len() {
                self.list.remeasure_items(at..at + 1);
            }
        }
        self.under = under;
        cx.notify();
    }

    /// Brings a passage under the top: it glides there when it knows how far it is.
    pub fn go_to(&mut self, passage: usize, cx: &mut Context<Self>) {
        let (now, reduce) = (cx.background_executor().now(), cx.reduce_motion());
        let row = self.row_of(passage);
        match self.list.bounds_for_item(row) {
            Some(bounds) => {
                let mut motion = Motion::settled(0.);
                motion.animate(1., PANEL, now, reduce);
                let distance = bounds.top() - self.list.viewport_bounds().top();
                self.glide = Some((motion, f32::from(distance), 0.));
            }
            None => self.list.scroll_to(ListOffset {
                item_ix: row,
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
        let bounds = self.list.bounds_for_item(self.row_of(passage))?;
        Some(bounds.top() - self.list.viewport_bounds().top())
    }

    /// The first passage in sight.
    pub fn first_in_sight(&self) -> usize {
        let row = self.list.logical_scroll_top().item_ix;
        self.passage_of(row).unwrap_or(row)
    }

    /// What is selected, as it is written: its Markdown, or its words where a part of a table or of
    /// a block of code has none of its own. None when only blanks are, or nothing.
    pub fn selected(&self) -> Option<String> {
        if !self.text.has_selection() {
            return None;
        }
        let copied = self.text.copied();
        let said = match copied.markdown {
            Some(markdown) => format!("{}{markdown}", copied.mark),
            None => copied.words,
        };
        (!said.trim().is_empty()).then_some(said)
    }

    /// Where what is selected stands in the window, as far as it is in sight, as the field was
    /// drawn last. None while the pointer still selects: it is not all of it yet.
    pub fn selection_bounds(&self) -> Option<Bounds<Pixels>> {
        if self.selecting || !self.text.has_selection() {
            return None;
        }
        let (from, to) = self.text.ends();
        let mut found: Option<Bounds<Pixels>> = None;
        for (spot, end) in self.text.in_leaves(from, to) {
            let Some(place) = self.place_of(spot) else {
                continue;
            };
            let (start, end) = (place.position(spot.at), place.position(end));
            // Past its first line, a passage is selected from side to side.
            let (left, right) = match end.y > start.y {
                true => (place.bounds().left(), place.bounds().right()),
                false => (start.x, end.x),
            };
            let bounds = Bounds::from_corners(
                point(left, start.y),
                point(right, end.y + place.line_height()),
            );
            found = Some(found.map_or(bounds, |found| found.union(&bounds)));
        }
        let view = self.list.viewport_bounds();
        let found = found?.intersect(&view);
        (found.size.height > px(0.)).then_some(found)
    }

    /// Nothing is selected any more: the caret stays where it is.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if self.text.has_selection() {
            let caret = self.text.caret;
            self.select(caret, caret, cx);
            self.reveal = false;
        }
    }

    /// The rows follow the passages after a change: those that look the same stay the ones they
    /// were, measured already.
    fn follow(&mut self) {
        let lines = &self.text.lines;
        let (old, new) = (self.shown.len(), lines.len());
        let same = |(a, b): &(&Line, &Line)| a.looks_like(b);
        let first = self.shown.iter().zip(lines).take_while(same).count();
        let ends = self.shown[first..]
            .iter()
            .rev()
            .zip(lines[first..].iter().rev());
        let last = ends.take_while(same).count();
        if first == old && old == new {
            return;
        }
        // One passage for one: it changed, and is still it.
        if old != new {
            let made = (first..new - last).map(|_| {
                self.next += 1;
                self.next
            });
            let made: Vec<u64> = made.collect();
            self.ids.splice(first..old - last, made);
        }
        self.shown.splice(
            first..old - last,
            self.text.lines[first..new - last].iter().cloned(),
        );
        // What is read stays where it is, in the passage that changed too.
        let top = self.list.logical_scroll_top();
        match old {
            0 => self.list.reset(new),
            _ => self.list.splice(first..old - last, new - last - first),
        }
        if old > 0 && (first..old - last).contains(&top.item_ix) && first < new - last {
            let item_ix = top.item_ix.min(new - last - 1);
            self.list.scroll_to(ListOffset { item_ix, ..top });
        }
    }

    fn spot(&self) -> Spot {
        self.text.spot(self.text.caret)
    }

    fn letters(&self, spot: Spot) -> &str {
        self.text.leaf(spot).map_or("", |leaf| &leaf.text)
    }

    fn place_of(&self, spot: Spot) -> Option<Place> {
        let key = self.ids.get(spot.line)? * LEAVES + spot.leaf as u64;
        let geometry = self.placed.borrow().get(&key)?.clone();
        Some(Place::new(geometry, self.text.leaf(spot)?))
    }

    /// A change the user makes: kept to be undone, drawn, and said.
    fn change(&mut self, typing: bool, act: impl FnOnce(&mut Text), cx: &mut Context<Self>) {
        if !self.editable {
            return;
        }
        self.compose_ends(cx);
        let before = self.text.moment();
        let settled = self.text.settled();
        act(&mut self.text);
        self.done(before, typing, cx);
        self.follow();
        self.column = None;
        self.reveal = true;
        if self.text.settled() != settled {
            cx.emit(MarkdownFieldEvent::Changed);
        }
        cx.notify();
    }

    /// Keeps the moment before a change, unless the text is the same.
    fn done(&mut self, before: Moment, typing: bool, _: &mut Context<Self>) {
        if self.text.moment() == before {
            return;
        }
        if !(typing && self.typing) {
            self.undo.push(before);
            let past = self.undo.len().saturating_sub(UNDONE);
            self.undo.drain(..past);
        }
        self.redo.clear();
        self.typing = typing;
    }

    /// What is composed is written: one change, however many letters it took.
    fn compose_ends(&mut self, cx: &mut Context<Self>) {
        let Some(composing) = self.composing.take() else {
            return;
        };
        let before = composing.settled;
        self.done(composing.before, false, cx);
        self.typing = false;
        if self.text.settled() != before {
            cx.emit(MarkdownFieldEvent::Changed);
        } else if let Some(text) = composing.waiting {
            self.set_text(&text, cx);
        }
        cx.notify();
    }

    fn step_back(&mut self, forth: bool, cx: &mut Context<Self>) {
        self.compose_ends(cx);
        let (from, to) = match forth {
            true => (&mut self.redo, &mut self.undo),
            false => (&mut self.undo, &mut self.redo),
        };
        if let Some(moment) = from.pop().filter(|_| self.editable) {
            to.push(self.text.moment());
            self.text.go_back(moment);
            self.typing = false;
            self.column = None;
            self.follow();
            self.reveal = true;
            cx.emit(MarkdownFieldEvent::Changed);
            cx.notify();
        }
    }

    /// Selects from one place to another, the caret at the second.
    fn select(&mut self, anchor: usize, caret: usize, cx: &mut Context<Self>) {
        self.compose_ends(cx);
        self.typing = false;
        self.text.select(anchor, caret);
        self.follow();
        self.reveal = true;
        cx.notify();
    }

    /// Puts the caret at `spot`, what is selected going on to it with `select`.
    fn put(&mut self, spot: Spot, select: bool, cx: &mut Context<Self>) {
        self.compose_ends(cx);
        let caret = self.text.written(spot);
        let anchor = if select { self.text.anchor } else { caret };
        self.select(anchor, caret, cx);
    }

    /// The leaf before or after `spot`, past the passages that have none.
    fn beside(&self, spot: Spot, forth: bool) -> Option<Spot> {
        let lines = &self.text.lines;
        let at = |line, leaf| Spot { line, leaf, at: 0 };
        let own = lines.get(spot.line)?.leaves.len();
        if forth {
            if spot.leaf + 1 < own {
                return Some(at(spot.line, spot.leaf + 1));
            }
            let mut next = spot.line + 1..lines.len();
            let line = next.find(|&line| !lines[line].leaves.is_empty())?;
            return Some(at(line, 0));
        }
        if spot.leaf > 0 {
            return Some(at(spot.line, spot.leaf - 1));
        }
        let line = lines[..spot.line]
            .iter()
            .rposition(|line| !line.leaves.is_empty())?;
        Some(at(line, lines[line].leaves.len() - 1))
    }

    fn sideways(&self, spot: Spot, forth: bool, word: bool) -> Spot {
        let Some(leaf) = self.text.leaf(spot) else {
            return spot;
        };
        if forth && spot.at < leaf.text.len() {
            let at = leaf.after(spot.at, word);
            return Spot { at, ..spot };
        }
        if !forth && spot.at > 0 {
            let at = leaf.before(spot.at, word);
            return Spot { at, ..spot };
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
        let caret = place.position(spot.at);
        let x = *self.column.get_or_insert(caret.x);
        let bounds = place.bounds();
        let y = match down {
            true => caret.y + height * 1.5,
            false => caret.y - height * 0.5,
        };
        if y > bounds.top() && y < bounds.bottom() {
            let at = place.index(point(x, y));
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
            let leaves = self.text.lines[next.line].leaves.len();
            let column = spot.leaf.min(leaves.saturating_sub(1));
            if next.line != spot.line && next.leaf == column {
                break;
            }
        }
        let at = match self.place_of(next) {
            Some(place) => {
                let bounds = place.bounds();
                let half = place.line_height() * 0.5;
                let y = match down {
                    true => bounds.top() + half,
                    false => bounds.bottom() - half,
                };
                place.index(point(x, y))
            }
            None if down => 0,
            None => self.letters(next).len(),
        };
        Spot { at, ..next }
    }

    /// As much of the text up or down as is in sight.
    fn page(&mut self, down: bool, select: bool, cx: &mut Context<Self>) {
        let bounds = self.list.viewport_bounds();
        let spot = self.spot();
        let caret = self.place_of(spot).map(|place| place.position(spot.at));
        let caret = caret.filter(|at| bounds.contains(at));
        let caret = caret.unwrap_or_else(|| bounds.origin + point(px(PADDING), px(PADDING)));
        let by =
            (bounds.size.height - px(drawn_line(FontRole::Ui, SIZE, SIZE * LINE) * 2.)).max(px(0.));
        self.list.scroll_by(if down { by } else { -by });
        // The caret goes where it was in the page, once that is drawn.
        self.paged = Some((caret, select));
        cx.emit(MarkdownFieldEvent::Scrolled);
        cx.notify();
    }

    /// The start or the end of the line the caret is on.
    fn line_end(&self, spot: Spot, end: bool) -> Spot {
        let at = match self.place_of(spot) {
            Some(place) => {
                let bounds = place.bounds();
                let y = place.position(spot.at).y + place.line_height() * 0.5;
                let x = match end {
                    true => bounds.right() + px(1.),
                    false => bounds.left() - px(1.),
                };
                place.index(point(x, y))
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
        let mut near: Option<((Pixels, Pixels), u64)> = None;
        for (key, place) in placed.iter() {
            let far = away(&place.bounds());
            let nearer =
                |(nearest, other): &((Pixels, Pixels), u64)| (far, *key) < (*nearest, *other);
            if near.as_ref().is_none_or(nearer) {
                near = Some((far, *key));
            }
        }
        let (_, key) = near?;
        let line = self.ids.iter().position(|id| *id == key / LEAVES)?;
        let spot = Spot {
            line,
            leaf: (key % LEAVES) as usize,
            at: 0,
        };
        let place = Place::new(placed.get(&key)?.clone(), self.text.leaf(spot)?);
        Some(Spot {
            at: place.index(at),
            ..spot
        })
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // It may put another text in place, which is the one pressed.
        self.compose_ends(cx);
        let Some(spot) = self.at_point(event.position) else {
            return;
        };
        window.focus(&self.focus, cx);
        self.column = None;
        let at = |field: &Self, at| field.text.written(Spot { at, ..spot });
        match event.click_count {
            2 => {
                let Some(leaf) = self.text.leaf(spot) else {
                    return;
                };
                // The word under the pointer, the last one at the end of a passage.
                let inside = match spot.at == leaf.text.len() {
                    true => leaf.before(spot.at, false),
                    false => spot.at,
                };
                let start = leaf.before(leaf.after(inside, false), true);
                let end = leaf.after(start, true);
                let (start, end) = (at(self, start), at(self, end));
                self.select(start, end, cx);
            }
            3.. => {
                let (start, end) = (at(self, 0), at(self, self.letters(spot).len()));
                self.select(start, end, cx);
            }
            _ => {
                self.put(spot, event.modifiers.shift, cx);
                // What is pressed is in sight: nothing scrolls under the pointer.
                self.reveal = false;
                self.selecting = true;
            }
        }
    }

    fn copy(&self, cx: &mut Context<Self>) {
        let copied = self.text.copied();
        let markdown = copied.markdown.map(|markdown| Held {
            markdown,
            mark: copied.mark,
        });
        cx.write_to_clipboard(match markdown {
            Some(held) => {
                let held = format!("{HELD}{}\n{}", held.mark, held.markdown);
                ClipboardItem::new_string_with_metadata(copied.words, held)
            }
            None => ClipboardItem::new_string(copied.words),
        });
    }

    fn paste_from(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let Some(words) = item.text() else {
            return;
        };
        let held = item.metadata().and_then(|held| held.strip_prefix(HELD));
        let held = held.and_then(|held| held.split_once('\n'));
        let copied = Copied {
            markdown: held.map(|(_, markdown)| markdown.to_owned()),
            mark: held.map_or("", |(mark, _)| mark).to_owned(),
            // From elsewhere, its last end of line is not a line of its own.
            words: words.trim_end_matches('\n').to_owned(),
        };
        self.change(false, |text| text.paste(&copied), cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke.modifiers;
        let mac = cfg!(target_os = "macos");
        let (select, command) = (keys.shift, keys.secondary(cx));
        let word = if mac { keys.alt } else { keys.control };
        let key = match event.keystroke.key.as_str() {
            // A Mac's keys for the ends of a line and of the text.
            "left" if mac && command => "home",
            "right" if mac && command => "end",
            "insert" if command => "c",
            "insert" if select => "v",
            key => key,
        };
        let command =
            command || matches!((key, event.keystroke.key.as_str()), ("c" | "v", "insert"));
        if command
            || matches!(key, "left" | "right" | "up" | "down" | "home" | "end")
            || matches!(
                key,
                "pageup" | "pagedown" | "backspace" | "delete" | "enter" | "escape"
            )
        {
            // It may put another text in place, which is the one the key is for.
            self.compose_ends(cx);
        }
        let spot = self.spot();
        let pressed = event.keystroke.key.as_str();
        let whole = command && matches!(pressed, "home" | "end")
            || mac && command && matches!(pressed, "up" | "down");
        if !matches!(key, "up" | "down") {
            self.column = None;
        }
        let selected = self.text.has_selection();
        match key {
            // What is selected gives way to its end.
            "left" | "right" if selected && !select && !word => {
                let selected = self.text.selected();
                let to = match key == "left" {
                    true => selected.start,
                    false => selected.end,
                };
                self.select(to, to, cx);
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
            "home" | "end" | "up" | "down" => {
                let end = matches!(key, "end" | "down");
                let to = match (whole, end) {
                    (false, _) => self.line_end(spot, end),
                    (true, false) => self.text.spot(0),
                    (true, true) => self.text.last(),
                };
                self.put(to, select, cx);
            }
            "pageup" | "pagedown" => self.page(key == "pagedown", select, cx),
            "a" if command => {
                self.compose_ends(cx);
                self.text.select_all();
                self.follow();
                cx.notify();
            }
            "c" | "x" if command => {
                if !selected {
                    return;
                }
                self.copy(cx);
                if key == "x" {
                    let cut = |text: &mut Text| {
                        text.delete();
                    };
                    self.change(false, cut, cx);
                }
            }
            "v" if command => self.paste_from(cx),
            "z" if command => self.step_back(select, cx),
            "y" if command => self.step_back(true, cx),
            "backspace" => self.change(false, |text| text.backspace(word), cx),
            "delete" => self.change(false, |text| text.forward(word), cx),
            "enter" if !command => self.change(false, Text::enter, cx),
            "escape" if self.focus.is_focused(window) && selected => {
                let caret = self.text.caret;
                self.select(caret, caret, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The selection of each leaf in sight, to be painted behind its words.
    fn selection(&self, cx: &App) -> HashMap<u64, Vec<(Range<usize>, gpui_kit::Hsla)>> {
        let mut found: HashMap<u64, Vec<_>> = HashMap::new();
        let p = palette(cx);
        let mut ranges = Vec::new();
        let composing = self
            .composing
            .as_ref()
            .map(|composing| composing.at.clone());
        ranges.extend(
            composing.map(|at| (self.text.spot(at.start), self.text.spot(at.end), p.hover)),
        );
        if self.text.has_selection() {
            let (from, to) = self.text.ends();
            ranges.push((from, to, p.sel));
        }
        for (from, to, ground) in ranges {
            for (spot, end) in self.text.in_leaves(from, to) {
                let Some(leaf) = self.text.leaf(spot) else {
                    continue;
                };
                let key = self.ids[spot.line] * LEAVES + spot.leaf as u64;
                let range = in_geometry(leaf, spot.at)..in_geometry(leaf, end);
                found.entry(key).or_default().push((range, ground));
            }
        }
        found
    }

    /// Brings the line of the caret in sight, once it is drawn; whether it moved the text.
    fn reveals(&mut self, cx: &mut Context<Self>) {
        let bounds = self.list.viewport_bounds();
        if let Some((at, select)) = self.paged.take() {
            if let Some(spot) = self.at_point(at) {
                self.put(spot, select, cx);
            }
            return;
        }
        if !std::mem::take(&mut self.reveal) || bounds.size.height <= px(0.) {
            return;
        }
        let spot = self.spot();
        match self.place_of(spot) {
            Some(place) => {
                let top = place.position(spot.at).y;
                let bottom = top + place.line_height();
                let by = match () {
                    _ if top < bounds.top() => top - bounds.top() - px(AROUND),
                    _ if bottom > bounds.bottom() => bottom - bounds.bottom() + px(AROUND),
                    _ => return,
                };
                self.list.scroll_by(by);
            }
            // Out of what is drawn: near it first, then to its line.
            None => {
                self.list.scroll_to_reveal_item(spot.line);
                self.reveal = std::mem::replace(&mut self.sought, true) != self.sought;
            }
        }
        if !self.reveal {
            self.sought = false;
        }
        cx.emit(MarkdownFieldEvent::Scrolled);
        cx.notify();
    }

    fn row(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let (Some(line), Some(id)) = (self.text.lines.get(at), self.ids.get(at).copied()) else {
            return div().into_any_element();
        };
        let part = |name: &str| ElementId::Name(format!("{}-{}{name}", self.id, id).into());
        let above = gap(at.checked_sub(1).map(|at| &self.text.lines[at]), line);
        let context = self.context(line, cx);
        let words = |leaf: usize, window: &mut Window, cx: &mut App| {
            let held = &line.leaves[leaf];
            let key = id * LEAVES + leaf as u64;
            let node = match line.kind {
                PassageKind::Code => {
                    let language = line.language.clone().map(SharedString::from);
                    let block = CodeBlock::from_code(held.text.clone(), language);
                    BlockNode::CodeBlock(block.with_leaf_key(key))
                }
                _ => BlockNode::Paragraph(paragraph(held, &self.me).with_leaf_key(key)),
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
                    .semibold()
                    .child(words(0, window, cx))
                    .into_any_element()
            }
            PassageKind::Item => {
                let mark = match (line.checked, line.number) {
                    (Some(done), _) => div()
                        .size(px(13.))
                        .surface(Surface::new(Round::Small.or(px(3.))).line(p.line2))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(done, |d| {
                            d.child(icon(Icon::Check).size(px(9.)).text_color(p.mute))
                        })
                        .into_any_element(),
                    (None, Some(number)) => div()
                        .text_in(FontRole::Ui, 13.5)
                        .text_color(p.faint)
                        .child(format!("{number}."))
                        .into_any_element(),
                    (None, None) => div()
                        .mr(px(2.))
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
                            .h(px(drawn_line(FontRole::Ui, SIZE, SIZE * LINE)))
                            .pr(px(8.))
                            .flex()
                            .items_center()
                            .justify_end()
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

        // The empty line made for the caret is no passage: nothing is said around it.
        let passage_at = self.passage_of(at);
        let holds = |held: &HashSet<usize>| passage_at.is_some_and(|at| held.contains(&at));
        let marked = holds(&self.marked);
        let mark = fade(part("-marked"), marked, PANEL, window, cx);
        let lit = fade(part("-lit"), holds(&self.lit), PANEL, window, cx);
        let editable = self.editable && line.kind != PassageKind::Rule;
        let (run, ground, hover) = (p.run, p.run_bg, p.hover);
        let table = matches!(line.kind, PassageKind::Row { .. });
        let id = ElementId::Name(
            match passage_at {
                Some(at) => format!("{}-{at}", self.id),
                None => format!("{}-empty", self.id),
            }
            .into(),
        );
        let label = self.marked_label.clone();
        let mark_id =
            ElementId::Name(format!("{}-{}-mark", self.id, passage_at.unwrap_or(at)).into());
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
                    .corners(Round::Small.or(px(5.)))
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
                        .corners(Radius::Px(px(1.)))
                        .bg(run.opacity(mark))
                        .when(marked, |d| d.says(label))
                        .test_support(),
                )
            })
            .child(content)
        });
        let last = at + 1 == self.ids.len();
        let count = self.ids.len() - usize::from(self.text.empty.is_some());
        let now = cx.background_executor().now();
        let here = |under: &&(usize, SharedString, Under)| {
            Some(under.0) == passage_at || (last && under.0 >= count)
        };
        let under: Vec<AnyElement> = (self.under.iter().filter(here).map(|under| (true, under)))
            .chain(self.leaving.iter().filter(here).map(|under| (false, under)))
            .map(|(there, (_, name, draw))| {
                let new = self.came.iter().any(|(came, at)| {
                    came == name && now.saturating_duration_since(*at) < lasting(PANEL)
                });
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
        let (field, editable) = (self.me.clone(), self.editable);
        context
            .with_markdown_extensions(self.whole_links.clone())
            .on_link_click(move |url, event, window, cx| {
                // While it is written, a click on a link puts the caret in it.
                if !editable || event.modifiers().secondary(cx) {
                    open(&field, url, window, cx);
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

fn paragraph(leaf: &Leaf, field: &WeakEntity<MarkdownField>) -> Paragraph {
    let mut made = Paragraph::default();
    let mut written = 0;
    let mut marks = Vec::new();
    let words = |made: &mut Paragraph, marks: Vec<_>, at: Range<usize>| {
        if !at.is_empty() || leaf.text.is_empty() {
            made.push(InlineNode::new(leaf.text[at].to_owned()).marks(marks));
        }
    };
    for (range, style) in &leaf.styles {
        if let (true, Some(url)) = (style.mono, &style.link) {
            words(&mut made, std::mem::take(&mut marks), written..range.start);
            let said = &leaf.text[range.clone()];
            let link = WholeLink {
                words: said.to_owned().into(),
                url: url.clone(),
                at: range.start,
                field: field.clone(),
            };
            made.push(InlineNode::custom(
                MarkdownNode::new(WHOLE_LINK, link).text(said.to_owned()),
            ));
            written = range.end;
            continue;
        }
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
        marks.push((range.start - written..range.end - written, mark));
    }
    let end = leaf.text.len();
    if written < end || end == 0 {
        words(&mut made, marks, written..end);
    }
    made
}

/// The name of the Markdown node of a link drawn whole.
const WHOLE_LINK: &str = "markdown-field-link";

/// A link drawn whole, in the fixed-width face.
#[derive(Clone)]
struct WholeLink {
    words: SharedString,
    url: String,
    at: usize,
    field: WeakEntity<MarkdownField>,
}

struct WholeLinks;

impl MarkdownPlugin for WholeLinks {
    fn name(&self) -> &str {
        WHOLE_LINK
    }

    // The field reads its text itself.
    fn parse(&self, _: &mdast::Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        None
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let link = node.data::<WholeLink>()?.clone();
        let p = palette(cx);
        let size = f32::from(context.font_size()) * 0.88;
        let (field, url) = (link.field, link.url);
        let id = ElementId::Name(format!("whole-link-{}", link.at).into());
        let drawn = hoverable(
            div()
                .id(id)
                .mono(size)
                // On the line of the words around it: its own box stands lower.
                .relative()
                .top(px(size * -0.2))
                .cursor_pointer()
                .named(Role::Link, link.words.clone())
                .clicked(window, move |_, window, cx| open(&field, &url, window, cx))
                .child(link.words),
            move |d, t| {
                d.text_color(mix(p.text, p.run, t))
                    .edge(Side::Bottom, mix(p.faint, p.run, t))
            },
        );
        Some(InlineElement::new(drawn))
    }
}

/// Opens a link of a field as its application does, else as the system does.
fn open(field: &WeakEntity<MarkdownField>, url: &str, window: &mut Window, cx: &mut App) {
    let asked = field.read_with(cx, |field, _| field.on_link.clone());
    match asked.ok().flatten() {
        Some(open) => open(url, window, cx),
        None => cx.open_url(url),
    }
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
        // What it moves is drawn in the next frame, once this one is.
        let field = self.field.downgrade();
        cx.defer(move |cx| {
            field.update(cx, |field, cx| field.reveals(cx)).ok();
        });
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
            field
                .update(cx, |field, cx| {
                    // What was selected is all of it now.
                    if std::mem::take(&mut field.selecting) && field.text.has_selection() {
                        cx.notify();
                    }
                })
                .ok();
        });
        self.list.paint(window, cx);
        let field = self.field.read(cx);
        let (focus, editable) = (field.focus.clone(), field.editable);
        if !focus.is_focused(window) || !editable {
            return;
        }
        let spot = field.spot();
        if let Some(place) = field.place_of(spot) {
            let at = place.position(spot.at);
            let height = place.geometry.caret_height();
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
        let caret = self.text.spot(self.text.caret);
        let anchor = self.text.spot(self.text.anchor);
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
        let range = &self.composing.as_ref()?.at;
        let (from, to) = (self.text.spot(range.start), self.text.spot(range.end));
        let text = self.letters(from);
        let same = (from.line, from.leaf) == (to.line, to.leaf);
        same.then(|| to_utf16(text, from.at)..to_utf16(text, to.at))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.compose_ends(cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        words: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let composed = self.composing.is_some();
        // A word is undone at once, with the blank after it.
        let typing = !composed
            && range.is_none()
            && !self.text.has_selection()
            && words.chars().any(|c| !c.is_whitespace());
        self.takes(range, cx);
        if composed && self.editable {
            // The word that was composed is the change, not each of its letters.
            self.text.insert(words);
            self.follow();
            self.reveal = true;
            self.compose_ends(cx);
            return;
        }
        let words = words.to_owned();
        self.change(typing, |text| text.insert(&words), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        words: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable {
            return;
        }
        let (before, settled) = (self.text.moment(), self.text.settled());
        self.takes(range, cx);
        match words.is_empty() {
            true => {
                self.text.delete();
            }
            false => self.text.insert(words),
        }
        let end = self.text.caret;
        let at = end.saturating_sub(self.text.landed)..end;
        match &mut self.composing {
            Some(composing) => composing.at = at,
            None => {
                self.composing = Some(Composing {
                    at,
                    before,
                    settled,
                    waiting: None,
                })
            }
        }
        self.follow();
        self.reveal = true;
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
        let at = |unit| place.position(from_utf16(self.letters(spot), unit));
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
        let at = self.place_of(spot)?.index(at);
        Some(to_utf16(self.letters(spot), at))
    }
}

impl MarkdownField {
    /// Selects what the platform replaces: a range of the leaf the caret is in, what is being
    /// composed, or what is selected already.
    fn takes(&mut self, range: Option<Range<usize>>, cx: &mut Context<Self>) {
        let range = match range {
            Some(range) => {
                let spot = self.spot();
                let text = self.letters(spot);
                let (from, to) = (from_utf16(text, range.start), from_utf16(text, range.end));
                let at = |at| self.text.written(Spot { at, ..spot });
                Some(at(from)..at(to))
            }
            None => self
                .composing
                .as_ref()
                .map(|composing| composing.at.clone()),
        };
        if let Some(range) = range.filter(|_| self.editable) {
            self.text.select(range.start, range.end);
            self.follow();
            cx.notify();
        }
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
