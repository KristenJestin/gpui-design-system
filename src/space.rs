//! The spacing scale of the window, and the widths a page and a dialog take.
//!
//! A gap or a padding of a screen is one of these steps: a scan of an application's sources can refuse
//! any other. The components of this crate keep the
//! exact sizes of the design, which are theirs to hold.

use gpui_kit::{Pixels, px};

pub const XS: Pixels = px(4.);
pub const SM: Pixels = px(8.);
pub const MD: Pixels = px(12.);
pub const LG: Pixels = px(16.);
pub const XL: Pixels = px(24.);
/// The page's padding and the gap between its sections.
pub const XXL: Pixels = px(32.);
pub const XXXL: Pixels = px(48.);

/// `step`, one of the steps above, as it is drawn: the nearest of the steps the application gives
/// ([`Tokens::steps`](crate::Tokens::steps)), itself when it gives none.
pub fn step(step: Pixels) -> Pixels {
    crate::tokens::step(step)
}

/// The widest a page's column gets.
pub const COLUMN: Pixels = px(880.);
/// The widest a field that holds a few words gets (a name, a number): a long text keeps the
/// column's width.
pub const SHORT_FIELD: Pixels = px(288.);
/// A dialog's width.
pub const DIALOG: Pixels = px(520.);
/// A dialog with a wide form.
pub const DIALOG_WIDE: Pixels = px(640.);
/// The least a fitting modal is wide: its title, the buttons of its header and its close button.
pub const DIALOG_FIT_MIN: Pixels = px(400.);
