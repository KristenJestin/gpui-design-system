//! A list with pictures that says which row is pointed at, on GPUI's test platform: by the pointer
//! and by the keys, once each, and when none is any more; closed by a choice, by Escape and by a
//! click outside, told apart; searched when it is long, gone through by the letters of its names
//! when it is short; opened with the current row in sight.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use common::{advance, flick, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER, PANEL};
use gpui_design_system::popover::Toggle;
use gpui_design_system::seen;
use gpui_design_system::{
    Button, Icon, Menu, PointedList, PointedRow, Pointing, dismiss_top_overlay,
};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Image, ImageFormat,
    InteractiveElement as _, IntoElement, Modifiers, MouseExitEvent, ParentElement, Pixels, Point,
    Render, ScrollDelta, StatefulInteractiveElement as _, Styled, TestAppContext,
    TestSupportExt as _, VisualTestContext, Window, div, point, px, size,
};

const COLOURS: [&str; 12] = [
    "Amber", "Blue", "Coral", "Denim", "Emerald", "Fawn", "Grey", "Henna", "Ivory", "Jade",
    "Khaki", "Lilac",
];

struct Page {
    names: Vec<&'static str>,
    current: Option<usize>,
    pictures: bool,
    /// Where the list hangs from, down the window.
    top: Pixels,
    menu: Option<Entity<Menu>>,
    elsewhere: FocusHandle,
    /// The list's toggle, kept to open it from elsewhere.
    toggle: Rc<RefCell<Option<Toggle>>>,
    trailing: usize,
    drawn: bool,
    told: Vec<Pointing>,
    /// What the block behind the list, where it opens, was clicked and moved over.
    behind: usize,
    moved: usize,
}

fn picture() -> Arc<Image> {
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="36"><rect width="48" height="36" fill="#c84"/></svg>"##;
    Arc::new(Image::from_bytes(ImageFormat::Svg, drawing.into()))
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, marked) = (cx.entity().downgrade(), cx.entity().downgrade());
        let rows = self.names.iter().map(|name| {
            let mut row = PointedRow::new(*name, *name).picture(self.pictures.then(picture));
            if *name == "Blue" {
                row = row.line("As the sea");
                if let Some(menu) = &self.menu {
                    row = row.menu(menu.clone());
                }
            }
            if *name == "Coral" {
                let marked = marked.clone();
                row = row.trailing(move |_, _| {
                    let marked = marked.clone();
                    div()
                        .id("coral-button")
                        .size(px(16.))
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            marked.update(cx, |page, _| page.trailing += 1).ok();
                        })
                        .test_support()
                });
            }
            row
        });
        let kept = self.toggle.clone();
        let list = PointedList::new("colours", "Colours", rows, move |open, toggle, _, _| {
            *kept.borrow_mut() = Some(toggle.clone());
            Button::secondary("trigger", "Colour")
                .expanded(open)
                .track_focus(toggle.focus())
                .on_click(move |_, window, cx| toggle.call(window, cx))
                .into_any_element()
        })
        .current(self.current)
        .search("Search colours")
        .on_change(move |pointing, _, cx| {
            this.update(cx, |page, _| page.told.push(pointing)).ok();
        });
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("elsewhere")
                    .track_focus(&self.elsewhere)
                    .absolute()
                    .right(px(10.))
                    .size(px(40.))
                    .test_support(),
            )
            .child(
                div()
                    .id("behind")
                    .absolute()
                    .left(px(20.))
                    .top(px(0.))
                    .w(px(400.))
                    .h(px(400.))
                    .on_click(cx.listener(|page, _, _, _| page.behind += 1))
                    .on_mouse_move(cx.listener(|page, _, _, _| page.moved += 1))
                    .test_support(),
            )
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .top(self.top)
                    .children(self.drawn.then_some(list)),
            )
    }
}

fn page(
    set: impl FnOnce(&mut Page, &mut Context<Page>),
    cx: &mut TestAppContext,
) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            let mut page = Page {
                names: COLOURS[..5].to_vec(),
                current: Some(1),
                pictures: true,
                top: px(20.),
                menu: None,
                elsewhere: cx.focus_handle(),
                toggle: Rc::default(),
                trailing: 0,
                drawn: true,
                told: Vec::new(),
                behind: 0,
                moved: 0,
            };
            set(&mut page, cx);
            page
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
}

