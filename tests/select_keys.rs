//! A `Select` and the keyboard, on GPUI's test platform: given a focus it is a stop of the Tab
//! key with the kit's ring, its list opens with Enter, Space and Down or from a key of the
//! application, and closing it puts the keyboard back.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER, MODAL};
use gpui_design_system::seen::seen;
use gpui_design_system::{Button, Modal, Select, SelectOpener, SelectOption};
use gpui_kit::base::Root;
use gpui_kit::gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyBinding, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window, actions,
    div, px, size,
};

actions!(select_keys, [ChangeFruit]);

struct Page {
    before: FocusHandle,
    fruit: FocusHandle,
    after: FocusHandle,
    opener: SelectOpener,
    chosen: usize,
    searchable: bool,
    compact: bool,
    off: bool,
    /// The select is in a dialog, or behind one.
    inside: bool,
    dialog: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let options = ["Lemon", "Lime", "Peach"].map(|name| SelectOption::new(name, name));
        let mut select = Select::new("fruit", options, self.chosen)
            .track_focus(&self.fruit)
            .opened_by(&self.opener)
            .disabled(self.off)
            .on_choose(move |index, _, cx| {
                this.update(cx, |page, cx| {
                    page.chosen = index;
                    cx.notify();
                })
                .ok();
            });
        if self.searchable {
            select = select.searchable("Search fruit");
        }
        if self.compact {
            select = select.compact();
        }
        let (inside, outside) = match self.inside {
            true => (Some(select), None),
            false => (None, Some(select)),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .p(px(16.))
            .on_action(cx.listener(|page, _: &ChangeFruit, window, cx| {
                page.opener.open(window, cx);
            }))
            .child(Button::quiet("before", "Before").track_focus(&self.before))
            .children(outside)
            .child(Button::quiet("after", "After").track_focus(&self.after))
            .child(
                Modal::new("form", "Form")
                    .open(self.dialog)
                    .children(inside),
            )
    }
}

fn page(
    set: impl FnOnce(&mut Page),
    cx: &mut TestAppContext,
) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("c", ChangeFruit, None)]));
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            let mut page = Page {
                before: cx.focus_handle().tab_stop(true),
                // The select makes it a stop itself.
                fruit: cx.focus_handle(),
                after: cx.focus_handle().tab_stop(true),
                opener: SelectOpener::new(),
                chosen: 0,
                searchable: false,
                compact: false,
                off: false,
                inside: false,
                dialog: false,
            };
            set(&mut page);
            page
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    cx.simulate_resize(size(px(900.), px(700.)));
    advance(cx, MODAL * 2);
    (page, cx)
}

fn focus(page: &Entity<Page>, of: fn(&Page) -> &FocusHandle, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let handle = of(page.read(cx)).clone();
        window.focus(&handle, cx);
        window.render_frame(cx);
    });
}

/// Which of the page's three has the focus.
fn on(page: &Entity<Page>, cx: &mut VisualTestContext) -> Option<&'static str> {
    cx.update(|window, cx| {
        let page = page.read(cx);
        [
            ("before", &page.before),
            ("fruit", &page.fruit),
            ("after", &page.after),
        ]
        .into_iter()
        .find_map(|(name, handle)| handle.is_focused(window).then_some(name))
    })
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    advance(cx, ENTER * 2);
}

fn open(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find("fruit-menu").is_some()
    })
}

/// Makes the select searchable or not, its choice back to the first.
fn set(page: &Entity<Page>, searchable: bool, cx: &mut VisualTestContext) {
    page.update(cx, |page, cx| {
        page.searchable = searchable;
        page.chosen = 0;
        cx.notify();
    });
    advance(cx, ENTER * 2);
}

fn chosen(page: &Entity<Page>, cx: &mut VisualTestContext) -> usize {
    page.read_with(cx, |page, _| page.chosen)
}

#[gpui_kit::test]
fn a_select_given_a_focus_is_a_stop_of_the_tab_key_with_its_ring(cx: &mut TestAppContext) {
    let (page, cx) = page(|_| {}, cx);
    focus(&page, |page| &page.before, cx);
    press("tab", cx);
    assert_eq!(on(&page, cx), Some("fruit"));
    advance(cx, HOVER * 2);
    assert_eq!(seen("fruit-focus-ring"), Some(1.0));
    press("tab", cx);
    assert_eq!(on(&page, cx), Some("after"));
    press("shift-tab", cx);
    assert_eq!(on(&page, cx), Some("fruit"));
    press("shift-tab", cx);
    assert_eq!(on(&page, cx), Some("before"));
    advance(cx, HOVER * 2);
    assert_eq!(seen("fruit-focus-ring"), Some(0.0));
    assert_eq!(pending_frames(cx), 0, "nothing is drawn at rest");
}

#[gpui_kit::test]
fn a_focus_the_pointer_gave_shows_no_ring(cx: &mut TestAppContext) {
    let (_, cx) = page(|_| {}, cx);
    cx.update(|window, cx| window.click("fruit", cx));
    advance(cx, ENTER * 2);
    assert_eq!(seen("fruit-focus-ring"), Some(0.0));
}

#[gpui_kit::test]
fn enter_space_and_down_open_it_and_escape_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (page, cx) = page(|_| {}, cx);
    focus(&page, |page| &page.fruit, cx);
    for key in ["enter", "space", "down"] {
        press(key, cx);
        assert!(open(cx), "{key} opens it");
        press("escape", cx);
        assert!(!open(cx));
        assert_eq!(on(&page, cx), Some("fruit"), "after {key}");
    }
}

