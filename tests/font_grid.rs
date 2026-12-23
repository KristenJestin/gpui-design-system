//! A pixel grid per face and a mono face in the look (#133): a face that has a grid is drawn at
//! whole multiples of it only, the lines and the controls that hold its text growing when they
//! must; with nothing set, every text is as it was.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{advance, init, init_look, init_typeset};
use gpui_design_system::typography::{BODY, MONO, UI};
use gpui_design_system::{
    Badge, Button, CardHead, CheckState, Checkbox, Chip, Dropdown, Field, FilterChip, FilterChips,
    FlatRow, FontRole, Fonts, FooterAction, Icon, LabelledLine, ListRow, Look, PageHeader,
    RemovableChip, Segmented, Select, SelectOption, Tabs, Tag, TreeRow, Type, Typeset, path_line,
};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, FontFeatureTag, FontFeatures, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, SharedString, StyleRefinement, Styled,
    TestAppContext, TestSupportExt, VisualTestContext, Window, div, px, size,
};

type Draw = Box<dyn Fn(&mut Window, &mut Context<Host>) -> AnyElement>;

struct Host {
    draw: Draw,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .relative()
            .ui_text()
            .child((self.draw)(window, cx))
    }
}

fn host(
    cx: &mut TestAppContext,
    draw: impl Fn(&mut Window, &mut Context<Host>) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    let (_, cx) = cx.add_window_view(move |_, _| Host {
        draw: Box::new(draw),
    });
    cx.simulate_resize(size(px(1000.), px(1400.)));
    cx.update(|window, cx| window.render_frame(cx));
    // What unfolds as it is first drawn is whole.
    advance(cx, std::time::Duration::from_millis(600));
    cx
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn height(id: &str, cx: &mut VisualTestContext) -> f32 {
    f32::from(bounds(id, cx).size.height)
}

fn style(mut element: Div) -> StyleRefinement {
    element.style().clone()
}

/// The size a text is drawn at.
fn drawn(element: Div) -> Option<Pixels> {
    style(element).text.font_size.map(|size| {
        // Every size of the kit is in pixels: the window's rem changes none of them.
        size.to_pixels(px(16.))
    })
}

fn family(element: Div) -> Option<SharedString> {
    style(element).text.font_family
}

const ROLES: [FontRole; 4] = [
    FontRole::Ui,
    FontRole::Title,
    FontRole::Control,
    FontRole::Mono,
];

/// Every size the kit gives a text.
const SIZES: [f32; 14] = [
    9.5, 10.5, 11., 11.5, 12., 12.5, 13., 13.5, 14., 15., 22., 24., 4.4, 30.,
];

/// The parts of the kit that hold a text in a height of their own.
fn holders(window: &mut Window, cx: &mut App) -> AnyElement {
    let path = path_line("path", "/srv/data/notes.txt", 12., window, cx).into_any_element();
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.))
        .child(Button::primary("button", "Save"))
        .child(Button::icon("bell", Icon::Bell, "News").badge(Badge::count(3)))
        .child(Segmented::new(
            "segmented",
            "Mode",
            [("ask", "Ask"), ("auto", "Auto")],
            0,
        ))
        .child(Select::new("select", [SelectOption::new("one", "One")], 0))
        .child(Select::new("pill", [SelectOption::new("one", "One")], 0).compact())
        .child(Tabs::new("tabs", "Views", 0).counted("all", "All", "12"))
        .child(FilterChips::new(
            "show",
            "Show",
            [FilterChip::new("all", "All", 3)],
            0,
        ))
        .child(Dropdown::new("dropdown", "Large"))
        .child(RemovableChip::new("removable", "cache").at_rest())
        .child(Chip::new("chip", Icon::File, "atlas"))
        .child(Tag::new("tag", "draft"))
        .child(Checkbox::new("check", CheckState::Empty, "Keep").labelled())
        .child(Field::new("name", "Name", div().h(px(34.))).hint("A short name"))
        .child(CardHead::new("head", Icon::File, "atlas").meta("from main"))
        .child(LabelledLine::new("line", Icon::File, "Size", "12 MB").child("12 MB"))
        .child(FlatRow::new("flat", "A row"))
        .child(FooterAction::new("footer", "Add a row"))
        .child(TreeRow::new("tree", "A place"))
        .child(
            TreeRow::new("tree-two", "A place")
                .second(div().id("below").child("below").test_support()),
        )
        .child(ListRow::new("list", "A row").tag("draft"))
        .child(path)
        .child(PageHeader::new("page", "Notes").path("/srv/data"))
        .into_any_element()
}