fn change(page: &Entity<Page>, cx: &mut VisualTestContext, set: impl FnOnce(&mut Page)) {
    page.update(cx, |page, cx| {
        set(page);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn open(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("trigger", cx));
    advance(cx, ENTER * 2);
    assert!(drawn("colours-menu", cx), "it is open");
}

fn drawn(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn row(name: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
    bounds(&format!("colours-{name}"), cx).center()
}

fn moves(to: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(to, None, Modifiers::default());
    advance(cx, HOVER * 2);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    advance(cx, PANEL * 2);
}

fn types(text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.input(text, cx));
    cx.run_until_parked();
    advance(cx, PANEL * 2);
}

/// What the list told since it was last asked.
fn told(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<Pointing> {
    page.update(cx, |page, _| std::mem::take(&mut page.told))
}

const OFF: Point<Pixels> = point(px(700.), px(600.));

// ── Pointed at, and left ───────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn the_row_pointed_at_is_told_and_so_is_its_leaving_by_the_mouse(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    assert_eq!(told(&page, cx), [], "open, nothing is pointed at yet");

    let coral = row("Coral", cx);
    moves(coral, cx);
    assert_eq!(told(&page, cx), [Pointing::At(2)]);
    moves(coral + point(px(3.), px(4.)), cx);
    moves(coral - point(px(5.), px(2.)), cx);
    assert_eq!(told(&page, cx), [], "once, not at every move or frame");

    let denim = row("Denim", cx);
    moves(denim, cx);
    assert_eq!(told(&page, cx), [Pointing::At(3)], "no leaving between two");

    moves(OFF, cx);
    moves(OFF + point(px(9.), px(9.)), cx);
    assert_eq!(told(&page, cx), [Pointing::Left], "and left once");
}

#[gpui_kit::test]
fn the_row_pointed_at_is_told_and_so_is_its_leaving_by_the_keys(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    press("down", cx);
    press("down", cx);
    press("up", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::At(2), Pointing::At(3), Pointing::At(2)],
        "from the current one"
    );
    press("end", cx);
    press("down", cx);
    press("home", cx);
    press("up", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::At(4), Pointing::At(0)],
        "an end reached is not told again"
    );
    press("escape", cx);
    assert_eq!(told(&page, cx), [Pointing::Left, Pointing::Escaped]);
}

#[gpui_kit::test]
fn a_pointer_that_leaves_the_window_points_at_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    let at = row("Coral", cx);
    moves(at, cx);
    cx.simulate_event(MouseExitEvent {
        position: at,
        ..Default::default()
    });
    assert_eq!(told(&page, cx), [Pointing::At(2), Pointing::Left]);
}

#[gpui_kit::test]
fn a_pointer_at_rest_under_a_list_that_opens_points_at_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    // Where a row will be.
    open(cx);
    let at = row("Coral", cx);
    press("escape", cx);
    moves(at, cx);
    told(&page, cx);
    // Opened by the keys, over the trigger's focus.
    press("enter", cx);
    advance(cx, ENTER * 2);
    assert!(drawn("colours-menu", cx));
    // The platform says again where the pointer is: it did not move.
    moves(at, cx);
    assert_eq!(told(&page, cx), []);
    assert_eq!(
        seen::seen("colours-Coral-active"),
        Some(0.0),
        "nor is it lit"
    );
    moves(at + point(px(1.), px(0.)), cx);
    assert_eq!(told(&page, cx), [Pointing::At(2)], "until it moves");
}

#[gpui_kit::test]
fn a_pointer_at_rest_over_a_list_that_scrolls_points_at_nothing_new(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS.to_vec(), cx);
    open(cx);
    let at = row("Denim", cx);
    moves(at, cx);
    assert_eq!(told(&page, cx), [Pointing::At(3)]);
    let before = bounds("colours-Denim", cx);
    let delta = ScrollDelta::Pixels(point(px(0.), px(-92.)));
    cx.update(|window, cx| window.scroll("colours-Denim", delta, cx));
    advance(cx, PANEL * 2);
    assert_ne!(bounds("colours-Denim", cx), before, "it scrolled");
    assert_eq!(told(&page, cx), []);
    // The keys that scroll it do not make it point either.
    press("end", cx);
    assert_eq!(told(&page, cx), [Pointing::At(11)]);
}

