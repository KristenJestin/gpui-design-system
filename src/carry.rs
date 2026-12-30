//! Something carried from one place to another: [`Carry`] is what it is taken from (a row, a tile),
//! [`CarryPlace`] what takes it (a row, a panel), [`carrying`] says what is in the air.
//!
//! A press on a `Carry` that moves a few pixels takes what it stands for: a small card follows the
//! pointer and says what it is and, for several, how many. Under that distance the press is still
//! the click of what is inside. The place under the pointer is lit when it takes it, the innermost
//! one; one that refuses shows nothing and the cursor says no. Let go over a place that takes it,
//! the place is told, and nothing else is. Escape, a release anywhere else, a window that loses the
//! pointer or the focus give it up: the card goes back to where it was taken from, and nobody is
//! told. Nothing is dropped where it was taken from: a `Carry` hides what it holds, and what is
//! under it, from the pointer until the button comes up, which is also why a release there is no
//! click.
//!
//! What is carried is of any type of the application's, and a place takes the types it names. It is
//! GPUI's own drag and drop underneath, which holds the value, follows the pointer and finds where
//! it is dropped, so a plain `.on_drop` of that type hears it too. What GPUI does not do is here:
//! being told that it ended with nothing dropped, Escape and the focus, the way back, a hover that
//! fades and the cursor of a refusal.
//!
//! A [`ScrollArea`](crate::ScrollArea), and so a [`KeyList`](crate::KeyList), scrolls while something
//! is held near its top or its bottom, the faster the nearer, with reduced motion too: it follows
//! the hand. What was taken from a list that scrolled since goes back to where its row is now, or to
//! the edge it went past.
//!
//! **The keyboard does not carry.** An application that uses this gives the same by a menu or a key.
//!
//! The parts, for a test: the card `carried` (how far it is shown, 0 to 1, in `seen`), its count
//! `carried-count`, the light of a place `<id>-over` (in `seen` too), drawn only while it shows.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, AvailableSpace, Context, CursorStyle, DispatchPhase, Div,
    ElementId, Entity, EntityId, Global, HitboxBehavior, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    Pixels, Point, Render, RenderOnce, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Subscription, TestSupportExt, Window,
    WindowId, canvas, deferred, div, point, px,
};

use crate::a11y::Says as _;
use crate::ids::part;
use crate::interact::fade;
use crate::layer;
use crate::look::{Shaped as _, Surface};
use crate::motion::{HOVER, Motion, PANEL};
use crate::seen;
use crate::space;
use crate::theme::{palette, radius};
use crate::tokens::{Afloat, Round};
use crate::typography::{FontRole, Type as _};

/// How far the pointer goes, in pixels, before a press takes and is no longer a click.
const THRESHOLD: f64 = 4.;
/// Where the card is from the pointer, which it leaves free.
const AWAY: Point<Pixels> = Point {
    x: px(12.),
    y: px(10.),
};
/// The widest the name on the card is.
const WIDEST: Pixels = px(220.);
/// How near an edge of a list something is held for it to scroll, and how fast it does at the edge
/// itself, in pixels a second.
const EDGE: f32 = 36.;
const SPEED: f32 = 900.;
/// The longest a frame counts for: one that came late does not make the list leap.
const TICK: Duration = Duration::from_millis(50);

/// What is in the air, and what is on its way out of it.
#[derive(Default)]
struct Air {
    held: Option<Held>,
    leaving: Option<Leaving>,
}

impl Global for Air {}

struct Held {
    window: WindowId,
    what: Rc<dyn Any>,
    label: SharedString,
    count: usize,
    /// Where the pointer took it.
    start: Point<Pixels>,
    /// What draws the card on its way back: the list it was taken from, which stays when the row is
    /// scrolled out of sight, or else what it was taken from.
    drawer: Cell<EntityId>,
    /// That list, and how far it was scrolled then.
    list: RefCell<Option<(ScrollHandle, Pixels)>>,
    /// No frame was drawn since it was taken.
    fresh: Cell<bool>,
    /// The place under the pointer and whether it takes it: as this frame finds it, the innermost
    /// being drawn last, and as the last one did.
    found: Cell<Option<(EntityId, bool)>>,
    over: Cell<Option<(EntityId, bool)>>,
}

