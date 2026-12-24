//! `Curtain`: a line carried across two versions of a picture.
#![allow(dead_code)]

use gpui_kit::{AnyElement, App, ElementId, IntoElement, RenderOnce, SharedString, Window, div};

/// A change of the place of the line asked for, as a share of the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurtainChange {
    Changing(f32),
    Done(f32),
}

impl CurtainChange {
    pub fn share(self) -> f32 {
        match self {
            Self::Changing(share) | Self::Done(share) => share,
        }
    }
}

#[derive(IntoElement)]
pub struct Curtain;

impl Curtain {
    pub fn new(_: impl Into<ElementId>, _: impl Into<SharedString>, _: f32) -> Self {
        Self
    }

    pub fn before(self, _: impl IntoElement) -> Self {
        self
    }

    pub fn after(self, _: impl IntoElement) -> Self {
        let _: Option<AnyElement> = None;
        self
    }

    pub fn names(self, _: impl Into<SharedString>, _: impl Into<SharedString>) -> Self {
        self
    }

    pub fn on_move(self, _: impl Fn(CurtainChange, &mut Window, &mut App) + 'static) -> Self {
        self
    }
}

impl RenderOnce for Curtain {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
    }
}
