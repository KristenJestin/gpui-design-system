//! What an accessibility client is told of the kit's components, and what it can do to them: each
//! is found by its role and its name, says its state, and answers an action as it does a click.
//! The client is attached to a real window of GPUI's, over a platform of the test's own.
#![cfg(target_os = "linux")]

mod client;

use std::sync::Arc;
use std::time::Duration;

use client::Client;
use gpui_design_system::markdown_field::MarkdownField;
use gpui_design_system::{
    BulkBar, Button, CheckState, Checkbox, Chip, ChipOption, ChipPicker, ChoiceRow, Chosen,
    ColourChange, ColourPicker, ColourRow, Confirm, Curtain, CurtainChange, Day, Disclosure, Dots,
    Drawer, DrawnBlock, Dropdown, EmptyState, Excerpt, Field, FilterChip, FilterChips, FlatRow,
    FooterAction, GridCell, Group, GroupHeading, Icon, KeyList, LabelledLine, ListCard, ListKeys,
    ListPicker, ListRow, Lit, MachineMark, MachineState, Menu, MenuItem, Modal, ModelChoice,
    ModelEntry, ModelPicker, Month, MonthWords, NumberField, Picture, Piece, PointedList,
    PointedRow, Popover, Progress, ProgressRing, QrCode, Question, QuestionPicture, QuoteBlock,
    QuoteChip, RadioChoices, RemovableChip, ReorderGroup, Reorderable, ScrollStrip, SearchField,
    Section, Segmented, Select, SelectOption, SetHere, SettingRow, Slider, Split, SplitChange,
    Stepper, StripHandle, Subject, Subjects, Subpage, Summary, Swatch, Swatches, Switch, Tabs,
    TextField, Toast, ToastStack, ToggleChips, Token, TokenField, TokenLook, TokenText, TreeNode,
    TreeRow, TreeTile, Unfolding, Usage, follow_theme, palette, text_input,
};
use gpui_kit::accesskit::{Action as Asked, ActionData, Live};
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, Hsla, Image, ImageFormat,
    InteractiveElement as _, IntoElement, ParentElement, Render, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled, Toggled, Window, div, hsla, px,
};

/// What the page was told, in order.
type Told = Vec<String>;

type Draw = fn(&Page, &mut Window, &mut Context<Page>) -> Vec<AnyElement>;

/// A page drawn by a function, which the components of a test tell what was done to them.
struct Page {
    draw: Draw,
    told: Told,
    on: bool,
    at: usize,
    tint: Hsla,
    scroll: ScrollHandle,
    input: Entity<InputState>,
    draft: Entity<TokenField>,
    menu: Entity<Menu>,
    toasts: Entity<ToastStack>,
}

impl Page {
    fn new(draw: Draw, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = cx.entity().downgrade();
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        Self {
            draw,
            told: Vec::new(),
            on: false,
            at: 0,
            tint: hsla(0.5, 0.5, 0.5, 1.),
            scroll: ScrollHandle::new(),
            input,
            draft: cx.new(|cx| TokenField::new("draft", window, cx).label("Message")),
            menu: cx.new(|cx| {
                Menu::new("row-menu", "More", cx)
                    .context()
                    .entry("rename", "Rename", Some(Icon::Text), move |_, cx| {
                        page.update(cx, |page, _| page.told.push("rename".into()))
                            .ok();
                    })
                    .entry(
                        "open-folder",
                        "Open the folder",
                        Some(Icon::File),
                        |_, _| {},
                    )
                    .disabled("It has none yet")
                    .switch("mute", "Mute", Some(Icon::Bell), true, |_, _| {})
            }),
            toasts: cx.new(ToastStack::new),
        }
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = (self.draw)(self, window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(content)
            .child(self.toasts.clone())
    }
}

/// A callback that keeps what it is told, `change` applied to the page.
macro_rules! tell {
    ($cx:expr, |$page:ident $(, $arg:ident)*| $change:expr) => {{
        let page = $cx.entity().downgrade();
        move |$($arg,)* _: &mut Window, cx: &mut gpui_kit::App| {
            page.update(cx, |$page, cx| {
                let said: String = $change;
                $page.told.push(said);
                cx.notify();
            })
            .ok();
        }
    }};
}

fn page(draw: Draw) -> (Client, Entity<Page>) {
    Client::attached(move |window, cx| Page::new(draw, window, cx))
}

fn told(client: &Client, page: &Entity<Page>) -> Told {
    client.update(|_, cx| page.read(cx).told.clone())
}

// ── Rows ───────────────────────────────────────────────────────────────────────────────────────

fn rows(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        TreeRow::new("harbor", "Harbor")
            .top()
            .expanded(page.on)
            .on_click(tell!(cx, |_page, _event| "open harbor".into()))
            .on_toggle(tell!(cx, |page, _event| {
                page.on = !page.on;
                "fold harbor".into()
            }))
            .into_any_element(),
        TreeRow::new("pier", "Pier")
            .level(3)
            .selected(true)
            .menu(page.menu.clone())
            .into_any_element(),
        ListCard::new("card")
            .row(
                ListRow::new("lint", "Lint")
                    .line("Runs before a commit")
                    .selected(true)
                    .on_click(tell!(cx, |_page, _event| "open lint".into())),
            )
            .into_any_element(),
    ]
}

#[test]
fn a_tree_row_is_a_tree_item_that_says_its_level_whether_it_is_open_and_selected() {
    let (client, _) = page(rows);
    let harbor = client.find(Role::TreeItem, "Harbor").node;
    assert_eq!(harbor.level(), Some(1));
    assert_eq!(harbor.is_expanded(), Some(false));
    assert_eq!(harbor.is_selected(), Some(false));
    let pier = client.find(Role::TreeItem, "Pier").node;
    assert_eq!(pier.level(), Some(3));
    assert_eq!(pier.is_expanded(), None, "nothing under it to fold");
    assert_eq!(pier.is_selected(), Some(true));
}

#[test]
fn a_client_opens_a_tree_row_and_folds_it_as_a_click_on_the_row_and_on_its_chevron_does() {
    let (client, view) = page(rows);
    client.click(Role::TreeItem, "Harbor");
    let harbor = client.find(Role::TreeItem, "Harbor");
    client.ask(&harbor, Asked::Expand, None);
    let open = client.find(Role::TreeItem, "Harbor");
    assert_eq!(open.node.is_expanded(), Some(true));
    assert!(!open.node.supports_action(Asked::Expand), "it is open");
    client.ask(&open, Asked::Collapse, None);
    client.click(Role::Button, "Unfold Harbor");
    assert_eq!(
        client.find(Role::Button, "Fold Harbor").node.is_expanded(),
        Some(true)
    );
    assert_eq!(
        told(&client, &view),
        ["open harbor", "fold harbor", "fold harbor", "fold harbor"]
    );
}

#[test]
fn a_list_row_is_an_item_of_a_list_whose_click_opens_it() {
    let (client, view) = page(rows);
    let lint = client.find(Role::ListItem, "Lint");
    assert_eq!(lint.node.is_selected(), Some(true));
    client.find(Role::Label, "Runs before a commit");
    assert!(
        client.nodes().iter().any(|n| n.node.role() == Role::List),
        "its card is the list"
    );
    client.click(Role::ListItem, "Lint");
    assert_eq!(told(&client, &view), ["open lint"]);
}

#[test]
fn a_client_opens_the_menu_of_a_row_and_picks_an_entry() {
    let (client, view) = page(rows);
    let pier = client.find(Role::TreeItem, "Pier");
    client.ask(&pier, Asked::ShowContextMenu, None);
    assert!(client.nodes().iter().any(|n| n.node.role() == Role::Menu));
    let folder = client.find(Role::MenuItem, "Open the folder").node;
    assert!(folder.is_disabled());
    assert_eq!(folder.description(), Some("It has none yet"));
    assert_eq!(
        client.find(Role::MenuItemCheckBox, "Mute").node.toggled(),
        Some(Toggled::True)
    );
    client.click(Role::MenuItem, "Rename");
    assert_eq!(told(&client, &view), ["rename"]);
    assert!(
        client.try_find(Role::MenuItem, "Rename").is_none(),
        "closed"
    );
}

// ── Buttons and what is on or off ──────────────────────────────────────────────────────────────

fn controls(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        Button::primary("save", "Save")
            .on_click(tell!(cx, |_page, _event| "save".into()))
            .into_any_element(),
        Button::secondary("send", "Send")
            .disabled(true)
            .on_click(tell!(cx, |_page, _event| "send".into()))
            .into_any_element(),
        Button::icon("bell", Icon::Bell, "News").into_any_element(),
        Button::choice("bold", "Bold", page.on)
            .on_click(tell!(cx, |page, _event| {
                page.on = !page.on;
                "bold".into()
            }))
            .into_any_element(),
        Checkbox::new("all", CheckState::Mixed, "Every row")
            .on_change(tell!(cx, |_page, to| format!("{to:?}")))
            .into_any_element(),
        Switch::new("keep", page.on, "Keep running")
            .hint("After the window closes")
            .on_click(tell!(cx, |page, _event| {
                page.on = !page.on;
                "keep".into()
            }))
            .into_any_element(),
        Switch::new("off", false, "Not here")
            .disabled(true)
            .into_any_element(),
        ChoiceRow::new("tests", "Run the tests")
            .square()
            .chosen(true)
            .into_any_element(),
        Chip::new("branch", Icon::File, "main").into_any_element(),
        Chip::choice("docs", "Docs", true).into_any_element(),
        RemovableChip::new("web", "web")
            .at_rest()
            .on_remove(tell!(cx, |_page, _event| "remove web".into()))
            .into_any_element(),
        Progress::new("copy", 0.4)
            .label("Copying")
            .into_any_element(),
    ]
}

fn held(_: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        Button::secondary("before", "Before")
            .on_hold(tell!(cx, |_page, held| format!("held {held}")))
            .into_any_element(),
        Button::secondary("not-now", "Not now")
            .disabled(true)
            .on_hold(tell!(cx, |_page, held| format!("held {held}")))
            .into_any_element(),
    ]
}

