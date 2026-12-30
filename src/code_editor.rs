//! `CodeEditor`: a text of code that is edited, or only read. Its lines are numbered, a long one
//! scrolls sideways instead of wrapping, and the line of the caret is washed while the text has
//! the focus. It is as large as what holds it.
//!
//! The editing is gpui-base's own engine (the caret, the selections, the undo, IME, the
//! clipboard); this gives it the looks of the kit and what an application asks of a text:
//!
//! - **Its colours.** The kit knows no language. [`CodeEditor::set_colouring`] takes a function
//!   from a line, and what the line above left, to ranges with an [`Ink`](crate::Ink) of
//!   [`Syntax`](crate::Syntax). It is called again for the lines a change reaches and no other, a
//!   slice of the text at a time, so that a long text never makes the typing wait.
//! - **Its marks.** A [`LineMark`] washes a line in a [`Tone`] and puts a sign beside its number.
//!   It follows its line as the text changes above it.
//! - **Its place.** [`CodeEvent::CaretLine`] says the line the caret is on;
//!   [`CodeEditor::go_to_line`] shows one without taking the focus.
//! - **A text from outside.** [`CodeEditor::set_text`] keeps the caret and what is in sight, and
//!   one undo takes it back.
//! - **What is saved.** [`CodeEditor::differs`] says whether the text is another one than the
//!   last given to [`CodeEditor::set_saved`].
//!
//! `Tab` writes a tab, so `Escape` is the way out by the keyboard: it leaves the text, and from
//! there `Tab` goes on to what is after and `Shift+Tab` comes back. In a text that is only read,
//! `Tab` goes on by itself.
//!
//! What moves: the frame and the line of the caret fade with the focus and the frame with the
//! hover, over [`HOVER`]; a mark fades in and out over [`HOVER`]; a line gone to out of sight is
//! glided to over [`PANEL`], and a scroll of the person's stops it. One gone to before the first
//! image is in the middle from that image on.
//!
//! Its parts, for a test: the text `<id>-text`; in [`seen`](crate::seen), the frame `<id>-ring`
//! and each mark `<id>-mark-<line>`.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::input::{
    Editor, EditorLineNumberRenderer, EditorScrollbarContext, EditorState, Escape, InputEditsEvent,
    InputHighlighter, LineDecoration, LineDecorationProvider, Rope, RopeExt as _, TabSize,
};
use gpui_kit::base::{Scrollbar, ScrollbarMode};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, ElementId, Entity, EntityInputHandler as _,
    EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, ParentElement,
    Pixels, Point, Render, ShapedLine, SharedString, Styled, Subscription, TestSupportExt, TextRun,
    TextStyle, Window, canvas, div, point, px,
};

use crate::a11y::text_input;
use crate::color::mix;
use crate::colouring::{Coloured, Colouring, Colours, Highlighter, LineState};
use crate::field::{StyledField as _, code_style};
use crate::icons::Icon;
use crate::ids::part;
use crate::interact::{fade, hoverable};
use crate::look::{Shaped as _, Surface};
use crate::motion::{HOVER, Motion, PANEL};
use crate::scroll_area::{BAR, BAR_MIN};
use crate::seen;
use crate::select::Tone;
use crate::space;
use crate::syntax::Ink;
use crate::theme::{Colours as Theme, Palette, palette, radius};
use crate::tokens::Round;
use crate::typography::Type as _;

/// The size of the text.
const SIZE: f32 = 12.;
/// How many columns a tab is drawn over.
const TAB: usize = 4;

/// What happened to a [`CodeEditor`]. What the application did itself is not said back to it,
/// except that a text it gave moved the line of the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeEvent {
    /// The person changed the text: typed, pasted, undid.
    Changed,
    /// The caret is on another line, as they are numbered.
    CaretLine(usize),
    /// `Escape` left the text.
    Left,
}

/// A line that stands out: washed in a tone, with a sign beside its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineMark {
    /// As it is numbered: the first one is 1.
    pub line: usize,
    pub tone: Tone,
    pub sign: Icon,
}

