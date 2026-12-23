//! An element laid out and drawn as what it holds, with something done around its layout.

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

type Layout = Box<dyn FnOnce(&mut AnyElement, &mut Window, &mut App) -> LayoutId>;
type Prepaint = Box<dyn FnOnce(&mut AnyElement, &mut Window, &mut App)>;

/// It has no box of its own: its parent lays out what it holds.
pub(crate) struct Through {
    held: AnyElement,
    layout: Option<Layout>,
    prepaint: Option<Prepaint>,
}

impl Through {
    pub(crate) fn new(held: impl IntoElement) -> Self {
        Self {
            held: held.into_any_element(),
            layout: None,
            prepaint: None,
        }
    }

    /// Asks the layout of what it holds, its components being built then.
    pub(crate) fn layout(
        mut self,
        f: impl FnOnce(&mut AnyElement, &mut Window, &mut App) -> LayoutId + 'static,
    ) -> Self {
        self.layout = Some(Box::new(f));
        self
    }

    /// Places what it holds, each element's bounds being known then.
    pub(crate) fn prepaint(
        mut self,
        f: impl FnOnce(&mut AnyElement, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.prepaint = Some(Box::new(f));
        self
    }
}

impl IntoElement for Through {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Through {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = match self.layout.take() {
            Some(f) => f(&mut self.held, window, cx),
            None => self.held.request_layout(window, cx),
        };
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        match self.prepaint.take() {
            Some(f) => f(&mut self.held, window, cx),
            None => {
                self.held.prepaint(window, cx);
            }
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.held.paint(window, cx);
    }
}
