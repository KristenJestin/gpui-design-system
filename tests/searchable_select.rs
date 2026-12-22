//! A `Select` whose list is searched, on GPUI's test platform: the caret is in the search field as
//! the list opens, what is typed filters the options by their title and their group's name, the
//! rest folds away and comes back, the keys go from match to match, and the list keeps its height.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, PANEL};
use gpui_design_system::{Select, SelectOption};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

/// The options, by group.
const FRUIT: [(&str, &[&str]); 3] = [
    ("Citrus", &["Lemon", "Lime", "Orange", "Grapefruit"]),
    ("Berries", &["Strawberry", "Blueberry", "Currant"]),
    ("Stones", &["Peach", "Plum", "Cherry", "Apricot", "Mango"]),
];

fn names() -> Vec<&'static str> {
    FRUIT
        .iter()
        .flat_map(|(_, names)| *names)
        .copied()
        .collect()
}

struct Host {
    chosen: usize,
    picked: Rc<Cell<Option<usize>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        let options = FRUIT.iter().flat_map(|(group, names)| {
            names
                .iter()
                .map(|name| SelectOption::new(*name, *name).group(*group))
        });
        div().p(px(16.)).w(px(320.)).child(
            Select::new("fruit", options, self.chosen)
                .searchable("Search fruit")
                .on_choose(move |index, _, _| picked.set(Some(index))),
        )
    }
}

fn host(
    chosen: usize,
    cx: &mut TestAppContext,
) -> (Rc<Cell<Option<usize>>>, &mut VisualTestContext) {
    init(cx);
    let picked = Rc::new(Cell::new(None));
    let given = picked.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Host {
        chosen,
        picked: given,
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    (picked, cx)
}

fn open(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("fruit", cx));
    advance(cx, ENTER * 2);
}

