//! The tokens every screen reads, and the theme that holds them.
//!
//! A screen never names a colour: it reads [`palette`]. Shapes, type, sizes and motion are not
//! tokens of the palette; they never change with the theme.

use std::time::Duration;

use gpui_kit::{App, Global, Hsla, Pixels, SharedString, px};

use crate::color::{TEXT_CONTRAST, contrast, hex, mix, over, readable};
use crate::motion::{COVER, Motion};

/// The colours of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Behind everything.
    pub body: Hsla,
    /// The main area.
    pub bg: Hsla,
    /// The top bar.
    pub rail: Hsla,
    /// The left tree and the right rail.
    pub side: Hsla,
    pub card: Hsla,
    /// The user's bubble, inline code, quiet pills.
    pub card2: Hsla,
    /// Borders and guides.
    pub line: Hsla,
    /// Stronger borders.
    pub line2: Hsla,
    pub hover: Hsla,
    /// The selected row (the open item).
    pub sel: Hsla,
    pub text: Hsla,
    pub mute: Hsla,
    pub faint: Hsla,
    /// The primary: primary buttons, the logo mark, the focus ring.
    pub acc: Hsla,
    /// The ink on the primary.
    pub on_acc: Hsla,
    /// The composer's outer shell.
    pub shell: Hsla,
    /// The composer's field.
    pub field: Hsla,
    pub field_line: Hsla,
    pub focus_line: Hsla,
    pub focus_ring: Hsla,
    pub run: Hsla,
    pub run_bg: Hsla,
    /// Waits for the user, and nothing else.
    pub wait: Hsla,
    pub wait_bg: Hsla,
    /// The ink on a `wait` badge.
    pub on_wait: Hsla,
    /// The border of an approval card.
    pub wait_line: Hsla,
    /// Waits for something outside, with nothing for the user to do: a clock, a pill. Neither
    /// the orange of `wait`, the blue of `run` nor the grey of rest.
    pub pend: Hsla,
    pub pend_bg: Hsla,
    /// Waits on a person: someone else has the next move. Neither the violet of `pend`, which
    /// comes by itself, nor the orange of `wait`.
    pub away: Hsla,
    pub away_bg: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub fail: Hsla,
    pub fail_bg: Hsla,
    /// The ink on a `fail` fill: a danger button.
    pub on_fail: Hsla,
    /// The border of what failed: a failure's toast.
    pub fail_line: Hsla,
    /// Diff line backgrounds; their inks are `ok` and `fail`.
    pub add: Hsla,
    pub del: Hsla,
    /// What dims the content under a drawer.
    pub scrim: Hsla,
    /// The black of the shadow of a drawer, a menu, a dialog or a toast, at full strength: each
    /// takes its own share (`p.shadow.opacity(0.5)`). Lighter in Light, where the same share
    /// would be heavy.
    pub shadow: Hsla,
    /// The primary as an ink, for a word or a sign on a surface. None: [`acc`](Self::acc) itself;
    /// given by an application whose primary is only a fill.
    pub acc_ink: Option<Hsla>,
    /// What waits for the user as an ink. None: [`wait`](Self::wait) itself.
    pub wait_ink: Option<Hsla>,
    /// The faintest ink over [`card2`](Self::card2) and [`sel`](Self::sel). None:
    /// [`faint`](Self::faint) itself.
    pub faint_over: Option<Hsla>,
    /// The focus ring. None, or where it does not stand out at 3:1 from the page and the cards:
    /// [`text`](Self::text).
    pub focus: Option<Hsla>,
}

/// The kit's own palette comes light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shade {
    Light,
    #[default]
    Dark,
}

impl Palette {
    /// The kit's own palette in that shade: what an application shows unless it gives its own.
    pub fn own(shade: Shade) -> Self {
        match shade {
            Shade::Light => Self::light(),
            Shade::Dark => Self::base(),
        }
    }

