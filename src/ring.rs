//! `ProgressRing`: a thin ring that says how far something is, alone in a line of text or
//! larger, or around an icon button ([`Button::ring`](crate::Button::ring): a download, a
//! transfer).
//!
//! With a share (0 to 1) the arc eases to each new one over [`PANEL`] and never goes back (a late,
//! lower reading is ignored; a new transfer has a new id). Without one ([`ProgressRing::unknown`])
//! a quarter of the ring turns. With reduced motion the arc jumps and the quarter stands still,
//! lit and dimmed in turn so that it is seen to be alive.
//!
//! Around a button a full ring folds away: it fades and shrinks a little over [`PANEL`], and is
//! not drawn after. Alone it stays full: whoever draws it takes it away.
//!
//! The ring is drawn on a canvas, as elliptical arcs of a path, a quarter turn at most each.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Path,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, Styled, Task, TestSupportExt,
    Window, canvas, div, point, px,
};

use crate::a11y::Says as _;
use crate::ids::part;
use crate::motion::{Motion, PANEL};
use crate::theme::palette;

/// How thick the ring around a button is, and how far it keeps from the button's edge.
const STROKE: f32 = 1.5;
const MARGIN: f32 = 1.0;
/// How much of its size the ring keeps once folded.
const FOLDED: f32 = 0.8;
/// The side of a ring alone, unless it is given one: that of a line of text.
const SIDE: f32 = 14.;
/// The arc of a ring whose share is unknown, and the time of one turn of it.
const PART: f32 = 0.25;
const TURN: Duration = Duration::from_millis(900);
/// With reduced motion, how long it stays lit or dimmed, and what it keeps of its ink dimmed.
const BEAT: Duration = Duration::from_millis(800);
const DIMMED: f32 = 0.35;

/// A ring: `ProgressRing::new(id, share)` or `ProgressRing::unknown(id)`, drawn as an element or
/// given to an icon button with [`Button::ring`](crate::Button::ring). Build it on every frame
/// with the latest share: it is its own state, found by a test as `<id>`, with the arc's share
/// noted in `seen` under `<id>`, how far the ring is in (1 until it folds) under `<id>-fold`,
/// and with no share where the arc is in its turn under `<id>-turn` and whether it is lit under
/// `<id>-lit`.
#[derive(IntoElement)]
pub struct ProgressRing {
    id: ElementId,
    share: Option<f32>,
    size: Pixels,
    label: Option<SharedString>,
    /// Its colour, when it is not the accent.
    ink: Option<Hsla>,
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
            share: Some(share),
            ..Self::unknown(id)
        }
    }

    /// A ring of something under way whose share is not known.
    pub fn unknown(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            share: None,
            size: px(SIDE),
            label: None,
            ink: None,
        }
    }

    /// Drawn in `ink`: the accent says something of its own where the ring only goes on.
    pub(crate) fn ink(mut self, ink: Hsla) -> Self {
        self.ink = Some(ink);
        self
    }

    /// The side of a ring alone (14 px unless told), its stroke following. Around a button the
    /// ring is the button's size.
    pub fn size(mut self, side: Pixels) -> Self {
        self.size = side;
        self
    }

    /// Its accessible name: what is under way.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl RenderOnce for ProgressRing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = self.size;
        draw(self, false, window, cx).map_or_else(
            || div().into_any_element(),
            |ring| div().flex_none().size(side).child(ring).into_any_element(),
        )
    }
}

/// What a ring remembers: how far the arc is, how far the ring is in, since when it turns, and
/// the beat of one that may not turn.
struct Ring {
    share: Motion,
    shown: Motion,
    since: Instant,
    lit: bool,
    beat: Option<Task<()>>,
}

/// The ring over a button's whole box, `None` once it has folded away.
pub(crate) fn ring(ring: ProgressRing, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    draw(ring, true, window, cx)
}

