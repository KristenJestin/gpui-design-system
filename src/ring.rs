//! A thin ring around an icon button that fills with a share (0 to 1): a download, a transfer.
//!
//! The arc eases to each new share over [`PANEL`] and never goes back (a late, lower reading is
//! ignored; a new transfer has a new id). Once it is full it folds away: it fades and shrinks a
//! little over [`PANEL`], and is not drawn after. At rest nothing is redrawn, and with reduced
//! motion the arc jumps and the ring is gone at once.
//!
//! A path has no arc of its own: the ring is a polygon of many sides, drawn on a canvas.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    PathBuilder, Pixels, Point, Styled, TestSupportExt, Window, canvas, div, point, px,
};

use crate::motion::{Motion, PANEL};
use crate::theme::palette;

/// How thick the ring is, and how far it keeps from the button's edge.
const STROKE: f32 = 1.5;
const MARGIN: f32 = 1.0;
/// How many sides a whole turn has.
const SIDES: usize = 48;
/// How much of its size the ring keeps once folded.
const FOLDED: f32 = 0.8;

/// The ring of a transfer: `ProgressRing::new(id, share)`, given to an icon button with
/// [`Button::ring`](crate::Button::ring). Build it on every frame with the latest share: it is its
/// own state, found by a test as `<id>`, with the arc's share noted in `seen` under `<id>` and how
/// far the ring is in (1 until it folds) under `<id>-fold`.
pub struct ProgressRing {
    id: ElementId,
    share: f32,
}

impl ProgressRing {
    /// A ring filled to `share`, from 0 (nothing) to 1 (all); anything else is held to that range.
    pub fn new(id: impl Into<ElementId>, share: f32) -> Self {
        let share = if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            id: id.into(),
            share,
        }
    }
}

/// What a ring remembers: how far the arc is, and how far the ring is in.
struct Ring {
    share: Motion,
    shown: Motion,
}

/// The ring over a button's whole box, `None` once it has folded away.
pub(crate) fn ring(ring: ProgressRing, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let p = palette(cx);
    let first = ring.share;
    let state = window.use_keyed_state(
        ElementId::NamedChild(Arc::new(ring.id.clone()), "ring".into()),
        cx,
        move |_, _| Ring {
            share: Motion::settled(first),
            shown: Motion::settled(1.0),
        },
    );
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let (share, shown) = state.update(cx, |ring_state, _| {
        // Never back: a reading below the one shown is a late or stale one.
        let target = ring.share.max(ring_state.share.target());
        if ring_state.share.target() != target {
            ring_state.share.animate(target, PANEL, now, reduce);
        }
        // It folds once, when it is full and the arc has got there.
        if ring_state.share.target() >= 1.0
            && !ring_state.share.is_running(now)
            && ring_state.shown.target() != 0.0
        {
            ring_state.shown.animate(0.0, PANEL, now, reduce);
        }
        (ring_state.share, ring_state.shown)
    });
    if share.is_running(now) || shown.is_running(now) {
        window.request_animation_frame();
    } else {
        state.update(cx, |ring_state, _| {
            ring_state.share.settle(now);
            ring_state.shown.settle(now);
        });
    }
    let (share, shown) = (share.value(now), shown.value(now));
    if shown == 0.0 {
        return None;
    }
    crate::seen::note(&ring.id, share);
    crate::seen::note(&crate::ids::part(&ring.id, "fold"), shown);
    let (track, arc) = (p.line2.opacity(shown), p.acc.opacity(shown));
    Some(
        div()
            .id(ring.id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| paint(bounds, share, shown, track, arc, window),
                )
                .size_full(),
            )
            .test_support()
            .into_any_element(),
    )
}

fn paint(
    bounds: Bounds<Pixels>,
    share: f32,
    shown: f32,
    track: Hsla,
    arc: Hsla,
    window: &mut Window,
) {
    let side = f32::from(bounds.size.width.min(bounds.size.height));
    let radius = (side / 2.0 - STROKE / 2.0 - MARGIN) * (FOLDED + (1.0 - FOLDED) * shown);
    let centre = bounds.center();
    let at = |turn: f32| -> Point<Pixels> {
        let angle = -FRAC_PI_2 + TAU * turn;
        point(
            centre.x + px(radius * angle.cos()),
            centre.y + px(radius * angle.sin()),
        )
    };
    // The track is the whole ring; the arc lies on it from the top, clockwise.
    let mut whole = PathBuilder::stroke(px(STROKE));
    whole.add_polygon(
        &(0..SIDES)
            .map(|i| at(i as f32 / SIDES as f32))
            .collect::<Vec<_>>(),
        true,
    );
    if let Ok(path) = whole.build() {
        window.paint_path(path, track);
    }
    if share <= 0.0 {
        return;
    }
    let sides = ((SIDES as f32 * share).ceil() as usize).max(2);
    let mut filled = PathBuilder::stroke(px(STROKE));
    filled.move_to(at(0.0));
    for i in 1..=sides {
        filled.line_to(at(share * i as f32 / sides as f32));
    }
    if let Ok(path) = filled.build() {
        window.paint_path(path, arc);
    }
}