/// Types where the caret is, without waiting for what it moves.
fn types(text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.input(text, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    advance(cx, PANEL * 2);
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

/// The options the list has, top to bottom.
fn listed(cx: &mut VisualTestContext) -> Vec<&'static str> {
    names()
        .into_iter()
        .filter(|name| drawn(&format!("fruit-{name}"), cx))
        .collect()
}

#[gpui_kit::test]
fn what_is_typed_filters_the_options_by_their_title(cx: &mut TestAppContext) {
    let (_, cx) = host(0, cx);
    open(cx);
    assert_eq!(listed(cx), names(), "nothing typed: all of them");
    types("ora", cx);
    advance(cx, PANEL * 2);
    assert_eq!(listed(cx), ["Orange"]);
    assert_eq!(pending_frames(cx), 0, "and holds still");
}

#[gpui_kit::test]
fn a_group_s_name_finds_its_options_and_an_empty_group_loses_its_name(cx: &mut TestAppContext) {
    let (_, cx) = host(0, cx);
    open(cx);
    assert!((1..=3).all(|n| drawn(&format!("fruit-group-{n}"), cx)));
    types("berries", cx);
    advance(cx, PANEL * 2);
    assert_eq!(listed(cx), ["Strawberry", "Blueberry", "Currant"]);
    assert!(drawn("fruit-group-2", cx));
    assert!(!drawn("fruit-group-1", cx) && !drawn("fruit-group-3", cx));
}

#[gpui_kit::test]
fn an_option_filtered_out_folds_away_and_unfolds_as_it_comes_back(cx: &mut TestAppContext) {
    let (_, cx) = host(0, cx);
    open(cx);
    let whole = bounds("fruit-Lemon-fold", cx).size.height;
    types("lime", cx);
    advance(cx, PANEL / 3);
    let part = bounds("fruit-Lemon-fold", cx).size.height;
    assert!(
        px(0.) < part && part < whole,
        "folding: {part:?} of {whole:?}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(listed(cx), ["Lime"]);

    // Escape clears the text first: the list stays, and what was gone unfolds.
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL / 3);
    let part = bounds("fruit-Lemon-fold", cx).size.height;
    assert!(
        px(0.) < part && part < whole,
        "unfolding: {part:?} of {whole:?}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(listed(cx), names());
}

#[gpui_kit::test]
fn the_arrows_and_enter_go_among_the_matches(cx: &mut TestAppContext) {
    let (picked, cx) = host(0, cx);
    open(cx);
    // Lime and Plum among others; the arrows skip what does not match.
    types("m", cx);
    advance(cx, PANEL * 2);
    let found = listed(cx);
    assert!(found.len() > 2 && found.len() < names().len(), "{found:?}");
    press("down", cx);
    press("down", cx);
    press("up", cx);
    press("enter", cx);
    let at = names().iter().position(|name| *name == found[1]);
    assert_eq!(picked.get(), at, "the second match of {found:?}");
    assert!(!drawn("fruit-menu", cx), "and the list closes");
}

#[gpui_kit::test]
fn enter_picks_the_first_match_and_nothing_when_there_is_none(cx: &mut TestAppContext) {
    let (picked, cx) = host(0, cx);
    open(cx);
    types("zzz", cx);
    advance(cx, PANEL * 2);
    assert_eq!(listed(cx), [""; 0]);
    assert!(drawn("fruit-no-match", cx), "it says that nothing matches");
    press("enter", cx);
    assert_eq!(picked.get(), None);
    assert!(drawn("fruit-menu", cx), "still open");
    press("escape", cx);
    assert!(!drawn("fruit-no-match", cx));
    types("peach", cx);
    press("enter", cx);
    assert_eq!(picked.get(), Some(7));
}

#[gpui_kit::test]
fn the_list_keeps_its_height_while_it_is_filtered(cx: &mut TestAppContext) {
    let (_, cx) = host(0, cx);
    open(cx);
    let whole = bounds("fruit-menu", cx);
    types("orange", cx);
    for _ in 0..12 {
        assert_eq!(bounds("fruit-menu", cx), whole);
        advance(cx, PANEL / 6);
    }
}

#[gpui_kit::test]
fn escape_then_closes_the_list_and_it_opens_again_with_nothing_typed(cx: &mut TestAppContext) {
    let (_, cx) = host(11, cx);
    open(cx);
    types("lemon", cx);
    press("escape", cx);
    press("escape", cx);
    assert!(!drawn("fruit-menu", cx));
    // The select has the focus again: an arrow opens the list, whole, on the chosen option.
    press("down", cx);
    advance(cx, ENTER * 2);
    assert_eq!(listed(cx), names());
    let (list, chosen) = (bounds("fruit-list-scroll", cx), bounds("fruit-Mango", cx));
    assert!(chosen.bottom() <= list.bottom() + px(0.5), "{chosen:?}");
    // A list closed by a click outside, its text still in it, starts from nothing too.
    types("lemon", cx);
    cx.update(|window, cx| window.click("fruit-backdrop", cx));
    advance(cx, ENTER * 2);
    assert!(!drawn("fruit-menu", cx));
    open(cx);
    assert_eq!(listed(cx), names());
}

#[gpui_kit::test]
fn tab_leaves_the_search_field_with_the_list_closed(cx: &mut TestAppContext) {
    let (_, cx) = host(0, cx);
    open(cx);
    press("tab", cx);
    advance(cx, ENTER * 2);
    assert!(!drawn("fruit-menu", cx));
}

#[gpui_kit::test]
fn the_search_field_stays_above_the_options_that_scroll(cx: &mut TestAppContext) {
    let (_, cx) = host(11, cx);
    open(cx);
    let (search, list) = (bounds("fruit-search", cx), bounds("fruit-list-scroll", cx));
    let menu = bounds("fruit-menu", cx);
    assert!(menu.top() <= search.top() && search.bottom() <= list.top());
    assert!(list.bottom() <= menu.bottom());
    assert!(bounds("fruit-Lemon", cx).top() < list.top(), "scrolled");
    assert!(bounds("fruit-Mango", cx).bottom() <= list.bottom() + px(0.5));
}
