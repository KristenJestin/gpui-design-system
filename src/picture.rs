//! `Picture`: what an application draws before a name in a choice, a face, a logo, a mark in a
//! colour. The kit keeps its place, 22 px or less in a lower control, and what is not drawn in it
//! leaves the place empty: the name does not move. In a list where some have one, the names of the
//! others start where theirs do.
//!
//! It is the application's own element, drawn still: an entry asks for no frame of its own. A
//! screen reader is told the name, never the picture.

use std::fmt;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;

/// The side of a picture.
pub const PICTURE: Pixels = px(22.);

type Draw = Rc<dyn Fn(Pixels, &mut Window, &mut App) -> AnyElement + 'static>;

#[derive(Clone)]
pub struct Picture {
    key: SharedString,
    draw: Draw,
}

impl Picture {
    /// The picture `key` tells from the others: two of one key are the same picture. `draw` is
    /// given the side of its place.
    pub fn new<E: IntoElement>(
        key: impl Into<SharedString>,
        draw: impl Fn(Pixels, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            draw: Rc::new(move |side, window, cx| draw(side, window, cx).into_any_element()),
        }
    }

    /// The picture in its place, `side` px, which `id` finds.
    pub(crate) fn seat(
        &self,
        id: ElementId,
        side: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        div()
            .id(id)
            .role(Role::Image)
            .noting(|node| node.set_hidden())
            .flex_none()
            .size(side)
            .flex()
            .items_center()
            .justify_center()
            .child((self.draw)(side, window, cx))
            .test_support()
            .into_any_element()
    }
}

/// The side of a picture in a control `height` px high, which keeps 2 px over and under it.
pub(crate) fn side_in(height: f32) -> Pixels {
    PICTURE.min(px((height - 4.).max(0.)))
}

/// What is before a name, in the middle of a place `side` px wide: nothing keeps the place too.
pub(crate) fn place(side: Pixels, drawn: Option<AnyElement>) -> AnyElement {
    div()
        .flex_none()
        .size(side)
        .flex()
        .items_center()
        .justify_center()
        .children(drawn)
        .into_any_element()
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for Picture {}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Picture").field(&self.key).finish()
    }
}
