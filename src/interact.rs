//! Hover and press, shared by every clickable component: the hover background fades in over
//! [`HOVER`], a button shrinks a little over [`PRESS`] while it is held.
//!
//! The state lives in the element's keyed state; it is touched only by the pointer, so nothing
//! here runs at rest.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Div, Element, ElementId, Entity, FocusHandle, Global, Hsla, InteractiveElement,
    IntoElement, MouseButton, NavigationDirection, RenderOnce, Stateful,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, WindowId, div,
};

use crate::color::mix;
use crate::ids::part;
use crate::inert::is_inert;
use crate::motion::{HOVER, Motion, PANEL, PRESS, PRESSED};
use crate::theme::palette;

/// The one place of a selectable text where the pointer is the I-beam: every paragraph, list and
/// gap of a message sits inside it. A text view sets the I-beam over its own lines alone, so the
/// pointer crossing the space between two of them (or between two views) fell back to the arrow
/// and back at once, which flickered; here it keeps the I-beam from the first line to the last,
/// and is the arrow everywhere else. A link inside still shows its hand.
pub fn text_region(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id).cursor_text()
}

/// The mouse's back and forward buttons dismiss what `element` belongs to, as a click outside
/// it does: an open list, a modal, a drawer. The window's history does not see them.
pub fn dismiss_on_navigate<E: InteractiveElement>(
    element: E,
    dismiss: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> E {
    [NavigationDirection::Back, NavigationDirection::Forward]
        .into_iter()
        .fold(element, |element, direction| {
            let dismiss = dismiss.clone();
            element.on_mouse_down(MouseButton::Navigate(direction), move |_, window, cx| {
                cx.stop_propagation();
                dismiss(window, cx);
            })
        })
}

/// The overlays open, the first opened first, each with how it is dismissed. A key has no pointer
/// to say which one it is meant for, and no focus inside the overlay: the window's root asks for
/// the topmost.
///
/// The global itself is never written once set: an overlay says it is open each time it is drawn,
/// and GPUI draws a view again in every frame when what it read is written in every frame.
#[derive(Default)]
struct Overlays(RefCell<Vec<Overlay>>);

struct Overlay {
    window: WindowId,
    /// Alive for as long as the overlay is drawn open, by a view drawn again or kept as it was:
    /// one that closed, or that is gone with its page, is open no more, whoever is drawn then.
    drawn: Weak<()>,
    dismiss: Dismiss,
    /// A dialog or a list: the keys are its own while it is open.
    holds_keys: bool,
}

type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

impl Global for Overlays {}

/// An open overlay says, as it is drawn, how it is dismissed. One that is not drawn open (closed,
/// or closing) does not say it. `id` is its own in the view that draws it.
pub fn open_overlay(
    id: ElementId,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    say_open(id, Rc::new(dismiss), false, window, cx);
}

/// [`open_overlay`] for a dialog or a list, which holds the keys while it is open.
pub(crate) fn open_holding_overlay(
    id: ElementId,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    say_open(id, Rc::new(dismiss), true, window, cx);
}

fn say_open(id: ElementId, dismiss: Dismiss, holds_keys: bool, window: &mut Window, cx: &mut App) {
    // GPUI lets go of an element's state in the first frame that does not ask for it.
    let drawn = window
        .use_keyed_state(part(&id, "open"), cx, |_, _| Rc::new(()))
        .read(cx)
        .clone();
    let window = window.window_handle().window_id();
    if !cx.has_global::<Overlays>() {
        cx.set_global(Overlays::default());
    }
    let mut open = cx.global::<Overlays>().0.borrow_mut();
    open.retain(|known| known.drawn.strong_count() > 0);
    let drawn = Rc::downgrade(&drawn);
    match open.iter_mut().find(|known| known.drawn.ptr_eq(&drawn)) {
        // Drawn again, it keeps its place: another may have opened over it.
        Some(known) => known.dismiss = dismiss,
        None => open.push(Overlay {
            window,
            drawn,
            dismiss,
            holds_keys,
        }),
    }
}

/// Whether a dialog or a list (a menu, a select) was drawn open in the last frame: the window's
/// own shortcuts leave the keys to it. Asked as a key or a press comes, never as a view is drawn:
/// nothing draws it again when the answer changes.
pub fn keys_held(cx: &App) -> bool {
    cx.try_global::<Overlays>().is_some_and(|open| {
        let open = open.0.borrow();
        open.iter()
            .any(|overlay| overlay.holds_keys && overlay.drawn.strong_count() > 0)
    })
}

/// Whether anything is open over the page of `window`: a dialog, a list, a drawer.
pub(crate) fn overlay_open(window: &Window, cx: &App) -> bool {
    let here = window.window_handle().window_id();
    cx.try_global::<Overlays>().is_some_and(|open| {
        let open = open.0.borrow();
        open.iter()
            .any(|overlay| overlay.window == here && overlay.drawn.strong_count() > 0)
    })
}

/// Dismisses the topmost open overlay, as the mouse's back and forward buttons do. Whether there
/// was one.
pub fn dismiss_top_overlay(window: &mut Window, cx: &mut App) -> bool {
    let here = window.window_handle().window_id();
    let top = cx.try_global::<Overlays>().and_then(|open| {
        let open = open.0.borrow();
        open.iter()
            .rev()
            .find(|overlay| overlay.window == here && overlay.drawn.strong_count() > 0)
            .map(|overlay| overlay.dismiss.clone())
    });
    let Some(dismiss) = top else {
        return false;
    };
    dismiss(window, cx);
    true
}

/// An element of a screen with a hover that fades in over [`HOVER`], as every button's does.
/// `paint` gets the element and how far the hover is (0 to 1) and sets what changes with it: a
/// background (`p.hover.opacity(t)`), an ink (`mix(from, to, t)`). GPUI's own `.hover(..)`
/// switches at once, which is never used in the window. The element needs an id.
pub fn hoverable(
    element: Stateful<Div>,
    paint: impl FnOnce(Stateful<Div>, f32) -> Stateful<Div> + 'static,
) -> Hoverable {
    Hoverable {
        element,
        chosen: None,
        presses: false,
        focus: None,
        paint: Box::new(move |element, hover, _| paint(element, hover)),
    }
}

/// [`hoverable`] for an element that also answers a press, as a button does: `paint` also gets
/// how far it is pressed (0 to 1), which moves over [`PRESS`] as the button goes down and up.
/// A field that opens something (the top bar's search).
pub fn pressable(
    element: Stateful<Div>,
    paint: impl FnOnce(Stateful<Div>, f32, f32) -> Stateful<Div> + 'static,
) -> Hoverable {
    Hoverable {
        element,
        chosen: None,
        presses: true,
        focus: None,
        paint: Box::new(paint),
    }
}

/// [`hoverable`] for an element that is also one of a set that can be the chosen one (a selected
/// row): `paint` also gets how far it is the chosen one (0 to 1), which moves over [`PANEL`]
/// when `chosen` changes.
pub fn selectable(
    element: Stateful<Div>,
    chosen: bool,
    paint: impl FnOnce(Stateful<Div>, f32, f32) -> Stateful<Div> + 'static,
) -> Hoverable {
    Hoverable {
        element,
        chosen: Some(chosen),
        presses: false,
        focus: None,
        paint: Box::new(paint),
    }
}

#[derive(IntoElement)]
pub struct Hoverable {
    element: Stateful<Div>,
    chosen: Option<bool>,
    presses: bool,
    focus: Option<FocusHandle>,
    paint: Box<dyn FnOnce(Stateful<Div>, f32, f32) -> Stateful<Div>>,
}

impl Hoverable {
    /// The element is what `focus` is on.
    pub(crate) fn track_focus(mut self, focus: Option<FocusHandle>) -> Self {
        self.focus = focus;
        self
    }
}

impl RenderOnce for Hoverable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Element::id(&self.element).expect("a hoverable element has an id");
        let (state, sample) = feel(&id, window, cx);
        // The third value is the choice's, or the press's for a pressable element.
        let third = match self.chosen {
            Some(on) => choose(&state, on, window, cx),
            None if self.presses => (1.0 - sample.scale) / (1.0 - PRESSED),
            None => 0.0,
        };
        wire(
            (self.paint)(self.element, sample.hover, third),
            state,
            self.presses,
        )
        .test_support()
        // After `test_support`, which tells a test only of a focus given from there on.
        .when_some(self.focus, |d, focus| d.track_focus(&focus))
    }
}