#[test]
fn a_clients_click_holds_a_button_and_the_next_one_lets_go() {
    let (client, page) = page(held);
    let toggled = || client.find(Role::Button, "Before").node.toggled();
    assert_eq!(toggled(), Some(Toggled::False));
    client.click(Role::Button, "Before");
    assert_eq!(told(&client, &page), ["held true"]);
    assert_eq!(toggled(), Some(Toggled::True));
    client.click(Role::Button, "Before");
    assert_eq!(told(&client, &page), ["held true", "held false"]);
    assert_eq!(toggled(), Some(Toggled::False));
    let off = client.find(Role::Button, "Not now");
    assert!(off.node.is_disabled());
    assert!(!off.node.supports_action(Asked::Click));
}

#[test]
fn a_button_says_whether_it_is_disabled_and_a_toggle_whether_it_is_pressed() {
    let (client, view) = page(controls);
    let save = client.find(Role::Button, "Save").node;
    assert!(!save.is_disabled());
    assert_eq!(save.toggled(), None, "it is no toggle");
    let send = client.find(Role::Button, "Send").node;
    assert!(send.is_disabled());
    assert!(!send.supports_action(Asked::Click), "and takes no click");
    client.find(Role::Button, "News");
    client.click(Role::Button, "Save");
    client.click(Role::Button, "Bold");
    assert_eq!(
        client.find(Role::Button, "Bold").node.toggled(),
        Some(Toggled::True)
    );
    assert_eq!(told(&client, &view), ["save", "bold"]);
}

#[test]
fn a_checkbox_and_a_switch_say_their_state_and_a_client_turns_them() {
    let (client, view) = page(controls);
    let all = client.find(Role::CheckBox, "Every row").node;
    assert_eq!(all.toggled(), Some(Toggled::Mixed));
    client.click(Role::CheckBox, "Every row");
    let keep = client.find(Role::Switch, "Keep running").node;
    assert_eq!(keep.toggled(), Some(Toggled::False));
    client.click(Role::Switch, "Keep running");
    let keep = client.find(Role::Switch, "Keep running").node;
    assert_eq!(keep.toggled(), Some(Toggled::True));
    assert!(client.find(Role::Switch, "Not here").node.is_disabled());
    client.find(Role::Label, "After the window closes");
    assert_eq!(
        client.find(Role::CheckBox, "Run the tests").node.toggled(),
        Some(Toggled::True)
    );
    assert_eq!(told(&client, &view), ["Checked", "keep"]);
}

#[test]
fn a_chip_is_a_text_a_toggle_or_an_item_with_its_remove_button() {
    let (client, view) = page(controls);
    client.find(Role::Label, "main");
    assert_eq!(
        client.find(Role::Button, "Docs").node.toggled(),
        Some(Toggled::True)
    );
    client.find(Role::ListItem, "web");
    client.click(Role::Button, "Remove web");
    assert_eq!(told(&client, &view), ["remove web"]);
}

#[test]
fn a_bar_says_how_far_it_is() {
    let (client, _) = page(controls);
    let copy = client.find(Role::ProgressIndicator, "Copying").node;
    assert_eq!(copy.numeric_value(), Some(40.));
    assert_eq!(copy.max_numeric_value(), Some(100.));
}

#[test]
fn words_drawn_in_a_control_are_not_told_twice() {
    let (client, _) = page(controls);
    assert!(client.try_find(Role::Label, "Keep running").is_none());
}

// ── One of a set ───────────────────────────────────────────────────────────────────────────────

fn sets(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        RadioChoices::new("start", "Start from")
            .choice("empty", "Nothing", "An empty folder")
            .choice("copy", "A copy", "What is there now")
            .chosen(page.at)
            .on_choose(tell!(cx, |page, at| {
                page.at = at;
                format!("start {at}")
            }))
            .into_any_element(),
        Segmented::new("size", "Size", [("s", "Small"), ("l", "Large")], page.at)
            .on_choose(tell!(cx, |page, at| {
                page.at = at;
                format!("size {at}")
            }))
            .into_any_element(),
        Tabs::new("pages", "Pages", page.at)
            .tab("one", "First")
            .tab("two", "Second")
            .on_choose(tell!(cx, |page, at| {
                page.at = at;
                format!("page {at}")
            }))
            .into_any_element(),
        FilterChips::new(
            "show",
            "Show",
            [
                FilterChip::new("all", "All", 3),
                FilterChip::new("open", "Open", 1),
            ],
            page.at,
        )
        .on_choose(tell!(cx, |page, at| {
            page.at = at;
            format!("show {at}")
        }))
        .into_any_element(),
        Swatches::new("ink", "Ink")
            .swatch(Swatch::new("red", "Red", hsla(0., 1., 0.5, 1.)))
            .swatch(Swatch::new("blue", "Blue", hsla(0.6, 1., 0.5, 1.)))
            .chosen(page.at)
            .on_choose(tell!(cx, |page, at| {
                page.at = at;
                format!("ink {at}")
            }))
            .into_any_element(),
        Month::new(
            "day",
            "Day",
            MonthWords::new(
                |year, month| format!("{month}/{year}").into(),
                |day| format!("Day {}", day.day()).into(),
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(Into::into),
                "Before",
                "After",
            ),
            Day::new(2027, 1, page.at as u8 + 1),
        )
        .on_choose(tell!(cx, |page, day| {
            page.at = usize::from(day.day()) - 1;
            format!("day {}", page.at)
        }))
        .into_any_element(),
    ]
}

#[test]
fn one_of_a_set_says_whether_it_is_the_chosen_one_and_a_client_chooses_it() {
    for (role, first, second, said) in [
        (Role::RadioButton, "Nothing", "A copy", "start 1"),
        (Role::RadioButton, "Small", "Large", "size 1"),
        (Role::Tab, "First", "Second", "page 1"),
        (Role::RadioButton, "All 3", "Open 1", "show 1"),
        (Role::RadioButton, "Red", "Blue", "ink 1"),
        (Role::RadioButton, "Day 1", "Day 2", "day 1"),
    ] {
        let (client, view) = page(sets);
        assert_eq!(client.find(role, first).node.is_selected(), Some(true));
        assert_eq!(client.find(role, second).node.is_selected(), Some(false));
        client.click(role, second);
        let chosen = client.find(role, second).node;
        assert_eq!(chosen.is_selected(), Some(true), "{second}");
        if role == Role::RadioButton {
            assert_eq!(chosen.toggled(), Some(Toggled::True), "{second}");
        }
        assert_eq!(told(&client, &view), [said]);
    }
}

#[test]
fn a_set_says_what_it_is_about() {
    let (client, _) = page(sets);
    for name in ["Start from", "Size", "Show", "Ink", "Day"] {
        client.find(Role::RadioGroup, name);
    }
    client.find(Role::TabList, "Pages");
}

// ── What opens and folds ───────────────────────────────────────────────────────────────────────

fn folds(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let turn = |cx: &mut Context<Page>, name: &'static str| {
        tell!(cx, |page, to| {
            page.on = to;
            format!("{name} {to}")
        })
    };
    vec![
        Disclosure::new("notes", "Notes", page.on)
            .on_toggle(turn(cx, "notes"))
            .into_any_element(),
        Group::new("kept", "Kept", 2)
            .open(page.on)
            .on_toggle(turn(cx, "kept"))
            .into_any_element(),
        Unfolding::new("step", page.on)
            .label("Step 1")
            .line("The first step")
            .on_toggle(turn(cx, "step"))
            .into_any_element(),
        Summary::new("rest", "The rest", page.on)
            .on_toggle(turn(cx, "rest"))
            .into_any_element(),
        QuoteChip::new("quote", "Which port?")
            .open(page.on)
            .on_toggle(turn(cx, "quote"))
            .into_any_element(),
    ]
}

#[test]
fn what_unfolds_says_whether_it_is_open_and_a_client_opens_and_folds_it() {
    for (name, said) in [
        ("Notes", "notes"),
        ("Kept", "kept"),
        ("Step 1", "step"),
        ("The rest", "rest"),
        ("Quote: Which port?", "quote"),
    ] {
        let (client, view) = page(folds);
        let line = client.find(Role::Button, name);
        assert_eq!(line.node.is_expanded(), Some(false), "{name}");
        client.ask(&line, Asked::Expand, None);
        let line = client.find(Role::Button, name);
        assert_eq!(line.node.is_expanded(), Some(true), "{name}");
        client.ask(&line, Asked::Collapse, None);
        client.click(Role::Button, name);
        assert_eq!(
            told(&client, &view),
            [
                format!("{said} true"),
                format!("{said} false"),
                format!("{said} true")
            ]
        );
    }
}

fn lists(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        Field::new(
            "mode",
            "Mode",
            Select::new(
                "mode-select",
                [
                    SelectOption::new("ask", "Ask"),
                    SelectOption::new("auto", "Auto"),
                ],
                page.at,
            )
            .on_choose(tell!(cx, |page, at| {
                page.at = at;
                format!("mode {at}")
            })),
        )
        .into_any_element(),
        Select::new("fixed", [SelectOption::new("only", "Only one")], 0)
            .disabled(true)
            .into_any_element(),
        Dropdown::new("from", "From main")
            .open(page.on)
            .item(
                MenuItem::new("from-main", "main")
                    .checked(true)
                    .on_click(|_, _| {}),
            )
            .on_toggle(tell!(cx, |page| {
                page.on = !page.on;
                "from".into()
            }))
            .into_any_element(),
    ]
}

#[test]
fn a_select_is_a_combo_box_whose_options_a_client_opens_and_chooses() {
    let (client, view) = page(lists);
    client.find(Role::Group, "Mode");
    assert!(client.find(Role::ComboBox, "Only one").node.is_disabled());
    let mode = client.find(Role::ComboBox, "Ask");
    assert_eq!(mode.node.is_expanded(), Some(false));
    client.ask(&mode, Asked::Expand, None);
    assert_eq!(
        client.find(Role::ComboBox, "Ask").node.is_expanded(),
        Some(true)
    );
    assert_eq!(client.focused(), (Role::ComboBox, "Ask".into()));
    assert!(
        client
            .nodes()
            .iter()
            .any(|n| n.node.role() == Role::ListBox)
    );
    let ask = client.find(Role::ListBoxOption, "Ask").node;
    assert_eq!(ask.is_selected(), Some(true));
    client.click(Role::ListBoxOption, "Auto");
    assert_eq!(told(&client, &view), ["mode 1"]);
    client.find(Role::ComboBox, "Auto");
}

