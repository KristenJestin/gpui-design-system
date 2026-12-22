//! What an accessibility client is told of the kit's components, and what it can do to them: each
//! is found by its role and its name, says its state, and answers an action as it does a click.
//! The client is attached to a real window of GPUI's, over a platform of the test's own.
#![cfg(target_os = "linux")]

mod client;

use std::time::Duration;

use client::Client;
use gpui_design_system::{
    Button, CheckState, Checkbox, Chip, ChipOption, ChipPicker, ChoiceRow, ColourPicker, Confirm,
    Disclosure, Dropdown, Field, FilterChip, FilterChips, Group, Icon, ListCard, ListRow, Menu,
    MenuItem, Modal, Piece, Popover, Progress, QuoteChip, RadioChoices, RemovableChip, SearchField,
    Section, Segmented, Select, SelectOption, Summary, Swatch, Swatches, Switch, Tabs, Toast,
    ToastStack, Token, TokenField, TokenLook, TokenText, TreeRow, Unfolding, follow_theme,
    text_input,
};
use gpui_kit::accesskit::{Action as Asked, ActionData, Live};
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, Render, Role, SharedString, Styled, Toggled, Window, div, hsla, px,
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
    Client::attached(|window, cx| Page::new(draw, window, cx))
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
    for name in ["Start from", "Size", "Show", "Ink"] {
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

// ── Every control, and the cost ────────────────────────────────────────────────────────────────

/// Every page of this file with nothing over it.
const PAGES: [Draw; 8] = [rows, controls, sets, folds, lists, fields, read, pickers];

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
