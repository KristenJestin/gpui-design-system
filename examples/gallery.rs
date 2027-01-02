//! Every component and every state of `gpui-design-system` on one page, still: nothing needs a
//! pointer to be seen, so the page can be captured in a headless compositor.
//!
//! ```text
//! cargo run -p gpui-design-system --example gallery [-- --os-release <path>] [--drawer] [--pixel] [--own] [--menu] [--popover] [--dialog] [--light]
//! ```
//!
//! The theme is chosen as an application's is: the desktop's when the kit has a source for this
//! desktop and its theme can be used (`--os-release` points at another file than
//! `/etc/os-release`), the kit's own look otherwise. `--drawer` shows the right drawer open.
//! `--pixel` draws the kit in a pixel look: notched corners, a 2 px border, a hard shadow, a
//! 4 px grid, the controls' words and the titles in the mono face, every text on a pixel grid. `--menu` puts the caret in the chip picker's
//! field, which opens its menu. `--popover` opens the popover under its button.
//! `--own` draws the kit in an application's own look: its colours, radii, texts, steps, shadows and
//! curves, and what its controls take (`own_look`). `--dialog` opens a dialog closed by a cross.
//! `--light` draws the light palette.

mod own_look;
mod short_list;
mod shot;

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_design_system::look::Role;
use gpui_design_system::markdown_field::MarkdownField;
use gpui_design_system::{
    Align, AskedName, Badge, Button, Card, Carry, CarryPlace, ChipOption, ChipPicker, ColourChange,
    ColourPicker, ColourRow, Corners, Curtain, CutText, Day, Disclosure, DotKind, Drawer,
    EmptyState, Field, Fold, FontRole, Fonts, GroupHeading, Icon, Icons, Identity, KeyList,
    ListAnchor, ListKeys, ListRow, Look, MachineMark, MachineState, MarkSize, Menu, MenuItem,
    Modal, Month, MonthWords, NumberField, Picture, Piece, PointedList, PointedRow, Pointing,
    Popover, Progress, ProgressRing, PulsingLabel, QrCode, RemovableChip, Rename, ScrollArea,
    ScrollStrip, SearchField, Segmented, Select, SelectOpener, SelectOption, SetHere, Shadow, Side,
    Sizes, Slider, Split, SplitButton, SplitPane, StripHandle, Swatch, Swatches, Switch, Tabs, Tag,
    Theme, Token, TokenField, TokenLook, TokenText, Tokens, TreeNode, TreeRow, TreeTile, Type,
    Typeset, carrying, enter, follow_theme, fuzzy, icon, meta, palette, presence, section_label,
    selectable, text_input, tree_children, typography,
};
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _,
    FontWeight, Hsla, Image, ImageFormat, InteractiveElement, IntoElement, Modifiers,
    ParentElement, Pixels, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled, TaskExt as _, Window, WindowBounds, WindowOptions, div, hsla, img, px, size,
};

