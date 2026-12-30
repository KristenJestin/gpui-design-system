//! `TreeTile`: a tile the application draws in a [`KeyList`](crate::KeyList) whose tree is laid
//! out as tiles. It says to an accessibility client what a [`TreeRow`](crate::TreeRow) says: its
//! name, whether it is chosen, and what the list tells it: its level, its place among those of the
//! same branch, whether it is unfolded, and a client unfolds and folds it.
//!
//! It draws nothing of its own: what is in it, its hover and its fill are the application's.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    TestSupportExt as _, Window, div,
};

use crate::a11y::Says as _;
use crate::branches;

/// A tile of a tree of tiles. Build it on every frame.
#[derive(IntoElement)]
pub struct TreeTile {
    id: ElementId,
    name: SharedString,
    selected: bool,
    element: Div,
}

impl TreeTile {
    /// The tile `id`, named `name` to a screen reader.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            selected: false,
            element: div(),
        }
    }

    /// Whether it is among those chosen, which the application draws.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Styled for TreeTile {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl ParentElement for TreeTile {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements);
    }
}

impl RenderOnce for TreeTile {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let mut tile = self
            .element
            .id(self.id)
            .named(Role::TreeItem, self.name)
            .aria_selected(self.selected);
        if let Some(tree) = branches::place() {
            let turn = tree.turn.clone();
            tile = tile
                .aria_level(tree.node.level)
                .when_some(tree.set, |tile, (place, of)| {
                    tile.aria_position_in_set(place).aria_size_of_set(of)
                })
                .when_some(tree.node.unfolded, |tile, open| {
                    tile.folds(window, open, move |window, cx| turn(window, cx))
                });
        }
        tile.test_support()
    }
}
