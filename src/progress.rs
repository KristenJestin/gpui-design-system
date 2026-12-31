//! How far a transfer has come: a [`Progress`] bar whose fill eases to each new share over
//! [`PANEL`] and never goes back, or, when no share is known, a stripe that travels along it.
//!
//! [`Usage`]: how much of a limit is used, a sentence over a bar. It goes up and comes back down as the
//! limit is given back, and its bar takes the colour of what waits for the user near its end.
//!
//! At rest a bar draws no frame: only a fill that is on its way, or a stripe, asks for the next
//! one. With reduced motion the fill jumps and the stripe stands still.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Styled, TestSupportExt, Window, div, px, relative,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::ids::part;
use crate::interact::fade;
use crate::look::{Radius, Shaped as _, Surface};
use crate::motion::{Motion, PANEL};
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

/// How long the stripe takes to cross the bar.
const SWEEP: Duration = Duration::from_millis(1400);
/// The stripe's width, as a share of the bar's.
const STRIPE: f32 = 0.35;

/// How far along the bar (as a share of its width) the left edge of the stripe is, `elapsed` into
/// the clock all stripes share, so that those drawn together move together: from just out of the
/// bar on its left to just out of it on its right.
pub fn stripe_start(elapsed: Duration) -> f32 {
    let phase = (elapsed.as_secs_f32() / SWEEP.as_secs_f32()).fract();
    -STRIPE + (1.0 + STRIPE) * phase
}

/// The instant all stripes count from.
fn epoch(now: Instant) -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(|| now)
}

/// A bar for a download or a transfer: `Progress::new(id, share)` with the share received
/// (0 to 1), `Progress::indeterminate(id)` when the size is not known. Its width is the room it
/// is in unless [`w`](Self::w) says otherwise. A test finds the bar as `<id>` and its fill, or
/// stripe, as `<id>-fill`.
///
/// Build it on every frame with the latest share: it is its own state. A share lower than one it
/// already showed is ignored, so the fill never goes back; a new transfer has a new id.
#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    share: Option<f32>,
    width: Option<Pixels>,
    label: Option<SharedString>,
    /// A share of a limit, which comes back down: its ink.
    level: Option<Hsla>,
}

impl Progress {
    /// A bar filled to `share`, from 0 (nothing) to 1 (all); anything else is held to that range.
    pub fn new(id: impl Into<ElementId>, share: f32) -> Self {
        let share = if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            id: id.into(),
            share: Some(share),
            width: None,
            label: None,
            level: None,
        }
    }

    /// The bar of a [`Usage`] and of a toast, filled in `ink`: 4 px high, it goes back too.
    pub(crate) fn level(mut self, ink: Hsla) -> Self {
        self.level = Some(ink);
        self
    }

    /// A bar of a transfer whose size is not known: a stripe moves along it.
    pub fn indeterminate(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            share: None,
            width: None,
            label: None,
            level: None,
        }
    }

    /// The bar's accessible name: what is under way.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let key = ElementId::NamedChild(Arc::new(self.id.clone()), "progress".into());
        let first = self.share.unwrap_or(0.0);
        let state = window.use_keyed_state(key, cx, move |_, _| Motion::settled(first));
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let fill_id = part(&self.id, "fill");
        let fill = match self.share {
            Some(share) => {
                let motion = state.update(cx, |motion, _| {
                    // Never back: a reading below the one shown is a late or stale one.
                    let target = match self.level {
                        Some(_) => share,
                        None => share.max(motion.target()),
                    };
                    if motion.target() != target {
                        motion.animate(target, PANEL, now, reduce);
                    }
                    *motion
                });
                if motion.is_running(now) {
                    window.request_animation_frame();
                } else {
                    state.update(cx, |motion, _| motion.settle(now));
                }
                div()
                    .id(fill_id)
                    .h_full()
                    .w(relative(motion.value(now)))
                    .corners(Radius::Full)
                    .bg(self.level.unwrap_or(p.acc))
                    .test_support()
            }
            None => {
                // A stripe that stands still sits in the middle, where it reads as a bar.
                let start = match reduce {
                    true => (1.0 - STRIPE) / 2.0,
                    false => {
                        window.request_animation_frame();
                        stripe_start(now.saturating_duration_since(epoch(now)))
                    }
                };
                div()
                    .id(fill_id)
                    .absolute()
                    .top_0()
                    .h_full()
                    .left(relative(start))
                    .w(relative(STRIPE))
                    .corners(Radius::Full)
                    .bg(p.acc)
                    .test_support()
            }
        };
        let track = div()
            .id(self.id)
            // What a level is of says it.
            .when(self.level.is_none(), |d| {
                d.maybe_named(Role::ProgressIndicator, self.label)
                    .when_some(self.share, |d, share| d.share(share))
            })
            .relative()
            .h(px(if self.level.is_some() { 4. } else { 6. }))
            .overflow_hidden();
        match self.width {
            Some(width) => track.w(width),
            None => track.w_full(),
        }
        .surface(Surface::full().fill(p.line2))
        .child(fill)
        .test_support()
    }
}