impl LineMark {
    pub fn new(line: usize, tone: Tone, sign: Icon) -> Self {
        Self { line, tone, sign }
    }

    /// The wash of the line and the ink of its sign. A line keeps the inks of its code, which the
    /// strongest fill would hide: that tone is the selection's wash with the accent's sign.
    fn colours(&self, p: &Palette) -> (Hsla, Hsla) {
        match self.tone {
            Tone::Strong => (p.sel, p.acc_ink()),
            tone => (tone.fill(p), tone.ink(p)),
        }
    }
}

/// A mark as it is drawn.
struct Shown {
    mark: LineMark,
    /// How far it is in; it goes when it heads for 0 and is there.
    motion: Motion,
}

/// The marks, as the engine asks for them at each frame.
#[derive(Clone, Default)]
struct Marks(Rc<RefCell<Vec<Shown>>>);

impl LineDecorationProvider for Marks {
    fn line_decorations(&self, rows: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let now = cx.background_executor().now();
        let p = palette(cx);
        self.0
            .borrow()
            .iter()
            .filter(|shown| rows.contains(&(shown.mark.line - 1)))
            .map(|shown| {
                let t = shown.motion.value(now);
                let (wash, ink) = shown.mark.colours(&p);
                LineDecoration::new(shown.mark.line - 1)
                    .with_background(wash.opacity(t))
                    .with_gutter_icon(shown.mark.sign.path(), ink.opacity(t))
            })
            .collect()
    }

    /// Always, so that the text does not move sideways with the first mark.
    fn has_gutter_icons(&self) -> bool {
        true
    }
}

/// The numbers of the lines, fainter than the text but for the line of the caret.
struct Numbers {
    ink: Hsla,
    here: Hsla,
}

impl EditorLineNumberRenderer for Numbers {
    fn measure_line_numbers(
        &self,
        digits: usize,
        text: &TextStyle,
        window: &Window,
    ) -> (Pixels, Pixels) {
        let (width, _) = ().measure_line_numbers(digits, text, window);
        (width, space::MD)
    }

    fn shape_line_number(
        &self,
        number: usize,
        is_active: bool,
        text: &TextStyle,
        window: &Window,
        _: &App,
    ) -> ShapedLine {
        let label = SharedString::from(number.to_string());
        let run = TextRun {
            color: if is_active { self.here } else { self.ink },
            ..text.to_run(label.len())
        };
        let size = text.font_size.to_pixels(window.rem_size());
        window.text_system().shape_line(label, size, &[run], None)
    }
}

/// The view going to a line.
struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    motion: Motion,
    /// Where it put the view last, and before that: anywhere else, the person scrolled.
    put: [Point<Pixels>; 2],
}

