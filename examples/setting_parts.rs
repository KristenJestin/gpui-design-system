//! A page of settings: the list of its subjects with the field that finds a line in them, and the
//! cards of the one that is shown: a switch and what it unfolds, a text edited elsewhere, how much of a
//! limit is used, a card with nothing in it yet. The line that is found comes into sight and is lit.
//!
//! ```text
//! cargo run --example setting_parts [-- --find <words>] [--own] [--light]
//! ```
//!
//! `--find` opens the page with these words in the field. `--own` draws it in an application's own
//! look (`own_look`).

mod own_look;
mod shot;

use gpui_design_system::{
    Block, Button, Card, EmptyLine, Excerpt, Icon, Icons, Identity, ListKeys, Lit, Look,
    SearchField, Section, Select, SelectOption, SettingRow, Subject, Subjects, Switch, Theme,
    Tokens, Type, Typeset, Usage, follow_theme, fuzzy, palette,
};
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, TaskExt as _, Window, WindowBounds,
    WindowOptions, div, px, size,
};

/// The subjects: their key, their name, the one they are inside of, and their lines.
const SUBJECTS: [(&str, &str, bool, &[&str]); 5] = [
    (
        "house",
        "The house",
        false,
        &["Who lives here", "The rules of the house", "What is used"],
    ),
    (
        "heating",
        "Heating",
        false,
        &["Heat at set hours", "Warm the bathroom first"],
    ),
    (
        "windows",
        "Open windows",
        true,
        &["Stop when a window is open"],
    ),
    (
        "garden",
        "Garden",
        false,
        &["Water it at dawn", "The tools that are lent"],
    ),
    (
        "guests",
        "Guests, and everyone else who has a key to one of the doors",
        false,
        &["Tell me when the door opens"],
    ),
];
const RULES: &str = "Shoes stay at the door.\nThe last one up closes the shutters, turns the heating \
    down and brings the plants in when it freezes.\nNobody waters the cactus.\nThe key is under \
    the third pot.\nThe third pot is the blue one.";