/// Puts the button of `feel` down or lets it up over [`PRESS`], for a hold the pointer may not
/// be what makes or ends.
pub(crate) fn press(feel: &Entity<Feel>, down: bool, cx: &mut App) {
    let target = if down { PRESSED } else { 1.0 };
    update(feel, cx, |f, now, reduce| {
        f.press.animate(target, PRESS, now, reduce)
    });
}

pub(crate) struct Feel {
    hover: Motion,
    press: Motion,
    /// How far a choice button is the chosen one; unset for a button that is not a choice.
    chosen: Option<Motion>,
}

/// The hover (0 to 1) and press scale (1 to [`PRESSED`]) to draw now.
#[derive(Clone, Copy)]
pub(crate) struct Sample {
    pub hover: f32,
    pub scale: f32,
}

pub(crate) fn feel(id: &ElementId, window: &mut Window, cx: &mut App) -> (Entity<Feel>, Sample) {
    let key = ElementId::NamedChild(Arc::new(id.clone()), "feel".into());
    let state = window.use_keyed_state(key, cx, |_, _: &mut Context<Feel>| Feel {
        hover: Motion::settled(0.0),
        press: Motion::settled(1.0),
        chosen: None,
    });
    let now = cx.background_executor().now();
    let feel = state.read(cx);
    if feel.hover.is_running(now)
        || feel.press.is_running(now)
        || feel.chosen.is_some_and(|chosen| chosen.is_running(now))
    {
        window.request_animation_frame();
    }
    let sample = Sample {
        hover: feel.hover.value(now),
        scale: feel.press.value(now),
    };
    (state, sample)
}

