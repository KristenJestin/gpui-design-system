//! The components that hold the rules of the window (`docs/reference/gpui.md`, "Rules of the
//! window") on one page, still, so that it can be captured in a headless compositor.
//!
//! ```text
//! cargo run -p gpui-design-system --example components [-- --dialog | --confirm | --question[=<pictures>] | --drawer | --menu] [--bar] [--light]
//! ```
//!
//! `--dialog` opens a form dialog, `--confirm` a confirmation, `--question` a question with several
//! ways out about none, 1, 2, 5 or 20 pictures, `--drawer` a detail drawer, `--menu` a list row's
//! "⋯" menu, `--light` draws the light palette. `--bar` puts a bar of controls along the bottom and
//! the right of the window, which the toasts keep off. Two toasts are said when the window opens, but
//! over a question: a failure, which stays, and a success, which leaves after four seconds.

mod shot;

use std::sync::Arc;

use gpui_design_system::toast::keep_off;
use gpui_design_system::{
    Badge, Block, Button, Card, CheckState, Checkbox, Confirm, Drawer, EmptyLine, Field,
    FilterChip, FilterChips, FontRole, Icon, Icons, ListCard, ListRow, Menu, Modal, PageHeader,
    Question, QuestionPicture, RadioChoices, SearchField, Section, Segmented, Select, SelectOption,
    Subpage, Switch, Toast, ToastStack, Tone, Type, follow_theme, icon, palette, space, text_input,
    toast,
};
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FontWeight, Image, ImageFormat,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, TaskExt as _,
    Window, WindowBounds, WindowOptions, div, px, size,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Page,
    Dialog,
    Confirm,
    Question(usize),
    Drawer,
    Menu,
}

