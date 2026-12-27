//! The text of a [`MarkdownField`](super::MarkdownField): Markdown, the passages it is drawn by,
//! and where each letter drawn is written. An edit is made in the Markdown itself, at the letter
//! it is about: what is not touched stays as its author wrote it, marks and wrapping included.
//!
//! A place in the text is a byte of the Markdown. Pure functions, without a window.

use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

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
    /// A link drawn whole, in the fixed-width face: the caret goes past it, never in it.
    pub mono: bool,
}

/// Which links are drawn whole, by their words.
pub(super) type Mono = Rc<dyn Fn(&str) -> bool>;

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

    /// The same passage once another changed, whatever the number of an item is then: at its level
    /// too with `level`, and with its words with `words`.
    fn reads_as(&self, other: &Line, level: bool, words: bool) -> bool {
        let same = |(a, b): (&Leaf, &Leaf)| a.text == b.text && a.styles == b.styles;
        (self.kind, self.quoted, self.checked) == (other.kind, other.quoted, other.checked)
            && self.number.is_some() == other.number.is_some()
            && (&self.language, &self.right) == (&other.language, &other.right)
            && (!level || self.level == other.level)
            && (!words
                || self.leaves.len() == other.leaves.len()
                    && self.leaves.iter().zip(&other.leaves).all(same))
    }

    /// Whether it is a block of code between fences.
    fn fenced(&self, source: &str) -> bool {
        self.kind == PassageKind::Code && source[self.source.start..].starts_with(['`', '~'])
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

    /// Where what is drawn from `at` on starts, its marks included: past those of what is before.
    fn starts(&self, at: usize) -> usize {
        let Some(seg) = self.segs.iter().find(|seg| at < seg.drawn.end) else {
            return self.written(at);
        };
        let own = match seg.whole {
            true => seg.source.start,
            false => seg.source.start + at.saturating_sub(seg.drawn.start),
        };
        let marks = self
            .inlines
            .iter()
            .filter(|inline| inline.drawn.start == at);
        marks.map(|inline| inline.outer.start).fold(own, usize::min)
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

    /// The end of what is drawn whole that `at` is in, or its start.
    fn past_whole(&self, at: usize, forth: bool) -> usize {
        let within = |seg: &&Seg| seg.whole && seg.drawn.start < at && at < seg.drawn.end;
        match self.segs.iter().find(within) {
            Some(seg) if forth => seg.drawn.end,
            Some(seg) => seg.drawn.start,
            None => at,
        }
    }

    /// The place before `at`: a letter, a word (`word`), or what is drawn whole.
    pub fn before(&self, at: usize, word: bool) -> usize {
        self.past_whole(before(&self.text, at, word), false)
    }

    /// The place after `at`.
    pub fn after(&self, at: usize, word: bool) -> usize {
        self.past_whole(after(&self.text, at, word), true)
    }

    /// The nearest place a caret can be at.
    pub fn nearest(&self, at: usize) -> usize {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        let (start, end) = (self.past_whole(at, false), self.past_whole(at, true));
        if at - start < end - at { start } else { end }
    }

    fn shift(&mut self, by: isize) {
        shift(&mut self.source, by);
        for seg in &mut self.segs {
            shift(&mut seg.source, by);
        }
        for inline in &mut self.inlines {
            shift(&mut inline.outer, by);
            shift(&mut inline.inner, by);
        }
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
        // Marks that end, or start, together keep the same blank: it goes out of all of them.
        let mut first: Option<(usize, String)> = None;
        let mut last: Option<(usize, String)> = None;
        for inline in &self.inlines {
            let drawn = &inline.drawn;
            if drawn.is_empty() {
                // With nothing in them already, they go with what is on both their sides.
                if cut.start < drawn.start && drawn.end < cut.end {
                    out.push(inline.outer.clone());
                }
            } else if cut.start <= drawn.start && drawn.end <= cut.end {
                out.push(inline.outer.clone());
            } else if inline.goes_on && cut.start < drawn.end && drawn.end <= cut.end {
                let kept = &self.text[drawn.start..cut.start];
                let blank = kept.len() - kept.trim_end().len();
                if blank > 0 {
                    out.push(self.written(cut.start - blank)..self.written(cut.start));
                    if last.as_ref().is_none_or(|(at, _)| *at < inline.outer.end) {
                        last = Some((inline.outer.end, kept[kept.len() - blank..].to_owned()));
                    }
                }
            } else if inline.goes_on && cut.start <= drawn.start && drawn.start < cut.end {
                let kept = &self.text[cut.end..drawn.end];
                let blank = kept.len() - kept.trim_start().len();
                if blank > 0 {
                    out.push(self.written(cut.end)..self.written(cut.end + blank));
                    if first
                        .as_ref()
                        .is_none_or(|(at, _)| *at > inline.outer.start)
                    {
                        first = Some((inline.outer.start, kept[..blank].to_owned()));
                    }
                }
            }
        }
        (out, first.into_iter().chain(last).collect())
    }
}

fn shift(range: &mut Range<usize>, by: isize) {
    range.start = range.start.saturating_add_signed(by);
    range.end = range.end.saturating_add_signed(by);
}

/// What an entity (`&amp;`) at the start of `written` reads as, and how long it is; none when it
/// is no entity.
fn entity(written: &str) -> Option<(String, usize)> {
    let end = written.bytes().take(40).position(|byte| byte == b';')?;
    let whole = &written[..=end];
    let name = whole[1..end].trim_start_matches('#');
    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    // The parser holds the names: it is asked.
    let root = markdown::to_mdast(whole, &markdown::ParseOptions::default()).ok()?;
    let Node::Paragraph(read) = root.children()?.first()? else {
        return None;
    };
    match read.children.as_slice() {
        [Node::Text(text)] if text.value != whole => Some((text.value.clone(), whole.len())),
        _ => None,
    }
}

/// Reads a line's letters out of the parser's nodes.
struct Reader<'a> {
    source: &'a str,
    leaf: Leaf,
    style: Style,
    mono: Option<&'a Mono>,
    /// How many blanks its first letters start with, which are of what holds it.
    skip: usize,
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

    /// How long what starts a line that goes on is, before its own letters, which are `left`.
    fn next_line(&self, at: usize, left: &str) -> usize {
        let rest = &self.source[at..];
        let before = rest.len() - rest.trim_start_matches(held).len();
        let own = left.chars().take_while(|c| *c == '>').count();
        if own == 0 || rest[before..].starts_with(['\\', '&']) {
            return before;
        }
        // Too far in to be the mark of a quote, it is a letter.
        let mut marks = rest[..before].rmatch_indices('>');
        marks.nth(own - 1).map_or(before, |(at, _)| at)
    }

    /// Letters the parser read from `at`: each beside what it was read from.
    fn text(&mut self, value: &str, at: Range<usize>) {
        let source = self.source;
        let skip = std::mem::take(&mut self.skip);
        let mut i = at.start + skip;
        let mut left = &value[skip..];
        while let Some(letter) = left.chars().next() {
            let rest = &source[i.min(at.end)..at.end];
            let Some(written) = rest.chars().next() else {
                // Read from nothing that is there: drawn, and written at the end.
                self.put(left, at.end..at.end, true);
                return;
            };
            let mut long = letter.len_utf8();
            if let Some((read, whole)) = (written == '&').then(|| entity(rest)).flatten()
                && left.starts_with(read.as_str())
            {
                self.put(&read, i..i + whole, true);
                long = read.len();
                i += whole;
            } else if matches!(letter, '\n' | '\r') && written.is_whitespace() {
                // A line that goes on: its end, and what starts the next (its indentation, the
                // mark of a quote), read as one blank.
                let ends = |text: &str| if text.starts_with("\r\n") { 2 } else { 1 };
                long = ends(left);
                let end = rest.find(['\n', '\r']);
                let end = end.map_or(rest.len(), |end| end + ends(&rest[end..]));
                let next = i + end + self.next_line(i + end, &left[long..]);
                self.put(" ", i..next, true);
                i = next;
            } else if written == '\\' && rest[1..].starts_with(letter) {
                self.put(&left[..long], i..i + 1 + long, true);
                i += 1 + long;
            } else {
                let same = written == letter;
                self.put(&left[..long], i..i + written.len_utf8(), !same);
                i += written.len_utf8();
            }
            left = &left[long..];
        }
    }

    /// Code in a line: after its fence, and the blank inside each when it has both.
    fn code(&mut self, value: &str, at: Range<usize>) {
        let start = self.leaf.text.len();
        let written = &self.source[at.clone()];
        let fence = written.bytes().take_while(|byte| *byte == b'`').count();
        let within = &written[fence..written.len().saturating_sub(fence).max(fence)];
        let blank = usize::from(within.len() == value.len() + 2);
        let inner = at.start + fence + blank..at.start + fence + blank + value.len();
        let same = within.len() >= blank + value.len()
            && within.is_char_boundary(blank)
            && within.is_char_boundary(blank + value.len())
            && within[blank..blank + value.len()].replace('\n', " ") == value;
        let inner = if same { inner } else { at.clone() };
        self.style.code = true;
        self.put(value, inner.clone(), !same);
        self.style.code = false;
        self.leaf.inlines.push(Inline {
            outer: at,
            inner,
            drawn: start..self.leaf.text.len(),
            goes_on: false,
        });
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
                    if let ([Node::Text(words)], Some(mono)) = (link.children.as_slice(), self.mono)
                        && mono(&words.value)
                    {
                        let before = self.style.clone();
                        (self.style.link, self.style.mono) = (Some(url), true);
                        self.put(&words.value, at, true);
                        self.style = before;
                        continue;
                    }
                    self.marked(node, false, |style| style.link = Some(url));
                }
                Node::InlineCode(code) => self.code(&code.value, at),
                Node::Image(image) => {
                    let said = match image.alt.is_empty() {
                        true => "image",
                        false => &image.alt,
                    };
                    self.put(said, at, true);
                }
                Node::Break(_) => {
                    let end = at.end + self.next_line(at.end, "");
                    self.put("\n", at.start..end, true);
                }
                // Written as it is: a tag, a note's mark.
                _ => {
                    let written = &self.source[at.clone()];
                    self.put(&written.replace('\n', " "), at, false);
                }
            }
        }
    }
}

struct Lines<'a> {
    source: &'a str,
    mono: Option<&'a Mono>,
    found: Vec<Line>,
    level: usize,
    quoted: bool,
}

impl Lines<'_> {
    fn leaf(&self, nodes: &[Node], start: usize) -> Leaf {
        let blank = |text: &str| text.len() - text.trim_start_matches([' ', '\t']).len();
        let skip = match nodes.first() {
            Some(Node::Text(text)) => blank(&text.value).min(blank(&self.source[start..])),
            _ => 0,
        };
        let start = start + skip;
        let mut reader = Reader {
            source: self.source,
            leaf: Leaf::empty(start),
            style: Style::default(),
            mono: self.mono,
            skip,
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
            let line = line.strip_suffix('\r').unwrap_or(line);
            if n > 0 {
                let end = self.source[i..at.end]
                    .find('\n')
                    .map_or(at.end, |end| i + end);
                let next = (end + 1).min(at.end);
                // Its end is of two letters where Windows wrote it.
                let end = if &self.source[i..end] == "\r" { i } else { end };
                let drawn = leaf.text.len()..leaf.text.len() + 1;
                leaf.text.push('\n');
                leaf.segs.push(Seg {
                    drawn,
                    source: end..next,
                    whole: next - end > 1,
                });
                i = next;
            }
            // What holds it, and its indentation when the block has one, is not of the code: it goes
            // with the end of the line before.
            let end = self.source[i..at.end]
                .find('\n')
                .map_or(at.end, |end| i + end);
            let there = self.source[i..end].trim_end_matches('\r');
            let holds = |before: &&str| before.chars().all(held);
            let own = there.strip_suffix(line).filter(holds);
            let own = own.map(|before| i + before.len());
            if let Some(start) = own {
                match leaf.segs.last_mut() {
                    Some(parts) if n > 0 => {
                        parts.source.end = start;
                        parts.whole = parts.source.len() > 1;
                    }
                    _ => leaf.source.start = start,
                }
            }
            if !line.is_empty() {
                let drawn = leaf.text.len()..leaf.text.len() + line.len();
                leaf.text.push_str(line);
                leaf.segs.push(match own {
                    Some(start) => Seg {
                        drawn,
                        source: start..start + line.len(),
                        whole: false,
                    },
                    None => Seg {
                        drawn,
                        source: i..i + there.len(),
                        whole: true,
                    },
                });
            }
            // The closing fence of a block with nothing in it is no line of it.
            i += if line.is_empty() && own.is_none() {
                0
            } else {
                there.len()
            };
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
        // A box with nothing after it yet reads as a word: it is a box all the same.
        let boxed = own.and_then(|own| own.position.as_ref()).and_then(|own| {
            let (start, end) = (own.start.offset, own.end.offset);
            let done = match self.source[start..end].trim_end() {
                "[ ]" => false,
                "[x]" | "[X]" => true,
                _ => return None,
            };
            let end = start + 3;
            let blank = usize::from(self.source[end..].starts_with(' '));
            Some((done, end + blank))
        });
        let checked = checked.or(boxed.map(|(done, _)| done));
        let leaf = match own {
            _ if boxed.is_some() => Leaf::empty(boxed.map_or(at.end, |(_, end)| end)),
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
                Leaf::empty(mark + usize::from(self.source[mark..].starts_with([' ', '\t'])))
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

/// A block at the top of the text: where it is written, and how many passages it is.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Top {
    source: Range<usize>,
    lines: usize,
}

/// A text as it is read, before a caret is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Read {
    tops: Vec<Top>,
    lines: Vec<Line>,
    /// Whether a part of it may read otherwise for what another says.
    refers: bool,
}

/// Whether a part of `source` may read otherwise for what another says: a link's address given
/// elsewhere, a note.
fn refers(source: &str) -> bool {
    source.contains("]:")
}

/// Of what a line starts with for what it is in: the mark of a quote, a blank.
fn held(c: char) -> bool {
    c == '>' || c == ' ' || c == '\t'
}

fn line_start(source: &str, at: usize) -> usize {
    source[..at].rfind('\n').map_or(0, |end| end + 1)
}

/// What a line of `line` starts with for what it is in: the marks of quotes, and the blanks under
/// the mark of an item.
fn container(source: &str, line: &Line) -> String {
    let start = line_start(source, line.source.start);
    let own = &source[line.source.clone()];
    // The parser may leave the tab it is after in it.
    let blank = match line.kind {
        PassageKind::Code => 0,
        _ => own.len() - own.trim_start_matches([' ', '\t']).len(),
    };
    let lead = source[start..line.source.start + blank].chars();
    lead.map(|c| if c == '>' || c == '\t' { c } else { ' ' })
        .collect()
}

/// How many letters `c` it starts with.
fn run(text: &str, c: char) -> usize {
    text.chars().take_while(|other| *other == c).count()
}

/// The fence that closes a block of code, when it has one.
fn closing(source: &str, line: &Line) -> Option<Range<usize>> {
    let written = &source[line.source.clone()];
    let mark = written.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let start = line_start(written, written.len());
    let last = written[start..].trim_start_matches(held);
    let (at, long) = (line.source.end - last.len(), run(last, mark));
    // One too far in is a line of the code.
    let apart = line.leaves.first()?.source.end <= line.source.start + start;
    let closes = start > 0 && apart && long >= run(written, mark);
    (closes && last[long..].trim().is_empty()).then(|| at..at + long)
}

/// How wide the start of a line is, its tabs included.
fn width(text: &str) -> usize {
    text.chars().fold(0, |at, c| match c {
        '\t' => at + 4 - at % 4,
        _ => at + 1,
    })
}

/// How far in what is under a passage is: past the mark of an item.
fn inside(source: &str, line: &Line) -> usize {
    let start = line_start(source, line.source.start);
    if line.kind != PassageKind::Item {
        return width(&container(source, line));
    }
    let own = &source[line.source.start..];
    let mark = own.trim_start_matches(|c: char| c.is_ascii_digit());
    let mark = own.len() - mark.len() + 1;
    let blank = own.get(mark..).unwrap_or_default();
    let blank = blank.len() - blank.trim_start_matches([' ', '\t']).len();
    let bare = width(&source[start..line.source.start + mark]);
    match width(&source[start..line.source.start + mark + blank]) {
        far if far > bare && far <= bare + 4 => far,
        _ => bare + 1,
    }
}

impl Read {
    fn of(source: &str, mono: Option<&Mono>) -> Read {
        let mut lines = Lines {
            source,
            mono,
            found: Vec::new(),
            level: 0,
            quoted: false,
        };
        let mut tops = Vec::new();
        // The parser panics on some lists: such a text is shown as it is written.
        let parse = || markdown::to_mdast(source, &markdown::ParseOptions::gfm()).ok();
        let root = std::panic::catch_unwind(parse).ok().flatten();
        if root.is_none() {
            let leaf = lines.raw(0..source.len());
            let line = lines.line(PassageKind::Raw, 0..source.len(), vec![leaf]);
            lines.found.push(line);
            tops.push(Top {
                source: 0..source.len(),
                lines: 1,
            });
        }
        if let Some(root) = root {
            for node in root.children().into_iter().flatten() {
                let before = lines.found.len();
                lines.blocks(std::slice::from_ref(node));
                tops.push(Top {
                    source: span(node),
                    lines: lines.found.len() - before,
                });
            }
        }
        Read {
            tops,
            lines: lines.found,
            refers: refers(source),
        }
    }

    fn shift(&mut self, by: isize) {
        for top in &mut self.tops {
            shift(&mut top.source, by);
        }
        for line in &mut self.lines {
            shift(&mut line.source, by);
            for leaf in &mut line.leaves {
                leaf.shift(by);
            }
        }
    }

    /// The text once its bytes `at` became others, `by` longer: the blocks beside them are read
    /// again with them, and all of it when those no longer read as they did.
    fn changed(self, source: &str, at: Range<usize>, by: isize, mono: Option<&Mono>) -> Read {
        let tops = &self.tops;
        if tops.len() < 8 || self.refers || refers(source) {
            return Read::of(source, mono);
        }
        let first = tops.partition_point(|top| top.source.end < at.start);
        let first = first.saturating_sub(2);
        let last = tops.partition_point(|top| top.source.start <= at.end);
        let last = (last + 2).min(tops.len());
        let end = tops[last - 1].source.end.saturating_add_signed(by);
        // The old text is gone; before the change it is the new one.
        let start = match first {
            0 => 0,
            first => line_start(source, tops[first].source.start),
        };
        let stop = match last == tops.len() {
            true => source.len(),
            false => source[end..]
                .find('\n')
                .map_or(source.len(), |to| end + to + 1),
        };
        let mut part = Read::of(&source[start..stop], mono);
        part.shift(start as isize);
        let counts = |tops: &[Top]| tops.iter().map(|top| top.lines).sum::<usize>();
        let (before, held) = (counts(&tops[..first]), counts(&tops[first..last]));
        let same = |new: Option<&Top>, old: &Top, new_lines: &[Line], old_lines: &[Line]| {
            new.is_some_and(|new| new.source.len() == old.source.len() && new.lines == old.lines)
                && new_lines.len() == old_lines.len()
                && new_lines
                    .iter()
                    .zip(old_lines)
                    .all(|(a, b)| a.looks_like(b))
        };
        let old = &self.lines[before..before + held];
        if first > 0 {
            let count = tops[first].lines;
            let new = &part.lines[..count.min(part.lines.len())];
            if !same(part.tops.first(), &tops[first], new, &old[..count]) {
                return Read::of(source, mono);
            }
        }
        if last < tops.len() {
            let top = &tops[last - 1];
            let from = part.lines.len().saturating_sub(top.lines);
            let ends = part.tops.last().map(|new| new.source.end) == Some(end);
            let after = &old[held - top.lines..];
            if !ends || !same(part.tops.last(), top, &part.lines[from..], after) {
                return Read::of(source, mono);
            }
        }
        let mut rest = Read {
            tops: self.tops[last..].to_vec(),
            lines: self.lines[before + held..].to_vec(),
            refers: false,
        };
        rest.shift(by);
        let Read {
            mut tops,
            mut lines,
            refers,
        } = self;
        tops.truncate(first);
        lines.truncate(before);
        tops.extend(part.tops.into_iter().chain(rest.tops));
        lines.extend(part.lines.into_iter().chain(rest.lines));
        Read {
            tops,
            lines,
            refers,
        }
    }
}

/// A place among the letters drawn: the passage, its leaf, the byte of its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Spot {
    pub line: usize,
    pub leaf: usize,
    pub at: usize,
}