fn pictured(_: &Page, _: &mut Window, _: &mut Context<Page>) -> Vec<AnyElement> {
    let cover = || {
        Picture::new("cover", |side, _, _| {
            let named = div().id("cover").role(Role::Image).aria_label("The sea");
            named.size(side)
        })
    };
    let options = [
        SelectOption::new("sea", "The sea").picture(cover()),
        SelectOption::new("hills", "Hills"),
    ];
    vec![Select::new("album", options, 0).into_any_element()]
}

#[test]
fn a_name_with_a_picture_is_said_once() {
    let (client, _) = page(pictured);
    let said = || {
        let nodes = client.nodes();
        let named = nodes.iter().filter(|found| found.name == "The sea");
        named.map(|found| found.node.role()).collect::<Vec<_>>()
    };
    assert_eq!(said(), [Role::ComboBox]);
    client.click(Role::ComboBox, "The sea");
    assert_eq!(said(), [Role::ComboBox, Role::ListBoxOption]);
}

#[test]
fn a_dropdown_is_a_button_that_opens_a_menu() {
    let (client, _) = page(lists);
    let from = client.find(Role::Button, "From main");
    assert_eq!(from.node.is_expanded(), Some(false));
    client.click(Role::Button, "From main");
    assert_eq!(
        client.find(Role::Button, "From main").node.is_expanded(),
        Some(true)
    );
    assert_eq!(
        client.find(Role::MenuItemRadio, "main").node.toggled(),
        Some(Toggled::True)
    );
}

// ── Texts ──────────────────────────────────────────────────────────────────────────────────────

fn fields(page: &Page, window: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let text = text_input(div().id("name-text"), &page.input, "Name", window, cx)
        .child(Input::new(&page.input));
    vec![
        Section::new("about", "About you").into_any_element(),
        Field::new("name", "Name", text)
            .hint("Shown to others")
            .error(Some("It is taken".into()))
            .into_any_element(),
        page.draft.clone().into_any_element(),
    ]
}

fn value(text: &str) -> Option<ActionData> {
    Some(ActionData::Value(text.into()))
}

#[test]
fn a_text_field_says_its_text_as_it_changes_and_a_client_sets_it() {
    let (client, view) = page(fields);
    let input = client.update(|_, cx| view.read(cx).input.clone());
    client.update(|window, cx| {
        input.update(cx, |input, cx| input.replace("Ada", window, cx));
    });
    client.settle();
    let name = client.find(Role::TextInput, "Name");
    assert_eq!(name.node.value(), Some("Ada"));
    client.ask(&name, Asked::SetValue, value("Grace"));
    assert_eq!(
        client.find(Role::TextInput, "Name").node.value(),
        Some("Grace")
    );
    let text = client.update(|_, cx| input.read(cx).value());
    assert_eq!(text.as_ref(), "Grace");
    client.find(Role::Group, "Name");
    client.find(Role::Label, "Shown to others");
    client.find(Role::Alert, "It is taken");
    client.find(Role::Heading, "About you");
}

#[test]
fn a_client_gives_a_text_field_the_focus_and_is_told_it_has_it() {
    let (client, view) = page(fields);
    let name = client.find(Role::TextInput, "Name");
    client.ask(&name, Asked::Focus, None);
    assert_eq!(client.focused(), (Role::TextInput, "Name".into()));
    let input = client.update(|_, cx| view.read(cx).input.clone());
    client.update(|window, cx| {
        use gpui_kit::Focusable as _;
        assert!(input.focus_handle(cx).is_focused(window));
    });
}

#[test]
fn a_token_field_is_a_multi_line_text_input_whose_text_a_client_sets() {
    let (client, view) = page(fields);
    let draft = client.update(|_, cx| view.read(cx).draft.clone());
    client.update(|window, cx| {
        draft.update(cx, |draft, cx| {
            let picture = Token::new("picture", TokenLook::new("Image 1").removable());
            draft
                .set_value(
                    [Piece::Text("See ".into()), Piece::Token(picture)],
                    window,
                    cx,
                )
                .unwrap();
        })
    });
    client.settle();
    let field = client.find(Role::MultilineTextInput, "Message");
    assert_eq!(field.node.value(), Some("See Image 1"));
    client.find(Role::Button, "Remove Image 1");
    client.ask(&field, Asked::SetValue, value("Ready\nto go"));
    let field = client.find(Role::MultilineTextInput, "Message");
    assert_eq!(field.node.value(), Some("Ready\nto go"));
    let lines: Vec<_> = client
        .nodes()
        .iter()
        .filter(|found| found.node.role() == Role::TextRun)
        .filter_map(|found| found.node.value().map(str::to_owned))
        .collect();
    assert_eq!(
        lines,
        ["", "Ready\n", "to go"],
        "the name's own empty line, then the message's: what a client on Linux reads"
    );
    let pieces = client.update(|_, cx| draft.read(cx).value(cx));
    assert_eq!(pieces, [Piece::Text("Ready\nto go".into())]);
}

fn read(page: &Page, _: &mut Window, _: &mut Context<Page>) -> Vec<AnyElement> {
    let token = Token::new("picture", TokenLook::new("Image 1"));
    vec![
        SearchField::new("find", &page.input, "Search the rows").into_any_element(),
        TokenText::new(
            "sent",
            [Piece::Text("Look at ".into()), Piece::Token(token)],
        )
        .on_token_click(|_, _, _| {})
        .into_any_element(),
    ]
}

#[test]
fn a_search_field_is_a_text_input_and_a_text_with_tokens_is_read_whole() {
    let (client, _) = page(read);
    let find = client.find(Role::TextInput, "Search the rows");
    client.ask(&find, Asked::SetValue, value("lint"));
    client.click(Role::Button, "Clear");
    let find = client.find(Role::TextInput, "Search the rows");
    assert_eq!(find.node.value(), Some(""));
    client.find(Role::Label, "Look at Image 1");
    client.find(Role::Button, "Image 1");
}

// ── What comes over the page ───────────────────────────────────────────────────────────────────

fn dialogs(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        Modal::new("folder", "New folder")
            .open(page.at == 1)
            .sentence("It is made at once.")
            .on_close(tell!(cx, |page| {
                page.at = 0;
                "close".into()
            }))
            .into_any_element(),
        Confirm::new("remove", "Remove it?")
            .open(page.at == 2)
            .action("Remove")
            .on_confirm(tell!(cx, |page| {
                page.at = 0;
                "remove".into()
            }))
            .into_any_element(),
    ]
}

fn show(client: &Client, page: &Entity<Page>, at: usize) {
    client.update(|_, cx| {
        page.update(cx, |page, cx| {
            page.at = at;
            cx.notify();
        })
    });
    client.settle();
}

#[test]
fn a_dialog_says_its_title_and_a_confirmation_that_it_is_an_alert() {
    let (client, view) = page(dialogs);
    assert!(client.try_find(Role::Dialog, "New folder").is_none());
    show(&client, &view, 1);
    assert!(client.find(Role::Dialog, "New folder").node.is_modal());
    client.find(Role::Heading, "New folder");
    client.find(Role::Label, "It is made at once.");
    client.click(Role::Button, "Cancel");
    assert!(client.try_find(Role::Dialog, "New folder").is_none());
    show(&client, &view, 2);
    client.find(Role::AlertDialog, "Remove it?");
    assert_eq!(client.focused(), (Role::AlertDialog, "Remove it?".into()));
    client.click(Role::Button, "Remove");
    assert_eq!(told(&client, &view), ["close", "remove"]);
}

fn question(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    // One that never comes: the window of the client has nowhere to paint it.
    let picture = || Arc::new(Image::from_bytes(ImageFormat::Png, Vec::new()));
    vec![
        Question::new("leave", "Close the album?")
            .open(page.at == 1)
            .sentence("Two pictures are not kept.")
            .pictures([
                QuestionPicture::new("new", "Not named yet", picture()).asked(),
                QuestionPicture::new("sea", "The sea at dusk", picture()),
            ])
            .named_action(
                "",
                |typed, _| {
                    let why = typed.contains('/').then(|| "A name has no slash".into());
                    ("Keep".into(), why)
                },
                |_, _, _| Ok(()),
            )
            .danger("Throw away", tell!(cx, |_page| "throw".into()))
            .into_any_element(),
    ]
}

#[test]
fn a_screen_reader_hears_the_question_and_what_it_is_about() {
    let (client, view) = page(question);
    show(&client, &view, 1);
    let dialog = client.find(Role::AlertDialog, "Close the album?");
    assert!(dialog.node.is_modal());
    client.find(Role::Heading, "Close the album?");
    client.find(Role::Label, "Two pictures are not kept.");
    client.find(Role::Image, "Not named yet");
    client.find(Role::Image, "The sea at dusk");
    let twice = client.try_find(Role::Label, "The sea at dusk");
    assert!(twice.is_none(), "the name under it is the picture's");
    assert_eq!(client.focused(), (Role::TextInput, "Name".into()));
    client.find(Role::Status, "“Keep” needs a name.");
    assert!(client.find(Role::Button, "Keep").node.is_disabled());
    client.ask(
        &client.find(Role::TextInput, "Name"),
        Asked::SetValue,
        value("a/b"),
    );
    client.settle();
    client.find(Role::Alert, "A name has no slash");
    client.find(Role::Button, "Cancel");
    client.click(Role::Button, "Throw away");
    assert_eq!(told(&client, &view), ["throw"]);
}

#[test]
fn a_toast_is_read_out_as_it_comes_and_a_client_dismisses_it() {
    let (client, view) = page(dialogs);
    let toasts = client.update(|_, cx| view.read(cx).toasts.clone());
    client.update(|_, cx| {
        toasts.update(cx, |toasts, cx| {
            toasts.push(Toast::failure("Not saved").detail("The disk is full"), cx);
            toasts.push(Toast::notice("A new version"), cx);
        })
    });
    client.settle();
    let failure = client.find(Role::Alert, "Not saved The disk is full").node;
    assert_eq!(failure.live(), Some(Live::Assertive));
    let notice = client.find(Role::Status, "A new version").node;
    assert_eq!(notice.live(), Some(Live::Polite));
    let dismiss = client
        .nodes()
        .into_iter()
        .find(|found| found.name == "Dismiss")
        .expect("its button");
    client.ask(&dismiss, Asked::Click, None);
    assert_eq!(
        client
            .nodes()
            .iter()
            .filter(|found| found.name == "Dismiss")
            .count(),
        1
    );
}

struct WithPopover(Entity<Popover>);

