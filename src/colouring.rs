//! The colouring of a [`CodeEditor`](crate::CodeEditor): what the application's function said of
//! each line, asked again only for the lines a change reaches, a slice at a time.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Rope, RopeExt as _,
};
use gpui_kit::{Context, HighlightStyle, SharedString, Task, Window};

use crate::syntax::{Ink, syntax};

/// What a line leaves to the next one: a number whose meaning is the colouring's own (a comment
/// left open, the depth of a quote). The first line begins with 0.
pub type LineState = u32;

/// The inks of one line, and what it leaves to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Coloured {
    /// Ranges of bytes of the line, in their order and apart from each other. What none covers
    /// has the ink of the text.
    pub inks: Vec<(Range<usize>, Ink)>,
    pub then: LineState,
}

/// The function of the application, from a line without its end and what the line above left.
pub(crate) type Colouring = Rc<dyn Fn(&str, LineState) -> Coloured>;

/// How many bytes are coloured at once: what a frame can give without being late, whatever is
/// typed.
const SLICE: usize = 32 * 1024;
/// How long the window has for itself between two slices.
const BREATH: Duration = Duration::from_millis(4);
/// The engine draws a longer line in the ink of the text: it is not asked for.
const LONGEST: usize = 10_000;

/// One line, as it was last coloured.
#[derive(Clone, Default)]
struct Line {
    /// What it was coloured from; `None` once its text changed.
    begins: Option<LineState>,
    coloured: Coloured,
}

/// The lines of a text and what is left to colour.
#[derive(Default)]
pub(crate) struct Colours {
    text: Rope,
    lines: Vec<Line>,
    /// Every line above it is right.
    next: usize,
}

impl Colours {
    /// Forgets everything: `text` is another one.
    fn restart(&mut self, text: &Rope) {
        self.text = text.clone();
        self.lines = vec![Line::default(); text.lines_len()];
        self.next = 0;
    }

    /// The text became `text` by an edit of the rows from `start` to `old_end`, which now end at
    /// `new_end`.
    fn edited(&mut self, start: usize, old_end: usize, new_end: usize, text: &Rope) {
        let known = old_end < self.lines.len() && new_end >= start;
        if !known || self.lines.len() - old_end + new_end != text.lines_len() {
            return self.restart(text);
        }
        self.text = text.clone();
        self.lines.splice(
            start..=old_end,
            std::iter::repeat_n(Line::default(), new_end - start + 1),
        );
        self.next = self.next.min(start);
    }

    /// Colours what comes next, `most` bytes at the most and one line at the least. Whether some
    /// is left.
    fn advance(&mut self, colouring: &Colouring, most: usize) -> bool {
        let mut given = 0;
        while self.next < self.lines.len() {
            let begins = match self.next {
                0 => 0,
                row => self.lines[row - 1].coloured.then,
            };
            if self.lines[self.next].begins != Some(begins) {
                if given >= most {
                    return true;
                }
                let line = self.text.slice_line(self.next);
                // A line costs something however short it is.
                given += line.len() + 1;
                let coloured = if line.len() > LONGEST {
                    Coloured {
                        inks: Vec::new(),
                        then: begins,
                    }
                } else {
                    let line = line.to_string();
                    let line = line.strip_suffix('\r').unwrap_or(&line);
                    let mut coloured = colouring(line, begins);
                    keep_right(&mut coloured.inks, line);
                    coloured
                };
                self.lines[self.next] = Line {
                    begins: Some(begins),
                    coloured,
                };
            }
            self.next += 1;
        }
        false
    }

    /// The runs that cover `range` of the text, each with its ink.
    fn runs(&self, range: &Range<usize>) -> Vec<(Range<usize>, Option<Ink>)> {
        let mut runs = Vec::new();
        let mut at = range.start;
        let first = self.text.offset_to_point(range.start).row;
        for (row, line) in self.lines.iter().enumerate().skip(first) {
            let start = self.text.line_start_offset(row);
            if start >= range.end {
                break;
            }
            for (span, ink) in &line.coloured.inks {
                let from = (start + span.start).max(at);
                let to = (start + span.end).min(range.end);
                if from >= to {
                    continue;
                }
                if from > at {
                    runs.push((at..from, None));
                }
                runs.push((from..to, Some(*ink)));
                at = to;
            }
        }
        if at < range.end {
            runs.push((at..range.end, None));
        }
        runs
    }

    /// The inks of the line `row`, for a test.
    pub(crate) fn inks(&self, row: usize) -> Vec<(Range<usize>, Ink)> {
        self.lines
            .get(row)
            .map(|line| line.coloured.inks.clone())
            .unwrap_or_default()
    }
}

/// Drops of `inks` what the engine could not draw over `line`: a range that is empty, goes past
/// the end, cuts a character or comes before the end of the one above it.
fn keep_right(inks: &mut Vec<(Range<usize>, Ink)>, line: &str) {
    let mut end = 0;
    inks.retain(|(span, _)| {
        let right = span.start >= end && span.start < span.end && line.get(span.clone()).is_some();
        if right {
            end = span.end;
        }
        right
    });
}

/// The engine's side of a colouring. The engine makes another one when the whole text is
/// replaced, and what this one had left to do goes with it.
pub(crate) struct Highlighter {
    colours: Rc<RefCell<Colours>>,
    colouring: Colouring,
    fresh: bool,
    rest: Option<Task<()>>,
}

