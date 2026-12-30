//! Type: Geist for the interface, Geist Mono for paths, branches, models, tool names and
//! arguments, times, counts, pills and section labels. Both are bundled (SIL OFL 1.1, the licence
//! is beside the files) and set with tabular figures everywhere. The look
//! ([`Fonts`](crate::look::Fonts)) can give the interface, the titles and the controls faces of
//! the application's own, and a [`Typeset`](crate::look::Typeset) the mono face and a pixel grid
//! for each. A component sets every text through [`Type`], which reads them, never by itself.

use std::borrow::Cow;

use gpui_kit::{
    App, Font, FontFeatureTag, FontFeatures, FontWeight, Pixels, SharedString, Styled, font, px,
};

use crate::look::{fit, given_mono, look, on_font_grid};
use crate::tokens::{TextStep, given_text, label_weight, tokens};

pub const UI: &str = "Geist";
pub const MONO: &str = "Geist Mono";

/// Body text size, in pixels.
pub const BODY: f32 = 13.5;

const FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/Geist-Medium.ttf"),
    include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Regular.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Medium.ttf"),
    include_bytes!("../assets/fonts/GeistMono-SemiBold.ttf"),
];

pub(crate) fn register(cx: &mut App) {
    let fonts = FONTS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        crate::identity::log(
            cx,
            format_args!("the bundled fonts could not be loaded: {e}"),
        );
    }
}

/// Registers the files of the application's own faces (TrueType or OpenType), which its look
/// then names by family ([`Fonts`](crate::look::Fonts)). A file that cannot be read is said on the
/// standard error, in the application's name, and the faces fall back to the system's.
pub fn add_fonts(files: impl IntoIterator<Item = Cow<'static, [u8]>>, cx: &mut App) {
    if let Err(e) = cx.text_system().add_fonts(files.into_iter().collect()) {
        crate::identity::log(cx, format_args!("the fonts could not be loaded: {e}"));
    }
}

pub(crate) fn tabular() -> FontFeatures {
    FontFeatures::new([(FontFeatureTag::expect_valid(*b"tnum"), 1)])
}

/// The four faces of the look, by what they are for: a size is given with the face it is set in,
/// since each may have a pixel grid of its own ([`Typeset::grid`](crate::look::Typeset::grid)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontRole {
    /// The interface ([`Type::ui_text`]).
    Ui,
    /// The titles of pages, sections, cards, dialogs and drawers ([`Type::title_text`]).
    Title,
    /// The words of the controls ([`Type::control_text`]).
    Control,
    /// Paths, counts and times ([`Type::mono`]).
    Mono,
}

/// The size a text of `size` px is drawn at in the face of `role`: that of its step when the
/// application gives one ([`Tokens::text`](crate::Tokens::text)), on the grid of the face.
pub(crate) fn drawn(role: FontRole, size: f32) -> f32 {
    let size = given_text(role, size).map_or(size, |given| given.size);
    on_font_grid(role, size).unwrap_or(size)
}

/// The least line a text of `size` px stands on once a grid chose its size.
fn least_line(size: f32) -> f32 {
    (size * 1.25).ceil()
}

/// The line, `line` px at the size asked, of a text of `size` px in the face of `role`, or the
/// line of the step the application gives: it grows by as much as a pixel grid makes the text
/// grow, to a whole pixel.
pub(crate) fn drawn_line(role: FontRole, size: f32, line: f32) -> f32 {
    let (size, line) =
        given_text(role, size).map_or((size, line), |given| (given.size, given.line));
    match on_font_grid(role, size) {
        Some(at) if at > size => (line + at - size).ceil().max(least_line(at)),
        _ => line,
    }
}

/// The line a text with none of its own needs, when a pixel grid may have made it too tall for
/// the one around it. A control's words are one line in a tight box: theirs is the least one.
pub(crate) fn own_line(role: FontRole, size: f32) -> Option<f32> {
    if let Some(given) = given_text(role, size) {
        return Some(drawn_line(role, size, given.line));
    }
    let at = on_font_grid(role, size)?;
    match role {
        FontRole::Control => Some(least_line(at)),
        _ if at <= size => None,
        FontRole::Mono => Some(drawn_line(role, size, mono_line(size))),
        // The body's line, which is the one around it nearly everywhere.
        _ => Some(least_line(at).max(drawn_line(FontRole::Ui, BODY, BODY * 1.5))),
    }
}

fn mono_line(size: f32) -> f32 {
    (size * 1.4).round()
}

/// `height`, or more when a pixel grid made the text of `size` px set in `role` too tall for it.
pub(crate) fn room(height: Pixels, role: FontRole, size: f32) -> Pixels {
    fit(height, own_line(role, size).unwrap_or(0.))
}