/// The ring over the whole box of what holds it. `around` a button it folds away once full.
fn draw(ring: ProgressRing, around: bool, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let p = palette(cx);
    let first = ring.share.unwrap_or(0.0);
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(
        ElementId::NamedChild(Arc::new(ring.id.clone()), "ring".into()),
        cx,
        move |_, _| Ring {
            share: Motion::settled(first),
            shown: Motion::settled(1.0),
            since: now,
            lit: true,
            beat: None,
        },
    );
    let reduce = cx.reduce_motion();
    let unknown = ring.share.is_none();
    let (share, shown, since, lit) = state.update(cx, |ring_state, cx| {
        if let Some(share) = ring.share {
            // Never back: a reading below the one shown is a late or stale one.
            let target = share.max(ring_state.share.target());
            if ring_state.share.target() != target {
                ring_state.share.animate(target, PANEL, now, reduce);
            }
        }
        // It folds once, when it is full and the arc has got there.
        if around
            && !unknown
            && ring_state.share.target() >= 1.0
            && !ring_state.share.is_running(now)
            && ring_state.shown.target() != 0.0
        {
            ring_state.shown.animate(0.0, PANEL, now, reduce);
        }
        if unknown && reduce {
            if ring_state.beat.is_none() {
                ring_state.beat = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(BEAT).await;
                        let beaten = this.update(cx, |ring_state: &mut Ring, cx| {
                            ring_state.lit = !ring_state.lit;
                            cx.notify();
                        });
                        if beaten.is_err() {
                            break;
                        }
                    }
                }));
            }
        } else {
            ring_state.beat = None;
            ring_state.lit = true;
        }
        (
            ring_state.share,
            ring_state.shown,
            ring_state.since,
            ring_state.lit,
        )
    });
    if share.is_running(now) || shown.is_running(now) || (unknown && !reduce) {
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
    // Where the arc starts and how much of a turn it is.
    let (from, sweep) = match ring.share {
        Some(_) => {
            crate::seen::note(&ring.id, share);
            (0.0, share)
        }
        None => {
            let turn = if reduce {
                0.0
            } else {
                (now.saturating_duration_since(since).as_secs_f32() / TURN.as_secs_f32()).fract()
            };
            crate::seen::note(&part(&ring.id, "turn"), turn);
            crate::seen::note(&part(&ring.id, "lit"), if lit { 1.0 } else { 0.0 });
            (turn, PART)
        }
    };
    crate::seen::note(&part(&ring.id, "fold"), shown);
    let ink = if lit { shown } else { shown * DIMMED };
    let (track, ink) = (
        p.line2.opacity(shown),
        ring.ink.unwrap_or(p.acc).opacity(ink),
    );
    let known = ring.share;
    let mut element = div()
        .id(ring.id)
        .maybe_named(Role::ProgressIndicator, ring.label)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    paint(bounds, (from, sweep), around, shown, track, ink, window)
                },
            )
            .size_full(),
        );
    if let Some(known) = known {
        element = element.share(known);
    }
    Some(element.test_support().into_any_element())
}

/// A ring over the whole box of what holds it, `left` (0 to 1) of it still to go: it empties
/// toward the top, from its end.
pub(crate) fn left(left: f32, track: Hsla, ink: Hsla) -> impl IntoElement {
    const STROKE: f32 = 2.;
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let radius = f32::from(bounds.size.width.min(bounds.size.height)) / 2. - STROKE;
            for (sweep, colour) in [(1., track), (left, ink)] {
                if sweep > 0.
                    && let Some(path) = arc(bounds.center(), radius, 0., sweep, STROKE)
                {
                    window.paint_path(path, colour);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn paint(
    bounds: Bounds<Pixels>,
    (from, sweep): (f32, f32),
    around: bool,
    shown: f32,
    track: Hsla,
    arc_colour: Hsla,
    window: &mut Window,
) {
    let side = f32::from(bounds.size.width.min(bounds.size.height));
    let (stroke, margin) = if around {
        (STROKE, MARGIN)
    } else {
        ((side / 9.0).max(STROKE), 0.0)
    };
    let radius = (side / 2.0 - stroke / 2.0 - margin) * (FOLDED + (1.0 - FOLDED) * shown);
    let centre = bounds.center();
    // The track is the whole ring; the arc lies on it, clockwise.
    if let Some(path) = arc(centre, radius, 0.0, 1.0, stroke) {
        window.paint_path(path, track);
    }
    if sweep > 0.0
        && let Some(path) = arc(centre, radius, from, sweep, stroke)
    {
        window.paint_path(path, arc_colour);
    }
}

/// The stroke of `sweep` of a circle (0 to 1), clockwise, from `from` of a turn past the top.
fn arc(centre: Point<Pixels>, radius: f32, from: f32, sweep: f32, stroke: f32) -> Option<Path> {
    let at = |turn: f32| -> Point<Pixels> {
        let angle = -FRAC_PI_2 + TAU * (from + turn);
        point(
            centre.x + px(radius * angle.cos()),
            centre.y + px(radius * angle.sin()),
        )
    };
    let mut path = PathBuilder::stroke(px(stroke));
    path.move_to(at(0.0));
    // A sweep of more than half a turn is ambiguous to an arc with two ends: it goes in steps.
    let steps = (sweep * 4.0).ceil().max(1.0) as usize;
    for step in 1..=steps {
        let to = if step == steps {
            sweep
        } else {
            sweep * step as f32 / steps as f32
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
            let path = arc(centre, 10., 0., turn, STROKE).unwrap();
            let off = off_the_circle(&path, centre, 10.);
            assert!(off <= STROKE, "{turn} of a turn is {off} off the circle");
        }
        // A quarter turn runs from the top to the right: nothing left of the centre nor below.
        let quarter = outline(&arc(centre, 10., 0., 0.25, STROKE).unwrap());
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
