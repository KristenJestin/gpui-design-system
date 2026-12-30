//! The icons in two tones: the second tone is the first one let through at 20 % (a stroke at
//! 45 % at least), it shows in what GPUI draws, which keeps only the transparency of an svg, it is
//! one picture, and the application chooses the set while every `Icon` stays in both.

use gpui_design_system::{Icon, Icons, IconsTwoTones};
use gpui_kit::AssetSource;
use resvg::{tiny_skia, usvg};

/// The closed set: a new icon is validated first, then added here.
const DRAWN: [&str; 55] = [
    "app-window",
    "arrow-down",
    "arrow-up",
    "ask",
    "bell",
    "book",
    "bot",
    "box",
    "chart-column",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevron-up",
    "circle-alert",
    "clock",
    "copy",
    "database",
    "ellipsis",
    "eye",
    "file",
    "file-text",
    "folder",
    "git-branch",
    "globe",
    "hand",
    "laptop",
    "layers",
    "list",
    "lock",
    "lock-open",
    "mail",
    "message-square",
    "monitor",
    "panel-right-open",
    "paperclip",
    "play",
    "plug",
    "plus",
    "search",
    "server",
    "settings",
    "sliders-horizontal",
    "smartphone",
    "sparkles",
    "stop",
    "tablet",
    "tag",
    "terminal",
    "trash",
    "trash-2",
    "triangle-alert",
    "undo-2",
    "x",
    "zap",
];

fn markup(source: &dyn AssetSource, path: &str) -> String {
    let bytes = source
        .load(path)
        .unwrap()
        .unwrap_or_else(|| panic!("{path} is not served"));
    String::from_utf8(bytes.into_owned()).unwrap()
}

fn drawn() -> Vec<(String, String)> {
    IconsTwoTones::drawn()
        .map(|path| (path.to_owned(), markup(&IconsTwoTones, path)))
        .collect()
}

/// The values of every `attribute="…"` of `svg`.
fn values(svg: &str, attribute: &str) -> Vec<f32> {
    let key = format!(" {attribute}=\"");
    svg.match_indices(&key)
        .map(|(at, key_)| {
            let rest = &svg[at + key_.len()..];
            rest[..rest.find('"').unwrap()].parse().unwrap()
        })
        .collect()
}

/// The alpha of each pixel of `svg` drawn on 96 px, as GPUI keeps it: it takes the alpha of what
/// `resvg` rasterises and paints it with the colour of the element.
fn alphas(svg: &str) -> Vec<u8> {
    let tree = usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default()).unwrap();
    let mut pixmap = tiny_skia::Pixmap::new(96, 96).unwrap();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(4., 4.),
        &mut pixmap.as_mut(),
    );
    pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect()
}

fn near(alpha: u8, level: u8) -> bool {
    alpha.abs_diff(level) <= 4
}

#[test]
fn the_set_is_closed() {
    let mut found: Vec<String> = IconsTwoTones::drawn()
        .map(|path| {
            path.trim_start_matches("icons/")
                .trim_end_matches(".svg")
                .to_owned()
        })
        .collect();
    found.sort();
    assert_eq!(found, DRAWN);
}

#[test]
fn the_second_tone_shows_in_what_gpui_draws() {
    let mut toned = 0;
    for (path, svg) in drawn() {
        let fills = svg.contains("opacity=\"0.2\"");
        let strokes = svg.contains("stroke-opacity=\"0.45\"");
        if !fills && !strokes {
            continue;
        }
        toned += 1;
        let alphas = alphas(&svg);
        let count = |level: u8| alphas.iter().filter(|alpha| near(**alpha, level)).count();
        let full = alphas.iter().filter(|alpha| **alpha >= 250).count();
        assert!(full >= 30, "{path}: its first tone is drawn, {full} px");
        // 20 % of 255 is 51, 45 % is 115.
        let level = if fills { 51 } else { 115 };
        assert!(
            count(level) >= 30,
            "{path}: its second tone is drawn at {level}, {} px",
            count(level)
        );
    }
    assert!(toned >= 30, "most of the set has a second tone: {toned}");
}