/// The text being written: its Markdown, the caret and the other end of what is selected.
#[derive(Clone)]
pub(super) struct Text {
    pub source: String,
    pub caret: usize,
    pub anchor: usize,
    /// All of it is selected, what is drawn by no letter included.
    pub whole: bool,
    /// What the user last made by Enter or by emptying a passage, as long as nothing else changed:
    /// how it is undone to the byte.
    made: Option<Made>,
    editable: bool,
    mono: Option<Mono>,
    read: Read,
    /// The passages as they are drawn: as they are read, with the blanks typed before the caret,
    /// which Markdown drops, and the empty line it stands on.
    pub lines: Vec<Line>,
    /// The one of `lines` that is that empty line.
    pub empty: Option<usize>,
    /// How long what was typed last is, as it is written: it ends at the caret.
    pub landed: usize,
    /// What was taken out last, to be put back to the byte.
    taken: Option<Rc<Taken>>,
    #[cfg(test)]
    mended: Option<Mend>,
    /// The passages as they were drawn before an act, kept by the first drawing after it.
    was: Option<Was>,
    watched: bool,
}

/// What is selected as it is taken out: the text before and after it, with its caret.
struct Taken {
    copied: Copied,
    before: (String, usize),
    after: (String, usize),
}

/// Passages drawn, and the one that is the empty line.
#[derive(Clone, Debug, Default)]
struct Was {
    lines: Vec<Line>,
    empty: Option<usize>,
}

/// What an act does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Takes,
    Puts,
    Enters,
}

/// Which passages keep the level they are at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Levels {
    All,
    /// All but those under what is edited, which may be under something else.
    NotUnder,
    /// Those before it alone.
    Before,
}

/// An act on some passages, and the text before it: every other passage reads as it did.
struct Seen {
    before: Before,
    was: Was,
    edited: RangeInclusive<usize>,
    levels: Levels,
    act: Act,
}

impl Seen {
    fn real(&self, lines: Range<usize>) -> Vec<&Line> {
        let there = self.was.lines.iter().enumerate();
        there
            .filter(|(at, _)| lines.contains(at) && Some(*at) != self.was.empty)
            .map(|(_, line)| line)
            .collect()
    }

    fn first(&self) -> Vec<&Line> {
        self.real(0..*self.edited.start())
    }

    fn own(&self) -> Vec<&Line> {
        self.real(*self.edited.start()..self.edited.end() + 1)
    }

    fn last(&self) -> Vec<&Line> {
        self.real(self.edited.end() + 1..self.was.lines.len())
    }

    fn highest(&self) -> usize {
        let levels = self.own().into_iter().map(|line| line.level);
        levels.min().unwrap_or(usize::MAX)
    }

    /// The byte of `text` that the byte `at` of the text before is, when it is after the act.
    fn now(&self, at: usize, text: &Text) -> Option<usize> {
        (at + text.source.len()).checked_sub(self.before.source.len())
    }
}

/// How an act that made another passage read otherwise is put right, the first that does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mend {
    /// The block of code it opens is closed.
    Closed,
    /// The fences around the code get longer.
    Longer,
    /// A row has a bar at both its ends.
    Bars,
    /// A blank line parts it from the passages beside it.
    Apart,
    /// What was under it is less far in.
    Out,
    OutApart,
    /// What comes under an item that has words again is as far in as they are.
    In,
    /// It is in what holds the passage after it, or the one before.
    WithNext,
    WithLast,
    UnderLast,
    /// What is typed is letters, no mark.
    Letters,
    LastLetter,
    NextLetter,
}

const MENDS: [Mend; 13] = [
    Mend::Closed,
    Mend::Longer,
    Mend::Bars,
    Mend::Apart,
    Mend::Out,
    Mend::OutApart,
    Mend::In,
    Mend::WithNext,
    Mend::WithLast,
    Mend::UnderLast,
    Mend::Letters,
    Mend::LastLetter,
    Mend::NextLetter,
];

/// What a step made of the source, and what was there before it. What is typed since is in `typed`;
/// once that is empty again, the step can be taken back whole.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Made {
    /// All that it made, what is typed since included.
    range: Range<usize>,
    typed: Range<usize>,
    without: String,
    /// Where the caret was.
    from: usize,
    kind: Step,
    /// What was made before it, which holds again once it is taken back; and how many there are.
    under: Option<Box<Made>>,
    depth: usize,
}

/// The text as it is before a step.
#[derive(Clone)]
struct Before {
    source: String,
    caret: usize,
    made: Option<Made>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// A line for the caret alone: left with nothing on it, it goes.
    Line,
    /// As one, but what made it is the user's own: left, it stays as it is.
    Ended,
    /// A passage parted in two: it stays.
    Parted,
    /// An item that lost its mark, still under another.
    Unmarked,
    /// Blanks before what is typed: they go with it.
    Lead,
    /// What was typed made passages of others: taken out, they are what they were.
    Typed,
}

/// The most steps that can be taken back that way.
const MADE: usize = 64;

/// What a moment of the text was, to go back to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Moment {
    source: String,
    caret: usize,
    anchor: usize,
    made: Option<Made>,
}

/// What is copied: the words, the Markdown they are written in, and the mark of the passage it
/// starts, when all of it is taken.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Copied {
    pub words: String,
    pub markdown: Option<String>,
    pub mark: String,
}

type Edits = (Vec<Range<usize>>, Vec<(usize, String)>);

impl Text {
    pub fn new(source: impl Into<String>, mono: Option<Mono>) -> Text {
        let source = source.into();
        let mut text = Text {
            read: Read::of(&source, mono.as_ref()),
            source,
            caret: 0,
            anchor: 0,
            whole: false,
            made: None,
            editable: true,
            mono,
            lines: Vec::new(),
            empty: None,
            landed: 0,
            taken: None,
            #[cfg(test)]
            mended: None,
            was: None,
            watched: false,
        };
        let leaf = text.read.lines.iter().flat_map(|line| &line.leaves).next();
        text.caret = leaf.map_or(text.source.len(), |leaf| leaf.source.start);
        text.anchor = text.caret;
        text.draw();
        text
    }

    pub fn set_editable(&mut self, editable: bool) {
        self.editable = editable;
        self.leave();
        self.draw();
    }

    pub fn set_mono(&mut self, mono: Mono) {
        self.mono = Some(mono);
        self.read = Read::of(&self.source, self.mono.as_ref());
        self.draw();
    }

    pub fn moment(&self) -> Moment {
        Moment {
            source: self.source.clone(),
            caret: self.caret,
            anchor: self.anchor,
            made: self.made.clone(),
        }
    }

    pub fn go_back(&mut self, to: Moment) {
        (self.caret, self.anchor, self.made) = (to.caret, to.anchor, to.made);
        self.source = to.source;
        self.whole = false;
        self.read = Read::of(&self.source, self.mono.as_ref());
        self.draw();
    }

    /// The empty line made for the caret, when it is on one.
    fn line_made(&self) -> Option<&Made> {
        let line = |made: &&Made| matches!(made.kind, Step::Line | Step::Ended);
        let made = self.made.as_ref().filter(line);
        made.filter(|made| made.typed.is_empty())
    }

    /// That line, when it goes with the caret.
    fn passing(&self) -> Option<&Made> {
        self.line_made().filter(|made| made.kind == Step::Line)
    }

    /// The Markdown without the empty line made for the caret, which is nothing yet.
    pub fn settled(&self) -> String {
        match self.passing() {
            Some(made) => {
                let before = &self.source[..made.range.start];
                let after = &self.source[made.range.end..];
                format!("{before}{}{after}", made.without)
            }
            None => self.source.clone(),
        }
    }

    /// The passages as they are read, without that line, where [`settled`](Self::settled) has
    /// them.
    pub fn passages(&self) -> impl Iterator<Item = (&Line, Range<usize>)> {
        let made = self.passing();
        let by = made.map_or(0, |made| {
            made.without.len() as isize - made.range.len() as isize
        });
        self.read.lines.iter().map(move |line| {
            let mut source = line.source.clone();
            if made.is_some_and(|made| made.range.end <= source.start) {
                shift(&mut source, by);
            }
            (line, source)
        })
    }

    /// The passages as the caret sees them.
    fn draw(&mut self) {
        let lines = std::mem::replace(&mut self.lines, self.read.lines.clone());
        if std::mem::take(&mut self.watched) {
            let empty = self.empty;
            self.was = Some(Was { lines, empty });
        }
        self.empty = None;
        if !self.editable {
            return;
        }
        let caret = self.caret;
        for leaf in self.lines.iter_mut().flat_map(|line| &mut line.leaves) {
            let typed = leaf.source.end..caret.max(leaf.source.end);
            let blank = |c: char| c == ' ' || c == '\t';
            if !typed.is_empty() && self.source[typed.clone()].chars().all(blank) {
                if leaf.text.is_empty() {
                    // Before the first word, they are of the mark.
                    leaf.source = caret..caret;
                    continue;
                }
                let start = leaf.text.len();
                leaf.text.push_str(&self.source[typed.clone()]);
                leaf.segs.push(Seg {
                    drawn: start..leaf.text.len(),
                    source: typed.clone(),
                    whole: false,
                });
                leaf.source.end = caret;
            }
        }
        let none = !self.lines.iter().any(|line| !line.leaves.is_empty());
        if self.line_made().is_some() || none {
            if self.line_made().is_none() {
                // After what has no letter (a rule): what is typed goes there.
                (self.caret, self.anchor) = (self.source.len(), self.source.len());
            }
            let at = self.caret;
            let before = |line: &Line| line.source.start <= at;
            let place = self.lines.iter().take_while(|line| before(line)).count();
            let start = line_start(&self.source, at);
            let lead = &self.source[start..at];
            self.lines.insert(
                place,
                Line {
                    kind: PassageKind::Paragraph,
                    level: 0,
                    quoted: lead.trim_start().starts_with('>'),
                    number: None,
                    checked: None,
                    language: None,
                    right: Vec::new(),
                    source: at..at,
                    leaves: vec![Leaf::empty(at)],
                },
            );
            self.empty = Some(place);
        }
    }

    /// Whether the caret is in a passage, at its end included.
    fn is_in_one(&self) -> bool {
        let leaves = self.read.lines.iter().flat_map(|line| &line.leaves);
        let mut near = leaves.filter(|leaf| leaf.source.start <= self.caret);
        near.any(|leaf| self.caret <= leaf.source.end)
    }

    /// The empty line made for the caret goes: nothing was written on it.
    fn leave(&mut self) {
        while self.line_made().is_some() {
            let Some(mut made) = self.made.take() else {
                return;
            };
            if made.kind == Step::Ended {
                return;
            }
            let by = made.without.len() as isize - made.range.len() as isize;
            for at in [&mut self.caret, &mut self.anchor] {
                if *at >= made.range.end {
                    *at = at.saturating_add_signed(by);
                } else if *at > made.range.start {
                    *at = made.from;
                }
            }
            self.take_back(&made);
            self.made = made.under.take().map(|made| *made);
        }
    }

    /// Puts back what was there before `made`, which is no longer among those of the text.
    fn take_back(&mut self, made: &Made) {
        if made.range.is_empty() && made.without.is_empty() {
            return;
        }
        let by = made.without.len() as isize - made.range.len() as isize;
        self.source.replace_range(made.range.clone(), &made.without);
        self.became(made.range.clone(), by);
    }

    /// Reads the text again once its bytes `at` became others, `by` longer.
    fn became(&mut self, at: Range<usize>, by: isize) {
        if let Some(made) = &mut self.made {
            let within = made.typed.start <= at.start && at.end <= made.typed.end;
            made.typed.end = made.typed.end.saturating_add_signed(by);
            made.range.end = made.range.end.saturating_add_signed(by);
            if !within {
                self.made = None;
            }
        }
        let read = std::mem::take(&mut self.read);
        self.read = read.changed(&self.source, at, by, self.mono.as_ref());
    }

    /// Takes the last step back when nothing is typed since: whether it was.
    fn step_back(&mut self) -> bool {
        let here = self.made.as_ref().is_some_and(|made| {
            made.typed.is_empty()
                && self.spot(made.typed.start) == self.spot(self.caret)
                && self.anchor == self.caret
                && !(made.range.is_empty() && made.without.is_empty())
        });
        if !here {
            return false;
        }
        if let Some(mut made) = self.made.take() {
            (self.caret, self.anchor) = (made.from, made.from);
            self.take_back(&made);
            self.made = made.under.take().map(|made| *made);
            self.emptied();
            self.draw();
        }
        true
    }

    fn before_it(&self) -> Before {
        Before {
            source: self.source.clone(),
            caret: self.caret,
            made: self.made.clone(),
        }
    }

    /// Notes what a step made of the text as it was `before`.
    fn note(&mut self, before: Before, kind: Step) {
        let was = before.source.as_str();
        let (old, new) = (was.as_bytes(), self.source.as_bytes());
        let same = |(a, b): &(&u8, &u8)| a == b;
        let mut start = old.iter().zip(&new[..self.caret]).take_while(same).count();
        while !was.is_char_boundary(start) || !self.source.is_char_boundary(start) {
            start -= 1;
        }
        let ends = old[start..].iter().rev();
        let mut end = ends
            .zip(new[self.caret..].iter().rev())
            .take_while(same)
            .count();
        while !was.is_char_boundary(was.len() - end)
            || !self.source.is_char_boundary(self.source.len() - end)
        {
            end -= 1;
        }
        let without = was[start..was.len() - end].to_owned();
        let under = before.made.filter(|made| made.depth < MADE);
        self.made = Some(Made {
            range: start..self.source.len() - end,
            typed: self.caret..self.caret,
            without,
            from: before.caret,
            kind,
            depth: under.as_ref().map_or(0, |made| made.depth + 1),
            under: under.map(Box::new),
        });
        if kind != Step::Lead {
            self.emptied();
        }
        self.draw();
    }

    /// Acts on the passages `edited`: every other one reads as it did after it, or the act is
    /// mended until they do. When nothing helps, nothing is done.
    fn keeping(
        &mut self,
        edited: RangeInclusive<usize>,
        levels: Levels,
        act: Act,
        does: impl FnOnce(&mut Text),
    ) {
        let (before, anchor) = (self.before_it(), self.anchor);
        #[cfg(test)]
        {
            self.mended = None;
        }
        self.watched = true;
        does(self);
        let was = self.was.take();
        if std::mem::take(&mut self.watched) || self.source == before.source {
            return;
        }
        let seen = Seen {
            before,
            was: was.unwrap_or_default(),
            edited,
            levels,
            act,
        };
        if self.holds(&seen) {
            if seen.act == Act::Puts && self.is_other(&seen) {
                self.note(seen.before, Step::Typed);
            }
            return;
        }
        for mend in MENDS {
            let mut text = self.clone();
            if text.mend(mend, &seen) && text.holds(&seen) {
                *self = text;
                #[cfg(test)]
                {
                    self.mended = Some(mend);
                }
                return;
            }
        }
        let Before {
            source,
            caret,
            made,
        } = seen.before;
        (self.source, self.caret, self.anchor, self.made) = (source, caret, anchor, made);
        (self.whole, self.landed) = (false, 0);
        self.reread();
    }

    fn reread(&mut self) {
        self.read = Read::of(&self.source, self.mono.as_ref());
        self.draw();
    }

    /// The passages that are, without the empty line made for the caret.
    fn real(&self) -> Vec<&Line> {
        let lines = self.lines.iter().enumerate();
        lines
            .filter(|(at, _)| Some(*at) != self.empty)
            .map(|(_, line)| line)
            .collect()
    }

    fn holds(&self, seen: &Seen) -> bool {
        self.strays(seen) == (false, None) && self.own_holds(seen)
    }

    /// Whether what was typed made other passages of those it is in, and was not noted yet.
    fn is_other(&self, seen: &Seen) -> bool {
        let noted = self.made.as_ref();
        let noted = noted.is_some_and(|made| made.typed == (self.caret..self.caret));
        let (own, now, first) = (seen.own(), self.real(), seen.first().len());
        let new = &now[first..now.len() - seen.last().len()];
        let same = |(old, new): (&&Line, &&Line)| old.kind == new.kind;
        !noted && (own.len() != new.len() || !own.iter().zip(new).all(same))
    }

