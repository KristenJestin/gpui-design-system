//! An application's own look, whole (#243): colours, radii, texts, steps, shadows, curves, heights
//! and focus ring, given by name. What is not given is drawn as before.

mod common;
#[path = "../examples/own_look/mod.rs"]
mod own_look;

use std::fs;
use std::path::{Path, PathBuf};

use common::init;
use gpui_design_system::color::{TEXT_CONTRAST, contrast};
use gpui_design_system::theme::Shade;
use gpui_design_system::{
    Afloat, Button, Field, FontRole, Identity, ListCard, ListRow, MenuItem, PageHeader, Palette,
    Round, SearchField, Select, SelectOption, Syntax, TextStep, Theme, Tokens, TreeRow, Type,
    Typeset, palette, space, tokens,
};
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, Hsla, IntoElement, ParentElement,
    Pixels, Render, Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};

const SHADES: [Shade; 2] = [Shade::Dark, Shade::Light];

/// Every size the kit gives a text, by its face.
const TEXTS: [(FontRole, &[f32]); 4] = [
    (
        FontRole::Ui,
        &[11., 11.5, 12., 12.5, 13., 13.5, 14., 15., 18., 26.],
    ),
    (FontRole::Title, &[13., 13.5, 15., 22.]),
    (FontRole::Control, &[11.5, 12., 12.5, 13., 13.5]),
    (FontRole::Mono, &[9.5, 10.5, 11., 11.5, 12., 13.]),
];

const STEPS: [TextStep; 8] = [
    TextStep::Title,
    TextStep::Large,
    TextStep::Heading,
    TextStep::Reading,
    TextStep::Interface,
    TextStep::Detail,
    TextStep::Code,
    TextStep::Small,
];

fn init_own(cx: &mut TestAppContext) {
    let identity = Identity::new("Kit").themes([Theme::new("own", "Own", own_look::palette)]);
    cx.update(|cx| {
        gpui_design_system::init_with_tokens(
            identity,
            own_look::look(),
            Typeset::default(),
            own_look::tokens(),
            cx,
        )
    });
    cx.run_until_parked();
}

struct Page {
    search: Entity<InputState>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let options = || [SelectOption::new("one", "One")];
        let parts: Vec<AnyElement> = vec![
            PageHeader::new("header", "Letters").into_any_element(),
            Button::primary("button", "Save").into_any_element(),
            Select::new("select", options(), 0).into_any_element(),
            SearchField::new("search", &self.search, "Search").into_any_element(),
            ListRow::new("row", "A letter").into_any_element(),
            TreeRow::new("tree", "A place").into_any_element(),
            MenuItem::new("entry", "Copy").into_any_element(),
            ListCard::new("card")
                .row(ListRow::new("setting", "A setting"))
                .into_any_element(),
            Field::new("name", "Name", div().h(px(36.))).into_any_element(),
        ];
        div()
            .size_full()
            .ui_text()
            .flex()
            .flex_col()
            .children(parts)
    }
}

fn page(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (_, cx) = cx.add_window_view(|window, cx| Page {
        search: cx.new(|cx| InputState::new(window, cx)),
    });
    cx.simulate_resize(size(px(900.), px(900.)));
    cx.update(|window, cx| window.render_frame(cx));
    cx
}

fn height(id: &'static str, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.find(id).bounds().size.height)
}

/// The size, the line and the weight a text of `size` px is drawn with.
fn drawn(role: FontRole, size: f32) -> (Option<Pixels>, Option<FontWeight>) {
    let mut element = div().text_in(role, size);
    let text = &element.style().text;
    (
        text.font_size.map(|size| size.to_pixels(px(16.))),
        text.font_weight,
    )
}

// ── 1. The gallery with the default look is the same before and after, light, dark and with a
//       followed theme (its pictures are compared byte for byte in the pull request) ──────────────