impl Render for WithPopover {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p(px(40.)).child(self.0.clone())
    }
}

#[test]
fn a_popover_is_a_dialog_named_by_its_owner_that_takes_the_focus() {
    let (client, _) = Client::attached(|_, cx| {
        WithPopover(cx.new(|cx| {
            Popover::new(
                "news",
                |open, toggle, _, _| {
                    Button::icon("news-button", Icon::Bell, "News")
                        .expanded(open)
                        .track_focus(toggle.focus())
                        .on_click(move |_, window, cx| toggle.call(window, cx))
                        .into_any_element()
                },
                |_, _| div().child("Nothing new").into_any_element(),
                cx,
            )
            .label("What is new")
        }))
    });
    client.click(Role::Button, "News");
    client.find(Role::Dialog, "What is new");
    assert_eq!(client.focused(), (Role::Dialog, "What is new".into()));
    assert_eq!(
        client.find(Role::Button, "News").node.is_expanded(),
        Some(true)
    );
}

fn pointed(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let rows = [
        PointedRow::new("dawn", "Dawn").line("At six"),
        PointedRow::new("noon", "Noon"),
        PointedRow::new("dusk", "Dusk"),
    ];
    let list = PointedList::new("hours", "Hours", rows, |open, toggle, _, _| {
        Button::secondary("hour", "Hour")
            .expanded(open)
            .track_focus(toggle.focus())
            .on_click(move |_, window, cx| toggle.call(window, cx))
            .into_any_element()
    })
    .current(Some(page.at))
    .on_change(tell!(cx, |_page, pointing| format!("{pointing:?}")));
    vec![list.into_any_element()]
}

#[test]
fn a_pointed_list_is_a_named_list_box_that_says_its_current_row_and_the_one_pointed_at() {
    use gpui_kit::test::TestWindowExt as _;
    let (client, view) = page(pointed);
    client.click(Role::Button, "Hour");
    let hour = client.find(Role::Button, "Hour").node;
    assert_eq!(hour.is_expanded(), Some(true));
    client.find(Role::Dialog, "Hours");
    let roles = client.nodes();
    assert!(roles.iter().any(|found| found.node.role() == Role::ListBox));
    let dawn = client.find(Role::ListBoxOption, "Dawn").node;
    assert_eq!(dawn.toggled(), Some(Toggled::True));
    assert_eq!(dawn.description(), Some("At six"));
    assert_eq!(client.focused(), (Role::ListBoxOption, "Dawn".into()));

    client.update(|window, cx| window.press("down", cx));
    client.settle();
    assert_eq!(client.focused(), (Role::ListBoxOption, "Noon".into()));
    let noon = client.find(Role::ListBoxOption, "Noon").node;
    assert_eq!(noon.is_selected(), Some(true));
    assert_eq!(noon.toggled(), Some(Toggled::False));

    client.click(Role::ListBoxOption, "Dusk");
    assert_eq!(told(&client, &view), ["At(1)", "Chosen(2)"]);
    assert!(client.try_find(Role::Dialog, "Hours").is_none());
}

fn pickers(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        ColourPicker::new("tint", page.tint)
            .on_pick(tell!(cx, |page, tint| {
                page.tint = tint;
                "tint".into()
            }))
            .into_any_element(),
        ChipPicker::new(
            "needs",
            "Needs",
            &page.input,
            [ChipOption::new("db", "db"), ChipOption::new("web", "web")],
            ["web".into()],
        )
        .into_any_element(),
    ]
}

#[test]
fn a_colour_is_read_and_its_hex_set_and_a_picker_s_chips_are_a_list() {
    let (client, _) = page(pickers);
    client.find(Role::Slider, "Hue");
    let hex = client.find(Role::TextInput, "Hex");
    client.ask(&hex, Asked::SetValue, value("#ff0000"));
    client.find(Role::ColorWell, "#ff0000");
    assert_eq!(
        client.find(Role::Slider, "Hue").node.value(),
        Some("0°"),
        "the picker took the colour"
    );
    client.find(Role::List, "Needs");
    client.find(Role::ListItem, "web");
    let needs = client.find(Role::TextInput, "Needs");
    client.ask(&needs, Asked::Focus, None);
    client.find(Role::MenuItem, "db");
}

fn colours(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        ColourRow::new("label", "Label", page.tint, page.on)
            .on_toggle(tell!(cx, |page, open| {
                page.on = open;
                format!("open {open}")
            }))
            .on_change(tell!(cx, |page, change| {
                page.tint = change.value();
                match change {
                    ColourChange::Changing(_) => "changing".into(),
                    ColourChange::Done(_) => "done".into(),
                    ColourChange::Cancelled(_) => "cancelled".into(),
                }
            }))
            .into_any_element(),
        ColourRow::new("others", "Others", page.tint, false)
            .mixed("Mixed")
            .into_any_element(),
    ]
}

#[test]
fn a_colour_row_says_its_value_whether_it_is_unfolded_and_mixed() {
    let (client, view) = page(colours);
    let row = || client.find(Role::Button, "Label");
    assert_eq!(row().node.value(), Some("#40bfbf"));
    assert_eq!(row().node.is_expanded(), Some(false));
    let others = client.find(Role::Button, "Others");
    assert_eq!(others.node.value(), Some("Mixed"));

    client.ask(&row(), Asked::Expand, None);
    assert_eq!(row().node.is_expanded(), Some(true));
    client.find(Role::Slider, "Saturation and brightness");
    let hex = client.find(Role::TextInput, "Hex");
    client.ask(&hex, Asked::SetValue, value("#ff0000"));
    assert_eq!(row().node.value(), Some("#ff0000"));
    client.ask(&row(), Asked::Collapse, None);
    assert_eq!(row().node.is_expanded(), Some(false));
    assert_eq!(
        told(&client, &view),
        ["open true", "changing", "done", "open false"]
    );
}

#[test]
fn a_strip_says_what_it_is_and_its_name() {
    fn strips(_: &Page, _: &mut Window, _: &mut Context<Page>) -> Vec<AnyElement> {
        let tile = |id: &'static str, name: &'static str| {
            div()
                .id(id)
                .role(Role::ListItem)
                .aria_label(name)
                .flex_none()
                .size(px(40.))
        };
        vec![
            ScrollStrip::new("files", &StripHandle::default())
                .role(Role::List, "Files")
                .child(tile("map", "Map"))
                .into_any_element(),
            ScrollStrip::new("silent", &StripHandle::default())
                .child(tile("chart", "Chart"))
                .into_any_element(),
        ]
    }
    let (client, _) = page(strips);
    client.find(Role::List, "Files");
    client.find(Role::ListItem, "Map");
    client.find(Role::ListItem, "Chart");
    let lists = client.nodes();
    let lists = lists.iter().filter(|found| found.node.role() == Role::List);
    assert_eq!(lists.count(), 1, "nothing unless said");
}

// ── A click is the element's own, wherever it is ───────────────────────────────────────────────

fn long(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let options = (0..30).map(|n| SelectOption::new(format!("o{n}"), format!("Option {n}")));
    let rows = (0..12).map(|n| {
        ListRow::new(format!("row-{n}"), format!("Row {n}"))
            .on_click(tell!(cx, |_page, _event| format!("row {n}")))
    });
    vec![
        ListCard::new("rows")
            .scrolling(&page.scroll, px(120.))
            .rows(rows)
            .into_any_element(),
        // Tall and wide, so that whatever is pressed below the rows is this button.
        div()
            .h(px(30.))
            .flex()
            .child(
                Button::primary("footer", "Footer")
                    .full_width()
                    .on_click(tell!(cx, |_page, _event| "footer".into())),
            )
            .into_any_element(),
        Select::new("many", options, page.at)
            .on_choose(tell!(cx, |page, at| {
                page.at = at;
                format!("option {at}")
            }))
            .into_any_element(),
    ]
}

#[test]
fn a_click_on_an_option_below_the_fold_of_a_select_chooses_it() {
    let (client, view) = page(long);
    client.click(Role::ComboBox, "Option 0");
    client.click(Role::ListBoxOption, "Option 29");
    assert_eq!(told(&client, &view), ["option 29"]);
}

#[test]
fn a_click_on_a_row_scrolled_out_of_its_list_is_the_row_s_not_the_button_s_drawn_there() {
    // The third row's middle is under the list's edge, where the button is drawn.
    for n in [2, 3, 11] {
        let (client, view) = page(long);
        client.click(Role::ListItem, &format!("Row {n}"));
        assert_eq!(told(&client, &view), [format!("row {n}")]);
    }
}

fn behind(page: &Page, window: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let inside = text_input(div().id("inside"), &page.input, "Inside", window, cx)
        .child(Input::new(&page.input));
    vec![
        Button::primary("save", "Save")
            .on_click(tell!(cx, |_page, _event| "save".into()))
            .into_any_element(),
        Disclosure::new("notes", "Notes", false)
            .on_toggle(tell!(cx, |_page, to| format!("notes {to}")))
            .into_any_element(),
        TreeRow::new("pier", "Pier")
            .menu(page.menu.clone())
            .into_any_element(),
        page.draft.clone().into_any_element(),
        Modal::new("folder", "New folder")
            .open(page.at == 1)
            .child(inside)
            .action(
                Button::primary("create", "Create")
                    .on_click(tell!(cx, |_page, _event| "create".into())),
            )
            .on_close(tell!(cx, |page| {
                page.at = 0;
                "close".into()
            }))
            .into_any_element(),
    ]
}

#[test]
fn what_is_behind_an_open_dialog_answers_no_client_and_what_is_in_it_does() {
    let (client, view) = page(behind);
    client.click(Role::Button, "Save");
    show(&client, &view, 1);
    client.click(Role::Button, "Save");
    client.ask(&client.find(Role::Button, "Notes"), Asked::Expand, None);
    client.ask(
        &client.find(Role::TreeItem, "Pier"),
        Asked::ShowContextMenu,
        None,
    );
    assert!(client.try_find(Role::MenuItem, "Rename").is_none());
    let message = client.find(Role::MultilineTextInput, "Message");
    client.ask(&message, Asked::SetValue, value("late"));
    let message = client.find(Role::MultilineTextInput, "Message");
    assert_eq!(message.node.value(), Some(""));
    client.find(Role::Dialog, "New folder");
    assert_eq!(told(&client, &view), ["save"], "nothing was done behind");

    let inside = client.find(Role::TextInput, "Inside");
    client.ask(&inside, Asked::SetValue, value("harbor"));
    assert_eq!(
        client.find(Role::TextInput, "Inside").node.value(),
        Some("harbor")
    );
    client.click(Role::Button, "Create");
    client.click(Role::Button, "Cancel");
    client.click(Role::Button, "Save");
    assert_eq!(told(&client, &view), ["save", "create", "close", "save"]);
}

