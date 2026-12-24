//! A text cut with an ellipsis says itself whole: the tooltip of [`tipped`], shown only when the
//! text really is cut, so that a text that fits has none.
//!
//! GPUI lays out the element and clips its text, but never says whether it did. A probe, an
//! empty canvas laid over the element, shapes the whole text in the element's own font once the
//! frame is laid out and compares it with the room it has (its width less its horizontal
//! padding). The answer is kept for the next frame,
//! so the tooltip comes one frame after the text got cut (or whole again), which a pointer
//! resting for [`TOOLTIP`](crate::motion::TOOLTIP) never sees.
//!
//! [`CutText`] keeps both ends of a text that has no room, cutting its middle, or breaks it over
//! two lines at a separator.

use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, DefiniteLength, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, Stateful, Styled, TestSupportExt, Window,
    canvas, div, px,
};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::a11y::Says as _;
use crate::button::tipped;
use crate::ids::part;

/// What the probe saw the last time the element was laid out.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Seen {
    pub(crate) cut: bool,
    height: Pixels,
}

/// `element`, a one-line text clipped by its frame (`overflow_hidden` and `text_ellipsis`), with `text` for its tooltip when `text` is wider than the element. It
/// needs an id; the tooltip is `<id>-tooltip`.
pub fn tipped_when_cut(
    element: Stateful<Div>,
    text: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let text: SharedString = text.into();
    let (element, now) = probed(element, text.clone(), window, cx);
    if now.cut {
        tipped(element, text, now.height.into(), window, cx).into_any_element()
    } else {
        element.test_support().into_any_element()
    }
}

