//! What is drawn but takes no pointer: a list, a menu or a popover that is closing.
//!
//! While a list fades out it is still over the window. The click that lands on it and the move
//! over it belong to what is behind, so it takes none of them: it does not occlude, and what it
//! holds answers nothing (the entries of its menus, the buttons of a popover) as long as they are
//! drawn through the kit's own helpers for hover, press and click.

use std::cell::Cell;

use gpui_kit::IntoElement;

use crate::through::Through;

thread_local! {
    static INERT: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is being built now is in an element made [`inert`]: a component is built while its
/// parent is laid out, so the flag is set for exactly the elements under it.
pub(crate) fn is_inert() -> bool {
    INERT.get()
}

/// `element`, whose components are built inert.
pub(crate) fn inert(element: impl IntoElement) -> impl IntoElement {
    Through::new(element).layout(|held, window, cx| {
        let outside = INERT.replace(true);
        let layout = held.request_layout(window, cx);
        INERT.set(outside);
        layout
    })
}
