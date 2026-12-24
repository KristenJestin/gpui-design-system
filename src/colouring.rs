//! What a colouring says of a line of code.

use std::ops::Range;

use crate::syntax::Ink;

/// What a line leaves to the next one: a number whose meaning is the colouring's own.
pub type LineState = u32;

/// The inks of one line, and what it leaves to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Coloured {
    pub inks: Vec<(Range<usize>, Ink)>,
    pub then: LineState,
}
