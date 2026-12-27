//! `ScrollStrip`: tiles on one line that never wrap. It is as tall as its tallest tile whatever
//! their number; past its width it scrolls sideways (a mouse's wheel too), a thin bar along its
//! bottom saying how far it is scrolled and how much it shows. The bar is drawn over the tiles'
//! bottom edge, so the strip is not a pixel taller with it, and fades as a
//! [`ScrollArea`](crate::ScrollArea)'s does.
//!
//! [`ScrollStrip::reveal`] glides a tile into sight over [`PANEL`]: one that just joined, even
//! while it unfolds, or the one the keyboard is on. A scroll of the user's stops the glide.
//!
//! [`ScrollStrip::arrows`] puts the tiles between two arrow buttons while they do not all fit. An
//! arrow glides them on by most of what is in sight over [`PANEL`], and is off at its end; both
//! unfold as the tiles come to be too many, and fold away once they fit again. A stop of the Tab key
//! in a tile out of sight is then brought into sight as the keyboard reaches it.
//!
//! The strip takes the wheel while it can still move that way; at its end the wheel is what is
//! behind's.
//!
//! The screen keeps the [`StripHandle`]: the place, and the last tile revealed, are kept across
//! renders and while the strip is not drawn. Its parts, for a test: the strip `<id>`, the scrolling row `<id>-scroll`, the bar `<id>-scrollbar` (how far it
//! is shown, 0 to 1, for [`seen`](crate::seen)), drawn only while it shows; the arrows `<id>-before`
//! and `<id>-after`, how far they are in under `<id>-arrows`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, DispatchPhase, ElementId, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Pixels, RenderOnce, Role, ScrollEvent, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, div, point, px,
};

use crate::button::Button;
use crate::follow::told_stop;
use crate::icons::Icon;
use crate::ids::part;
use crate::interact::fade;
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PANEL};
use crate::scroll_area::{BAR, BAR_MIN};
use crate::seen;
use crate::theme::palette;

/// What stays in sight beside a revealed tile, so that its neighbour shows there is more.
const BESIDE: Pixels = px(16.);
/// The space between an arrow and the tiles, and the one under it: the tiles leave as much to the
/// bar.
const ARROW_GAP: f32 = 6.;
/// How much of what is in sight an arrow scrolls: a tile cut at one edge is whole at the other.
const PAGE: f32 = 0.8;

/// Where a [`ScrollStrip`] is scrolled, and the last tile it was asked to reveal: a strip drawn
/// again after a while away does not glide to it a second time.
#[derive(Clone, Default)]
pub struct StripHandle {
    scroll: ScrollHandle,
    glide: Rc<RefCell<Glide>>,
    paging: Rc<RefCell<Paging>>,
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
    arrows: bool,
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
            arrows: false,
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

