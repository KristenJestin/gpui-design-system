//! The inks of code: one for each kind of token a highlighter tells apart.
//!
//! A token is not a state: its inks never take the hue of one (done, failed, waiting, pending,
//! away, running), so a keyword never reads as something that waits. They are hues of their own,
//! clear of every state's and of each other, lighter on a dark page, as the series of a chart
//! are, and moved until they read on a code block's surfaces. Punctuation keeps the text ink, a
//! comment the faint one, and the lines a diff adds and removes the inks of `add` and `del`.

use gpui_kit::{App, Hsla};

use crate::color::{TEXT_CONTRAST, readable};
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

/// The kind of a token, which names its ink: what a colouring gives to a
/// [`CodeEditor`](crate::CodeEditor), whatever the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ink {
    Keyword,
    String,
    Comment,
    Type,
    Number,
    Function,
    Constant,
    Punctuation,
    Inserted,
    Deleted,
}

/// The hues of the tokens, in degrees: magenta, lime, yellow, pink, sky. Each stays clear of the
/// hue of every state of the palette and of the others.
const KEYWORD: f32 = 295.;
const STRING: f32 = 100.;
const TYPE: f32 = 60.;
const NUMBER: f32 = 330.;
const FUNCTION: f32 = 199.;

impl Syntax {
    /// The inks of code in `p`.
    pub fn of(p: &Palette) -> Self {
        let lightness = if p.bg.l < 0.5 { 0.70 } else { 0.38 };
        let ink = |hue: f32| {
            let ink = gpui_kit::hsla(hue / 360., 0.55, lightness, 1.);
            readable(readable(ink, p.card2, TEXT_CONTRAST), p.card, TEXT_CONTRAST)
        };
        Self {
            keyword: ink(KEYWORD),
            string: ink(STRING),
            comment: p.faint,
            type_: ink(TYPE),
            number: ink(NUMBER),
            function: ink(FUNCTION),
            constant: ink(NUMBER),
            punctuation: p.text,
            inserted: p.ok,
            deleted: p.fail,
        }
    }

    /// The colour of `ink`.
    pub fn ink(&self, ink: Ink) -> Hsla {
        match ink {
            Ink::Keyword => self.keyword,
            Ink::String => self.string,
            Ink::Comment => self.comment,
            Ink::Type => self.type_,
            Ink::Number => self.number,
            Ink::Function => self.function,
            Ink::Constant => self.constant,
            Ink::Punctuation => self.punctuation,
            Ink::Inserted => self.inserted,
            Ink::Deleted => self.deleted,
        }
    }
}

/// The inks of code in the palette in use: they cross-fade with it when the theme changes.
pub fn syntax(cx: &App) -> Syntax {
    Syntax::of(&palette(cx))
}
