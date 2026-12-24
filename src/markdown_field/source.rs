//! The text of a [`MarkdownField`](super::MarkdownField): Markdown, the passages it is drawn by,
//! and where each letter drawn is written. An edit is made in the Markdown itself, at the letter
//! it is about: what is not touched stays as its author wrote it, marks and wrapping included.
//!
//! A place in the text is a byte of the Markdown. Pure functions, without a window.

use std::ops::Range;

use markdown::mdast::{AlignKind, Node};
use unicode_segmentation::UnicodeSegmentation as _;

/// What a passage is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageKind {
    Paragraph,
    /// A title, of its level.
    Title(u8),
    /// An item of a list.
    Item,
    /// A row of a table; its head is the first.
    Row {
        head: bool,
    },
    Code,
    Rule,
    /// What is drawn as it is written: HTML, a definition.
    Raw,
}

/// How letters are drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Style {
    pub bold: bool,
    pub italic: bool,
    pub struck: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// Letters drawn, and where they are written.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seg {
    drawn: Range<usize>,
    source: Range<usize>,
    /// Written in other letters than those drawn (an entity, an escape): it is taken whole.
    whole: bool,
}

/// Marks around letters: `**bold**`, a link.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Inline {
    outer: Range<usize>,
    inner: Range<usize>,
    drawn: Range<usize>,
    /// What is typed at its end goes on in it: bold does, a link does not.
    goes_on: bool,
}

/// A run of text in one line of a passage: all of it, or a cell of a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Leaf {
    pub text: String,
    pub styles: Vec<(Range<usize>, Style)>,
    /// Where it is written, its marks included.
    pub source: Range<usize>,
    segs: Vec<Seg>,
    inlines: Vec<Inline>,
}

/// A passage of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub kind: PassageKind,
    /// How many items it is under.
    pub level: usize,
    pub quoted: bool,
    /// The mark at its left, for an item: its number, or nothing for a dot.
    pub number: Option<usize>,
    /// Whether an item is done, for one that says.
    pub checked: Option<bool>,
    /// The language of a block of code.
    pub language: Option<String>,
    /// The columns of a row that are aligned to the right.
    pub right: Vec<bool>,
    /// Where it is written, its own mark (`- `, `## `) included.
    pub source: Range<usize>,
    pub leaves: Vec<Leaf>,
}

impl Line {
    /// Whether it can go on into another: a table's cell or a block of code cannot.
    fn joins(&self) -> bool {
        matches!(
            self.kind,
            PassageKind::Paragraph | PassageKind::Title(_) | PassageKind::Item
        )
    }

    /// The same passage as it is drawn, wherever it is written.
    pub fn looks_like(&self, other: &Line) -> bool {
        let same = |(a, b): (&Leaf, &Leaf)| a.text == b.text && a.styles == b.styles;
        (self.kind, self.level, self.quoted, self.number)
            == (other.kind, other.level, other.quoted, other.number)
            && (self.checked, &self.language, &self.right)
                == (other.checked, &other.language, &other.right)
            && self.leaves.len() == other.leaves.len()
            && self.leaves.iter().zip(&other.leaves).all(same)
    }
}

impl Leaf {
    fn empty(at: usize) -> Leaf {
        Leaf {
            text: String::new(),
            styles: Vec::new(),
            source: at..at,
            segs: Vec::new(),
            inlines: Vec::new(),
        }
    }

    /// Where the letter `at` of what is drawn is written, a place between two being after the
    /// first: what is typed there goes on with it.
    fn written(&self, at: usize) -> usize {
        if at == 0 {
            return self.source.start;
        }
        let seg = self.segs.iter().find(|seg| at <= seg.drawn.end);
        match seg {
            Some(seg) if at == seg.drawn.end => seg.source.end,
            Some(seg) if seg.whole => seg.source.start,
            Some(seg) => seg.source.start + (at - seg.drawn.start),
            None => self.source.end,
        }
    }

    /// The letter drawn that the byte `at` of the source is.
    fn drawn(&self, at: usize) -> usize {
        for seg in &self.segs {
            if at < seg.source.start {
                return seg.drawn.start;
            }
            if at < seg.source.end {
                return match seg.whole {
                    true => seg.drawn.start,
                    false => seg.drawn.start + (at - seg.source.start),
                };
            }
        }
        self.text.len()
    }

    /// What is taken out of the source with the letters `cut`: the letters, and the marks left
    /// with nothing between them. Marks that keep a blank beside them would no longer be marks:
    /// the blank goes out of them, as the second list says (where, and what is put there).
    fn cut(&self, cut: Range<usize>) -> (Vec<Range<usize>>, Vec<(usize, String)>) {
        let mut out: Vec<Range<usize>> = Vec::new();
        for seg in &self.segs {
            let (from, to) = (cut.start.max(seg.drawn.start), cut.end.min(seg.drawn.end));
            if from < to {
                out.push(match seg.whole {
                    true => seg.source.clone(),
                    false => {
                        let at = |drawn: usize| seg.source.start + (drawn - seg.drawn.start);
                        at(from)..at(to)
                    }
                });
            }
        }
        let mut put = Vec::new();
        for inline in &self.inlines {
            let drawn = &inline.drawn;
            if cut.start <= drawn.start && drawn.end <= cut.end {
                out.push(inline.outer.clone());
            } else if inline.goes_on && cut.start < drawn.end && drawn.end <= cut.end {
                let kept = &self.text[drawn.start..cut.start];
                let blank = kept.len() - kept.trim_end().len();
                if blank > 0 {
                    out.push(self.written(cut.start - blank)..self.written(cut.start));
                    put.push((inline.outer.end, kept[kept.len() - blank..].to_owned()));
                }
            } else if inline.goes_on && cut.start <= drawn.start && drawn.start < cut.end {
                let kept = &self.text[cut.end..drawn.end];
                let blank = kept.len() - kept.trim_start().len();
                if blank > 0 {
                    out.push(self.written(cut.end)..self.written(cut.end + blank));
                    put.push((inline.outer.start, kept[..blank].to_owned()));
                }
            }
        }
        (out, put)
    }
}