/// Those parts and the height of each in the kit's own design, as `main` drew them.
const HEIGHTS: [(&str, f32); 14] = [
    ("button", 30.),
    ("segmented", 26.),
    ("select", 34.),
    ("pill", 24.),
    ("tabs", 34.),
    ("show-all", 22.),
    ("dropdown", 28.),
    ("removable", 30.),
    ("name-label", 18.),
    ("name-hint", 17.),
    ("head", 46.),
    ("tree", 28.),
    ("tree-two", 40.),
    ("page-title", 30.),
];

// ── 1. With no look set, every text size and font is the same as before ────────────────────────

#[gpui_kit::test]
fn with_no_look_set_every_text_size_and_font_is_the_same_as_before(cx: &mut TestAppContext) {
    init(cx);
    for text in SIZES {
        for role in ROLES {
            assert_eq!(
                style(div().text_in(role, text)),
                style(div().text_size(px(text))),
                "{role:?} at {text}: its size, and nothing else"
            );
            assert_eq!(
                style(div().text_lines(role, text, 19.5)),
                style(div().text_size(px(text)).line_height(px(19.5))),
                "{role:?} at {text}: its size and its line"
            );
        }
        let tabular = FontFeatures::new([(FontFeatureTag::expect_valid(*b"tnum"), 1)]);
        assert_eq!(
            style(div().mono(text)),
            style(
                div()
                    .font_family(MONO)
                    .font_features(tabular)
                    .text_size(px(text))
                    .line_height(px((text * 1.4).round()))
            ),
            "mono at {text}"
        );
    }
    assert_eq!(family(div().ui_text()), Some(UI.into()));
    assert_eq!(drawn(div().ui_text()), Some(px(BODY)));
    assert_eq!(
        style(div().ui_text()).text.line_height,
        style(div().line_height(px(BODY * 1.5))).text.line_height
    );
    assert_eq!(family(div().title_text()), None, "the face around it");
    assert_eq!(family(div().control_face()), None, "the face around it");
}

#[gpui_kit::test]
fn with_no_look_set_what_holds_a_text_keeps_its_height(cx: &mut TestAppContext) {
    init(cx);
    let cx = host(cx, |window, cx| holders(window, cx));
    for (id, expected) in HEIGHTS {
        assert_eq!(height(id, cx), expected, "{id}");
    }
}

// ── 2. A ui font with a 16 px grid: 13.5 px text is drawn at 16 px ─────────────────────────────

#[gpui_kit::test]
fn a_ui_font_with_a_16_px_grid_draws_13_5_px_text_at_16_px(cx: &mut TestAppContext) {
    init_typeset(
        Look::default(),
        Typeset::new().grid(FontRole::Ui, px(16.)),
        cx,
    );
    assert_eq!(drawn(div().ui_text()), Some(px(16.)));
    assert_eq!(drawn(div().text_in(FontRole::Ui, 13.5)), Some(px(16.)));
    // The titles and the controls with no face of their own are drawn in the interface's: they
    // are on its grid.
    assert_eq!(drawn(div().text_in(FontRole::Title, 22.)), Some(px(16.)));
    assert_eq!(drawn(div().text_in(FontRole::Control, 13.)), Some(px(16.)));
    assert_eq!(drawn(div().control_text()), Some(px(16.)));
}