pub struct CodeEditor {
    id: ElementId,
    label: SharedString,
    state: Entity<EditorState>,
    colours: Rc<RefCell<Colours>>,
    marks: Marks,
    saved: Rope,
    differs: bool,
    /// The line of the caret last told, or gone to.
    line: usize,
    glide: Option<Glide>,
    /// A line was gone to before the first image: that image has it in its middle.
    starts_there: bool,
    /// The change being told is the application's own.
    outside: bool,
    /// What has the focus once `Escape` left the text.
    out: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<CodeEvent> for CodeEditor {}

impl CodeEditor {
    /// The editor `id`, named `label` to a screen reader. `text` is taken as saved.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = text.into();
        let marks = Marks::default();
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .soft_wrap(false)
                .folding(false)
                .searchable(false)
                .auto_close(false)
                .active_line_only_when_focused(true)
                // The room of the bar under the last line.
                .scroll_beyond_last_line(Some(1))
                .tab_size(TabSize {
                    tab_size: TAB,
                    hard_tabs: true,
                })
                .default_value(text);
            state.create_line_decorations_collection(Rc::new(marks.clone()), cx);
            state.set_scrollbar_renderer(Some(Rc::new(bars)));
            state.set_field_style(code_style(0., cx));
            state
        });
        let subscriptions = [
            cx.subscribe(&state, |code, _, event: &InputEditsEvent, cx| {
                code.edited(event, cx);
            }),
            cx.observe(&state, |code, state, cx| {
                let line = line_of(state.read(cx));
                if line != code.line {
                    code.line = line;
                    cx.emit(CodeEvent::CaretLine(line));
                }
            }),
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
        ];
        Self {
            id: id.into(),
            label: label.into(),
            saved: state.read(cx).text().clone(),
            state,
            colours: Rc::default(),
            marks,
            differs: false,
            line: 1,
            glide: None,
            starts_there: false,
            outside: false,
            out: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// Colours the text with `colouring`, from now on. It is given a line without its end and
    /// what the line above left (0 for the first one), and says the line's inks and what it
    /// leaves to the next, which is asked again only when that changed. It is called for each
    /// line that is typed in: it reads the line and nothing else. A line longer than 10,000 bytes
    /// is not given to it and keeps the ink of the text.
    pub fn set_colouring(
        &mut self,
        colouring: impl Fn(&str, LineState) -> Coloured + 'static,
        cx: &mut Context<Self>,
    ) {
        let colours = self.colours.clone();
        let colouring: Colouring = Rc::new(colouring);
        self.state.update(cx, |state, cx| {
            state.set_highlighter_factory(
                Rc::new(move |_: &str| {
                    let highlighter: Box<dyn InputHighlighter> =
                        Box::new(Highlighter::new(colours.clone(), colouring.clone()));
                    Some(highlighter)
                }),
                cx,
            );
        });
    }

    /// The text as it is now.
    pub fn text(&self, cx: &App) -> SharedString {
        self.state.read(cx).value()
    }

    /// Gives the text another value, which comes from outside: a file that changed, a tool. The
    /// caret and the selection stay on the characters they are on, or at the same line and column
    /// when their line is gone; the first line in sight stays where it is; the marks follow their
    /// lines. One undo takes it back. Nothing happens when the text is the same.
    pub fn set_text(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        let Some(hunk) = Hunk::between(&self.text(cx), &text) else {
            return;
        };
        self.glide = None;
        // What is being composed is kept as it stands, and is the person's.
        self.state.update(cx, |state, cx| {
            if state.is_composing() {
                state.unmark_text(window, cx);
            }
        });
        self.tell_nothing(true, cx);
        let change = self
            .state
            .update(cx, |state, cx| hunk.apply(state, window, cx));
        self.tell_nothing(false, cx);
        self.move_marks(|row| change.row(row));
        self.compare(cx);
        cx.notify();
    }

    /// Whether what is told of the text from here on is the application's own doing. The engine
    /// tells it in the order it was done, so this is said in that order too.
    fn tell_nothing(&mut self, on: bool, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, |code, _| code.outside = on).ok();
        });
    }

    /// What is saved: [`CodeEditor::differs`] compares the text with it.
    pub fn set_saved(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text: SharedString = text.into();
        self.saved = Rope::from(text.as_ref());
        self.compare(cx);
    }

    /// Whether the text is another one than what is saved. It is up to date when
    /// [`CodeEvent::Changed`] is told.
    pub fn differs(&self) -> bool {
        self.differs
    }

    fn compare(&mut self, cx: &mut Context<Self>) {
        let text = self.state.read(cx).text();
        let differs = text.len() != self.saved.len() || *text != self.saved;
        if differs != self.differs {
            self.differs = differs;
            cx.notify();
        }
    }

    /// A text that is only read keeps its caret, its selection and its copy, and takes a text
    /// from outside. What was done before can no longer be undone.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        self.state
            .update(cx, |state, cx| state.set_readonly(read_only, cx));
        cx.notify();
    }

    /// The marks from now on: those that were there stay, the others fade in and out. A line has
    /// one mark, the last given. One given for a line past the end is not drawn.
    pub fn set_marks(&mut self, marks: impl IntoIterator<Item = LineMark>, cx: &mut Context<Self>) {
        let mut wanted: Vec<LineMark> = Vec::new();
        for mark in marks {
            assert!(mark.line > 0, "the first line is 1");
            wanted.retain(|other| other.line != mark.line);
            wanted.push(mark);
        }
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let mut shown = self.marks.0.borrow_mut();
        for one in shown.iter_mut() {
            let at = wanted.iter().position(|mark| *mark == one.mark);
            let target = if at.is_some() { 1. } else { 0. };
            if one.motion.target() != target {
                one.motion.animate(target, HOVER, now, reduce);
            }
            if let Some(at) = at {
                wanted.swap_remove(at);
            }
        }
        for mark in wanted {
            let mut motion = Motion::settled(0.);
            motion.animate(1., HOVER, now, reduce);
            shown.push(Shown { mark, motion });
        }
        drop(shown);
        cx.notify();
    }

    /// The line the caret is on, as it is numbered.
    pub fn line(&self, cx: &App) -> usize {
        line_of(self.state.read(cx))
    }

    /// Puts the caret at the start of `line`, the last one when there are fewer, and brings it
    /// into sight, in the middle when it was not. The focus stays where it is; a text that has it
    /// goes on being typed there.
    pub fn go_to_line(&mut self, line: usize, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.starts_there = self.state.read(cx).line_height().is_none();
        self.glide = self.state.update(cx, |state, cx| {
            let row = line.clamp(1, state.text().lines_len()) - 1;
            let start = state.text().line_start_offset(row);
            let from = state.scroll_offset();
            state.set_selected_range(start..start, cx);
            // Before it is drawn, there is no place to come from.
            let height = state.line_height()?;
            let view = state.input_bounds().size.height;
            let top = height * row as f32;
            let to = if top + from.y >= px(0.) && top + from.y + height <= view {
                point(px(0.), from.y)
            } else {
                let content = px(state.content_height_f64() as f32);
                let least = (view - content).min(px(0.));
                point(px(0.), middle(top, height, view).max(least))
            };
            // From where it was: the engine would jump to the caret.
            state.set_scroll_offset(from, cx);
            let mut motion = Motion::settled(0.);
            motion.animate(1., PANEL, now, reduce);
            (from != to).then_some(Glide {
                from,
                to,
                motion,
                put: [from; 2],
            })
        });
        // The application asked for it: it is not told.
        self.line = self.line(cx);
        cx.notify();
    }

    /// The inks of `line`, for a test: nothing in the window says them.
    #[doc(hidden)]
    pub fn inks(&self, line: usize) -> Vec<(Range<usize>, Ink)> {
        self.colours.borrow().inks(line - 1)
    }

    /// The first line in sight and how far the text is scrolled sideways, for a test.
    #[doc(hidden)]
    pub fn view(&self, cx: &App) -> Option<(usize, Pixels)> {
        let state = self.state.read(cx);
        let offset = state.scroll_offset();
        let row = (-offset.y / state.line_height()?).round() as usize;
        Some((row + 1, -offset.x))
    }

    fn edited(&mut self, event: &InputEditsEvent, cx: &mut Context<Self>) {
        self.compare(cx);
        // What came from outside moved the marks as it was set, before others were given.
        if self.outside {
            return;
        }
        for (edit, _) in event.edits() {
            let start = edit.start_position;
            let rows = Rows {
                start: start.row,
                at_line_start: start.column == 0,
                old_end: edit.old_end_position.row,
                new_end: edit.new_end_position.row,
            };
            self.move_marks(|row| rows.moved(row));
        }
        cx.emit(CodeEvent::Changed);
        cx.notify();
    }

    /// Each mark goes where `moved` says its row went.
    fn move_marks(&self, moved: impl Fn(usize) -> usize) {
        let mut shown = self.marks.0.borrow_mut();
        for one in shown.iter_mut() {
            one.mark.line = moved(one.mark.line - 1) + 1;
        }
        // Two lines that became one keep one mark, the last given.
        let mut at = 0;
        while at < shown.len() {
            let mark = shown[at].mark;
            let twice = shown[at].motion.target() > 0.
                && shown[at + 1..]
                    .iter()
                    .any(|other| other.mark.line == mark.line && other.motion.target() > 0.);
            if twice {
                shown.remove(at);
            } else {
                at += 1;
            }
        }
    }

    /// Moves the view on toward the line gone to.
    fn step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(glide) = &mut self.glide else {
            return;
        };
        let here = self.state.read(cx).scroll_offset();
        let near = |put: Point<Pixels>| {
            (put.x - here.x).abs() <= px(1.) && (put.y - here.y).abs() <= px(1.)
        };
        if !glide.put.into_iter().any(near) {
            self.glide = None;
            return;
        }
        let t = glide.motion.value(now);
        let at = point(
            glide.from.x + (glide.to.x - glide.from.x) * t,
            glide.from.y + (glide.to.y - glide.from.y) * t,
        );
        glide.put = [at, glide.put[0]];
        let running = glide.motion.is_running(now);
        self.state
            .update(cx, |state, cx| state.set_scroll_offset(at, cx));
        if running {
            window.request_animation_frame();
        } else {
            self.glide = None;
        }
    }
}