impl Held {
    /// Where it was taken from is now.
    fn home(&self) -> Point<Pixels> {
        let list = self.list.borrow();
        let Some((scroll, then)) = &*list else {
            return self.start;
        };
        let view = scroll.bounds();
        let y = self.start.y + scroll.offset().y - *then;
        point(self.start.x, y.max(view.top()).min(view.bottom()))
    }
}

struct Leaving {
    held: Held,
    from: Point<Pixels>,
    dropped: bool,
    gone: Motion,
}

/// What is carried, when it is a `T`: a place that is there only meanwhile is given to
/// [`presence`](crate::presence) with it. The window is drawn again when it is taken and when it no
/// longer is in the air.
pub fn carrying<T: 'static>(cx: &App) -> Option<Rc<T>> {
    held(cx)?.what.clone().downcast().ok()
}

/// GPUI ends a drag without a word: what it no longer holds is no longer carried.
fn held(cx: &App) -> Option<&Held> {
    let air = cx.try_global::<Air>()?;
    air.held.as_ref().filter(|_| cx.has_active_drag())
}

/// What GPUI no longer holds leaves the air. Every part calls it as it is drawn: GPUI draws the
/// whole window again when a drag ends.
fn settle(dropped: bool, window: &Window, cx: &mut App) {
    let here = window.window_handle().window_id();
    let ended = !cx.has_active_drag()
        && cx
            .try_global::<Air>()
            .and_then(|air| air.held.as_ref())
            .is_some_and(|held| held.window == here);
    if !ended {
        return;
    }
    let (now, reduce) = (cx.background_executor().now(), cx.reduce_motion());
    let from = window.mouse_position();
    let air = cx.global_mut::<Air>();
    air.leaving = air.held.take().map(|held| {
        let mut gone = Motion::settled(0.);
        gone.animate(1., if dropped { HOVER } else { PANEL }, now, reduce);
        Leaving {
            held,
            from,
            dropped,
            gone,
        }
    });
}

/// Whether there was something to give up.
fn give_up(window: &mut Window, cx: &mut App) -> bool {
    let was = held(cx).is_some() && cx.stop_active_drag(window);
    if was {
        settle(false, window, cx);
    }
    was
}

/// The card on its way out, for the one that draws it: back to where it was taken from, or fading
/// where it was dropped.
fn leaving(drawer: EntityId, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let now = cx.background_executor().now();
    let here = window.window_handle().window_id();
    let leaving = cx.try_global::<Air>()?.leaving.as_ref()?;
    let held = &leaving.held;
    if held.window != here || held.drawer.get() != drawer {
        return None;
    }
    if !leaving.gone.is_running(now) {
        cx.global_mut::<Air>().leaving = None;
        return None;
    }
    let t = leaving.gone.value(now);
    let from = leaving.from;
    let (to, shown) = match leaving.dropped {
        true => (from, 1. - t),
        // Seen for most of the way.
        false => (held.home(), 1. - t.powi(3)),
    };
    let at = point(
        from.x + (to.x - from.x) * t + AWAY.x,
        from.y + (to.y - from.y) * t + AWAY.y,
    );
    let card = card(held.label.clone(), held.count, shown, cx);
    window.request_animation_frame();
    // Drawn from the window's corner, as GPUI draws what it holds.
    let card = canvas(
        move |_, window, cx| {
            let mut card = card.into_any_element();
            card.prepaint_as_root(at, AvailableSpace::min_size(), window, cx);
            card
        },
        |_, mut card, window, cx| card.paint(window, cx),
    )
    .absolute();
    Some(deferred(card).with_priority(layer::DRAG).into_any_element())
}

