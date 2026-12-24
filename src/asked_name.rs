//! A name asked in the place of the button that needs it.

use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div,
};

#[derive(IntoElement)]
pub struct AskedName {
    children: Vec<AnyElement>,
}

impl AskedName {
    pub fn new(
        _id: impl Into<ElementId>,
        _asking: bool,
        _on_done: impl Fn(&mut Window, &mut App) + 'static,
        _says: impl Fn(&str, &App) -> (SharedString, Option<SharedString>) + 'static,
        _on_name: impl Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        Self {
            children: Vec::new(),
        }
    }

    pub fn proposed(self, _name: impl Into<SharedString>) -> Self {
        self
    }
}

impl ParentElement for AskedName {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AskedName {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().w_full().children(self.children)
    }
}