#[gpui_kit::test]
fn the_default_look_is_the_same_before_and_after(cx: &mut TestAppContext) {
    init(cx);
    assert_eq!(*tokens(), Tokens::default(), "nothing is given");
    for (role, sizes) in TEXTS {
        for &size in sizes {
            assert_eq!(drawn(role, size), (Some(px(size)), None), "{role:?} {size}");
        }
    }
    for step in [
        space::XS,
        space::SM,
        space::MD,
        space::LG,
        space::XL,
        space::XXL,
        space::XXXL,
    ] {
        assert_eq!(space::step(step), step);
    }
    let mut label = div().medium();
    assert_eq!(label.style().text.font_weight, Some(FontWeight::MEDIUM));
    for shade in SHADES {
        let p = Palette::own(shade);
        assert_eq!((p.acc_ink(), p.wait_ink()), (p.acc, p.wait));
        assert_eq!((p.faint_over(1.), p.ring_ink()), (p.faint, p.text));
        assert_eq!(Syntax::of(&p).comment, p.faint);
    }
    let cx = page(cx);
    for (id, before) in [
        ("button", 30.),
        ("select", 34.),
        ("search", 34.),
        ("tree", 28.),
        ("setting", 52.),
    ] {
        assert_eq!(height(id, cx), px(before), "{id}");
    }
}

#[cfg(feature = "omarchy")]
#[test]
fn the_look_of_a_followed_theme_is_the_same_before_and_after() {
    let theme = "background = \"#1a1b26\"\nforeground = \"#a9b1d6\"\naccent = \"#7aa2f7\"\n";
    let p = gpui_design_system::omarchy::palette_from_toml(theme).unwrap();
    assert_eq!((p.acc_ink(), p.wait_ink()), (p.acc, p.wait));
    assert_eq!((p.faint_over(1.), p.ring_ink()), (p.faint, p.text));
    // Half way to another, the roles that neither gives still are those they fall back to.
    let half = p.mix(&Palette::base(), 0.5);
    assert_eq!((half.acc_ink(), half.ring_ink()), (half.acc, half.text));
}

// ── 2. An application's own look reaches every component of the gallery ────────────────────────

#[gpui_kit::test]
fn an_application_s_own_look_sets_every_text_on_its_scale(cx: &mut TestAppContext) {
    init_own(cx);
    let given = tokens();
    let scale: Vec<f32> = STEPS.map(|step| given.text_style(step).size).to_vec();
    for (role, sizes) in TEXTS {
        for &size in sizes {
            let (Some(at), _) = drawn(role, size) else {
                panic!("{role:?} {size} has a size");
            };
            assert!(scale.contains(&f32::from(at)), "{role:?} {size}: {at:?}");
        }
    }
    assert_eq!(drawn(FontRole::Ui, 13.), (Some(px(15.)), None));
    assert_eq!(
        drawn(FontRole::Title, 22.),
        (Some(px(26.)), Some(FontWeight(700.)))
    );
    let mut label = div().medium();
    assert_eq!(label.style().text.font_weight, Some(FontWeight(600.)));
    let mut code = div().text_step(TextStep::Code);
    assert_eq!(code.style().text.line_height, Some(px(22.).into()));
}