/// The small card that follows the pointer.
fn card(label: SharedString, count: usize, shown: f32, cx: &App) -> impl IntoElement + use<> {
    let p = palette(cx);
    let id = ElementId::from("carried");
    seen::note(&id, shown);
    let several = (count > 1).then(|| {
        let count = SharedString::from(count.to_string());
        div()
            .id(part(&id, "count"))
            .says(count.clone())
            .flex_none()
            .px(px(6.))
            .mono(11.)
            .text_color(p.on_acc)
            .surface(Surface::full().fill(p.acc))
            .child(count)
            .test_support()
    });
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(space::step(space::SM))
        .px(px(10.))
        .py(px(6.))
        .opacity(shown)
        .surface(
            Surface::new(Round::Control.or(radius::LIST_ROW))
                .fill(p.card)
                .line(p.line2),
        )
        .afloat(Afloat::Held, 1., &p)
        .child(
            div()
                .flex_none()
                .max_w(WIDEST)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .ui_text()
                .text_in(FontRole::Ui, 12.5)
                .text_color(p.text)
                .child(label),
        )
        .children(several)
        .test_support()
}

/// What GPUI draws at the pointer. It lives as long as the drag, and so do the ways to end one
/// that GPUI does not know.
struct Ghost {
    label: SharedString,
    count: usize,
    /// Where in what it was taken from the pointer was: GPUI draws from that one's corner.
    grabbed: Point<Pixels>,
    shown: Motion,
    _ends: [Subscription; 2],
}

impl Ghost {
    fn new(
        label: SharedString,
        count: usize,
        grabbed: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut shown = Motion::settled(0.);
        let now = cx.background_executor().now();
        shown.animate(1., HOVER, now, cx.reduce_motion());
        // Wherever the focus is: a press takes, and moves no focus.
        let escape = cx.intercept_keystrokes(|event, window, cx| {
            if event.keystroke.key == "escape" && give_up(window, cx) {
                cx.stop_propagation();
            }
        });
        let focus = cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                give_up(window, cx);
            }
        });
        Self {
            label,
            count,
            grabbed,
            shown,
            _ends: [escape, focus],
        }
    }
}

impl Render for Ghost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if self.shown.is_running(now) {
            window.request_animation_frame();
        }
        div()
            .flex()
            .pl(self.grabbed.x + AWAY.x)
            .pt(self.grabbed.y + AWAY.y)
            .child(card(
                self.label.clone(),
                self.count,
                self.shown.value(now),
                cx,
            ))
            .child(canvas(|_, _, _| (), |_, _, window, cx| follow(window, cx)).absolute())
    }
}

/// The end of a frame, the card being drawn last: which place is under the pointer is known, also
/// when it is the place that moved. Then what ends a drag that GPUI would keep.
fn follow(window: &mut Window, cx: &mut App) {
    let Some(held) = held(cx) else { return };
    held.fresh.set(false);
    let found = held.found.take();
    if held.over.replace(found) != found {
        let cursor = match found {
            Some((_, false)) => CursorStyle::OperationNotAllowed,
            _ => CursorStyle::ClosedHand,
        };
        // It also draws the window again, where the places say it.
        window.defer(cx, move |window, cx| {
            cx.set_active_drag_cursor_style(cursor, window);
        });
    }
    window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
        // The button came up where nothing told of it.
        if phase == DispatchPhase::Capture && event.pressed_button != Some(MouseButton::Left) {
            give_up(window, cx);
        }
    });
    window.on_mouse_event(|_: &MouseExitEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            give_up(window, cx);
        }
    });
}

/// A [`ScrollArea`](crate::ScrollArea) being drawn: it scrolls when something is held near an edge,
/// and draws the card that goes back to one of its rows. `me` tells it from the others.
pub(crate) fn list(
    id: &ElementId,
    me: EntityId,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    settle(false, window, cx);
    let here = window.window_handle().window_id();
    if let Some(held) = held(cx).filter(|held| held.window == here) {
        let view = scroll.bounds();
        // One inside another is drawn after it, and is the one.
        if held.fresh.get() && view.contains(&held.start) {
            held.drawer.set(me);
            *held.list.borrow_mut() = Some((scroll.clone(), scroll.offset().y));
        }
        let at = window.mouse_position();
        let push = match view.contains(&at) {
            true => push(
                f32::from(at.y - view.top()),
                f32::from(view.bottom() - at.y),
            ),
            false => 0.,
        };
        let most = scroll.max_offset().y.max(px(0.));
        let was = scroll.offset();
        let goes = push < 0. && was.y < px(0.) || push > 0. && was.y > -most;
        let now = cx.background_executor().now();
        let last = window.use_keyed_state(part(id, "pushed"), cx, |_, _| None::<Instant>);
        let last = last.update(cx, |last, _| {
            std::mem::replace(last, goes.then_some(now)).unwrap_or(now)
        });
        if goes {
            let gone = now.saturating_duration_since(last).min(TICK);
            let to = was.y - px(push * SPEED * gone.as_secs_f32());
            scroll.set_offset(point(was.x, to.max(-most).min(px(0.))));
            window.request_animation_frame();
        }
    }
    leaving(me, window, cx)
}