impl Highlighter {
    pub(crate) fn new(colours: Rc<RefCell<Colours>>, colouring: Colouring) -> Self {
        Self {
            colours,
            colouring,
            fresh: true,
            rest: None,
        }
    }

    /// Colours a slice now, and the rest a slice at a time once the window has drawn.
    fn colour(&mut self, cx: &mut Context<EditorState>) {
        // Dropped first: one runs at a time, and it reads what is left when it wakes.
        self.rest = None;
        if !self.colours.borrow_mut().advance(&self.colouring, SLICE) {
            return;
        }
        let (colours, colouring) = (self.colours.clone(), self.colouring.clone());
        self.rest = Some(cx.spawn(async move |state, cx| {
            loop {
                cx.background_executor().timer(BREATH).await;
                let left = colours.borrow_mut().advance(&colouring, SLICE);
                if state.update(cx, |_, cx| cx.notify()).is_err() || !left {
                    break;
                }
            }
        }));
    }
}

impl InputHighlighter for Highlighter {
    fn language(&self) -> SharedString {
        SharedString::default()
    }

    fn update(
        &mut self,
        edit: Option<InputEdit>,
        text: &Rope,
        folding: bool,
        window: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        match edit {
            Some(edit) => self.update_batch(&[(edit, text.clone())], folding, window, cx),
            None => {
                self.colours.borrow_mut().restart(text);
                self.colour(cx);
            }
        }
    }

    fn update_batch(
        &mut self,
        edits: &[(InputEdit, Rope)],
        _: bool,
        _: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        let mut colours = self.colours.borrow_mut();
        if std::mem::take(&mut self.fresh) {
            if let Some((_, text)) = edits.last() {
                colours.restart(text);
            }
        } else {
            for (edit, text) in edits {
                colours.edited(
                    edit.start_position.row,
                    edit.old_end_position.row,
                    edit.new_end_position.row,
                    text,
                );
            }
        }
        drop(colours);
        self.colour(cx);
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        self.colours
            .borrow()
            .runs(range)
            .into_iter()
            .map(|(run, ink)| {
                let style = ink.and_then(|ink| resolver.style(ink.name()));
                (run, style.unwrap_or_default())
            })
            .collect()
    }

    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line that holds `/*` opens a comment, one that holds `*/` closes it.
    fn comments() -> Colouring {
        Rc::new(|line, open| {
            let then = match (line.contains("*/"), line.contains("/*")) {
                (true, _) => 0,
                (_, true) => 1,
                _ => open,
            };
            let ink = if open == 1 {
                Ink::Comment
            } else {
                Ink::Keyword
            };
            Coloured {
                inks: vec![(0..line.len(), ink)],
                then,
            }
        })
    }

    fn whole(text: &str) -> Colours {
        let mut colours = Colours::default();
        colours.restart(&Rope::from(text));
        assert!(!colours.advance(&comments(), usize::MAX));
        colours
    }

    #[test]
    fn the_runs_cover_what_is_asked_and_nothing_else() {
        let colours = whole("ab\n\ncd\n");
        assert_eq!(
            colours.runs(&(0..7)),
            [
                (0..2, Some(Ink::Keyword)),
                (2..4, None),
                (4..6, Some(Ink::Keyword)),
                (6..7, None),
            ]
        );
        assert_eq!(colours.runs(&(1..2)), [(1..2, Some(Ink::Keyword))]);
    }

    #[test]
    fn a_change_is_followed_down_to_where_it_changes_nothing() {
        let mut colours = whole("a\nb\nc */\nd");
        let text = Rope::from("/*\nb\nc */\nd");
        colours.edited(0, 0, 0, &text);
        assert!(!colours.advance(&comments(), usize::MAX));
        let ink = |colours: &Colours, row: usize| colours.inks(row)[0].1;
        assert_eq!(ink(&colours, 1), Ink::Comment);
        assert_eq!(ink(&colours, 2), Ink::Comment);
        assert_eq!(ink(&colours, 3), Ink::Keyword);
        // Three lines become one.
        let text = Rope::from("/*\nd");
        colours.edited(1, 3, 1, &text);
        assert!(!colours.advance(&comments(), usize::MAX));
        assert_eq!(colours.lines.len(), 2);
        assert_eq!(ink(&colours, 1), Ink::Comment);
    }

    #[test]
    fn a_slice_stops_and_the_next_one_goes_on() {
        let mut colours = Colours::default();
        colours.restart(&Rope::from("aaaa\nbbbb\ncccc"));
        assert!(colours.advance(&comments(), 5));
        assert_eq!(colours.next, 1);
        assert!(colours.advance(&comments(), 5));
        assert!(!colours.advance(&comments(), 5));
    }

    #[test]
    fn a_range_that_cannot_be_drawn_is_dropped() {
        let ink = Ink::String;
        let mut inks = vec![
            (0..1, ink),
            (2..2, ink),
            (0..3, ink),
            (3..4, ink),
            (4..9, ink),
        ];
        // `é` is on the bytes 1 and 2.
        keep_right(&mut inks, "aéb");
        assert_eq!(inks, [(0..1, ink), (3..4, ink)]);
    }
}
