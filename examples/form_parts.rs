//! The parts of a form, on one page: a line of a card with its control, several options or all of
//! them, words that each turn on, several values of one field, a list one adds to, a long text, a
//! folder that is walked through, steps in an order and a bubble held by its button.
//!
//! ```text
//! cargo run --example form_parts [-- --own] [--light]
//! ```
//!
//! The folders are invented and held here, as an application holds what a disk, its own or another
//! computer's, answers. `--own` draws the page in an application's own look (`own_look`).

mod own_look;
mod shot;

use std::collections::BTreeMap;

use gpui_design_system::{
    Align, Block, Button, Card, Field, FieldList, FieldListWords, FolderEvent, FolderPicker,
    FolderPlace, Icon, Icons, Identity, ListPicker, Look, Popover, Reorderable, Select,
    SelectOption, SettingRow, Switch, TextField, Theme, ToggleChips, Tokens, Type, Typeset,
    follow_theme, palette,
};
use gpui_kit::base::input::TextareaState;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, TaskExt as _, Window, WindowBounds, WindowOptions, div, px,
    size,
};

const ALBUMS: [&str; 5] = [
    "Harbour",
    "Garden",
    "Winter light",
    "Everything that was photographed on the way to the lake, and on the way back",
    "Portraits",
];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const GUESTS: [(&str, &str); 4] = [
    ("Ada", "Brings the bread"),
    ("Noor", "Comes after the meal"),
    (
        "The neighbours from the second floor",
        "Five of them, and a dog",
    ),
    ("Tomas", "Needs a chair with a back"),
];