    /// Whether a passage before what was edited reads otherwise, and the last after it that does.
    fn strays(&self, seen: &Seen) -> (bool, Option<usize>) {
        let (first, last, now) = (seen.first(), seen.last(), self.real());
        let room = now.len() >= first.len() + last.len();
        // What a definition says is said by the links of the others.
        let defines = |line: &&Line, source: &str| {
            line.kind == PassageKind::Raw && refers(&source[line.source.clone()])
        };
        let new = match room {
            true => &now[first.len()..now.len() - last.len()],
            false => &[],
        };
        // What an item holds is in it or not as it has words of its own or none.
        let bare = |line: Option<&&Line>| {
            line.is_some_and(|line| {
                let none = |leaf: &Leaf| leaf.text.trim().is_empty();
                line.kind == PassageKind::Item && line.leaves.iter().all(none)
            })
        };
        let free = bare(seen.own().first()) || bare(new.first());
        let words = !(seen.own().iter()).any(|line| defines(line, &seen.before.source))
            && !new.iter().any(|line| defines(line, &self.source));
        let before = (first.iter().zip(&now)).all(|(old, new)| old.reads_as(new, true, words));
        let ends = now.iter().skip(now.len().saturating_sub(last.len()));
        let highest = seen.highest();
        let under = |(old, new): &(&&Line, &&Line)| match seen.levels {
            Levels::All => free,
            Levels::NotUnder => free || old.level.max(new.level) > highest,
            Levels::Before => true,
        };
        let under = last.iter().zip(ends).take_while(under).count();
        let mut pairs = (last.iter().enumerate().rev()).zip(now.iter().rev());
        let after = pairs.find(|((n, old), new)| !old.reads_as(new, *n >= under, words));
        let after = after.map(|((n, _), _)| n);
        match room {
            false if before && after.is_none() => (true, (!last.is_empty()).then_some(0)),
            _ => (!before, after),
        }
    }

    /// Whether what was edited is still one: a block of code between its fences, a row with its
    /// cells.
    fn own_holds(&self, seen: &Seen) -> bool {
        let (own, now) = (seen.own(), self.real());
        let (first, last) = (seen.first().len(), seen.last().len());
        if now.len() < first + last {
            return false;
        }
        let new = &now[first..now.len() - last];
        let source = &seen.before.source;
        if let [old] = own.as_slice()
            && old.fenced(source)
        {
            let end = seen.now(old.source.end, self);
            let open = closing(source, old).is_none();
            return matches!(new, [new] if new.kind == old.kind
                && (open && closing(&self.source, new).is_none() || Some(new.source.end) == end));
        }
        let raw = |line: &&Line| matches!(line.kind, PassageKind::Raw | PassageKind::Code);
        if seen.act == Act::Enters
            && !own.iter().any(raw)
            && !(self.is_in_one() || self.line_made().is_some())
        {
            // What it is before now starts with a mark.
            return false;
        }
        let row = |line: &Line| matches!(line.kind, PassageKind::Row { .. });
        if !own.is_empty() && own.iter().all(|line| row(line)) {
            let same =
                |(old, new): (&&Line, &&Line)| row(new) && old.leaves.len() <= new.leaves.len();
            return own.len() == new.len() && own.iter().zip(new).all(same);
        }
        true
    }

    /// Puts words at a place, the caret after them when it is past it, or there with `push`.
    fn add(&mut self, at: usize, words: &str, push: bool) {
        self.source.insert_str(at, words);
        if self.caret > at || push && self.caret == at {
            self.caret += words.len();
        }
    }

    /// Mends an act one way; whether that way is one for it.
    fn mend(&mut self, mend: Mend, seen: &Seen) -> bool {
        let mut step = self.made.as_ref().map(|made| made.kind);
        let done = match mend {
            Mend::Closed => seen.act == Act::Puts && self.close(),
            Mend::Longer => self.lengthen(seen),
            Mend::Bars => self.bars(seen),
            Mend::Apart => self.part(seen),
            Mend::Out => self.bring_out(seen),
            Mend::OutApart => {
                self.bring_out(seen) && {
                    self.reread();
                    self.part(seen)
                }
            }
            Mend::In => seen.act == Act::Puts && self.bring_in(seen),
            Mend::WithNext | Mend::WithLast | Mend::UnderLast if seen.act != Act::Takes => {
                let (first, last) = (seen.first(), seen.last());
                let beside = match mend {
                    Mend::WithNext => last.first(),
                    _ => first.last(),
                };
                let item = (seen.own().first()).is_some_and(|line| line.kind == PassageKind::Item)
                    && seen.act == Act::Enters;
                if item {
                    step = Some(Step::Line);
                }
                beside.is_some_and(|line| {
                    let source = &seen.before.source;
                    let mut lead = container(source, line);
                    if mend == Mend::UnderLast {
                        let more = inside(source, line).saturating_sub(width(&lead));
                        lead.push_str(&" ".repeat(more));
                    }
                    self.hold_as(&lead, item)
                }) && {
                    self.reread();
                    self.strays(seen) == (false, None) || self.part(seen)
                }
            }
            Mend::Letters | Mend::LastLetter | Mend::NextLetter => {
                let written =
                    |line: &&Line| matches!(line.kind, PassageKind::Code | PassageKind::Raw);
                let own = seen.own();
                // Never a mark that was there.
                let leaf = own.first().and_then(|line| line.leaves.first());
                let least = leaf.map_or(0, |leaf| leaf.source.start);
                !own.iter().any(written) && self.as_letters(mend, seen.act, least)
            }
            _ => false,
        };
        if !done {
            return false;
        }
        (self.anchor, self.whole) = (self.caret, false);
        self.made = None;
        self.read = Read::of(&self.source, self.mono.as_ref());
        let step = match (seen.act, step) {
            (Act::Enters, Some(step)) if step != Step::Lead => step,
            (Act::Enters, _) => Step::Parted,
            _ => Step::Typed,
        };
        match seen.act {
            Act::Takes => {
                self.emptied();
                self.draw();
            }
            _ => self.note(seen.before.clone(), step),
        }
        true
    }

    /// Closes the block of code that the line of the caret opens.
    fn close(&mut self) -> bool {
        let opens = |line: &&Line| line.source.start <= self.caret && line.fenced(&self.source);
        let Some(line) = self.lines.iter().rev().find(opens) else {
            return false;
        };
        let written = &self.source[line.source.start..];
        let mark = written.chars().next().unwrap_or('`');
        let fence = mark.to_string().repeat(run(written, mark));
        let words = format!("\n{}{fence}", container(&self.source, line));
        let rest = &self.source[self.caret..];
        let end = self.caret + rest.find(['\r', '\n']).unwrap_or(rest.len());
        self.add(end, &words, false);
        true
    }

    /// Makes the fences of the code that was edited longer than any in it.
    fn lengthen(&mut self, seen: &Seen) -> bool {
        let (own, source) = (seen.own(), &seen.before.source);
        let [line] = own.as_slice() else {
            return false;
        };
        if !line.fenced(source) {
            return false;
        }
        let close = closing(source, line);
        let open = line.source.start;
        let end = close.as_ref().map_or(line.source.end, |close| close.start);
        let Some(end) = seen.now(end, self) else {
            return false;
        };
        let Some(written) = self.source.get(open..end) else {
            return false;
        };
        let mark = written.chars().next().unwrap_or('`');
        let own = run(written, mark);
        let code = written.split_once('\n').map_or("", |(_, code)| code);
        let longest = code.lines().map(|line| line.matches(mark).count()).max();
        let has = close.map_or(0, |close| close.len());
        let long = own.max(longest.unwrap_or(0) + 1).max(has);
        let more = |has: usize| mark.to_string().repeat(long - has);
        if has > 0 {
            self.add(end, &more(has), false);
        }
        self.add(open, &more(own), true);
        long > own || has > 0 && long > has
    }

    /// Puts a bar at the ends of the rows that were edited, where they have none.
    fn bars(&mut self, seen: &Seen) -> bool {
        let (own, source) = (seen.own(), &seen.before.source);
        let row = |line: &&Line| matches!(line.kind, PassageKind::Row { .. });
        let Some(first) = own.first().filter(|_| own.iter().all(row)) else {
            return false;
        };
        let mut start = line_start(source, first.source.start);
        let mut puts = Vec::new();
        for line in &own {
            let Some(rest) = self.source.get(start..) else {
                return false;
            };
            let end = start + rest.find('\n').unwrap_or(rest.len());
            let words = source[line.source.clone()].trim();
            let lead = line.source.start - line_start(source, line.source.start);
            let at = start + lead.min(rest.len() - rest.trim_start_matches(held).len());
            if !words.starts_with('|') {
                puts.push((at, "| ", true));
            }
            if !words.ends_with('|') || words.ends_with("\\|") {
                let there = self.source[at..end].trim_end().len();
                puts.push((at + there, " |", false));
            }
            start = end + 1;
            if line.kind == (PassageKind::Row { head: true }) {
                // Past the line under the head.
                let rest = self.source.get(start..).unwrap_or_default();
                start += rest.find('\n').map_or(rest.len(), |end| end + 1);
            }
        }
        for (at, bar, push) in puts.iter().rev() {
            self.add(*at, bar, *push);
        }
        !puts.is_empty()
    }

    /// Puts a blank line between what was edited and the passages that read otherwise.
    fn part(&mut self, seen: &Seen) -> bool {
        let (before, after) = self.strays(seen);
        let source = &seen.before.source;
        let blank = |line: &Line| format!("{}\n", container(source, line).trim_end());
        let start = |line: &Line| line_start(source, line.source.start);
        let own = &seen.was.lines[*seen.edited.start()];
        let mut parted = false;
        if let Some(next) = after.and_then(|after| seen.last().get(after).copied()) {
            let at = seen.now(start(next), self).filter(|at| *at > start(own));
            if let Some(at) = at.filter(|at| self.source.is_char_boundary(*at)) {
                self.add(at, &blank(next), false);
                parted = true;
            }
        }
        if before && self.source.len() >= start(own) {
            self.add(start(own), &blank(own), true);
            parted = true;
        }
        parted
    }

    /// What was under an item that is one no longer is as far in what holds it now as it was in
    /// the item.
    fn bring_out(&mut self, seen: &Seen) -> bool {
        let source = &seen.before.source;
        let (own, last) = (seen.own(), seen.last());
        let (Some(first), Some(item)) = (own.first(), own.last()) else {
            return false;
        };
        // An item left with no word holds nothing after a blank line.
        let start = line_start(source, first.source.start);
        let leaf = first.leaves.first();
        let mark = leaf.map_or("", |leaf| source[start..leaf.source.start].trim_end());
        let line = self.source[start..].split(['\r', '\n']).next();
        let left = first.kind == PassageKind::Item
            && seen.act == Act::Takes
            && line.is_some_and(|line| line.trim_end() == mark);
        if seen.levels == Levels::All && !left {
            return false;
        }
        let under = last.iter().take_while(|line| line.level > seen.highest());
        let Some(end) = under.map(|line| line.source.end).max() else {
            return false;
        };
        let to = match own.len() {
            _ if left => width(&container(source, first)),
            1 => width(&self.source[line_start(&self.source, self.caret)..self.caret]),
            _ => inside(source, first),
        };
        let by = inside(source, item).saturating_sub(to);
        let from = item
            .leaves
            .last()
            .map_or(item.source.end, |leaf| leaf.source.end);
        let from = source[from..].find('\n').map(|end| from + end + 1);
        let from = from.filter(|from| by > 0 && *from < end);
        let (Some(start), Some(stop)) = (
            from.and_then(|from| seen.now(from, self)),
            seen.now(end, self),
        ) else {
            return false;
        };
        let Some(written) = self.source.get(start..stop) else {
            return false;
        };
        let quotes = container(source, item).matches('>').count();
        let mut made = String::new();
        for line in written.split_inclusive('\n') {
            // Past the marks of the quotes it is in, and the blank after each.
            let mut at = 0;
            for _ in 0..quotes {
                let mark = line[at..].trim_start_matches(' ');
                if let Some(rest) = mark.strip_prefix('>') {
                    at = line.len() - rest.strip_prefix(' ').unwrap_or(rest).len();
                }
            }
            made.push_str(&line[..at]);
            let (mut taken, mut far) = (0, width(&line[..at]));
            for c in line[at..].chars().take_while(|c| matches!(c, ' ' | '\t')) {
                if taken >= by {
                    break;
                }
                let wide = if c == '\t' { 4 - far % 4 } else { 1 };
                (taken, far, at) = (taken + wide, far + wide, at + 1);
            }
            made.push_str(&" ".repeat(taken.saturating_sub(by)));
            made.push_str(&line[at..]);
        }
        if self.caret > start {
            return false;
        }
        self.source.replace_range(start..stop, &made);
        true
    }

    fn bring_in(&mut self, seen: &Seen) -> bool {
        let source = &seen.before.source;
        let (own, last, (_, after)) = (seen.own(), seen.last(), self.strays(seen));
        let (Some(item), Some(after)) = (own.first(), after) else {
            return false;
        };
        let start = seen.now(line_start(source, last[0].source.start), self);
        let end = seen.now(last[after].source.end, self);
        let (Some(start), Some(end)) = (start, end) else {
            return false;
        };
        let Some(written) = self.source.get(start..end) else {
            return false;
        };
        if item.kind != PassageKind::Item || item.quoted || start <= self.caret {
            return false;
        }
        let more = " ".repeat(inside(source, item));
        let mut made = String::new();
        for line in written.split_inclusive('\n') {
            if !line.trim().is_empty() {
                made.push_str(&more);
            }
            made.push_str(line);
        }
        self.source.replace_range(start..end, &made);
        true
    }

    /// The line of the caret starts with `lead`; with `item`, a passage of its own in place of an
    /// item.
    fn hold_as(&mut self, lead: &str, item: bool) -> bool {
        let start = line_start(&self.source, self.caret);
        let there = &self.source[start..self.caret];
        let rest = &self.source[self.caret..];
        if item {
            if !(rest.is_empty() || rest.starts_with(['\r', '\n'])) {
                return false;
            }
            let words = format!("{}\n{lead}", lead.trim_end());
            self.source.replace_range(start..self.caret, &words);
            self.caret = start + words.len();
            return true;
        }
        let own = there.len() - there.trim_start_matches(held).len();
        if &there[..own] == lead || self.landed + own < there.len() {
            return false;
        }
        self.source.replace_range(start..start + own, lead);
        self.caret = self.caret - own + lead.len();
        true
    }

    /// Writes what would be a mark as letters: all that was typed, the last sign before the caret,
    /// or the one after it.
    fn as_letters(&mut self, mend: Mend, act: Act, least: usize) -> bool {
        let caret = self.caret;
        match mend {
            Mend::Letters => {
                let start = caret.saturating_sub(self.landed);
                let Some(typed) = self.source.get(start..caret) else {
                    return false;
                };
                if act != Act::Puts || typed.chars().count() < 2 {
                    return false;
                }
                let mut words = String::new();
                for c in typed.chars() {
                    words.extend(c.is_ascii_punctuation().then_some('\\'));
                    words.push(c);
                }
                self.source.replace_range(start..caret, &words);
                (self.caret, self.landed) = (start + words.len(), words.len());
            }
            Mend::LastLetter => {
                let start = line_start(&self.source, caret);
                let sign = |c: char| c.is_ascii_punctuation();
                let Some(at) = self.source[start..caret].rfind(sign) else {
                    return false;
                };
                if start + at < least {
                    return false;
                }
                self.add(start + at, "\\", true);
                self.landed += usize::from(self.landed > 0 && caret - self.landed <= start + at);
            }
            _ => {
                // Past the number of an item.
                let rest = &self.source[caret..];
                let sign = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                if !sign.starts_with(|c: char| c.is_ascii_punctuation()) {
                    return false;
                }
                self.add(self.source.len() - sign.len(), "\\", false);
            }
        }
        true
    }

    /// Where the byte `at` of the source is drawn: in the passage before it when it is in none.
    pub fn spot(&self, at: usize) -> Spot {
        let mut near = None;
        // Those before it, but the last, are passed over by where they start.
        let past = self.lines.partition_point(|line| line.source.end < at);
        let from = self.lines[..past]
            .iter()
            .rposition(|line| !line.leaves.is_empty());
        let from = from.unwrap_or(0);
        for (line, held) in self.lines.iter().enumerate().skip(from) {
            for (n, leaf) in held.leaves.iter().enumerate() {
                // Before its first letter, in its mark or its fence, is in it.
                let past = n > 0 || at < held.source.start;
                if at < leaf.source.start && past && near.is_some() {
                    return near.unwrap_or_default();
                }
                let found = Spot {
                    line,
                    leaf: n,
                    at: leaf.drawn(at),
                };
                if at <= leaf.source.end {
                    return found;
                }
                near = Some(found);
            }
        }
        near.unwrap_or_default()
    }

    pub fn leaf(&self, spot: Spot) -> Option<&Leaf> {
        self.lines.get(spot.line)?.leaves.get(spot.leaf)
    }

    /// Where the letter at `spot` is written.
    pub fn written(&self, spot: Spot) -> usize {
        self.leaf(spot)
            .map_or(self.caret, |leaf| leaf.written(leaf.nearest(spot.at)))
    }

    /// Selects from one place to another, the caret at the second; whether the empty line made
    /// for it went.
    pub fn select(&mut self, anchor: usize, caret: usize) -> bool {
        self.whole = false;
        (self.anchor, self.caret) = (anchor, caret);
        let line = self.line_made().map(|made| made.typed.start);
        let stays = line.is_none_or(|line| (anchor, caret) == (line, line));
        if !stays {
            self.leave();
        }
        self.draw();
        !stays
    }

    pub fn select_all(&mut self) {
        self.leave();
        self.draw();
        let leaves = self.lines.iter().flat_map(|line| &line.leaves);
        let ends = leaves.map(|leaf| (leaf.source.start, leaf.source.end));
        let (first, last) = ends.fold((usize::MAX, 0), |(first, last), (start, end)| {
            (first.min(start), last.max(end))
        });
        (self.anchor, self.caret) = (first.min(last), last);
        self.draw();
        self.whole = true;
    }