/// How hard what is held `above` under the top of a list and `below` over its bottom pushes it: from
/// -1, up, to 1, down. The middle of a list too short for both edges pushes nothing.
fn push(above: f32, below: f32) -> f32 {
    let edge = EDGE.min((above + below) / 3.);
    if edge <= 0. {
        return 0.;
    }
    let near = |from: f32| (1. - from / edge).clamp(0., 1.);
    near(below) - near(above)
}

/// What a [`Carry`] remembers between frames.
#[derive(Default)]
struct Source {
    /// Where the button went down on it.
    down: Rc<Cell<Option<Point<Pixels>>>>,
    /// It was taken, and the button is still down.
    taken: bool,
}

type Take = Box<dyn FnOnce(Stateful<Div>, Taken) -> Stateful<Div>>;

/// What is needed to take it.
struct Taken {
    source: Entity<Source>,
    label: SharedString,
    count: usize,
}

impl Taken {
    fn start(
        &self,
        what: Rc<dyn Any>,
        grabbed: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Ghost> {
        self.source.update(cx, |source, _| source.taken = true);
        let held = Held {
            window: window.window_handle().window_id(),
            what,
            label: self.label.clone(),
            count: self.count,
            start: window.mouse_position(),
            drawer: Cell::new(self.source.entity_id()),
            list: RefCell::new(None),
            fresh: Cell::new(true),
            found: Cell::new(None),
            over: Cell::new(None),
        };
        *cx.default_global::<Air>() = Air {
            held: Some(held),
            leaving: None,
        };
        // Once GPUI holds it.
        window.defer(cx, |window, cx| {
            cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
        });
        let (label, count) = (self.label.clone(), self.count);
        cx.new(|cx| Ghost::new(label, count, grabbed, window, cx))
    }
}

/// What something is taken from, around a row or a tile whose click goes on working: see the
/// [module](self). It is a block, as wide as what it is in, and takes the styles of one
/// (`.size_full()` around a tile).
#[derive(IntoElement)]
pub struct Carry {
    id: ElementId,
    element: Stateful<Div>,
    take: Take,
    label: SharedString,
    count: usize,
    children: Vec<AnyElement>,
}

impl Carry {
    /// `what` is taken from it, called `label` on the card that follows the pointer: the name of the
    /// one, or a word for the several that are chosen. It is made for each row that is drawn, so it
    /// is cheap to clone: a key, a shared list of keys.
    pub fn new<T: Clone + 'static>(
        id: impl Into<ElementId>,
        what: T,
        label: impl Into<SharedString>,
    ) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()).relative(),
            id,
            take: Box::new(move |element, taken| {
                element.on_drag(what, move |what: &T, grabbed, window, cx| {
                    taken.start(Rc::new(what.clone()), grabbed, window, cx)
                })
            }),
            label: label.into(),
            count: 1,
            children: Vec::new(),
        }
    }

    /// How many are carried, which the card says when there are several.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }
}

