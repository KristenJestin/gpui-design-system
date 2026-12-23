//! A thin ring around an icon button that fills with a share (0 to 1): a download, a transfer.
//!
//! The arc eases to each new share over [`PANEL`] and never goes back (a late, lower reading is
//! ignored; a new transfer has a new id). Once it is full it folds away: it fades and shrinks a
//! little over [`PANEL`], and is not drawn after. At rest nothing is redrawn, and with reduced
//! motion the arc jumps and the ring is gone at once.
//!
//! The ring is drawn on a canvas, as elliptical arcs of a path, a quarter turn at most each.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Path,
    PathBuilder, Pixels, Point, Role, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    canvas, div, point, px,
};

use crate::a11y::Says as _;
use crate::motion::{Motion, PANEL};
use crate::theme::palette;

/// How thick the ring is, and how far it keeps from the button's edge.
const STROKE: f32 = 1.5;
const MARGIN: f32 = 1.0;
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
    let (track, ink) = (p.line2.opacity(shown), p.acc.opacity(shown));
    Some(
        div()
            .id(ring.id)
            .role(Role::ProgressIndicator)
            .share(ring.share)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| paint(bounds, share, shown, track, ink, window),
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
    arc_colour: Hsla,
    window: &mut Window,
) {
    let side = f32::from(bounds.size.width.min(bounds.size.height));
    let radius = (side / 2.0 - STROKE / 2.0 - MARGIN) * (FOLDED + (1.0 - FOLDED) * shown);
    let centre = bounds.center();
    // The track is the whole ring; the arc lies on it from the top, clockwise.
    if let Some(path) = arc(centre, radius, 1.0) {
        window.paint_path(path, track);
    }
    if share > 0.0
        && let Some(path) = arc(centre, radius, share)
    {
        window.paint_path(path, arc_colour);
    }
}

/// The stroke of `turn` of a circle (0 to 1), from the top, clockwise.
fn arc(centre: Point<Pixels>, radius: f32, turn: f32) -> Option<Path> {
    let at = |turn: f32| -> Point<Pixels> {
        let angle = -FRAC_PI_2 + TAU * turn;
        point(
            centre.x + px(radius * angle.cos()),
            centre.y + px(radius * angle.sin()),
        )
    };
    let mut path = PathBuilder::stroke(px(STROKE));
    path.move_to(at(0.0));
    // A sweep of more than half a turn is ambiguous to an arc with two ends: it goes in steps.
    let steps = (turn * 4.0).ceil().max(1.0) as usize;
    for step in 1..=steps {
        let to = if step == steps {
            turn
        } else {
            turn * step as f32 / steps as f32
        };
        path.arc_to(point(px(radius), px(radius)), px(0.), false, true, at(to));
    }
    path.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points along the outline of the stroke, three on each of its curves. GPUI keeps a path's
    /// curves to itself: its `Debug` is what says them, each `p0 + b t + a t²` (`p0, p1, a, b`).
    fn outline(path: &Path) -> Vec<(f32, f32)> {
        let said = format!("{path:?}");
        let points: Vec<(f32, f32)> = said
            .split("Point { x: ")
            .skip(1)
            .map(|rest| {
                let (x, rest) = rest.split_once(", y: ").unwrap();
                let (y, _) = rest.split_once(" }").unwrap();
                (x.parse().unwrap(), y.parse().unwrap())
            })
            .collect();
        assert!(
            !points.is_empty() && points.len().is_multiple_of(4),
            "{said}"
        );
        points
            .chunks(4)
            .flat_map(|curve| {
                let (p0, a, b) = (curve[0], curve[2], curve[3]);
                [0.0, 0.5, 1.0]
                    .map(|t| (p0.0 + b.0 * t + a.0 * t * t, p0.1 + b.1 * t + a.1 * t * t))
            })
            .collect()
    }

    /// How far from the circle the farthest point of the stroke is.
    fn off_the_circle(path: &Path, centre: Point<Pixels>, radius: f32) -> f32 {
        outline(path)
            .into_iter()
            .map(|(x, y)| {
                let (dx, dy) = (x - f32::from(centre.x), y - f32::from(centre.y));
                (dx.hypot(dy) - radius).abs()
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn an_arc_runs_clockwise_from_the_top_on_the_circle() {
        let centre = point(px(50.), px(50.));
        // An arc bulging the wrong way would leave the circle between its ends.
        for turn in [0.25, 0.5, 0.75, 1.0] {
            let path = arc(centre, 10., turn).unwrap();
            let off = off_the_circle(&path, centre, 10.);
            assert!(off <= STROKE, "{turn} of a turn is {off} off the circle");
        }
        // A quarter turn runs from the top to the right: nothing left of the centre nor below.
        let quarter = outline(&arc(centre, 10., 0.25).unwrap());
        let (xs, ys): (Vec<f32>, Vec<f32>) = quarter.into_iter().unzip();
        let left = xs.iter().copied().fold(f32::MAX, f32::min);
        let right = xs.iter().copied().fold(f32::MIN, f32::max);
        let top = ys.iter().copied().fold(f32::MAX, f32::min);
        let bottom = ys.iter().copied().fold(f32::MIN, f32::max);
        assert!(left >= 50. - STROKE, "{left}");
        assert!(bottom <= 50. + STROKE, "{bottom}");
        assert!(
            right >= 60. - STROKE && top <= 40. + STROKE,
            "{right} {top}"
        );
    }
}