#[test]
fn a_toast_over_an_open_dialog_is_still_dismissed() {
    let (client, view) = page(behind);
    show(&client, &view, 1);
    let toasts = client.update(|_, cx| view.read(cx).toasts.clone());
    client.update(|_, cx| {
        toasts.update(cx, |toasts, cx| {
            let undo = Toast::failure("Not saved").action("Undo", |_, _| {});
            toasts.push(undo, cx);
            toasts.push(Toast::failure("Not sent"), cx);
        })
    });
    client.settle();
    client.click(Role::Button, "Undo");
    assert!(client.try_find(Role::Alert, "Not saved").is_none());
    client.click(Role::Button, "Dismiss");
    assert!(client.try_find(Role::Alert, "Not sent").is_none());
}

#[test]
fn a_control_that_takes_no_click_drops_a_client_s() {
    let (client, view) = page(controls);
    for (role, name) in [(Role::Button, "Send"), (Role::Switch, "Not here")] {
        client.send(&client.find(role, name), Asked::Click, None);
    }
    assert!(told(&client, &view).is_empty());
    let (client, view) = page(sets);
    client.send(&client.find(Role::Tab, "First"), Asked::Click, None);
    assert!(told(&client, &view).is_empty(), "it is the chosen one");
}

#[test]
fn what_a_tree_row_offers_under_the_pointer_is_told_without_one() {
    fn offered(_: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
        let add = Button::icon("add", Icon::Plus, "Add to Harbor")
            .on_click(tell!(cx, |_page, _event| "add".into()));
        vec![
            TreeRow::new("harbor", "Harbor")
                .on_click(tell!(cx, |_page, _event| "open".into()))
                .actions(add, false)
                .into_any_element(),
        ]
    }
    let (client, view) = page(offered);
    client.click(Role::Button, "Add to Harbor");
    assert_eq!(told(&client, &view), ["add"]);
}

#[test]
fn the_option_the_arrows_are_on_is_told_beside_the_chosen_one() {
    use gpui_kit::test::TestWindowExt as _;
    let (client, _) = page(lists);
    client.click(Role::ComboBox, "Ask");
    let auto = client.find(Role::ListBoxOption, "Auto").node;
    assert_eq!(auto.is_selected(), Some(false));
    client.update(|window, cx| window.press("down", cx));
    client.settle();
    let auto = client.find(Role::ListBoxOption, "Auto").node;
    assert_eq!(auto.is_selected(), Some(true));
    assert_eq!(auto.toggled(), Some(Toggled::False));
    let ask = client.find(Role::ListBoxOption, "Ask").node;
    assert_eq!(ask.toggled(), Some(Toggled::True), "still the chosen one");
}

#[test]
fn the_text_of_a_masked_field_is_told_nowhere() {
    let (client, view) = page(fields);
    let input = client.update(|_, cx| view.read(cx).input.clone());
    client.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.set_value("hunter2", window, cx);
            input.set_masked(true, window, cx);
        })
    });
    client.settle();
    client.find(Role::PasswordInput, "Name");
    // Also once it is typed in again, and in what a node says of itself in any way.
    client.update(|window, cx| input.update(cx, |input, cx| input.replace("hunter2", window, cx)));
    client.settle();
    for found in client.nodes() {
        assert!(
            !format!("{:?}", found.node).contains("hunter2"),
            "{found:?}"
        );
    }
    let name = client.find(Role::PasswordInput, "Name");
    assert_eq!(name.node.value(), None);
    client.ask(&name, Asked::SetValue, value("other"));
    let text = client.update(|_, cx| input.read(cx).value());
    assert_eq!(text.as_ref(), "other", "it can still be set");
}

// ── The other components ───────────────────────────────────────────────────────────────────────

fn groups(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let view = cx.entity().downgrade();
    vec![
        Reorderable::new("order")
            .group(
                ReorderGroup::new("docks", "Docks")
                    .open(page.on)
                    .row("north", "North dock")
                    .row("south", "South dock"),
            )
            .on_toggle(move |key, open, _, cx| {
                view.update(cx, |page, cx| {
                    page.on = open;
                    page.told.push(format!("{key} {open}"));
                    cx.notify();
                })
                .ok();
            })
            .into_any_element(),
        BulkBar::new("bulk", 2)
            .on_clear(tell!(cx, |_page| "clear".into()))
            .on_select_all(tell!(cx, |_page| "all".into()))
            .into_any_element(),
    ]
}

#[test]
fn a_heading_of_a_reorderable_list_says_whether_it_is_open_and_a_client_folds_it() {
    let (client, view) = page(groups);
    let docks = client.find(Role::Button, "Docks");
    assert_eq!(docks.node.is_expanded(), Some(false));
    client.find(Role::Label, "2");
    client.ask(&docks, Asked::Expand, None);
    let docks = client.find(Role::Button, "Docks");
    assert_eq!(docks.node.is_expanded(), Some(true));
    client.ask(&docks, Asked::Collapse, None);
    client.click(Role::Button, "Docks");
    assert_eq!(
        told(&client, &view),
        ["docks true", "docks false", "docks true"]
    );
}

#[test]
fn a_bulk_bar_says_how_many_are_selected_and_its_buttons_answer() {
    let (client, view) = page(groups);
    client.find(Role::Status, "2 selected");
    client.click(Role::Button, "Select all shown");
    client.click(Role::Button, "Clear");
    assert_eq!(told(&client, &view), ["all", "clear"]);
}

fn facts(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        QuoteBlock::new("quote", "Which port?")
            .label("Show it")
            .on_click(tell!(cx, |_page, _event| "quote".into()))
            .into_any_element(),
        QuoteBlock::new("still", "The old one").into_any_element(),
        FlatRow::new("flat", "Harbor")
            .on_click(tell!(cx, |_page, _event| "flat".into()))
            .into_any_element(),
        FooterAction::new("new", "New item")
            .on_click(tell!(cx, |_page, _event| "new".into()))
            .into_any_element(),
        FooterAction::new("later", "Not yet")
            .enabled(false)
            .on_click(tell!(cx, |_page, _event| "later".into()))
            .into_any_element(),
        LabelledLine::new("ticket", Icon::File, "Ticket", "HB-12")
            .on_click(tell!(cx, |_page, _event| "ticket".into()))
            .into_any_element(),
        LabelledLine::new("base", Icon::File, "Base", "main").into_any_element(),
        SetHere::new("lang", div(), "set here", "Use the default")
            .set(!page.on)
            .on_reset(tell!(cx, |page| {
                page.on = true;
                "reset".into()
            }))
            .into_any_element(),
        Dots::new("steps", "Steps")
            .current(1)
            .dot(true)
            .dot(false)
            .into_any_element(),
        MachineMark::new(
            "mark",
            Icon::File,
            hsla(0.5, 0.5, 0.5, 1.),
            MachineState::Online,
            "Server, online",
        )
        .into_any_element(),
        QrCode::new("qr", "https://example.org/pair", "Pairing code").into_any_element(),
    ]
}

#[test]
fn a_quote_a_flat_row_a_footer_and_a_line_say_what_they_are_and_answer() {
    let (client, view) = page(facts);
    client.click(Role::Button, "Show it: Which port?");
    client.find(Role::Blockquote, "The old one");
    client.click(Role::ListItem, "Harbor");
    client.click(Role::Button, "New item");
    let later = client.find(Role::Button, "Not yet");
    assert!(later.node.is_disabled());
    client.send(&later, Asked::Click, None);
    client.click(Role::Button, "Ticket HB-12");
    client.find(Role::Label, "Base main");
    assert_eq!(told(&client, &view), ["quote", "flat", "new", "ticket"]);
}

#[test]
fn a_value_set_here_says_so_and_a_client_gives_it_back() {
    let (client, view) = page(facts);
    client.find(Role::Label, "set here");
    client.click(Role::Button, "Use the default");
    assert_eq!(told(&client, &view), ["reset"]);
    assert!(client.try_find(Role::Label, "set here").is_none());
}

#[test]
fn dots_a_machine_mark_and_a_qr_code_say_what_they_show() {
    let (client, _) = page(facts);
    client.find(Role::List, "Steps");
    let second = client.find(Role::ListItem, "2 of 2").node;
    assert_eq!(second.is_selected(), Some(true));
    let first = client.find(Role::ListItem, "1 of 2, done").node;
    assert_eq!(first.is_selected(), Some(false));
    client.find(Role::Image, "Server, online");
    client.find(Role::Image, "Pairing code");
}

#[test]
fn a_subpage_says_its_path_and_a_client_opens_an_entry_and_goes_back() {
    fn settings(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
        let open = (page.at == 1).then_some("review");
        vec![
            Subpage::new("feat", "Features")
                .entry("review", Icon::Check, "Review", "On", "Reads the changes")
                .entry("specs", Icon::Text, "Specs", "Off", "Writes the spec")
                .faded("specs", "See elsewhere")
                .on_link(tell!(cx, |_page, key| format!("link {key}")))
                .open(open)
                .on_open(tell!(cx, |page, key| {
                    page.at = usize::from(key.is_some());
                    format!("{key:?}")
                }))
                .into_any_element(),
        ]
    }
    let (client, view) = page(settings);
    client.click(Role::Button, "See elsewhere");
    client.click(Role::ListItem, "Review");
    client.find(Role::Label, "Features / Review");
    client.find(Role::Group, "Review");
    client.click(Role::Button, "Features");
    client.find(Role::ListItem, "Review");
    assert_eq!(told(&client, &view).len(), 3);
    assert_eq!(told(&client, &view)[0], "link specs");
}

struct WithDrawer(Entity<Drawer>);

impl Render for WithDrawer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().child(self.0.clone())
    }
}

struct Inside;

impl Render for Inside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(Button::quiet("in-drawer", "Close it"))
    }
}