fn main() {
    let (mut light, mut own) = (false, false);
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--light" => light = true,
            "--own" => own = true,
            other => panic!("unknown argument {other}"),
        }
    }
    gpui_kit::application().with_assets(Icons).run(move |cx| {
        let identity = Identity::new("Form parts");
        let (identity, look, tokens) = match own {
            true => (
                identity.themes([Theme::new("own", "Own", own_look::palette)]),
                own_look::look(),
                own_look::tokens(),
            ),
            false => (identity, Look::default(), Tokens::default()),
        };
        gpui_design_system::init_with_tokens(identity, look, Typeset::default(), tokens, cx);
        if light {
            gpui_design_system::appearance::appear(
                gpui_design_system::Appearance {
                    source: gpui_design_system::Source::Theme("own".into()),
                    shade: gpui_design_system::theme::Shade::Light,
                },
                cx,
            );
        }
        let bounds = Bounds::centered(None, size(px(1100.), px(1000.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            shot::prepare(window, cx);
            cx.new(|cx| Page::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}

/// The folders of an invented disk, by path.
type Disk = BTreeMap<String, Vec<String>>;

fn disk() -> Disk {
    [
        ("~", vec!["documents", "music", "pictures"]),
        ("~/documents", vec!["letters"]),
        ("~/documents/letters", vec![]),
        ("~/music", vec![]),
        ("~/pictures", vec!["2025", "2026"]),
        ("~/pictures/2025", vec![]),
        ("~/pictures/2026", vec![]),
    ]
    .into_iter()
    .map(|(path, held)| (path.into(), held.into_iter().map(String::from).collect()))
    .collect()
}

/// What the invented disk answers for `path`.
fn place(disk: &Disk, path: &str) -> Option<FolderPlace> {
    let path = path.trim_end_matches('/');
    let held = disk.get(path)?;
    let mut place = FolderPlace::new(path.to_owned());
    if let Some((up, _)) = path.rsplit_once('/') {
        let name = up
            .rsplit('/')
            .next()
            .unwrap_or(up)
            .replace('~', "your home");
        place = place.up(up.to_owned(), format!("Back to {name}"));
    }
    for name in held {
        place = place.folder(format!("{path}/{name}"), name.clone());
    }
    Some(place)
}

struct Page {
    rings: bool,
    albums: Vec<usize>,
    album_focus: FocusHandle,
    days: [bool; 7],
    addresses: Entity<FieldList>,
    guests: Vec<SharedString>,
    about: Entity<TextareaState>,
    disk: Disk,
    here: String,
    folder: Entity<FolderPicker>,
    steps: Vec<(&'static str, &'static str)>,
    help: Entity<Popover>,
    _asked: Subscription,
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let addresses = cx.new(|cx| {
            let values = ["12 Quay Street", "The summer house"].map(SharedString::from);
            FieldList::new("addresses", "Address", values, window, cx).words(FieldListWords {
                add: "Another address".into(),
                placeholder: "Where it is sent".into(),
                ..FieldListWords::default()
            })
        });
        let about = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let disk = disk();
        let here = String::from("~/pictures");
        let start = place(&disk, &here).unwrap();
        let folder = cx.new(|cx| FolderPicker::new("folder", start, window, cx));
        let asked = cx.subscribe_in(&folder, window, |page, folder, event, window, cx| {
            let path = match event {
                FolderEvent::Open(path) => path.to_string(),
                FolderEvent::Typed(path) => path.to_string(),
                FolderEvent::Make(name) => {
                    let made = format!("{}/{name}", page.here);
                    page.disk
                        .entry(page.here.clone())
                        .or_default()
                        .push(name.to_string());
                    page.disk.insert(made.clone(), Vec::new());
                    made
                }
            };
            if let Some(place) = place(&page.disk, &path) {
                page.here = path.trim_end_matches('/').to_owned();
                folder.update(cx, |folder, cx| folder.show(place, window, cx));
            }
        });
        let help = cx.new(|cx| {
            Popover::new(
                "help",
                |open, toggle, _, _| {
                    let focus = toggle.focus().clone().tab_stop(true);
                    Button::secondary("help-button", "Help me write it")
                        .expanded(open)
                        .track_focus(&focus)
                        .on_click(move |_, window, cx| toggle.call(window, cx))
                        .into_any_element()
                },
                |_, cx| {
                    div()
                        .w(px(300.))
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .text_color(palette(cx).mute)
                        .child(
                            "Say who is invited, where, and what to bring. Three lines are enough.",
                        )
                        .child(
                            div()
                                .flex()
                                .child(Button::secondary("help-write", "Write a first one")),
                        )
                        .into_any_element()
                },
                cx,
            )
            .label("Help")
            .align(Align::Start)
            .held()
        });
        Self {
            rings: true,
            albums: vec![0, 2, 3],
            album_focus: cx.focus_handle(),
            days: [true, true, true, true, true, false, false],
            addresses,
            guests: vec!["Ada".into(), GUESTS[2].0.into()],
            about,
            disk,
            here,
            folder,
            steps: vec![
                ("Soak the beans", "The evening before"),
                ("Light the oven", "Twenty minutes ahead"),
                ("Set the table", "For nine"),
            ],
            help,
            _asked: asked,
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let this = cx.entity().downgrade();
        // Changes the page and draws it again.
        macro_rules! change {
            (|$page:ident $(, $arg:ident)*| $change:expr) => {{
                let this = this.clone();
                move |$($arg,)* _: &mut Window, cx: &mut gpui_kit::App| {
                    this.update(cx, |$page, cx| {
                        $change;
                        cx.notify();
                    })
                    .ok();
                }
            }};
        }
        let albums = Select::several(
            "albums",
            "Every album",
            ALBUMS.iter().enumerate().map(|(n, name)| {
                SelectOption::new(format!("album-{n}"), *name).leading(Icon::Folder)
            }),
            self.albums.clone(),
        )
        .track_focus(&self.album_focus)
        .on_change(change!(|page, chosen| page.albums = chosen));
        let days = DAYS
            .iter()
            .zip(self.days)
            .fold(ToggleChips::new("days", "Days"), |days, (day, on)| {
                days.word(*day, *day, on)
            })
            .on_turn(change!(|page, day, on| page.days[day] = on));
        let guests = ListPicker::new(
            "guests",
            "Guests",
            GUESTS.map(|(name, line)| SelectOption::new(name, name).line(line)),
            self.guests.clone(),
        )
        .adds("Add a guest")
        .none("Nobody yet: the table is set for the house.")
        .on_change(change!(|page, guests| page.guests = guests));
        let steps = self
            .steps
            .iter()
            .fold(Reorderable::new("steps"), |steps, (name, line)| {
                steps.row(*name, SettingRow::new(*name, *name).line(*line))
            })
            .numbered(|place| format!("Step {place}, moved by the arrows"))
            .on_move_row({
                let this = this.clone();
                move |mv, _, cx| {
                    this.update(cx, |page, cx| {
                        let at = page.steps.iter().position(|(name, _)| mv.row == *name);
                        if let Some(at) = at {
                            let step = page.steps.remove(at);
                            page.steps.insert(mv.index, step);
                            cx.notify();
                        }
                    })
                    .ok();
                }
            });
        let rings = self.rings;
        let card = Card::new()
            .id("card")
            .block(
                Block::new().child(
                    SettingRow::new("rings", "Ring when a photograph arrives")
                        .line("Heard on this computer alone, and never at night.")
                        .control(
                            Switch::new("rings-switch", rings, "Ring when a photograph arrives")
                                .unlabelled()
                                .on_click(change!(|page, _event| page.rings = !rings)),
                        ),
                ),
            )
            .block(
                Block::new().child(
                    SettingRow::new("order", "What the table needs before the first guest comes")
                        .control(Button::secondary("order-change", "Change")),
                ),
            );
        let column = || div().flex_1().min_w_0().flex().flex_col().gap(px(24.));
        div()
            .size_full()
            .bg(p.bg)
            .text_color(p.text)
            .ui_text()
            .p(px(24.))
            .flex()
            .items_start()
            .gap(px(32.))
            .child(
                column()
                    .child(card)
                    .child(Field::new("albums-field", "Who sees them", albums))
                    .child(Field::new("days-field", "On", days))
                    .child(Field::new(
                        "addresses-field",
                        "Addresses",
                        self.addresses.clone(),
                    ))
                    .child(Field::new("guests-field", "Guests", guests)),
            )
            .child(
                column()
                    .child(
                        Field::new(
                            "about-field",
                            "The invitation",
                            TextField::long("about", &self.about, "The invitation")
                                .placeholder("Dinner on the quay, the last Friday of the month"),
                        )
                        .optional(),
                    )
                    .child(div().flex().child(self.help.clone()))
                    .child(self.folder.clone())
                    .child(Field::new("steps-field", "In this order", steps)),
            )
    }
}