// ── 3. A control font with a 10 px grid ────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_control_font_with_a_10_px_grid_never_draws_13_px_text_below_10_px_and_lands_on_a_multiple(
    cx: &mut TestAppContext,
) {
    let look = Look {
        fonts: Fonts {
            control: Some("Pixel Caps".into()),
            ..Fonts::default()
        },
        ..Look::default()
    };
    init_typeset(look, Typeset::new().grid(FontRole::Control, px(10.)), cx);
    assert_eq!(drawn(div().text_in(FontRole::Control, 13.)), Some(px(10.)));
    for text in SIZES {
        let at = f32::from(drawn(div().text_in(FontRole::Control, text)).unwrap());
        assert!(at >= 10. && at % 10. == 0., "{text} is drawn at {at}");
    }
    assert_eq!(drawn(div().control_text()), Some(px(10.)));
}

#[gpui_kit::test]
fn a_size_half_way_between_two_multiples_takes_the_larger(cx: &mut TestAppContext) {
    init_typeset(
        Look::default(),
        Typeset::new().grid(FontRole::Ui, px(10.)),
        cx,
    );
    assert_eq!(drawn(div().text_in(FontRole::Ui, 15.)), Some(px(20.)));
    assert_eq!(drawn(div().text_in(FontRole::Ui, 14.9)), Some(px(10.)));
}

// ── 4. A size smaller than one grid step is drawn at one step ──────────────────────────────────

#[gpui_kit::test]
fn a_size_smaller_than_one_grid_step_is_drawn_at_one_step(cx: &mut TestAppContext) {
    let mut typeset = Typeset::new();
    for role in ROLES {
        typeset = typeset.grid(role, px(32.));
    }
    init_typeset(Look::default(), typeset, cx);
    for role in ROLES {
        assert_eq!(drawn(div().text_in(role, 4.4)), Some(px(32.)), "{role:?}");
    }
    assert_eq!(drawn(div().mono(9.5)), Some(px(32.)));
}

// ── 5. A font without a grid keeps its sizes while another font has one ────────────────────────

#[gpui_kit::test]
fn a_font_without_a_grid_keeps_its_sizes_while_another_font_has_one(cx: &mut TestAppContext) {
    let look = Look {
        fonts: Fonts {
            title: Some("Plain Display".into()),
            ..Fonts::default()
        },
        ..Look::default()
    };
    init_typeset(look, Typeset::new().grid(FontRole::Ui, px(16.)), cx);
    assert_eq!(drawn(div().text_in(FontRole::Ui, 13.)), Some(px(16.)));
    assert_eq!(
        style(div().text_lines(FontRole::Title, 22., 30.)),
        style(div().text_size(px(22.)).line_height(px(30.))),
        "the title face has no grid"
    );
    assert_eq!(drawn(div().mono(11.)), Some(px(11.)), "nor has the mono");
}

// ── 6. A mono font set in the look is used wherever the kit draws monospace text ───────────────

#[gpui_kit::test]
fn a_mono_font_set_in_the_look_is_used_and_unset_it_is_the_current_one(cx: &mut TestAppContext) {
    init(cx);
    assert_eq!(family(div().mono(12.)), Some("Geist Mono".into()));
    init_typeset(Look::default(), Typeset::new().mono("Pixel Mono"), cx);
    assert_eq!(family(div().mono(12.)), Some("Pixel Mono".into()));
    assert_eq!(drawn(div().mono(12.)), Some(px(12.)), "a face, not a size");
    init_typeset(
        Look::default(),
        Typeset::new()
            .mono("Pixel Mono")
            .grid(FontRole::Mono, px(16.)),
        cx,
    );
    assert_eq!(drawn(div().mono(11.)), Some(px(16.)));
    // `init_with` gives a look alone: the settings of the type are the kit's again.
    init_look(Look::default(), cx);
    assert_eq!(family(div().mono(12.)), Some("Geist Mono".into()));
    assert_eq!(drawn(div().mono(11.)), Some(px(11.)));
}