    /// The own light palette: the dark one's roles on a near-white page. The bars and the
    /// cards sit a step toward the ink (never white, which would be the page itself), the states
    /// are deepened until they read as text on every surface, and the primary is a near-black.
    pub fn light() -> Self {
        Self {
            body: hex(0xebebea),
            bg: hex(0xfbfbfa),
            rail: hex(0xf2f2f1),
            side: hex(0xf5f5f4),
            card: hex(0xf4f4f3),
            card2: hex(0xebebea),
            line: hex(0xe2e2e0),
            line2: hex(0xd4d4d2),
            hover: hex(0xededec),
            sel: hex(0xe5e5e3),
            text: hex(0x171717),
            mute: hex(0x4f4f4e),
            faint: hex(0x636362),
            acc: hex(0x1c1c1c),
            on_acc: hex(0xfafafa),
            shell: hex(0xf4f4f3),
            field: hex(0xfdfdfd),
            field_line: hex(0xdadad8),
            focus_line: hex(0xb8b8b6),
            focus_ring: hex(0xe9e9e7),
            run: hex(0x2251c4),
            run_bg: hex(0xe7edfb),
            wait: hex(0x8f5200),
            wait_bg: hex(0xfaefdc),
            on_wait: hex(0xffffff),
            wait_line: hex(0xe8cf9e),
            pend: hex(0x5b34c2),
            pend_bg: hex(0xf0eafb),
            away: hex(0x0a6b68),
            away_bg: hex(0xdff3f1),
            ok: hex(0x17703a),
            ok_bg: hex(0xe2f2e7),
            fail: hex(0xb3261e),
            fail_bg: hex(0xfbe7e5),
            on_fail: hex(0xffffff),
            fail_line: hex(0xeab8b3),
            add: hex(0xe4f3e8),
            del: hex(0xfbe8e6),
            scrim: gpui_kit::rgba(0x0000004d).into(),
            shadow: gpui_kit::rgba(0x0000004d).into(),
            acc_ink: None,
            wait_ink: None,
            faint_over: None,
            focus: None,
        }
    }

    /// The own dark palette: neutral greys, an off-white primary.
    pub fn base() -> Self {
        Self {
            body: hex(0x0b0b0b),
            bg: hex(0x141414),
            rail: hex(0x101010),
            side: hex(0x121212),
            card: hex(0x1b1b1b),
            card2: hex(0x222222),
            line: hex(0x262626),
            line2: hex(0x303030),
            hover: hex(0x212121),
            sel: hex(0x262626),
            text: hex(0xececec),
            mute: hex(0xa3a3a3),
            faint: hex(0x8a8a8a),
            acc: hex(0xececec),
            on_acc: hex(0x111111),
            shell: hex(0x1a1a1a),
            field: hex(0x121212),
            field_line: hex(0x2a2a2a),
            focus_line: hex(0x3a3a3a),
            focus_ring: hex(0x1f1f1f),
            run: hex(0x7aa7ff),
            run_bg: hex(0x18233a),
            wait: hex(0xf5a524),
            wait_bg: hex(0x2e2210),
            on_wait: hex(0x1d1300),
            wait_line: hex(0x4a3511),
            pend: hex(0xb69cff),
            pend_bg: hex(0x251d3d),
            away: hex(0x4fd1c5),
            away_bg: hex(0x10292a),
            ok: hex(0x4ade80),
            ok_bg: hex(0x15291c),
            fail: hex(0xf87171),
            fail_bg: over(hex(0xf87171), 0.15, hex(0x141414)),
            on_fail: hex(0x1a0606),
            fail_line: hex(0x5a2a2a),
            add: hex(0x132a1b),
            del: hex(0x2c1515),
            scrim: gpui_kit::rgba(0x00000080).into(),
            shadow: gpui_kit::rgba(0x000000ff).into(),
            acc_ink: None,
            wait_ink: None,
            faint_over: None,
            focus: None,
        }
    }

    /// Every ink checked against what it is drawn on, and moved until it reads.
    pub fn with_readable_inks(mut self) -> Self {
        let min = TEXT_CONTRAST;
        self.text = readable(self.text, self.card, min);
        self.mute = readable(self.mute, self.card, min);
        self.faint = readable(self.faint, self.card2, min);
        self.on_acc = readable(self.on_acc, self.acc, min);
        self.run = readable(self.run, self.run_bg, min);
        self.wait = readable(self.wait, self.wait_bg, min);
        self.on_wait = readable(self.on_wait, self.wait, min);
        self.pend = readable(self.pend, self.pend_bg, min);
        self.away = readable(self.away, self.away_bg, min);
        self.ok = readable(self.ok, self.ok_bg, min);
        self.fail = readable(self.fail, self.fail_bg, min);
        self.on_fail = readable(self.on_fail, self.fail, min);
        self.acc_ink = self.acc_ink.map(|ink| readable(ink, self.card, min));
        self.wait_ink = self.wait_ink.map(|ink| readable(ink, self.wait_bg, min));
        self.faint_over = self.faint_over.map(|ink| readable(ink, self.sel, min));
        self
    }