/// Reads a line's letters out of the parser's nodes.
struct Reader<'a> {
    source: &'a str,
    leaf: Leaf,
    style: Style,
}

fn span(node: &Node) -> Range<usize> {
    let place = node.position();
    place.map_or(0..0, |at| at.start.offset..at.end.offset)
}

impl<'a> Reader<'a> {
    fn put(&mut self, text: &str, source: Range<usize>, whole: bool) {
        if text.is_empty() {
            return;
        }
        let start = self.leaf.text.len();
        self.leaf.text.push_str(text);
        let drawn = start..self.leaf.text.len();
        if self.style != Style::default() {
            match self.leaf.styles.last_mut() {
                Some((last, style)) if last.end == start && *style == self.style => {
                    last.end = drawn.end
                }
                _ => self.leaf.styles.push((drawn.clone(), self.style.clone())),
            }
        }
        match self.leaf.segs.last_mut() {
            Some(last) if !whole && !last.whole && last.source.end == source.start => {
                last.source.end = source.end;
                last.drawn.end = drawn.end;
            }
            _ => self.leaf.segs.push(Seg {
                drawn,
                source,
                whole,
            }),
        }
    }

    /// Letters the parser read from `at`: each beside what it was read from.
    fn text(&mut self, value: &str, at: Range<usize>) {
        let source = self.source;
        let mut i = at.start;
        let mut letters = value.chars().peekable();
        while let Some(letter) = letters.next() {
            let rest = &source[i.min(at.end)..at.end];
            let Some(written) = rest.chars().next() else {
                break;
            };
            if letter == '\n' {
                // A line that goes on: its end, and what starts the next (its indentation, the
                // mark of a quote), read as one blank.
                let end = rest.find('\n').map_or(rest.len(), |end| end + 1);
                let next = letters.peek().copied();
                let start = rest[end..]
                    .find(|c: char| Some(c) == next || !(c.is_whitespace() || c == '>'))
                    .unwrap_or(0);
                self.put(" ", i..i + end + start, true);
                i += end + start;
            } else if written == '\\' && letter != '\\' {
                let long = 1 + letter.len_utf8();
                self.put(letter.encode_utf8(&mut [0; 4]), i..i + long, true);
                i += long;
            } else if written == '\\' && rest[1..].starts_with('\\') {
                self.put("\\", i..i + 2, true);
                i += 2;
            } else if written == '&' && (letter != '&' || rest.starts_with("&amp;")) {
                let long = rest.find(';').map_or(1, |end| end + 1);
                self.put(letter.encode_utf8(&mut [0; 4]), i..i + long, true);
                i += long;
            } else {
                let long = written.len_utf8();
                let same = written == letter;
                self.put(letter.encode_utf8(&mut [0; 4]), i..i + long, !same);
                i += long;
            }
        }
    }

    fn marked(&mut self, node: &Node, goes_on: bool, change: impl FnOnce(&mut Style)) {
        let outer = span(node);
        let children = node.children().map_or(&[][..], Vec::as_slice);
        let inner = match (children.first(), children.last()) {
            (Some(first), Some(last)) => span(first).start..span(last).end,
            _ => outer.end..outer.end,
        };
        let (start, before) = (self.leaf.text.len(), self.style.clone());
        change(&mut self.style);
        self.nodes(children);
        self.style = before;
        self.leaf.inlines.push(Inline {
            outer,
            inner,
            drawn: start..self.leaf.text.len(),
            goes_on,
        });
    }

    fn nodes(&mut self, nodes: &[Node]) {
        for node in nodes {
            let at = span(node);
            match node {
                Node::Text(text) => self.text(&text.value, at),
                Node::Strong(_) => self.marked(node, true, |style| style.bold = true),
                Node::Emphasis(_) => self.marked(node, true, |style| style.italic = true),
                Node::Delete(_) => self.marked(node, true, |style| style.struck = true),
                Node::Link(link) => {
                    let url = link.url.clone();
                    self.marked(node, false, |style| style.link = Some(url));
                }
                Node::InlineCode(code) => {
                    let start = self.leaf.text.len();
                    let written = &self.source[at.clone()];
                    let found = written.find(&code.value).map(|start| at.start + start);
                    let inner = found.map_or(at.clone(), |start| start..start + code.value.len());
                    self.style.code = true;
                    self.put(&code.value, inner.clone(), found.is_none());
                    self.style.code = false;
                    self.leaf.inlines.push(Inline {
                        outer: at,
                        inner,
                        drawn: start..self.leaf.text.len(),
                        goes_on: false,
                    });
                }
                Node::Image(image) => {
                    let said = match image.alt.is_empty() {
                        true => "image",
                        false => &image.alt,
                    };
                    self.put(said, at, true);
                }
                Node::Break(_) => self.put("\n", at, true),
                // Written as it is: a tag, a note's mark.
                _ => {
                    let written = &self.source[at.clone()];
                    self.put(&written.replace('\n', " "), at, written.contains('\n'));
                }
            }
        }
    }
}

struct Lines<'a> {
    source: &'a str,
    found: Vec<Line>,
    level: usize,
    quoted: bool,
}