#[test]
fn a_drawer_is_named_by_its_owner_and_told_only_while_it_is_open() {
    let (client, view) = Client::attached(|_, cx| {
        let inside = cx.new(|_| Inside);
        WithDrawer(cx.new(|cx| Drawer::detail("run", inside, cx).label("The run")))
    });
    assert!(client.try_find(Role::Complementary, "The run").is_none());
    client.update(|window, cx| {
        let drawer = view.read(cx).0.clone();
        drawer.update(cx, |drawer, cx| drawer.show(window, cx));
    });
    client.settle();
    client.find(Role::Complementary, "The run");
    client.find(Role::Button, "Close it");
    assert_eq!(client.focused(), (Role::Complementary, "The run".into()));
}

fn models(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let known = || {
        [
            ModelEntry::new("acme", "Acme", Some("small".into()), "Small").efforts(["low", "high"]),
            ModelEntry::new("acme", "Acme", Some("large".into()), "Large"),
        ]
    };
    let chosen = Chosen::Model(
        "acme".into(),
        Some(["small", "large"][page.at.min(1)].into()),
    );
    vec![
        ModelChoice::new("review", "Review with", chosen.clone())
            .models(known())
            .on_choose(tell!(cx, |_page, chosen, _effort| format!("{chosen:?}")))
            .into_any_element(),
        ModelPicker::new("pick", chosen)
            .models(known())
            .effort(Some("low".into()))
            .on_choose(tell!(cx, |page, chosen, _effort| {
                page.at = 1;
                format!("{chosen:?}")
            }))
            .into_any_element(),
    ]
}

#[test]
fn a_model_is_chosen_from_a_field_or_from_a_button() {
    let large = "Model(\"acme\", Some(\"large\"))";
    let (client, view) = page(models);
    client.find(Role::Group, "Review with");
    client.click(Role::ComboBox, "Acme · Small · low");
    client.click(Role::ListBoxOption, "Large");
    assert_eq!(told(&client, &view), [large]);

    let (client, view) = page(models);
    client.click(Role::Button, "Acme · Small · low");
    let small = client.find(Role::ListBoxOption, "Small").node;
    assert_eq!(small.toggled(), Some(Toggled::True));
    client.find(Role::RadioButton, "high");
    client.click(Role::ListBoxOption, "Large");
    assert_eq!(told(&client, &view), [large]);
}

#[test]
fn a_drawn_block_says_its_title_its_faces_and_what_is_wrong() {
    fn blocks(_: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
        vec![
            DrawnBlock::new("figure", "The harbor", "a -> b")
                .drawn(
                    div().h(px(40.)),
                    DrawnBlock::source_face("figure", "a -> b"),
                )
                .on_copy(tell!(cx, |_page| "copy".into()))
                .on_open(tell!(cx, |_page| "open".into()))
                .into_any_element(),
            DrawnBlock::new("broken", "The pier", "a ->")
                .failed("It stops half way")
                .into_any_element(),
        ]
    }
    let (client, view) = page(blocks);
    client.find(Role::Heading, "The harbor");
    client.click(Role::Figure, "The harbor");
    let copies: Vec<_> = client
        .nodes()
        .into_iter()
        .filter(|found| found.name == "Copy the source")
        .collect();
    client.ask(&copies[0], Asked::Click, None);
    assert_eq!(told(&client, &view), ["open", "copy"]);
    client.find(Role::Alert, "It stops half way");
}

#[cfg(feature = "chart")]
#[test]
fn a_chart_s_table_is_a_table_of_headers_and_cells() {
    use gpui_design_system::{ChartData, ChartTable, Series};
    fn table(_: &Page, _: &mut Window, _: &mut Context<Page>) -> Vec<AnyElement> {
        let data = ChartData::new(["Mon", "Tue"], [Series::new("Boats", [3., 5.])]);
        vec![ChartTable::new("week", data).into_any_element()]
    }
    let (client, _) = page(table);
    client.find(Role::ColumnHeader, "Boats");
    client.find(Role::RowHeader, "Tue");
    client.find(Role::Cell, "5");
    let count = |role| {
        let nodes = client.nodes();
        nodes.iter().filter(|n| n.node.role() == role).count()
    };
    assert_eq!((count(Role::Table), count(Role::Row)), (1, 3));
}

// ── Every control, and the cost ────────────────────────────────────────────────────────────────

/// Every page of this file with nothing over it.
const PAGES: [Draw; 12] = [
    rows, controls, sets, folds, lists, fields, read, pickers, groups, facts, models, pointed,
];

#[test]
fn every_control_a_client_can_act_on_has_a_name() {
    for draw in PAGES {
        let (client, _) = page(draw);
        let mute: Vec<_> = client
            .nodes()
            .into_iter()
            .filter(|found| found.node.supports_action(Asked::Click) && found.name.is_empty())
            .collect();
        assert!(mute.is_empty(), "{mute:#?}");
    }
}

#[test]
fn nothing_is_built_while_no_client_is_attached() {
    let (client, view) = Client::absent(|window, cx| Page::new(fields, window, cx));
    show(&client, &view, 1);
    let (frames, trees) = client.drawn();
    assert!(frames > 0, "the page was drawn");
    assert_eq!(trees, 0);
    client.update(|window, _| {
        assert!(!window.is_a11y_active());
        assert_eq!(window.debug_a11y_tree_json(), None);
    });
    // And a client that comes later is told the page as it is.
    client.attach();
    client.find(Role::TextInput, "Name");
}

#[test]
fn a_page_at_rest_draws_no_frame_with_a_client_attached() {
    for draw in PAGES {
        let (client, _) = page(draw);
        let before = client.drawn();
        client.pass(Duration::from_secs(3));
        assert_eq!(client.drawn(), before);
    }
}

#[test]
fn a_name_that_changes_is_told() {
    fn named(page: &Page, _: &mut Window, _: &mut Context<Page>) -> Vec<AnyElement> {
        let title = SharedString::from(format!("Row {}", page.at));
        vec![TreeRow::new("row", title).into_any_element()]
    }
    let (client, view) = page(named);
    client.find(Role::TreeItem, "Row 0");
    show(&client, &view, 4);
    client.find(Role::TreeItem, "Row 4");
}

// ── A number, a wider choice, a ring ───────────────────────────────────────────────────────────

fn settings(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        NumberField::new("delay", "Delay", page.at as f64)
            .min(0.)
            .max(10.)
            .unit("s")
            .on_change(tell!(cx, |page, change| {
                page.at = change.value() as usize;
                format!("{change:?}")
            }))
            .into_any_element(),
        Segmented::optional("span", "Span", [("day", "Day"), ("week", "Week")], None)
            .into_any_element(),
        ProgressRing::new("copy", 0.25)
            .label("Copying")
            .into_any_element(),
        ProgressRing::unknown("wait")
            .label("Waiting")
            .into_any_element(),
    ]
}

#[test]
fn a_number_field_is_a_spin_button_that_says_its_unit_and_steps() {
    let (client, page) = page(settings);
    let found = client.find(Role::SpinButton, "Delay (s)");
    assert_eq!(found.node.numeric_value(), Some(0.));
    assert_eq!(found.node.min_numeric_value(), Some(0.));
    assert_eq!(found.node.max_numeric_value(), Some(10.));
    client.find(Role::TextInput, "Delay");
    client.ask(&found, Asked::Increment, None);
    assert_eq!(told(&client, &page), ["Changing(1.0)", "Done(1.0)"]);
    client.click(Role::Button, "Increase Delay");
    let found = client.find(Role::SpinButton, "Delay (s)");
    assert_eq!(found.node.numeric_value(), Some(2.));
}

#[test]
fn a_choice_with_none_chosen_says_so_and_a_ring_says_its_share() {
    let (client, _) = page(settings);
    client.find(Role::RadioGroup, "Span");
    let day = client.find(Role::RadioButton, "Day");
    assert_eq!(day.node.toggled(), Some(Toggled::False));
    let copy = client.find(Role::ProgressIndicator, "Copying");
    assert_eq!(copy.node.numeric_value(), Some(25.));
    let wait = client.find(Role::ProgressIndicator, "Waiting");
    assert_eq!(wait.node.numeric_value(), None);
}

// ── Tabs that close, a list the keys move, a page with nothing ─────────────────────────────────

fn closing(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        Tabs::new("docs", "Documents", 0)
            .tab("home", "Home")
            .tab("letter", "Letter")
            .closable()
            .unkept(Some("changes not kept".into()))
            .on_close(tell!(cx, |_page, at| format!("close {at}")))
            .into_any_element(),
        KeyList::new("inbox", "Messages", &page.scroll, px(200.))
            .child(ListRow::new("hello", "Hello"))
            .into_any_element(),
        div()
            .h(px(300.))
            .child(EmptyState::new("empty", Icon::File, "No draft").line("Write one."))
            .into_any_element(),
    ]
}

#[test]
fn the_cross_of_a_tab_is_a_button_a_client_presses() {
    let (client, view) = page(closing);
    assert!(client.try_find(Role::Button, "Close Home").is_none());
    client.click(Role::Button, "Close Letter");
    assert_eq!(told(&client, &view), ["close 1"]);
}

#[test]
fn a_client_is_told_the_words_of_a_tab_that_is_not_kept() {
    let (client, _) = page(closing);
    // The chosen one, whose click is taken away, and another one.
    let letter = client.find(Role::Tab, "Letter").node;
    assert_eq!(letter.description(), Some("changes not kept"));
    let home = client.find(Role::Tab, "Home").node;
    assert_eq!(home.description(), None);
}

fn long_list(page: &Page, _: &mut Window, _: &mut Context<Page>) -> Vec<AnyElement> {
    let list = KeyList::new("inbox", "Messages", &page.scroll, px(200.)).uniform_rows(
        20_000,
        px(40.),
        |n| n.into(),
        |n, _, _| ListRow::new(("message", n), format!("Message {n}")),
    );
    vec![list.into_any_element()]
}

#[test]
fn a_long_key_list_says_its_name_and_how_many_rows_it_has() {
    let (client, _) = page(long_list);
    let list = client.find(Role::List, "Messages");
    assert_eq!(list.node.size_of_set(), Some(20_000));
    client.find(Role::ListItem, "Message 0");
    assert!(client.try_find(Role::ListItem, "Message 100").is_none());
}