    /// Every token `t` of the way from `self` to `to`.
    pub fn mix(&self, to: &Self, t: f32) -> Self {
        let m = |a: Hsla, b: Hsla| mix(a, b, t);
        // A role that neither gives stays the one it falls back to.
        let role = |from: Option<Hsla>, to: Option<Hsla>, a: Hsla, b: Hsla| {
            from.or(to).map(|_| mix(a, b, t))
        };
        Self {
            body: m(self.body, to.body),
            bg: m(self.bg, to.bg),
            rail: m(self.rail, to.rail),
            side: m(self.side, to.side),
            card: m(self.card, to.card),
            card2: m(self.card2, to.card2),
            line: m(self.line, to.line),
            line2: m(self.line2, to.line2),
            hover: m(self.hover, to.hover),
            sel: m(self.sel, to.sel),
            text: m(self.text, to.text),
            mute: m(self.mute, to.mute),
            faint: m(self.faint, to.faint),
            acc: m(self.acc, to.acc),
            on_acc: m(self.on_acc, to.on_acc),
            shell: m(self.shell, to.shell),
            field: m(self.field, to.field),
            field_line: m(self.field_line, to.field_line),
            focus_line: m(self.focus_line, to.focus_line),
            focus_ring: m(self.focus_ring, to.focus_ring),
            run: m(self.run, to.run),
            run_bg: m(self.run_bg, to.run_bg),
            wait: m(self.wait, to.wait),
            wait_bg: m(self.wait_bg, to.wait_bg),
            on_wait: m(self.on_wait, to.on_wait),
            wait_line: m(self.wait_line, to.wait_line),
            pend: m(self.pend, to.pend),
            pend_bg: m(self.pend_bg, to.pend_bg),
            away: m(self.away, to.away),
            away_bg: m(self.away_bg, to.away_bg),
            ok: m(self.ok, to.ok),
            ok_bg: m(self.ok_bg, to.ok_bg),
            fail: m(self.fail, to.fail),
            fail_bg: m(self.fail_bg, to.fail_bg),
            on_fail: m(self.on_fail, to.on_fail),
            fail_line: m(self.fail_line, to.fail_line),
            add: m(self.add, to.add),
            del: m(self.del, to.del),
            scrim: m(self.scrim, to.scrim),
            shadow: m(self.shadow, to.shadow),
            acc_ink: role(self.acc_ink, to.acc_ink, self.acc_ink(), to.acc_ink()),
            wait_ink: role(self.wait_ink, to.wait_ink, self.wait_ink(), to.wait_ink()),
            faint_over: role(
                self.faint_over,
                to.faint_over,
                self.faint_over(1.),
                to.faint_over(1.),
            ),
            focus: role(self.focus, to.focus, self.ring_ink(), to.ring_ink()),
        }
    }

    /// The ink of a word or a sign in the primary.
    pub fn acc_ink(&self) -> Hsla {
        self.acc_ink.unwrap_or(self.acc)
    }

    /// The ink of a word or a sign of what waits for the user.
    pub fn wait_ink(&self) -> Hsla {
        self.wait_ink.unwrap_or(self.wait)
    }

    /// The faintest ink on a surface that is `on` (0 to 1) of the way to a raised or chosen one.
    pub fn faint_over(&self, on: f32) -> Hsla {
        match self.faint_over {
            Some(ink) => mix(self.faint, ink, on),
            None => self.faint,
        }
    }

    /// The colour of the focus ring.
    pub fn ring_ink(&self) -> Hsla {
        let stands_out = |ink: &Hsla| {
            [self.bg, self.card]
                .iter()
                .all(|on| contrast(*ink, *on) >= 3.)
        };
        self.focus.filter(stands_out).unwrap_or(self.text)
    }
}