/// How far a state is on (0 to 1), moving over `duration` when `on` changes: a focus ring, a
/// highlight. `id` keeps the state; a state first drawn on is simply on.
pub fn fade(
    id: impl Into<ElementId>,
    on: bool,
    duration: std::time::Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    fade_from(Motion::settled, id.into(), on, duration, window, cx)
}

/// [`fade`] for how large a small thing is drawn (a tick, a dot), along the curve of small things:
/// it may be a little over 1 on the way, never under 0.
pub(crate) fn grow(
    id: impl Into<ElementId>,
    on: bool,
    duration: std::time::Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let small = |value| Motion::settled(value).small();
    fade_from(small, id.into(), on, duration, window, cx).max(0.)
}

fn fade_from(
    at: impl Fn(f32) -> Motion + 'static,
    id: ElementId,
    on: bool,
    duration: std::time::Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let key = ElementId::NamedChild(Arc::new(id), "fade".into());
    let state = window.use_keyed_state(key, cx, move |_, _| at(if on { 1.0 } else { 0.0 }));
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let target = if on { 1.0 } else { 0.0 };
    let motion = state.update(cx, |motion, _| {
        if motion.target() != target {
            motion.animate(target, duration, now, reduce);
        }
        *motion
    });
    if motion.is_running(now) {
        window.request_animation_frame();
    }
    motion.value(now)
}

