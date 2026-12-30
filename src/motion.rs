//! The motion grammar: ease-out cubic, interruptible, reduced motion honoured.
//!
//! A [`Motion`] is a plain value a view owns. It knows nothing of GPUI: the view samples it with
//! the executor's clock while rendering and asks for the next frame only while it runs, so
//! nothing is redrawn once every motion has reached its target.
//!
//! The durations are the kit's own, and names: a motion over [`PANEL`] lasts what the application
//! says a panel does ([`Durations`](crate::tokens::Durations)), along its curve ([`Curve`]).

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::tokens;

/// A block, row, card or item appears.
pub const ENTER: Duration = Duration::from_millis(240);
/// A level folds, a drawer slides, a state icon or pill swaps, a highlight moves.
pub const PANEL: Duration = Duration::from_millis(280);
/// A whole surface changes: the palette cross-fading to a new theme.
pub const COVER: Duration = Duration::from_millis(420);
/// A hover background.
pub const HOVER: Duration = Duration::from_millis(140);
/// A tooltip waits for the pointer to rest on its element this long.
pub const TOOLTIP: Duration = Duration::from_millis(500);
/// A button pressed.
pub const PRESS: Duration = Duration::from_millis(90);

/// A modal and its scrim come or go.
pub const MODAL: Duration = Duration::from_millis(180);

/// The gap between siblings that arrive together.
pub const STAGGER: Duration = Duration::from_millis(70);
/// The most siblings an entrance waits for: a long list is not drawn for seconds.
pub const MAX_STAGGER: usize = 8;
/// How far an entrance rises while it fades in, in pixels.
pub const RISE: f32 = 6.0;
/// The size a new state icon or pill starts from.
pub const SWAP_FROM: f32 = 0.4;
/// The size of a button while it is pressed.
pub const PRESSED: f32 = 0.96;

/// The time between two ticks: thirty a second. What moves for long, slowly (the pulse of a
/// skeleton, of a thinking label, a clock of the application's own) is drawn again on a tick, all
/// that is due in its one frame: a frame costs about the same whatever moved in it.
pub const TICK: Duration = Duration::from_nanos(33_333_334);

/// The instant the ticks are counted from: the first one asked, whoever asks.
pub fn epoch(now: Instant) -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    // Never after `now`: a test's clock is its own.
    (*EPOCH.get_or_init(|| now)).min(now)
}

/// How long from `now` to the next tick whose number is a multiple of `every`, never the one being
/// drawn: a timer may fire a little early.
pub fn until_tick(now: Instant, every: u32) -> Duration {
    const SLACK: Duration = Duration::from_millis(1);
    let since = now.saturating_duration_since(epoch(now));
    let step = TICK.as_nanos() as u64 * u64::from(every.max(1));
    let next = ((since + SLACK).as_nanos() as u64).div_ceil(step) * step;
    Duration::from_nanos(next).saturating_sub(since)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// The curve a value follows to its target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    /// [`ease_out_cubic`], the kit's own.
    #[default]
    OutCubic,
    /// The cubic Bézier of the points `(x1, y1)` and `(x2, y2)`, as CSS's `cubic-bezier`. A `y`
    /// outside of 0 and 1 goes past the target and comes back.
    Bezier(f32, f32, f32, f32),
}

impl Curve {
    /// How far the value is at `t` (0 to 1) of its time.
    pub fn at(self, t: f32) -> f32 {
        let Self::Bezier(x1, y1, x2, y2) = self else {
            return ease_out_cubic(t);
        };
        let t = t.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let along = |a: f32, b: f32, s: f32| {
            let r = 1.0 - s;
            3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
        };
        // x grows with s once its points are within 0 and 1: halving finds it.
        let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..20 {
            let middle = (low + high) / 2.0;
            if along(x1, x2, middle) < t {
                low = middle;
            } else {
                high = middle;
            }
        }
        along(y1, y2, (low + high) / 2.0)
    }
}