#[gpui_kit::test]
fn a_row_that_goes_while_it_is_pointed_at_is_left(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    press("down", cx);
    told(&page, cx);
    change(&page, cx, |page| {
        page.names.remove(2);
    });
    assert_eq!(told(&page, cx), [Pointing::Left]);
    assert!(drawn("colours-Coral", cx), "it folds away");
    advance(cx, PANEL * 2);
    assert!(!drawn("colours-Coral", cx));
}

#[gpui_kit::test]
fn a_list_no_longer_drawn_leaves_what_it_pointed_at(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    press("down", cx);
    told(&page, cx);
    change(&page, cx, |page| page.drawn = false);
    advance(cx, HOVER);
    assert_eq!(told(&page, cx), [Pointing::Left]);
}

// ── Closed ─────────────────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn closing_without_a_choice_gives_back(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    let coral = row("Coral", cx);
    moves(coral, cx);
    press("escape", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::At(2), Pointing::Left, Pointing::Escaped]
    );
    assert!(!drawn("colours-menu", cx));

    open(cx);
    press("down", cx);
    cx.update(|window, cx| window.click_at("colours-backdrop", OFF, cx));
    advance(cx, HOVER * 2);
    assert_eq!(
        told(&page, cx),
        [Pointing::At(2), Pointing::Left, Pointing::Outside]
    );
    assert!(!drawn("colours-menu", cx));

    open(cx);
    press("escape", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::Escaped],
        "nothing to give back when nothing was pointed at"
    );

    open(cx);
    cx.update(|window, cx| assert!(dismiss_top_overlay(window, cx)));
    assert_eq!(told(&page, cx), [Pointing::Outside]);
}

/// Closes the list `how`, and lets a third of its close go by: it is still drawn, leaving.
/// Where it is.
fn leaving(how: impl FnOnce(&mut VisualTestContext), cx: &mut VisualTestContext) -> Bounds<Pixels> {
    open(cx);
    how(cx);
    advance(cx, HOVER / 3);
    assert!(drawn("colours-menu", cx), "it is still leaving");
    bounds("colours-menu", cx)
}

fn key(name: &'static str) -> impl FnOnce(&mut VisualTestContext) {
    move |cx| cx.update(|window, cx| window.press(name, cx))
}

fn choice(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("colours-Emerald", cx));
}

/// A click at once behind the list, where it was, and how many the block there took: the click
/// that opened the list was on the trigger, which is over that block too, and is not counted.
fn clicked_behind(
    page: &Entity<Page>,
    how: impl FnOnce(&mut VisualTestContext),
    cx: &mut VisualTestContext,
) -> usize {
    let list = leaving(how, cx);
    let before = page.read_with(cx, |page, _| page.behind);
    flick(list.center(), list.center(), cx);
    page.read_with(cx, |page, _| page.behind) - before
}

#[gpui_kit::test]
fn a_click_at_once_behind_a_list_closed_by_enter_is_for_what_is_behind(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    assert_eq!(clicked_behind(&page, key("enter"), cx), 1);
}

#[gpui_kit::test]
fn a_click_at_once_behind_a_list_closed_by_escape_is_for_what_is_behind(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    assert_eq!(clicked_behind(&page, key("escape"), cx), 1);
}

#[gpui_kit::test]
fn a_click_at_once_behind_a_list_closed_by_a_choice_is_for_what_is_behind(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    assert_eq!(clicked_behind(&page, choice, cx), 1);
}

#[gpui_kit::test]
fn a_move_at_once_behind_a_list_closed_by_escape_is_seen_by_what_is_behind(
    cx: &mut TestAppContext,
) {
    let (page, cx) = page(|_, _| {}, cx);
    let list = leaving(key("escape"), cx);
    let before = page.read_with(cx, |page, _| page.moved);
    cx.simulate_mouse_move(list.center(), None, Modifiers::default());
    assert!(
        page.read_with(cx, |page, _| page.moved) > before,
        "the block behind the list saw the pointer move"
    );
}

#[gpui_kit::test]
fn a_row_of_a_list_that_fades_is_neither_pointed_at_nor_chosen(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    leaving(key("escape"), cx);
    told(&page, cx);
    let coral = row("Coral", cx);
    cx.simulate_mouse_move(coral, None, Modifiers::default());
    cx.update(|window, cx| window.click("colours-Emerald", cx));
    assert!(
        told(&page, cx).is_empty(),
        "a row of the list that leaves told nothing"
    );
}