impl Lines<'_> {
    fn leaf(&self, nodes: &[Node], start: usize) -> Leaf {
        let mut reader = Reader {
            source: self.source,
            leaf: Leaf::empty(start),
            style: Style::default(),
        };
        reader.nodes(nodes);
        let end = nodes.last().map_or(start, |last| span(last).end);
        reader.leaf.source = start..end.max(start);
        reader.leaf
    }

    fn line(&self, kind: PassageKind, source: Range<usize>, leaves: Vec<Leaf>) -> Line {
        Line {
            kind,
            level: self.level,
            quoted: self.quoted,
            number: None,
            checked: None,
            language: None,
            right: Vec::new(),
            source,
            leaves,
        }
    }

    /// Written as it is, a line of the source for a line drawn.
    fn raw(&self, at: Range<usize>) -> Leaf {
        let mut leaf = Leaf::empty(at.start);
        leaf.text = self.source[at.clone()].to_owned();
        leaf.segs.extend((!at.is_empty()).then(|| Seg {
            drawn: 0..at.len(),
            source: at.clone(),
            whole: false,
        }));
        leaf.source = at;
        leaf
    }

    fn code(&self, value: &str, at: Range<usize>) -> Leaf {
        let written = &self.source[at.clone()];
        let fenced = written.starts_with("```") || written.starts_with("~~~");
        let mut i = match fenced {
            true => written.find('\n').map_or(at.end, |end| at.start + end + 1),
            false => at.start,
        };
        let mut leaf = Leaf::empty(i.min(at.end));
        for (n, line) in value.split('\n').enumerate() {
            if n > 0 {
                let end = self.source[i..at.end]
                    .find('\n')
                    .map_or(at.end, |end| i + end);
                let next = (end + 1).min(at.end);
                let drawn = leaf.text.len()..leaf.text.len() + 1;
                leaf.text.push('\n');
                leaf.segs.push(Seg {
                    drawn,
                    source: end..next,
                    whole: false,
                });
                i = next;
            }
            // Its indentation, when the block has one, is not of the code.
            let end = self.source[i..at.end]
                .find('\n')
                .map_or(at.end, |end| i + end);
            let start = match self.source[i..end].trim_end_matches('\r').ends_with(line) {
                true => i + self.source[i..end].trim_end_matches('\r').len() - line.len(),
                false => i,
            };
            if !line.is_empty() {
                let drawn = leaf.text.len()..leaf.text.len() + line.len();
                leaf.segs.push(Seg {
                    drawn,
                    source: start..(start + line.len()).min(at.end),
                    whole: false,
                });
                leaf.text.push_str(line);
            }
            i = (start + line.len()).min(at.end);
        }
        leaf.source.end = i.max(leaf.source.start);
        leaf
    }

    fn blocks(&mut self, nodes: &[Node]) {
        for node in nodes {
            let at = span(node);
            match node {
                Node::Paragraph(paragraph) => {
                    let leaf = self.leaf(&paragraph.children, at.start);
                    let line = self.line(PassageKind::Paragraph, at, vec![leaf]);
                    self.found.push(line);
                }
                Node::Heading(title) => {
                    // A title with nothing in it starts after its mark.
                    let mark = self.source[at.clone()].trim_start_matches('#');
                    let after = at.end - mark.len();
                    let blank = usize::from(mark.starts_with([' ', '\t']));
                    let start = title.children.first().map(|first| span(first).start);
                    let leaf = self.leaf(&title.children, start.unwrap_or(after + blank));
                    let line = self.line(PassageKind::Title(title.depth), at, vec![leaf]);
                    self.found.push(line);
                }
                Node::Blockquote(quote) => {
                    let before = std::mem::replace(&mut self.quoted, true);
                    self.blocks(&quote.children);
                    self.quoted = before;
                }
                Node::List(list) => {
                    let first = list.start.unwrap_or(1) as usize;
                    for (n, item) in list.children.iter().enumerate() {
                        let Node::ListItem(own) = item else {
                            continue;
                        };
                        let number = list.ordered.then_some(first + n);
                        self.item(item, &own.children, number, own.checked);
                    }
                }
                Node::Table(table) => {
                    let right: Vec<bool> = (table.align.iter())
                        .map(|align| *align == AlignKind::Right)
                        .collect();
                    for (n, row) in table.children.iter().enumerate() {
                        let cells = row.children().into_iter().flatten();
                        let cells = cells.map(|cell| self.cell(cell)).collect();
                        let kind = PassageKind::Row { head: n == 0 };
                        let mut line = self.line(kind, span(row), cells);
                        line.right = right.clone();
                        self.found.push(line);
                    }
                }
                Node::Code(code) => {
                    let leaf = self.code(&code.value, at.clone());
                    let mut line = self.line(PassageKind::Code, at, vec![leaf]);
                    line.language = code.lang.clone();
                    self.found.push(line);
                }
                Node::ThematicBreak(_) => {
                    let line = self.line(PassageKind::Rule, at, Vec::new());
                    self.found.push(line);
                }
                _ => {
                    let leaf = self.raw(at.clone());
                    let line = self.line(PassageKind::Raw, at, vec![leaf]);
                    self.found.push(line);
                }
            }
        }
    }

    fn item(
        &mut self,
        item: &Node,
        children: &[Node],
        number: Option<usize>,
        checked: Option<bool>,
    ) {
        let at = span(item);
        let (own, rest) = match children.split_first() {
            Some((Node::Paragraph(own), rest)) => (Some(own), rest),
            _ => (None, children),
        };
        let leaf = match own {
            Some(own) => {
                let start = own
                    .children
                    .first()
                    .map_or(at.end, |first| span(first).start);
                self.leaf(&own.children, start)
            }
            None => {
                // Nothing in it yet: what is typed goes after its mark.
                let mark = self.source[at.start..]
                    .find(|c: char| !(c.is_ascii_digit() || "-*+.)".contains(c)))
                    .map_or(self.source.len(), |end| at.start + end);
                Leaf::empty(mark + usize::from(self.source[mark..].starts_with(' ')))
            }
        };
        let end = leaf.source.end.max(at.start);
        let mut line = self.line(PassageKind::Item, at.start..end, vec![leaf]);
        line.number = number;
        line.checked = checked;
        self.found.push(line);
        self.level += 1;
        self.blocks(rest);
        self.level -= 1;
    }

    fn cell(&self, cell: &Node) -> Leaf {
        let children = cell.children().map_or(&[][..], Vec::as_slice);
        match children.first() {
            Some(first) => self.leaf(children, span(first).start),
            None => {
                let at = span(cell);
                let written = &self.source[at.clone()];
                let bar = usize::from(written.starts_with('|'));
                let blank = usize::from(written[bar..].starts_with(' '));
                Leaf::empty(at.start + bar + blank)
            }
        }
    }
}