/// How far the focus ring of the element `id`, which `focus` is on, is in (0 to 1), moving over
/// [`HOVER`], and its colour. It says where the keyboard is: a focus the pointer gave shows none.
/// Its colour is the palette's `focus`, or the ink's, the one that reads on a card whatever the
/// theme: `focus_ring` is the glow around a field, a step from the card. A test reads both in `seen`
/// under `<id>-focus-ring`.
pub(crate) fn focus_ring(
    id: &ElementId,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> (f32, Hsla) {
    let on = focus.is_focused(window) && window.last_input_was_keyboard();
    let id = part(id, "focus-ring");
    let ring = fade(id.clone(), on, HOVER, window, cx);
    let ink = palette(cx).ring_ink();
    crate::seen::note(&id, ring);
    crate::seen::note_colour(&id, ink);
    (ring, ink)
}

/// The ink of a state (or any colour) that moves to `target` over `duration` when it changes:
/// a step of a setup going from to do to running to done. `id` keeps the colour; one first drawn
/// is simply there.
pub fn tint(
    id: impl Into<ElementId>,
    target: Hsla,
    duration: std::time::Duration,
    window: &mut Window,
    cx: &mut App,
) -> Hsla {
    let key = ElementId::NamedChild(Arc::new(id.into()), "tint".into());
    let state = window.use_keyed_state(key, cx, move |_, _| Tint {
        from: target,
        to: target,
        motion: Motion::settled(1.0),
    });
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let (color, running) = state.update(cx, |tint, _| {
        if tint.to != target {
            tint.from = mix(tint.from, tint.to, tint.motion.value(now));
            tint.to = target;
            tint.motion
                .play(0.0, 1.0, Duration::ZERO, duration, now, reduce);
        }
        (
            mix(tint.from, tint.to, tint.motion.value(now)),
            tint.motion.is_running(now),
        )
    });
    if running {
        window.request_animation_frame();
    }
    color
}

struct Tint {
    from: Hsla,
    to: Hsla,
    motion: Motion,
}

/// Moves a choice button toward `chosen` over [`PANEL`] and says how far it is now (0 to 1). A
/// button first drawn chosen is simply chosen.
pub(crate) fn choose(feel: &Entity<Feel>, chosen: bool, window: &mut Window, cx: &mut App) -> f32 {
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let target = if chosen { 1.0 } else { 0.0 };
    let motion = feel.update(cx, |feel, _| {
        let motion = feel.chosen.get_or_insert(Motion::settled(target));
        if motion.target() != target {
            motion.animate(target, PANEL, now, reduce);
        }
        *motion
    });
    if motion.is_running(now) {
        window.request_animation_frame();
    }
    motion.value(now)
}

/// Listens to the pointer on `element`, driving `feel`.
pub(crate) fn wire(element: Stateful<Div>, feel: Entity<Feel>, presses: bool) -> Stateful<Div> {
    wire_with(element, feel, presses, |_, _| {})
}

/// [`wire`], also telling `also` each time the pointer enters or leaves (an element has one hover
/// listener: a second one would replace this).
pub(crate) fn wire_with(
    element: Stateful<Div>,
    feel: Entity<Feel>,
    presses: bool,
    also: impl Fn(bool, &mut App) + 'static,
) -> Stateful<Div> {
    // What leaves with its list is not lit by a pointer that is no longer its own.
    if is_inert() {
        return element;
    }
    let on_hover = feel.clone();
    let element = element.on_hover(move |hovered, _, cx| {
        let target = if *hovered { 1.0 } else { 0.0 };
        update(&on_hover, cx, |f, now, reduce| {
            f.hover.animate(target, HOVER, now, reduce)
        });
        also(*hovered, cx);
    });
    if !presses {
        return element;
    }
    let down = feel.clone();
    let up = feel.clone();
    element
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            update(&down, cx, |f, now, reduce| {
                f.press.animate(PRESSED, PRESS, now, reduce)
            });
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            update(&up, cx, |f, now, reduce| {
                f.press.animate(1.0, PRESS, now, reduce)
            });
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            update(&feel, cx, |f, now, reduce| {
                f.press.animate(1.0, PRESS, now, reduce)
            });
        })
}

fn update(feel: &Entity<Feel>, cx: &mut App, f: impl FnOnce(&mut Feel, std::time::Instant, bool)) {
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    feel.update(cx, |feel, cx| {
        f(feel, now, reduce);
        cx.notify();
    });
}