/// Radii, in pixels. They never change with the theme.
pub mod radius {
    use super::*;
    pub const ROW: Pixels = px(7.);
    pub const LIST_ROW: Pixels = px(8.);
    pub const CARD: Pixels = px(12.);
    pub const COMPOSER: Pixels = px(16.);
    pub const FIELD: Pixels = px(11.);
    pub const PILL: Pixels = px(5.);
    pub const BUTTON: Pixels = px(7.);
}

/// A look an application gives: an id the user's choice keeps, a name a person reads, and its
/// palette in each shade.
#[derive(Clone, Debug)]
pub struct Theme {
    pub id: SharedString,
    pub name: SharedString,
    pub palette: fn(Shade) -> Palette,
}

impl Theme {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        palette: fn(Shade) -> Palette,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            palette,
        }
    }
}

/// The palette in use, cross-fading toward a new one when the theme changes.
pub struct Colours {
    from: Palette,
    to: Palette,
    fade: Motion,
}

impl Global for Colours {}

impl Colours {
    fn new(palette: Palette) -> Self {
        Self {
            from: palette,
            to: palette,
            fade: Motion::settled(1.0),
        }
    }
}

/// The tokens to draw with now.
pub fn palette(cx: &App) -> Palette {
    let Some(theme) = cx.try_global::<Colours>() else {
        return Palette::base();
    };
    let now = cx.background_executor().now();
    if !theme.fade.is_running(now) {
        return theme.to;
    }
    theme.from.mix(&theme.to, theme.fade.value(now))
}

/// The palette the theme is heading to.
pub fn target_palette(cx: &App) -> Palette {
    cx.try_global::<Colours>()
        .map_or_else(Palette::base, |theme| theme.to)
}

/// Switches to `palette`, cross-fading every window over [`COVER`] (at once with reduced
/// motion). The fade redraws the windows at a fixed rate while it runs, then stops.
pub fn set_palette(palette: Palette, cx: &mut App) {
    let now = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    if !cx.has_global::<Colours>() {
        cx.set_global(Colours::new(palette));
        cx.refresh_windows();
        return;
    }
    let current = self::palette(cx);
    let theme = cx.global_mut::<Colours>();
    if theme.to == palette {
        return;
    }
    theme.from = current;
    theme.to = palette;
    theme
        .fade
        .play(0.0, 1.0, Duration::ZERO, COVER, now, reduce);
    cx.refresh_windows();
    if reduce {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(FADE_FRAME).await;
            let running = cx.update(|cx| {
                // The fields that follow the theme restyle themselves a frame at a time.
                cx.global_mut::<Colours>();
                cx.refresh_windows();
                let now = cx.background_executor().now();
                cx.try_global::<Colours>()
                    .is_some_and(|theme| theme.fade.is_running(now))
            });
            if !running {
                break;
            }
        }
    })
    .detach();
}

