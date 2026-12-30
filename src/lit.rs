//! `Lit`: something that was looked for, shown where it is: what scrolls brings it into sight over
//! [`PANEL`], and it is lit for a moment, its light fading in and out over the same. What unfolds
//! around it meanwhile (a fold it was in) is followed.
//!
//! The screen draws each thing that can be found in one, all the time, and says which is asked for by
//! a request: a counter of its own, another number for another search. With reduced motion it is
//! there at once, and the light comes and goes without a fade.
//!
//! The keyboard goes to it, so that Tab goes on from there and a screen reader says what it is.
//!
//! Its parts, for a test: the element `<id>`, and how far it is lit, for [`seen`](crate::seen),
//! `<id>-light`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Styled, Task,
    TestSupportExt, Window, canvas, div, px,
};

use crate::a11y::Says as _;
use crate::follow::Glide;
use crate::ids::part;
use crate::interact::fade;
use crate::look::{Shaped as _, Surface};
use crate::motion::PANEL;
use crate::space;
use crate::theme::palette;
use crate::tokens::Round;

/// How long it stays lit, its fades included.
pub const LIT: Duration = Duration::from_millis(1700);
/// How far the light goes past what it is on, and how strong it is.
const AROUND: f32 = 4.;
const STRENGTH: f32 = 0.18;
/// How many frames it waits for a column that was never laid out.
const FRAMES: usize = 30;

struct Light {
    /// The last request it answered.
    asked: Option<usize>,
    on: bool,
    focus: FocusHandle,
    /// Puts it out.
    out: Option<Task<()>>,
    way: Rc<RefCell<Way>>,
}

/// The way of the column to it.
struct Way {
    glide: Glide,
    /// The frames it still waits for a column that was never laid out.
    waits: usize,
}

#[derive(IntoElement)]
pub struct Lit {
    id: ElementId,
    name: SharedString,
    request: Option<usize>,
    scroll: Option<ScrollHandle>,
    content: AnyElement,
}

impl Lit {
    /// `content`, lit once for each new `request`; `None` while another thing, or nothing, is asked
    /// for, which puts its light out. `name` is what a screen reader says as the keyboard comes to it.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        request: Option<usize>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            request,
            scroll: None,
            content: content.into_any_element(),
        }
    }

    /// What scrolls it: it is brought to its middle when it is not whole in sight.
    pub fn scrolled_by(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }
}

/// Whether `at` is whole in sight in the column.
fn is_in_sight(at: Bounds<Pixels>, scroll: &ScrollHandle) -> bool {
    let view = scroll.bounds();
    at.top() >= view.top() + space::SM && at.bottom() <= view.bottom() - space::SM
}

/// The offset that shows `at` in the middle of the column.
fn middle(at: Bounds<Pixels>, scroll: &ScrollHandle) -> Pixels {
    let (view, here) = (scroll.bounds(), scroll.offset().y);
    // One taller than the column shows its start.
    let by = match at.size.height > view.size.height {
        true => view.top() + space::LG - at.top(),
        false => view.center().y - at.center().y,
    };
    (here + by).clamp(-scroll.max_offset().y.max(px(0.)), px(0.))
}

impl RenderOnce for Lit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let state = window.use_keyed_state(part(&self.id, "lit"), cx, |_, cx| Light {
            asked: None,
            on: false,
            focus: cx.focus_handle(),
            out: None,
            way: Rc::new(RefCell::new(Way {
                glide: Glide::new(),
                waits: 0,
            })),
        });
        let (on, focus, way) = {
            let light = state.read(cx);
            (light.on, light.focus.clone(), light.way.clone())
        };
        let light = part(&self.id, "light");
        let t = fade(light.clone(), on, PANEL, window, cx);
        crate::seen::note(&light, t);
        // Known once the frame after it is asked for: the focus comes to what is drawn.
        let mut has_keyboard = focus.is_focused(window);
        if state.read(cx).asked != self.request {
            let asked = self.request;
            state.update(cx, |light, cx: &mut Context<Light>| {
                light.asked = asked;
                if asked.is_none() {
                    // Another one is found: this one lets go of the column and of its light.
                    (light.on, light.out) = (false, None);
                    let mut way = light.way.borrow_mut();
                    (way.waits, way.glide) = (0, Glide::new());
                    return;
                }
                light.on = true;
                light.out = Some(cx.spawn(async move |light, cx| {
                    cx.background_executor()
                        .timer(LIT.saturating_sub(PANEL))
                        .await;
                    light
                        .update(cx, |light, cx| {
                            light.on = false;
                            cx.notify();
                        })
                        .ok();
                }));
            });
            if asked.is_some() {
                has_keyboard = true;
                way.borrow_mut().waits = FRAMES;
                let focus = focus.clone();
                window.defer(cx, move |window, cx| window.focus(&focus, cx));
                // The light comes from nothing, also on what is drawn for the first time.
                window.request_animation_frame();
            }
        }
        let probe = self.scroll.map(|scroll| {
            if way.borrow_mut().glide.step(&scroll, cx) {
                window.request_animation_frame();
            }
            canvas(
                move |at, window, cx| {
                    let Way { glide, waits } = &mut *way.borrow_mut();
                    if *waits > 0 {
                        *waits -= 1;
                        if scroll.bounds().size.height > px(0.) {
                            *waits = 0;
                            glide.watch(cx);
                        }
                    }
                    // What it is in may unfold: it is looked at until then. On its way it goes to the
                    // middle, not only into sight.
                    let to = match glide.is_running() || !is_in_sight(at, &scroll) {
                        true => middle(at, &scroll),
                        false => scroll.offset().y,
                    };
                    if glide.aim(to, &scroll, cx) || *waits > 0 {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
        });
        let around = (t > 0.).then(|| {
            let round = Round::Control.or(px(8.)).grown(AROUND);
            div()
                .absolute()
                .inset(px(-AROUND))
                .surface(Surface::new(round).fill(p.acc.opacity(STRENGTH * t)))
        });
        div()
            .id(self.id)
            .named(Role::Group, self.name)
            .relative()
            .w_full()
            .children(around)
            .children(probe)
            .child(div().relative().child(self.content))
            .test_support()
            // Only while it has the keyboard: a press on it would take the caret from a field.
            .when(has_keyboard, |d| d.track_focus(&focus))
    }
}