    pub fn selected(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub fn has_selection(&self) -> bool {
        self.whole || self.caret != self.anchor
    }

    pub fn ends(&self) -> (Spot, Spot) {
        let selected = self.selected();
        (self.spot(selected.start), self.spot(selected.end))
    }

    /// What is selected of each leaf.
    pub fn in_leaves(&self, from: Spot, to: Spot) -> Vec<(Spot, usize)> {
        let mut found = Vec::new();
        let lines = self.lines.iter().enumerate();
        for (line, held) in lines.take(to.line + 1).skip(from.line) {
            for (leaf, held) in held.leaves.iter().enumerate() {
                let here = (line, leaf);
                if here < (from.line, from.leaf) || here > (to.line, to.leaf) {
                    continue;
                }
                let first = here == (from.line, from.leaf);
                let last = here == (to.line, to.leaf);
                let at = if first { from.at } else { 0 };
                let end = if last { to.at } else { held.text.len() };
                found.push((Spot { line, leaf, at }, end.max(at)));
            }
        }
        found
    }

    /// What is selected, its words as they are drawn and its Markdown.
    pub fn copied(&self) -> Copied {
        if self.whole {
            let words = self.words(Spot::default(), self.last());
            let markdown = Some(self.settled());
            return Copied {
                words,
                markdown,
                mark: String::new(),
            };
        }
        let (from, to) = self.ends();
        let words = self.words(from, to);
        let (Some(first), Some(last)) = (self.lines.get(from.line), self.lines.get(to.line)) else {
            return Copied::default();
        };
        let one = (from.line, from.leaf) == (to.line, to.leaf);
        let written = |line: &Line| line.kind == PassageKind::Code;
        if (one && written(first)) || !(one || (first.joins() && last.joins())) {
            // The words of a cell or of code are what they are.
            return Copied {
                words,
                ..Copied::default()
            };
        }
        let (a, b) = (&first.leaves[from.leaf], &last.leaves[to.leaf]);
        let end_in_first = if one { to.at } else { a.text.len() };
        let start_in_last = if one { from.at } else { 0 };
        // From the letters at both ends, with the marks taken whole; those cut are closed.
        let start = |leaf: &Leaf, at: usize| {
            let seg = leaf.segs.iter().find(|seg| at < seg.drawn.end);
            seg.map_or(leaf.source.end, |seg| match seg.whole {
                true => seg.source.start,
                false => seg.source.start + at.saturating_sub(seg.drawn.start),
            })
        };
        let (mut s, mut e) = (start(a, from.at), b.written(to.at));
        let (mut opens, mut closes) = (String::new(), String::new());
        for inline in a.inlines.iter().rev() {
            let drawn = &inline.drawn;
            if drawn.is_empty() {
                // One with no words is not at an end: it is taken with what is around it.
                continue;
            }
            if from.at <= drawn.start && drawn.end <= end_in_first && inline.outer.start < s {
                s = inline.outer.start;
            } else if drawn.start < from.at && from.at < drawn.end
                || (drawn.start == from.at && end_in_first < drawn.end)
            {
                opens.push_str(&self.source[inline.outer.start..inline.inner.start]);
            }
        }
        for inline in &b.inlines {
            let drawn = &inline.drawn;
            if drawn.is_empty() {
                continue;
            }
            if start_in_last <= drawn.start && drawn.end <= to.at && inline.outer.end > e {
                e = inline.outer.end;
            } else if drawn.start < to.at && to.at < drawn.end
                || (drawn.end == to.at && drawn.start < start_in_last)
            {
                closes.push_str(&self.source[inline.inner.end..inline.outer.end]);
            }
        }
        let mark = match from.at == 0 && !one {
            true => self.source[first.source.start..a.source.start.max(first.source.start)]
                .chars()
                .filter(|c| !matches!(c, '*' | '_' | '~' | '`' | '['))
                .collect(),
            false => String::new(),
        };
        Copied {
            words,
            markdown: Some(format!("{opens}{}{closes}", &self.source[s..e.max(s)])),
            mark,
        }
    }

    fn words(&self, from: Spot, to: Spot) -> String {
        let mut said = String::new();
        let mut line = None;
        for (spot, end) in self.in_leaves(from, to) {
            if let Some(line) = line {
                said.push_str(if line == spot.line { "\t" } else { "\n" });
            }
            line = Some(spot.line);
            said.push_str(&self.lines[spot.line].leaves[spot.leaf].text[spot.at..end]);
        }
        said
    }

    /// The end of the last passage.
    pub fn last(&self) -> Spot {
        let line = self.lines.iter().rposition(|line| !line.leaves.is_empty());
        let line = line.unwrap_or_default();
        let leaves = self.lines.get(line).map_or(&[][..], |line| &line.leaves);
        Spot {
            line,
            leaf: leaves.len().saturating_sub(1),
            at: leaves.last().map_or(0, |leaf| leaf.text.len()),
        }
    }

    /// Takes the ranges out of the source and puts words in, the caret going to `caret` as it was
    /// before them.
    fn change(&mut self, (mut out, put): Edits, caret: usize) {
        out.sort_by_key(|range| range.start);
        let mut changes: Vec<(Range<usize>, String)> = Vec::new();
        for range in out {
            match changes.last_mut() {
                Some((last, _)) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => changes.push((range, String::new())),
            }
        }
        for (at, words) in put {
            // At the edge of what is taken out, it takes its place.
            let edge = |(out, _): &&mut (Range<usize>, String)| out.start <= at && at <= out.end;
            match changes.iter_mut().find(edge) {
                Some((_, with)) => with.push_str(&words),
                None => changes.push((at..at, words)),
            }
        }
        changes.sort_by_key(|(range, _)| range.start);
        let (Some(first), Some(end)) = (changes.first(), changes.last()) else {
            return;
        };
        let touched = first.0.start..end.0.end;
        let mut made = String::with_capacity(self.source.len() + 16);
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
        let by = made.len() as isize - self.source.len() as isize;
        self.source = made;
        (self.caret, self.anchor, self.whole) = (to, to, false);
        self.reads(touched, by);
    }

    fn reads(&mut self, at: Range<usize>, by: isize) {
        self.became(at, by);
        if let Some(made) = self.made.as_ref().filter(|made| made.typed.is_empty()) {
            // All that was typed is gone: the caret is where it was before it.
            (self.caret, self.anchor) = (made.typed.start, made.typed.start);
        }
        self.emptied();
        self.draw();
    }

    /// A passage with nothing left is a line for the caret; what parted it from the others stays.
    fn emptied(&mut self) {
        let lead = |made: &Made| made.kind == Step::Lead && made.typed.is_empty();
        if self.made.as_ref().is_some_and(lead) {
            self.step_back();
            return;
        }
        let caret = self.caret;
        let start = line_start(&self.source, caret);
        let rest = &self.source[caret..];
        let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
        let blank = |c: char| c == '>' || c.is_whitespace();
        let nothing = (self.source[start..caret].chars())
            .chain(line.chars())
            .all(blank);
        if !nothing || self.line_made().is_some() || self.is_in_one() {
            return;
        }
        match &mut self.made {
            // What was just made is that line.
            Some(made) if made.typed == (caret..caret) => made.kind = Step::Ended,
            made => {
                let under = made.take();
                self.made = Some(Made {
                    range: caret..caret,
                    typed: caret..caret,
                    without: String::new(),
                    from: caret,
                    kind: Step::Line,
                    depth: under.as_ref().map_or(0, |made| made.depth),
                    under: under.map(Box::new),
                });
            }
        }
    }

    fn replace(&mut self, at: Range<usize>, words: &str, caret: usize) {
        let by = words.len() as isize - at.len() as isize;
        self.source.replace_range(at.clone(), words);
        (self.caret, self.anchor, self.whole) = (caret, caret, false);
        self.reads(at, by);
    }

    /// Takes out what is selected; whether something was.
    pub fn delete(&mut self) -> bool {
        self.landed = 0;
        if self.whole {
            self.made = None;
            let all = 0..self.source.len();
            self.replace(all, "", 0);
            return true;
        }
        if self.selected().is_empty() {
            return false;
        }
        let (from, to) = self.ends();
        if self.leaf(from).is_none() || self.leaf(to).is_none() {
            return false;
        }
        let levels = match from.line == to.line {
            true => Levels::All,
            false => Levels::NotUnder,
        };
        // One at whose edge the selection ends, and that is not joined, is not edited.
        let (one, other) = (&self.lines[from.line], &self.lines[to.line]);
        let last = match (to.leaf, to.at) {
            (0, 0) if from.line < to.line && !(one.joins() && other.joins()) => to.line - 1,
            _ => to.line,
        };
        let copied = self.copied();
        let before = (self.source.clone(), self.caret.max(self.anchor));
        self.keeping(from.line..=last, levels, Act::Takes, |text| {
            text.take_out(from, to)
        });
        let after = (self.source.clone(), self.caret);
        self.taken = (self.source != before.0).then(|| {
            Rc::new(Taken {
                copied,
                before,
                after,
            })
        });
        true
    }

    /// The marks after the words of a title (its underline, the signs that close it), which stay
    /// after those that are joined to it.
    fn tail(&self, title: &Line, joined: &str) -> String {
        let Some(leaf) = title.leaves.first() else {
            return String::new();
        };
        let tail = &self.source[leaf.source.end.min(title.source.end)..title.source.end];
        // Signs close one line alone.
        let own = matches!(title.kind, PassageKind::Title(_))
            && (tail.contains('\n') || !joined.contains('\n'));
        if own { tail.to_owned() } else { String::new() }
    }

    fn take_out(&mut self, from: Spot, to: Spot) {
        let one = (from.line, from.leaf) == (to.line, to.leaf);
        let (first, last) = (&self.lines[from.line], &self.lines[to.line]);
        let (Some(a), Some(b)) = (self.leaf(from), self.leaf(to)) else {
            return;
        };
        let caret = a.starts(from.at);
        let (mut out, mut put): Edits = (Vec::new(), Vec::new());
        let mut add = |(more, blanks): Edits| {
            out.extend(more);
            put.extend(blanks);
        };
        let mut tail = None;
        if !one && first.joins() && last.joins() {
            if from.at > 0 || to.at < b.text.len() {
                let after = self.tail(first, &self.source[b.source.clone()]);
                tail = Some((last.source.end.max(b.source.end), after))
                    .filter(|(_, tail)| !tail.is_empty());
            }
            add(a.cut(from.at..a.text.len()));
            add(b.cut(0..to.at));
            let between = a.source.end..b.source.start;
            let blank = self.mark_blank(first);
            let put = (!blank.is_empty()).then(|| (between.start, blank.to_owned()));
            add((
                std::iter::once(between).collect(),
                put.into_iter().collect(),
            ));
            let under = b.source.end..last.source.end;
            if first.kind != PassageKind::Paragraph
                && matches!(last.kind, PassageKind::Title(_))
                && under.start < under.end
            {
                // What it is joined to says what it is.
                add((std::iter::once(under).collect(), Vec::new()));
            }
        } else {
            // A table keeps its cells, a block of code its fence: their words alone go.
            for (spot, end) in self.in_leaves(from, to) {
                add(self.lines[spot.line].leaves[spot.leaf].cut(spot.at..end));
            }
        }
        if out.is_empty() {
            // No letter is in it: the end of a passage and the start of the next.
            (self.caret, self.anchor) = (caret, caret);
            return self.draw();
        }
        let start = match a.text.is_empty() {
            true => String::new(),
            false => self.code_lead(from.line),
        };
        if let Some((at, tail)) = tail {
            self.source.insert_str(at, &tail);
            self.became(at..at, tail.len() as isize);
        }
        self.change((out, put), caret);
        self.hold(start);
    }

    /// What each line of a block of code starts with; nothing for any other passage.
    fn code_lead(&self, line: usize) -> String {
        let line = &self.lines[line];
        match line.kind {
            PassageKind::Code => self.lead(line),
            _ => String::new(),
        }
    }

    /// A line of code joined to an empty one, which said less before it, is held as the others.
    fn hold(&mut self, start: String) {
        let at = self.caret;
        let there = &self.source[line_start(&self.source, at)..at];
        let empty = self.source[at..].is_empty() || self.source[at..].starts_with(['\n', '\r']);
        if empty || !there.chars().all(held) || width(there) >= width(&start) {
            return;
        }
        if let Some(more) = start.get(there.len()..).filter(|more| !more.is_empty()) {
            self.replace(at..at, more, at + more.len());
        }
    }

    /// What each line of a passage starts with for what it is in.
    fn container(&self, line: &Line) -> String {
        container(&self.source, line)
    }

    /// Types `words` in place of what is selected.
    pub fn insert(&mut self, words: &str) {
        self.delete();
        if self.has_selection() {
            return self.put_over(words);
        }
        let spot = self.spot(self.caret);
        if self.closes(spot, words) {
            return;
        }
        self.keeping(spot.line..=spot.line, Levels::All, Act::Puts, |text| {
            text.write(words)
        });
    }

    /// Types in place of what cannot go with nothing in its place.
    fn put_over(&mut self, words: &str) {
        let (from, to) = self.ends();
        let levels = match from.line == to.line {
            true => Levels::All,
            false => Levels::NotUnder,
        };
        let words = words.replace("\r\n", " ").replace(['\r', '\n'], " ");
        self.keeping(from.line..=to.line, levels, Act::Puts, |text| {
            text.take_out(from, to);
            let at = text.caret;
            text.replace(at..at, &words, at + words.len());
            text.landed = words.len();
        });
    }

    /// The last sign of a fence typed as the last line of a block of code closes it: the caret
    /// goes on under it. Whether it is one.
    fn closes(&mut self, spot: Spot, words: &str) -> bool {
        let (line, caret) = (&self.lines[spot.line], self.caret);
        let Some(leaf) = line.leaves.first().filter(|_| line.fenced(&self.source)) else {
            return false;
        };
        let written = &self.source[line.source.start..];
        let Some(mark) = written.chars().next().filter(|c| words.chars().eq([*c])) else {
            return false;
        };
        let typed = leaf.text.rsplit('\n').next().unwrap_or_default();
        let bare = typed.trim_start_matches(' ');
        let fence = bare.chars().all(|c| c == mark)
            && typed.len() - bare.len() < 4
            && bare.len() + 1 >= run(written, mark);
        if !fence || spot.at != leaf.text.len() || caret < leaf.source.start {
            return false;
        }
        let start = line_start(&self.source, caret);
        match closing(&self.source, line).map(|close| line_start(&self.source, close.start)) {
            // It has one already: the line typed goes.
            Some(close) if start < close => self.replace(start..close, "", start),
            Some(_) => return false,
            None => self.replace(caret..caret, words, caret + 1),
        }
        let Some(line) = self.lines.get(spot.line).cloned() else {
            return true;
        };
        self.line_after(line.source.end, &self.container(&line));
        true
    }

    /// An empty line for the caret after a passage, which ends at `at`.
    fn line_after(&mut self, at: usize, lead: &str) {
        let before = self.before_it();
        let rest = &self.source[at..];
        let at = at + rest.find(['\r', '\n']).unwrap_or(rest.len());
        let mut made = format!("\n{}\n{lead}", lead.trim_end());
        let caret = at + made.len();
        if self.goes_on(at) {
            made.push('\n');
            made.push_str(lead.trim_end());
        }
        self.replace(at..at, &made, caret);
        self.note(before, Step::Line);
    }

    /// Whether the line after the end of one, at `at`, has something on it.
    fn goes_on(&self, at: usize) -> bool {
        let under = self.source[at..].trim_start_matches('\r');
        let under = under.strip_prefix('\n').unwrap_or_default();
        let under = &under[..under.find('\n').unwrap_or(under.len())];
        !under.trim_matches(['>', ' ', '\t', '\r']).is_empty()
    }

    /// The blank an item with nothing in it yet has to have after its mark, when it has none.
    fn mark_blank(&self, line: &Line) -> &'static str {
        let leaf = line.leaves.first().filter(|leaf| leaf.text.is_empty());
        let start = leaf.filter(|_| line.kind == PassageKind::Item);
        match start.map(|leaf| &self.source[..leaf.source.start]) {
            Some(before) if !before.ends_with([' ', '\t']) => " ",
            _ => "",
        }
    }

    fn write(&mut self, words: &str) {
        let spot = self.spot(self.caret);
        let words = words.replace("\r\n", "\n").replace('\r', "\n");
        let line = &self.lines[spot.line];
        let within = |words: &str| {
            let start = self.lead(line);
            let rest = &self.source[self.caret..];
            let ends = rest.is_empty() || rest.starts_with(['\n', '\r']);
            let mut lines = words.split('\n').peekable();
            let mut made = lines.next().unwrap_or_default().to_owned();
            while let Some(line) = lines.next() {
                // One with nothing on it has no blank at its end.
                let blank = line.is_empty() && (ends || lines.peek().is_some());
                made.push('\n');
                made.push_str(if blank { start.trim_end() } else { &start });
                made.push_str(line);
            }
            made
        };
        // Blanks before the first word would be dropped, or make a block of code.
        let own = |words: &str| match spot.at {
            0 => words.trim_start_matches([' ', '\t']).to_owned(),
            _ => words.to_owned(),
        };
        let words = match line.kind {
            PassageKind::Row { .. } => self.in_cell(&own(&words.replace('\n', " "))),
            PassageKind::Title(_) => own(&words.replace('\n', " ")),
            PassageKind::Code | PassageKind::Raw => within(&words),
            _ => within(&own(&words)),
        };
        if words.is_empty() {
            return;
        }
        if self.write_first(spot, &words) {
            return;
        }
        let mut at = self.past_marks(spot, &words);
        let code = self.lines[spot.line].kind == PassageKind::Code;
        if code && !words.starts_with('\n') && self.lead_line(spot.line) {
            at = self.caret;
        }
        let line = &self.lines[spot.line];
        let longer = match line.kind {
            PassageKind::Code => self.longer_fence(line, &words),
            _ => None,
        };
        if let Some((open, close, more)) = longer {
            let end = close.unwrap_or(at);
            let (before, after) = (&self.source[open..at], &self.source[at..end]);
            let ends = if close.is_some() { more.as_str() } else { "" };
            let whole = format!("{more}{before}{words}{after}{ends}");
            let caret = at + more.len() + words.len();
            self.replace(open..end, &whole, caret);
            self.landed = words.len();
            return;
        }
        if self.set_apart() {
            at = self.caret;
        }
        let mut from = at;
        let kind = self.lines[spot.line].kind;
        let code = matches!(kind, PassageKind::Code | PassageKind::Raw);
        if code && words.starts_with('\n') {
            // A line left with nothing on it has no blank at its end.
            let there = &self.source[line_start(&self.source, at)..at];
            if there.chars().all(held) {
                from = at - (there.len() - there.trim_end().len());
            }
        }
        let rest = self
            .leaf(spot)
            .map_or("", |leaf| &self.source[at..leaf.source.end.max(at)]);
        let goes_on = (rest.split_once('\n')).is_some_and(|(rest, _)| rest.trim().is_empty());
        let goes_on = goes_on
            || self.source[line_start(&self.source, at)..at]
                .chars()
                .all(held);
        // Nothing of them is drawn yet: a blank beside the end of a line that goes on, a line of
        // code before the first.
        let unseen = match code {
            true => words.trim_matches(held) == "\n",
            false => words.trim().is_empty() && goes_on,
        };
        let blank = self.mark_blank(&self.lines[spot.line]);
        let before = (unseen || !blank.is_empty()).then(|| self.before_it());
        self.replace(
            from..at,
            &format!("{blank}{words}"),
            from + blank.len() + words.len(),
        );
        self.landed = words.len();
        if let Some(before) = before {
            self.note(before, Step::Parted);
        }
    }