/// Whether the caret is on a line with nothing on it but the mark of a quote, in no passage.
fn stands_on_nothing(source: &str, lines: &[Line], caret: usize) -> bool {
    let start = source[..caret].rfind('\n').map_or(0, |end| end + 1);
    let end = source[caret..]
        .find('\n')
        .map_or(source.len(), |end| caret + end);
    let blank = source[start..end]
        .chars()
        .all(|c| c == '>' || c.is_whitespace());
    let mut leaves = lines.iter().flat_map(|line| &line.leaves);
    blank && !leaves.any(|leaf| leaf.source.start <= caret && caret <= leaf.source.end)
}

/// The passages of `source`, as a caret at `caret` sees them: the blanks typed before it are
/// drawn, which Markdown drops, and an empty line it stands on is a passage.
pub(super) fn lines(source: &str, caret: Option<usize>) -> Vec<Line> {
    let options = markdown::ParseOptions::gfm();
    let mut lines = Lines {
        source,
        found: Vec::new(),
        level: 0,
        quoted: false,
    };
    if let Ok(root) = markdown::to_mdast(source, &options) {
        lines.blocks(root.children().map_or(&[][..], Vec::as_slice));
    }
    let mut found = lines.found;
    if let Some(caret) = caret {
        let stands = !stands_on_nothing(source, &found, caret);
        for leaf in found.iter_mut().flat_map(|line| &mut line.leaves) {
            let typed = leaf.source.end..caret.max(leaf.source.end);
            let blank = |c: char| c == ' ' || c == '\t';
            if !typed.is_empty() && source[typed.clone()].chars().all(blank) {
                let start = leaf.text.len();
                leaf.text.push_str(&source[typed.clone()]);
                leaf.segs.push(Seg {
                    drawn: start..leaf.text.len(),
                    source: typed.clone(),
                    whole: false,
                });
                leaf.source.end = caret;
            }
        }
        if !stands {
            let at = found
                .iter()
                .position(|line| line.source.start > caret)
                .unwrap_or(found.len());
            let start = source[..caret].rfind('\n').map_or(0, |end| end + 1);
            found.insert(
                at,
                Line {
                    kind: PassageKind::Paragraph,
                    level: 0,
                    quoted: source[start..caret].trim_start().starts_with('>'),
                    number: None,
                    checked: None,
                    language: None,
                    right: Vec::new(),
                    source: start..caret,
                    leaves: vec![Leaf::empty(caret)],
                },
            );
        }
    }
    found
}

/// A place among the letters drawn: the passage, its leaf, the byte of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Spot {
    pub line: usize,
    pub leaf: usize,
    pub at: usize,
}

/// The text being written: its Markdown, the caret and the other end of what is selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Text {
    pub source: String,
    pub caret: usize,
    pub anchor: usize,
}

impl Text {
    pub fn new(source: impl Into<String>) -> Text {
        Text {
            source: source.into(),
            caret: 0,
            anchor: 0,
        }
    }

    pub fn lines(&self) -> Vec<Line> {
        lines(&self.source, Some(self.caret))
    }

    /// The Markdown without the empty line the caret stands on, which is nothing yet.
    pub fn settled(&self) -> String {
        if !stands_on_nothing(&self.source, &lines(&self.source, None), self.caret) {
            return self.source.clone();
        }
        let before = self.source[..self.caret].trim_end_matches(['\n', ' ', '>']);
        let after = self.source[self.caret..].trim_start_matches(['\n', ' ']);
        match (before.is_empty(), after.is_empty()) {
            (_, true) => format!("{before}\n"),
            (true, _) => after.to_owned(),
            _ => format!("{before}\n\n{after}"),
        }
    }

    /// Where the byte `at` of the source is drawn.
    pub fn spot(&self, lines: &[Line], at: usize) -> Spot {
        let mut near = Spot {
            line: 0,
            leaf: 0,
            at: 0,
        };
        for (line, held) in lines.iter().enumerate() {
            for (n, leaf) in held.leaves.iter().enumerate() {
                if at < leaf.source.start {
                    // Between two: the end of the one before, when there is one.
                    return near;
                }
                near = Spot {
                    line,
                    leaf: n,
                    at: leaf.drawn(at),
                };
                if at <= leaf.source.end {
                    return near;
                }
            }
        }
        near
    }

    /// Where the letter at `spot` is written.
    pub fn written(&self, lines: &[Line], spot: Spot) -> usize {
        let leaf = lines
            .get(spot.line)
            .and_then(|line| line.leaves.get(spot.leaf));
        leaf.map_or(self.caret, |leaf| leaf.written(spot.at))
    }

