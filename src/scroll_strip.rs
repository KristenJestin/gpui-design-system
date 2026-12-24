//! `ScrollStrip`: tiles on one line that never wrap. It is as tall as its tallest tile whatever
//! their number; past its width it scrolls sideways (a mouse's wheel too), a thin bar along its
//! bottom saying how far it is scrolled and how much it shows. The bar is drawn over the tiles'
//! bottom edge, so the strip is not a pixel taller with it, and fades as a
//! [`ScrollArea`](crate::ScrollArea)'s does.
//!
//! [`ScrollStrip::reveal`] glides a tile into sight over [`PANEL`]: one that just joined, even
//! while it unfolds, or the one the keyboard is on. A scroll of the user's stops the glide.
//!
//! The strip takes the wheel while it can still move that way; at its end the wheel is what is
//! behind's.
//!
//! The screen keeps the [`StripHandle`]: the place, and the last tile revealed, are kept across
//! renders and while the strip is not drawn. Its parts, for a test: the strip `<id>`, the scrolling row `<id>-scroll`, the bar `<id>-scrollbar` (how far it
//! is shown, 0 to 1, for [`seen`](crate::seen)), drawn only while it shows.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, DispatchPhase, ElementId, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, ScrollEvent, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, TestSupportExt, Window, canvas, div, point, px,
};

use crate::ids::part;
use crate::interact::fade;
use crate::look::{Shaped as _, Surface};
use crate::motion::{HOVER, Motion, PANEL};
use crate::scroll_area::{BAR, BAR_MIN};
use crate::seen;
use crate::theme::palette;

/// What stays in sight beside a revealed tile, so that its neighbour shows there is more.
const BESIDE: Pixels = px(16.);

/// Where a [`ScrollStrip`] is scrolled, and the last tile it was asked to reveal: a strip drawn
/// again after a while away does not glide to it a second time.
#[derive(Clone, Default)]
pub struct StripHandle {
    scroll: ScrollHandle,
    glide: Rc<RefCell<Glide>>,
}

impl StripHandle {
    /// The place it is scrolled to, and what the last layout measured.
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }
}

#[derive(IntoElement)]
pub struct ScrollStrip {
    id: ElementId,
    handle: StripHandle,
    says: Option<(Role, SharedString)>,
    reveal: Option<(u64, usize)>,
    tiles: Vec<AnyElement>,
}

impl ScrollStrip {
    /// The strip `id`, scrolled by `handle`.
    pub fn new(id: impl Into<ElementId>, handle: &StripHandle) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            says: None,
            reveal: None,
            tiles: Vec::new(),
        }
    }

    /// What the strip is to a screen reader (a list), and the name it is told by; nothing unless
    /// said.
    pub fn role(mut self, role: Role, label: impl Into<SharedString>) -> Self {
        self.says = Some((role, label.into()));
        self
    }

    /// Glides the tile at `index` into sight, once for each new `request`: the same one can be
    /// given on every render, with the tile's index as it is now.
    pub fn reveal(mut self, request: u64, index: usize) -> Self {
        self.reveal = Some((request, index));
        self
    }
}

impl ParentElement for ScrollStrip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.tiles.extend(elements);
    }
}

/// A tile being brought into sight.
#[derive(Default)]
struct Glide {
    request: Option<u64>,
    running: bool,
    motion: Option<Motion>,
    /// Whether the motion was still under way in the frame before.
    moving: bool,
    from: Pixels,
    /// Where it last put the strip: anywhere else, the user scrolled.
    at: Pixels,
    /// Where the last layout said the tile is in sight.
    to: Option<Pixels>,
    /// The frames drawn: the first ones follow a layout from before the tile.
    frames: usize,
}

/// The offset that shows the tile at `index`, the closest to the one now.
fn in_sight(scroll: &ScrollHandle, index: usize) -> Option<Pixels> {
    let (tile, strip) = (scroll.bounds_for_item(index)?, scroll.bounds());
    let first = strip.left() - tile.left() + BESIDE;
    let last = strip.right() - tile.right() - BESIDE;
    // A tile wider than the strip shows its start.
    let to = scroll.offset().x.min(last).max(first);
    Some(to.clamp(-scroll.max_offset().x.max(px(0.)), px(0.)))
}