#[gpui_kit::test]
fn a_click_outside_an_open_list_only_closes_it(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    let before = page.read_with(cx, |page, _| page.behind);
    // Over the block behind the list, below the list.
    cx.update(|window, cx| window.click_at("colours-backdrop", point(px(100.), px(350.)), cx));
    advance(cx, HOVER * 2);
    assert_eq!(told(&page, cx), [Pointing::Outside]);
    assert_eq!(
        page.read_with(cx, |page, _| page.behind),
        before,
        "the block behind the list took nothing"
    );
    assert!(!drawn("colours-menu", cx));
}

#[gpui_kit::test]
fn a_choice_does_not_give_back(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    cx.update(|window, cx| window.click("colours-Emerald", cx));
    advance(cx, HOVER * 2);
    assert_eq!(told(&page, cx), [Pointing::At(4), Pointing::Chosen(4)]);
    assert!(!drawn("colours-menu", cx));

    open(cx);
    press("up", cx);
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::At(0), Pointing::Chosen(0)]);
    assert!(!drawn("colours-menu", cx));

    // Enter at once keeps the current one.
    open(cx);
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::Chosen(1)]);
}

#[gpui_kit::test]
fn the_keyboard_is_back_where_it_was_once_the_list_closes(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    for count in [5, 12] {
        change(&page, cx, |page| page.names = COLOURS[..count].to_vec());
        for close in ["escape", "enter"] {
            // The press on the trigger gives it the keyboard: it is where that was.
            open(cx);
            press(close, cx);
            let back = cx.update(|window, _| window.find("trigger").focused());
            assert_eq!(back, Some(true), "{count} rows, {close}");
        }
    }
    // Opened by the screen while another element has the keyboard: it goes back there.
    let elsewhere = page.read_with(cx, |page, _| page.elsewhere.clone());
    cx.update(|window, cx| {
        window.focus(&elsewhere, cx);
        window.render_frame(cx);
        let toggle = page.read(cx).toggle.borrow().clone();
        toggle.unwrap().call(window, cx);
    });
    advance(cx, ENTER * 2);
    assert!(drawn("colours-menu", cx) && !cx.update(|window, _| elsewhere.is_focused(window)));
    press("escape", cx);
    assert!(cx.update(|window, _| elsewhere.is_focused(window)));
}

// ── The picture ────────────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_picture_that_comes_later_moves_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.pictures = false, cx);
    open(cx);
    let places = |cx: &mut VisualTestContext| {
        [
            "colours-menu",
            "colours-Blue",
            "colours-Coral",
            "colours-Coral-picture",
        ]
        .map(|id| bounds(id, cx))
    };
    let before = places(cx);
    assert_eq!(before[3].size, size(px(48.), px(36.)));
    change(&page, cx, |page| page.pictures = true);
    advance(cx, PANEL / 3);
    let part = seen::seen("colours-Coral-picture").unwrap();
    assert!(0.0 < part && part < 1.0, "it fades in: {part}");
    assert_eq!(places(cx), before);
    advance(cx, PANEL * 2);
    assert_eq!(seen::seen("colours-Coral-picture"), Some(1.0));
    assert_eq!(places(cx), before);
}

// ── A long list ────────────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_long_list_has_a_search(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS[..9].to_vec(), cx);
    open(cx);
    assert!(!drawn("colours-search", cx), "nine rows are looked through");
    press("escape", cx);
    change(&page, cx, |page| page.names = COLOURS.to_vec());
    open(cx);
    assert!(drawn("colours-search", cx));
    let whole = bounds("colours-menu", cx);
    press("down", cx);
    told(&page, cx);

    types("aw", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::Left],
        "another text points at none"
    );
    assert!(drawn("colours-Fawn", cx) && !drawn("colours-Amber", cx));
    press("escape", cx);
    assert!(drawn("colours-Amber", cx), "Escape clears the text first");
    assert_eq!(told(&page, cx), []);

    // The second line is searched too, and the keys are on what matches.
    types("sea", cx);
    assert!(drawn("colours-Blue", cx) && !drawn("colours-Coral", cx));
    assert_eq!(bounds("colours-menu", cx), whole, "it keeps its height");
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::Chosen(1)]);
}

#[gpui_kit::test]
fn a_search_that_finds_nothing_says_so_and_chooses_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS.to_vec(), cx);
    open(cx);
    types("zzz", cx);
    assert!(drawn("colours-no-match", cx));
    press("down", cx);
    press("enter", cx);
    assert_eq!(told(&page, cx), []);
    assert!(drawn("colours-menu", cx), "still open");
}