#[gpui_kit::test]
fn a_choice_gives_the_keyboard_back_to_it(cx: &mut TestAppContext) {
    let (page, cx) = page(|_| {}, cx);
    for searchable in [false, true] {
        set(&page, searchable, cx);
        focus(&page, |page| &page.fruit, cx);
        press("enter", cx);
        press("down", cx);
        press("enter", cx);
        assert!(!open(cx));
        assert_eq!(chosen(&page, cx), 1, "searchable: {searchable}");
        assert_eq!(on(&page, cx), Some("fruit"), "searchable: {searchable}");
    }
}

#[gpui_kit::test]
fn tab_in_an_open_list_closes_it_and_goes_on_from_the_select(cx: &mut TestAppContext) {
    let (page, cx) = page(|_| {}, cx);
    for searchable in [false, true] {
        for (key, next) in [("tab", "after"), ("shift-tab", "before")] {
            set(&page, searchable, cx);
            focus(&page, |page| &page.fruit, cx);
            press("enter", cx);
            press(key, cx);
            assert!(!open(cx), "{key}, searchable: {searchable}");
            assert_eq!(on(&page, cx), Some(next), "{key}, searchable: {searchable}");
        }
    }
}

#[gpui_kit::test]
fn a_key_of_the_application_opens_it_and_closing_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (page, cx) = page(|_| {}, cx);
    focus(&page, |page| &page.before, cx);
    press("c", cx);
    assert!(open(cx));
    press("escape", cx);
    assert!(!open(cx));
    assert_eq!(on(&page, cx), Some("before"), "after Escape");

    press("c", cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(chosen(&page, cx), 1);
    assert_eq!(on(&page, cx), Some("before"), "after a choice by the keys");

    press("c", cx);
    cx.update(|window, cx| window.click("fruit-Peach", cx));
    advance(cx, ENTER * 2);
    assert_eq!(chosen(&page, cx), 2);
    assert_eq!(on(&page, cx), Some("before"), "after a choice by a click");

    press("c", cx);
    cx.update(|window, cx| window.click("fruit-backdrop", cx));
    advance(cx, ENTER * 2);
    assert!(!open(cx));
    assert_eq!(on(&page, cx), Some("before"), "after a click outside");

    // Opened from the select itself afterwards, it keeps the keyboard.
    focus(&page, |page| &page.fruit, cx);
    press("enter", cx);
    press("escape", cx);
    assert_eq!(on(&page, cx), Some("fruit"));
}

#[gpui_kit::test]
fn a_searchable_one_opened_by_the_application_has_the_caret_in_its_field(cx: &mut TestAppContext) {
    let (page, cx) = page(|page| page.searchable = true, cx);
    focus(&page, |page| &page.before, cx);
    cx.update(|window, cx| {
        let opener = page.read(cx).opener.clone();
        opener.open(window, cx);
    });
    advance(cx, ENTER * 2);
    cx.update(|window, cx| window.input("pea", cx));
    cx.run_until_parked();
    press("enter", cx);
    assert_eq!(chosen(&page, cx), 2, "what was typed went to the field");
    assert_eq!(on(&page, cx), Some("before"));
}

#[gpui_kit::test]
fn a_compact_one_is_opened_the_same_way(cx: &mut TestAppContext) {
    let (page, cx) = page(|page| page.compact = true, cx);
    focus(&page, |page| &page.before, cx);
    press("c", cx);
    assert!(open(cx));
    press("escape", cx);
    assert_eq!(on(&page, cx), Some("before"));
}

#[gpui_kit::test]
fn opened_with_nothing_focused_it_leaves_nothing_focused(cx: &mut TestAppContext) {
    let (page, cx) = page(|_| {}, cx);
    cx.update(|window, cx| {
        window.blur(cx);
        window.render_frame(cx);
        let opener = page.read(cx).opener.clone();
        opener.open(window, cx);
    });
    advance(cx, ENTER * 2);
    assert!(open(cx));
    press("escape", cx);
    assert!(!open(cx));
    cx.update(|window, cx| assert!(window.focused(cx).is_none()));
}

#[gpui_kit::test]
fn a_disabled_one_is_no_stop_and_the_application_opens_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(|page| page.off = true, cx);
    focus(&page, |page| &page.before, cx);
    press("c", cx);
    assert!(!open(cx));
    assert_eq!(on(&page, cx), Some("before"));
    press("tab", cx);
    assert_eq!(on(&page, cx), Some("after"));
}

#[gpui_kit::test]
fn behind_a_dialog_the_application_opens_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(|page| page.dialog = true, cx);
    cx.update(|window, cx| {
        let opener = page.read(cx).opener.clone();
        opener.open(window, cx);
    });
    advance(cx, ENTER * 2);
    assert!(!open(cx));
}

#[gpui_kit::test]
fn in_a_dialog_escape_closes_the_list_and_not_the_dialog(cx: &mut TestAppContext) {
    let (page, cx) = page(
        |page| {
            page.inside = true;
            page.dialog = true;
        },
        cx,
    );
    press("tab", cx);
    assert_eq!(on(&page, cx), Some("fruit"), "a stop of the dialog");
    press("enter", cx);
    assert!(open(cx));
    press("escape", cx);
    assert!(!open(cx));
    assert_eq!(on(&page, cx), Some("fruit"));
    cx.update(|window, _| assert!(window.try_find("form").is_some()));
}