#[gpui_kit::test]
fn an_application_s_own_look_gives_the_heights_the_steps_and_the_ring(cx: &mut TestAppContext) {
    init_own(cx);
    assert_eq!(space::step(space::SM), px(10.), "half way, the larger");
    assert_eq!(space::step(space::XL), px(24.));
    assert_eq!(tokens().radius(Round::Dialog), px(24.));
    let p = cx.update(|cx| palette(cx));
    let menu = tokens().soft_shadow(Afloat::Menu, &p).unwrap();
    assert_eq!((menu.color, menu.blur_radius), (p.shadow, px(48.)));
    // Its ring by night; by day it would not stand out, and is the text.
    let day = own_look::palette(Shade::Light);
    assert_eq!(Some(p.ring_ink()), p.focus);
    assert_eq!(day.ring_ink(), day.text);
    let cx = page(cx);
    for (id, expected) in [
        ("button", 36.),
        ("select", 38.),
        ("search", 40.),
        ("tree", 38.),
        ("setting", 60.),
    ] {
        assert_eq!(height(id, cx), px(expected), "{id}");
    }
    for (id, least) in [("header", 72.), ("row", 38.), ("entry", 38.)] {
        assert!(height(id, cx) >= px(least), "{id}: {:?}", height(id, cx));
    }
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// What a component would draw or move by itself, which an application's own look would not reach.
/// A radius with no name does not compile (`Radius` in `src/look.rs`).
const BY_ITSELF: [&str; 5] = [
    "BoxShadow {",
    ".font_weight(FontWeight::MEDIUM)",
    ".font_weight(FontWeight::SEMIBOLD)",
    "ease_out_cubic(",
    "Radius::Px(radius::",
];

#[test]
fn an_application_s_own_look_reaches_every_component() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 20, "the sources were found: {}", files.len());
    let own = ["look.rs", "tokens.rs", "typography.rs", "motion.rs"];
    let mut offenders = Vec::new();
    for file in files {
        if own.iter().any(|name| file.ends_with(name)) {
            continue;
        }
        let source = fs::read_to_string(&file).unwrap();
        let drawn = source.split("#[cfg(test)]\nmod ").next().unwrap();
        for (at, line) in drawn.lines().enumerate() {
            if BY_ITSELF.iter().any(|call| line.contains(call)) {
                offenders.push(format!("{}:{}: {}", file.display(), at + 1, line.trim()));
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}

// ── 3. Every ink reads at 4.5:1 on each surface it is drawn on ─────────────────────────────────

#[test]
fn every_ink_of_an_application_s_own_look_reads_on_each_surface_it_is_drawn_on() {
    for shade in SHADES {
        let p = own_look::palette(shade);
        let reads = |what: &str, ink: Hsla, on: Hsla| {
            let ratio = contrast(ink, on);
            assert!(ratio >= TEXT_CONTRAST, "{shade:?}: {what}: {ratio:.2}");
        };
        let code = Syntax::of(&p);
        let inks = [
            ("text", p.text),
            ("mute", p.mute),
            ("acc", p.acc_ink()),
            ("wait", p.wait_ink()),
            ("run", p.run),
            ("ok", p.ok),
            ("fail", p.fail),
            ("pend", p.pend),
            ("away", p.away),
        ];
        let surfaces = [
            ("body", p.body),
            ("rail", p.rail),
            ("side", p.side),
            ("bg", p.bg),
            ("card", p.card),
            ("shell", p.shell),
            ("field", p.field),
            ("hover", p.hover),
            ("wait_bg", p.wait_bg),
        ];
        let over = [("card2", p.card2), ("sel", p.sel)];
        for (ink_name, ink) in inks {
            for (name, surface) in surfaces.iter().chain(&over) {
                reads(&format!("{ink_name} on {name}"), ink, *surface);
            }
        }
        for (name, surface) in surfaces {
            reads(&format!("faint on {name}"), p.faint, surface);
        }
        for (name, surface) in over {
            reads(&format!("faint over {name}"), p.faint_over(1.), surface);
        }
        for (what, ink, on) in [
            ("on_acc", p.on_acc, p.acc),
            ("on_wait", p.on_wait, p.wait),
            ("on_fail", p.on_fail, p.fail),
            ("wait", p.wait_ink(), p.wait_bg),
            ("run", p.run, p.run_bg),
            ("ok", p.ok, p.ok_bg),
            ("fail", p.fail, p.fail_bg),
            ("pend", p.pend, p.pend_bg),
            ("away", p.away, p.away_bg),
            ("added", p.ok, p.add),
            ("deleted", p.fail, p.del),
            ("a comment", code.comment, p.card2),
            ("a keyword", code.keyword, p.card2),
        ] {
            reads(what, ink, on);
        }
        assert!(contrast(p.ring_ink(), p.bg) >= 3. && contrast(p.ring_ink(), p.card) >= 3.);
    }
}

// ── The README documents it ────────────────────────────────────────────────────────────────────

#[test]
fn the_readme_documents_what_is_given_by_name() {
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .expect("the README");
    for word in [
        "init_with_tokens",
        "Radii {",
        "TextStep::",
        ".steps(",
        "Afloat::",
        "Durations",
        "Curve::Bezier",
        "Heights {",
        "Paints {",
        "Dialogs {",
        "acc_ink",
    ] {
        assert!(readme.contains(word), "the README says {word}");
    }
}