#[gpui_kit::test]
fn home_and_end_go_along_the_rows_until_a_text_is_typed(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS.to_vec(), cx);
    open(cx);
    press("end", cx);
    press("home", cx);
    assert_eq!(told(&page, cx), [Pointing::At(11), Pointing::At(0)]);
    types("a", cx);
    told(&page, cx);
    press("end", cx);
    press("home", cx);
    assert_eq!(told(&page, cx), [], "they are the text's");
}

#[gpui_kit::test]
fn the_current_row_is_in_sight_when_it_opens(cx: &mut TestAppContext) {
    let (_, cx) = page(
        |page, _| {
            page.names = COLOURS.to_vec();
            page.current = Some(11);
        },
        cx,
    );
    open(cx);
    let list = bounds("colours-list-scroll", cx);
    let current = bounds("colours-Lilac", cx);
    assert!(
        list.top() <= current.top() && current.bottom() <= list.bottom() + px(0.5),
        "{current:?} in {list:?}"
    );
    assert!(bounds("colours-Amber", cx).top() < list.top(), "scrolled");
    assert_eq!(seen::seen("colours-Lilac-check"), Some(1.0));
    assert_eq!(pending_frames(cx), 0, "and holds still");
}

#[gpui_kit::test]
fn the_list_is_as_wide_as_it_is_told_and_stays_in_the_window(cx: &mut TestAppContext) {
    let (_, cx) = page(
        |page, _| {
            page.names = COLOURS.to_vec();
            page.top = px(640.);
        },
        cx,
    );
    open(cx);
    let list = bounds("colours-menu", cx);
    assert_eq!(list.size.width, px(286.));
    assert!(list.bottom() <= bounds("trigger", cx).top(), "above it");
    assert!(list.top() >= px(0.));
}

// ── Letters in a short list ────────────────────────────────────────────────────────────────────

const WOODS: [&str; 6] = ["Ash", "Cedar", "Cherry", "Cypress", "Elm", "Oak"];

fn woods(page: &mut Page, _: &mut Context<Page>) {
    page.names = WOODS.to_vec();
    page.current = Some(0);
}

#[gpui_kit::test]
fn a_letter_typed_in_a_short_list_goes_to_the_next_name_that_begins_so(cx: &mut TestAppContext) {
    let (page, cx) = page(woods, cx);
    open(cx);
    types("e", cx);
    assert_eq!(told(&page, cx), [Pointing::At(4)]);
    press("enter", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::Chosen(4)],
        "Enter takes the row it went to"
    );
}

#[gpui_kit::test]
fn a_letter_goes_around_the_end_of_the_list(cx: &mut TestAppContext) {
    let (page, cx) = page(
        |page, cx| {
            woods(page, cx);
            page.current = Some(4);
        },
        cx,
    );
    open(cx);
    types("a", cx);
    assert_eq!(told(&page, cx), [Pointing::At(0)]);
}

#[gpui_kit::test]
fn letters_typed_within_a_second_are_one_beginning(cx: &mut TestAppContext) {
    let (page, cx) = page(woods, cx);
    open(cx);
    types("ch", cx);
    assert_eq!(told(&page, cx), [Pointing::At(1), Pointing::At(2)]);
    types("e", cx);
    assert_eq!(told(&page, cx), [], "Cherry still begins with \"che\"");
}

#[gpui_kit::test]
fn a_letter_typed_after_a_second_begins_again(cx: &mut TestAppContext) {
    let (page, cx) = page(woods, cx);
    open(cx);
    types("c", cx);
    advance(cx, Duration::from_millis(1100));
    types("o", cx);
    assert_eq!(told(&page, cx), [Pointing::At(1), Pointing::At(5)]);
}

#[gpui_kit::test]
fn the_same_letter_again_goes_to_the_next_name_that_begins_with_it(cx: &mut TestAppContext) {
    let (page, cx) = page(woods, cx);
    open(cx);
    for _ in 0..4 {
        press("c", cx);
    }
    assert_eq!(
        told(&page, cx),
        [
            Pointing::At(1),
            Pointing::At(2),
            Pointing::At(3),
            Pointing::At(1)
        ]
    );
}