fn main() {
    let mut os_release = None;
    let mut drawer = false;
    let mut menu = false;
    let mut popover = false;
    let mut dialog = false;
    let mut light = false;
    let mut look = Look::default();
    let mut typeset = Typeset::default();
    let mut tokens = Tokens::default();
    let mut own = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--os-release" => os_release = Some(PathBuf::from(args.next().expect("a path"))),
            "--drawer" => drawer = true,
            "--menu" => menu = true,
            "--popover" => popover = true,
            "--dialog" => dialog = true,
            "--light" => light = true,
            "--pixel" => (look, typeset) = pixel(),
            "--own" => (look, tokens, own) = (own_look::look(), own_look::tokens(), true),
            other => panic!("unknown argument {other}"),
        }
    }
    gpui_kit::application().with_assets(Icons).run(move |cx| {
        let mut identity = identity(os_release);
        if own {
            identity = identity.themes([Theme::new("own", "Own", own_look::palette)]);
        }
        gpui_design_system::init_with_tokens(identity, look, typeset, tokens, cx);
        if light {
            gpui_design_system::appearance::appear(
                gpui_design_system::Appearance {
                    source: gpui_design_system::Source::Theme("own".into()),
                    shade: gpui_design_system::theme::Shade::Light,
                },
                cx,
            );
        }
        let bounds = Bounds::centered(None, size(px(1720.), px(980.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Maximized(bounds)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            shot::prepare(window, cx);
            cx.new(|cx| Gallery::new(drawer, menu, popover, dialog, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

/// A look of hard pixels, in the bundled faces: the texts on a 16 px grid, the titles and the
/// controls on a 10 px one.
fn pixel() -> (Look, Typeset) {
    let look = Look {
        fonts: Fonts {
            title: Some(typography::MONO.into()),
            control: Some(typography::MONO.into()),
            ..Fonts::default()
        },
        corners: Corners::Notch {
            step: px(2.),
            steps: 1,
        },
        border: px(2.),
        shadow: Some(Shadow {
            x: px(4.),
            y: px(4.),
            color: Role::Line2,
        }),
        grid: Some(px(4.)),
        sizes: Sizes::default(),
    };
    let typeset = Typeset::new()
        .grid(FontRole::Ui, px(16.))
        .grid(FontRole::Title, px(10.))
        .grid(FontRole::Control, px(10.))
        .grid(FontRole::Mono, px(16.));
    (look, typeset)
}

/// The kit's own look: the kit is built without a desktop source.
#[cfg(not(feature = "omarchy"))]
fn identity(_os_release: Option<PathBuf>) -> Identity {
    Identity::new("Kit")
}

#[cfg(feature = "omarchy")]
/// The kit's own look, and Omarchy's theme when the os-release says `ID=omarchy`, read from
/// `$XDG_STATE_HOME/omarchy/current/theme/colors.toml`.
fn identity(os_release: Option<PathBuf>) -> Identity {
    use gpui_design_system::omarchy::{Environment, Omarchy};
    let mut env = Environment::from_system();
    if let Some(os_release) = os_release {
        env.os_release = os_release;
    }
    Identity::new("Kit").desktop(Omarchy::new(env))
}

struct Member {
    name: &'static str,
    model: &'static str,
    doing: &'static str,
    mark: Icon,
    state: &'static str,
}

struct Gallery {
    /// Whether the dialog closed by a cross is open.
    dialog: bool,
    short_list: Entity<short_list::ShortList>,
    /// The albums a list adds to, the one chosen, and the row being renamed.
    albums: Vec<SharedString>,
    album: Option<usize>,
    /// The select of the albums, as a stop of the Tab key and for the button that opens it.
    album_focus: FocusHandle,
    album_opener: SelectOpener,
    /// A bar's "More", whose line opens the albums' list under it, and that list's opener.
    names_more: Entity<Popover>,
    names_anchor: ListAnchor,
    album_under: SelectOpener,
    renaming: Option<usize>,
    /// Whether what the albums are is unfolded.
    about: bool,
    /// Whether the name of the view to keep is asked, and the views kept.
    asking: bool,
    kept: Vec<SharedString>,
    members: Vec<Member>,
    thinking: Entity<PulsingLabel>,
    open_fold: Entity<Fold>,
    shut_fold: Entity<Fold>,
    drawer: Entity<Drawer>,
    popover: Entity<Popover>,
    /// The landscapes of the list with pictures, the one kept, and the one shown meanwhile.
    landscapes: Vec<Arc<Image>>,
    landscape: usize,
    landscape_shown: Option<usize>,
    /// The menu of one of them, and whether the picture that comes later has come.
    landscape_menu: Entity<Menu>,
    landscape_late: bool,
    draft: Entity<TokenField>,
    picker_input: Entity<InputState>,
    name_input: Entity<InputState>,
    /// Whether the name is set here, over the one it would inherit.
    here: bool,
    /// Whether the button that is held shows what was before, and its focus.
    before: bool,
    before_focus: FocusHandle,
    /// The split buttons: one whose arrow opens a popover, those whose arrow opens a menu.
    compared: Entity<Popover>,
    splits: Vec<Entity<Menu>>,
    picked: Vec<SharedString>,
    /// The swatch chosen, and the custom colour once one is picked (then the chosen one).
    swatch: usize,
    day: Option<Day>,
    custom: Option<Hsla>,
    /// The colour of the picker on its own.
    tint: Hsla,
    /// The colour of the rows of a panel, the row unfolded, and whether the mixed one has been
    /// given one colour, with what there was before the change that goes on.
    ink: Hsla,
    unfolded: Option<usize>,
    same_ink: bool,
    ink_before: Option<(Hsla, bool)>,
    /// Where the list of the scroll area is scrolled.
    scroll: ScrollHandle,
    strip: StripHandle,
    /// The span chosen, if any, and the delay of the number field.
    span: Option<usize>,
    delay: f64,
    /// The share of the sliders, and whether the mixed one has been given one value.
    share: f64,
    agreed: bool,
    /// The documents open in the tabs, and the one shown.
    documents: Vec<(&'static str, &'static str)>,
    document: usize,
    /// The message chosen in the list the keys move, and where it is scrolled.
    message: usize,
    messages: ScrollHandle,
    /// The width of the list beside a message, as the line between them leaves it.
    split: Pixels,
    /// A text written where it is read.
    note: Entity<MarkdownField>,
    /// Where the line across the two versions of the drawing is, as a share of its width.
    curtain: f32,
    /// The letters of the long list, the newest first, the one chosen and where it is scrolled.
    letters: usize,
    letter: usize,
    letters_at: ScrollHandle,
    letters_keys: ListKeys,
    letters_search: Entity<InputState>,
    /// The photographs by month: as tiles or as rows, those chosen, the one the keys are on, the
    /// one a range starts from and where they are scrolled.
    tiles: bool,
    photos: HashSet<usize>,
    photo: usize,
    photo_from: usize,
    photos_at: ScrollHandle,
    /// The table of contents: the entry the keys are on, those that are folded and where it is
    /// scrolled.
    entry: usize,
    folded: HashSet<usize>,
    contents_at: ScrollHandle,
    /// The recipes as tiles: the recipe or step the keys are on, those whose steps are unfolded and
    /// where they are scrolled.
    recipe: (usize, Option<usize>),
    recipes_open: HashSet<usize>,
    recipes_at: ScrollHandle,
    /// The albums the photographs are carried to, and how many each has.
    carried_to: Vec<(SharedString, usize)>,
}

/// The colour the rows of a panel start from.
const INK: Hsla = Hsla {
    h: 0.6,
    s: 0.6,
    l: 0.5,
    a: 1.0,
};

/// The photographs that are carried: how many.
#[derive(Clone)]
struct Photographs(usize);

/// How many photographs an album holds.
const FULL: usize = 500;

/// The tabs: the first is never closed.
const DOCUMENTS: [(&str, &str); 4] = [
    ("home", "Home"),
    ("letter", "Letter to the landlord"),
    (
        "minutes",
        "Minutes of the meeting held on the first Monday of the month",
    ),
    ("notes", "Notes"),
];

/// What the chip picker offers: a key, a label and the line under it.
const SERVICES: [(&str, &str); 5] = [
    ("database", "postgres -D data/pg"),
    ("cache", "redis-server --port 6380"),
    ("queue", "queued --workers 4"),
    ("mailbox", "mailbox --smtp 127.0.0.1:1025"),
    ("storage", "storage serve data/files"),
];

/// A text with two pictures and a command among its words, as a composer holds one.
fn draft() -> Vec<Piece> {
    let picture = |n: usize, name: &str| {
        Piece::Token(Token::new(
            format!("picture-{n}"),
            TokenLook::new(format!("Image {n}"))
                .glyph(Icon::File)
                .detail(format!("{name} · 1.2 MB")),
        ))
    };
    vec![
        Piece::Token(Token::new(
            "command-review",
            TokenLook::new("/review").glyph(Icon::Slash),
        )),
        Piece::Text(" this one is fine, ".into()),
        picture(1, "header.png"),
        Piece::Text(" but in ".into()),
        picture(2, "footer.png"),
        Piece::Text(" the text overflows.".into()),
    ]
}

struct Steps;

impl Render for Steps {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        div()
            .px(px(14.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .text_color(p.mute)
            .ui_text()
            .text_in(FontRole::Ui, 13.)
            .child("01  The timeout is set once; something overrides it.")
            .child("02  The value is in seconds, read as milliseconds.")
    }
}

struct DrawerContent {
    rows: Vec<(Icon, &'static str, &'static str, &'static str)>,
}

impl Render for DrawerContent {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .child(section_label("Members", cx))
            .children(
                self.rows
                    .iter()
                    .enumerate()
                    .map(|(i, (mark, state, name, model))| {
                        ListRow::new(("drawer-member", i), *name)
                            .leading(icon(*mark).text_color(p.faint))
                            .detail(*model)
                            .trailing(meta(*state, cx))
                            .selected(i == 0)
                    }),
            )
    }
}

/// The kind of dot the popover's button carries.
struct Said(DotKind);

trait Cycle {
    fn next(self) -> Self;
}

impl Cycle for DotKind {
    fn next(self) -> Self {
        match self {
            DotKind::Needs => DotKind::Run,
            DotKind::Run => DotKind::Ok,
            DotKind::Ok => DotKind::Hollow,
            DotKind::Hollow => DotKind::Ink,
            DotKind::Ink => DotKind::Needs,
        }
    }
}

impl Gallery {
    fn new(
        drawer_open: bool,
        menu: bool,
        popover_open: bool,
        dialog: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let member = |name, model, doing, mark, state| Member {
            name,
            model,
            doing,
            mark,
            state,
        };
        let members = vec![
            member(
                "api-tests",
                "Sonnet",
                "app-api · TTL units",
                Icon::Check,
                "completed",
            ),
            member(
                "web-form",
                "Sonnet",
                "asked lead · #3",
                Icon::Clock,
                "waiting",
            ),
            member(
                "docs-pass",
                "Haiku",
                "docs · timeout default",
                Icon::Running,
                "running",
            ),
        ];
        let note = cx.new(|cx| {
            let text = "## The harbor\n\nOpen **every day** from 9.\n\n- The pier\n- The lamp\n";
            MarkdownField::new("g-note", "Note", text, cx)
        });
        let thinking = cx.new(|cx| PulsingLabel::new("Thinking", true, cx));
        let steps = cx.new(|_| Steps);
        let open_fold = cx.new(|_| Fold::new("fold-open", steps.clone(), true));
        let shut_fold = cx.new(|_| Fold::new("fold-shut", steps, false));
        let rows = vec![
            (Icon::Bell, "needs you", "lead", "Opus"),
            (Icon::Clock, "waiting", "web-form", "Sonnet"),
            (Icon::Check, "completed", "docs-pass", "Haiku"),
        ];
        let content = cx.new(|_| DrawerContent { rows });
        let drawer = cx.new(|cx| {
            let mut drawer = Drawer::new("rail-drawer", Side::Right, px(290.), content);
            if drawer_open {
                drawer.open(cx);
            }
            drawer
        });
        // What the popover's button says: its dot follows this, and the panel changes it.
        let said = cx.new(|_| Said(DotKind::Needs));
        let (shown, change) = (said.clone(), said);
        let popover = cx.new(|cx| {
            Popover::new(
                "pop",
                move |open, toggle, _, cx| {
                    let kind = shown.read(cx).0;
                    let on = toggle.clone();
                    Button::icon("pop-trigger", Icon::Bell, "Notifications")
                        .tooltip_hidden(open)
                        .badge(Badge::dot(kind))
                        .track_focus(toggle.focus())
                        .on_click(move |_, window, cx| on.call(window, cx))
                        .into_any_element()
                },
                move |_, cx| {
                    let p = palette(cx);
                    let change = change.clone();
                    div()
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().text_color(p.text).child("Something is ready"))
                        .child(
                            div()
                                .text_color(p.mute)
                                .child("Apply it now, or leave it for later."),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .child(
                                    Button::primary("pop-apply", "Apply now")
                                        .on_click(|_, _, _| {}),
                                )
                                .child(Button::quiet("pop-later", "Next state").on_click(
                                    move |_, _, cx| {
                                        change.update(cx, |said, cx| {
                                            said.0 = said.0.next();
                                            cx.notify();
                                        })
                                    },
                                )),
                        )
                        .into_any_element()
                },
                cx,
            )
            .align(Align::Start)
        });
        if popover_open {
            popover.update(cx, |popover, cx| popover.open(window, cx));
        }
        let draft = cx.new(|cx| {
            let mut field = TokenField::new("draft", window, cx).label("Message");
            field.set_value(draft(), window, cx).expect("a valid draft");
            field
        });
        let picker_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let name_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let letters_search = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        cx.observe(&letters_search, |_, _, cx| cx.notify()).detach();
        if menu {
            let focus = picker_input.focus_handle(cx);
            window.focus(&focus, cx);
        }
        let album_under = SelectOpener::new();
        let opens = album_under.clone();
        let names_more = cx.new(|cx: &mut Context<Popover>| {
            let this = cx.weak_entity();
            Popover::new(
                "g-names-more",
                |open, toggle, _, _| {
                    let on = toggle.clone();
                    Button::icon("g-names-more-button", Icon::More, "More")
                        .tooltip_hidden(open)
                        .expanded(open)
                        .track_focus(toggle.focus())
                        .on_click(move |_, window, cx| on.call(window, cx))
                        .into_any_element()
                },
                move |_, _| {
                    let (this, opens) = (this.clone(), opens.clone());
                    MenuItem::new("g-names-more-album", "Album…")
                        .on_click(move |window, cx| {
                            // Closed first: it gives the keyboard back, which the list then takes.
                            this.update(cx, |more, cx| more.close(window, cx)).ok();
                            opens.open(window, cx);
                        })
                        .into_any_element()
                },
                cx,
            )
        });
        let gallery = cx.entity().downgrade();
        let compared = cx.new(|cx| {
            Popover::new(
                "g-compare",
                move |open, toggle, _, _| {
                    let gallery = gallery.clone();
                    let held = Button::secondary("g-split-before", "Before").on_hold(
                        move |held: &bool, _, cx| {
                            gallery
                                .update(cx, |gallery, cx| {
                                    gallery.before = *held;
                                    cx.notify();
                                })
                                .ok();
                        },
                    );
                    SplitButton::new(held, "Compare with", open, toggle).into_any_element()
                },
                |_, _| {
                    div()
                        .children(
                            [
                                ("g-compare-first", "The first version"),
                                ("g-compare-last", "The last one kept"),
                                ("g-compare-other", "Another one…"),
                            ]
                            .map(|(id, label)| MenuItem::new(id, label).on_click(|_, _| {})),
                        )
                        .into_any_element()
                },
                cx,
            )
            .align(Align::Start)
        });
        // Each a button with an arrow of its own that opens a menu.
        let splits = [
            ("g-split-new", "New item", 0),
            ("g-split-pinned", "Pinned", 1),
            ("g-split-publish", "Publish", 2),
            ("g-split-export", "Export", 3),
            ("g-split-bell", "Notify", 4),
        ]
        .map(|(id, label, kind)| {
            cx.new(|cx| {
                Menu::new(format!("{id}-list"), "Other ways", cx)
                    .split(move |_, _| match kind {
                        0 => Button::primary(id, label).leading(Icon::Plus),
                        1 => Button::secondary(id, label).chosen(true),
                        2 => Button::secondary(id, label).disabled(true),
                        3 => Button::quiet(id, label),
                        _ => Button::icon(id, Icon::Bell, label),
                    })
                    .align(Align::Start)
                    .entry(format!("{id}-first"), "From a model", None, |_, _| {})
                    .entry(format!("{id}-second"), "From a copy", None, |_, _| {})
            })
        });
        Self {
            compared,
            splits: splits.into(),
            albums: vec!["Summer by the sea".into(), "Portraits".into()],
            album: None,
            album_focus: cx.focus_handle(),
            album_opener: SelectOpener::new(),
            names_more,
            names_anchor: ListAnchor::new(Align::End),
            album_under,
            renaming: None,
            about: false,
            asking: false,
            kept: vec!["Morning".into()],
            members,
            picker_input,
            name_input,
            here: true,
            before: false,
            before_focus: cx.focus_handle().tab_stop(true),
            picked: vec!["database".into(), "cache".into()],
            swatch: 0,
            day: Day::new(2027, 1, 11),
            custom: None,
            tint: hsla(0.55, 0.6, 0.45, 1.0),
            ink: INK,
            unfolded: None,
            same_ink: false,
            ink_before: None,
            scroll: ScrollHandle::new(),
            strip: StripHandle::default(),
            span: None,
            delay: 200.,
            share: 0.5,
            agreed: false,
            documents: DOCUMENTS.to_vec(),
            document: 1,
            message: 1,
            messages: ScrollHandle::new(),
            split: px(150.),
            note,
            curtain: 0.5,
            letters: 20_000,
            letter: 2,
            letters_at: ScrollHandle::new(),
            letters_keys: ListKeys::new(),
            letters_search,
            tiles: true,
            photos: HashSet::from([1]),
            photo: 1,
            photo_from: 1,
            photos_at: ScrollHandle::new(),
            entry: 0,
            folded: (0..PARTS).map(|part| part * PART).skip(1).collect(),
            contents_at: ScrollHandle::new(),
            recipe: (1, None),
            recipes_open: HashSet::from([1, 2]),
            recipes_at: ScrollHandle::new(),
            short_list: cx.new(|cx| short_list::ShortList::new("g-short", cx)),
            carried_to: vec![
                ("Beach".into(), 12),
                ("Mountains".into(), 48),
                ("Full album".into(), FULL),
            ],
            thinking,
            open_fold,
            shut_fold,
            drawer,
            popover,
            landscapes: (0..LANDSCAPES.len()).map(landscape).collect(),
            landscape: 9,
            landscape_shown: None,
            landscape_menu: cx.new(|cx| {
                Menu::new("g-landscape-menu", "More", cx).entry(
                    "g-landscape-rename",
                    "Rename",
                    Some(Icon::Edit),
                    |_, _| {},
                )
            }),
            landscape_late: false,
            draft,
            dialog,
        }
    }
}

/// The names of the landscapes, each drawn from its place in the list.
const LANDSCAPES: [&str; 12] = [
    "Dawn", "Morning", "Noon", "Heat", "Haze", "Harvest", "Dusk", "Ember", "Night", "Frost",
    "Snow", "Thaw",
];

/// A sun over two hills, in the hues of its hour.
fn landscape(n: usize) -> Arc<Image> {
    let (hue, x, y) = (n * 30, 8 + n * 3, 20 - n);
    let drawing = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="72" viewBox="0 0 48 36">
<rect width="48" height="36" fill="hsl({hue}, 55%, 72%)"/>
<circle cx="{x}" cy="{y}" r="5" fill="hsl({hue}, 80%, 90%)"/>
<path d="M0 26 Q12 14 26 25 T48 22 V36 H0 Z" fill="hsl({hue}, 40%, 48%)"/>
<path d="M0 31 Q18 22 48 32 V36 H0 Z" fill="hsl({hue}, 45%, 32%)"/>
</svg>"#
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, drawing.into_bytes()))
}

/// How many recipes there are, and how many steps one has.
const RECIPES: usize = 60;

fn steps(recipe: usize) -> usize {
    3 + recipe % 5
}

/// How many photographs each month has.
fn months() -> impl Iterator<Item = usize> {
    (0..200).map(|month| 60 + month * 7 % 80)
}

/// The parts of the table of contents, and how many entries each is: itself, then its chapters, each
/// followed by its pages.
const PARTS: usize = 40;
const PART: usize = 1 + 25 * CHAPTER;
const CHAPTER: usize = 1 + 9;

/// How deep an entry of the table of contents is: a part, a chapter, a page, which holds nothing.
fn depth(id: usize) -> usize {
    match id % PART {
        0 => 1,
        inside if inside % CHAPTER == 1 => 2,
        _ => 3,
    }
}

/// What it is called.
fn entry(id: usize) -> String {
    let (part, inside) = (id / PART + 1, id % PART);
    match depth(id) {
        1 => format!("Part {part}"),
        2 => format!("Chapter {part}.{}", inside / CHAPTER + 1),
        _ => format!("Page {}, on what was seen there", (inside - 1) % CHAPTER),
    }
}

impl Gallery {
    /// A dialog closed by a cross, which has no Cancel.
    fn crossed(&self, cx: &mut Context<Self>) -> Modal {
        let p = palette(cx);
        let waits = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_in(FontRole::Ui, 13.)
            .text_color(p.away)
            .child(icon(Icon::Someone).size(px(16.)).text_color(p.away))
            .child("Waiting for the printer's answer");
        let papers = ["Matt", "Glossy"].map(|paper| SelectOption::new(paper, paper));
        let this = cx.entity().downgrade();
        Modal::new("g-print", "Print the album")
            .crossed()
            .open(self.dialog)
            .child(waits)
            .child(Field::new(
                "g-print-paper",
                "Paper",
                Select::new("g-print-papers", papers, 0),
            ))
            .child(Switch::new("g-print-frame", true, "With a white frame"))
            .action(Button::secondary("g-print-try", "Print one page"))
            .action(Button::primary("g-print-all", "Print it all"))
            .on_close(move |_, cx| {
                this.update(cx, |this, cx| {
                    this.dialog = false;
                    cx.notify();
                })
                .ok();
            })
    }

    /// A list with pictures: the landscape pointed at is shown until the list closes without a
    /// choice. The third one's picture comes a moment after the list first says anything.
    fn landscapes(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let rows = LANDSCAPES.iter().enumerate().map(|(n, name)| {
            let come = n != 2 || self.landscape_late;
            let row =
                PointedRow::new(*name, *name).picture(come.then(|| self.landscapes[n].clone()));
            match n {
                1 => row.line("With a menu").menu(self.landscape_menu.clone()),
                2 => row.line("Its picture comes later"),
                _ => row,
            }
        });
        let kept = LANDSCAPES[self.landscape];
        let list = PointedList::new(
            "g-landscapes",
            "Landscapes",
            rows,
            move |open, toggle, _, _| {
                Button::secondary("g-landscapes-trigger", kept)
                    .expanded(open)
                    .track_focus(toggle.focus())
                    .on_click(move |_, window, cx| toggle.call(window, cx))
                    .into_any_element()
            },
        )
        .current(Some(self.landscape))
        .search("Search landscapes")
        .on_change(move |pointing, _, cx| {
            this.update(cx, |gallery, cx| {
                match pointing {
                    Pointing::At(n) => gallery.landscape_shown = Some(n),
                    Pointing::Chosen(n) => {
                        gallery.landscape = n;
                        gallery.landscape_shown = None;
                    }
                    Pointing::Left | Pointing::Escaped | Pointing::Outside => {
                        gallery.landscape_shown = None;
                    }
                }
                if !gallery.landscape_late {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_secs(1)).await;
                        this.update(cx, |gallery, cx| {
                            gallery.landscape_late = true;
                            cx.notify();
                        })
                        .ok();
                    })
                    .detach();
                }
                cx.notify();
            })
            .ok();
        });
        let shown = self.landscape_shown.unwrap_or(self.landscape);
        panel("A list with pictures", cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    // The list comes last: open, it covers none of the picture it changes.
                    .child(img(self.landscapes[shown].clone()).w(px(96.)).h(px(72.)))
                    .child(LANDSCAPES[shown])
                    .child(list),
            )
            .into_any_element()
    }

    /// The colour of the rows of a panel, as an application that undoes would keep it.
    fn change_ink(&mut self, change: ColourChange) {
        let before = *self.ink_before.get_or_insert((self.ink, self.same_ink));
        (self.ink, self.same_ink) = match change {
            ColourChange::Changing(ink) | ColourChange::Done(ink) => (ink, true),
            ColourChange::Cancelled(_) => before,
        };
        if !matches!(change, ColourChange::Changing(_)) {
            self.ink_before = None;
        }
    }

    /// A tree of ten thousand entries.
    fn contents(&self, cx: &mut Context<Self>) -> KeyList {
        // Those that no folded one holds.
        let mut under = usize::MAX;
        let mut rows = Vec::new();
        for id in 0..PARTS * PART {
            let level = depth(id);
            let holds = level < 3;
            if level > under {
                continue;
            }
            let unfolded = !self.folded.contains(&id);
            under = if holds && !unfolded {
                level
            } else {
                usize::MAX
            };
            let node = match holds {
                true => TreeNode::branch(level, unfolded),
                false => TreeNode::leaf(level),
            };
            rows.push((id, node));
        }
        let rows = Rc::new(rows);
        let (ids, nodes, folds, chosen) = (rows.clone(), rows.clone(), rows.clone(), self.entry);
        let (this, clicked, turned) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        KeyList::new("g-contents", "Contents", &self.contents_at, px(240.))
            .chosen(rows.iter().position(|(id, _)| *id == chosen))
            .on_choose({
                let rows = rows.clone();
                move |n, _, cx| {
                    this.update(cx, |gallery, cx| {
                        gallery.entry = rows[n].0;
                        cx.notify();
                    })
                    .ok();
                }
            })
            .uniform_rows(
                rows.len(),
                px(28.),
                move |n| ids[n].0.into(),
                move |n, _, cx| {
                    let (id, clicked) = (rows[n].0, clicked.clone());
                    let row = TreeRow::new(("g-entry", id), entry(id))
                        .cut_middle()
                        .selected(id == chosen)
                        .on_click(move |_, _, cx| {
                            clicked
                                .update(cx, |gallery, cx| {
                                    gallery.entry = id;
                                    cx.notify();
                                })
                                .ok();
                        });
                    match rows[n].1 == TreeNode::leaf(3) {
                        true => row.trailing(meta(format!("{}", id + 1), cx)),
                        false => row,
                    }
                },
            )
            .tree(
                move |n| nodes[n].1,
                move |n, unfold, _, cx| {
                    turned
                        .update(cx, |gallery, cx| {
                            match unfold {
                                true => gallery.folded.remove(&folds[n].0),
                                false => gallery.folded.insert(folds[n].0),
                            };
                            cx.notify();
                        })
                        .ok();
                },
            )
    }

    /// The keys, or a click, go to the photograph `n`: alone, with those since the last one taken
    /// alone (Shift), or, by a click with Ctrl, beside the others.
    fn pick(&mut self, n: usize, held: Modifiers, click: bool, cx: &mut Context<Self>) {
        self.photo = n;
        if held.shift {
            self.photos = (self.photo_from.min(n)..=self.photo_from.max(n)).collect();
        } else if !held.secondary(cx) {
            self.photos = HashSet::from([n]);
            self.photo_from = n;
        } else if click {
            if !self.photos.remove(&n) {
                self.photos.insert(n);
            }
            self.photo_from = n;
        }
        cx.notify();
    }

    /// A choice that is mixed and takes a new name, names changed in place, and texts with no
    /// room.
    fn names(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (chosen, added) = (cx.entity().downgrade(), cx.entity().downgrade());
        let options = self.albums.iter().enumerate().map(|(n, name)| {
            let option = SelectOption::new(name.clone(), name.clone());
            // The last one has none: its name starts where the others' do.
            match n + 1 < self.albums.len() {
                true => option.picture(cover(n)),
                false => option,
            }
        });
        let mut album = Select::new("g-album", options, self.album.unwrap_or(0))
            .searchable("Search albums")
            .track_focus(&self.album_focus)
            .opened_by(&self.album_opener)
            .on_choose(move |index, _, cx| {
                chosen
                    .update(cx, |gallery, cx| {
                        gallery.album = Some(index);
                        cx.notify();
                    })
                    .ok();
            })
            .on_add(move |name, _, cx| {
                if name.contains('/') {
                    return Err("A name has no slash".into());
                }
                added
                    .update(cx, |gallery, cx| {
                        gallery.album = Some(gallery.albums.len());
                        gallery.albums.push(name);
                        cx.notify();
                    })
                    .ok();
                Ok(())
            });
        if self.album.is_none() {
            album = album.mixed("Mixed");
        }
        let rows = self.albums.iter().enumerate().map(|(n, name)| {
            let (edits, keeps) = (cx.entity().downgrade(), cx.entity().downgrade());
            let rename = Rename::new(
                self.renaming == Some(n),
                move |on, _, cx| {
                    edits
                        .update(cx, |gallery, cx| {
                            gallery.renaming = on.then_some(n);
                            cx.notify();
                        })
                        .ok();
                },
                move |typed, _, cx| {
                    if typed.is_empty() {
                        return Err("A name is needed".into());
                    }
                    keeps
                        .update(cx, |gallery, cx| {
                            gallery.albums[n] = typed;
                            cx.notify();
                        })
                        .ok();
                    Ok(())
                },
            );
            ListRow::new(SharedString::from(format!("g-album-row-{n}")), name.clone())
                .rename(rename)
        });
        let long = "A very long name of a photograph taken by the sea_08";
        let opener = self.album_opener.clone();
        let change = Button::quiet("g-album-change", "Change the album")
            .on_click(move |_, window, cx| opener.open(window, cx));
        // The same albums, in a bar with no room for them: they open under "More".
        let under_more = cx.entity().downgrade();
        let albums = self
            .albums
            .iter()
            .map(|name| SelectOption::new(name.clone(), name.clone()));
        let album_under = Select::new("g-album-under", albums, self.album.unwrap_or(0))
            .compact()
            .opened_by(&self.album_under)
            .under(Some(&self.names_anchor))
            .on_choose(move |index, _, cx| {
                under_more
                    .update(cx, |gallery, cx| {
                        gallery.album = Some(index);
                        cx.notify();
                    })
                    .ok();
            });
        let change = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(change)
            .child(self.names_anchor.around(self.names_more.clone()))
            .child(album_under);
        let turns = cx.entity().downgrade();
        let about = Disclosure::new("g-about", "About the albums", self.about)
            .summary("What a name may be")
            .body(div().child("Any words but a slash."))
            .on_toggle(move |open, _, cx| {
                turns
                    .update(cx, |gallery, cx| {
                        gallery.about = open;
                        cx.notify();
                    })
                    .ok();
            });
        panel("Names", cx)
            .child(album)
            .child(change)
            .child(about)
            .children(rows)
            .child(CutText::new("g-cut", long).keep("_08"))
            .child(CutText::new("g-cut-lines", long).keep("_08").two_lines())
    }

    /// A bar whose button needs a name before it keeps.
    fn keeping(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (done, keeps) = (cx.entity().downgrade(), cx.entity().downgrade());
        let kept = self.kept.clone();
        let asked = AskedName::new(
            "g-keep",
            self.asking,
            move |_, cx| {
                done.update(cx, |gallery, cx| {
                    gallery.asking = false;
                    cx.notify();
                })
                .ok();
            },
            move |typed, _| {
                let taken = kept.iter().any(|name| name.as_ref() == typed);
                let label = if taken { "Replace" } else { "Keep" };
                let why = typed.contains('/').then(|| "A name has no slash".into());
                (label.into(), why)
            },
            move |typed, _, cx| {
                keeps
                    .update(cx, |gallery, cx| {
                        if !gallery.kept.contains(&typed) {
                            gallery.kept.push(typed);
                        }
                        cx.notify();
                    })
                    .ok();
                Ok(())
            },
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(meta(format!("{} kept", self.kept.len()), cx))
                .child(div().flex_1())
                .child(Button::primary("g-keep-ask", "Keep").on_click(cx.listener(
                    |gallery, _, _, cx| {
                        gallery.asking = true;
                        cx.notify();
                    },
                ))),
        );
        panel("A name asked in place", cx).child(asked)
    }

    /// A long list in groups, as tiles or as rows.
    fn photographs(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let p = palette(cx);
        let (tiles, chosen) = (self.tiles, self.photos.clone());
        let (this, clicked) = (cx.entity().downgrade(), cx.entity().downgrade());
        let list = KeyList::new("g-photos", "Photographs", &self.photos_at, px(320.))
            .chosen(Some(self.photo))
            .on_choose_with(move |n, held, _, cx| {
                this.update(cx, |gallery, cx| gallery.pick(n, held, false, cx))
                    .ok();
            })
            .groups(p.bg, months(), |n, _, cx| {
                let year = 2026 - n / 12;
                GroupHeading::new(format!("Month {} of {year}", 12 - n % 12))
                    .trailing(meta(format!("{} days", 3 + n % 9), cx))
            })
            .uniform_rows(
                months().sum(),
                px(if tiles { 110. } else { 36. }),
                |n| n.into(),
                move |n, _, cx| {
                    let (p, clicked) = (palette(cx), clicked.clone());
                    let name = SharedString::from(format!("Photograph {}", n + 1));
                    let shade = hsla((n * 37 % 360) as f32 / 360., 0.3, 0.45, 1.);
                    let picture = div().flex_none().rounded(px(5.)).bg(shade);
                    let photo = div()
                        .id(("g-photo", n))
                        .role(gpui_kit::Role::ListItem)
                        .aria_label(name.clone())
                        .aria_selected(chosen.contains(&n))
                        .size_full()
                        .cursor_pointer()
                        .on_click(move |event, _, cx| {
                            clicked
                                .update(cx, |gallery, cx| {
                                    gallery.pick(n, event.modifiers(), true, cx)
                                })
                                .ok();
                        })
                        .flex()
                        .gap(px(8.))
                        .p(px(5.))
                        .map(|photo| match tiles {
                            true => photo.flex_col().child(picture.w_full().h(px(72.))),
                            false => photo.items_center().child(picture.w(px(34.)).h_full()),
                        })
                        .child(div().text_in(FontRole::Ui, 12.).child(name.clone()));
                    // The chosen ones go together, another one alone.
                    let several = if chosen.contains(&n) { chosen.len() } else { 1 };
                    let label = match several {
                        1 => name,
                        _ => "Photographs".into(),
                    };
                    let photo =
                        selectable(photo, chosen.contains(&n), move |photo, hover, chosen| {
                            photo
                                .rounded(px(8.))
                                .bg(p.hover.opacity(hover * (1. - chosen)))
                                .when(chosen > 0., |photo| photo.bg(p.card2.opacity(chosen)))
                        });
                    Carry::new(("g-photo-take", n), Photographs(several), label)
                        .count(several)
                        .size_full()
                        .child(photo)
                },
            );
        let list = if tiles {
            list.tiles(px(110.), px(4.))
        } else {
            list
        };
        let turn = if tiles { "Show rows" } else { "Show tiles" };
        let turn =
            Button::secondary("g-photos-turn", turn).on_click(cx.listener(|gallery, _, _, cx| {
                gallery.tiles = !gallery.tiles;
                cx.notify();
            }));
        panel("Photographs, by month", cx)
            .child(list)
            .child(div().flex().child(turn))
            .child(self.album_places(cx))
    }

    /// Recipes as tiles, the steps of those unfolded in a band under their line.
    fn recipes(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        // Each recipe, followed by its steps when it is unfolded.
        let rows: Rc<Vec<(usize, Option<usize>)>> = Rc::new(
            (0..RECIPES)
                .flat_map(|r| {
                    let shown = match self.recipes_open.contains(&r) {
                        true => steps(r),
                        false => 0,
                    };
                    std::iter::once((r, None)).chain((0..shown).map(move |s| (r, Some(s))))
                })
                .collect(),
        );
        let (chosen, open) = (self.recipe, self.recipes_open.clone());
        let (ids, nodes, shown, folds, named) = (
            rows.clone(),
            rows.clone(),
            rows.clone(),
            rows.clone(),
            rows.clone(),
        );
        let (this, clicked, turned) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let key = |(r, s): (usize, Option<usize>)| r * 100 + s.map_or(0, |s| s + 1);
        let list = KeyList::new("g-recipes", "Recipes", &self.recipes_at, px(300.))
            .chosen(rows.iter().position(|row| *row == chosen))
            .on_choose({
                let rows = rows.clone();
                move |n, _, cx| {
                    this.update(cx, |gallery, cx| {
                        gallery.recipe = rows[n];
                        cx.notify();
                    })
                    .ok();
                }
            })
            .tiles(px(96.), px(4.))
            .band(px(72.), px(64.))
            .band_heading(move |n, _, cx| {
                meta(format!("{} steps", steps(named[n].0)), cx).into_any_element()
            })
            .uniform_rows(
                rows.len(),
                px(88.),
                move |n| key(ids[n]).into(),
                move |n, _, cx| {
                    let p = palette(cx);
                    let (r, s) = shown[n];
                    let picked = (r, s) == chosen;
                    let name = SharedString::from(match s {
                        None => format!("Recipe {}", r + 1),
                        Some(s) => format!("Step {}", s + 1),
                    });
                    let shade = hsla((r * 47 % 360) as f32 / 360., 0.3, 0.45, 1.);
                    let clicked = clicked.clone();
                    let tile = div()
                        .id(("g-recipe-tile", key((r, s))))
                        .size_full()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            clicked
                                .update(cx, |gallery, cx| {
                                    gallery.recipe = (r, s);
                                    cx.notify();
                                })
                                .ok();
                        })
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .p(px(5.))
                        .child(div().w_full().flex_1().rounded(px(5.)).bg(shade))
                        .child(div().text_in(FontRole::Ui, 12.).child(name.clone()));
                    let tile = selectable(tile, picked, move |tile, hover, chosen| {
                        tile.rounded(px(8.))
                            .bg(p.hover.opacity(hover * (1. - chosen)))
                            .when(chosen > 0., |tile| tile.bg(p.card2.opacity(chosen)))
                    });
                    TreeTile::new(("g-recipe", key((r, s))), name)
                        .selected(picked)
                        .size_full()
                        .child(tile)
                },
            )
            .tree(
                move |n| match nodes[n] {
                    (r, None) => TreeNode::branch(1, open.contains(&r)),
                    (_, Some(_)) => TreeNode::leaf(2),
                },
                move |n, unfold, _, cx| {
                    turned
                        .update(cx, |gallery, cx| {
                            let r = folds[n].0;
                            match unfold {
                                true => gallery.recipes_open.insert(r),
                                false => gallery.recipes_open.remove(&r),
                            };
                            cx.notify();
                        })
                        .ok();
                },
            );
        panel("Recipes and their steps: Space unfolds them", cx).child(list)
    }

    /// What the photographs are carried to. A new album is there only while some are.
    fn album_places(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let this = cx.entity().downgrade();
        let mut albums = div()
            .flex()
            .flex_col()
            .children(
                self.carried_to
                    .iter()
                    .enumerate()
                    .map(|(n, (name, count))| {
                        let (this, count) = (this.clone(), *count);
                        CarryPlace::new(("g-carry-album-place", n))
                            .takes(
                                move |photos: &Photographs, _| count + photos.0 <= FULL,
                                move |photos: &Photographs, _, cx| {
                                    this.update(cx, |gallery, cx| {
                                        gallery.carried_to[n].1 += photos.0;
                                        cx.notify();
                                    })
                                    .ok();
                                },
                            )
                            .child(
                                ListRow::new(("g-carry-album", n), name.clone())
                                    .trailing(meta(count.to_string(), cx)),
                            )
                    }),
            );
        let new = CarryPlace::new("g-carry-album-new-place")
            .takes(
                |_: &Photographs, _| true,
                move |photos: &Photographs, _, cx| {
                    this.update(cx, |gallery, cx| {
                        let name = format!("Album {}", gallery.carried_to.len() + 1);
                        gallery.carried_to.push((name.into(), photos.0));
                        cx.notify();
                    })
                    .ok();
                },
            )
            .child(ListRow::new("g-carry-album-new", "New album").leading(icon(Icon::Plus)));
        let carried = carrying::<Photographs>(cx).is_some();
        albums = albums.child(presence("g-carry-album-coming", carried, new));
        panel("Albums: carry photographs to one", cx).child(albums)
    }
}