/// One animated number, retargetable at any time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    from: f32,
    to: f32,
    /// When the current run started; `None` once settled.
    start: Option<Instant>,
    delay: Duration,
    duration: Duration,
    /// The one of the current run.
    curve: Curve,
    small: bool,
}

impl Motion {
    /// A value at rest.
    pub fn settled(value: f32) -> Self {
        Self {
            curve: Curve::OutCubic,
            small: false,
            from: value,
            to: value,
            start: None,
            delay: Duration::ZERO,
            duration: Duration::ZERO,
        }
    }

    /// The same for a small thing (a knob, a tick, a dot), which has a curve of its own
    /// ([`Tokens::small_curve`](crate::Tokens::small_curve)): its value may go past its target on
    /// the way.
    pub fn small(self) -> Self {
        Self {
            small: true,
            ..self
        }
    }

    fn at_rest(&self, value: f32) -> Self {
        Self {
            small: self.small,
            ..Self::settled(value)
        }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// Heads for `target` from wherever the value is at `now`. With reduced motion, or a zero
    /// duration, it jumps.
    pub fn animate(&mut self, target: f32, duration: Duration, now: Instant, reduce: bool) {
        self.animate_after(target, Duration::ZERO, duration, now, reduce);
    }

    /// Like [`Motion::animate`], holding the current value for `delay` first (a stagger).
    pub fn animate_after(
        &mut self,
        target: f32,
        delay: Duration,
        duration: Duration,
        now: Instant,
        reduce: bool,
    ) {
        let current = self.value(now);
        let duration = tokens::lasting(duration);
        if reduce || duration.is_zero() {
            *self = self.at_rest(target);
            return;
        }
        if current == target && !self.is_running(now) {
            *self = self.at_rest(target);
            return;
        }
        *self = Self {
            from: current,
            to: target,
            start: Some(now),
            delay,
            duration,
            curve: tokens::curve(self.small),
            small: self.small,
        };
    }

    /// Restarts from `from` toward `to` (an entrance, a swap).
    pub fn play(
        &mut self,
        from: f32,
        to: f32,
        delay: Duration,
        duration: Duration,
        now: Instant,
        reduce: bool,
    ) {
        *self = self.at_rest(from);
        self.animate_after(to, delay, duration, now, reduce);
    }

    pub fn value(&self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.to;
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed < self.delay {
            return self.from;
        }
        let t = (elapsed - self.delay).as_secs_f32() / self.duration.as_secs_f32();
        if t >= 1.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * self.curve.at(t)
    }

    /// Whether frames are still needed to draw this value.
    pub fn is_running(&self, now: Instant) -> bool {
        self.start
            .is_some_and(|start| now.saturating_duration_since(start) < self.delay + self.duration)
    }

    /// Forgets a finished run, so the next sample needs no clock.
    pub fn settle(&mut self, now: Instant) {
        if self.start.is_some() && !self.is_running(now) {
            *self = self.at_rest(self.to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn eases_out_toward_its_target() {
        let now = t0();
        let mut m = Motion::settled(0.0);
        m.animate(1.0, PANEL, now, false);
        assert_eq!(m.value(now), 0.0);
        let half = m.value(now + PANEL / 2);
        assert!(
            half > 0.5 && half < 1.0,
            "ease-out is past half way at half time: {half}"
        );
        assert!(m.is_running(now + PANEL / 2));
        assert_eq!(m.value(now + PANEL), 1.0);
        assert!(!m.is_running(now + PANEL));
    }

    #[test]
    fn a_new_target_starts_from_the_current_value() {
        let now = t0();
        let mut m = Motion::settled(0.0);
        m.animate(1.0, PANEL, now, false);
        let mid = now + PANEL / 3;
        let at = m.value(mid);
        m.animate(0.0, PANEL, mid, false);
        assert_eq!(m.value(mid), at);
        assert!(m.value(mid + PANEL / 2) < at);
        assert_eq!(m.value(mid + PANEL), 0.0);
    }

    #[test]
    fn reduced_motion_jumps_to_the_target() {
        let now = t0();
        let mut m = Motion::settled(0.0);
        m.animate(1.0, PANEL, now, true);
        assert_eq!(m.value(now), 1.0);
        assert!(!m.is_running(now));
        m.play(0.0, 1.0, STAGGER, ENTER, now, true);
        assert_eq!(m.value(now), 1.0);
        assert!(!m.is_running(now));
    }

    #[test]
    fn a_bezier_curve_is_the_one_css_draws() {
        // The kit's own ease, as CSS writes it.
        let out = Curve::Bezier(0.215, 0.61, 0.355, 1.0);
        for step in 0..=20 {
            let t = step as f32 / 20.0;
            assert!((out.at(t) - ease_out_cubic(t)).abs() < 0.03, "at {t}");
            assert_eq!(Curve::OutCubic.at(t), ease_out_cubic(t));
        }
        let settle = Curve::Bezier(0.34, 1.56, 0.64, 1.0);
        assert_eq!((settle.at(0.0), settle.at(1.0)), (0.0, 1.0));
        assert!(settle.at(0.6) > 1.0, "past its end: {}", settle.at(0.6));
    }

    #[test]
    fn an_application_s_durations_and_curves_are_the_ones_of_what_moves() {
        let look = crate::Look::default();
        let ms = Duration::from_millis;
        let given = tokens::Tokens::new()
            .durations(tokens::Durations {
                panel: ms(100),
                ..Default::default()
            })
            .curve(Curve::Bezier(0.0, 0.0, 1.0, 1.0))
            .small_curve(Curve::Bezier(0.34, 1.56, 0.64, 1.0));
        tokens::install(&given, &look);
        let now = t0();
        let (mut all, mut small) = (Motion::settled(0.0), Motion::settled(0.0).small());
        all.animate(1.0, PANEL, now, false);
        small.animate(1.0, PANEL, now, false);
        assert!(
            (all.value(now + ms(50)) - 0.5).abs() < 0.01,
            "a straight line"
        );
        assert!(
            small.value(now + ms(60)) > 1.0,
            "a small thing goes past its end"
        );
        assert!(!all.is_running(now + ms(100)) && !small.is_running(now + ms(100)));
        // One that was still keeps its own curve when it moves again.
        small.settle(now + ms(100));
        small.animate(0.0, PANEL, now + ms(100), false);
        assert!(small.value(now + ms(160)) < 0.0);
        all.animate(0.0, HOVER, now + ms(100), false);
        assert!(
            all.is_running(now + ms(239)),
            "the others last what they did"
        );
        tokens::install(&tokens::Tokens::default(), &look);
    }

    #[test]
    fn a_delay_holds_the_start_value() {
        let now = t0();
        let mut m = Motion::settled(0.0);
        m.play(0.0, 1.0, STAGGER, ENTER, now, false);
        assert_eq!(m.value(now + STAGGER / 2), 0.0);
        assert!(m.is_running(now + STAGGER / 2));
        assert_eq!(m.value(now + STAGGER + ENTER), 1.0);
        assert!(!m.is_running(now + STAGGER + ENTER));
    }

    #[test]
    fn what_ticks_at_different_paces_meets() {
        let start = epoch(t0());
        let at = |ticks: u32| start + TICK * ticks;
        assert_eq!(until_tick(at(6), 3), TICK * 3, "drawn on its tick");
        assert_eq!(until_tick(at(7), 3), TICK * 2);
        assert_eq!(until_tick(at(7), 2), TICK);
        let early = at(9) - Duration::from_micros(500);
        assert_eq!(
            early + until_tick(early, 3),
            at(12),
            "a timer a little early"
        );
        let late = at(9) + Duration::from_millis(5);
        assert_eq!(late + until_tick(late, 3), at(12), "drawn a little late");
    }

    #[test]
    fn the_five_durations_follow_the_reference() {
        assert_eq!(
            [ENTER, PANEL, COVER, HOVER, PRESS].map(|d| d.as_millis()),
            [240, 280, 420, 140, 90]
        );
    }
}