fn main() {
    let mut shown = Shown::Page;
    let mut light = false;
    let mut bar = false;
    for arg in std::env::args().skip(1) {
        shown = match arg.as_str() {
            "--light" => {
                light = true;
                shown
            }
            "--bar" => {
                bar = true;
                shown
            }
            "--dialog" => Shown::Dialog,
            "--confirm" => Shown::Confirm,
            "--question" => Shown::Question(0),
            asks if asks.starts_with("--question=") => {
                Shown::Question(asks["--question=".len()..].parse().unwrap())
            }
            "--drawer" => Shown::Drawer,
            "--menu" => Shown::Menu,
            other => panic!("unknown argument {other}"),
        };
    }
    gpui_kit::application().with_assets(Icons).run(move |cx| {
        gpui_design_system::init(gpui_design_system::Identity::new("Components"), cx);
        if light {
            gpui_design_system::appearance::appear(
                gpui_design_system::Appearance {
                    source: gpui_design_system::Source::Theme("own".into()),
                    shade: gpui_design_system::theme::Shade::Light,
                },
                cx,
            );
        }
        let bounds = Bounds::centered(None, size(px(1400.), px(1000.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            shot::prepare(window, cx);
            cx.new(|cx| Components::new(shown, bar, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

struct Components {
    shown: Shown,
    /// Whether bars of controls are along the bottom and the right.
    bar: bool,
    toasts: Entity<ToastStack>,
    header_menu: Entity<Menu>,
    row_menus: Vec<Entity<Menu>>,
    name: Entity<InputState>,
    when: Entity<InputState>,
    file: Entity<InputState>,
    keeps: bool,
    check: bool,
    ask: usize,
    source: usize,
    tracker: usize,
    find: Entity<InputState>,
    filter: usize,
    ticked: [bool; 3],
    settings: [usize; 3],
    drawer: Entity<Drawer>,
    feature: Option<SharedString>,
    feature_page: Option<Entity<FeaturePage>>,
}

/// A sun over a hill, in a hue and a ratio of its own.
fn photograph(n: usize) -> Arc<Image> {
    let hue = n * 47 % 360;
    let (width, height) = [(640, 480), (300, 450), (800, 300)][n % 3];
    let (x, y, hill) = (width / 3, height / 3, height * 2 / 3);
    let drawing = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">
<rect width="{width}" height="{height}" fill="hsl({hue}, 50%, 74%)"/>
<circle cx="{x}" cy="{y}" r="44" fill="hsl({hue}, 80%, 92%)"/>
<path d="M0 {hill} Q{x} {y} {width} {hill} V{height} H0 Z" fill="hsl({hue}, 40%, 40%)"/>
</svg>"#
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, drawing.into_bytes()))
}

/// A question about `count` pictures: with none and with 5, another way out beside the danger; a
/// name to give to one of 2 and of 5, which is refused, and to all 20 together.
fn question(count: usize) -> Question {
    const NAMES: [&str; 4] = [
        "The sea at dusk",
        "A very long name of a photograph taken by the sea_08",
        "Hills",
        "Harbour, before the rain",
    ];
    let asked = match count {
        2 => Some(0),
        5 => Some(2),
        _ => None,
    };
    let question = Question::new("album-close", "Close the album Summer?")
        .pictures((0..count).map(|n| {
            let name = NAMES[n % NAMES.len()];
            let picture = QuestionPicture::new(n.to_string(), name, photograph(n));
            match asked == Some(n) {
                true => picture.asked(),
                false => picture,
            }
        }))
        .danger("Throw away", |_, _| {})
        .on_cancel(|_, _| {});
    let question = match count {
        0 | 5 => question.other("copy", "Keep as a new album", |_, _| {}),
        _ => question,
    };
    let sentence = "Its last changes are not kept.";
    match count {
        0 | 1 => question.sentence(sentence).action("Keep", |_, _| {}),
        _ => question.named_action(
            if count == 5 { "Sea/dusk" } else { "" },
            |typed, _| {
                let why = typed.contains('/').then(|| "A name has no slash".into());
                ("Keep".into(), why)
            },
            |_, _, _| Ok(()),
        ),
    }
}

/// The page of a feature of the Subpage tile.
struct FeaturePage(SharedString);

impl Render for FeaturePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().h(px(120.)).child(format!("The page of {}", self.0))
    }
}

struct RunDetail;

impl Render for RunDetail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let fact = |key: &'static str, value: &'static str| {
            div()
                .flex()
                .gap(px(16.))
                .text_in(FontRole::Ui, 12.5)
                .child(div().w(px(96.)).text_color(p.faint).child(key))
                .child(div().mono(12.).text_color(p.text).child(value))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .ui_text()
            .text_color(p.text)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pt(px(14.))
                    .pb(px(14.))
                    .pl(px(20.))
                    .pr(px(12.))
                    .border_b_1()
                    .border_color(p.line)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().mono(14.).medium().child("pnpm dev"))
                            .child(
                                div()
                                    .text_in(FontRole::Ui, 12.)
                                    .text_color(p.faint)
                                    .child("Task dev · running for 4m 12s"),
                            ),
                    )
                    .child(Button::secondary("drawer-stop", "Stop").leading(Icon::Close))
                    .child(Button::icon("drawer-close", Icon::Close, "Close (Esc)")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .pt(px(14.))
                    .pb(px(14.))
                    .px(px(20.))
                    .border_b_1()
                    .border_color(p.line)
                    .child(fact("Command", "pnpm dev"))
                    .child(fact("Task", "dev · keeps running"))
                    .child(fact("Where", "fix-login · atlas"))
                    .child(fact("Started", "14:02 · 4m 12s ago")),
            )
            .child(
                div().flex_1().p(px(16.)).child(
                    div()
                        .size_full()
                        .p(px(12.))
                        .rounded(px(8.))
                        .bg(p.field)
                        .border_1()
                        .border_color(p.field_line)
                        .mono(11.5)
                        .text_color(p.mute)
                        .child("> atlas@0.4.0 dev")
                        .child("> vite --port 5173")
                        .child("  VITE v6.0.3  ready in 412 ms")
                        .child("GET /api/items 200 12ms"),
                ),
            )
    }
}

impl Components {
    fn new(shown: Shown, bar: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let toasts = cx.new(ToastStack::new);
        let header_menu = cx.new(|cx| {
            Menu::new("page-more", "More", cx)
                .entry("page-open", "Open in editor", None, |_, _| {})
                .danger("page-remove", "Remove folder…", |_, _| {})
        });
        let row_menus = ["style", "release"]
            .into_iter()
            .map(|name| {
                cx.new(|cx| {
                    Menu::new(format!("{name}-more"), "More", cx)
                        .entry(format!("{name}-edit"), "Edit", None, |_, _| {})
                        .entry(format!("{name}-duplicate"), "Duplicate", None, |_, _| {})
                        .danger(format!("{name}-remove"), "Remove…", |_, _| {})
                })
            })
            .collect::<Vec<_>>();
        let input = |placeholder: &'static str,
                     value: &'static str,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder);
                if !value.is_empty() {
                    state.set_value(value, window, cx);
                }
                state
            })
        };
        let find = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            follow_theme(&mut state, cx);
            state
        });
        let name = input("style", "style", window, cx);
        let when = input("writing code", "", window, cx);
        let file = input("docs/STYLE.md", "docs/STYLE.md", window, cx);
        let content = cx.new(|_| RunDetail);
        let drawer = cx.new(|cx| Drawer::detail("run", content, cx));
        if shown == Shown::Drawer {
            drawer.update(cx, |d, cx| d.show(window, cx));
        }
        if shown == Shown::Menu {
            let menu = row_menus[1].clone();
            cx.defer_in(window, move |_, window, cx| {
                menu.update(cx, |m, cx| m.open(window, cx));
            });
        }
        cx.defer_in(window, move |_, _, cx| {
            // In a small window they would cover the question.
            if matches!(shown, Shown::Question(_)) {
                return;
            }
            toast(
                Toast::failure("The folder was not removed")
                    .detail("4 files are not committed in atlas."),
                cx,
            );
            toast(
                Toast::success("Forges and tracker saved")
                    .detail("The sync reads the mirror for api and web from now on."),
                cx,
            );
        });
        Self {
            shown,
            bar,
            toasts,
            header_menu,
            row_menus,
            name,
            when,
            file,
            keeps: true,
            check: false,
            ask: 0,
            source: 0,
            tracker: 0,
            find,
            filter: 0,
            ticked: [false, true, false],
            settings: [1, 1, 0],
            drawer,
            feature: None,
            feature_page: None,
        }
    }

    fn tile(title: &'static str, cx: &App) -> gpui_kit::Div {
        let p = palette(cx);
        div()
            .w(px(420.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(20.))
            .rounded(px(12.))
            .bg(p.bg)
            .border_1()
            .border_color(p.line)
            .child(
                div()
                    .mono(11.)
                    .medium()
                    .text_color(p.faint)
                    .child(title.to_uppercase()),
            )
    }

    fn kind(label: &'static str, cx: &App) -> gpui_kit::Div {
        let p = palette(cx);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::SM)
            .child(div().w(px(76.)).mono(11.).text_color(p.faint).child(label))
    }

    fn buttons(&self, cx: &App) -> gpui_kit::Div {
        let p = palette(cx);
        let note = |text: &'static str| {
            div()
                .text_in(FontRole::Ui, 12.)
                .text_color(p.faint)
                .child(text)
        };
        Self::tile("Buttons", cx)
            .child(
                Self::kind("primary", cx)
                    .child(Button::primary("b-save", "Save"))
                    .child(Button::primary("b-new", "New item").leading(Icon::Plus))
                    .child(Button::primary("b-create", "Create").disabled(true)),
            )
            .child(
                Self::kind("secondary", cx)
                    .child(Button::secondary("b-folder", "New folder").leading(Icon::Plus))
                    .child(Button::secondary("b-settings", "Settings").leading(Icon::Settings))
                    .child(Button::secondary("b-run", "Run").leading(Icon::Play)),
            )
            .child(
                Self::kind("quiet", cx)
                    .child(Button::quiet("b-cancel", "Cancel"))
                    .child(Button::quiet("b-deny", "Deny"))
                    .child(Button::quiet("b-detect", "Detect again").leading(Icon::Search)),
            )
            .child(
                Self::kind("danger", cx)
                    .child(Button::danger("b-remove", "Remove task"))
                    .child(Button::danger("b-end", "Delete 2 files"))
                    .child(note("only in a confirmation")),
            )
            .child(
                Self::kind("icon", cx)
                    .child(Button::icon("b-more", Icon::More, "More"))
                    .child(Button::icon("b-add", Icon::Plus, "Add an item"))
                    .child(
                        Button::icon("b-bell", Icon::Bell, "Waiting for you")
                            .badge(Badge::count(2)),
                    )
                    .child(note("always a tooltip")),
            )
    }

    fn subpage(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let this = cx.entity().downgrade();
        let mut features = Subpage::new("features", "Features")
            .entry(
                "review",
                Icon::Check,
                "Review",
                "On",
                "Read the changes before they are kept",
            )
            .entry(
                "specs",
                Icon::Text,
                "Specs",
                "Off",
                "Write the spec before building",
            )
            .entry(
                "connections",
                Icon::Plus,
                "Connections",
                "2 on",
                "Reach other services",
            )
            .open(self.feature.as_deref())
            .on_open(move |key, _, cx| {
                this.update(cx, |this, cx| {
                    this.feature_page = key.clone().map(|key| cx.new(|_| FeaturePage(key)));
                    this.feature = key;
                    cx.notify();
                })
                .ok();
            });
        if let Some(page) = &self.feature_page {
            features = features.page(page.clone());
        }
        Self::tile("Subpage", cx).w(px(420.)).child(features)
    }

    fn lists(&self, cx: &App) -> gpui_kit::Div {
        let p = palette(cx);
        Self::tile("List rows", cx)
            .child(
                ListCard::new("skills-list")
                    .row(
                        ListRow::new("style", "style")
                            .leading(icon(Icon::File).text_color(p.faint))
                            .mono()
                            .tag("docs/STYLE.md")
                            .line("The code style: read before writing code")
                            .more(self.row_menus[0].clone()),
                    )
                    .row(
                        ListRow::new("release", "release")
                            .leading(icon(Icon::Text).text_color(p.faint))
                            .mono()
                            .tag("text")
                            .line("How a release is cut")
                            .more(self.row_menus[1].clone()),
                    ),
            )
            .child(
                EmptyLine::new(
                    "commands-empty",
                    Icon::Slash,
                    "No command yet. Start from a template or write your own.",
                )
                .action(Button::secondary("new-command", "New command").leading(Icon::Plus)),
            )
    }

    fn folder(&self, cx: &App) -> gpui_kit::Div {
        let p = palette(cx);
        let line = |glyph: Icon, key: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_h(px(26.))
                .text_in(FontRole::Ui, 12.5)
                .child(
                    div()
                        .w(px(112.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_color(p.faint)
                        .child(icon(glyph).size(px(13.)).text_color(p.faint))
                        .child(key),
                )
                .child(value)
        };
        let mono = |text: &'static str| div().mono(12.).text_color(p.mute).child(text);
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon(Icon::Branch).text_color(p.faint))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("help-pantry-file"),
            )
            .child(div().mono(11.5).text_color(p.faint).child("from main"));
        Self::tile("Card blocks", cx)
            .child(
                Card::new()
                    .id("folder-card")
                    .title(title)
                    .meta("+18 −1")
                    .block(
                        Block::new().child(
                            div()
                                .px(px(14.))
                                .py(px(8.))
                                .flex()
                                .flex_col()
                                .child(line(
                                    Icon::Repository,
                                    "Repository",
                                    mono("pantry  1 ahead · clean").into_any_element(),
                                ))
                                .child(line(
                                    Icon::Branch,
                                    "Pull request",
                                    mono("#17 merged").into_any_element(),
                                ))
                                .child(line(
                                    Icon::Text,
                                    "Ticket",
                                    mono("#9 Help page for the pantry file").into_any_element(),
                                )),
                        ),
                    )
                    // Setup has nothing to show once ready: no block, no second line.
                    .block(Block::new())
                    .block(
                        Block::new().child(
                            ListRow::new("folder-item", "Write the help page")
                                .leading(icon(Icon::File).text_color(p.faint))
                                .meta("1h"),
                        ),
                    ),
            )
            .child(
                div().text_in(FontRole::Ui, 12.5).text_color(p.mute).child(
                    "Three blocks given, one empty: a line only between the two that exist.",
                ),
            )
    }

    fn controls(&mut self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let p = palette(cx);
        let caption = |text: &'static str| div().mono(11.).text_color(p.faint).child(text);
        let this = cx.entity().downgrade();
        let (a, b, c, d) = (this.clone(), this.clone(), this.clone(), this.clone());
        Self::tile("Which control for which choice", cx)
            .w(px(868.))
            .child(
                div()
                    .flex()
                    .gap(px(24.))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(caption("switch"))
                            .child(
                                Switch::new("keeps", self.keeps, "Keeps running")
                                    .hint("A server: listed under Runs until stopped.")
                                    .on_click(move |_, _, cx| {
                                        a.update(cx, |this, cx| {
                                            this.keeps = !this.keeps;
                                            cx.notify();
                                        })
                                        .ok();
                                    }),
                            )
                            .child(
                                Switch::new("check", self.check, "A check")
                                    .hint("Its result is told to whoever ran it.")
                                    .on_click(move |_, _, cx| {
                                        b.update(cx, |this, cx| {
                                            this.check = !this.check;
                                            cx.notify();
                                        })
                                        .ok();
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(caption("segmented"))
                            .child(
                                Segmented::new(
                                    "mode",
                                    "Mode",
                                    [("ask", "Ask"), ("auto", "Auto")],
                                    self.ask,
                                )
                                .on_choose(move |index, _, cx| {
                                    c.update(cx, |this, cx| {
                                        this.ask = index;
                                        cx.notify();
                                    })
                                    .ok();
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(caption("select"))
                            .child(self.tracker_select(cx).fit()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(caption("radio"))
                    .child(self.source_choices(d)),
            )
    }

    /// The controls a list to review is made of: a search, filter chips, a checkbox per row and
    /// for all of them, and a compact select per row whose pill follows its value.
    fn review(&mut self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let p = palette(cx);
        let this = cx.entity().downgrade();
        let (chosen, all) = (this.clone(), this.clone());
        let ticks = self.ticked.iter().filter(|ticked| **ticked).count();
        let overall = match ticks {
            0 => CheckState::Empty,
            3 => CheckState::Checked,
            _ => CheckState::Mixed,
        };
        let rows = ["fetch", "store", "remove"]
            .into_iter()
            .enumerate()
            .map(|(at, name)| {
                let (tick, set) = (this.clone(), this.clone());
                let state = if self.ticked[at] {
                    CheckState::Checked
                } else {
                    CheckState::Empty
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(30.))
                    .child(Checkbox::new(format!("row-{at}"), state, name).on_change(
                        move |to, _, cx| {
                            tick.update(cx, |this, cx| {
                                this.ticked[at] = to == CheckState::Checked;
                                cx.notify();
                            })
                            .ok();
                        },
                    ))
                    .child(div().flex_1().mono(12.).child(name))
                    .child(
                        Select::new(
                            format!("setting-{at}"),
                            [
                                SelectOption::new("hidden", "Hidden")
                                    .line("Never listed.")
                                    .tone(Tone::Outline),
                                SelectOption::new("shown", "Shown")
                                    .line("Always listed.")
                                    .tone(Tone::Ok),
                                SelectOption::new("default", "Default")
                                    .line("Listed when it matches.")
                                    .tone(Tone::Quiet),
                                SelectOption::new("pinned", "Pinned")
                                    .line("Listed first.")
                                    .tone(Tone::Strong),
                            ],
                            self.settings[at],
                        )
                        .compact()
                        .width(px(86.))
                        .on_choose(move |index, _, cx| {
                            set.update(cx, |this, cx| {
                                this.settings[at] = index;
                                cx.notify();
                            })
                            .ok();
                        }),
                    )
            });
        Self::tile("Controls of a list to review", cx)
            .w(px(420.))
            .child(
                SearchField::new("find", &self.find, "Search the items")
                    .placeholder("Search 3 items by name"),
            )
            .child(
                FilterChips::new(
                    "show",
                    "Show",
                    [
                        FilterChip::new("all", "All", 3),
                        FilterChip::new("ticked", "Ticked", ticks),
                        FilterChip::new("none", "Empty", 0),
                    ],
                    self.filter,
                )
                .on_choose(move |index, _, cx| {
                    chosen
                        .update(cx, |this, cx| {
                            this.filter = index;
                            cx.notify();
                        })
                        .ok();
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(p.line)
                    .child(
                        div().h(px(30.)).flex().items_center().child(
                            Checkbox::new("all", overall, "Select all")
                                .labelled()
                                .on_change(move |to, _, cx| {
                                    all.update(cx, |this, cx| {
                                        this.ticked = [to == CheckState::Checked; 3];
                                        cx.notify();
                                    })
                                    .ok();
                                }),
                        ),
                    )
                    .children(rows),
            )
    }

    fn tracker_select(&self, cx: &mut Context<Self>) -> Select {
        let this = cx.entity().downgrade();
        Select::new(
            "tracker",
            [
                SelectOption::new("github", "GitHub issues")
                    .line("Issues of a repository, read with gh"),
                SelectOption::new("jira", "Jira").line("A Jira site, read only"),
                SelectOption::new("none", "None"),
            ],
            self.tracker,
        )
        .on_choose(move |index, _, cx| {
            this.update(cx, |this, cx| {
                this.tracker = index;
                cx.notify();
            })
            .ok();
        })
    }

    fn source_choices(&self, this: gpui_kit::WeakEntity<Self>) -> RadioChoices {
        RadioChoices::new("source", "What it is")
            .choice(
                "file",
                "A file of the folder",
                "Read from where it is used: the local copy when there is one.",
            )
            .leading(Icon::File)
            .choice(
                "text",
                "A text the app keeps",
                "Kept in the app's data folder, never beside the files.",
            )
            .leading(Icon::Text)
            .chosen(self.source)
            .on_choose(move |index, _, cx| {
                this.update(cx, |this, cx| {
                    this.source = index;
                    cx.notify();
                })
                .ok();
            })
    }

    fn page(&self, cx: &App) -> gpui_kit::Div {
        let p = palette(cx);
        let chip = div()
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.line)
            .mono(11.5)
            .text_color(p.mute)
            .child(icon(Icon::Repository).size(px(12.)).text_color(p.faint))
            .child("atlas · main");
        Self::tile("Page header and section", cx)
            .w(px(868.))
            .child(
                PageHeader::new("page", "atlas")
                    .path("~/work/atlas")
                    .action("page-settings", "Settings", Some(Icon::Settings), |_, _| {})
                    .action("page-new-folder", "New folder", Some(Icon::Plus), |_, _| {})
                    .more(self.header_menu.clone())
                    .below(chip),
            )
            .child(
                Section::new("skills", "Skills")
                    .count("1")
                    .sentence(
                        "Texts a helper reads when its task needs them. It sees their names and \
                         one line; it opens one with a tool.",
                    )
                    .action(Button::secondary("add-skill", "Add skill").leading(Icon::Plus)),
            )
    }

    fn input(
        id: &'static str,
        label: &'static str,
        state: &Entity<InputState>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let p = palette(cx);
        let text = text_input(div().id(id).flex_1(), state, label, window, cx);
        div()
            .h(px(34.))
            .px(px(10.))
            .rounded(px(8.))
            .bg(p.field)
            .border_1()
            .border_color(p.field_line)
            .flex()
            .items_center()
            .mono(12.5)
            .child(text.child(Input::new(state)))
    }

    fn dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let source = self.source_choices(this);
        let names = div()
            .flex()
            .gap(px(12.))
            .child(div().flex_1().child(Field::new(
                "skill-name",
                "Name",
                Self::input("skill-name-text", "Name", &self.name, window, cx),
            )))
            .child(
                div().flex_1().child(
                    Field::new(
                        "skill-when",
                        "Read it when",
                        Self::input("skill-when-text", "Read it when", &self.when, window, cx),
                    )
                    .error(Some("Say when it should be read.".into())),
                ),
            );
        Modal::new("skill-modal", "Add a skill")
            .sentence(
                "A text a helper reads when its task needs it. It sees the name and the line; \
                 it opens the skill with a tool.",
            )
            .child(names)
            .child(Field::new("skill-source", "What it is", source))
            .child(
                Field::new(
                    "skill-file",
                    "File",
                    Self::input("skill-file-text", "File", &self.file, window, cx),
                )
                .hint("A path in the folder."),
            )
            .child(Field::new(
                "skill-tracker",
                "Tracker",
                self.tracker_select(cx),
            ))
            .action(Button::primary("skill-add", "Add skill"))
            .on_close(|_, _| {})
            .into_any_element()
    }
}

impl Render for Components {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let overlay: Option<AnyElement> = match self.shown {
            Shown::Dialog => Some(self.dialog(window, cx)),
            Shown::Confirm => Some(
                Confirm::new("command-removal", "Remove the command open-prs?")
                    .sentence("Typing /open-prs in a composer sends it as text from now on.")
                    .action("Remove command")
                    .on_cancel(|_, _| {})
                    .into_any_element(),
            ),
            Shown::Question(count) => Some(question(count).into_any_element()),
            _ => None,
        };
        let controls = self.controls(cx);
        let review = self.review(cx);
        let subpage = self.subpage(cx);
        let taken = px(56.);
        if self.bar {
            keep_off(taken, taken, cx);
        }
        let bars = self.bar.then(|| {
            let bar = div().absolute().bg(p.side).border_color(p.line);
            let bottom = bar
                .left_0()
                .right(taken)
                .bottom_0()
                .h(taken)
                .border_t_1()
                .flex()
                .items_center()
                .px(px(16.))
                .child("A bar of controls");
            let right = div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(taken)
                .bg(p.side)
                .border_l_1()
                .border_color(p.line);
            [bottom, right]
        });
        div()
            .size_full()
            .relative()
            .bg(p.body)
            .text_color(p.text)
            .ui_text()
            .child(
                div()
                    .size_full()
                    .p(px(32.))
                    .flex()
                    .flex_wrap()
                    .content_start()
                    .gap(px(24.))
                    .child(self.buttons(cx))
                    .child(self.lists(cx))
                    .child(subpage)
                    .child(self.folder(cx))
                    .child(self.page(cx))
                    .child(controls)
                    .child(review),
            )
            .children(bars.into_iter().flatten())
            .child(self.drawer.clone())
            .children(overlay)
            .child(self.toasts.clone())
    }
}
