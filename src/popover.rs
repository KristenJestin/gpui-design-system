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
//! One that is [`held`](Popover::held) is a bubble its trigger holds: a tail goes from the panel back to
//! the trigger, which stays as it is while the rest of the window steps back, dimmed.
//!
//! At rest, open or closed, nothing is redrawn.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Role, SharedString, Size, Styled, TestSupportExt,
    Window, canvas, div, px,
};

use crate::a11y::Says as _;
use crate::dropdown::{Align, Dismissal, Handler, Width, held_overlay, list_overlay_with};
use crate::ids::part;
use crate::look::look;
use crate::motion::{Motion, PANEL};

type Call = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a trigger is given: what opens the popover when it is closed and closes it when it is
/// open, and the focus the trigger button keeps (`Button::track_focus`), where the focus goes back
/// to as the popover closes.
#[derive(Clone)]
pub struct Toggle {
    call: Call,
    focus: FocusHandle,
    shape: Shape,
}

/// The size of a [`SplitButton`](crate::SplitButton) that is the trigger, which what opens is as
/// wide as at least; zero for any other trigger.
pub(crate) type Shape = Rc<Cell<Size<Pixels>>>;

impl Toggle {
    pub(crate) fn new(call: impl Fn(&mut Window, &mut App) + 'static, focus: FocusHandle) -> Self {
        Self {
            call: Rc::new(call),
            focus,
            shape: Rc::default(),
        }
    }

    /// Keeps the trigger's shape where its owner reads it on the next frame.
    pub(crate) fn measuring(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    pub(crate) fn shape(&self) -> Shape {
        self.shape.clone()
    }

    /// Opens the popover, or closes it if it is open.
    pub fn call(&self, window: &mut Window, cx: &mut App) {
        (self.call)(window, cx)
    }

    /// The focus of the trigger button.
    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }
}

type Trigger = Box<dyn Fn(bool, Toggle, &mut Window, &mut App) -> AnyElement>;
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
    shape: Shape,
    label: Option<SharedString>,
    held: bool,
}

impl Popover {
    /// A closed popover. `trigger` draws the element that opens it, on every frame, given whether
    /// the popover is open, the [`Toggle`] its click calls, and the window and app to read the
    /// owner's state from (a button with a dot that follows an entity, which hides its tooltip
    /// while open: `Button::icon(..).tooltip_hidden(open).track_focus(toggle.focus())
    /// .on_click(move |_, w, cx| toggle.call(w, cx))`); `content` draws what the panel holds, on
    /// every frame while it is open or closing. The panel is
    /// `<id>-menu`, over `<id>-backdrop`, and how far it is in is noted in `seen` under
    /// `<id>-fade`.
    pub fn new(
        id: impl Into<ElementId>,
        trigger: impl Fn(bool, Toggle, &mut Window, &mut App) -> AnyElement + 'static,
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
            shape: Rc::default(),
            label: None,
            held: false,
        }
    }

    /// A bubble held by its trigger: a tail points at it, and the rest of the window is dimmed while
    /// the panel is open, over the same time. How far is noted in `seen` under `<id>-veil`.
    pub fn held(mut self) -> Self {
        self.held = true;
        self
    }

    /// Which edge of the trigger the panel lines up with: the right one unless told otherwise.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// The panel's accessible name: what it is for, which its trigger alone says otherwise.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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
        // Escape goes to the focused element: the content takes the focus while it is open.
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Closes it and puts the focus back on the trigger button.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shut(cx) {
            window.focus(&self.trigger_focus, cx);
        }
    }

    /// Closes it where the owner has taken the focus away, as a navigation does: the focus is
    /// left alone.
    fn leave(&mut self, cx: &mut Context<Self>) {
        self.shut(cx);
    }

    fn shut(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.open {
            return false;
        }
        self.open = false;
        let now = cx.background_executor().now();
        self.fade.animate(0.0, PANEL, now, cx.reduce_motion());
        cx.notify();
        true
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
        let toggle = Toggle {
            call: {
                let popover = popover.clone();
                Rc::new(move |window, cx| {
                    popover
                        .update(cx, |popover, cx| popover.toggle(window, cx))
                        .ok();
                })
            },
            focus: self.trigger_focus.clone(),
            shape: self.shape.clone(),
        };
        let at = self.at.clone();
        // A held panel is placed by where the trigger was in the frame before: one that moved is drawn
        // again.
        let follows = self.held && self.open;
        let measure = canvas(
            move |bounds, window, _| {
                if at.replace(bounds) != bounds && follows {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        // Over the trigger, not after it, where it would stand by itself.
        .top_0()
        .left_0()
        .size_full();
        let root = div()
            .id(ElementId::NamedChild(
                Arc::new(self.id.clone()),
                "root".into(),
            ))
            .relative()
            .flex_none()
            .child((self.trigger)(self.open, toggle, window, cx))
            .child(measure);
        if t == 0.0 && !self.open {
            return root.test_support();
        }
        // While it closes, nothing is over the window to take a click. A click takes the focus
        // back to the trigger; a navigation leaves it where the owner put it.
        let dismiss = self.open.then(|| Dismissal {
            click: {
                let popover = popover.clone();
                Rc::new(move |window: &mut Window, cx: &mut App| {
                    popover
                        .update(cx, |popover, cx| popover.close(window, cx))
                        .ok();
                }) as Handler
            },
            navigate: Rc::new(move |_: &mut Window, cx: &mut App| {
                popover.update(cx, |popover, cx| popover.leave(cx)).ok();
            }),
        });
        let height = self.at.get().size.height;
        let height = if height > px(0.) {
            f32::from(height)
        } else {
            f32::from(look().sizes.icon_button)
        };
        // The content is where the focus goes and stays (Tab goes round its stops), and where Escape
        // is heard.
        let panel = div()
            .id(part(&self.id, "content"))
            .maybe_named(Role::Dialog, self.label.clone())
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if this.open && event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close(window, cx);
                    }
                }),
            )
            .child((self.content)(window, cx))
            .focus_trap(part(&self.id, "content"), &self.focus)
            .into_any_element();
        let width = Width::Fit(self.shape.get().width);
        if self.held {
            let at = self.at.get();
            return root
                .child(held_overlay(
                    &self.id,
                    at,
                    self.align,
                    width,
                    vec![panel],
                    dismiss,
                    self.open,
                    t,
                    window,
                    cx,
                ))
                .test_support();
        }
        root.child(list_overlay_with(
            &self.id,
            height,
            self.align,
            width,
            vec![panel],
            None,
            dismiss,
            self.open,
            t,
            window,
            cx,
        ))
        .test_support()
    }
}