/// `element` with the probe of [`tipped_when_cut`] on it, and what it saw in the last frame: for
/// a text whose tooltip is another element's.
pub(crate) fn probed(
    mut element: Stateful<Div>,
    text: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, Seen) {
    let id = element
        .interactivity()
        .element_id
        .clone()
        .expect("an element with a tooltip has an id");
    // The probe covers the padding box: the text's room is what the padding leaves.
    let padding = element.style().padding.clone();
    let key = ElementId::NamedChild(Arc::new(id), "cut".into());
    let seen = window.use_keyed_state(key, cx, |_, _| Seen::default());
    let now = *seen.read(cx);
    let probe = {
        let seen = seen.clone();
        canvas(
            move |bounds, window, cx| {
                let style = window.text_style();
                let font_size = style.font_size.to_pixels(window.rem_size());
                // Shaping takes one line: a text with breaks is measured by its first.
                let line =
                    SharedString::from(text.split('\n').next().unwrap_or_default().to_owned());
                let whole = window
                    .text_system()
                    .shape_line(line.clone(), font_size, &[style.to_run(line.len())], None)
                    .width;
                let rem = window.rem_size();
                let pad = |side: Option<DefiniteLength>| match side {
                    Some(DefiniteLength::Absolute(length)) => length.to_pixels(rem),
                    _ => px(0.),
                };
                let room = bounds.size.width - pad(padding.left) - pad(padding.right);
                let found = Seen {
                    // Half a pixel of rounding is not a cut.
                    cut: whole > room + px(0.5),
                    height: bounds.size.height,
                };
                if *seen.read(cx) != found {
                    seen.update(cx, |seen, cx| {
                        *seen = found;
                        cx.notify();
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    };
    (element.relative().child(probe), now)
}

/// What a text that has no room is broken after, onto its second line.
const SEPARATORS: [char; 5] = ['_', '-', '.', '/', ' '];

/// A text that keeps its two ends when it has no room: its middle is cut with an ellipsis
/// (`A very long na…er_08`), or what precedes a part at its end that is always kept
/// ([`keep`](Self::keep)), as many letters as fit and never in the middle of a grapheme. It is
/// whole again when there is room, and said whole in a tooltip, `<id>-tooltip`, while it is cut.
/// It is drawn in the face and ink of what it is in, takes the width the whole text would, up to
/// the room there is, and its label is always the whole text. What it shows is `<id>-shown`, and
/// `<id>-second` for a second line.
///
/// Like [`tipped_when_cut`], it learns its room as it is drawn: it is cut from its second frame.
#[derive(IntoElement)]
pub struct CutText {
    id: ElementId,
    text: SharedString,
    keep: Option<SharedString>,
    two_lines: bool,
    said: bool,
}

impl CutText {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            keep: None,
            two_lines: false,
            said: false,
        }
    }

    /// `end`, when the text ends with it, is never cut: the cut comes before it. When even it
    /// has no room, the middle is cut.
    pub fn keep(mut self, end: impl Into<SharedString>) -> Self {
        self.keep = Some(end.into());
        self
    }

    /// Broken over two lines at a separator (`_`, `-`, `.`, `/`, a space) when one has no room;
    /// only what two lines cannot hold is cut, in the second.
    pub fn two_lines(mut self) -> Self {
        self.two_lines = true;
        self
    }

    /// What it is in already says the text to a client, which is not told it twice.
    pub(crate) fn said(mut self) -> Self {
        self.said = true;
        self
    }
}

/// What a [`CutText`] shows in the room it has.
#[derive(Clone, Default, PartialEq, Debug)]
struct Fitted {
    first: String,
    second: Option<String>,
    cut: bool,
}

/// `text` in lines no wider than `fits` allows.
fn fitted(text: &str, keep: Option<&str>, two: bool, fits: &dyn Fn(&str) -> bool) -> Fitted {
    let one = |first: String, cut| Fitted {
        first,
        second: None,
        cut,
    };
    if fits(text) {
        return one(text.to_owned(), false);
    }
    if !two {
        return one(cut_middle(text, keep, fits), true);
    }
    // Where the second line may start, the latest first.
    let breaks: Vec<usize> = text
        .char_indices()
        .filter(|(_, c)| SEPARATORS.contains(c))
        .map(|(at, c)| at + c.len_utf8())
        .filter(|at| *at < text.len())
        .rev()
        .collect();
    let first_fits = |at: &usize| fits(text[..*at].trim_end());
    let both = |at: &usize| first_fits(at) && fits(&text[*at..]);
    if let Some(at) = breaks.iter().copied().find(both) {
        return Fitted {
            first: text[..at].trim_end().to_owned(),
            second: Some(text[at..].to_owned()),
            cut: false,
        };
    }
    // Two lines do not hold it: the first is filled, the second cut.
    let at = breaks.iter().copied().find(first_fits).unwrap_or_else(|| {
        text.grapheme_indices(true)
            .map(|(at, grapheme)| at + grapheme.len())
            .take_while(first_fits)
            .last()
            .unwrap_or(0)
    });
    if at == 0 {
        return one(cut_middle(text, keep, fits), true);
    }
    let rest = &text[at..];
    let second = match fits(rest) {
        true => rest.to_owned(),
        false => cut_middle(rest, keep, fits),
    };
    Fitted {
        first: text[..at].trim_end().to_owned(),
        cut: second != rest,
        second: Some(second),
    }
}

/// The most of `text` that `fits` around an ellipsis: before `keep` when it ends with it, else
/// half at each end.
fn cut_middle(text: &str, keep: Option<&str>, fits: &dyn Fn(&str) -> bool) -> String {
    // The largest `n` below `end` whose text fits, the wider the larger `n`.
    let most = |end: usize, made: &dyn Fn(usize) -> String| {
        let (mut low, mut high) = (0, end);
        while low < high {
            let middle = (low + high).div_ceil(2);
            if fits(&made(middle)) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        made(low)
    };
    if let Some(end) = keep.filter(|end| !end.is_empty() && text.ends_with(end)) {
        let head: Vec<&str> = text[..text.len() - end.len()].graphemes(true).collect();
        let made = |n: usize| format!("{}…{end}", head[..n].concat());
        if !head.is_empty() && fits(&made(0)) {
            return most(head.len() - 1, &made);
        }
    }
    let all: Vec<&str> = text.graphemes(true).collect();
    let made = |n: usize| {
        let front = all[..n.div_ceil(2)].concat();
        let back = all[all.len() - n / 2..].concat();
        format!("{front}…{back}")
    };
    most(all.len().saturating_sub(1), &made)
}

impl RenderOnce for CutText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = part(&self.id, "fitted");
        let state = window.use_keyed_state(key, cx, |_, _| (Fitted::default(), Pixels::ZERO));
        let (now, height) = state.read(cx).clone();
        // Before its room is known, the whole text, cut at its end by the frame.
        let measured = !now.first.is_empty();
        let probe = {
            let (state, text) = (state.clone(), self.text.clone());
            let (keep, two) = (self.keep.clone(), self.two_lines);
            canvas(
                move |bounds, window, cx| {
                    let style = window.text_style();
                    let font_size = style.font_size.to_pixels(window.rem_size());
                    let text_system = window.text_system();
                    let fits = |line: &str| {
                        let line = SharedString::from(line.to_owned());
                        let runs = [style.to_run(line.len())];
                        // Half a pixel of rounding is not a cut.
                        text_system.shape_line(line, font_size, &runs, None).width
                            <= bounds.size.width + px(0.5)
                    };
                    let line = text.split('\n').next().unwrap_or_default();
                    let found = fitted(line, keep.as_deref(), two, &fits);
                    let found = (found, bounds.size.height);
                    if *state.read(cx) != found {
                        state.update(cx, |state, cx| {
                            *state = found;
                            cx.notify();
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        };
        let line = |name: &str, text: String| {
            let text = SharedString::from(text);
            div()
                .id(part(&self.id, name))
                .says_again(text.clone())
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
                .test_support()
        };
        let element = div()
            .id(self.id.clone())
            .map(|d| match self.said {
                true => d.says_again(self.text.clone()),
                false => d.says(self.text.clone()),
            })
            .relative()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            // The whole text, unseen, gives the width, which what is shown never changes.
            .child(
                div()
                    .overflow_hidden()
                    .text_ellipsis()
                    .when(measured, |d| d.opacity(0.))
                    .child(self.text.clone()),
            )
            .when(now.second.is_some(), |d| {
                d.child(div().opacity(0.).child("\u{a0}"))
            })
            .when(measured, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .child(line("shown", now.first.clone()))
                        .children(now.second.clone().map(|second| line("second", second))),
                )
            })
            .child(probe);
        if now.cut {
            tipped(element, self.text, height.into(), window, cx).into_any_element()
        } else {
            element.test_support().into_any_element()
        }
    }
}

/// How many characters of a title a sentence that is only a string (a toast, a menu entry, a
/// tooltip) quotes before it cuts it with an ellipsis.
pub const QUOTED_CHARS: usize = 40;

/// A title quoted in a sentence that is only a string: its first line, cut at [`QUOTED_CHARS`]
/// with an ellipsis, so that it never wraps the sentence onto lines of its own.
pub fn quoted_title(title: &str) -> String {
    let line = title.lines().next().unwrap_or_default().trim();
    let more = title.trim().lines().nth(1).is_some();
    let mut chars = line.chars();
    let cut: String = chars.by_ref().take(QUOTED_CHARS).collect();
    if chars.next().is_some() || more {
        format!("{}…", cut.trim_end())
    } else {
        cut
    }
}

/// A sentence that quotes a title: `before`, the title, then `after`, on one line. The
/// title takes what room the words leave, in the window's emphasis (medium, in the text's ink), cut
/// with an ellipsis and said whole in its tooltip when cut; it never wraps the sentence. The
/// element is `id`, labelled with the whole sentence; the title is `<id>-title`. Style the size and
/// colour of the words on a parent: they inherit it.
pub fn quoted(
    id: impl Into<SharedString>,
    before: &str,
    title: &str,
    after: &str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    use gpui_kit::FontWeight;
    let id: SharedString = id.into();
    let p = crate::theme::palette(cx);
    let title: SharedString = title
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned()
        .into();
    let whole = format!("{before}{title}{after}");
    let words = |text: &str| {
        (!text.is_empty()).then(|| {
            gpui_kit::div()
                .flex_none()
                .whitespace_nowrap()
                .child(SharedString::from(text.replace(' ', "\u{a0}")))
        })
    };
    let quoted = tipped_when_cut(
        gpui_kit::div()
            .id(ElementId::Name(format!("{id}-title").into()))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(title.clone()),
        title,
        window,
        cx,
    );
    gpui_kit::div()
        .id(ElementId::Name(id))
        .min_w_0()
        .flex()
        .items_baseline()
        .overflow_hidden()
        .whitespace_nowrap()
        .says(whole)
        .children(words(before))
        .child(quoted)
        .children(words(after))
        .test_support()
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room of `n` graphemes.
    fn room(n: usize) -> impl Fn(&str) -> bool {
        move |text| text.graphemes(true).count() <= n
    }

    #[test]
    fn a_text_is_cut_in_its_middle_and_before_an_end_that_is_kept() {
        let name = "A very long name of a photograph_08";
        assert_eq!(cut_middle(name, None, &room(11)), "A ver…ph_08");
        assert_eq!(cut_middle(name, Some("_08"), &room(16)), "A very long …_08");
        // The end has no room, or the text does not have it: the middle.
        assert_eq!(cut_middle(name, Some("_08"), &room(3)), "A…8");
        assert_eq!(cut_middle(name, Some(".jpg"), &room(3)), "A…8");
        assert_eq!(cut_middle(name, None, &room(0)), "…");
    }

    #[test]
    fn a_grapheme_is_never_cut() {
        let name = "e\u{301}👨‍👩‍👧 abcdef e\u{301}👨‍👩‍👧";
        assert_eq!(cut_middle(name, None, &room(5)), "e\u{301}👨‍👩‍👧…e\u{301}👨‍👩‍👧");
    }

    #[test]
    fn two_lines_break_at_a_separator_and_cut_only_what_is_left() {
        let lines = |text: &str, n| {
            let found = fitted(text, None, true, &room(n));
            (found.first, found.second, found.cut)
        };
        assert_eq!(lines("short", 10), ("short".into(), None, false));
        assert_eq!(
            lines("summer_at-the sea", 10),
            ("summer_at-".into(), Some("the sea".into()), false)
        );
        assert_eq!(
            lines("summer at the sea", 11),
            ("summer at".into(), Some("the sea".into()), false)
        );
        // More than two lines hold.
        assert_eq!(
            lines("summer_at_the_sea_with_friends", 10),
            ("summer_at_".into(), Some("the_s…ends".into()), true)
        );
        // No separator: the first line takes what it can.
        assert_eq!(
            lines("abcdefghijklmnop", 10),
            ("abcdefghij".into(), Some("klmnop".into()), false)
        );
    }

    #[test]
    fn a_quoted_title_is_its_first_line_cut_with_an_ellipsis() {
        assert_eq!(quoted_title("Fix the login"), "Fix the login");
        assert_eq!(quoted_title("Fix the login\nand more"), "Fix the login…");
        let long = "Rework every page of the site with a new design system and fonts";
        let cut = quoted_title(long);
        assert!(
            cut.ends_with('…') && cut.chars().count() <= QUOTED_CHARS + 1,
            "{cut}"
        );
    }
}