    pub fn selected(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    /// The words selected, as they are drawn.
    pub fn copied(&self, lines: &[Line]) -> String {
        let (from, to) = self.ends(lines);
        let mut said = String::new();
        for (n, line) in lines.iter().enumerate().take(to.line + 1).skip(from.line) {
            let mut first = true;
            for (k, leaf) in line.leaves.iter().enumerate() {
                let spot = |at| Spot {
                    line: n,
                    leaf: k,
                    at,
                };
                let start = from.max(spot(0));
                let end = to.min(spot(leaf.text.len()));
                if start > end || start.line != n || start.leaf != k || end.leaf != k {
                    continue;
                }
                if !said.is_empty() {
                    said.push_str(if first { "\n" } else { "\t" });
                }
                first = false;
                said.push_str(&leaf.text[start.at..end.at]);
            }
        }
        said
    }

    fn ends(&self, lines: &[Line]) -> (Spot, Spot) {
        let selected = self.selected();
        (
            self.spot(lines, selected.start),
            self.spot(lines, selected.end),
        )
    }

    /// Takes the ranges out of the source and puts words in, the caret going to `caret` as it was
    /// before them.
    fn change(&mut self, out: Vec<Range<usize>>, put: Vec<(usize, String)>, caret: usize) {
        // Each byte taken out once, whatever says so.
        let mut out = out;
        out.sort_by_key(|range| range.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for range in out {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => merged.push(range),
            }
        }
        let mut changes: Vec<(Range<usize>, String)> = merged
            .into_iter()
            .map(|range| (range, String::new()))
            .collect();
        for (at, words) in put {
            // At the edge of what is taken out, it takes its place.
            match changes
                .iter_mut()
                .find(|(out, _)| out.start <= at && at <= out.end)
            {
                Some((_, with)) => with.push_str(&words),
                None => changes.push((at..at, words)),
            }
        }
        changes.sort_by_key(|(range, _)| range.start);
        let mut made = String::new();
        let (mut last, mut to) = (0, None);
        for (range, words) in &changes {
            if to.is_none() && caret < range.start {
                to = Some(made.len() + caret - last);
            }
            made.push_str(&self.source[last..range.start]);
            made.push_str(words);
            // A blank put past the marks it was in: the caret was after it, and still is.
            if (to.is_none() && caret <= range.end) || (!words.is_empty() && caret < range.start) {
                to = Some(made.len());
            }
            last = range.end;
        }
        let to = to.unwrap_or_else(|| made.len() + caret - last);
        made.push_str(&self.source[last..]);
        self.source = made;
        (self.caret, self.anchor) = (to, to);
    }

    /// Takes out what is selected; whether something was.
    pub fn delete(&mut self) -> bool {
        let selected = self.selected();
        if selected.is_empty() {
            return false;
        }
        let lines = self.lines();
        let (from, to) = self.ends(&lines);
        let whole = from.line == to.line && from.leaf == to.leaf;
        let leaf = |spot: Spot| &lines[spot.line].leaves[spot.leaf];
        let (mut out, mut put) = (Vec::new(), Vec::new());
        let mut add = |(more, blanks): (Vec<Range<usize>>, Vec<(usize, String)>)| {
            out.extend(more);
            put.extend(blanks);
        };
        if whole {
            add(leaf(from).cut(from.at..to.at));
        } else if lines[from.line].joins() && lines[to.line].joins() {
            let (first, last) = (leaf(from), leaf(to));
            add(first.cut(from.at..first.text.len()));
            add(last.cut(0..to.at));
            let between = first.source.end..last.source.start;
            add((std::iter::once(between).collect(), Vec::new()));
        } else {
            // A table keeps its cells, a block of code its fence: their words alone go.
            for (n, line) in lines.iter().enumerate().take(to.line + 1).skip(from.line) {
                for (k, leaf) in line.leaves.iter().enumerate() {
                    let here = (n, k);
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
                        false => leaf.text.len(),
                    };
                    add(leaf.cut(start..end));
                }
            }
        }
        let caret = leaf(from).written(from.at);
        self.change(out, put, caret);
        true
    }

    /// Types `words` in place of what is selected.
    pub fn insert(&mut self, words: &str) {
        self.delete();
        let lines = self.lines();
        let spot = self.spot(&lines, self.caret);
        let kind = lines.get(spot.line).map(|line| line.kind);
        let words = words.replace("\r\n", "\n").replace('\r', "\n");
        let words = match kind {
            Some(PassageKind::Row { .. }) => words.replace('\n', " ").replace('|', "\\|"),
            Some(PassageKind::Title(_)) => words.replace('\n', " "),
            Some(PassageKind::Code | PassageKind::Raw) => words,
            // Blanks before the first word would be dropped, or make a block of code.
            _ if spot.at == 0 => words.trim_start_matches([' ', '\t']).to_owned(),
            _ => words,
        };
        if words.is_empty() {
            return;
        }
        let mut at = self.caret;
        // What follows a link is not in it, nor is a blank in what is bold: `**bold **` is not.
        if let Some(leaf) = lines
            .get(spot.line)
            .and_then(|line| line.leaves.get(spot.leaf))
        {
            let blank = words.starts_with(char::is_whitespace);
            while let Some(inline) = leaf.inlines.iter().find(|inline| {
                inline.inner.end == at
                    && inline.outer.end > at
                    && spot.at > 0
                    && (blank || !inline.goes_on)
            }) {
                at = inline.outer.end;
            }
        }
        self.source.insert_str(at, &words);
        self.caret = at + words.len();
        self.anchor = self.caret;
    }