/// The cover of an album, before its name.
fn cover(n: usize) -> Picture {
    Picture::new(format!("{n}"), move |side, _, _| {
        div()
            .size(side)
            .rounded(px(6.))
            .bg(hsla(n as f32 * 0.17 % 1., 0.5, 0.55, 1.))
    })
}

fn panel(title: &str, cx: &App) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(section_label(title, cx))
}

fn swatch(name: &'static str, color: Hsla, cx: &App) -> AnyElement {
    let p = palette(cx);
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(3.))
        .child(
            div()
                .size(px(26.))
                .rounded(px(6.))
                .bg(color)
                .border_1()
                .border_color(p.line2),
        )
        .child(div().mono(9.5).text_color(p.faint).child(name))
        .into_any_element()
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let tokens = [
            ("bg", p.bg),
            ("rail", p.rail),
            ("side", p.side),
            ("card", p.card),
            ("card2", p.card2),
            ("line", p.line),
            ("line2", p.line2),
            ("hover", p.hover),
            ("sel", p.sel),
            ("text", p.text),
            ("mute", p.mute),
            ("faint", p.faint),
            ("acc", p.acc),
            ("run", p.run),
            ("wait", p.wait),
            ("ok", p.ok),
            ("fail", p.fail),
            ("add", p.add),
            ("del", p.del),
        ];

        let buttons = panel("Buttons", cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .items_center()
                    .child(Button::primary("b-new", "New item").leading(Icon::Plus))
                    .child(Button::secondary("b-folder", "New folder").leading(Icon::Plus))
                    .child(Button::quiet("b-deny", "Deny"))
                    .child(Button::primary("b-once", "Allow once")),
            )
            .child(
                // A button with an arrow of its own: every kind, chosen, its action disabled.
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .items_center()
                    .child(self.compared.clone())
                    .children(self.splits.iter().cloned()),
            )
            .child(
                // Held down, by the pointer or by Space or Enter on its focus.
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        Button::secondary("b-before", "Hold to see before")
                            .track_focus(&self.before_focus)
                            .on_hold(cx.listener(|gallery, held: &bool, _, cx| {
                                gallery.before = *held;
                                cx.notify();
                            })),
                    )
                    .child(section_label(
                        if self.before { "Before" } else { "Now" },
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .items_center()
                    .child(Button::icon("i-search", Icon::Search, "Search"))
                    .child(
                        Button::icon("i-bell", Icon::Bell, "Waiting for you")
                            .badge(Badge::count(2)),
                    )
                    .child(Button::icon(
                        "i-edit",
                        Icon::OpenInEditor,
                        "Open the folder in your editor",
                    ))
                    .child(
                        Button::icon("i-settings", Icon::Settings, "Settings")
                            .badge(Badge::alert()),
                    )
                    .child(Button::icon("i-menu", Icon::Menu, "Libraries"))
                    .child(div().ml(px(8.)).child(gpui_design_system::Tooltip::view(
                        "Open the folder in your editor".into(),
                        cx,
                    ))),
            )
            .child(
                // A dot of each kind, a ring at 40 %, and a popover under its button.
                div()
                    .flex()
                    .gap(px(4.))
                    .items_center()
                    .children(
                        [
                            ("run", DotKind::Run),
                            ("ok", DotKind::Ok),
                            ("needs", DotKind::Needs),
                            ("ink", DotKind::Ink),
                            ("hollow", DotKind::Hollow),
                        ]
                        .map(|(name, kind)| {
                            Button::icon(format!("dot-{name}"), Icon::Bell, format!("A {name} dot"))
                                .badge(Badge::dot(kind))
                        }),
                    )
                    .child(
                        Button::icon("ring-button", Icon::Bell, "A download at 40 %")
                            .ring(ProgressRing::new("ring-gallery", 0.4)),
                    )
                    .child(self.popover.clone()),
            )
            .child(
                div().w(px(340.)).flex().flex_wrap().gap(px(10.)).children(
                    Icon::ALL
                        .iter()
                        // Drawn once: it has the shape of More.
                        .filter(|&&glyph| glyph != Icon::Someone)
                        .map(|&glyph| icon(glyph).size(px(16.)).text_color(p.mute)),
                ),
            )
            .child(section_label("Tokens", cx))
            .child(
                div().w(px(300.)).flex().flex_wrap().gap(px(6.)).children(
                    tokens
                        .into_iter()
                        .map(|(name, color)| swatch(name, color, cx)),
                ),
            );

        let tree = panel("Tree", cx).child(
            div()
                .w(px(270.))
                .p(px(8.))
                .rounded(px(10.))
                .bg(p.side)
                .flex()
                .flex_col()
                .child(section_label("Libraries", cx))
                .child(TreeRow::new("t-atlas", "atlas").top().expanded(true))
                .child(tree_children(
                    [
                        TreeRow::new("t-main", "main")
                            .leading(icon(Icon::Folder).text_color(p.faint))
                            .into_any_element(),
                        tree_children(
                            [TreeRow::new("t-s1", "Release notes for 2.4")
                                .trailing(meta("2d", cx))
                                .into_any_element()],
                            cx,
                        )
                        .into_any_element(),
                        TreeRow::new("t-ws", "fix-timeout")
                            .leading(icon(Icon::Branch).text_color(p.faint))
                            .into_any_element(),
                        tree_children(
                            [
                                TreeRow::new("t-s2", "Tokens expire too early")
                                    .selected(true)
                                    .trailing(icon(Icon::Bell).text_color(p.wait_ink()))
                                    .into_any_element(),
                                TreeRow::new("t-s3", "CSV export by tenant")
                                    .trailing(icon(Icon::Running).text_color(p.run))
                                    .into_any_element(),
                                TreeRow::new("t-s4", "Review the refresh flow")
                                    .trailing(meta("1h", cx))
                                    .into_any_element(),
                            ],
                            cx,
                        )
                        .into_any_element(),
                    ],
                    cx,
                ))
                .child(
                    TreeRow::new("t-notes", "notes-app")
                        .top()
                        .expanded(false)
                        .trailing(icon(Icon::Bell).text_color(p.wait_ink())),
                )
                .child(section_label("Ten thousand entries", cx))
                .child(self.contents(cx)),
        );

        // A choice that may have none, a number with its unit, and rings alone.
        let this = cx.entity().downgrade();
        let span = Segmented::optional(
            "g-span",
            "Span",
            [
                ("day", "Day"),
                ("week", "Week"),
                ("month", "Month"),
                ("quarter", "Quarter"),
                ("year", "Year"),
                ("decade", "Decade"),
            ],
            self.span,
        )
        .unkept(1, "changes not kept")
        .on_choose(move |index, _, cx| {
            this.update(cx, |gallery, cx| {
                gallery.span = Some(index);
                cx.notify();
            })
            .ok();
        });
        let this = cx.entity().downgrade();
        let clear = Button::quiet("g-span-none", "None").on_click(move |_, _, cx| {
            this.update(cx, |gallery, cx| {
                gallery.span = None;
                cx.notify();
            })
            .ok();
        });
        let this = cx.entity().downgrade();
        let delay = NumberField::new("g-delay", "Delay", self.delay)
            .min(0.)
            .max(5000.)
            .step(50.)
            .unit("ms")
            .on_change(move |change, _, cx| {
                this.update(cx, |gallery, cx| {
                    gallery.delay = change.value();
                    cx.notify();
                })
                .ok();
            });
        let choices = panel("Choice, number, ring", cx)
            .child(div().flex().gap(px(8.)).child(span).child(clear))
            // The same in less room than its words need.
            .child(div().w(px(200.)).child(Segmented::optional(
                "g-span-narrow",
                "Span",
                [
                    ("day", "Day"),
                    ("week", "Week"),
                    ("month", "Month"),
                    ("year", "Year"),
                ],
                self.span.map(|span| span.min(3)),
            )))
            .child(
                div()
                    .w(px(160.))
                    .child(Field::new("g-delay-field", "Delay", delay)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(ProgressRing::new("g-ring-known", 0.6).label("Copying"))
                    .child(ProgressRing::unknown("g-ring-unknown").label("Waiting"))
                    .child(
                        ProgressRing::unknown("g-ring-large")
                            .size(px(32.))
                            .label("Waiting"),
                    ),
            );

        // A value on a line: plain, away from where it started, mixed, disabled and narrow.
        let share = |id: &'static str, label: &'static str| {
            let this = cx.entity().downgrade();
            Slider::new(id, label, self.share, 0.0..=1.0)
                .step(0.01)
                .written(
                    |value| format!("{:.0} %", value * 100.),
                    |typed| {
                        let typed = typed.trim_end_matches('%').trim();
                        typed.parse::<f64>().ok().map(|value| value / 100.)
                    },
                )
                .on_change(move |change, _, cx| {
                    this.update(cx, |gallery, cx| {
                        gallery.share = change.value();
                        gallery.agreed = true;
                        cx.notify();
                    })
                    .ok();
                })
        };
        let mixed = share("g-share-mixed", "Share of several");
        let sliders = panel("Slider", cx)
            .child(share("g-share", "Share"))
            .child(share("g-share-marked", "Share with its start").mark(0.5))
            .child(match self.agreed {
                true => mixed,
                false => mixed.mixed("Mixed"),
            })
            .child(share("g-share-disabled", "Share, disabled").disabled(true))
            .child(
                div()
                    .w(px(130.))
                    .child(share("g-share-narrow", "Share, narrow")),
            );

        // Nothing done, a part, and all of it.
        let progress = panel("Progress", cx).children([0u8, 41, 100].map(|percent| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    Progress::new(("g-progress", percent as usize), f32::from(percent) / 100.)
                        .label(format!("A download at {percent} %"))
                        .w(px(220.)),
                )
                .child(meta(format!("{percent} %"), cx))
        }));

        let place = Card::new()
            .title(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(Icon::Branch).text_color(p.faint))
                    .child("fix-timeout"),
            )
            .meta("from develop · +2 −1")
            .child(div().p(px(4.)).flex().flex_col().children(
                self.members.iter().enumerate().map(|(i, a)| {
                    enter(("enter-member", i), i, {
                        ListRow::new(("member", i), a.name)
                            .leading(icon(a.mark).text_color(p.faint))
                            .detail(a.model)
                            .meta(a.doing)
                            .trailing(meta(a.state, cx))
                    })
                }),
            ));

        let approval = Card::new()
            .attention()
            .child(
                div()
                    .px(px(16.))
                    .pt(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(Icon::Bell).text_color(p.wait_ink()))
                            .child("Run npm run e2e?"),
                    )
                    .child(
                        div()
                            .text_in(FontRole::Ui, 13.)
                            .text_color(p.mute)
                            .child("The suite is the only check of the refresh timer."),
                    )
                    .child(meta("asked by web-form · forwarded by lead · #3", cx)),
            )
            .action(Button::quiet("a-deny", "Deny"))
            .action(Button::quiet("a-tree", "Allow for this tree"))
            .action(Button::primary("a-once", "Allow once"));

        let diff_line = |text: &'static str, bg: Option<Hsla>, ink: Hsla| {
            div()
                .px(px(14.))
                .mono(12.)
                .text_lines(FontRole::Mono, 12., 21.)
                .text_color(ink)
                .when_some(bg, |d, bg| d.bg(bg))
                .child(text)
        };
        let diff = Card::new()
            .title(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(Icon::Repository).size(px(13.)).text_color(p.faint))
                    .child(
                        div()
                            .mono(12.5)
                            .font_weight(FontWeight::NORMAL)
                            .child("app-api/src/auth/token.ts"),
                    ),
            )
            .meta("+2 −1")
            .child(
                div()
                    .py(px(6.))
                    .child(diff_line(
                        "export function tokenTtlMs(env: Env) {",
                        None,
                        p.mute,
                    ))
                    .child(diff_line(
                        "-  return env.TOKEN_TTL / 6;",
                        Some(p.del),
                        p.fail,
                    ))
                    .child(diff_line(
                        "+  return env.TOKEN_TTL * 1000;",
                        Some(p.add),
                        p.ok,
                    ))
                    .child(diff_line("}", None, p.mute)),
            );

        let folds = Card::new()
            .title(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.thinking.clone())
                    .child(meta("2.0s", cx)),
            )
            .child(self.open_fold.clone())
            .child(
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .border_t_1()
                    .border_color(p.line)
                    .text_color(p.faint)
                    .text_in(FontRole::Ui, 13.)
                    .child("Thought for 2.0s (folded)"),
            )
            .child(self.shut_fold.clone());

        let type_sample = panel("Type", cx).child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_in(FontRole::Ui, 24.)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("atlas"),
                )
                .child(div().child("Geist 13.5 — Tokens expire after 5 minutes instead of 30."))
                .child(
                    div()
                        .mono(12.)
                        .text_color(p.mute)
                        .child("Geist Mono — ~/code/atlas · develop · 0123456789"),
                ),
        );

        let inline_tokens = panel("Inline tokens", cx)
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(p.field)
                    .border_1()
                    .border_color(p.field_line)
                    .child(self.draft.clone()),
            )
            .child(TokenText::new("sent", draft()).on_token_click(|_, _, _| {}));

        let this = cx.entity().downgrade();
        let chips = panel("Chips", cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .child(RemovableChip::new("g-chip-a", "api").at_rest())
                    .child(
                        RemovableChip::new("g-chip-b", "worker")
                            .detail("cargo run -p worker")
                            .at_rest(),
                    ),
            )
            .child(
                ChipPicker::new(
                    "g-picker",
                    "Needs",
                    &self.picker_input,
                    SERVICES.map(|(key, line)| ChipOption::new(key, key).detail(line)),
                    self.picked.clone(),
                )
                .placeholder("Add a need…")
                .on_change(move |keys, _, cx| {
                    this.update(cx, |gallery, cx| {
                        gallery.picked = keys;
                        cx.notify();
                    })
                    .ok();
                }),
            );

        // A field whose label line says where its value comes from: `Shared` while it is the
        // inherited one, `Here` once set, with its way back sliding in beside the tag.
        let here = cx.entity().downgrade();
        let fields =
            panel("Fields", cx)
                .child(
                    Field::new(
                        "g-name",
                        "Display name for the messages",
                        div()
                            .h(px(34.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .bg(p.field)
                            .border_1()
                            .border_color(p.field_line)
                            .flex()
                            .items_center()
                            .child(
                                text_input(
                                    div().id("g-name-text").flex_1(),
                                    &self.name_input,
                                    "Display name for the messages",
                                    window,
                                    cx,
                                )
                                .child(Input::new(&self.name_input)),
                            ),
                    )
                    .trailing(
                        SetHere::new("g-here", div(), "", "Use the shared value")
                            .tag(Tag::new(
                                "g-here-tag",
                                if self.here { "Here" } else { "Shared" },
                            ))
                            .set(self.here)
                            .on_reset({
                                let this = here.clone();
                                move |_, cx| {
                                    this.update(cx, |gallery, cx| {
                                        gallery.here = false;
                                        cx.notify();
                                    })
                                    .ok();
                                }
                            }),
                    ),
                )
                .child(div().flex().child(
                    Button::quiet("g-set-here", "Change the value").on_click({
                        let this = here.clone();
                        move |_, _, cx| {
                            this.update(cx, |gallery, cx| {
                                gallery.here = true;
                                cx.notify();
                            })
                            .ok();
                        }
                    }),
                ));

        // Fixed swatches and a custom one that opens a picker; and a picker on its own in a field.
        let colours = {
            let (choose, pick, tint) = (
                cx.entity().downgrade(),
                cx.entity().downgrade(),
                cx.entity().downgrade(),
            );
            panel("Colours", cx)
                .child(Field::new(
                    "g-swatches",
                    "Colour",
                    Swatches::new("g-swatch", "Colour")
                        .swatch(Swatch::new("red", "Red", hsla(0.0, 0.65, 0.5, 1.0)))
                        .swatch(Swatch::new("green", "Green", hsla(0.36, 0.5, 0.42, 1.0)))
                        .swatch(Swatch::new("blue", "Blue", hsla(0.6, 0.6, 0.5, 1.0)))
                        .chosen(self.swatch)
                        .on_choose(move |index, _, cx| {
                            choose
                                .update(cx, |gallery, cx| {
                                    gallery.swatch = index;
                                    cx.notify();
                                })
                                .ok();
                        })
                        .custom(self.custom, move |colour, _, cx| {
                            pick.update(cx, |gallery, cx| {
                                gallery.custom = Some(colour);
                                cx.notify();
                            })
                            .ok();
                        }),
                ))
                .child(Field::new(
                    "g-tint",
                    "Tint",
                    ColourPicker::new("g-tint-picker", self.tint).on_pick(move |colour, _, cx| {
                        tint.update(cx, |gallery, cx| {
                            gallery.tint = colour;
                            cx.notify();
                        })
                        .ok();
                    }),
                ))
        };

        // A day chosen in a small month, from the day it is to a year ahead.
        let month = {
            const NAMES: [&str; 12] = [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ];
            let name = |month: u8| NAMES[usize::from(month) - 1];
            let choose = cx.entity().downgrade();
            let words = MonthWords::new(
                move |year, month| format!("{} {year}", name(month)).into(),
                move |day| format!("{} {} {}", day.day(), name(day.month()), day.year()).into(),
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(Into::into),
                "The month before",
                "The month after",
            );
            let today = Day::new(2027, 1, 6).unwrap();
            panel("A month", cx).child(Field::new(
                "g-day",
                "Which day",
                Month::new("g-month", "Which day", words, self.day)
                    .today(today)
                    .earliest(today)
                    .latest(Day::new(2028, 1, 6).unwrap())
                    .on_choose(move |day, _, cx| {
                        choose
                            .update(cx, |gallery, cx| {
                                gallery.day = Some(day);
                                cx.notify();
                            })
                            .ok();
                    }),
            ))
        };

        // Colours among the settings of a narrow panel, picked in place: one that can be given back,
        // and one of several things.
        let colour_rows = {
            let row = |at: usize, id: &'static str, label: &'static str| {
                let (toggle, change) = (cx.entity().downgrade(), cx.entity().downgrade());
                ColourRow::new(id, label, self.ink, self.unfolded == Some(at))
                    .on_toggle(move |open, _, cx| {
                        toggle
                            .update(cx, |gallery, cx| {
                                gallery.unfolded = open.then_some(at);
                                cx.notify();
                            })
                            .ok();
                    })
                    .on_change(move |change_to, _, cx| {
                        change
                            .update(cx, |gallery, cx| {
                                gallery.change_ink(change_to);
                                cx.notify();
                            })
                            .ok();
                    })
            };
            let several = row(1, "g-ink-mixed", "Several labels");
            let reset = cx.entity().downgrade();
            panel("Colours in a panel", cx).child(
                div()
                    .w(px(200.))
                    .flex()
                    .flex_col()
                    .child(
                        SetHere::new(
                            "g-ink-here",
                            row(0, "g-ink", "Label"),
                            "set here",
                            "Use the first one",
                        )
                        .set(self.ink != INK)
                        .on_reset(move |_, cx| {
                            reset
                                .update(cx, |gallery, cx| {
                                    gallery.ink = INK;
                                    cx.notify();
                                })
                                .ok();
                        }),
                    )
                    .child(match self.same_ink {
                        true => several,
                        false => several.mixed("Mixed"),
                    }),
            )
        };

        let machine_marks = {
            let states = [
                (MachineState::Here, "here", "this machine"),
                (MachineState::Online, "online", "online"),
                (MachineState::Offline, "offline", "offline since 09:33"),
                (MachineState::Update, "update", "needs an update"),
                (MachineState::Unknown, "unknown", "not tried yet"),
            ];
            let sizes = [
                (MarkSize::Large, "16"),
                (MarkSize::Medium, "14"),
                (MarkSize::Small, "12"),
            ];
            let machine = hsla(0.5, 0.65, 0.55, 1.0);
            let row = |size: MarkSize, px_size: &'static str| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .w(px(24.))
                            .mono(9.5)
                            .text_color(p.faint)
                            .child(px_size),
                    )
                    .children(states.iter().map(|&(state, name, words)| {
                        div().w(px(52.)).child(
                            MachineMark::new(
                                format!("mark-{px_size}-{name}"),
                                Icon::Lucide("server"),
                                machine,
                                state,
                                format!("server · {words}"),
                            )
                            .size(size),
                        )
                    }))
            };
            panel("Machine marks", cx)
                .child(
                    div()
                        .flex()
                        .pl(px(24.))
                        .children(states.iter().map(|&(_, name, _)| {
                            div().w(px(52.)).mono(9.5).text_color(p.faint).child(name)
                        })),
                )
                .children(sizes.map(|(size, px_size)| row(size, px_size)))
        };
        // Twelve rows in an area of at most five: it scrolls, its bar on its right side.
        let scroll_area = panel("Scroll area", cx).child(
            ScrollArea::new("g-scroll", &self.scroll, px(5. * 24.)).children((1..=12).map(|n| {
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .text_color(p.mute)
                    .child(format!("Row {n}"))
                    .into_any_element()
            })),
        );
        // Twelve tiles on one line: it scrolls sideways, its bar along its bottom.
        let scroll_strip = panel("Scroll strip", cx).child(
            ScrollStrip::new("g-strip", &self.strip).children((1..=12).map(|n| {
                div()
                    .flex_none()
                    .pr(px(8.))
                    .pb(px(8.))
                    .child(
                        div()
                            .size(px(40.))
                            .rounded(px(8.))
                            .bg(p.card2)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(p.mute)
                            .child(n.to_string()),
                    )
                    .into_any_element()
            })),
        );
        let qr_code = panel("QR code", cx).child(
            QrCode::new(
                "g-qr",
                "https://hub.example.test/join?invite=7GQ2M9XK4TD0VBHW5ZE8RJNC3FY61PAS",
                "Example invitation code",
            )
            .size(px(192.)),
        );

        let (chosen, closed) = (cx.entity().downgrade(), cx.entity().downgrade());
        let mut documents = Tabs::new("g-tabs", "Documents", self.document)
            .on_choose(move |index, _, cx| {
                chosen
                    .update(cx, |gallery, cx| {
                        gallery.document = index;
                        cx.notify();
                    })
                    .ok();
            })
            .on_close(move |index, _, cx| {
                closed
                    .update(cx, |gallery, cx| {
                        gallery.documents.remove(index);
                        if index < gallery.document || gallery.document >= gallery.documents.len() {
                            gallery.document = gallery.document.saturating_sub(1);
                        }
                        cx.notify();
                    })
                    .ok();
            });
        for (key, name) in &self.documents {
            documents = documents.tab(*key, *name);
            if *key != "home" {
                documents = documents
                    .icon(Icon::File)
                    .closable()
                    .unkept((*key == self.documents[1].0).then(|| "changes not kept".into()));
            }
        }
        let this = cx.entity().downgrade();
        let messages = KeyList::new("g-messages", "Messages", &self.messages, px(150.))
            .chosen(Some(self.message))
            .on_choose(move |index, _, cx| {
                this.update(cx, |gallery, cx| {
                    gallery.message = index;
                    cx.notify();
                })
                .ok();
            })
            .children((0..8).map(|n| {
                ListRow::new(("g-message", n), format!("Message {}", n + 1))
                    .selected(n == self.message)
            }));
        // A letter keeps its number, which is its key: those that come above leave it in place.
        // The field over them moves the choice among those that match what is typed.
        let query = self.letters_search.read(cx).value();
        let found: Rc<Vec<usize>> = Rc::new(
            (0..self.letters)
                .filter(|n| {
                    let name = format!("Letter {}", self.letters - n);
                    fuzzy::find(&query, &name, "").is_some()
                })
                .collect(),
        );
        let (this, count, chosen) = (cx.entity().downgrade(), self.letters, self.letter);
        let clicked = this.clone();
        let search = SearchField::new("g-letters-search", &self.letters_search, "Search letters")
            .placeholder("Search the letters")
            .moves(&self.letters_keys);
        let letters = KeyList::new("g-letters", "Letters", &self.letters_at, px(150.))
            .moved_by(&self.letters_keys)
            .chosen(found.iter().position(|n| *n == chosen))
            .on_choose({
                let found = found.clone();
                move |index, _, cx| {
                    this.update(cx, |gallery, cx| {
                        gallery.letter = found[index];
                        cx.notify();
                    })
                    .ok();
                }
            })
            .uniform_rows(
                found.len(),
                px(36.),
                {
                    let found = found.clone();
                    move |n| (count - found[n]).into()
                },
                move |n, _, _| {
                    let (clicked, n) = (clicked.clone(), found[n]);
                    ListRow::new(("g-letter", count - n), format!("Letter {}", count - n))
                        .selected(n == chosen)
                        .on_click(move |_, _, cx| {
                            clicked
                                .update(cx, |gallery, cx| {
                                    gallery.letter = n;
                                    cx.notify();
                                })
                                .ok();
                        })
                },
            );
        let more_letters = Button::secondary("g-more-letters", "Add 100 letters above").on_click(
            cx.listener(|gallery, _, _, cx| {
                gallery.letters += 100;
                gallery.letter += 100;
                cx.notify();
            }),
        );
        let photographs = self.photographs(cx);
        let tabs_and_lists = panel("Tabs, keys, nothing", cx)
            .w(px(420.))
            .child(documents)
            .child(messages)
            .child(search)
            .child(letters)
            .child(div().flex().child(more_letters))
            .child(photographs)
            .child(self.recipes(cx))
            .child(
                div().h(px(260.)).child(
                    EmptyState::new("g-empty", Icon::File, "No document yet")
                        .line("Write one, or bring one from a folder.")
                        .line("What you write is saved as you go.")
                        .selectable()
                        .action(Button::primary("g-empty-new", "New document"))
                        .action(Button::secondary("g-empty-open", "Open a folder")),
                ),
            );

        // A text that is written where it is read.
        let note = panel("Text in place", cx).child(div().h(px(220.)).child(self.note.clone()));

        // A list of messages beside one of them: the line between them is dragged.
        let this = cx.entity().downgrade();
        let split = Split::new("g-split", "Width of the list", self.split)
            .min(px(100.))
            .max(px(240.))
            .usual(px(150.))
            .pane(
                div()
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children((1..=3).map(|n| format!("Message {n}"))),
            )
            .rest(
                div()
                    .p(px(8.))
                    .text_color(p.mute)
                    .child("See you on Monday."),
            )
            .on_resize(move |change, _, cx| {
                this.update(cx, |gallery, cx| {
                    gallery.split = change.size();
                    cx.notify();
                })
                .ok();
            });
        let split_line = panel("Split line", cx).child(div().h(px(120.)).child(split));
        // The same one above the other.
        let split_line = split_line.child(
            div().h(px(120.)).child(
                Split::new("g-split-stacked", "Height of the summary", px(40.))
                    .sized(SplitPane::Above)
                    .min(px(24.))
                    .max(px(90.))
                    .pane(div().p(px(8.)).child("Summary"))
                    .rest(div().p(px(8.)).child("The message in full.")),
            ),
        );

        // Two versions of a drawing, and the line carried across them.
        let this = cx.entity().downgrade();
        let drawing = |sky, sun, ground| {
            let hill = |left: f32, size: f32| {
                div()
                    .absolute()
                    .left(px(left))
                    .bottom(px(-size / 2.))
                    .size(px(size))
                    .rounded_full()
                    .bg(ground)
            };
            div()
                .size_full()
                .relative()
                .bg(sky)
                .child(
                    div()
                        .absolute()
                        .top(px(18.))
                        .left(px(282.))
                        .size(px(36.))
                        .rounded_full()
                        .bg(sun),
                )
                .child(hill(-30., 190.))
                .child(hill(120., 130.))
                .child(hill(400., 170.))
        };
        let curtain = Curtain::new("g-curtain", "Place of the line", self.curtain)
            .before(drawing(p.card, p.wait, p.mute))
            .after(drawing(p.acc, p.on_acc, p.ok))
            .names("Draft", "Final")
            .on_move(move |change, _, cx| {
                this.update(cx, |gallery, cx| {
                    gallery.curtain = change.share();
                    cx.notify();
                })
                .ok();
            });
        let curtain = panel("Curtain", cx).child(div().h(px(150.)).child(curtain));

        div()
            .size_full()
            .relative()
            .bg(p.bg)
            .text_color(p.text)
            .ui_text()
            .child(
                div()
                    .size_full()
                    .p(px(24.))
                    .flex()
                    .gap(px(28.))
                    .child(
                        div()
                            .w(px(230.))
                            .flex()
                            .flex_col()
                            .gap(px(18.))
                            .child(type_sample)
                            .child(inline_tokens)
                            .child(scroll_area)
                            .child(scroll_strip)
                            .child(qr_code)
                            .child(self.names(cx))
                            .child(self.keeping(cx)),
                    )
                    .child(
                        div()
                            .w(px(300.))
                            .flex()
                            .flex_col()
                            .gap(px(18.))
                            .child(chips)
                            .child(fields)
                            .child(colours)
                            .child(month)
                            .child(colour_rows)
                            .child(machine_marks)
                            .child(self.short_list.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(18.))
                            .child(tree)
                            .child(progress)
                            .child(choices)
                            .child(sliders)
                            .child(buttons),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(self.landscapes(cx))
                            .child(section_label("Cards and rows", cx))
                            .child(place)
                            .child(approval)
                            .child(diff)
                            .child(folds)
                            .child(split_line)
                            .child(note)
                            .child(curtain),
                    )
                    .child(tabs_and_lists),
            )
            .child(self.drawer.clone())
            .child(self.crossed(cx))
    }
}