/// How much lower than on its line of `line` px the middle of a text is once a pixel grid made that
/// line taller: what stands beside the text goes down with it.
pub(crate) fn lowered(role: FontRole, size: f32, line: f32) -> f32 {
    (drawn_line(role, size, line) - line) / 2.
}

/// `width`, wide enough for a text of `size` px, or wider when a pixel grid makes that text larger.
pub(crate) fn widened(width: f32, role: FontRole, size: f32) -> f32 {
    width * (drawn(role, size) / size).max(1.)
}

/// The faces, applied to any styled element.
pub trait Type: Styled + Sized {
    /// The interface face at body size: the look's ([`Fonts::ui`](crate::look::Fonts::ui)), Geist
    /// by default.
    fn ui_text(self) -> Self {
        self.ui_face()
            .font_features(tabular())
            .text_lines(FontRole::Ui, BODY, BODY * 1.5)
    }

    /// A text of `size` px set in the face of `role`: at that size, or at the nearest whole
    /// multiple of the face's pixel grid when the look gives it one. It names no face: the element
    /// has it from [`title_text`](Self::title_text) and its like, or from around it.
    fn text_in(self, role: FontRole, size: f32) -> Self {
        let sized = weighted(self.text_size(px(drawn(role, size))), role, size);
        match own_line(role, size) {
            Some(line) => sized.line_height(px(line)),
            None => sized,
        }
    }

    /// [`text_in`](Self::text_in) on lines of `line` px, which grow with the text when its grid
    /// makes it larger.
    fn text_lines(self, role: FontRole, size: f32, line: f32) -> Self {
        let sized = self
            .text_size(px(drawn(role, size)))
            .line_height(px(drawn_line(role, size, line)));
        weighted(sized, role, size)
    }

    /// The size, the line and the weight of `step`, on the scale the application gives
    /// ([`Tokens::text`](crate::Tokens::text)), the kit's own otherwise. It names no face.
    fn text_step(self, step: TextStep) -> Self {
        let style = tokens().text_style(step);
        self.text_size(px(style.size))
            .line_height(px(style.line))
            .font_weight(FontWeight(style.weight))
    }

    /// The interface face alone, at the size and the figures around it.
    fn ui_face(self) -> Self {
        self.font_family(look().fonts.ui.clone())
    }

    /// The look's title face, when it gives one; the face around it otherwise.
    fn title_text(self) -> Self {
        match look().fonts.title.clone() {
            Some(face) => self.font_family(face),
            None => self,
        }
    }

    /// The look's control face, when it gives one; the face around it otherwise.
    fn control_face(self) -> Self {
        match look().fonts.control.clone() {
            Some(face) => self.font_family(face),
            None => self,
        }
    }

    /// The interface face at body size in the look's control face: the words of a button, a
    /// segment, a select, a tab, a chip.
    fn control_text(self) -> Self {
        self.ui_text()
            .control_face()
            .text_in(FontRole::Control, BODY)
    }

    /// The mono face at `size` pixels: the look's, Geist Mono by default, on its pixel grid when
    /// it has one.
    fn mono(self, size: f32) -> Self {
        self.font_family(mono_family())
            .font_features(tabular())
            .text_lines(FontRole::Mono, size, mono_line(size))
    }

    /// The weight of a label: medium, unless the application gives another
    /// ([`Tokens::label_weight`](crate::Tokens::label_weight)).
    fn medium(self) -> Self {
        self.font_weight(label_weight())
    }

    fn semibold(self) -> Self {
        self.font_weight(FontWeight::SEMIBOLD)
    }
}

impl<T: Styled> Type for T {}

/// The weight of the step of a text of `size` px, when the application gives one heavier than a
/// text's own: the others keep the weight around them.
fn weighted<T: Styled>(element: T, role: FontRole, size: f32) -> T {
    match given_text(role, size).filter(|given| given.weight > FontWeight::NORMAL.0) {
        Some(given) => element.font_weight(FontWeight(given.weight)),
        None => element,
    }
}

fn mono_family() -> SharedString {
    given_mono().unwrap_or(SharedString::new_static(MONO))
}

/// The face a count is measured in: the look's mono face, else the kit's.
pub(crate) fn mono_font() -> Font {
    font(mono_family())
}

/// The face a control's words are measured in: the look's control face, else its interface face.
pub(crate) fn control_font() -> Font {
    let look = look();
    font(
        look.fonts
            .control
            .clone()
            .unwrap_or_else(|| look.fonts.ui.clone()),
    )
}