/// How much of a limit is used: what it says, when it is given back, and a bar under them. Past
/// [`near`](Self::near) the bar takes the colour of what waits for the user, over [`PANEL`]; the
/// words say how much, never the colour alone.
///
/// Its parts, for a test: `<id>`, its bar `<id>-bar` and the fill of it `<id>-bar-fill`, whose colour is
/// noted under `<id>-bar-ink`.
#[derive(IntoElement)]
pub struct Usage {
    id: ElementId,
    words: SharedString,
    share: Option<f32>,
    back: Option<SharedString>,
    near: f32,
}

impl Usage {
    /// `share` (0 to 1) of a limit is used, which `words` say ("This month, 67 % used"). One that is
    /// no number (the limit is 0) is not known: the bar is empty, and no share is told.
    pub fn new(id: impl Into<ElementId>, words: impl Into<SharedString>, share: f32) -> Self {
        Self {
            id: id.into(),
            words: words.into(),
            share: share.is_finite().then(|| share.clamp(0., 1.)),
            back: None,
            near: 0.85,
        }
    }

    /// When it is given back, at the end of the line ("Back on Monday"), or under it without the room.
    pub fn back(mut self, words: impl Into<SharedString>) -> Self {
        self.back = Some(words.into());
        self
    }

    /// The share from which it is near its end: 0.85.
    pub fn near(mut self, share: f32) -> Self {
        self.near = share;
        self
    }
}

impl RenderOnce for Usage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let bar = part(&self.id, "bar");
        let near = fade(
            part(&bar, "near"),
            self.share.is_some_and(|share| share >= self.near),
            PANEL,
            window,
            cx,
        );
        let ink = mix(p.mute, p.wait, near);
        crate::seen::note_colour(&part(&bar, "ink"), ink);
        let back = self.back.map(|back| {
            div()
                .id(part(&self.id, "back"))
                .says(back.clone())
                .text_color(p.faint)
                .child(back)
                .test_support()
        });
        div()
            .id(self.id)
            .named(Role::Meter, self.words.clone())
            .when_some(self.share, |d, share| d.share(share))
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .ui_text()
            .text_lines(FontRole::Ui, 12.5, 18.)
            .text_color(p.text)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap_x(px(12.))
                    .child(div().max_w_full().child(self.words))
                    .children(back),
            )
            .child(Progress::new(bar, self.share.unwrap_or(0.)).level(ink))
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stripe_crosses_the_bar_once_every_sweep() {
        let at = |ms: u64| stripe_start(Duration::from_millis(ms));
        assert!(
            (at(0) + STRIPE).abs() < 1e-4,
            "it starts out of the bar on the left"
        );
        assert!(at(700) > at(0) && at(1000) > at(700));
        assert!(at(1399) < 1.0, "and has not yet left it on the right");
        assert!((at(1400) + STRIPE).abs() < 1e-4, "then starts again");
    }
}