#[gpui_kit::test]
fn capitals_and_accents_do_not_matter_to_a_letter(cx: &mut TestAppContext) {
    let (page, cx) = page(
        |page, _| {
            page.names = vec!["Ash", "\u{c9}rable", "Oak"];
            page.current = Some(0);
        },
        cx,
    );
    open(cx);
    types("e", cx);
    assert_eq!(told(&page, cx), [Pointing::At(1)]);
    advance(cx, Duration::from_millis(1100));
    types("O", cx);
    assert_eq!(told(&page, cx), [Pointing::At(2)]);
    advance(cx, Duration::from_millis(1100));
    types("\u{e9}", cx);
    assert_eq!(told(&page, cx), [Pointing::At(1)]);
}

#[gpui_kit::test]
fn a_letter_that_begins_no_name_moves_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(woods, cx);
    open(cx);
    types("z", cx);
    assert_eq!(told(&page, cx), []);
    press("enter", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::Chosen(0)],
        "still on the current one"
    );
}

#[gpui_kit::test]
fn a_letter_with_ctrl_alt_or_super_goes_nowhere(cx: &mut TestAppContext) {
    let (page, cx) = page(woods, cx);
    open(cx);
    for key in ["ctrl-e", "alt-e", "super-e"] {
        press(key, cx);
    }
    assert_eq!(told(&page, cx), []);
}

#[gpui_kit::test]
fn the_row_a_letter_goes_to_comes_into_sight(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS[..9].to_vec(), cx);
    cx.simulate_resize(size(px(900.), px(300.)));
    open(cx);
    types("i", cx);
    assert_eq!(told(&page, cx), [Pointing::At(8)]);
    let list = bounds("colours-list-scroll", cx);
    let ivory = bounds("colours-Ivory", cx);
    assert!(
        list.top() <= ivory.top() && ivory.bottom() <= list.bottom() + px(0.5),
        "{ivory:?} in {list:?}"
    );
}

#[gpui_kit::test]
fn a_space_is_written_in_a_name_being_typed(cx: &mut TestAppContext) {
    let (page, cx) = page(
        |page, _| {
            page.names = vec!["Ash", "Red alder", "Red oak"];
            page.current = Some(0);
        },
        cx,
    );
    open(cx);
    types("red", cx);
    press("space", cx);
    types("o", cx);
    assert_eq!(told(&page, cx), [Pointing::At(1), Pointing::At(2)]);
}

#[gpui_kit::test]
fn a_space_typed_alone_goes_to_no_name(cx: &mut TestAppContext) {
    let (page, cx) = page(
        |page, _| {
            page.names = vec!["Ash", " Cedar"];
            page.current = Some(0);
        },
        cx,
    );
    open(cx);
    press("space", cx);
    assert_eq!(told(&page, cx), []);
    assert!(drawn("colours-menu", cx), "still open");
}

#[gpui_kit::test]
fn a_letter_typed_in_a_long_list_is_searched(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS.to_vec(), cx);
    open(cx);
    types("k", cx);
    assert_eq!(told(&page, cx), [], "it goes to no row");
    assert!(drawn("colours-Khaki", cx) && !drawn("colours-Amber", cx));
}

#[gpui_kit::test]
fn a_letter_goes_first_to_a_name_that_begins_with_it(cx: &mut TestAppContext) {
    let (page, cx) = page(|page, _| page.names = COLOURS.to_vec(), cx);
    // Coral and Emerald have an `l` inside, before Lilac.
    open(cx);
    types("l", cx);
    assert!(drawn("colours-Coral", cx));
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::Chosen(11)]);

    // A word that begins with it goes before a letter inside another.
    change(&page, cx, |page| {
        page.names[11] = "Sky light";
    });
    open(cx);
    types("l", cx);
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::Chosen(11)]);

    // Of those that begin with it, the first; a longer text goes on to the one that has it.
    change(&page, cx, |page| page.names[4] = "Lemon");
    open(cx);
    types("l", cx);
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::Chosen(4)]);
}

#[gpui_kit::test]
fn the_best_match_is_brought_into_sight(cx: &mut TestAppContext) {
    let names = [
        "Basalt",
        "Clay",
        "Dark",
        "Earth",
        "Fawn",
        "Sand",
        "Hay",
        "Ivory oak",
        "Jade",
        "Khaki",
        "Lava",
        "Amber",
    ];
    let (page, cx) = page(|page, _| page.names = names.to_vec(), cx);
    open(cx);
    types("a", cx);
    let (list, amber) = (
        bounds("colours-list-scroll", cx),
        bounds("colours-Amber", cx),
    );
    assert!(
        list.top() <= amber.top() && amber.bottom() <= list.bottom() + px(0.5),
        "{amber:?} in {list:?}"
    );
    press("enter", cx);
    assert_eq!(told(&page, cx), [Pointing::Chosen(11)]);
}

