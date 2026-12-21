//! `ScrollStrip`: tiles on one line that never wrap. It is as tall as its tallest tile whatever
//! their number; past its width it scrolls sideways (a mouse's wheel too), a thin bar along its
//! bottom saying how far it is scrolled and how much it shows. The bar is drawn over the tiles'
//! bottom edge, so the strip is not a pixel taller with it, and fades as a
//! [`ScrollArea`](crate::ScrollArea)'s does.
//!
//! [`ScrollStrip::reveal`] glides a tile into sight over [`PANEL`]: one that just joined, even
//! while it unfolds, or the one the keyboard is on. A scroll of the user's stops the glide.
//!
//! The screen keeps the [`ScrollHandle`], so that the place is kept across renders. Its parts, for
//! a test: the strip `<id>`, the scrolling row `<id>-scroll`, the bar `<id>-scrollbar` (how far it
//! is shown, 0 to 1, for [`seen`](crate::seen)), drawn only while it shows.

use std::time::Duration;

use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    ScrollHandle, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, point, px,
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

#[derive(IntoElement)]
pub struct ScrollStrip {
    id: ElementId,
    scroll: ScrollHandle,
    reveal: Option<(u64, usize)>,
    tiles: Vec<AnyElement>,
}

impl ScrollStrip {
    /// The strip `id`, scrolled by `scroll`.
    pub fn new(id: impl Into<ElementId>, scroll: &ScrollHandle) -> Self {
        Self {
            id: id.into(),
            scroll: scroll.clone(),
            reveal: None,
            tiles: Vec::new(),
        }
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
struct Glide {
    request: Option<u64>,
    running: bool,
    motion: Motion,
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
        let glide = window.use_keyed_state(part(&self.id, "glide"), cx, |_, _| Glide {
            request: None,
            running: false,
            motion: Motion::settled(1.0),
            from: px(0.),
            at: px(0.),
            to: None,
            frames: 0,
        });
        if let Some((request, index)) = self.reveal {
            let scroll = &self.scroll;
            let running = glide.update(cx, |glide, _| {
                let here = scroll.offset().x;
                if glide.request != Some(request) {
                    glide.request = Some(request);
                    glide.running = true;
                    glide
                        .motion
                        .play(0.0, 1.0, Duration::ZERO, PANEL, now, reduce);
                    (glide.from, glide.at, glide.to, glide.frames) = (here, here, None, 0);
                } else if glide.running && (here - glide.at).abs() > px(1.) {
                    glide.running = false;
                }
                if glide.running {
                    glide.frames += 1;
                    let to = in_sight(scroll, index);
                    if let Some(to) = to {
                        glide.at = glide.from + (to - glide.from) * glide.motion.value(now);
                        scroll.set_offset(point(glide.at, scroll.offset().y));
                    }
                    // It ends once a layout made since says the same place twice: a tile that
                    // unfolds moves its own end.
                    glide.running =
                        glide.motion.is_running(now) || glide.frames < 3 || glide.to != to;
                    glide.to = to;
                }
                glide.running
            });
            if running {
                window.request_animation_frame();
            }
        }

        let bar_id = part(&self.id, "scrollbar");
        // The handle says what the last layout measured: when it changed, one more frame draws
        // the bar for it, and nothing is drawn again once it holds still.
        let width = self.scroll.bounds().size.width;
        let max = self.scroll.max_offset().x.max(px(0.));
        let measured = window.use_keyed_state(part(&self.id, "measured"), cx, |_, _| None);
        if *measured.read(cx) != Some((width, max)) {
            measured.update(cx, |last, _| *last = Some((width, max)));
            window.request_animation_frame();
        }
        let shown = fade(bar_id.clone(), max > px(0.), HOVER, window, cx);
        seen::note(&bar_id, shown);
        let bar = (shown > 0.0 && width > px(0.)).then(|| {
            let length = (width * (width / (width + max))).max(BAR_MIN).min(width);
            let scrolled = (-self.scroll.offset().x).clamp(px(0.), max);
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
        div()
            .id(self.id.clone())
            .relative()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .id(part(&self.id, "scroll"))
                    .flex()
                    .w_full()
                    .overflow_x_scroll()
                    .track_scroll(&self.scroll)
                    .children(self.tiles)
                    .test_support(),
            )
            .children(bar)
            .test_support()
    }
}
