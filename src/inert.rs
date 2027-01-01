//! What is drawn but takes no pointer: a list, a menu, a popover, a modal or a drawer that is
//! closing.
//!
//! While it fades out it is still over the window. The click that lands on it and the move over it
//! belong to what is behind, so it takes none of them: it does not occlude, and what it holds
//! answers nothing (the entries of its menus, the buttons of a popover) as long as they are drawn
//! through the kit's own helpers for hover, press and click. One thing it does take: the press that
//! goes on with the click that closed it (the second of a double click), which is not aimed at what
//! is behind either.

use std::cell::Cell;

use gpui_kit::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MouseDownEvent, Pixels, Window,
};

thread_local! {
    static INERT: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is being built now is in an element made [`inert`]: a component is built while its
/// parent is laid out, so the flag is set for exactly the elements under it.
pub(crate) fn is_inert() -> bool {
    INERT.get()
}

/// `element`, whose components are built inert, and which stops a press that goes on with a click
/// (its `click_count` is more than 1) where it is drawn.
pub(crate) fn inert(element: impl IntoElement) -> impl IntoElement {
    Inert {
        held: element.into_any_element(),
    }
}

struct Inert {
    held: AnyElement,
}

impl Element for Inert {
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
        let outside = INERT.replace(true);
        let layout = self.held.request_layout(window, cx);
        INERT.set(outside);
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
        self.held.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Registered before what it holds, after what is behind: a press is told to it first.
        window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble
                && event.click_count > 1
                && bounds.contains(&event.position)
            {
                cx.stop_propagation();
            }
        });
        self.held.paint(window, cx);
    }
}