fn main() {
    let (mut light, mut own, mut find) = (false, false, String::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--light" => light = true,
            "--own" => own = true,
            "--find" => find = args.next().expect("the words to find"),
            other => panic!("unknown argument {other}"),
        }
    }
    gpui_kit::application().with_assets(Icons).run(move |cx| {
        let identity = Identity::new("Setting parts");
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
        let bounds = Bounds::centered(None, size(px(960.), px(760.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            shot::prepare(window, cx);
            cx.new(|cx| Page::new(find, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

struct Page {
    subject: SharedString,
    find: Entity<InputState>,
    keys: ListKeys,
    /// The result the arrows are on.
    at: usize,
    subjects_at: ScrollHandle,
    found_at: ScrollHandle,
    scroll: ScrollHandle,
    /// The line that was found, and how many were before it.
    asked: Option<(&'static str, usize)>,
    searches: usize,
    /// What is on, by its line.
    on: Vec<&'static str>,
    _typed: Subscription,
}

/// A line that was found: its subject's key and name, and the line.
type Found = (&'static str, &'static str, &'static str);

impl Page {
    fn new(find: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        input.update(cx, |input, cx| input.set_value(find, window, cx));
        let typed = cx.subscribe(&input, |page, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                page.at = 0;
                cx.notify();
            }
        });
        Self {
            subject: "house".into(),
            find: input,
            keys: ListKeys::new(),
            at: 0,
            subjects_at: ScrollHandle::new(),
            found_at: ScrollHandle::new(),
            scroll: ScrollHandle::new(),
            asked: None,
            searches: 0,
            on: vec!["Heat at set hours", "Water it at dawn"],
            _typed: typed,
        }
    }

    fn found(&self, cx: &App) -> Vec<Found> {
        let query = self.find.read(cx).value();
        SUBJECTS
            .iter()
            .flat_map(|(key, name, _, lines)| lines.iter().map(|line| (*key, *name, *line)))
            .filter(|(_, name, line)| fuzzy::find(&query, line, name).is_some())
            .collect()
    }

    /// Shows the line that was found, and gives the list of the subjects back.
    fn go(&mut self, (key, _, line): Found, window: &mut Window, cx: &mut Context<Self>) {
        self.subject = key.into();
        self.searches += 1;
        self.asked = Some((line, self.searches));
        self.find
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        if self.find.read(cx).value().trim().is_empty() {
            let is_off = !self.on.contains(&"Stop when a window is open");
            let list = Subjects::new("subjects", "Subjects", &self.subjects_at, px(560.));
            return SUBJECTS
                .iter()
                .fold(list, |list, (key, name, inside, _)| {
                    let list = match *key {
                        "heating" => list.group("Every day"),
                        "guests" => list.group("Now and then"),
                        _ => list,
                    };
                    let subject = Subject::new(*key, *name).leading(Icon::Folder);
                    let subject = match inside {
                        true => subject.inside().off(is_off.then(|| "Off".into())),
                        false => subject,
                    };
                    list.subject(subject)
                })
                .chosen(Some(self.subject.clone()))
                .on_choose(move |key, _, cx| {
                    this.update(cx, |page, cx| {
                        page.subject = key.clone();
                        page.asked = None;
                        cx.notify();
                    })
                    .ok();
                })
                .into_any_element();
        }
        let found = self.found(cx);
        if found.is_empty() {
            return div()
                .px(px(10.))
                .text_color(palette(cx).mute)
                .child("Nothing by that name.")
                .into_any_element();
        }
        let (moved, opens) = (this.clone(), found.clone());
        let list = Subjects::new("found", "Found", &self.found_at, px(560.));
        found
            .iter()
            .enumerate()
            .fold(list, |list, (n, (_, name, line))| {
                list.subject(Subject::new(n.to_string(), *line).line(*name))
            })
            .chosen(Some(self.at.to_string().into()))
            .moved_by(&self.keys)
            .on_choose(move |n, _, cx| {
                moved
                    .update(cx, |page, cx| {
                        page.at = n.parse().unwrap_or_default();
                        cx.notify();
                    })
                    .ok();
            })
            .on_open(move |n, window, cx| {
                let found = n.parse().ok().and_then(|n: usize| opens.get(n).copied());
                if let Some(found) = found {
                    this.update(cx, |page, cx| page.go(found, window, cx)).ok();
                }
            })
            .into_any_element()
    }

    /// The line called `name` of the subject that is shown.
    fn line(&self, name: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let on = self.on.contains(&name);
        let this = cx.entity().downgrade();
        let switch = Switch::new(SharedString::from(format!("{name}-on")), on, name)
            .unlabelled()
            .tab_stop()
            .on_click(move |_, _, cx| {
                this.update(cx, |page, cx| {
                    match page.on.iter().position(|kept| *kept == name) {
                        Some(at) => _ = page.on.remove(at),
                        None => page.on.push(name),
                    }
                    cx.notify();
                })
                .ok();
            });
        let row = SettingRow::new(name, name);
        match name {
            "Who lives here" => EmptyLine::new(
                name,
                Icon::Folder,
                "Nobody yet. Whoever lives here is told when the door opens.",
            )
            .action(Button::secondary("add-one", "Add someone"))
            .in_card()
            .into_any_element(),
            "The rules of the house" => Excerpt::new(name, name, RULES)
                .action(Button::secondary("rules-edit", "Edit"))
                .into_any_element(),
            "What is used" => {
                div()
                    .p(px(14.))
                    .flex()
                    .gap(px(20.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Usage::new("water", "Water, 67 % used", 0.67).back("New on Monday"),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Usage::new("wood", "Wood, 91 % used", 0.91).back("New in November"),
                        ),
                    )
                    .into_any_element()
            }
            "Heat at set hours" => {
                let hours = |id, name, hour: &'static str| {
                    SettingRow::new(id, name).control(
                        Select::new(format!("{id}-hour"), [SelectOption::new("hour", hour)], 0)
                            .width(px(110.)),
                    )
                };
                row.line("It is off the rest of the day.")
                    .control(switch)
                    .unfolds(
                        on,
                        [
                            hours("from", "From", "6:00"),
                            hours("until", "Until", "22:30"),
                        ],
                    )
                    .into_any_element()
            }
            _ => row.control(switch).into_any_element(),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (_, name, _, lines) = SUBJECTS
            .into_iter()
            .find(|(key, ..)| self.subject == *key)
            .unwrap_or(SUBJECTS[0]);
        let cards = lines.iter().map(|line| {
            let request = self
                .asked
                .filter(|(asked, _)| asked == line)
                .map(|(_, n)| n);
            let content = self.line(line, cx);
            let card = Card::new().block(Block::new().child(content));
            Lit::new(SharedString::from(format!("{line}-found")), request, card)
                .scrolled_by(&self.scroll)
        });
        let cards: Vec<_> = cards.collect();
        let first = self.found(cx).get(self.at).copied();
        let field = SearchField::new("find", &self.find, "Find a setting")
            .placeholder("Find a setting")
            .moves(&self.keys);
        div()
            .size_full()
            .bg(p.bg)
            .text_color(p.text)
            .ui_text()
            .flex()
            .child(
                div()
                    .w(px(250.))
                    .flex_none()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .on_key_down(cx.listener(
                        move |page, event: &gpui_kit::KeyDownEvent, window, cx| {
                            let typed = !page.find.read(cx).value().trim().is_empty();
                            if let Some(first) =
                                first.filter(|_| typed && event.keystroke.key == "enter")
                            {
                                cx.stop_propagation();
                                page.go(first, window, cx);
                            }
                        },
                    ))
                    .child(field)
                    .child(self.list(cx)),
            )
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(24.))
                    .child(
                        Section::new("shown", name)
                            .sentence("What is chosen acts at once.")
                            .children(cards),
                    ),
            )
    }
}