// ── 7. A component that sets a size or the mono font without the look is refused ───────────────

/// The calls that give a text its size, its line or its face: a component makes them through
/// `Type` (`text_in`, `text_lines`, `mono`…), which reads the look.
const TEXT_CALLS: [&str; 12] = [
    ".text_size(",
    ".line_height(px(",
    ".line_height(relative(",
    ".text_xs()",
    ".text_sm()",
    ".text_base()",
    ".text_lg()",
    ".text_xl()",
    ".text_2xl()",
    ".text_3xl()",
    ".font_family(",
    ".font(",
];

/// The lines of `source` that set a text themselves.
fn own_texts(source: &str) -> Vec<(usize, String)> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.trim_start();
            let names_the_mono_face = code
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == "MONO");
            !code.starts_with("//")
                && (names_the_mono_face
                    || code.contains("\"Geist")
                    || TEXT_CALLS.iter().any(|call| code.contains(call)))
        })
        .map(|(at, line)| (at + 1, line.trim().to_owned()))
        .collect()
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

#[test]
fn a_component_that_sets_a_text_size_or_the_mono_font_without_the_look_is_refused() {
    let found = own_texts(
        "d.text_size(px(13.))\n// .text_size(px(13.))\nd.text_in(FontRole::Ui, 13.)\nwidth(font(MONO))\nwidth(mono_font())\nd.mono(12.).line_height(px(16.))\nlet h = window.line_height();\nd.text_sm()\n",
    );
    let lines: Vec<usize> = found.iter().map(|(at, _)| *at).collect();
    assert_eq!(lines, [1, 4, 6, 8], "{found:?}");

    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 20, "the sources were found: {}", files.len());
    let mut offenders = Vec::new();
    for file in files {
        // The faces and their sizes are applied there, from the look.
        if file.ends_with("typography.rs") {
            continue;
        }
        for (at, line) in own_texts(&fs::read_to_string(&file).unwrap()) {
            offenders.push(format!("{}:{at}: {line}", file.display()));
        }
    }
    assert!(
        offenders.is_empty(),
        "a text set without the look:\n{}",
        offenders.join("\n")
    );
}

// ── 8. Code written for the current public API still compiles ──────────────────────────────────

/// Every field of the look given by hand, and every way to start the kit, as an application of
/// the previous release writes them: this compiling is the check.
#[allow(dead_code)]
fn an_application_s_own_look(cx: &mut App) {
    let Fonts { ui, title, control } = Fonts {
        ui: "Sans".into(),
        title: None,
        control: Some(MONO.into()),
    };
    let look = Look {
        fonts: Fonts { ui, title, control },
        corners: Default::default(),
        border: px(1.),
        shadow: None,
        grid: Some(px(4.)),
        sizes: Default::default(),
    };
    let start: fn(gpui_design_system::Identity, Look, &mut App) = gpui_design_system::init_with;
    start(gpui_design_system::Identity::new("Notes"), look, cx);
    gpui_design_system::init_with(
        gpui_design_system::Identity::new("Notes"),
        Default::default(),
        cx,
    );
    let _ = div().ui_text().ui_face().title_text().control_face();
    let _ = div().control_text().mono(12.).medium().semibold();
}

#[test]
fn code_written_for_the_current_public_api_still_compiles() {
    let _ = an_application_s_own_look;
}

// ── The lines and the controls that hold the text fit the snapped size ─────────────────────────

/// `inner` is inside `outer`, from top to bottom.
fn fits(inner: &str, outer: &str, cx: &mut VisualTestContext) {
    let (text, holder) = (bounds(inner, cx), bounds(outer, cx));
    assert!(
        text.top() >= holder.top() && text.bottom() <= holder.bottom(),
        "{inner} {text:?} in {outer} {holder:?}"
    );
}