    /// A new passage from the caret on.
    pub fn enter(&mut self) {
        self.delete();
        let lines = self.lines();
        let spot = self.spot(&lines, self.caret);
        let Some(line) = lines.get(spot.line) else {
            return self.insert("\n");
        };
        let start = self.source[..self.caret].rfind('\n').map_or(0, |at| at + 1);
        let empty = line
            .leaves
            .get(spot.leaf)
            .is_none_or(|leaf| leaf.text.is_empty());
        match line.kind {
            PassageKind::Row { .. } | PassageKind::Rule => return,
            PassageKind::Code | PassageKind::Raw => return self.insert("\n"),
            // An item with nothing in it ends the list, an empty line of a quote the quote.
            PassageKind::Item if empty => return self.unmark(line),
            PassageKind::Paragraph if empty => {
                if line.quoted {
                    self.unmark(line);
                }
                return;
            }
            _ => {}
        }
        let own = &self.source[start..self.caret.max(start)];
        let quote: String = own
            .chars()
            .take_while(|c| *c == '>' || *c == ' ')
            .collect::<String>()
            .rfind('>')
            .map_or(String::new(), |at| format!("{} ", &own[..=at]));
        let next = match line.kind {
            PassageKind::Item => {
                let mark = &self.source[line.source.start..line.leaves[0].source.start];
                let from = self.source[..line.source.start]
                    .rfind('\n')
                    .map_or(0, |at| at + 1);
                let before = &self.source[from..line.source.start];
                let digits = mark.bytes().take_while(u8::is_ascii_digit).count();
                let mark = match line.number {
                    Some(number) => format!("{}{}", number + 1, &mark[digits..]),
                    None => mark.to_owned(),
                };
                let mark = mark.replace("[x]", "[ ]").replace("[X]", "[ ]");
                format!("\n{before}{mark}")
            }
            _ if quote.is_empty() => "\n\n".to_owned(),
            _ => format!("\n{}\n{quote}", quote.trim_end()),
        };
        // What is marked on both sides of the caret stays marked on both.
        let leaf = &line.leaves[spot.leaf];
        let (mut closes, mut opens) = (String::new(), String::new());
        let mut at = self.caret;
        for inline in &leaf.inlines {
            if inline.drawn.end == spot.at && inline.outer.end > at {
                at = inline.outer.end;
            } else if inline.drawn.start < spot.at && spot.at < inline.drawn.end {
                closes.push_str(&self.source[inline.inner.end..inline.outer.end]);
                opens.insert_str(0, &self.source[inline.outer.start..inline.inner.start]);
            }
        }
        let rest = &self.source[at..leaf.source.end.max(at)];
        let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let before = self.source[..at].trim_end_matches([' ', '\t']).len();
        let made = format!("{closes}{next}{opens}");
        let caret = before + closes.len() + next.len() + opens.len();
        self.source.replace_range(before..at + blank, &made);
        (self.caret, self.anchor) = (caret, caret);
    }

    /// The passage loses its mark (`- `, `## `, `> `) and is a paragraph of its own.
    fn unmark(&mut self, line: &Line) {
        let leaf = &line.leaves[0];
        let start = self.source[..line.source.start]
            .rfind('\n')
            .map_or(0, |at| at + 1);
        let apart = |text: &str| text.is_empty() || text.ends_with("\n\n");
        let mut before = String::new();
        while !apart(&format!("{}{before}", &self.source[..start])) && before.len() < 2 {
            before.push('\n');
        }
        let end = leaf.source.end;
        let after = match self.source[end..].starts_with("\n\n") || self.source[end..].len() <= 1 {
            true => Vec::new(),
            false => vec![(end, "\n".to_owned())],
        };
        let at = leaf.source.start;
        if at == end && !after.is_empty() {
            let words = format!("{before}\n");
            self.source.replace_range(start..end, &words);
            let caret = start + before.len();
            (self.caret, self.anchor) = (caret, caret);
            return;
        }
        for (place, words) in after {
            self.source.insert_str(place, &words);
        }
        self.source.replace_range(start..at, &before);
        let caret = start + before.len();
        (self.caret, self.anchor) = (caret, caret);
    }

    /// Takes out what is selected, or the letter before the caret (`word`: the word); at the start
    /// of a passage, its mark, then its end with the one before.
    pub fn backspace(&mut self, word: bool) {
        if self.delete() {
            return;
        }
        let lines = self.lines();
        let spot = self.spot(&lines, self.caret);
        let Some(line) = lines.get(spot.line) else {
            return;
        };
        if spot.at > 0 {
            let text = &line.leaves[spot.leaf].text;
            self.anchor = self.written(
                &lines,
                Spot {
                    at: before(text, spot.at, word),
                    ..spot
                },
            );
            // From the letter's own start, whatever marks stand between.
            let cut = before(text, spot.at, word)..spot.at;
            let (out, put) = line.leaves[spot.leaf].cut(cut.clone());
            let caret = self.anchor;
            return self.change(out, put, caret);
        }
        match line.kind {
            PassageKind::Item => self.unmark(line),
            PassageKind::Title(_) if line.source.start < line.leaves[0].source.start => {
                self.unmark(line)
            }
            PassageKind::Paragraph | PassageKind::Title(_) => {
                let last = lines[..spot.line]
                    .iter()
                    .rposition(|line| !line.leaves.is_empty());
                match last {
                    Some(last) if lines[last].joins() => self.join(&lines, last, spot.line),
                    Some(last) => {
                        let leaf = lines[last].leaves.last().expect("it has one");
                        self.caret = leaf.source.end;
                        self.anchor = self.caret;
                    }
                    None if line.quoted => self.unmark(line),
                    None => {}
                }
            }
            _ => {}
        }
    }

