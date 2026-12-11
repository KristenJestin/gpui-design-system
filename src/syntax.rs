//! The inks of code: one for each kind of token a highlighter tells apart.
//!
//! They are the palette's own inks, which already read on every surface in both shades: every
//! theme, the kit's own and a desktop's, colours code in its colours, with nothing to add to a
//! palette. Punctuation keeps the text ink, a comment the faint one.

use gpui_kit::{App, Hsla};

use crate::theme::{Palette, palette};

/// The ink of each kind of token.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Syntax {
    pub keyword: Hsla,
    pub string: Hsla,
    pub comment: Hsla,
    pub type_: Hsla,
    pub number: Hsla,
    pub function: Hsla,
    pub constant: Hsla,
    pub punctuation: Hsla,
    /// The lines a diff adds and removes.
    pub inserted: Hsla,
    pub deleted: Hsla,
}

impl Syntax {
    /// The inks of code in `p`.
    pub fn of(p: &Palette) -> Self {
        Self {
            keyword: p.pend,
            string: p.ok,
            comment: p.faint,
            type_: p.away,
            number: p.wait,
            function: p.run,
            constant: p.wait,
            punctuation: p.text,
            inserted: p.ok,
            deleted: p.fail,
        }
    }
}

/// The inks of code in the palette in use: they cross-fade with it when the theme changes.
pub fn syntax(cx: &App) -> Syntax {
    Syntax::of(&palette(cx))
}