    /// Types where there is no line for it yet: before what an item starts with, in a block of code
    /// with nothing in it. Whether it was there.
    fn write_first(&mut self, spot: Spot, words: &str) -> bool {
        let (line, caret) = (&self.lines[spot.line], self.caret);
        let Some(leaf) = self.leaf(spot) else {
            return false;
        };
        let (at, before, after) = match line.kind {
            PassageKind::Item if leaf.text.is_empty() => {
                let next = self
                    .lines
                    .get(spot.line + 1)
                    .map(|next| (next, next.source.start));
                let beside = |(_, start): &(&Line, usize)| {
                    caret <= *start && !self.source[caret..*start].contains('\n')
                };
                let Some((next, start)) = next.filter(beside) else {
                    return false;
                };
                let lead = self.container(next);
                let after = format!("\n{}\n{lead}", lead.trim_end());
                (caret..start, String::new(), after)
            }
            PassageKind::Code if leaf.text.is_empty() => {
                let close = closing(&self.source, line);
                let close = close.map(|close| line_start(&self.source, close.start));
                if close != Some(caret) {
                    return false;
                }
                (caret..caret, self.lead(line), "\n".to_owned())
            }
            _ => return false,
        };
        let was = self.before_it();
        let end = at.start + before.len() + words.len();
        self.replace(at, &format!("{before}{words}{after}"), end);
        self.landed = words.len();
        self.note(was, Step::Parted);
        true
    }

    /// On an empty line of code, what is typed comes after what each of its lines starts with:
    /// whether some of it was missing.
    fn lead_line(&mut self, line: usize) -> bool {
        let (line, at) = (&self.lines[line], self.caret);
        let rest = &self.source[at..];
        let there = &self.source[line_start(&self.source, at)..at];
        if !(rest.is_empty() || rest.starts_with(['\n', '\r'])) || !there.chars().all(held) {
            return false;
        }
        let start = self.lead(line);
        if width(there) >= width(&start) {
            return false;
        }
        let Some(more) = start.get(there.len()..).filter(|more| !more.is_empty()) else {
            return false;
        };
        let (before, more) = (self.before_it(), more.to_owned());
        self.replace(at..at, &more, at + more.len());
        self.note(before, Step::Lead);
        true
    }

    /// What a new line of a passage starts with.
    fn lead(&self, line: &Line) -> String {
        if line.kind != PassageKind::Code || line.fenced(&self.source) {
            return self.container(line);
        }
        // A block with no fence is indented itself.
        let first = line
            .leaves
            .first()
            .map_or(line.source.start, |leaf| leaf.source.start);
        self.source[line_start(&self.source, first)..first].to_owned()
    }

    /// After what has no letter (a rule), what is written goes on a line of its own: whether it
    /// was made.
    fn set_apart(&mut self) -> bool {
        let at = self.caret;
        if self.empty.is_none() || self.line_made().is_some() || at == 0 {
            return false;
        }
        let ends = self.source[..at].bytes().rev().take_while(|b| *b == b'\n');
        let lines = &"\n\n"[ends.count().min(2)..];
        if lines.is_empty() {
            return false;
        }
        let before = self.before_it();
        self.replace(at..at, lines, at + lines.len());
        self.note(before, Step::Line);
        true
    }

    /// Words as a cell holds them: a bar in them parts no cell, whatever is before it.
    fn in_cell(&self, words: &str) -> String {
        let before = self.source[..self.caret].bytes().rev();
        // The one before the caret is alone: it would make a letter of the bar's own mark.
        let odd = before.take_while(|byte| *byte == b'\\').count() % 2 == 1;
        let mut made = String::new();
        if odd && words.starts_with(['|', '\\']) {
            made.push('\\');
        }
        let mut slashes = 0;
        for c in words.chars() {
            match c {
                '\\' => slashes += 1,
                c => {
                    // Before a bar, each is written as a letter.
                    let twice = if c == '|' { slashes } else { 0 };
                    made.extend(std::iter::repeat_n('\\', slashes + twice));
                    slashes = 0;
                    if c == '|' {
                        made.push('\\');
                    }
                    made.push(c);
                }
            }
        }
        // Nor does one at the end of them reach the bar after the cell.
        made.extend(std::iter::repeat_n('\\', slashes * 2));
        made
    }

    /// A fence put in a block of code would close it: where the block's own are, the closing one
    /// when it has one, and what makes them longer.
    fn longer_fence(&self, line: &Line, words: &str) -> Option<(usize, Option<usize>, String)> {
        let written = &self.source[line.source.clone()];
        let mark = written.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let own = run(written, mark);
        let close = closing(&self.source, line);
        if close.is_none() && words.chars().count() < 2 {
            // Typed in a block that nothing closes yet, it does.
            return None;
        }
        let leaf = line.leaves.first()?;
        let at = leaf.drawn(self.caret);
        let text = format!("{}{words}{}", leaf.text.get(..at)?, &leaf.text[at..]);
        let runs = text.lines().map(|line| {
            let own = line.trim_start_matches(' ');
            let near = line.len() - own.len() < 4;
            let line = own;
            match run(line, mark) {
                long if near && line[long..].trim().is_empty() => long,
                _ => 0,
            }
        });
        let longest = runs.max().filter(|long| *long >= own)?;
        let (open, end) = (line.source.start + own, close.map(|close| close.end));
        let within = open <= self.caret && end.is_none_or(|end| self.caret <= end);
        let more = mark.to_string().repeat(longest + 1 - own);
        within.then_some((open, end, more))
    }

    /// Where words go at the caret: what follows a link is not in it, nor is a blank in what is
    /// bold (`**bold **` is not).
    fn past_marks(&self, spot: Spot, words: &str) -> usize {
        let mut at = self.caret;
        let blank = words.starts_with(char::is_whitespace);
        let inlines = self.leaf(spot).map_or(&[][..], |leaf| &leaf.inlines);
        while let Some(inline) = inlines.iter().find(|inline| {
            inline.inner.end == at
                && inline.outer.end > at
                && spot.at > 0
                && (blank || !inline.goes_on)
        }) {
            at = inline.outer.end;
        }
        at
    }

    /// Puts what was copied from a field in place of what is selected, its Markdown as it was.
    pub fn paste(&mut self, copied: &Copied) {
        self.delete();
        if self.has_selection() {
            return;
        }
        if let Some(taken) = self.taken.clone()
            && taken.copied == *copied
            && (&taken.after.0, taken.after.1) == (&self.source, self.caret)
        {
            // Where it was.
            let (source, caret) = taken.before.clone();
            (self.source, self.caret, self.anchor) = (source, caret, caret);
            self.made = None;
            return self.reread();
        }
        let spot = self.spot(self.caret);
        let line = &self.lines[spot.line];
        let Some(markdown) = copied.markdown.as_ref().filter(|_| line.joins()) else {
            return self.insert(&copied.words);
        };
        if matches!(line.kind, PassageKind::Title(_)) && markdown.contains('\n') {
            return self.insert(&copied.words);
        }
        // What was cut from under something goes back there.
        let levels = match markdown.contains('\n') {
            true => Levels::Before,
            false => Levels::All,
        };
        self.keeping(spot.line..=spot.line, levels, Act::Puts, |text| {
            text.put_back(spot, copied, markdown)
        });
    }

    fn put_back(&mut self, spot: Spot, copied: &Copied, markdown: &str) {
        let empty = self.empty.is_some();
        let words = match empty {
            true => format!("{}{markdown}", copied.mark),
            false => markdown.to_owned(),
        };
        let at = match self.set_apart() {
            true => self.caret,
            false => self.past_marks(spot, &words),
        };
        self.replace(at..at, &words, at + words.len());
        self.landed = words.len();
    }

    /// A new passage from the caret on.
    pub fn enter(&mut self) {
        self.delete();
        if self.has_selection() {
            return;
        }
        let spot = self.spot(self.caret);
        let line = &self.lines[spot.line];
        let empty = line.leaves.iter().all(|leaf| leaf.text.is_empty());
        let levels = match line.kind == PassageKind::Item && empty {
            true => Levels::NotUnder,
            false => Levels::All,
        };
        self.keeping(spot.line..=spot.line, levels, Act::Enters, Text::part_here);
    }

    fn part_here(&mut self) {
        let spot = self.spot(self.caret);
        let line = self.lines[spot.line].clone();
        let Some(leaf) = line.leaves.get(spot.leaf) else {
            return;
        };
        let empty = leaf.text.is_empty();
        match line.kind {
            PassageKind::Row { .. } | PassageKind::Rule => return,
            PassageKind::Code | PassageKind::Raw => return self.write("\n"),
            // An item with nothing in it ends the list, an empty line of a quote the quote.
            PassageKind::Item if empty => {
                let made = self.made.as_ref().map(|made| made.kind);
                let own = made != Some(Step::Parted);
                let before = match own {
                    true => self.before_it(),
                    // It ends the item Enter just made: both are one step.
                    false => self.before_step(),
                };
                self.unmark(&line);
                let kind = match self.line_made().is_some() {
                    true if own => Step::Ended,
                    true => Step::Line,
                    // Under another item on the same line, it only lost its mark.
                    false => Step::Unmarked,
                };
                self.note(before, kind);
                return;
            }
            PassageKind::Paragraph if empty => return self.leave_container(&line),
            _ => {}
        }
        let held = self.container(&line);
        let next = match line.kind {
            PassageKind::Item => {
                let first = leaf.inlines.iter().map(|inline| inline.outer.start).min();
                let own = leaf.source.start.min(first.unwrap_or(usize::MAX));
                let mark = &self.source[line.source.start..own];
                let digits = mark.bytes().take_while(u8::is_ascii_digit).count();
                let mark = match line.number {
                    Some(number) => format!("{}{}", number + 1, &mark[digits..]),
                    None => mark.to_owned(),
                };
                let mark = mark.replace("[x]", "[ ]").replace("[X]", "[ ]");
                format!("\n{held}{mark}")
            }
            _ => format!("\n{}\n{held}", held.trim_end()),
        };
        // What is marked on both sides of the caret stays marked on both.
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
        if spot.at == 0 {
            // Before the marks it starts with.
            at = leaf.source.start;
        }
        let mut end = leaf.source.end.max(at);
        if matches!(line.kind, PassageKind::Title(_)) && spot.at == leaf.text.len() {
            // Past the marks that close it, or the line under it.
            (at, end) = (line.source.end, line.source.end);
        }
        let rest = &self.source[at..end];
        let mut blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let broken = rest[blank..].trim_start_matches(['\\', '\r']);
        if let Some(under) = broken.strip_prefix('\n') {
            // The end of a line is what parts them, with what holds the next one.
            blank = rest.len() - under.trim_start_matches(['>', ' ', '\t']).len();
        }
        let start = leaf.source.start.min(at);
        let before = start + self.source[start..at].trim_end_matches([' ', '\t']).len();
        let mut made = format!("{closes}{next}{opens}");
        // Before the marks that open the new passage, as at the start of any.
        let caret = before + made.len() - opens.len();
        let last = at + blank == end && line.kind != PassageKind::Item;
        if last && self.goes_on(at + blank) {
            // What is on the next line would go on in it.
            made.push('\n');
            made.push_str(held.trim_end());
        }
        let was = self.before_it();
        self.replace(before..at + blank, &made, caret);
        self.note(was, if last { Step::Line } else { Step::Parted });
    }

    /// The text as it was before the last step, when nothing is typed since; as it is otherwise.
    fn before_step(&self) -> Before {
        let mut text = self.clone();
        text.step_back();
        text.before_it()
    }

    /// Enter on an empty line of a quote or of an item: the next passage is out of it.
    fn leave_container(&mut self, line: &Line) {
        if self.container(line).is_empty() {
            return;
        }
        let made = self.made.as_ref().map(|made| made.kind);
        if made == Some(Step::Line) && self.step_back() {
            // The line Enter just made in it is made out of it instead.
            let (before, from) = (self.before_it(), self.caret);
            let end = self.leaf(self.spot(from)).map(|leaf| leaf.source.end);
            let end = end.map_or(from, |end| end.max(from));
            self.replace(end..end, "\n\n", end + 2);
            return self.note(before, Step::Line);
        }
        let (before, from) = (self.before_it(), self.caret);
        let start = line_start(&self.source, from);
        self.replace(start..from, "", start);
        self.note(before, Step::Ended);
    }

    /// The passage loses its mark (`- `, `## `, `> `) and is a paragraph of its own.
    fn unmark(&mut self, line: &Line) {
        let leaf = &line.leaves[0];
        let start = line_start(&self.source, line.source.start);
        let lead = self.source[start..line.source.start].to_owned();
        let title = matches!(line.kind, PassageKind::Title(_));
        let quote = line.kind == PassageKind::Paragraph;
        // Under the mark of another item on the same line, it only loses its own.
        let alone = lead.chars().all(|c| c == '>' || c.is_whitespace());
        let kept = match (quote, line.level) {
            (true, _) => String::new(),
            (false, 0) => {
                lead[..lead.rfind('>').map_or(0, |at| at + 1)].to_owned() + {
                    if lead.contains('>') { " " } else { "" }
                }
            }
            _ => lead.clone(),
        };
        let held = kept.trim_end().to_owned();
        let bare = |text: &str| text.chars().all(|c| c == '>' || c.is_whitespace());
        let before = self.source[..start].strip_suffix('\n').unwrap_or("");
        let before = &before[line_start(before, before.len())..];
        let mut words = String::new();
        if alone && !title && !bare(before) {
            words = format!("{held}\n");
        }
        words.push_str(if alone { &kept } else { &lead });
        let end = leaf.source.end;
        let beside = self.source[end..].split(['\r', '\n']).next();
        if leaf.text.is_empty() && beside.is_some_and(|rest| !rest.trim().is_empty()) {
            // What it starts with goes on a line of its own.
            let under = format!("\n{held}\n{kept}");
            self.source.insert_str(end, &under);
            self.reads(end..end, under.len() as isize);
        }
        let edits = (
            std::iter::once(start..leaf.source.start.max(start)).collect(),
            vec![(start, words)],
        );
        let caret = leaf.source.start.max(start);
        let parts = alone && !title && self.goes_on(end);
        if parts {
            // What follows would go on in it otherwise.
            self.source.insert_str(end, &format!("\n{held}"));
            self.reads(end..end, held.len() as isize + 1);
        }
        self.change(edits, caret);
    }

    /// Takes out what is selected, or the letter before the caret (`word`: the word); at the start
    /// of a passage, its mark, then what parts it from the one before.
    pub fn backspace(&mut self, word: bool) {
        if self.delete() || self.step_back() {
            return;
        }
        let spot = self.spot(self.caret);
        let line = &self.lines[spot.line];
        let sign = self.source[line.source.start..].starts_with('#');
        let marked =
            line.kind == PassageKind::Item || matches!(line.kind, PassageKind::Title(_)) && sign;
        let (first, levels) = match (spot.at > 0, marked) {
            (true, _) => (spot.line, Levels::All),
            (false, true) => (spot.line, Levels::NotUnder),
            (false, false) => (spot.line.saturating_sub(1), Levels::NotUnder),
        };
        self.keeping(first..=spot.line, levels, Act::Takes, |text| {
            text.take_before(spot, word)
        });
    }