    /// Takes out what is selected, or the letter after the caret (`word`: the word); at the end
    /// of a passage, what parts it from the next.
    pub fn forward(&mut self, word: bool) {
        if self.delete() {
            return;
        }
        let lines = self.lines();
        let spot = self.spot(&lines, self.caret);
        let Some(leaf) = lines
            .get(spot.line)
            .and_then(|line| line.leaves.get(spot.leaf))
        else {
            return;
        };
        if spot.at < leaf.text.len() {
            let (out, put) = leaf.cut(spot.at..after(&leaf.text, spot.at, word));
            let caret = self.caret;
            return self.change(out, put, caret);
        }
        if let Some(next) = lines.get(spot.line + 1)
            && lines[spot.line].joins()
            && next.joins()
        {
            self.join(&lines, spot.line, spot.line + 1);
        }
    }

    fn join(&mut self, lines: &[Line], first: usize, second: usize) {
        let from = lines[first].leaves[0].source.end;
        let to = lines[second].leaves[0].source.start;
        let between = std::iter::once(from..to.max(from));
        self.change(between.collect(), Vec::new(), from);
    }
}

/// The letter, or the start of the word, before `at`.
pub(super) fn before(text: &str, at: usize, word: bool) -> usize {
    if !word {
        let mut letters = text[..at].grapheme_indices(true);
        return letters.next_back().map_or(0, |(start, _)| start);
    }
    let words = text[..at].split_word_bound_indices().rev();
    let mut words = words.skip_while(|(_, word)| word.trim().is_empty());
    words.next().map_or(0, |(start, _)| start)
}

