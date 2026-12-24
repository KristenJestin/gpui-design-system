//! `SplitButton`: a button with an arrow of its own.

use gpui_kit::{App, IntoElement, RenderOnce, SharedString, Window};

use crate::button::Button;
use crate::popover::Toggle;

#[derive(IntoElement)]
pub struct SplitButton {
    first: Button,
}

impl SplitButton {
    pub fn new(first: Button, _: impl Into<SharedString>, _: bool, _: Toggle) -> Self {
        Self { first }
    }
}

impl RenderOnce for SplitButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.first
    }
}