    fn take_before(&mut self, spot: Spot, word: bool) {
        let line = self.lines[spot.line].clone();
        let Some(leaf) = line.leaves.get(spot.leaf) else {
            return;
        };
        if spot.at > 0 {
            let start = leaf.before(spot.at, word);
            let lead = self.code_lead(spot.line);
            self.change(leaf.cut(start..spot.at), leaf.written(start));
            return self.hold(lead);
        }
        let marked = line.source.start < leaf.source.start;
        match line.kind {
            PassageKind::Item => self.unmark(&line),
            PassageKind::Title(_)
                if marked && self.source[line.source.start..].starts_with('#') =>
            {
                self.unmark(&line)
            }
            PassageKind::Paragraph | PassageKind::Title(_) => {
                let Some(last) = spot.line.checked_sub(1) else {
                    if line.quoted {
                        self.unmark(&line);
                    }
                    return;
                };
                let before = &self.lines[last];
                if before.kind == PassageKind::Rule {
                    let start = line_start(&self.source, line.source.start);
                    let rule = before.source.start..start.max(before.source.end);
                    let caret = self.caret;
                    return self.change((std::iter::once(rule).collect(), Vec::new()), caret);
                }
                if before.joins() {
                    return self.join(last, spot.line);
                }
                if let Some(leaf) = before.leaves.last() {
                    let end = leaf.source.end;
                    let fenced = before.fenced(&self.source);
                    if self.empty == Some(spot.line) && before.kind == PassageKind::Code && !fenced
                    {
                        // Its last line, emptied, is out of it: it goes.
                        let line = std::iter::once(end..self.caret);
                        return self.change((line.collect(), Vec::new()), end);
                    }
                    self.select(end, end);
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
        let spot = self.spot(self.caret);
        let within = self
            .leaf(spot)
            .is_some_and(|leaf| spot.at < leaf.text.len());
        let (last, levels) = match within || spot.line + 1 >= self.lines.len() {
            true => (spot.line, Levels::All),
            false => (spot.line + 1, Levels::NotUnder),
        };
        self.keeping(spot.line..=last, levels, Act::Takes, |text| {
            text.take_after(spot, word)
        });
    }

    fn take_after(&mut self, spot: Spot, word: bool) {
        let Some(leaf) = self.leaf(spot) else {
            return;
        };
        if spot.at < leaf.text.len() {
            let cut = leaf.cut(spot.at..leaf.after(spot.at, word));
            let lead = self.code_lead(spot.line);
            self.change(cut, self.caret);
            return self.hold(lead);
        }
        let Some(next) = self.lines.get(spot.line + 1) else {
            return;
        };
        if next.kind == PassageKind::Rule && self.lines[spot.line].joins() {
            // Past the line under a title.
            let end = self.lines[spot.line].source.end.max(leaf.source.end);
            let rule = end.max(self.caret)..next.source.end;
            let caret = self.caret;
            return self.change((std::iter::once(rule).collect(), Vec::new()), caret);
        }
        if self.lines[spot.line].joins() && next.joins() {
            self.join(spot.line, spot.line + 1);
        }
    }

    fn join(&mut self, first: usize, second: usize) {
        let (at, end) = {
            let leaf = &self.lines[first].leaves[0];
            (leaf.text.len(), leaf.source.end)
        };
        let from = Spot {
            line: first,
            leaf: 0,
            at,
        };
        let to = Spot {
            line: second,
            leaf: 0,
            at: 0,
        };
        self.take_out(from, to);
        if self.empty.is_none() && at > 0 {
            (self.caret, self.anchor) = (end, end);
            self.draw();
        }
    }

    /// Puts another text in place, the caret staying in its passage.
    pub fn set(&mut self, source: &str) {
        // The empty line it is on, when it is on one: after which passage, and what starts it.
        let alone = self.empty.filter(|_| self.line_made().is_some());
        let alone = alone.map(|at| {
            let start = line_start(&self.source, self.caret);
            (at.checked_sub(1), self.source[start..self.caret].to_owned())
        });
        self.landed = 0;
        self.leave();
        self.draw();
        let spots = [self.caret, self.anchor].map(|at| self.spot(at));
        let was = std::mem::take(&mut self.lines);
        self.source = source.to_owned();
        self.made = None;
        self.whole = false;
        self.read = Read::of(&self.source, self.mono.as_ref());
        self.lines = self.read.lines.clone();
        let same = |(a, b): &(&Line, &Line)| a.looks_like(b);
        let first = was.iter().zip(&self.lines).take_while(same).count();
        let ends = was[first..]
            .iter()
            .rev()
            .zip(self.lines[first..].iter().rev());
        let last = ends.take_while(same).count();
        let (old, new) = (was.len(), self.lines.len());
        // The same passage, or the one at its place.
        let there = |line: usize| match line {
            line if line < first => line,
            line if line >= old - last => line + new - old,
            line => line
                .min((new - last).max(1) - 1)
                .max(first.min(new.max(1) - 1)),
        };
        let after = alone.map(|(line, lead)| (line.map(there), lead));
        let places = spots.map(|spot| {
            let line = there(spot.line);
            let spot = Spot { line, ..spot };
            let held = self.lines.get(line).filter(|line| !line.leaves.is_empty());
            match held {
                Some(held) => {
                    let leaf = spot.leaf.min(held.leaves.len() - 1);
                    self.written(Spot { leaf, ..spot })
                }
                None => {
                    let near = held.map_or(0, |line| line.source.start);
                    self.written(self.spot(near))
                }
            }
        });
        (self.caret, self.anchor) = (places[0], places[1]);
        self.draw();
        if let Some((line, lead)) = after {
            self.line_again(line, &lead);
        }
    }

    /// The empty line the caret was on, in another text: after the passage `line`, or before the
    /// first, unless that makes a passage read otherwise.
    fn line_again(&mut self, line: Option<usize>, lead: &str) {
        let mut text = self.clone();
        match line.map(|line| self.lines.get(line)) {
            _ if self.empty.is_some() => return,
            None => {
                let before = text.before_it();
                text.replace(0..0, "\n\n", 0);
                text.note(before, Step::Line);
            }
            Some(None) => return,
            Some(Some(line)) => {
                let inside = line.level > 0 || line.kind == PassageKind::Item;
                let same = match lead.contains('>') {
                    true => line.quoted,
                    false => inside,
                };
                text.line_after(line.source.end, if same { lead } else { "" });
            }
        }
        let holds = {
            let same = |(old, new): (&Line, &&Line)| old.looks_like(new);
            let (old, new) = (&self.read.lines, text.real());
            old.len() == new.len() && old.iter().zip(&new).all(same)
        };
        if holds {
            *self = text;
        }
    }
}

/// The letter, or the start of the word, before `at`.
fn before(text: &str, at: usize, word: bool) -> usize {
    if !word {
        let mut letters = text[..at].grapheme_indices(true);
        return letters.next_back().map_or(0, |(start, _)| start);
    }
    let words = text[..at].split_word_bound_indices().rev();
    let mut words = words.skip_while(|(_, word)| word.trim().is_empty());
    words.next().map_or(0, |(start, _)| start)
}

/// The letter, or the end of the word, after `at`.
fn after(text: &str, at: usize, word: bool) -> usize {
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

    fn new(source: &str) -> Text {
        Text::new(source, None)
    }

    /// `source` with the caret at `|`, the other end of the selection at `^` when there is one.
    fn text(source: &str) -> Text {
        let caret = source.find('|').unwrap();
        let anchor = source.find('^');
        let clean = source.replace(['|', '^'], "");
        let shift =
            |at: usize, other: Option<usize>| at - usize::from(other.is_some_and(|o| o < at));
        let caret_at = shift(caret, anchor);
        let mut text = new(&clean);
        text.select(
            anchor.map_or(caret_at, |at| shift(at, Some(caret))),
            caret_at,
        );
        text
    }

    fn shown(text: &Text) -> String {
        assert_eq!(text.caret, text.anchor);
        let mut said = text.source.clone();
        said.insert(text.caret, '|');
        said
    }

    /// What is read again after a change is what is read of the whole text.
    fn whole(text: &Text) {
        assert_eq!(text.read, Read::of(&text.source, None), "{:?}", text.source);
        let spot = text.spot(text.caret);
        assert!(text.leaf(spot).is_some(), "{:?}", text.source);
    }

    fn after_it(source: &str, act: impl FnOnce(&mut Text)) -> String {
        let mut text = text(source);
        act(&mut text);
        whole(&text);
        shown(&text)
    }

    fn drawn(source: &str) -> Vec<String> {
        let read = Read::of(source, None);
        let lines = read.lines.iter().map(|line| {
            let leaves: Vec<&str> = line.leaves.iter().map(|leaf| leaf.text.as_str()).collect();
            leaves.join(" / ")
        });
        lines.collect()
    }

    const NOTE: &str = "# A note\n\nSee **the plan** and [it](https://a.test).\nIt goes on.\n\n\
        - One\n  - Two &amp; more\n3. Three\n\n> Quoted\n> twice\n\n```rust\nlet a = 1;\n\nlet b;\n\
        ```\n\n| A | B |\n|---|--:|\n| a \\| b | |\n\n---\n";

    /// Texts of every kind of thing a text has.
    const TEXTS: &[&str] = &[
        NOTE,
        "",
        "\n",
        "---\n\nOne\n",
        "---\n",
        "---\ntitle: a note\n---\n\nOne\n",
        "\n\nOne\n\n\n\nTwo\n\n\n",
        "One",
        "See ![a picture](a.png) and ![](b.png) here.\n",
        "![alone](a.png)\n",
        "a &amp; b &copy; &#33; &nbsp;c &notanentity; &\n",
        "\\*a\\* \\\\ b \\& c\n",
        "<details>\n<summary>One</summary>\n\nTwo\n\n</details>\n\nThree\n",
        "A <b>word</b> here, <br> and `` a ` b `` and ` c ` code.\n",
        "See <https://a.test>\n\nNext https://b.test/x\n",
        "One\r\ntwo\r\n\r\n- Three\r\n- Four\r\n",
        "-\tOne\n\n\tTwo\n\n\t\tcode\n",
        "- One\n\n  ```sh\n  ls\n\n    -l\n  ```\n\n- Two\n",
        "> One\n>\n> ```\n> code\n>\n> more\n> ```\n>\n> - Two\n",
        "1. One\n   - Two\n     - Three\n2. Four\n\n   Five\n10. Six\n",
        "- [ ] One\n- [x] Two\n-\n- Four\n",
        "- - One\n  - Two\n",
        "| a | b |\n|:-:|---|\n| **c** | |\n| d |\n\nAfter\n",
        "Before\n\n    code\n\n    more\n\nAfter\n",
        "e\u{301}te\u{301} 👩‍👩‍👧 ok **e\u{301}** _a_**b**~~c~~\n",
        "Title\n=====\n\nOther\n---\n\n#\n\n## \n\n### a ###\n",
        "A [link][one] and [two].\n\n[one]: https://a.test\n[two]: https://b.test\n",
        "a  \nb\\\nc\n",
        "***both* one** [**in** a link](https://a.test)\n",
        "```\nnever closed\n",
        "* * *\n\n+ One\n\n+ Two\n\n\nText\nmore\n",
        "One\n\n---\n\nT\n\nNext words\n",
        "> T\n",
        "> One\n>\n> T\n>\n> Next\n\nAfter\n",
        "> ```\n> code\n> ```\n> T\n>\n> Next\n",
        "- One\n\n  ```\n  code\n  ```\n\n  T\n\n  Next\n- Two\n",
        "- One\n- T\n\nNext\n",
        "One\n\n> The end",
        "One\n\n---\n\nT",
        "One\n\nTwo\n\nThree\n\nFour\n\nFive\n\nSix\n\n- a\n- b\n\nSeven\n\nEight\n\nNine\n\nTen\n",
        "```\r\nlet a = 1;\r\nlet b = 2;\r\n```\r\n\r\nAfter\r\n",
        "- a\r\n- b\r\n  - c\r\n- d\r\n\r\nT\r\n=\r\n",
        "- ```\n\tone\n\t  two\n  ```\n\nAfter\n",
        "> ```\n>\tone\n> two\n> ```\n\nAfter\n",
        "Intro:\n- a\n- b\n\nNext\n",
        "Intro:\n1. a\n2. b\n",
        "- Intro\n  - a\n  - b\n- c\n",
        "> Intro\n> * a\n> * b\n",
        "- ```\n  code\n  ```\n- # T\n- b\n",
        "- a\n    - b\n    - c\n- d\n",
        "- a\n\t- b\n\n\t  more\n",
        "> a  \n> b\\\n> c\n> **d** e\n\nAfter\n",
        "***a b*** and **_c d_** e\n",
        "a[](u)b and [](u)\n\nAfter\n",
        "a | b\n--|--\nc | d\ne | f\n\nAfter\n",
        "---\ntitle: a\n---\n\nT\n\nNext\n",
        "Title\n=====\n\nT\n\nNext\n",
        "### a ###\n\nT\n",
        "> a\n> \\> b\n",
        "a&#10;b c\nd\n",
        "```\na\n    ```  \n",
        "One\n\n```\n``x`\nb\n```\n\nNext\n",
        "One\n\n```\n```\n\n> ```\n> ```\n\nNext\n",
        "<!-- one\n\ntwo -->\nNext\n",
    ];

    /// What is typed that is Markdown, a letter after another.
    const TYPED: &[&str] = &[
        "```", "~~~sh", "- a", "# a", "> a", "**a**", "1. a", "<!-- a", "|a", "`a`", "=", "---",
    ];

    /// What comes from outside, at once.
    const PASTED: &[&str] = &[
        "```\ncode",
        "```\ncode\n```",
        "# a\n\n- b\n- c",
        "a\n\nb",
        "<!-- a",
        "| a | b |\n|---|---|\n| c | d |",
        "    a\n\tb",
        "a\r\n\r\n> b",
    ];

    /// The passages that are, without the line made for the caret, and the place of each.
    fn real(text: &Text) -> Vec<(usize, &Line)> {
        let lines = text.lines.iter().enumerate();
        lines.filter(|(at, _)| Some(*at) != text.empty).collect()
    }

    /// Every passage but the `edited` ones still reads as it did. What was under one that is
    /// `moved` (its mark went, it was joined to another) may be under another; what a definition
    /// says is said by its links.
    fn others(
        before: &Text,
        after: &Text,
        edited: std::ops::RangeInclusive<usize>,
        moved: bool,
        what: &str,
    ) {
        let (was, now) = (real(before), real(after));
        let first: Vec<&Line> = (was.iter().filter(|(at, _)| at < edited.start()))
            .map(|(_, line)| *line)
            .collect();
        let last: Vec<&Line> = (was.iter().filter(|(at, _)| at > edited.end()))
            .map(|(_, line)| *line)
            .collect();
        let said = format!(
            "{what} at {} of {:?} made {:?}",
            before.caret, before.source, after.source
        );
        assert!(now.len() >= first.len() + last.len(), "one went, {said}");
        let own = was.iter().filter(|(at, _)| edited.contains(at));
        let own: Vec<&Line> = own.map(|(_, line)| *line).collect();
        let new = &now[first.len()..now.len() - last.len()];
        let defines = |line: &Line, text: &Text| {
            line.kind == PassageKind::Raw && text.source[line.source.clone()].contains("]:")
        };
        let defined = own.iter().any(|line| defines(line, before))
            || new.iter().any(|(_, line)| defines(line, after));
        let highest = own.iter().map(|line| line.level).min();
        let bare = |line: Option<&&Line>| {
            line.is_some_and(|line| {
                line.kind == PassageKind::Item && line.leaves[0].text.trim().is_empty()
            })
        };
        // What an item holds is in it or not as it has words of its own or none.
        let free = bare(own.first()) || bare(new.first().map(|(_, line)| line));
        let look = |old: &Line, new: &Line, level: bool| {
            let mut old = old.clone();
            // An item before it came or went.
            if old.number.is_some() && new.number.is_some() {
                old.number = new.number;
            }
            if !level {
                old.level = new.level;
            }
            if defined {
                old.leaves = new.leaves.clone();
            }
            assert!(old.looks_like(new), "{old:?} became {new:?}, {said}");
        };
        for (old, (_, new)) in first.iter().zip(&now) {
            look(old, new, true);
        }
        let ends = now[now.len() - last.len()..].iter().map(|(_, line)| line);
        let under = (last.iter().zip(ends))
            .take_while(|(old, new)| {
                moved && highest.is_some_and(|highest| old.level.max(new.level) > highest)
            })
            .count();
        for (n, (old, (_, new))) in last.iter().zip(&now[now.len() - last.len()..]).enumerate() {
            look(old, new, !free && n >= under);
        }
    }

    /// Every place a caret can be at.
    fn places(text: &Text) -> Vec<Spot> {
        let mut found = Vec::new();
        for (line, held) in text.lines.iter().enumerate() {
            for (leaf, held) in held.leaves.iter().enumerate() {
                let letters = held.text.grapheme_indices(true).map(|(at, _)| at);
                let mut at: Vec<usize> = letters
                    .chain([held.text.len()])
                    .map(|at| held.nearest(at))
                    .collect();
                at.dedup();
                found.extend(at.into_iter().map(|at| Spot { line, leaf, at }));
            }
        }
        found
    }

    fn solid(text: &str) -> String {
        text.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Whether the letters of `some` are all in `all`, in their order.
    fn are_in(some: &str, all: &str) -> bool {
        let mut all = all.chars();
        some.chars().all(|c| all.any(|other| other == c))
    }

    /// What a step may take out: where, the letters there that stay, and all that stays when no
    /// mark is beside what goes.
    struct Reach {
        at: Range<usize>,
        stays: String,
        exactly: Option<String>,
    }

    /// What taking the letters `cut` of some leaves may take: them, and the marks around them.
    fn reach(text: &Text, cuts: &[(Spot, usize)]) -> Reach {
        let (first, last) = (cuts[0], cuts[cuts.len() - 1]);
        let ends = |spot: Spot, end| {
            let leaf = text.leaf(spot).unwrap();
            let mut at = leaf.written(spot.at)..leaf.written(end);
            let mut bare = true;
            for inline in &leaf.inlines {
                if inline.drawn.start <= end && spot.at <= inline.drawn.end {
                    at.start = at.start.min(inline.outer.start);
                    at.end = at.end.max(inline.outer.end);
                    bare = false;
                }
            }
            (at, bare)
        };
        let bare = cuts.iter().all(|(spot, end)| ends(*spot, *end).1);
        let at = ends(first.0, first.1).0.start..ends(last.0, last.1).0.end;
        // The bytes that go: the letters chosen, and what parts two passages made one.
        let mut goes = vec![false; at.len()];
        let mut go = |range: Range<usize>| {
            for byte in range.start.max(at.start)..range.end.min(at.end) {
                goes[byte - at.start] = true;
            }
        };
        let mut stays = String::new();
        for (spot, end) in cuts {
            for seg in &text.leaf(*spot).unwrap().segs {
                let (from, to) = (spot.at.max(seg.drawn.start), (*end).min(seg.drawn.end));
                if from < to && seg.whole {
                    go(seg.source.clone());
                } else if from < to {
                    let at = |drawn: usize| seg.source.start + (drawn - seg.drawn.start);
                    go(at(from)..at(to));
                }
            }
        }
        let (one, other) = (&text.lines[first.0.line], &text.lines[last.0.line]);
        if cuts.len() > 1 && one.joins() && other.joins() {
            let (a, b) = (text.leaf(first.0).unwrap(), text.leaf(last.0).unwrap());
            go(a.source.end..b.source.start);
        }
        for (n, (spot, end)) in cuts.iter().enumerate() {
            let leaf = text.leaf(*spot).unwrap();
            for seg in leaf.segs.iter().filter(|seg| !seg.whole) {
                let mut keep = |from: usize, to: usize| {
                    let (from, to) = (from.max(seg.drawn.start), to.min(seg.drawn.end));
                    if from < to {
                        let source = seg.source.start + (from - seg.drawn.start)
                            ..seg.source.start + (to - seg.drawn.start);
                        if at.start <= source.start && source.end <= at.end {
                            stays.push_str(&text.source[source]);
                        }
                    }
                };
                // Before what is chosen of the first, after what is of the last.
                if n == 0 {
                    keep(0, spot.at);
                }
                if n + 1 == cuts.len() {
                    keep(*end, leaf.text.len());
                }
            }
        }
        let bytes = text.source.as_bytes()[at.clone()].iter();
        let left: Vec<u8> = (bytes.zip(&goes))
            .filter(|(_, goes)| !**goes)
            .map(|(byte, _)| *byte)
            .collect();
        Reach {
            at,
            stays,
            exactly: bare.then(|| String::from_utf8(left).unwrap()),
        }
    }

    /// Nothing went but what `reach` says, to the byte.
    fn only_goes(before: &Text, after: &Text, reach: &Reach, what: &str) {
        let (was, now) = (&before.source, &after.source);
        let said = format!(
            "{what} at {} of {was:?} made {now:?} ({:?})",
            before.caret, after.mended
        );
        let kind = before.lines[before.spot(before.caret).line].kind;
        let other = before.lines[before.spot(before.anchor).line].kind;
        let raw = [kind, other].contains(&PassageKind::Raw) && was == now;
        if raw {
            // The end of a comment holds all that is after it out of it.
            return;
        }
        // A line of code left with no letter has no blank either.
        let line = kind == PassageKind::Code && !now.starts_with(&was[..reach.at.start]);
        if after.mended.is_some() || line {
            // Its blanks, the marks of its line, or a bar, were changed too.
            let bare = |text: &str| solid(text).replace(['>', '|', '\\', '`', '~'], "");
            let start = bare(&was[..reach.at.start]);
            let end = bare(&was[reach.at.end..]);
            let all = bare(now);
            assert!(all.len() >= start.len() + end.len(), "{said}");
            assert!(all.starts_with(&start) && all.ends_with(&end), "{said}");
            let middle = &all[start.len()..all.len() - end.len()];
            assert!(are_in(middle, &bare(&was[reach.at.clone()])), "{said}");
            assert!(are_in(&bare(&reach.stays), middle), "{said}");
            return;
        }
        let (start, end) = (&was[..reach.at.start], &was[reach.at.end..]);
        assert!(now.starts_with(start), "before it, {said}");
        assert!(
            now.len() >= start.len() + end.len() && now.ends_with(end),
            "after it, {said}"
        );
        let middle = &now[start.len()..now.len() - end.len()];
        if let Some(exactly) = &reach.exactly {
            let line = before.spot(before.caret).line;
            match before.lines[line].kind {
                // A line of code joined to an empty one keeps what holds it.
                PassageKind::Code => {
                    let code = |text: &str| text.replace(held, "");
                    assert_eq!(code(middle), code(exactly), "{said}");
                }
                // One that had no blank after its mark has it now.
                PassageKind::Item => assert_eq!(middle.trim(), exactly.trim(), "{said}"),
                _ => assert_eq!(middle, exactly, "{said}"),
            }
        }
        assert!(
            are_in(&solid(middle), &solid(&was[reach.at.clone()])),
            "something new, {said}"
        );
        assert!(are_in(&solid(&reach.stays), &solid(middle)), "{said}");
    }

    /// Takes something out by a key, or what is selected, and looks at all that went.
    fn takes_out(text: &mut Text, forth: bool, word: bool) {
        let before = text.clone();
        let what = match (text.has_selection(), forth) {
            (true, _) => "a selection",
            (false, true) => "delete",
            (false, false) => "backspace",
        };
        let spot = text.spot(text.caret);
        let leaf = text.leaf(spot).unwrap().clone();
        let mut spots = text.ends();
        if !text.has_selection() && forth {
            spots.1.at = match spot.at < leaf.text.len() {
                true => leaf.after(spot.at, word),
                false => spot.at,
            };
        } else if !text.has_selection() && spot.at > 0 {
            spots.0.at = leaf.before(spot.at, word);
        }
        let back = !forth && !text.has_selection() && text.clone().step_back();
        match forth {
            true => text.forward(word),
            false => text.backspace(word),
        }
        whole(text);
        let (from, to) = (spots.0.min(spots.1).line, spots.0.max(spots.1).line);
        let own = &before.lines[from];
        let marked = own.kind == PassageKind::Item
            || matches!(own.kind, PassageKind::Title(_))
                && before.source[own.source.start..].starts_with('#');
        let (edited, moved) = match () {
            _ if back => (from.saturating_sub(1)..=to, true),
            _ if spots.0 != spots.1 => (from..=to, from != to),
            _ if forth => (from..=to + 1, true),
            _ if marked => (from..=to, true),
            _ => (from.saturating_sub(1)..=to, true),
        };
        others(&before, text, edited.clone(), moved, what);
        if back {
            return left(text, what);
        }
        let tail = |line: &Line| {
            matches!(line.kind, PassageKind::Title(_))
                && line.leaves[0].source.end < line.source.end
        };
        let of = |line: usize| before.lines.get(line).is_some_and(tail);
        if spots.0.line != spots.1.line && (of(from) || of(to))
            || spots.0 == spots.1 && (of(*edited.start()) || of(*edited.end()))
        {
            // The line under a title goes with the title, or stays under it.
            let title = |text: &str| solid(text).replace(['=', '-', '#', '>'], "");
            let said = format!("{what} of {:?} made {:?}", before.source, text.source);
            assert!(
                are_in(&title(&text.source), &title(&before.source)),
                "{said}"
            );
            return left(text, what);
        }
        if spots.0 != spots.1 {
            let reach = reach(&before, &before.in_leaves(spots.0, spots.1));
            only_goes(&before, text, &reach, what);
        } else {
            // Between two passages: what parts them, or the mark of the second.
            let at = match forth {
                true => {
                    let next = before.lines.get(spot.line + 1);
                    let end = next.map_or(leaf.source.end, |next| match next.leaves.first() {
                        Some(leaf) => leaf.source.start,
                        None => next.source.end,
                    });
                    leaf.source.end.min(before.caret)..end.max(leaf.source.end)
                }
                false => {
                    let line = &before.lines[spot.line];
                    let own = line_start(&before.source, line.source.start);
                    let last = spot.line.checked_sub(1).map(|last| &before.lines[last]);
                    let from = match (line.kind, last) {
                        (PassageKind::Item, _) | (_, None) => own,
                        (_, Some(last)) => match last.leaves.last() {
                            Some(leaf) => leaf.source.end.min(own),
                            None => line_start(&before.source, last.source.start),
                        },
                    };
                    from..leaf.source.start
                }
            };
            // An item that is one no longer is parted from the next by a line of its own.
            let own = &before.source[leaf.source.clone()];
            let after = &before.source[at.end.max(leaf.source.end)..];
            let said = format!("{what} of {:?} made {:?}", before.source, text.source);
            let start = &before.source[..at.start];
            let starts = match text.mended {
                Some(_) => solid(&text.source).starts_with(&solid(start)),
                None => text.source.starts_with(start),
            };
            assert!(starts, "{said}");
            // What was under an item that is one no longer may be less indented.
            let ends = text.source.ends_with(after) || solid(&text.source).ends_with(&solid(after));
            assert!(ends, "{said}");
            assert!(forth || text.source[at.start..].contains(own), "{said}");
            let (was, now) = (solid(&before.source), solid(&text.source));
            let mut letters: Vec<char> = was.chars().collect();
            // The mark of a quote is on each of its lines, blank ones too.
            for c in now.chars().filter(|c| *c != '>') {
                let at = letters.iter().position(|other| *other == c);
                letters.remove(at.unwrap_or_else(|| panic!("something new, {said}")));
            }
        }
        left(text, what);
    }

    /// Once the caret leaves, nothing of the text went nor reads otherwise.
    fn left(text: &Text, what: &str) {
        let settled = text.settled();
        let said = |source: &str| -> Vec<String> {
            let lines = drawn(source).into_iter();
            lines.filter(|line| !line.trim().is_empty()).collect()
        };
        let bare = |source: &str| solid(source).replace('>', "");
        let told = format!("left after {what}: {:?} became {settled:?}", text.source);
        assert_eq!(bare(&settled), bare(&text.source), "{told}");
        assert_eq!(said(&settled), said(&text.source), "{told}");
        let mut gone = text.clone();
        gone.leave();
        gone.draw();
        assert_eq!(gone.source, settled, "{told}");
        whole(&gone);
    }

    #[derive(Clone, Copy, Debug)]
    enum Typed {
        Words(&'static str),
        Enter,
    }

    /// Types something and looks at what it is put in.
    fn puts_in(text: &mut Text, typed: Typed) {
        if text.has_selection() {
            let mut gone = text.clone();
            gone.delete();
            if gone.has_selection() {
                // It cannot go alone: the words take its place.
                let (before, (from, to)) = (text.clone(), text.ends());
                let words = if let Typed::Words(words) = typed {
                    words
                } else {
                    return;
                };
                text.insert(words);
                whole(text);
                others(
                    &before,
                    text,
                    from.line..=to.line,
                    from.line != to.line,
                    words,
                );
                let raw = before.lines[from.line].kind == PassageKind::Raw;
                assert!(
                    raw || text.source.contains(words.trim()),
                    "{:?}",
                    text.source
                );
                return left(text, words);
            }
            *text = gone;
        }
        let before = text.clone();
        let spot = text.spot(text.caret);
        let empty = text.leaf(spot).unwrap().text.is_empty();
        match typed {
            Typed::Words(words) => text.insert(words),
            Typed::Enter => text.enter(),
        }
        whole(text);
        if text.source == before.source {
            let letter = matches!(typed, Typed::Words("x" | "y" | "z"));
            let letter = letter && before.lines[spot.line].kind != PassageKind::Raw;
            assert!(
                !letter,
                "{typed:?} refused at {} of {:?}",
                before.caret, before.source
            );
            return left(text, "nothing typed");
        }
        let line = &before.lines[spot.line];
        // Enter in an item with nothing in it takes its mark.
        let moved = matches!(typed, Typed::Enter) && line.kind == PassageKind::Item && empty;
        others(
            &before,
            text,
            spot.line..=spot.line,
            moved,
            &format!("{typed:?}"),
        );
        if let Typed::Words("x" | "y" | "z") = typed {
            let letters = |text: &str| solid(text).replace(['>', '\\', '|'], "").chars().count();
            assert_eq!(
                letters(&text.source),
                letters(&before.source) + 1,
                "{typed:?} at {} of {:?} made {:?}",
                before.caret,
                before.source,
                text.source
            );
        }
        let (was, now) = (before.source.as_bytes(), text.source.as_bytes());
        let same = |(a, b): &(&u8, &u8)| a == b;
        let start = was.iter().zip(now).take_while(same).count();
        let ends = was[start..].iter().rev().zip(now[start..].iter().rev());
        let end = was.len() - ends.take_while(same).count();
        // Blanks beside the caret, and the mark of a line with nothing on it.
        let mark = |byte: &u8| empty && b">-+*.)[]xX0123456789".contains(byte);
        // Enter where a line ends takes its place, with what holds the next.
        let broken = was[start..was.len().min(end + 1)].contains(&b'\n');
        let mark = |byte: &u8| mark(byte) || broken && b">\\".contains(byte);
        let (old, new) = (solid(&before.source), solid(&text.source));
        let kept = are_in(&old, &new) || moved && are_in(&new, &old);
        assert!(
            kept && (moved || text.mended.is_some())
                || (was[start..end].iter()).all(|byte| byte.is_ascii_whitespace() || mark(byte)),
            "{typed:?} at {} of {:?} made {:?}",
            before.caret,
            before.source,
            text.source
        );
        if let Typed::Words("x") = typed
            && before.written(spot) == before.caret
            && before.lines[spot.line].kind == PassageKind::Code
        {
            let mut now = before.leaf(spot).unwrap().text.clone();
            now.insert(spot.at, 'x');
            let line = &text.lines[spot.line];
            assert_eq!(line.leaves[0].text, now, "in {:?}", text.source);
        }
        left(text, "typing");
    }

    /// Each place of a text alone, and some of the selections between two.
    fn selections(text: &Text, some: usize) -> Vec<(Spot, Spot)> {
        let places = places(text);
        let step = (places.len() / some).max(1);
        let few: Vec<Spot> = places.iter().copied().step_by(step).collect();
        let pairs = few.iter().flat_map(|a| few.iter().map(move |b| (*a, *b)));
        let alone = places.iter().map(|spot| (*spot, *spot));
        alone.chain(pairs.filter(|(a, b)| a != b)).collect()
    }

    fn selected(text: &Text, (a, b): (Spot, Spot)) -> Text {
        let mut text = text.clone();
        let (anchor, caret) = (text.written(a), text.written(b));
        text.select(anchor, caret);
        text
    }

    /// Looks at each of the texts, and says all those it fails on.
    fn on_each(look: impl Fn(&'static str)) {
        let fails = TEXTS.iter().filter(|source| {
            let look = std::panic::AssertUnwindSafe(|| look(source));
            std::panic::catch_unwind(look).is_err()
        });
        let fails: Vec<&&str> = fails.collect();
        assert!(fails.is_empty(), "fails on {fails:#?}");
    }

    #[test]
    fn nothing_is_lost_wherever_one_writes() {
        on_each(|source| {
            let untouched = new(source);
            assert_eq!(untouched.settled(), source, "untouched");
            assert!(!places(&untouched).is_empty(), "{source:?}");
            for spot in places(&untouched) {
                let at = untouched.written(spot);
                assert_eq!(untouched.spot(at), spot, "{source:?}");
            }
            for pair in selections(&untouched, 9) {
                let from = selected(&untouched, pair);
                assert_eq!(from.settled(), source, "a caret alone");
                let moment = from.moment();
                let undone = |mut text: Text| {
                    // Back, and forth.
                    let (made, after) = (text.moment(), text.source.clone());
                    text.go_back(moment.clone());
                    assert_eq!(text.source, source);
                    text.go_back(made);
                    assert_eq!(text.source, after);
                };
                for (forth, word) in [(false, false), (false, true), (true, false)] {
                    let mut text = from.clone();
                    takes_out(&mut text, forth, word);
                    undone(text);
                }
                let mut base = from.clone();
                base.delete();
                for typed in [
                    Typed::Words("x"),
                    Typed::Words(" "),
                    Typed::Words("p\nq"),
                    Typed::Enter,
                ] {
                    let mut text = base.clone();
                    puts_in(&mut text, typed);
                    undone(text);
                }
            }
        });
    }

    #[test]
    fn one_step_after_another_loses_nothing() {
        #[derive(Clone, Copy)]
        enum Key {
            Back,
            Forth,
            Put(Typed),
            /// Another text comes from outside.
            Outside,
            /// A letter composed of two.
            Compose,
        }
        use Key::{Back, Compose, Forth, Outside, Put};
        let (enter, x) = (Put(Typed::Enter), Put(Typed::Words("x")));
        let chains = [
            [Back, Back, Back],
            [Back, Back, x],
            [Back, enter, x],
            [Back, enter, enter],
            [Forth, enter, x],
            [Forth, Back, enter],
            [enter, enter, x],
            [enter, Outside, x],
            [Back, Outside, x],
            [Compose, Outside, Back],
            [enter, Compose, Back],
            [Back, Back, Compose],
        ];
        on_each(|source| {
            let untouched = new(source);
            for pair in selections(&untouched, 5) {
                for chain in &chains {
                    let mut text = selected(&untouched, pair);
                    for step in chain {
                        match step {
                            Back => takes_out(&mut text, false, false),
                            Forth => takes_out(&mut text, true, false),
                            Put(typed) => {
                                if text.has_selection() {
                                    takes_out(&mut text, false, false);
                                }
                                puts_in(&mut text, *typed);
                            }
                            Outside => {
                                let other = format!("Zero\n\n{}", text.settled());
                                text.set(&other);
                                whole(&text);
                                assert_eq!(text.settled(), other);
                                left(&text, "another text");
                            }
                            Compose => {
                                if text.has_selection() {
                                    takes_out(&mut text, false, false);
                                }
                                for words in ["y", "z"] {
                                    puts_in(&mut text, Typed::Words(words));
                                    let caret = text.caret;
                                    text.select(caret - 1, caret);
                                }
                                takes_out(&mut text, false, false);
                                puts_in(&mut text, Typed::Words("x"));
                            }
                        }
                    }
                }
            }
        });
    }

    /// The start and the end of each leaf, and somewhere in it.
    fn some_places(text: &Text) -> Vec<Spot> {
        let some = |spot: &Spot| {
            let long = text.leaf(*spot).unwrap().text.len();
            spot.at == 0
                || spot.at == long
                || spot.at == text.leaf(*spot).unwrap().nearest(long / 2)
        };
        places(text).into_iter().filter(some).collect()
    }

    #[test]
    fn whatever_is_typed_the_other_passages_read_as_they_did() {
        on_each(|source| {
            let untouched = new(source);
            for spot in some_places(&untouched) {
                for (words, first) in
                    (TYPED.iter()).flat_map(|words| [(words, false), (words, true)])
                {
                    let mut text = selected(&untouched, (spot, spot));
                    if first {
                        // On a line of its own.
                        puts_in(&mut text, Typed::Enter);
                    }
                    for letter in words.chars() {
                        let before = text.clone();
                        let line = text.spot(text.caret).line;
                        text.insert(&letter.to_string());
                        whole(&text);
                        others(&before, &text, line..=line, false, words);
                    }
                    left(&text, words);
                    text.enter();
                    whole(&text);
                }
            }
        });
    }

    #[test]
    fn whatever_is_pasted_the_other_passages_read_as_they_did() {
        on_each(|source| {
            let untouched = new(source);
            for spot in some_places(&untouched) {
                for (words, first) in
                    (PASTED.iter()).flat_map(|words| [(words, false), (words, true)])
                {
                    let mut text = selected(&untouched, (spot, spot));
                    if first {
                        puts_in(&mut text, Typed::Enter);
                    }
                    let before = text.clone();
                    let line = text.spot(text.caret).line;
                    text.paste(&Copied {
                        words: (*words).to_owned(),
                        ..Copied::default()
                    });
                    whole(&text);
                    others(&before, &text, line..=line, false, words);
                    left(&text, words);
                }
            }
        });
    }

    /// The text after some keys: `<` is Backspace, `/` Enter.
    fn keys(source: &str, keys: &str) -> String {
        let mut text = text(source);
        for key in keys.chars() {
            match key {
                '<' => text.backspace(false),
                '/' => text.enter(),
                key => text.insert(&key.to_string()),
            }
            whole(&text);
            println!("{key:?}: {:?} {:?}", shown(&text), text.mended);
        }
        let said = shown(&text);
        println!("{source:?} after {keys:?}: {said:?}");
        said
    }

    #[test]
    fn code_whose_lines_end_as_windows_ends_them_loses_a_letter_at_a_time() {
        assert_eq!(
            keys("```\r\nlet a = 1;|\r\nlet b = 2;\r\n```\r\n", "<"),
            "```\r\nlet a = 1|\r\nlet b = 2;\r\n```\r\n"
        );
        assert_eq!(drawn("```\r\na\r\nb\r\n```\r\n"), ["a\nb"]);
        assert_eq!(drawn("One\r\ntwo\r\n"), ["One two"]);
    }

    #[test]
    fn code_with_a_tab_its_item_takes_a_part_of_loses_a_letter_at_a_time() {
        assert_eq!(keys("- ```\n\tone|\n  ```\n", "<"), "- ```\n\ton|\n  ```\n");
        assert_eq!(
            keys("- ```\n\t|one\n  ```\n", "x"),
            "- ```\n\tx|one\n  ```\n"
        );
    }

    #[test]
    fn the_first_item_of_a_list_right_under_its_text_leaves_it_as_it_is() {
        for (source, over) in [
            ("Intro:\n- a|\n- b\n", "Intro:"),
            ("Intro:\n* a|\n* b\n", "Intro:"),
            ("- Intro\n  - a|\n  - b\n", "Intro"),
        ] {
            for times in ["<", "<<", "<<<"] {
                let made = keys(source, times).replace('|', "");
                let lines = Read::of(&made, None).lines;
                assert_eq!(lines[0].leaves[0].text, over, "{times} made {made:?}");
                assert!(!matches!(lines[0].kind, PassageKind::Title(_)), "{made:?}");
                assert_eq!(lines.last().unwrap().leaves[0].text, "b", "{made:?}");
            }
        }
    }

    #[test]
    fn what_is_joined_to_a_title_stays_over_its_line() {
        assert_eq!(
            keys("---\ntitle: a\n---\n\nT|\n\nNext\n", "<<"),
            "---\ntitle: a|\n---\n\nNext\n"
        );
        assert_eq!(keys("Title\n=====\n\nT|\n", "<<"), "Title|\n=====\n");
        assert_eq!(keys("Title\n=====\n\n|T\n", "<"), "Title|T\n=====\n");
        assert_eq!(keys("### a ###\n\nT|\n", "<<"), "### a| ###\n");
    }

    #[test]
    fn a_text_the_parser_cannot_read_is_shown_as_it_is() {
        // Lists of both kinds, one in the other, which it panics on.
        for source in TEXTS {
            for list in ["1. a\n- b\n  1. c\n- d\n", "- a\n1. b\n"] {
                let text = new(&format!("{source}{list}"));
                assert!(!text.lines.is_empty());
            }
        }
    }

    #[test]
    fn a_block_of_code_is_opened_and_closed_by_typing() {
        let after = "\n\nNext\n\n```\nlet a;\n```\n";
        let made = keys(&format!("One|{after}"), "/```sh/a/```x");
        let made = made.replace('|', "");
        assert_eq!(
            drawn(&made),
            ["One", "a", "x", "Next", "let a;"],
            "{made:?}"
        );
        assert!(made.ends_with(after), "{made:?}");
        // With nothing after it.
        let made = keys("One|\n", "/```/a/```x").replace('|', "");
        assert_eq!(drawn(&made), ["One", "a", "x"], "{made:?}");
        // The fence goes as it came.
        let made = keys("One|\n\nNext\n", "/```<<<").replace('|', "");
        assert_eq!(drawn(&made), ["One", "Next"], "{made:?}");
    }

    #[test]
    fn a_fence_too_far_in_to_close_is_a_line_as_another() {
        for key in [" ", "/", "x"] {
            let made = keys("```\na\n    ```  |", key).replace('|', "");
            assert_eq!(drawn(&made).len(), 1, "{made:?}");
        }
    }

    #[test]
    fn a_link_with_no_words_stays_beside_what_goes() {
        assert_eq!(keys("a|[](u)b\n", "<"), "|[](u)b\n");
        assert_eq!(
            after_it("a|[](u)b\n", |text| text.forward(false)),
            "a|[](u)\n"
        );
        assert_eq!(after_it("^a[](u)b|\n", |text| text.insert("x")), "x|\n");
    }

    #[test]
    fn what_is_under_an_item_is_what_it_was_once_its_mark_went() {
        for (source, left) in [
            ("- |a\n    - b\n    - c\n", vec!["a", "b", "c"]),
            ("- |a\n\t- b\n", vec!["a", "b"]),
            ("- |a\r\n- b\r\n", vec!["a", "b"]),
            ("- |a\n\n  b\n", vec!["a", "b"]),
        ] {
            let made = keys(source, "<").replace('|', "");
            assert_eq!(drawn(&made), left, "{made:?}");
            let lines = Read::of(&made, None).lines;
            assert!(
                lines.iter().all(|line| line.kind != PassageKind::Code),
                "{made:?}"
            );
        }
    }

    #[test]
    fn a_letter_before_what_an_item_starts_with_leaves_it() {
        for (source, kind) in [
            ("- ```\n  code\n  ```\n", PassageKind::Code),
            ("- # T\n", PassageKind::Title(1)),
            ("-\t# T\n", PassageKind::Title(1)),
            ("> - # T\n", PassageKind::Title(1)),
        ] {
            let mut text = new(source);
            text.insert("x");
            whole(&text);
            assert_eq!(text.lines[0].leaves[0].text, "x", "{:?}", text.source);
            assert_eq!(text.lines[1].kind, kind, "{:?}", text.source);
            text.backspace(false);
            assert_eq!(text.source, source);
        }
    }

    #[test]
    fn a_letter_at_the_start_of_a_line_of_a_quote_is_in_it() {
        assert_eq!(keys("> a  \n> |b\n", "x"), "> a  \n> x|b\n");
        assert_eq!(keys("> a\\\n> |b\n", "x"), "> a\\\n> x|b\n");
        assert_eq!(drawn("> a\n> \\> b\n"), ["a > b"]);
        let mut text = new("> a\n> \\> b\n");
        text.select(6, 6);
        text.forward(false);
        assert_eq!(text.source, "> a\n>  b\n");
    }

    #[test]
    fn another_text_leaves_the_caret_on_its_empty_line() {
        let mut text = text("One|\n\nTwo\n");
        text.enter();
        text.set("Zero\n\nOne\n\nTwo\n");
        whole(&text);
        assert_eq!(text.settled(), "Zero\n\nOne\n\nTwo\n");
        text.insert("x");
        assert_eq!(text.source, "Zero\n\nOne\n\nx\n\nTwo\n");
    }

    #[test]
    fn marks_that_end_together_keep_their_blank_out_of_them_once() {
        assert_eq!(keys("***a b|***\n", "<"), "***a*** |\n");
        assert_eq!(
            after_it("a|&#10;b c\nd\n", |text| text.forward(false)),
            "a|b c\nd\n"
        );
    }

    #[test]
    fn what_was_typed_taken_out_gives_the_text_back() {
        let (enter, x) = (Typed::Enter, Typed::Words("x"));
        let acts: [(&[Typed], usize); 7] = [
            (&[x], 1),
            (&[Typed::Words(" ")], 1),
            (&[Typed::Words("p\nq")], 3),
            (&[enter], 1),
            (&[enter, enter], 2),
            (&[enter, x], 2),
            (&[enter, enter, x], 3),
        ];
        on_each(|source| {
            let untouched = new(source);
            for pair in selections(&untouched, 5) {
                let mut base = selected(&untouched, pair);
                base.delete();
                if base.written(base.spot(base.caret)) != base.caret {
                    // Beside marks with nothing between them: what is typed is not in them.
                    continue;
                }
                for (typed, keys) in acts {
                    let line = &base.lines[base.spot(base.caret).line];
                    if keys == 3 && typed.len() == 1 && line.kind != PassageKind::Code {
                        // In a paragraph, a line that goes on is one with the one before.
                        continue;
                    }
                    let mut text = base.clone();
                    for typed in typed {
                        puts_in(&mut text, *typed);
                    }
                    let mut mended = vec![text.mended];
                    let mut seen = vec![text.settled()];
                    for _ in 0..keys {
                        text.backspace(false);
                        whole(&text);
                        mended.push(text.mended);
                        seen.push(text.settled());
                    }
                    // What was mended may have a longer fence, or a blank line more.
                    let as_it_was = mended.iter().any(Option::is_some)
                        && seen
                            .iter()
                            .any(|seen| drawn(seen) == drawn(&base.settled()));
                    assert!(
                        as_it_was || seen.contains(&base.settled()),
                        "{typed:?} at {} of {:?}: {seen:?} {mended:?}",
                        base.caret,
                        base.source
                    );
                }
            }
        });
    }

    #[test]
    fn what_is_cut_and_put_back_gives_the_text_back() {
        on_each(|source| {
            let untouched = new(source);
            for (a, b) in selections(&untouched, 9) {
                let (from, to) = (a.min(b), a.max(b));
                let (first, last) = (&untouched.lines[from.line], &untouched.lines[to.line]);
                let one = (from.line, from.leaf) == (to.line, to.leaf);
                // The words of cells and of code are put back as words; marks cut in two are
                // two pairs of marks.
                let joined = first.joins() && last.joins();
                let row = matches!(first.kind, PassageKind::Row { .. });
                let marked = row && !untouched.leaf(from).unwrap().inlines.is_empty();
                // Nor is a title one of several lines.
                let title = !one && matches!(first.kind, PassageKind::Title(_));
                let cells = !one && !joined || marked || title;
                let halves = [from, to].iter().any(|spot| {
                    let leaf = untouched.leaf(*spot).unwrap();
                    let in_it = |drawn: &Range<usize>| drawn.start < spot.at && spot.at < drawn.end;
                    leaf.inlines.iter().any(|inline| in_it(&inline.drawn))
                });
                if from == to || cells || halves {
                    continue;
                }
                let mut text = selected(&untouched, (a, b));
                let copied = text.copied();
                text.delete();
                text.paste(&copied);
                whole(&text);
                assert_eq!(text.source, source, "{from:?} to {to:?}, {copied:?}");
            }
        });
    }

    #[test]
    fn an_emptied_line_is_nothing_more_than_what_went() {
        let keys = |source: &str, keys: &str| {
            let mut text = text(source);
            for key in keys.chars() {
                match key {
                    '<' => text.backspace(false),
                    '/' => text.enter(),
                    key => text.insert(&key.to_string()),
                }
                whole(&text);
            }
            (shown(&text), text.settled())
        };
        // Taken out with what parted it, never with a letter of the next.
        let (_, settled) = keys("One\n\n---\n\nT|\n\nNext words\n", "<<");
        assert!(settled.ends_with("\n\nNext words\n"), "{settled:?}");
        assert_eq!(keys("> T|\n", "<<").0, "|\n");
        let (_, settled) = keys("> One\n>\n> T|\n>\n> Next\n", "<");
        assert_eq!(drawn(&settled), ["One", "Next"], "{settled:?}");
        let (_, settled) = keys("> ```\n> code\n> ```\n> T|\n", "</x");
        assert!(settled.starts_with("> ```\n> code\n> ```\n"), "{settled:?}");
        assert_eq!(drawn(&settled), ["code", "x"], "{settled:?}");
    }

    #[test]
    fn a_fence_put_in_a_block_of_code_does_not_close_it() {
        let put = |source: &str, words: &str| after_it(source, |text| text.insert(words));
        assert_eq!(
            put("```sh\na|\n```\n\nTwo\n", "\n```\nb"),
            "````sh\na\n```\nb|\n````\n\nTwo\n"
        );
        assert_eq!(
            put("> ~~~\n> a|\n> ~~~\n", "\n~~~~"),
            "> ~~~~~\n> a\n> ~~~~|\n> ~~~~~\n"
        );
        // Another mark, or one inside a line, closes nothing.
        assert_eq!(put("```\na|\n```\n", "\n~~~"), "```\na\n~~~|\n```\n");
        assert_eq!(put("```\na|\n```\n", " ```"), "```\na ```|\n```\n");
    }

    #[test]
    fn a_bar_put_in_a_cell_stays_in_it() {
        for words in ["a|b", "a\\|b", "a\\", "\\\\|"] {
            let mut table = new("|c|d|\n|---|---|\n|e|f|\n");
            table.select(2, 2);
            table.insert(words);
            whole(&table);
            let row = &table.lines[0];
            assert_eq!(row.leaves.len(), 2, "{:?}", table.source);
            assert_eq!(
                row.leaves[0].text,
                format!("c{words}"),
                "{:?}",
                table.source
            );
            assert_eq!(row.leaves[1].text, "d");
        }
        // One after the other, as they are typed.
        let mut table = new("| c | d |\n|---|---|\n");
        table.select(3, 3);
        table.insert("\\");
        table.insert("|");
        assert_eq!(table.lines[0].leaves[0].text, "c\\|", "{:?}", table.source);
    }

    #[test]
    fn all_of_a_text_is_replaced_whatever_it_starts_with() {
        for source in TEXTS {
            let mut text = new(source);
            text.select_all();
            assert_eq!(text.copied().markdown.as_deref(), Some(*source));
            text.insert("x");
            whole(&text);
            assert_eq!(text.source, "x");
        }
    }

    #[test]
    fn each_passage_is_a_line_and_each_letter_knows_where_it_is_written() {
        let found = Read::of(NOTE, None).lines;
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
        for source in TEXTS {
            for leaf in Read::of(source, None)
                .lines
                .iter()
                .flat_map(|line| &line.leaves)
            {
                for seg in leaf.segs.iter().filter(|seg| !seg.whole) {
                    assert_eq!(leaf.text[seg.drawn.clone()], source[seg.source.clone()]);
                }
            }
        }
        assert_eq!(drawn("a &amp; b &copy; &#33;\n"), ["a & b © !"]);
        assert_eq!(drawn("`` a ` b ``\n"), ["a ` b"]);
    }

    #[test]
    fn a_picture_and_a_link_drawn_whole_are_one_step() {
        let mut text = text("a |![a picture](a.png) b\n");
        let spot = text.spot(text.caret);
        let leaf = text.leaf(spot).unwrap();
        assert_eq!(leaf.after(2, false), 11);
        assert_eq!(leaf.before(11, false), 2);
        let mono: Mono = Rc::new(|words: &str| words.starts_with('#'));
        text = Text::new("See [#12](https://a.test/12).\n", Some(mono));
        let leaf = &text.lines[0].leaves[0];
        assert_eq!(leaf.after(4, false), 7);
        assert!(leaf.styles[0].1.mono);
        text.select(29, 29);
        text.backspace(false);
        text.backspace(false);
        assert_eq!(text.source, "See \n");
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
        let mut table = new("| a | b |\n|---|---|\n");
        table.select(3, 3);
        table.insert("|\nc");
        assert_eq!(table.source, "| a\\| c | b |\n|---|---|\n");
        assert_eq!(typed("^One| two\n", "A"), "A| two\n");
        // In code, what holds it starts each new line.
        assert_eq!(
            typed("- One\n\n  ```\n  a|\n  ```\n", "\nb"),
            "- One\n\n  ```\n  a\n  b|\n  ```\n"
        );
        assert_eq!(
            typed("> ```\n> a|\n> ```\n", "\nb"),
            "> ```\n> a\n> b|\n> ```\n"
        );
        assert_eq!(typed("    a|\n", "\nb"), "    a\n    b|\n");
    }

    #[test]
    fn a_blank_typed_at_an_end_is_drawn_until_the_next_word() {
        let mut text = text("One|\n\nTwo\n");
        text.insert(" ");
        assert_eq!(text.lines[0].leaves[0].text, "One ");
        assert_eq!(text.spot(text.caret).at, 4);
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
        assert_eq!(entered("**one| two**\n"), "**one**\n\n|**two**\n");
        assert_eq!(entered("```\na|\n```\n"), "```\na\n|\n```\n");
        let out = after_it("> One|\n", |text| {
            text.enter();
            text.enter();
        });
        assert_eq!(out, "> One\n\n|\n");
        // What is typed there is a passage.
        let mut text = text("One|\n\nTwo\n");
        text.enter();
        assert_eq!((text.lines.len(), text.empty), (3, Some(1)));
        assert_eq!(text.settled(), "One\n\nTwo\n");
        assert_eq!(text.passages().count(), 2);
        let second = text.passages().nth(1).unwrap().1;
        assert_eq!(&text.settled()[second], "Two");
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
        assert_eq!(taken("> |One\n"), "|One\n");
        assert_eq!(taken("One\n\n---\n\n|Two\n"), "One\n\n|Two\n");
        // Never into code: the caret goes there.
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
        let mut table = new("| aa | bb |\n|---|---|\n| cc | dd |\n");
        table.select(3, 25);
        table.delete();
        assert_eq!(table.source, "| a |  |\n|---|---|\n| c | dd |\n");
    }

    #[test]
    fn what_is_cut_is_put_back_with_its_marks() {
        let copied = |source: &str| text(source).copied();
        assert_eq!(copied("a **^b c**\n\n- d|e\n").words, "b c\nd");
        for source in [
            "a ^**b** [c](https://a.test) d| e\n",
            "One ^two\n\n- a **b**\n- c\n\n> d| e\n",
            "a ![p](a.png)^ b | c\n",
        ] {
            let mut text = text(source);
            let before = text.source.clone();
            let copied = text.copied();
            text.delete();
            text.paste(&copied);
            whole(&text);
            assert_eq!(text.source, before);
        }
        // Somewhere else, a passage keeps its mark.
        let copied = text("- ^One\n- **Two|**\n").copied();
        let mut other = text("A|\n");
        other.enter();
        other.paste(&copied);
        assert_eq!(other.source, "A\n\n- One\n- **Two**\n");
    }

    #[test]
    fn another_text_keeps_the_caret_in_its_passage() {
        let mut text = text("One\n\nTw|o\n\nThree\n");
        text.set("Zero\n\nOne\n\nTwo\n\nThree\n");
        assert_eq!(shown(&text), "Zero\n\nOne\n\nTw|o\n\nThree\n");
        text.set("One\n");
        assert_eq!(text.spot(text.caret).line, 0);
        text.set("");
        text.insert("x");
        assert_eq!(text.source, "x");
    }
}