impl Styled for Carry {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl ParentElement for Carry {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Carry {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        settle(false, window, cx);
        let source = window.use_keyed_state(part(&self.id, "carry"), cx, |_, _| Source::default());
        let back = leaving(source.entity_id(), window, cx);
        let taken = source.read(cx).taken;
        let listening = listening(source.clone(), cx);
        let element = (self.take)(
            self.element,
            Taken {
                source,
                label: self.label,
                count: self.count,
            },
        );
        element
            .children(self.children)
            // Last, so that it hears a move before GPUI does.
            .child(listening)
            .when(taken, |element| {
                element.child(div().absolute().inset_0().block_mouse_except_scroll())
            })
            .children(back)
            .test_support()
    }
}

/// Follows the button on a [`Carry`]: GPUI takes after 2 px, which a click may well move.
fn listening(source: Entity<Source>, cx: &App) -> impl IntoElement + use<> {
    let down = source.read(cx).down.clone();
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let pressed = down.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    let on = event.button == MouseButton::Left && bounds.contains(&event.position);
                    pressed.set(on.then_some(event.position));
                }
            });
            let up = {
                let down = down.clone();
                move |cx: &mut App| {
                    down.set(None);
                    if source.read(cx).taken {
                        source.update(cx, |source, cx| {
                            source.taken = false;
                            cx.notify();
                        });
                    }
                }
            };
            let released = up.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    released(cx);
                }
            });
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    if phase == DispatchPhase::Capture {
                        up(cx);
                    }
                    return;
                }
                let near = down
                    .get()
                    .is_some_and(|down| (event.position - down).magnitude() <= THRESHOLD);
                if phase == DispatchPhase::Bubble && near && !cx.has_active_drag() {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Whether what is carried is of a type it takes, and then whether it takes that one.
type Takes = Box<dyn Fn(&dyn Any, &App) -> Option<bool>>;

/// A place that takes what is carried, around any element, a row above all: see the
/// [module](self). It is a block, as wide as what it is in, and takes the styles of one.
#[derive(IntoElement)]
pub struct CarryPlace {
    id: ElementId,
    element: Stateful<Div>,
    takes: Vec<Takes>,
    children: Vec<AnyElement>,
}

impl CarryPlace {
    /// A place that takes nothing yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            element: div().id(id.clone()).relative(),
            id,
            takes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// It takes a `T` when `when` says so, asked while one is over it, and `dropped` is told of the
    /// one let go there. Called again for another type, it takes both.
    pub fn takes<T: 'static>(
        mut self,
        when: impl Fn(&T, &App) -> bool + 'static,
        dropped: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        let when = Rc::new(when);
        let asked = when.clone();
        self.takes.push(Box::new(move |what: &dyn Any, cx: &App| {
            what.downcast_ref().map(|what: &T| asked(what, cx))
        }));
        self.element = self.element.on_drop(move |what: &T, window, cx| {
            let takes = when(what, cx);
            settle(takes, window, cx);
            if takes {
                dropped(what, window, cx);
            }
        });
        self
    }
}

impl Styled for CarryPlace {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl ParentElement for CarryPlace {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CarryPlace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        settle(false, window, cx);
        let me = window
            .use_keyed_state(part(&self.id, "place"), cx, |_, _| ())
            .entity_id();
        let (what, over) = match held(cx) {
            Some(held) => (Some(held.what.clone()), held.over.get() == Some((me, true))),
            None => (None, false),
        };
        let light = part(&self.id, "over");
        let t = fade(light.clone(), over, HOVER, window, cx);
        seen::note(&light, t);
        let p = palette(cx);
        let takes = self.takes;
        // Before what it holds, so that a place inside is found after it.
        let finding = what.map(|what| {
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, cx| {
                    if !hitbox.is_hovered(window) {
                        return;
                    }
                    let takes = takes.iter().find_map(|takes| takes(&*what, cx));
                    if let (Some(takes), Some(held)) = (takes, held(cx)) {
                        held.found.set(Some((me, takes)));
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        });
        let shape = || div().absolute().inset_0();
        self.element
            .children(finding)
            // The fill is behind what it holds, the line around it.
            .when(t > 0., |element| {
                element.child(shape().surface(
                    Surface::new(Round::Control.or(radius::LIST_ROW)).fill(p.hover.opacity(t)),
                ))
            })
            .children(self.children)
            .when(t > 0., |element| {
                element.child(
                    shape()
                        .id(light)
                        .surface(
                            Surface::new(Round::Control.or(radius::LIST_ROW))
                                .line(p.acc.opacity(t)),
                        )
                        .test_support(),
                )
            })
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearer_an_edge_the_harder_it_pushes() {
        assert_eq!(push(100., 100.), 0.);
        assert_eq!(push(0., 200.), -1.);
        assert_eq!(push(200., 0.), 1.);
        assert!(push(10., 190.) < push(20., 180.));
        assert_eq!(push(15., 15.), 0., "the middle of a short list");
        assert_eq!(push(0., 0.), 0., "a list with no height");
    }
}
