#![cfg(feature = "omarchy")]
//! Omarchy mode: on an Omarchy desktop the palette comes from the current Omarchy theme, and
//! follows it live.
//!
//! The theme is read from `$XDG_STATE_HOME/omarchy/current/theme/colors.toml`. Its backgrounds and
//! foregrounds give the surfaces and text levels, its `accent` the primary, its blue, yellow,
//! green and red the states. Missing keys are derived by mixing `background` and `foreground`;
//! every ink is then checked for contrast and moved until it reads. A theme missing a required
//! key, or unreadable, is not used, with the reason.
//!
//! [`Omarchy`] is a [`DesktopTheme`]: what is shown, the fallback and the live follow are the
//! kit's ([`appearance`](crate::appearance)). Built only with the kit's `omarchy` feature.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::Hsla;

use crate::appearance::DesktopTheme;
use crate::color::{hex, mix, over, parse_hex};
use crate::theme::Palette;

/// Where the desktop is described; injectable so tests never read the real machine.
#[derive(Clone, Debug)]
pub struct Environment {
    pub os_release: PathBuf,
    pub state_home: PathBuf,
}

impl Environment {
    /// `/etc/os-release` and `$XDG_STATE_HOME` (or `~/.local/state`).
    pub fn from_system() -> Self {
        let state_home = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
            })
            .unwrap_or_default();
        Self {
            os_release: PathBuf::from("/etc/os-release"),
            state_home,
        }
    }

    /// `ID=omarchy` in os-release.
    pub fn is_omarchy(&self) -> bool {
        std::fs::read_to_string(&self.os_release).is_ok_and(|text| {
            text.lines().any(|line| {
                line.trim()
                    .strip_prefix("ID=")
                    .is_some_and(|id| id.trim_matches(['"', '\'']) == "omarchy")
            })
        })
    }

    pub fn colors_path(&self) -> PathBuf {
        self.state_home.join("omarchy/current/theme/colors.toml")
    }
}

/// Keys a theme must give; everything else can be derived.
const REQUIRED: [&str; 3] = ["background", "foreground", "accent"];

/// Whether `key` names a colour of a theme file. Any other string in the file (`mode`, a name)
/// says something else and is not read.
fn is_colour_key(key: &str) -> bool {
    const NAMES: [&str; 8] = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    let ansi = key.strip_prefix("bright_").unwrap_or(key);
    matches!(key, "background" | "foreground" | "accent" | "cursor")
        || key.starts_with("selection")
        || key.ends_with("_background")
        || key.ends_with("_foreground")
        || NAMES.contains(&ansi)
        || key
            .strip_prefix("color")
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| n < 16)
}

/// Maps a `colors.toml` to the window's tokens.
pub fn palette_from_toml(text: &str) -> Result<Palette, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("colors.toml does not parse: {e}"))?;
    let mut colors = HashMap::new();
    for (key, value) in &table {
        let Some(text) = value.as_str().filter(|_| is_colour_key(key)) else {
            continue;
        };
        let color = parse_hex(text).ok_or_else(|| format!("`{key}` is not a colour: {text:?}"))?;
        colors.insert(key.as_str(), color);
    }
    for key in REQUIRED {
        if !colors.contains_key(key) {
            return Err(format!("colors.toml has no `{key}`"));
        }
    }
    // The first name present wins; the ANSI names are what older theme files give.
    let get = |names: &[&str]| names.iter().find_map(|n| colors.get(n).copied());
    let bg = colors["background"];
    let fg = colors["foreground"];
    let accent = colors["accent"];
    let toward_fg = |t: f32| mix(bg, fg, t);
    // `darker` and `dark` sit below the background in lightness: away from the foreground on a
    // dark theme, toward it on a light one. `lighter` stays toward the foreground on both: on a
    // light theme away from it would clamp to white, the background of a white theme and the
    // kit's own surface.
    let sign = if fg.l > bg.l { -1.0 } else { 1.0 };

    let darker = get(&["darker_background"]).unwrap_or_else(|| toward_fg(sign * 0.05));
    let dark = get(&["dark_background"]).unwrap_or_else(|| toward_fg(sign * 0.02));
    let lighter = get(&["lighter_background"]).unwrap_or_else(|| toward_fg(0.04));
    let bright_fg = get(&["bright_foreground"]).unwrap_or_else(|| mix(fg, bg, -0.15));
    let dark_fg = get(&["dark_foreground"]).unwrap_or_else(|| mix(fg, bg, 0.4));
    let selection =
        get(&["selection", "selection_background"]).unwrap_or_else(|| mix(bg, accent, 0.15));
    let base = Palette::base();
    let blue = get(&["blue", "color4"]).unwrap_or(base.run);
    let yellow = get(&["yellow", "color3"]).unwrap_or(base.wait);
    let violet = get(&["magenta", "color5"]).unwrap_or(base.pend);
    let cyan = get(&["cyan", "color6"]).unwrap_or(base.away);
    let green = get(&["green", "color2"]).unwrap_or(base.ok);
    let red = get(&["red", "color1"]).unwrap_or(base.fail);
    let tint = |c: Hsla| over(c, 0.15, bg);

    Ok(Palette {
        body: darker,
        bg,
        rail: dark,
        side: dark,
        card: lighter,
        card2: toward_fg(0.06),
        line: toward_fg(0.08),
        line2: toward_fg(0.12),
        hover: toward_fg(0.04),
        sel: selection,
        text: bright_fg,
        mute: mix(fg, dark_fg, 0.5),
        faint: dark_fg,
        acc: accent,
        on_acc: bg,
        shell: lighter,
        field: dark,
        field_line: toward_fg(0.10),
        focus_line: over(accent, 0.4, dark),
        focus_ring: over(accent, 0.08, lighter),
        run: blue,
        run_bg: tint(blue),
        wait: yellow,
        wait_bg: tint(yellow),
        on_wait: bg,
        wait_line: over(yellow, 0.3, lighter),
        pend: violet,
        pend_bg: tint(violet),
        away: cyan,
        away_bg: tint(cyan),
        ok: green,
        ok_bg: tint(green),
        fail: red,
        fail_bg: tint(red),
        on_fail: bg,
        fail_line: over(red, 0.3, lighter),
        add: over(green, 0.13, bg),
        del: over(red, 0.13, bg),
        scrim: hex(0x000000).opacity(0.5),
        shadow: hex(0x000000),
        acc_ink: None,
        wait_ink: None,
        faint_over: None,
        focus: None,
    }
    .with_readable_inks())
}