#[gpui_kit::test]
fn a_line_is_never_lower_than_the_text_on_it(cx: &mut TestAppContext) {
    for step in [8., 10., 16., 24., 32.] {
        let mut typeset = Typeset::new();
        for role in ROLES {
            typeset = typeset.grid(role, px(step));
        }
        init_typeset(Look::default(), typeset, cx);
        let line = |element: Div| {
            let text = style(element).text;
            let at = text.font_size.unwrap().to_pixels(px(16.));
            let line = text.line_height.unwrap();
            (f32::from(at), f32::from(line.to_pixels(at.into(), px(16.))))
        };
        for (text, given) in [(9.5, 14.), (11.5, 16.), (12., 17.), (13., 20.), (22., 30.)] {
            for role in ROLES {
                let (at, line) = line(div().text_lines(role, text, given));
                assert!(
                    line >= at * 1.2,
                    "{role:?} {text} on {step}: {at} in {line}"
                );
            }
        }
        let (at, line) = line(div().mono(11.));
        assert!(line >= at * 1.2, "mono on {step}: {at} in {line}");
    }
}

#[gpui_kit::test]
fn a_16_px_text_grid_and_a_10_px_control_grid_leave_the_controls_their_height(
    cx: &mut TestAppContext,
) {
    let look = Look {
        fonts: Fonts {
            ui: "Pixel Text".into(),
            title: Some("Pixel Caps".into()),
            control: Some("Pixel Caps".into()),
        },
        ..Look::default()
    };
    let typeset = Typeset::new()
        .mono("Pixel Text")
        .grid(FontRole::Ui, px(16.))
        .grid(FontRole::Title, px(10.))
        .grid(FontRole::Control, px(10.))
        .grid(FontRole::Mono, px(16.));
    init_typeset(look, typeset, cx);
    let cx = host(cx, |window, cx| holders(window, cx));
    // What grows with the 16 px text, and by how much; the rest keeps its height.
    for (id, before) in HEIGHTS {
        let expected = match id {
            "name-label" => 22.,
            "name-hint" => 21.,
            "tree-two" => 46.,
            _ => before,
        };
        assert_eq!(height(id, cx), expected, "{id}");
    }
    fits("button-label", "button", cx);
    fits("below", "tree-two", cx);
}

#[gpui_kit::test]
fn a_control_grows_when_its_snapped_text_does_not_fit(cx: &mut TestAppContext) {
    let mut typeset = Typeset::new();
    for role in ROLES {
        typeset = typeset.grid(role, px(32.));
    }
    init_typeset(Look::default(), typeset, cx);
    let cx = host(cx, |window, cx| holders(window, cx));
    for (id, before) in HEIGHTS {
        let now = height(id, cx);
        // A 32 px text on a line of a quarter more.
        assert!(now >= 40. && now >= before, "{id} is {now} px high");
    }
    fits("button-label", "button", cx);
    fits("below", "tree-two", cx);
}

#[gpui_kit::test]
fn a_control_that_grows_stays_on_the_look_s_own_grid(cx: &mut TestAppContext) {
    let look = Look {
        grid: Some(px(8.)),
        ..Look::default()
    };
    init_typeset(look, Typeset::new().grid(FontRole::Ui, px(32.)), cx);
    let cx = host(cx, |window, cx| holders(window, cx));
    for id in ["button", "segmented", "select", "pill", "show-all"] {
        let now = height(id, cx);
        assert!(now >= 42. && now % 8. == 0., "{id} is {now} px high");
    }
}

// ── The README documents the settings ──────────────────────────────────────────────────────────

#[test]
fn the_readme_documents_the_grids_and_the_mono_font() {
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .expect("the README");
    let section = readme
        .split("\n## ")
        .find(|part| part.starts_with("The look"))
        .expect("a section on the look");
    for word in [
        "init_with_typeset",
        "Typeset::new()",
        ".mono(",
        ".grid(FontRole::Ui",
        "half way",
        "text_in",
    ] {
        assert!(section.contains(word), "the section says {word}");
    }
}