    /// Two arrows, one on each side of the tiles, while they do not all fit: each is a stop of the
    /// Tab key, off once there is nothing more its way.
    pub fn arrows(mut self) -> Self {
        self.arrows = true;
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

/// The strip on its way to where an arrow or the keyboard sends it.
#[derive(Default)]
struct Paging {
    motion: Option<Motion>,
    from: Pixels,
    to: Pixels,
    /// Where it last put the strip: anywhere else, the user scrolled.
    at: Pixels,
    /// What had the focus when the strip was last laid out.
    focus: Option<FocusHandle>,
    /// How wide the strip is, its arrows included.
    width: Pixels,
}

impl StripHandle {
    /// Glides the strip to `to` from where it is; a tile being revealed gives way.
    fn glide_to(&self, to: Pixels, cx: &App) {
        let here = self.scroll.offset().x;
        let to = to.clamp(-self.scroll.max_offset().x.max(px(0.)), px(0.));
        let mut motion = Motion::settled(0.0);
        let now = cx.background_executor().now();
        motion.play(0.0, 1.0, Duration::ZERO, PANEL, now, cx.reduce_motion());
        self.glide.borrow_mut().running = false;
        let mut paging = self.paging.borrow_mut();
        (paging.from, paging.to, paging.at) = (here, to, here);
        paging.motion = Some(motion);
    }

    /// An arrow's click: most of what is in sight further, from where the last one goes.
    fn page(&self, on: bool, cx: &App) {
        let base = {
            let paging = self.paging.borrow();
            match paging.motion {
                Some(_) => paging.to,
                None => self.scroll.offset().x,
            }
        };
        let by = self.scroll.bounds().size.width * PAGE;
        self.glide_to(if on { base - by } else { base + by }, cx);
    }

    /// Moves the strip on, and says whether another frame is needed.
    fn step(&self, cx: &App) -> bool {
        let mut paging = self.paging.borrow_mut();
        let Some(motion) = paging.motion else {
            return false;
        };
        let here = self.scroll.offset();
        if (here.x - paging.at).abs() > px(1.) {
            paging.motion = None;
            return false;
        }
        let now = cx.background_executor().now();
        paging.at = paging.from + (paging.to - paging.from) * motion.value(now);
        self.scroll.set_offset(point(paging.at, here.y));
        let running = motion.is_running(now);
        if !running {
            paging.motion = None;
        }
        running
    }

    /// The strip is laid out, `stop` being where the stop in it that has the focus is: one the
    /// keyboard has just reached is brought into sight. Whether the strip starts to move.
    fn follow(&self, stop: Option<Bounds<Pixels>>, window: &Window, cx: &App) -> bool {
        let focus = window.focused(cx);
        if self.paging.borrow().focus == focus {
            return false;
        }
        self.paging.borrow_mut().focus = focus;
        let Some(stop) = stop.filter(|_| window.last_input_was_keyboard()) else {
            return false;
        };
        let view = self.scroll.bounds();
        let first = view.left() - stop.left() + BESIDE;
        let last = view.right() - stop.right() - BESIDE;
        let by = px(0.).min(last).max(first);
        // One in sight stays where it is, at the very edge too.
        if by == px(0.) || (stop.left() >= view.left() && stop.right() <= view.right()) {
            return false;
        }
        self.glide_to(self.scroll.offset().x + by, cx);
        true
    }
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
        let handle = self.handle;
        let (scroll, glide) = (handle.scroll.clone(), handle.glide.clone());
        if let Some((request, index)) = self.reveal {
            let mut glide = glide.borrow_mut();
            let here = scroll.offset().x;
            if glide.request != Some(request) {
                handle.paging.borrow_mut().motion = None;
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

        if handle.step(cx) {
            window.request_animation_frame();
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
        let strip = div()
            .id(self.id.clone())
            .when_some(self.says, |d, (role, label)| d.role(role).aria_label(label))
            .relative()
            .w_full()
            .min_w_0();
        let row = div()
            .id(part(&self.id, "scroll"))
            .flex()
            .w_full()
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .on_scroll(on_wheel)
            .children(self.tiles)
            .test_support();
        if !self.arrows {
            return strip
                .child(row)
                .child(watch)
                .children(bar)
                .test_support()
                .into_any_element();
        }

        // The tiles are too many when they do not fit without the arrows, whose room is not
        // counted: they would come and go in turn.
        let whole = handle.paging.borrow().width;
        let many = whole > px(0.) && width + max > whole + px(0.5);
        let arrows_id = part(&self.id, "arrows");
        let shown = fade(arrows_id.clone(), many, PANEL, window, cx);
        seen::note(&arrows_id, shown);
        let scrolled = -scroll.offset().x;
        let side = f32::from(look().sizes.icon_button);
        let arrow = |on: bool| {
            let (name, glyph, words, ended) = match on {
                true => ("after", Icon::Next, "Scroll on", scrolled >= max - px(0.5)),
                false => ("before", Icon::Previous, "Scroll back", scrolled <= px(0.5)),
            };
            let paged = handle.clone();
            let view = window.current_view();
            let button = Button::icon(part(&self.id, name), glyph, words)
                .own_stop()
                .disabled(ended || !many)
                .on_click(move |_, _, cx| {
                    paged.page(on, cx);
                    cx.notify(view);
                });
            div()
                .flex_none()
                .flex()
                .when(on, |d| d.justify_end())
                .w(px((side + ARROW_GAP) * shown))
                .pb(px(ARROW_GAP))
                // Whole, it leaves its ring and its tooltip the room around it.
                .when(shown < 1.0, |d| d.overflow_hidden().opacity(shown))
                .child(button)
        };
        let arrows = (shown > 0.0).then(|| (arrow(false), arrow(true)));
        let (before, after) = arrows.unzip();
        let measured = handle.paging.clone();
        let measure = canvas(
            move |bounds, window, _| {
                let mut paging = measured.borrow_mut();
                if paging.width != bounds.size.width {
                    paging.width = bounds.size.width;
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let row = told_stop(row, move |stop, window, cx| {
            if handle.follow(stop, window, cx) {
                window.request_animation_frame();
            }
        });
        strip
            .flex()
            .items_center()
            .child(measure)
            .children(before)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(row)
                    .child(watch)
                    .children(bar),
            )
            .children(after)
            .test_support()
            .into_any_element()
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