/// What identifies one version of the theme file: the file behind the `current` link, and its
/// modification time.
type Stamp = Option<(PathBuf, SystemTime)>;

fn stamp(path: &Path) -> Stamp {
    let real = std::fs::canonicalize(path).ok()?;
    let modified = std::fs::metadata(&real).and_then(|m| m.modified()).ok()?;
    Some((real, modified))
}

/// The current Omarchy theme, as a desktop source: an application offers it with
/// `Identity::new(..).desktop(Omarchy::from_system())`.
#[derive(Debug)]
pub struct Omarchy {
    env: Environment,
    /// The version of the theme file last read.
    seen: RefCell<Stamp>,
}

impl Omarchy {
    /// The Omarchy of the desktop described by `env`.
    pub fn new(env: Environment) -> Self {
        let seen = RefCell::new(stamp(&env.colors_path()));
        Self { env, seen }
    }

    /// The Omarchy of this machine.
    pub fn from_system() -> Self {
        Self::new(Environment::from_system())
    }
}

impl DesktopTheme for Omarchy {
    fn id(&self) -> &'static str {
        "omarchy"
    }

    fn name(&self) -> &'static str {
        "Omarchy"
    }

    fn available(&self) -> bool {
        self.env.is_omarchy()
    }

    fn read(&self) -> Result<Palette, String> {
        let path = self.env.colors_path();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        palette_from_toml(&text)
    }

    /// One `stat` of the theme file: a theme switch points `current` elsewhere, or rewrites it.
    fn changed(&self) -> bool {
        let now = stamp(&self.env.colors_path());
        now != self.seen.replace(now.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{TEXT_CONTRAST, contrast};

    #[test]
    fn os_release_names_omarchy() {
        let dir = tempfile::tempdir().unwrap();
        let env = Environment {
            os_release: dir.path().join("os-release"),
            state_home: dir.path().into(),
        };
        assert!(!env.is_omarchy(), "no file, no Omarchy");
        std::fs::write(&env.os_release, "NAME=\"Arch Linux\"\nID=arch\n").unwrap();
        assert!(!env.is_omarchy());
        std::fs::write(
            &env.os_release,
            "NAME=Omarchy\nID=\"omarchy\"\nID_LIKE=arch\n",
        )
        .unwrap();
        assert!(env.is_omarchy());
    }

    #[test]
    fn an_omarchy_theme_keeps_the_shadows_full_strength() {
        let p = palette_from_toml(
            "background = \"#1a1b26\"\nforeground = \"#a9b1d6\"\naccent = \"#7aa2f7\"\n",
        )
        .unwrap();
        assert_eq!(p.shadow, Palette::base().shadow, "as today");
    }

    #[test]
    fn derived_keys_fill_a_minimal_theme() {
        let p = palette_from_toml(
            "background = \"#1a1b26\"\nforeground = \"#a9b1d6\"\naccent = \"#7aa2f7\"\n",
        )
        .unwrap();
        assert_eq!(p.bg, hex(0x1a1b26));
        assert_eq!(p.acc, hex(0x7aa2f7));
        assert!(p.card.l > p.bg.l && p.rail.l < p.bg.l && p.body.l < p.rail.l);
        assert!(contrast(p.text, p.card) >= TEXT_CONTRAST);
    }

    #[test]
    fn ansi_names_give_the_state_colours() {
        let p = palette_from_toml(
            "background = \"#101010\"\nforeground = \"#d0d0d0\"\naccent = \"#88aaff\"\n\
             color1 = \"#ff5f5f\"\ncolor2 = \"#5fd75f\"\ncolor3 = \"#ffd75f\"\ncolor4 = \"#5fafff\"\n",
        )
        .unwrap();
        assert_eq!(
            [p.fail, p.ok, p.wait, p.run],
            [hex(0xff5f5f), hex(0x5fd75f), hex(0xffd75f), hex(0x5fafff)]
        );
    }

    #[test]
    fn the_magenta_of_a_theme_is_what_waits_and_its_absence_falls_back_to_the_kit_s() {
        let theme = "background = \"#101010\"\nforeground = \"#d0d0d0\"\naccent = \"#88aaff\"\n";
        let with = palette_from_toml(&format!("{theme}color5 = \"#d787ff\"\n")).unwrap();
        assert_eq!(with.pend, hex(0xd787ff));
        assert!(contrast(with.pend, with.pend_bg) >= TEXT_CONTRAST);
        let without = palette_from_toml(theme).unwrap();
        assert_eq!(without.pend, Palette::base().pend);
    }

    #[test]
    fn the_cyan_of_a_theme_is_what_waits_on_a_person_and_its_absence_falls_back_to_the_kit_s() {
        let theme = "background = \"#101010\"\nforeground = \"#d0d0d0\"\naccent = \"#88aaff\"\n";
        let with = palette_from_toml(&format!("{theme}color6 = \"#5fd7d7\"\n")).unwrap();
        assert_eq!(with.away, hex(0x5fd7d7));
        assert!(contrast(with.away, with.away_bg) >= TEXT_CONTRAST);
        let without = palette_from_toml(theme).unwrap();
        assert_eq!(without.away, Palette::base().away);
    }

    #[test]
    fn a_dim_magenta_is_moved_until_what_waits_reads_on_its_tint() {
        let dim = hex(0x4a2a5a);
        let p = palette_from_toml(
            "background = \"#101010\"\nforeground = \"#d0d0d0\"\naccent = \"#88aaff\"\n\
             color5 = \"#4a2a5a\"\n",
        )
        .unwrap();
        assert_ne!(p.pend, dim, "the theme's own magenta is too dim to read");
        assert!(contrast(p.pend, p.pend_bg) >= TEXT_CONTRAST);
    }

    #[test]
    fn a_bad_value_is_a_reason() {
        let err = palette_from_toml(
            "background = \"#101010\"\nforeground = \"nope\"\naccent = \"#88aaff\"\n",
        )
        .unwrap_err();
        assert!(err.contains("foreground"), "{err}");
    }

    #[test]
    fn a_theme_holding_a_mode_key_is_followed() {
        let p = palette_from_toml(
            "mode = \"light\"\naccent = \"#1e66f5\"\nbackground = \"#eff1f5\"\n\
             foreground = \"#4c4f69\"\ncolor1 = \"#d20f39\"\n",
        )
        .unwrap();
        assert_eq!(p.bg, hex(0xeff1f5));
        assert_eq!(p.acc, hex(0x1e66f5));
        assert!(contrast(p.text, p.card) >= TEXT_CONTRAST);
    }

    #[test]
    fn an_unknown_string_key_is_ignored() {
        let p = palette_from_toml(
            "name = \"Latte\"\nnote = \"not #a colour\"\nbackground = \"#101010\"\n\
             foreground = \"#d0d0d0\"\naccent = \"#88aaff\"\n",
        )
        .unwrap();
        assert_eq!(p.bg, hex(0x101010));
    }

    #[test]
    fn a_colour_key_with_a_bad_value_still_refuses_the_theme_and_is_named() {
        for key in ["background", "color7", "bright_red", "selection_foreground"] {
            let err = palette_from_toml(&format!(
                "background = \"#101010\"\nforeground = \"#d0d0d0\"\naccent = \"#88aaff\"\n\
                 {key} = \"not a colour\"\n"
            ))
            .unwrap_err();
            assert!(err.contains(key), "{err}");
        }
    }

    #[test]
    fn a_light_theme_keeps_the_order_of_its_shades() {
        for (bg, fg) in [
            (0xeff1f5, 0x4c4f69),
            (0xfafafa, 0x1c1c1c),
            (0xffffff, 0x1c1c1c),
        ] {
            let p = palette_from_toml(&format!(
                "accent = \"#1e66f5\"\nbackground = \"#{bg:06x}\"\nforeground = \"#{fg:06x}\"\n"
            ))
            .unwrap();
            assert!(
                p.body.l < p.rail.l && p.rail.l < p.bg.l,
                "{bg:06x}: body {} rail {} bg {}",
                p.body.l,
                p.rail.l,
                p.bg.l
            );
            // A card is told from the background by being a little toward the foreground, never
            // by clamping to white, which on a white theme is the background itself.
            assert!(
                p.card.l < p.bg.l && p.card != gpui_kit::white(),
                "{bg:06x}: the card is set apart"
            );
            assert!(contrast(p.text, p.card) >= TEXT_CONTRAST);
            assert!(contrast(p.faint, p.card2) >= TEXT_CONTRAST);
        }
    }
}