/// The interval between two frames of the palette's cross-fade.
const FADE_FRAME: Duration = Duration::from_millis(16);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_base_palette_reads() {
        let p = Palette::base();
        assert_eq!(
            p.with_readable_inks(),
            p,
            "the base theme needs no correction"
        );
        assert!(contrast(p.text, p.bg) >= TEXT_CONTRAST);
        assert!(contrast(p.on_acc, p.acc) >= TEXT_CONTRAST);
    }

    #[test]
    fn what_waits_for_the_outside_has_a_colour_of_its_own_that_reads_in_both_shades() {
        for shade in [Shade::Dark, Shade::Light] {
            let p = Palette::own(shade);
            // Not the primary, not running, not the user's turn, not the grey of rest.
            for (name, other) in [
                ("run", p.run),
                ("wait", p.wait),
                ("ok", p.ok),
                ("fail", p.fail),
                ("mute", p.mute),
                ("faint", p.faint),
                ("acc", p.acc),
            ] {
                assert_ne!(p.pend, other, "{shade:?}: pend is not {name}");
            }
            let surfaces = [
                p.body, p.bg, p.rail, p.side, p.card, p.card2, p.hover, p.sel, p.shell, p.field,
            ];
            for surface in surfaces {
                let ratio = contrast(p.pend, surface);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "{shade:?}: pend on a surface {ratio:.2}"
                );
            }
            let ratio = contrast(p.pend, p.pend_bg);
            assert!(
                ratio >= TEXT_CONTRAST,
                "{shade:?}: pend on pend_bg {ratio:.2}"
            );
            assert_eq!(
                p.with_readable_inks(),
                p,
                "{shade:?}: it needs no correction"
            );
        }
    }

    #[test]
    fn what_waits_on_a_person_has_a_colour_of_its_own_that_reads_in_both_shades() {
        for shade in [Shade::Dark, Shade::Light] {
            let p = Palette::own(shade);
            // Not what comes by itself, not the user's turn, not running, not the grey of rest.
            for (name, other) in [
                ("pend", p.pend),
                ("run", p.run),
                ("wait", p.wait),
                ("ok", p.ok),
                ("fail", p.fail),
                ("mute", p.mute),
                ("faint", p.faint),
                ("acc", p.acc),
            ] {
                assert_ne!(p.away, other, "{shade:?}: away is not {name}");
            }
            let surfaces = [
                p.body, p.bg, p.rail, p.side, p.card, p.card2, p.hover, p.sel, p.shell, p.field,
            ];
            for surface in surfaces {
                let ratio = contrast(p.away, surface);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "{shade:?}: away on a surface {ratio:.2}"
                );
            }
            let ratio = contrast(p.away, p.away_bg);
            assert!(
                ratio >= TEXT_CONTRAST,
                "{shade:?}: away on away_bg {ratio:.2}"
            );
            assert_eq!(
                p.with_readable_inks(),
                p,
                "{shade:?}: it needs no correction"
            );
        }
    }

    #[test]
    fn the_shadows_of_light_are_lighter_and_those_of_dark_are_unchanged() {
        let (light, dark) = (Palette::own(Shade::Light), Palette::base());
        // Dark: a black at full strength, each overlay takes its own share, as before.
        assert_eq!((dark.shadow.l, dark.shadow.a), (0.0, 1.0));
        // A shadow that is deep on a dark page is heavy on a light one.
        assert_eq!(light.shadow.l, 0.0);
        assert!(light.shadow.a < 0.5, "a lighter shadow: {}", light.shadow.a);
    }

    #[test]
    fn the_light_palette_has_every_role_and_its_text_reads() {
        let light = Palette::own(Shade::Light);
        let dark = Palette::own(Shade::Dark);
        assert_eq!(
            dark,
            Palette::base(),
            "the own palette in Dark is the base one"
        );
        assert!(light.bg.l > 0.9, "a light background");
        assert_eq!(light.with_readable_inks(), light, "it needs no correction");
        // The surfaces keep the dark palette's order of distance from the background: the body
        // and the bars set back, the cards a step toward the ink, never white.
        assert!(light.body.l < light.rail.l && light.rail.l < light.bg.l);
        assert!(light.card.l < light.bg.l && light.card2.l < light.card.l);
        assert!(light.line.l < light.card.l && light.line2.l < light.line.l);
        // Every ink against every surface it is drawn on.
        let surfaces = [
            ("body", light.body),
            ("bg", light.bg),
            ("rail", light.rail),
            ("side", light.side),
            ("card", light.card),
            ("card2", light.card2),
            ("hover", light.hover),
            ("sel", light.sel),
            ("shell", light.shell),
            ("field", light.field),
        ];
        let inks = [
            ("text", light.text),
            ("mute", light.mute),
            ("faint", light.faint),
            ("run", light.run),
            ("wait", light.wait),
            ("pend", light.pend),
            ("away", light.away),
            ("ok", light.ok),
            ("fail", light.fail),
        ];
        for (ink_name, ink) in inks {
            for (surface_name, surface) in surfaces {
                let ratio = contrast(ink, surface);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "{ink_name} on {surface_name}: {ratio:.2}"
                );
            }
        }
        for (name, ink, fill) in [
            ("on_acc", light.on_acc, light.acc),
            ("run", light.run, light.run_bg),
            ("wait", light.wait, light.wait_bg),
            ("on_wait", light.on_wait, light.wait),
            ("pend", light.pend, light.pend_bg),
            ("away", light.away, light.away_bg),
            ("ok", light.ok, light.ok_bg),
            ("fail", light.fail, light.fail_bg),
            ("on_fail", light.on_fail, light.fail),
            ("ok on add", light.ok, light.add),
            ("fail on del", light.fail, light.del),
            ("text on add", light.text, light.add),
            ("text on del", light.text, light.del),
        ] {
            let ratio = contrast(ink, fill);
            assert!(ratio >= TEXT_CONTRAST, "{name}: {ratio:.2}");
        }
    }
}