/// Two parts, the first of three chapters.
fn tree_list(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let open = !page.on;
    let names: &'static [&'static str] = match open {
        true => &["Part one", "Arrival", "The house", "The garden", "Part two"],
        false => &["Part one", "Part two"],
    };
    let list = KeyList::new("contents", "Contents", &page.scroll, px(200.))
        .chosen(Some(0))
        .uniform_rows(
            names.len(),
            px(28.),
            move |n| names[n].into(),
            move |n, _, _| TreeRow::new(names[n], names[n]).selected(n == 0),
        )
        .tree(
            move |n| match names[n] {
                "Part one" => TreeNode::branch(1, open),
                "Part two" => TreeNode::leaf(1),
                _ => TreeNode::leaf(2),
            },
            tell!(cx, |page, n, unfold| {
                page.on = !unfold;
                format!("{n} {unfold}")
            }),
        );
    vec![list.into_any_element()]
}

#[test]
fn a_tree_says_the_level_the_place_and_the_state_of_its_rows_and_a_client_folds_them() {
    let (client, view) = page(tree_list);
    let tree = client.find(Role::Tree, "Contents").node;
    assert_eq!(tree.size_of_set(), None, "its rows are of several sets");
    let part = client.find(Role::TreeItem, "Part one");
    assert_eq!(part.node.level(), Some(1));
    assert_eq!(part.node.is_expanded(), Some(true));
    assert_eq!(part.node.is_selected(), Some(true));
    assert_eq!(part.node.position_in_set(), Some(0));
    assert_eq!(part.node.size_of_set(), Some(2));
    let house = client.find(Role::TreeItem, "The house").node;
    assert_eq!(house.level(), Some(2));
    assert_eq!(house.is_expanded(), None, "it holds nothing");
    assert_eq!(house.is_selected(), Some(false));
    assert_eq!(house.position_in_set(), Some(1));
    assert_eq!(house.size_of_set(), Some(3));
    let last = client.find(Role::TreeItem, "Part two").node;
    assert_eq!(last.position_in_set(), Some(1));

    client.ask(&part, Asked::Collapse, None);
    client.pass(std::time::Duration::from_secs(1));
    assert_eq!(told(&client, &view), ["0 false"]);
    let part = client.find(Role::TreeItem, "Part one");
    assert_eq!(part.node.is_expanded(), Some(false));
    assert!(client.try_find(Role::TreeItem, "The house").is_none());
    client.ask(&part, Asked::Expand, None);
    assert_eq!(told(&client, &view), ["0 false", "0 true"]);
}

/// [`tree_list`] in tiles: the chapters of the first part are in a band under it.
fn tile_tree(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let open = !page.on;
    let names: &'static [&'static str] = match open {
        true => &["Part one", "Arrival", "The house", "The garden", "Part two"],
        false => &["Part one", "Part two"],
    };
    let list = KeyList::new("contents", "Contents", &page.scroll, px(200.))
        .chosen(Some(0))
        .tiles(px(80.), px(4.))
        .uniform_rows(
            names.len(),
            px(60.),
            move |n| names[n].into(),
            move |n, _, _| {
                TreeTile::new(names[n], names[n])
                    .selected(n == 0)
                    .size_full()
            },
        )
        .tree(
            move |n| match names[n] {
                "Part one" => TreeNode::branch(1, open),
                "Part two" => TreeNode::leaf(1),
                _ => TreeNode::leaf(2),
            },
            tell!(cx, |page, n, unfold| {
                page.on = !unfold;
                format!("{n} {unfold}")
            }),
        );
    vec![list.into_any_element()]
}

#[test]
fn a_tree_of_tiles_says_the_level_the_place_and_the_state_of_its_tiles() {
    let (client, view) = page(tile_tree);
    // Its columns are known once it is laid out.
    client.settle();
    client.find(Role::Tree, "Contents");
    let part = client.find(Role::TreeItem, "Part one");
    assert_eq!(part.node.level(), Some(1));
    assert_eq!(part.node.is_expanded(), Some(true));
    assert_eq!(part.node.is_selected(), Some(true));
    assert_eq!(part.node.position_in_set(), Some(0));
    assert_eq!(part.node.size_of_set(), Some(2));
    let house = client.find(Role::TreeItem, "The house").node;
    assert_eq!(house.level(), Some(2));
    assert_eq!(house.is_expanded(), None, "it holds nothing");
    assert_eq!(house.is_selected(), Some(false));
    assert_eq!(house.position_in_set(), Some(1));
    assert_eq!(house.size_of_set(), Some(3));

    client.ask(&part, Asked::Collapse, None);
    client.pass(std::time::Duration::from_secs(1));
    assert_eq!(told(&client, &view), ["0 false"]);
    let part = client.find(Role::TreeItem, "Part one");
    assert_eq!(part.node.is_expanded(), Some(false));
    assert!(client.try_find(Role::TreeItem, "The house").is_none());
    client.ask(&part, Asked::Expand, None);
    assert_eq!(told(&client, &view), ["0 false", "0 true"]);
}

fn short_list(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let at = page.at as i64;
    vec![
        RemovableChip::new("dawn", "Dawn")
            .at_rest()
            .under_way(true)
            .on_open(tell!(cx, |_page, _event| "open dawn".into()))
            .on_remove(tell!(cx, |_page, _event| "remove dawn".into()))
            .into_any_element(),
        Stepper::new("copies", "Copies", at, 0..=1)
            .on_change(tell!(cx, |page, to| {
                page.at = to as usize;
                format!("copies {to}")
            }))
            .into_any_element(),
        Segmented::new("span", "Weeks", [("day", "A day"), ("weeks", "")], 0)
            .number(
                1,
                4,
                1..=4,
                |weeks| format!("{weeks} weeks"),
                tell!(cx, |_page, to| format!("weeks {to}")),
            )
            .into_any_element(),
        GridCell::new("day", "14", page.on)
            .says("Monday 14")
            .on_click(tell!(cx, |page| {
                page.on = !page.on;
                "day".into()
            }))
            .into_any_element(),
    ]
}

#[test]
fn the_controls_of_a_short_list_say_what_they_are_and_a_client_uses_them() {
    let (client, view) = page(short_list);
    let dawn = client.find(Role::ListItem, "Dawn").node;
    assert_eq!(dawn.is_selected(), Some(true), "it is under way");
    client.click(Role::Button, "Dawn");
    client.click(Role::Button, "Remove Dawn");
    let copies = client.find(Role::SpinButton, "Copies");
    assert_eq!(copies.node.numeric_value(), Some(0.));
    assert_eq!(copies.node.max_numeric_value(), Some(1.));
    assert!(!copies.node.supports_action(Asked::Decrement));
    client.ask(&copies, Asked::Increment, None);
    let more = client.find(Role::Button, "Increase Copies").node;
    assert!(more.is_disabled(), "at its limit");
    client.click(Role::Button, "Decrease Copies");
    client.find(Role::RadioButton, "4 weeks");
    client.click(Role::Button, "Decrease Weeks");
    assert!(
        client
            .find(Role::Button, "Increase Weeks")
            .node
            .is_disabled()
    );
    client.click(Role::CheckBox, "Monday 14");
    let day = client.find(Role::CheckBox, "Monday 14").node;
    assert_eq!(day.toggled(), Some(Toggled::True));
    assert_eq!(
        told(&client, &view),
        [
            "open dawn",
            "remove dawn",
            "copies 1",
            "copies 0",
            "weeks 3",
            "day"
        ]
    );
}

fn grouped_list(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let list = KeyList::new("inbox", "Messages", &page.scroll, px(200.))
        .groups(palette(cx).bg, [2, 10], |n, _, _| {
            GroupHeading::new(["Today", "Yesterday"][n])
        })
        .uniform_rows(
            12,
            px(40.),
            |n| n.into(),
            |n, _, _| ListRow::new(("message", n), format!("Message {n}")),
        );
    vec![list.into_any_element()]
}

fn searched_list(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let keys = ListKeys::new();
    let at = page.at;
    let list = KeyList::new("inbox", "Messages", &page.scroll, px(200.))
        .moved_by(&keys)
        .chosen(Some(at))
        .on_choose({
            let page = cx.entity().downgrade();
            move |index, _, cx| {
                page.update(cx, |page, cx| {
                    page.at = index;
                    cx.notify();
                })
                .ok();
            }
        })
        .uniform_rows(
            5,
            px(40.),
            |n| n.into(),
            move |n, _, _| ListRow::new(("message", n), format!("Message {n}")).selected(at == n),
        );
    vec![
        SearchField::new("find", &page.input, "Search the messages")
            .moves(&keys)
            .into_any_element(),
        list.into_any_element(),
    ]
}

#[test]
fn a_client_is_told_the_row_the_field_moved_to_is_selected_and_the_field_keeps_the_focus() {
    use gpui_kit::Focusable as _;
    use gpui_kit::test::TestWindowExt as _;
    let (client, view) = page(searched_list);
    client.update(|window, cx| {
        let focus = view.read(cx).input.focus_handle(cx);
        window.focus(&focus, cx);
    });
    client.settle();
    client.update(|window, cx| window.press("down", cx));
    client.settle();
    let row = client.find(Role::ListItem, "Message 1").node;
    assert_eq!(row.is_selected(), Some(true));
    assert_eq!(
        client.focused(),
        (Role::TextInput, "Search the messages".to_owned())
    );
}

#[test]
fn the_heading_of_a_group_is_a_heading_and_says_how_many_it_holds() {
    let (client, _) = page(grouped_list);
    client.find(Role::Heading, "Today");
    client.find(Role::Label, "2");
    client.find(Role::Heading, "Yesterday");
    client.find(Role::Label, "10");
    client.find(Role::ListItem, "Message 0");
}

#[test]
fn a_key_list_is_a_named_list_and_an_empty_state_a_named_group() {
    let (client, _) = page(closing);
    client.find(Role::List, "Messages");
    client.find(Role::Group, "No draft");
    client.find(Role::Label, "Write one.");
}

// ── A line between two panes ───────────────────────────────────────────────────────────────────

struct Written(Entity<MarkdownField>);

