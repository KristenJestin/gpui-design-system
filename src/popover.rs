//! `Popover`: a panel anchored under a trigger (above it when the window has no room below), with
//! any element in it.
//!
//! It is the list of the dropdowns and the "⋯" menu ([`list_overlay`]): drawn after everything
//! else on the [`LIST`](crate::layer::LIST) layer, inside the window, on the opaque card colour,
//! with a backdrop that takes the click that closes it. It rises and fades in over [`PANEL`] and
//! fades out over the same. Escape closes it, so does a click anywhere outside it, and so does the
//! trigger again (its click lands on the backdrop). The focus goes into it as it opens and back to
//! the trigger as it closes. Its width is its content's, at most the width a menu has.
//!
//! At rest, open or closed, nothing is redrawn.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Styled, TestSupportExt, Window, canvas, div, px,
};

use crate::dropdown::{Align, Handler, Width, list_overlay};
use crate::ids::part;
use crate::look::look;
use crate::motion::{Motion, PANEL};

/// What a trigger calls to open the popover when it is closed and close it when it is open.
pub type Toggle = Rc<dyn Fn(&mut Window, &mut App)>;

type Trigger = Box<dyn Fn(bool, Toggle) -> AnyElement>;
type Content = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Popover {
    id: ElementId,
    trigger: Trigger,
    content: Content,
    align: Align,
    open: bool,
    fade: Motion,
    focus: FocusHandle,
    trigger_focus: FocusHandle,
    /// Where the trigger was drawn, to open the panel below its bottom edge.
    at: Rc<Cell<Bounds<Pixels>>>,
}

impl Popover {
    /// A closed popover. `trigger` draws the element that opens it, given whether the popover is
    /// open and the [`Toggle`] its click calls (a button that hides its tooltip while open:
    /// `Button::icon(..).tooltip_hidden(open).on_click(move |_, w, cx| toggle(w, cx))`); `content`
    /// draws what the panel holds, on every frame while it is open or closing. The panel is
    /// `<id>-menu`, over `<id>-backdrop`, and how far it is in is noted in `seen` under
    /// `<id>-fade`.
    pub fn new(
        id: impl Into<ElementId>,
        trigger: impl Fn(bool, Toggle) -> AnyElement + 'static,
        content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            trigger: Box::new(trigger),
            content: Box::new(content),
            align: Align::End,
            open: false,
            fade: Motion::settled(0.0),
            focus: cx.focus_handle(),
            trigger_focus: cx.focus_handle(),
            at: Rc::default(),
        }
    }

    /// Which edge of the trigger the panel lines up with: the right one unless told otherwise.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The focus of the trigger, where it goes back to when the popover closes.
    pub fn trigger_focus(&self) -> FocusHandle {
        self.trigger_focus.clone()
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            return;
        }
        self.open = true;
        let now = cx.background_executor().now();
        self.fade.animate(1.0, PANEL, now, cx.reduce_motion());
        // Escape goes to the focused element: the popover takes the focus while it is open.
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        let now = cx.background_executor().now();
        self.fade.animate(0.0, PANEL, now, cx.reduce_motion());
        window.focus(&self.trigger_focus, cx);
        cx.notify();
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.open {
            true => self.close(window, cx),
            false => self.open(window, cx),
        }
    }
}

impl Focusable for Popover {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Popover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if self.fade.is_running(now) {
            window.request_animation_frame();
        } else {
            self.fade.settle(now);
        }
        let t = self.fade.value(now);
        crate::seen::note(&part(&self.id, "fade"), t);

        let popover = cx.entity().downgrade();
        let toggle: Toggle = {
            let popover = popover.clone();
            Rc::new(move |window, cx| {
                popover
                    .update(cx, |popover, cx| popover.toggle(window, cx))
                    .ok();
            })
        };
        let at = self.at.clone();
        let measure = canvas(move |bounds, _, _| at.set(bounds), |_, _, _, _| {})
            .absolute()
            .size_full();
        let root = div()
            .id(ElementId::NamedChild(
                Arc::new(self.id.clone()),
                "root".into(),
            ))
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if this.open && event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close(window, cx);
                    }
                }),
            )
            .relative()
            .flex_none()
            .child(
                div()
                    .id(ElementId::NamedChild(
                        Arc::new(self.id.clone()),
                        "trigger".into(),
                    ))
                    .track_focus(&self.trigger_focus)
                    .child((self.trigger)(self.open, toggle)),
            )
            .child(measure);
        if t == 0.0 && !self.open {
            return root.test_support();
        }
        // While it closes, nothing is over the window to take a click.
        let dismiss: Option<Handler> = self.open.then(|| {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                popover
                    .update(cx, |popover, cx| popover.close(window, cx))
                    .ok();
            }) as Handler
        });
        let height = self.at.get().size.height;
        let height = if height > px(0.) {
            f32::from(height)
        } else {
            f32::from(look().sizes.icon_button)
        };
        let panel = (self.content)(window, cx);
        root.child(list_overlay(
            &self.id,
            height,
            self.align,
            Width::Fit(px(0.)),
            vec![panel],
            dismiss,
            t,
            window,
            cx,
        ))
        .test_support()
    }
}