impl RenderOnce for ScrollStrip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let StripHandle { scroll, glide } = self.handle;
        if let Some((request, index)) = self.reveal {
            let mut glide = glide.borrow_mut();
            let here = scroll.offset().x;
            if glide.request != Some(request) {
                let mut motion = Motion::settled(0.0);
                motion.play(0.0, 1.0, Duration::ZERO, PANEL, now, reduce);
                *glide = Glide {
                    request: Some(request),
                    running: true,
                    motion: Some(motion),
                    moving: false,
                    from: here,
                    at: here,
                    to: None,
                    frames: 0,
                };
            } else if glide.running && (here - glide.at).abs() > px(1.) {
                glide.running = false;
            }
            if let (true, Some(motion)) = (glide.running, glide.motion) {
                glide.frames += 1;
                let to = in_sight(&scroll, index);
                if let Some(to) = to {
                    glide.at = glide.from + (to - glide.from) * motion.value(now);
                    scroll.set_offset(point(glide.at, scroll.offset().y));
                }
                // It ends once a layout made since the motion ended says the same place twice: a
                // tile that unfolds moves its own end, and the first frame after the motion still
                // reads the layout of the one before.
                let moving = motion.is_running(now);
                glide.running = moving || glide.moving || glide.frames < 3 || glide.to != to;
                glide.moving = moving;
                glide.to = to;
            }
            if glide.running {
                window.request_animation_frame();
            }
        }

        let bar_id = part(&self.id, "scrollbar");
        // The handle says what the last layout measured: when it changed, one more frame draws
        // the bar for it, and nothing is drawn again once it holds still.
        let width = scroll.bounds().size.width;
        let max = scroll.max_offset().x.max(px(0.));
        let measured = window.use_keyed_state(part(&self.id, "measured"), cx, |_, _| None);
        if *measured.read(cx) != Some((width, max)) {
            measured.update(cx, |last, _| *last = Some((width, max)));
            window.request_animation_frame();
        }
        let shown = fade(bar_id.clone(), max > px(0.), HOVER, window, cx);
        seen::note(&bar_id, shown);
        let bar = (shown > 0.0 && width > px(0.)).then(|| {
            let length = (width * (width / (width + max))).max(BAR_MIN).min(width);
            let scrolled = (-scroll.offset().x).clamp(px(0.), max);
            let left = if max > px(0.) {
                (width - length) * (scrolled / max)
            } else {
                px(0.)
            };
            div()
                .id(bar_id)
                .absolute()
                .bottom_0()
                .left(left)
                .h(BAR)
                .w(length)
                .surface(Surface::full().fill(p.faint.opacity(0.5 * shown)))
                .test_support()
        });
        let (watch, on_wheel) = keeps_wheel(&scroll, window.line_height());
        div()
            .id(self.id.clone())
            .when_some(self.says, |d, (role, label)| d.role(role).aria_label(label))
            .relative()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .id(part(&self.id, "scroll"))
                    .flex()
                    .w_full()
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .on_scroll(on_wheel)
                    .children(self.tiles)
                    .test_support(),
            )
            .child(watch)
            .children(bar)
            .test_support()
    }
}

/// What keeps the wheel on a sideways scroll: an element to draw beside it and the listener of its
/// `on_scroll`. While it can still move, the wheel is its own; at its end what is behind takes it,
/// except for a sideways push.
pub(crate) fn keeps_wheel(
    scroll: &ScrollHandle,
    line_height: Pixels,
) -> (
    impl IntoElement + use<>,
    impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static + use<>,
) {
    // GPUI has moved the content by then, never past its ends, and lets what is behind move
    // with it: where it was is read on the way down, before GPUI moves it.
    let was = Rc::new(Cell::new(px(0.)));
    let watch = {
        let (was, scroll) = (was.clone(), scroll.clone());
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        was.set(scroll.offset().x);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    };
    let wheeled = scroll.clone();
    let on_wheel = move |event: &ScrollEvent, _: &mut Window, cx: &mut App| {
        let delta = event.delta.pixel_delta(line_height);
        let max = wheeled.max_offset().x.max(px(0.));
        let moved = (wheeled.offset().x - was.get()).abs() > px(0.5);
        // A sideways push at the end would move what is behind up or down.
        let sideways = delta.x.abs() > delta.y.abs() && max > px(0.);
        if moved || sideways {
            cx.stop_propagation();
        }
    };
    (watch, on_wheel)
}