/// The letter, or the end of the word, after `at`.
pub(super) fn after(text: &str, at: usize, word: bool) -> usize {
    let rest = &text[at..];
    if !word {
        return rest.graphemes(true).next().map_or(at, |one| at + one.len());
    }
    let words = rest.split_word_bound_indices();
    let mut words = words.skip_while(|(_, word)| word.trim().is_empty());
    words
        .next()
        .map_or(text.len(), |(start, word)| at + start + word.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `source` with the caret at `|`, the other end of the selection at `^` when there is one.
    fn text(source: &str) -> Text {
        let caret = source.find('|').unwrap();
        let anchor = source.find('^');
        let clean = source.replace(['|', '^'], "");
        let shift =
            |at: usize, other: Option<usize>| at - usize::from(other.is_some_and(|o| o < at));
        let caret_at = shift(caret, anchor);
        Text {
            source: clean,
            caret: caret_at,
            anchor: anchor.map_or(caret_at, |at| shift(at, Some(caret))),
        }
    }

    fn shown(text: &Text) -> String {
        assert_eq!(text.caret, text.anchor);
        let mut said = text.source.clone();
        said.insert(text.caret, '|');
        said
    }

    fn after_it(source: &str, act: impl FnOnce(&mut Text)) -> String {
        let mut text = text(source);
        act(&mut text);
        // The caret is somewhere that is drawn, and drawn where it is written.
        let lines = text.lines();
        let spot = text.spot(&lines, text.caret);
        assert!(spot.line < lines.len() || lines.is_empty(), "{text:?}");
        shown(&text)
    }

    fn drawn(source: &str) -> Vec<String> {
        lines(source, None)
            .iter()
            .map(|line| {
                let leaves: Vec<&str> = line.leaves.iter().map(|leaf| leaf.text.as_str()).collect();
                leaves.join(" / ")
            })
            .collect()
    }

    const NOTE: &str = "# A note\n\nSee **the plan** and [it](https://a.test).\nIt goes on.\n\n\
        - One\n  - Two &amp; more\n3. Three\n\n> Quoted\n> twice\n\n```rust\nlet a = 1;\n\nlet b;\n\
        ```\n\n| A | B |\n|---|--:|\n| a \\| b | |\n\n---\n";

    #[test]
    fn each_passage_is_a_line_and_each_letter_knows_where_it_is_written() {
        let found = lines(NOTE, None);
        assert_eq!(
            drawn(NOTE),
            [
                "A note",
                "See the plan and it. It goes on.",
                "One",
                "Two & more",
                "Three",
                "Quoted twice",
                "let a = 1;\n\nlet b;",
                "A / B",
                "a | b / ",
                ""
            ]
        );
        assert_eq!(found[3].level, 1);
        assert_eq!(found[4].number, Some(3));
        assert!(found[5].quoted);
        assert_eq!(found[6].language.as_deref(), Some("rust"));
        assert_eq!(found[7].right, [false, true]);
        assert_eq!(found[9].kind, PassageKind::Rule);
        for leaf in found.iter().flat_map(|line| &line.leaves) {
            for seg in leaf.segs.iter().filter(|seg| !seg.whole) {
                assert_eq!(leaf.text[seg.drawn.clone()], NOTE[seg.source.clone()]);
            }
            for (at, _) in leaf.text.grapheme_indices(true) {
                assert_eq!(leaf.drawn(leaf.written(at)), at, "{:?} at {at}", leaf.text);
            }
        }
    }

    #[test]
    fn what_is_typed_goes_where_the_caret_is_and_nothing_else_changes() {
        let typed = |source: &str, words: &str| after_it(source, |text| text.insert(words));
        assert_eq!(typed("A|b *c*  d\n", "x"), "Ax|b *c*  d\n");
        assert_eq!(
            typed("See **the| plan**.\n", "se"),
            "See **these| plan**.\n"
        );
        assert_eq!(typed("See **it|**.\n", "s"), "See **its|**.\n");
        // A blank at the end of what is bold is after it, or it would no longer be bold.
        assert_eq!(typed("See **it|**.\n", " "), "See **it** |.\n");
        assert_eq!(
            typed("[it|](https://a.test)\n", "x"),
            "[it](https://a.test)x|\n"
        );
        assert_eq!(typed("`it|`\n", "x"), "`it`x|\n");
        let mut table = Text::new("| a | b |\n|---|---|\n");
        (table.caret, table.anchor) = (3, 3);
        table.insert("|\nc");
        assert_eq!(table.source, "| a\\| c | b |\n|---|---|\n");
        assert_eq!(typed("^One| two\n", "A"), "A| two\n");
    }

    #[test]
    fn a_blank_typed_at_an_end_is_drawn_until_the_next_word() {
        let mut text = text("One|\n\nTwo\n");
        text.insert(" ");
        let lines = text.lines();
        assert_eq!(lines[0].leaves[0].text, "One ");
        assert_eq!(text.spot(&lines, text.caret).at, 4);
        text.insert("more");
        assert_eq!(text.source, "One more\n\nTwo\n");
        // Before the first word it is nothing.
        assert_eq!(after_it("|One\n", |text| text.insert("  ")), "|One\n");
    }

    #[test]
    fn enter_makes_a_passage_of_the_same_kind_of_place() {
        let entered = |source: &str| after_it(source, Text::enter);
        assert_eq!(entered("One| two\n"), "One\n\n|two\n");
        assert_eq!(entered("## One|\n\nTwo\n"), "## One\n\n|\n\nTwo\n");
        assert_eq!(entered("- One|\n- Two\n"), "- One\n- |\n- Two\n");
        assert_eq!(entered("9. One|\n"), "9. One\n10. |\n");
        assert_eq!(entered("- One\n  - Two|\n"), "- One\n  - Two\n  - |\n");
        assert_eq!(entered("- [x] One|\n"), "- [x] One\n- [ ] |\n");
        assert_eq!(entered("- One\n- |\n"), "- One\n\n|\n");
        assert_eq!(entered("- One\n- |\n- Two\n"), "- One\n\n|\n\n- Two\n");
        assert_eq!(entered("> One|\n"), "> One\n>\n> |\n");
        assert_eq!(entered("**one| two**\n"), "**one**\n\n**|two**\n");
        assert_eq!(entered("```\na|\n```\n"), "```\na\n|\n```\n");
        // What is typed there is a passage.
        let mut text = text("One|\n\nTwo\n");
        text.enter();
        assert_eq!(text.lines().len(), 3);
        assert_eq!(text.settled(), "One\n\nTwo\n");
        text.insert("x");
        assert_eq!(text.source, "One\n\nx\n\nTwo\n");
        assert_eq!(text.settled(), text.source);
    }

    #[test]
    fn a_letter_taken_out_takes_the_marks_it_leaves_empty() {
        let taken = |source: &str| after_it(source, |text| text.backspace(false));
        assert_eq!(taken("One|\n"), "On|\n");
        assert_eq!(taken("a **b|** c\n"), "a | c\n");
        assert_eq!(taken("**one t|**\n"), "**one** |\n");
        assert_eq!(taken("a \\*| b\n"), "a | b\n");
        assert_eq!(taken("e\u{301}|\n"), "|\n");
        let word = |source: &str| after_it(source, |text| text.backspace(true));
        assert_eq!(word("One two|\n"), "One |\n");
        let forward = |source: &str| after_it(source, |text| text.forward(false));
        assert_eq!(forward("On|e\n"), "On|\n");
        assert_eq!(forward("One|\n\nTwo\n"), "One|Two\n");
    }

    #[test]
    fn at_the_start_of_a_passage_its_mark_goes_then_it_joins_the_one_before() {
        let taken = |source: &str| after_it(source, |text| text.backspace(false));
        assert_eq!(taken("## |One\n"), "|One\n");
        assert_eq!(
            taken("- One\n- |Two\n- Three\n"),
            "- One\n\n|Two\n\n- Three\n"
        );
        assert_eq!(taken("One\n\n|Two\n"), "One|Two\n");
        assert_eq!(taken("- One\n\n|Two\n"), "- One|Two\n");
        // Never into a table: the caret goes there.
        assert_eq!(taken("```\na\n```\n\n|Two\n"), "```\na|\n```\n\nTwo\n");
        assert_eq!(taken("|One\n"), "|One\n");
    }

    #[test]
    fn a_selection_taken_out_leaves_the_text_whole() {
        let taken = |source: &str| {
            after_it(source, |text| {
                text.delete();
            })
        };
        assert_eq!(taken("O^ne\n\nTwo\n\nTh|ree\n"), "O|ree\n");
        assert_eq!(taken("a **b^c** d\n\n- e|f\n"), "a **b|**f\n");
        assert_eq!(taken("- O^ne\n- T|wo\n"), "- O|wo\n");
        let mut table = Text::new("| aa | bb |\n|---|---|\n| cc | dd |\n");
        table.anchor = 3;
        table.caret = 25;
        table.delete();
        assert_eq!(table.source, "| a |  |\n|---|---|\n| c | dd |\n");
    }

    #[test]
    fn what_is_selected_is_copied_as_it_is_drawn() {
        let copied = |source: &str| {
            let text = text(source);
            text.copied(&text.lines())
        };
        assert_eq!(copied("a **^b c**\n\n- d|e\n"), "b c\nd");
        assert_eq!(copied("On|e\n"), "");
    }

    #[test]
    fn typing_and_taking_out_anywhere_never_loses_the_rest() {
        let places: Vec<usize> = NOTE.char_indices().map(|(at, _)| at).collect();
        for at in places {
            let mut text = Text::new(NOTE);
            let lines = text.lines();
            let spot = text.spot(&lines, at);
            text.caret = text.written(&lines, spot);
            text.anchor = text.caret;
            let before = text.clone();
            text.insert("x");
            assert_eq!(text.source.len(), NOTE.len() + 1, "typed at {spot:?}");
            text.backspace(false);
            assert_eq!(text.source, before.source, "taken out at {spot:?}");
        }
    }
}