#[test]
fn a_tone_is_one_picture_never_two_over_each_other() {
    for (path, svg) in drawn() {
        assert_eq!(svg.matches("<svg").count(), 1, "{path}: one picture");
        for nested in ["<image", "<use", "<foreignObject", "<symbol", "<pattern"] {
            assert!(!svg.contains(nested), "{path} holds {nested}");
        }
    }
}

#[test]
fn the_second_tone_is_at_twenty_percent_and_a_paled_stroke_at_forty_five_at_least() {
    for (path, svg) in drawn() {
        for alpha in values(&svg, "fill-opacity")
            .into_iter()
            .chain(values(&svg, "opacity"))
        {
            assert_eq!(alpha, 0.2, "{path}: a surface is at 20 %");
        }
        for alpha in values(&svg, "stroke-opacity") {
            assert!(alpha >= 0.45, "{path}: a stroke is at {alpha}");
        }
    }
}

#[test]
fn the_three_sources_share_the_grid_and_the_stroke() {
    for (path, svg) in drawn() {
        assert!(svg.contains("viewBox=\"0 0 24 24\""), "{path}: the grid");
        assert!(svg.contains("stroke-width=\"2\""), "{path}: the stroke");
        assert!(svg.contains("stroke-linecap=\"round\""), "{path}: the ends");
        assert!(
            svg.contains("stroke-linejoin=\"round\""),
            "{path}: the joins"
        );
    }
}

#[test]
fn every_icon_is_served_by_both_sets() {
    for icon in Icon::ALL {
        for (name, source) in [
            ("the lines", &Icons as &dyn AssetSource),
            ("two tones", &IconsTwoTones as &dyn AssetSource),
        ] {
            let svg = markup(source, &icon.path());
            assert!(svg.contains("<svg"), "{icon:?} is a picture in {name}");
            assert!(
                source.list("").unwrap().contains(&icon.path()),
                "{icon:?} is listed in {name}"
            );
        }
    }
}

#[test]
fn an_icon_keeps_its_name_in_the_set_that_draws_it_in_two_tones() {
    for icon in [
        Icon::Folder,
        Icon::Settings,
        Icon::Trash,
        Icon::Ask,
        Icon::Clock,
    ] {
        let tones = markup(&IconsTwoTones, &icon.path());
        assert!(
            tones.contains("opacity=\"0.2\""),
            "{icon:?} has a second tone"
        );
    }
}

#[test]
fn the_set_that_was_not_chosen_is_left_alone() {
    for icon in [
        Icon::Folder,
        Icon::Settings,
        Icon::Trash,
        Icon::Bell,
        Icon::Ask,
    ] {
        let lines = markup(&Icons, &icon.path());
        assert!(
            !lines.contains("opacity"),
            "{icon:?}: the lines have one tone"
        );
        assert_ne!(lines, markup(&IconsTwoTones, &icon.path()), "{icon:?}");
    }
    // What the two-tone set does not draw is the lines', byte for byte.
    for icon in [Icon::Minus, Icon::Menu, Icon::Quote, Icon::Stopped] {
        assert_eq!(
            markup(&Icons, &icon.path()),
            markup(&IconsTwoTones, &icon.path()),
            "{icon:?}"
        );
    }
    assert!(markup(&Icons, &Icon::Stopped.path()).contains("fill=\"none\""));
}

#[test]
fn a_chevron_turned_keeps_its_name_and_its_single_tone() {
    let down = markup(&IconsTwoTones, &Icon::Chevron.path());
    assert!(down.contains("rotate(90 12 12)"));
    let up = markup(&IconsTwoTones, &Icon::ChevronUp.path());
    assert!(up.contains("rotate(-90 12 12)"));
    assert!(!down.contains("opacity"));
}
