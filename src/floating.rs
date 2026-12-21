//! `FloatingAction`: a button that floats by a point of the window, over the page, as the action a
//! text selection offers by the end of what is selected.
//!
//! The owner builds it on every frame with the point it stands by, or `None` once it has no reason
//! to be. It stands centred above the point, inside the window, and fades in over
//! [`HOVER`](crate::motion::HOVER) where it stands, never moving under a pointer on its way to it;
//! it moves at once to a new point, and fades out where it was when the point goes, drawn until it
//! has. It is drawn on the [`LIST`](crate::layer::LIST) layer on the card's colour, and a press on
//! it is its own from the first frame it is drawn, faint as it is: anywhere on its frame, its edge
//! too, is its click, and what is under it (the selection it acts on) does not hear it. At rest,
//! shown or not, nothing is redrawn.
//!
//! Its parts, for a test: the frame `<id>` (how far it is shown, 0 to 1, in `seen`), the button
//! `<id>-button`.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, BoxShadow, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, RenderOnce, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, Window, anchored, deferred, div, point, px,
};

use crate::button::Button;
use crate::icons::Icon;
use crate::ids::part;
use crate::layer;
use crate::look::{Shaped as _, Surface};
use crate::motion::{HOVER, Motion};
use crate::seen;
use crate::space;
use crate::theme::palette;

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// How far from the window's edges it stays.
const MARGIN: f32 = 8.;

/// A button by a point of the window: see the [module](self).
#[derive(IntoElement)]
pub struct FloatingAction {
    id: ElementId,
    label: SharedString,
    leading: Option<Icon>,
    at: Option<Point<Pixels>>,
    on_click: Option<OnClick>,
}

impl FloatingAction {
    /// The action `id`, its button saying `label`, shown nowhere yet.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            leading: None,
            at: None,
            on_click: None,
        }
    }

    /// The icon before its label.
    pub fn leading(mut self, glyph: Icon) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// The point of the window it stands above, or `None` to have it go.
    pub fn at(mut self, at: Option<Point<Pixels>>) -> Self {
        self.at = at;
        self
    }

    /// Called when its button is clicked.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

/// Where it is and how far it is shown.
struct Floating {
    shown: Motion,
    at: Point<Pixels>,
}

impl RenderOnce for FloatingAction {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(part(&self.id, "state"), cx, |_, _| Floating {
            shown: Motion::settled(0.0),
            at: point(px(0.), px(0.)),
        });
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let target = if self.at.is_some() { 1.0 } else { 0.0 };
        let (shown, at) = state.update(cx, |floating, _| {
            if let Some(at) = self.at {
                floating.at = at;
            }
            if floating.shown.target() != target {
                floating.shown.animate(target, HOVER, now, reduce);
            }
            if !floating.shown.is_running(now) {
                floating.shown.settle(now);
            }
            (floating.shown, floating.at)
        });
        let running = shown.is_running(now);
        if running {
            window.request_animation_frame();
        }
        let t = shown.value(now);
        seen::note(&self.id, t);
        if target == 0.0 && !running {
            return div().into_any_element();
        }
        let p = palette(cx);
        let button = Button::secondary(part(&self.id, "button"), self.label)
            .when_some(self.leading, |button, glyph| button.leading(glyph))
            .when_some(self.on_click.clone(), |button, on_click| {
                button.on_click(move |event, window, cx| {
                    // Its frame's click is the same one.
                    cx.stop_propagation();
                    on_click(event, window, cx)
                })
            });
        let frame = div()
            .id(self.id)
            .occlude()
            // The press is the button's: the selection under it stays.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // A press aimed at the button that lands on its edge is still the action's.
            .when_some(self.on_click, |frame, on_click| {
                frame
                    .cursor_pointer()
                    .on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .opacity(t)
            .p(space::XS)
            .surface(Surface::new(px(10.)).fill(p.card).line(p.line2))
            .drop_shadow(
                vec![BoxShadow {
                    color: p.shadow.opacity(0.5),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                }],
                &p,
            )
            .child(button)
            .test_support();
        let floating = anchored()
            .anchor(Anchor::BottomCenter)
            .position(at)
            .snap_to_window_with_margin(px(MARGIN))
            .child(div().pb(space::XS).child(frame));
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(deferred(floating).priority(layer::LIST))
            .into_any_element()
    }
}