impl Render for Written {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

#[test]
fn a_text_written_in_place_is_a_field_that_says_its_markdown() {
    let (client, view) = Client::attached(|_, cx| {
        Written(cx.new(|cx| MarkdownField::new("note", "Note", "**Open** at 9.\n", cx)))
    });
    let said = client.find(Role::MultilineTextInput, "Note");
    assert_eq!(said.node.value(), Some("**Open** at 9.\n"));
    client.update(|_, cx| {
        let field = view.read(cx).0.clone();
        field.update(cx, |field, cx| field.set_editable(false, cx));
    });
    client.settle();
    client.find(Role::Document, "Note");
}

fn panes(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let width = 300. + page.at as f32;
    let split = Split::new("split", "Width of the list", px(width))
        .min(px(200.))
        .max(px(500.))
        .step(px(20.))
        .on_resize({
            let page = cx.entity().downgrade();
            move |change, _, cx| {
                page.update(cx, |page, cx| {
                    page.at = (f32::from(change.size()) - 300.) as usize;
                    if let SplitChange::Done(size) = change {
                        page.told.push(format!("{}", f32::from(size)));
                    }
                    cx.notify();
                })
                .ok();
            }
        });
    vec![
        div()
            .w(px(700.))
            .h(px(200.))
            .child(split)
            .into_any_element(),
    ]
}

#[test]
fn a_line_between_panes_is_a_splitter_that_says_its_size_and_a_client_moves_it() {
    let (client, view) = page(panes);
    let line = || client.find(Role::Splitter, "Width of the list");
    assert_eq!(line().node.numeric_value(), Some(300.));
    assert_eq!(line().node.min_numeric_value(), Some(200.));
    assert_eq!(line().node.max_numeric_value(), Some(500.));
    client.ask(&line(), Asked::Increment, None);
    client.ask(&line(), Asked::Decrement, None);
    client.ask(
        &line(),
        Asked::SetValue,
        Some(ActionData::NumericValue(640.)),
    );
    assert_eq!(line().node.numeric_value(), Some(500.));
    assert_eq!(told(&client, &view), ["320", "300", "500"]);
}

// ── A line across two versions of a picture ────────────────────────────────────────────────────

fn curtains(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let share = (50 + page.at) as f32 / 100.;
    let curtain = Curtain::new("curtain", "Place of the line", share)
        .before(div())
        .after(div())
        .on_move({
            let page = cx.entity().downgrade();
            move |change, _, cx| {
                page.update(cx, |page, cx| {
                    let share = (change.share() * 100.).round() as usize;
                    page.at = share.saturating_sub(50);
                    if let CurtainChange::Done(_) = change {
                        page.told.push(format!("{share}"));
                    }
                    cx.notify();
                })
                .ok();
            }
        });
    vec![
        div()
            .w(px(700.))
            .h(px(200.))
            .child(curtain)
            .into_any_element(),
    ]
}

#[test]
fn a_screen_reader_moves_the_line() {
    let (client, view) = page(curtains);
    let line = || client.find(Role::Slider, "Place of the line");
    assert_eq!(line().node.numeric_value(), Some(50.));
    assert_eq!(line().node.min_numeric_value(), Some(0.));
    assert_eq!(line().node.max_numeric_value(), Some(100.));
    client.ask(&line(), Asked::Increment, None);
    client.ask(&line(), Asked::Decrement, None);
    client.ask(
        &line(),
        Asked::SetValue,
        Some(ActionData::NumericValue(80.)),
    );
    assert_eq!(line().node.numeric_value(), Some(80.));
    assert_eq!(told(&client, &view), ["51", "50", "80"]);
}

// ── A slider ───────────────────────────────────────────────────────────────────────────────────

fn sliders(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let slider = Slider::new("amount", "Amount", page.at as f64, 0.0..=10.)
        .written(|value| format!("{value} of 10"), |text| text.parse().ok())
        .on_change(tell!(cx, |page, change| {
            page.at = change.value() as usize;
            format!("{change:?}")
        }));
    let mixed = Slider::new("others", "Others", 0., 0.0..=10.).mixed("Mixed");
    vec![
        div().w(px(300.)).child(slider).into_any_element(),
        div().w(px(300.)).child(mixed).into_any_element(),
    ]
}

#[test]
fn a_slider_says_its_value_and_range_and_a_client_moves_it() {
    let (client, view) = page(sliders);
    let line = || client.find(Role::Slider, "Amount");
    assert_eq!(line().node.numeric_value(), Some(0.));
    assert_eq!(line().node.min_numeric_value(), Some(0.));
    assert_eq!(line().node.max_numeric_value(), Some(10.));
    assert_eq!(line().node.value(), Some("0 of 10"));
    client.find(Role::Button, "Edit Amount");
    client.ask(&line(), Asked::Increment, None);
    client.ask(
        &line(),
        Asked::SetValue,
        Some(ActionData::NumericValue(40.)),
    );
    assert_eq!(line().node.numeric_value(), Some(10.));
    assert_eq!(told(&client, &view), ["Done(1.0)", "Done(10.0)"]);
    let mixed = client.find(Role::Slider, "Others");
    assert_eq!(mixed.node.numeric_value(), None);
    assert_eq!(mixed.node.value(), Some("Mixed"));
}

// ── A button with an arrow of its own ──────────────────────────────────────────────────────────

fn split(_: &Page, window: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let menu = window.use_keyed_state("split-menu", cx, |_, cx| {
        cx.new(|cx| {
            Menu::new("split-list", "Other ways", cx)
                .split(|_, _| Button::secondary("split", "Run"))
        })
    });
    vec![menu.read(cx).clone().into_any_element()]
}

#[test]
fn the_arrow_of_a_split_button_says_whether_what_it_opens_is_open() {
    let (client, _) = page(split);
    client.find(Role::Button, "Run");
    let arrow = client.find(Role::Button, "Other ways").node;
    assert_eq!(arrow.is_expanded(), Some(false));
}

// ── The parts of a form ────────────────────────────────────────────────────────────────────────

fn form(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    let options = || [("sea", "Sea"), ("hill", "Hill")].map(|(k, t)| SelectOption::new(k, t));
    let chosen = page.at.checked_sub(1);
    vec![
        Select::several("albums", "Every album", options(), chosen)
            .on_change(tell!(cx, |page, chosen| {
                page.at = chosen.first().map_or(0, |at: &usize| at + 1);
                format!("albums {chosen:?}")
            }))
            .into_any_element(),
        ToggleChips::new("days", "Days")
            .word("mon", "Monday", page.on)
            .on_turn(tell!(cx, |page, day, on| {
                page.on = on;
                format!("day {day} {on}")
            }))
            .into_any_element(),
        ListPicker::new("guests", "Guests", options(), ["hill".into()])
            .on_change(tell!(cx, |_page, keys| format!("guests {keys:?}")))
            .into_any_element(),
        Reorderable::new("steps")
            .row("first", SettingRow::new("one", "Soak").line("Overnight"))
            .row("second", SettingRow::new("two", "Serve"))
            .numbered(|place| format!("Step {place}"))
            .on_move_row(tell!(cx, |_page, mv| format!("{} to {}", mv.row, mv.index)))
            .into_any_element(),
        TextField::new("title", &page.input, "Title").into_any_element(),
    ]
}

#[test]
fn the_parts_of_a_form_say_what_they_are_and_a_client_uses_them() {
    let (client, view) = page(form);
    let albums = client.find(Role::ComboBox, "Every album");
    assert_eq!(albums.node.is_expanded(), Some(false));
    client.click(Role::ComboBox, "Every album");
    let all = client.find(Role::ListBoxOption, "Every album").node;
    assert_eq!(all.toggled(), Some(Toggled::True));
    client.click(Role::ListBoxOption, "Hill");
    let hill = client.find(Role::ListBoxOption, "Hill").node;
    assert_eq!(hill.toggled(), Some(Toggled::True), "and it is still open");
    client.click(Role::ComboBox, "Hill");

    let monday = client.find(Role::Button, "Monday").node;
    assert_eq!(monday.toggled(), Some(Toggled::False));
    client.click(Role::Button, "Monday");
    let monday = client.find(Role::Button, "Monday").node;
    assert_eq!(monday.toggled(), Some(Toggled::True));

    client.find(Role::Group, "Soak");
    client.find(Role::Label, "Overnight");
    let step = client.find(Role::SpinButton, "Step 1");
    assert_eq!(step.node.numeric_value(), Some(1.));
    assert!(!step.node.supports_action(Asked::Decrement), "it is first");
    client.ask(&step, Asked::Increment, None);
    client.click(Role::Button, "Remove Hill");
    client.find(Role::TextInput, "Title");
    assert_eq!(
        told(&client, &view),
        ["albums [1]", "day 0 true", "first to 1", "guests []"]
    );
}

// ── The parts of a page of settings ────────────────────────────────────────────────────────────

fn settings_page(page: &Page, _: &mut Window, cx: &mut Context<Page>) -> Vec<AnyElement> {
    vec![
        SettingRow::new("quiet", "Quiet at night")
            .unfolds(page.on, [SettingRow::new("from", "From")])
            .into_any_element(),
        Excerpt::new("rules", "The rules", "One\nTwo\nThree\nFour\nFive").into_any_element(),
        Lit::new(
            "lit",
            "The line found",
            None,
            SettingRow::new("found", "Found"),
        )
        .into_any_element(),
        Subjects::new("pages", "Pages", &page.scroll, px(200.))
            .group("The house")
            .subject(Subject::new("rooms", "Rooms"))
            .subject(Subject::new("heating", "Heating").off(Some("Off".into())))
            .chosen(Some("rooms".into()))
            .on_choose(tell!(cx, |page, key| {
                page.on = true;
                format!("to {key}")
            }))
            .into_any_element(),
        Usage::new("disk", "67 % used", 0.67)
            .back("Emptied on Monday")
            .into_any_element(),
    ]
}

#[test]
fn the_parts_of_a_page_of_settings_say_what_they_are_and_a_client_uses_them() {
    let (client, view) = page(settings_page);
    assert!(client.try_find(Role::Group, "From").is_none());
    client.find(Role::Group, "The rules");
    client.find(Role::Label, "One\nTwo\nThree\nFour\nFive");
    client.find(Role::Group, "The line found");
    client.find(Role::List, "Pages");
    client.find(Role::Heading, "The house");
    let rooms = client.find(Role::ListItem, "Rooms").node;
    assert_eq!(rooms.is_selected(), Some(true));
    let heating = client.find(Role::ListItem, "Heating").node;
    assert_eq!(heating.description(), Some("Off"));
    client.click(Role::ListItem, "Heating");
    assert_eq!(told(&client, &view), ["to heating"]);
    client.find(Role::Group, "From");
    let disk = client.find(Role::Meter, "67 % used").node;
    assert_eq!(disk.numeric_value(), Some(67.));
    client.find(Role::Label, "Emptied on Monday");
}