// ── What a row carries ─────────────────────────────────────────────────────────────────────────

fn with_menu(page: &mut Page, cx: &mut Context<Page>) {
    page.names = COLOURS.to_vec();
    page.menu = Some(cx.new(|cx| {
        Menu::new("blue-menu", "More", cx).entry(
            "blue-rename",
            "Rename",
            Some(Icon::Text),
            |_, _| {},
        )
    }));
}

#[gpui_kit::test]
fn a_row_stays_pointed_at_while_its_menu_is_open(cx: &mut TestAppContext) {
    let (page, cx) = page(with_menu, cx);
    open(cx);
    let blue = row("Blue", cx);
    moves(blue, cx);
    cx.update(|window, cx| window.click("blue-menu", cx));
    advance(cx, ENTER * 2);
    assert!(drawn("blue-menu-menu", cx));
    moves(OFF, cx);
    press("down", cx);
    assert_eq!(
        told(&page, cx),
        [Pointing::At(1)],
        "neither left nor chosen"
    );

    // Escape closes the menu alone, and the keyboard is the list's again.
    press("escape", cx);
    assert!(!drawn("blue-menu-menu", cx) && drawn("colours-menu", cx));
    types("coral", cx);
    assert!(drawn("colours-Coral", cx) && !drawn("colours-Denim", cx));
}

#[gpui_kit::test]
fn a_right_click_and_shift_f10_open_the_menu_of_a_row(cx: &mut TestAppContext) {
    let (page, cx) = page(with_menu, cx);
    open(cx);
    cx.update(|window, cx| window.right_click("colours-Blue", cx));
    advance(cx, ENTER * 2);
    assert!(drawn("blue-menu-menu", cx));
    press("escape", cx);
    press("shift-f10", cx);
    advance(cx, ENTER * 2);
    assert!(drawn("blue-menu-menu", cx));
    assert_eq!(told(&page, cx), [Pointing::At(1)]);
}

#[gpui_kit::test]
fn a_button_at_the_end_of_a_row_does_not_choose_it(cx: &mut TestAppContext) {
    let (page, cx) = page(|_, _| {}, cx);
    open(cx);
    cx.update(|window, cx| window.click("coral-button", cx));
    advance(cx, HOVER * 2);
    assert_eq!(told(&page, cx), [Pointing::At(2)]);
    assert_eq!(page.read_with(cx, |page, _| page.trailing), 1);
    assert!(drawn("colours-menu", cx));
}

// ── What moves ─────────────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn the_row_pointed_at_lights_up_over_the_hover_time_and_has_a_ring_for_the_keys(
    cx: &mut TestAppContext,
) {
    let (_, cx) = page(|_, _| {}, cx);
    open(cx);
    let coral = row("Coral", cx);
    cx.simulate_mouse_move(coral, None, Modifiers::default());
    advance(cx, HOVER / 3);
    let (comes, goes) = (
        seen::seen("colours-Coral-active"),
        seen::seen("colours-Blue-active"),
    );
    for half in [comes.unwrap(), goes.unwrap()] {
        assert!(0.0 < half && half < 1.0, "it fades: {half}");
    }
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("colours-Coral-active"), Some(1.0));
    assert_eq!(
        seen::seen("colours-Coral-ring"),
        Some(0.0),
        "the pointer has none"
    );
    press("down", cx);
    assert_eq!(seen::seen("colours-Denim-ring"), Some(1.0));
    assert_eq!(seen::seen("colours-Coral-active"), Some(0.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_it_opens_points_and_closes_at_once(cx: &mut TestAppContext) {
    let (_, cx) = page(|_, _| {}, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.click("trigger", cx));
    cx.run_until_parked();
    assert!(drawn("colours-menu", cx));
    cx.update(|window, cx| window.press("down", cx));
    assert!(drawn("colours-Coral", cx));
    assert_eq!(seen::seen("colours-Coral-active"), Some(1.0));
    cx.update(|window, cx| window.press("escape", cx));
    assert!(!drawn("colours-menu", cx));
}