/// How far a text is scrolled for its line at `top` to be in the middle of the view, or as near as
/// its first line allows.
fn middle(top: Pixels, height: Pixels, view: Pixels) -> Pixels {
    ((view - height) / 2. - top).min(px(0.))
}

fn line_of(state: &EditorState) -> usize {
    state.cursor_position().line as usize + 1
}

/// The rows a change reached, before and after it.
#[derive(Clone, Copy, Debug)]
struct Rows {
    start: usize,
    /// It starts at the first column of its row.
    at_line_start: bool,
    old_end: usize,
    new_end: usize,
}

impl Rows {
    /// Where the row `row` is after the change. What is written before the first character of a
    /// line pushes it down; a row in what changed stays, as far as there are enough.
    fn moved(self, row: usize) -> usize {
        let below = row > self.old_end
            || row == self.old_end
                && (self.start < row || self.start == self.old_end && self.at_line_start);
        if below {
            row - self.old_end + self.new_end
        } else if row >= self.start {
            row.min(self.new_end)
        } else {
            row
        }
    }
}

/// The part of a text that another one changes, from the first difference to the last.
struct Hunk {
    range: Range<usize>,
    text: String,
}

impl Hunk {
    fn between(old: &str, new: &str) -> Option<Self> {
        if old == new {
            return None;
        }
        let mut start = (old.bytes().zip(new.bytes()))
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(start) || !new.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = (old[start..].bytes().rev())
            .zip(new[start..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(old.len() - end) || !new.is_char_boundary(new.len() - end) {
            end -= 1;
        }
        let (gone, come) = (old.len() - end - start, new.len() - end - start);
        // A line added above one that begins as it does is that line, not the end of one and the
        // start of the next.
        if gone == 0 {
            start = line_start(new, start, come);
        } else if come == 0 {
            start = line_start(old, start, gone);
        }
        Some(Self {
            range: start..start + gone,
            text: new[start..start + come].to_owned(),
        })
    }

    /// Writes it as one step of the undo, the selections and the view kept, and says how it moved
    /// the text.
    fn apply(
        self,
        state: &mut EditorState,
        window: &mut Window,
        cx: &mut Context<EditorState>,
    ) -> Change {
        let selections = state.selections();
        let scroll = state.scroll_offset();
        let height = state.line_height();
        let old = state.text().clone();

        state.begin_undo_group();
        state.set_selected_range(self.range.clone(), cx);
        state.replace(self.text.clone(), window, cx);
        let change = self.done(old, state.text().clone());
        let selections = selections
            .into_iter()
            .map(|(range, reversed)| {
                let (start, end) = (change.offset(range.start), change.offset(range.end));
                (start.min(end)..end.max(start), reversed)
            })
            .collect();
        state.set_selections(selections, cx);
        state.end_undo_group();

        if let Some(height) = height {
            let top = (-scroll.y / height).floor().max(0.) as usize;
            let down = change.row(top) as f32 - top as f32;
            state.set_scroll_offset(point(scroll.x, scroll.y - height * down), cx);
        }
        change
    }

    fn done(self, old: Rope, new: Rope) -> Change {
        let start = old.offset_to_point(self.range.start);
        let come = self.range.start + self.text.len();
        Change {
            rows: Rows {
                start: start.row,
                at_line_start: start.column == 0,
                old_end: old.offset_to_point(self.range.end).row,
                new_end: new.offset_to_point(come).row,
            },
            range: self.range,
            come,
            old,
            new,
        }
    }
}

/// A [`Hunk`] once written.
struct Change {
    rows: Rows,
    range: Range<usize>,
    /// Where what came ends in the new text.
    come: usize,
    old: Rope,
    new: Rope,
}

impl Change {
    /// Where the row `row` is now. What changed goes from the first difference to the last: a
    /// line between the two that is still there is followed, to the nearest that reads the same.
    fn row(&self, row: usize) -> usize {
        let moved = self.rows.moved(row);
        if row < self.rows.start || row > self.rows.old_end {
            return moved;
        }
        let line = self.old.slice_line(row);
        (self.rows.start..=self.rows.new_end)
            .filter(|row| self.new.slice_line(*row) == line)
            .min_by_key(|row| row.abs_diff(moved))
            .unwrap_or(moved)
    }

    /// Where the offset `at` is now: on the same character, or on the same column of its line in
    /// what changed.
    fn offset(&self, at: usize) -> usize {
        // What is written at the start of a line pushes it, and the caret with it.
        if at < self.range.start || at == self.range.start && !self.rows.at_line_start {
            at
        } else if at >= self.range.end {
            at - self.range.end + self.come
        } else {
            let place = self.old.offset_to_point(at);
            let row = self.row(place.row);
            let start = self.new.line_start_offset(row);
            let line = self.new.slice_line(row);
            let mut column = place.column.min(line.len());
            while !line.is_char_boundary(column) {
                column -= 1;
            }
            start + column
        }
    }
}

/// Where the `len` bytes of `text` at `start`, the only ones another text has not, can be said to
/// begin when that is the start of a line; `start` when it cannot be.
fn line_start(text: &str, start: usize, len: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = start;
    while at > 0 && bytes[at - 1] != b'\n' {
        if bytes[at - 1] != bytes[at + len - 1] {
            return start;
        }
        at -= 1;
    }
    at
}

/// The scroll bars of the kit, which a text of code has on both sides. They can be dragged: their
/// track is wider than what is drawn of them.
fn bars(context: EditorScrollbarContext, _: &mut Window, cx: &mut App) -> AnyElement {
    let p = palette(cx);
    let clear = p.card.opacity(0.);
    let bar = |ink: Hsla| {
        move |style: gpui_kit::base::ScrollbarThumbStyle| {
            style
                .bg(ink)
                .width(BAR)
                .inset(px(2.))
                .radius(BAR / 2.)
                .min_length(BAR_MIN)
        }
    };
    Scrollbar::new(&context)
        .axis(context.axis())
        .placement(context.placement())
        .mode(ScrollbarMode::Always)
        .styles(|styles| {
            styles
                .track(|track| track.bg(clear).width(space::SM))
                .track_hover(|track| track.bg(clear).width(space::SM))
                .track_active(|track| track.bg(clear).width(space::SM))
                .thumb(bar(p.faint.opacity(0.5)))
                .thumb_hover(bar(p.faint.opacity(0.8)))
                .thumb_active(bar(p.faint))
        })
        .into_any_element()
}

impl Focusable for CodeEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Render for CodeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.step(window, cx);
        let now = cx.background_executor().now();
        let mut moving = false;
        self.marks.0.borrow_mut().retain(|shown| {
            let t = shown.motion.value(now);
            let name = format!("mark-{}", shown.mark.line);
            seen::note(&part(&self.id, &name), t);
            let running = shown.motion.is_running(now);
            moving |= running;
            running || shown.motion.target() > 0.
        });
        if moving {
            window.request_animation_frame();
        }

        let p = palette(cx);
        let ring_id = part(&self.id, "ring");
        let focused = self.state.focus_handle(cx).is_focused(window);
        let lit = fade(ring_id.clone(), focused, HOVER, window, cx);
        self.state
            .update(cx, |state, cx| state.set_field_style(code_style(lit, cx)));
        let numbers = Numbers {
            ink: p.faint,
            here: mix(p.faint, p.text, lit),
        };
        // Laid out before the text, as large as it: the engine would show the caret by itself, at
        // the bottom.
        let start = self.starts_there.then(|| {
            let code = cx.weak_entity();
            let start = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                let height = window.line_height();
                code.update(cx, |code, cx| {
                    code.starts_there = false;
                    code.state.update(cx, |state, cx| {
                        let top = height * (line_of(state) - 1) as f32;
                        let y = middle(top, height, bounds.size.height);
                        // The engine holds it to the end of the text.
                        state.set_scroll_offset(point(px(0.), y), cx);
                    });
                })
                .ok();
            };
            canvas(start, |_, _, _, _| {}).absolute().size_full()
        });
        let text = text_input(
            div().id(part(&self.id, "text")),
            &self.state,
            self.label.clone(),
            window,
            cx,
        )
        .size_full()
        .children(start)
        .child(Editor::new(&self.state).with_line_number_renderer(numbers))
        .test_support();
        // After the text, so that Tab goes on from there and Shift+Tab comes back.
        let out = div().absolute().size_0().track_focus(&self.out);
        let frame = div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .min_h_0()
            .p(space::step(space::XS))
            .mono(SIZE)
            .text_color(p.text)
            .on_action(cx.listener(|code, _: &Escape, window, cx| {
                // Once out, it is what is around that Escape closes.
                if code.out.is_focused(window) {
                    return cx.propagate();
                }
                window.focus(&code.out, cx);
                cx.emit(CodeEvent::Left);
            }));
        hoverable(frame, move |frame, hover| {
            let on = hover.max(lit);
            seen::note(&ring_id, on);
            frame
                .surface(
                    Surface::new(Round::Control.or(radius::FIELD))
                        .fill(p.card)
                        .line(mix(p.line, p.focus_line, on)),
                )
                .child(text)
                .child(out)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(old: &str, new: &str, at: usize) -> usize {
        let hunk = Hunk::between(old, new).unwrap();
        let mut whole = old.to_owned();
        whole.replace_range(hunk.range.clone(), &hunk.text);
        assert_eq!(whole, new);
        hunk.done(Rope::from(old), Rope::from(new)).offset(at)
    }

    #[test]
    fn an_offset_stays_on_its_character_when_a_text_changes_around_it() {
        // On the `c`, whatever comes above or below.
        assert_eq!(moved("a\nb\nc\nd", "a\nx\nb\nc\nd", 4), 6);
        assert_eq!(moved("a\nb\nc\nd", "a\nc\nd", 4), 2);
        assert_eq!(moved("a\nb\nc\nd", "a\nb\nc\nd\ne", 4), 4);
        assert_eq!(moved("a\nb\nc\nd", "a\nb\nx\nc\nd", 4), 6);
        // The line added begins as the one it pushes down.
        assert_eq!(moved("\tone\n\ttwo", "\tone\n\tmid\n\ttwo", 6), 11);
        // Nothing is cut inside a character.
        assert_eq!(moved("é1", "è1", 2), 2);
        assert!(Hunk::between("é", "é").is_none());
        // Between two changes, a line that is still there is followed.
        assert_eq!(moved("a\nb\nc", "x\ny\nb\nz", 2), 4);
        // One that is not leaves the caret where it was.
        assert_eq!(moved("a\nbbb\nc", "x\né\nz", 3), 2);
    }

    #[test]
    fn a_row_follows_its_line() {
        let rows = |start, at_line_start, old_end, new_end| Rows {
            start,
            at_line_start,
            old_end,
            new_end,
        };
        // Enter at the start of the row 2, then at its end.
        assert_eq!(rows(2, true, 2, 3).moved(2), 3);
        assert_eq!(rows(2, false, 2, 3).moved(2), 2);
        assert_eq!(rows(2, false, 2, 3).moved(3), 4);
        // The rows 1 to 3 become one.
        assert_eq!(rows(1, false, 3, 1).moved(3), 1);
        assert_eq!(rows(1, false, 3, 1).moved(4), 2);
        assert_eq!(rows(1, false, 3, 1).moved(0), 0);
    }
}
