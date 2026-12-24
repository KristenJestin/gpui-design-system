//! A `Select` with many options, on GPUI's test platform: its open list stops at about eight rows
//! and never runs past the window's edge, scrolls inside, opens scrolled to the chosen option and
//! keeps the option the arrows move to in view. A short list is drawn as before.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER};
use gpui_design_system::{Select, SelectOption};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render, ScrollDelta, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};

/// The height of an option with a title alone.
const ROW: f32 = 30.;

struct Host {
    count: usize,
    chosen: usize,
    /// The space above the select: more of it moves the field down.
    above: f32,
    picked: Rc<Cell<Option<usize>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        div().p(px(16.)).pt(px(self.above)).w(px(320.)).child(
            Select::new(
                "long",
                (1..=self.count).map(|n| SelectOption::new(format!("o{n}"), format!("Option {n}"))),
                self.chosen,
            )
            .on_choose(move |index, _, _| picked.set(Some(index))),
        )
    }
}

fn host(
    count: usize,
    chosen: usize,
    height: f32,
    cx: &mut TestAppContext,
) -> (Rc<Cell<Option<usize>>>, &mut VisualTestContext) {
    let (_, picked, cx) = hosted(count, chosen, height, cx);
    (picked, cx)
}

/// [`host`], with the view, which a test changes.
fn hosted(
    count: usize,
    chosen: usize,
    height: f32,
    cx: &mut TestAppContext,
) -> (
    Entity<Host>,
    Rc<Cell<Option<usize>>>,
    &mut VisualTestContext,
) {
    init(cx);
    let picked = Rc::new(Cell::new(None));
    let given = picked.clone();
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        count,
        chosen,
        above: 16.,
        picked: given,
    });
    cx.simulate_resize(size(px(900.), px(height)));
    cx.update(|window, cx| window.render_frame(cx));
    (view, picked, cx)
}

fn change(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    view.update(cx, |host, cx| {
        f(host);
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn listed(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some_and(|found| found.visible())
    })
}

fn open(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("long", cx));
    advance(cx, ENTER * 2);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

/// Whether option `n` lies whole inside the part of the list that shows.
fn in_view(n: usize, cx: &mut VisualTestContext) -> bool {
    let list = bounds("long-list-scroll", cx);
    let option = bounds(&format!("long-o{n}"), cx);
    option.top() >= list.top() - px(0.5) && option.bottom() <= list.bottom() + px(0.5)
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    cx.update(|window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn a_list_of_thirty_options_is_capped_and_scrolls(cx: &mut TestAppContext) {
    let (_, cx) = host(30, 0, 1200., cx);
    open(cx);
    let list = bounds("long-list-scroll", cx);
    assert!(
        list.size.height <= px(8. * ROW + 1.),
        "about eight rows, not thirty: {list:?}"
    );
    assert!(list.size.height >= px(6. * ROW), "still a list: {list:?}");
    assert!(in_view(1, cx) && !in_view(30, cx));
    let first = bounds("long-o1", cx).top();
    cx.update(|window, cx| {
        window.scroll(
            "long-list-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-4. * ROW))),
            cx,
        )
    });
    advance(cx, HOVER * 2);
    assert!(
        bounds("long-o1", cx).top() < first,
        "the options scroll inside the list"
    );
    assert!(
        gpui_design_system::seen::seen("long-list-scrollbar").unwrap_or(0.0) > 0.0,
        "its bar says it scrolls"
    );
}

#[gpui_kit::test]
fn a_list_never_runs_past_the_windows_edge(cx: &mut TestAppContext) {
    let (_, cx) = host(30, 0, 200., cx);
    open(cx);
    let menu = bounds("long-menu", cx);
    assert!(
        menu.top() >= px(0.) && menu.bottom() <= px(200.),
        "inside a window 200 px high: {menu:?}"
    );
    assert!(in_view(1, cx));
}

#[gpui_kit::test]
fn the_chosen_twenty_fifth_option_is_in_view_when_it_opens(cx: &mut TestAppContext) {
    let (_, cx) = host(30, 24, 1200., cx);
    open(cx);
    assert!(in_view(25, cx), "the chosen option shows");
    assert!(!in_view(1, cx), "the list is scrolled to it");
    assert_eq!(pending_frames(cx), 0, "and holds still");
}

#[gpui_kit::test]
fn arrow_keys_past_the_visible_rows_scroll_to_keep_the_active_one_in_view(cx: &mut TestAppContext) {
    let (picked, cx) = host(30, 0, 1200., cx);
    open(cx);
    assert_eq!(pending_frames(cx), 0);
    press("down", cx);
    assert!(
        pending_frames(cx) > 0,
        "the active option's fill moves, it does not switch"
    );
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0, "it has moved within HOVER");
    for _ in 0..13 {
        press("down", cx);
    }
    advance(cx, HOVER * 2);
    assert!(in_view(15, cx), "the 15th option, past the eighth, shows");
    assert!(!in_view(1, cx));
    for _ in 0..12 {
        press("up", cx);
    }
    advance(cx, HOVER * 2);
    assert!(in_view(3, cx), "back up, the 3rd shows again");
    press("enter", cx);
    advance(cx, ENTER * 2);
    assert_eq!(picked.get(), Some(2), "Enter picks the active option");
}

#[gpui_kit::test]
fn a_short_list_is_unchanged(cx: &mut TestAppContext) {
    let (_, cx) = host(3, 0, 1200., cx);
    open(cx);
    let list = bounds("long-list-scroll", cx);
    assert_eq!(list.size.height, px(3. * ROW), "as tall as its options");
    assert!((1..=3).all(|n| in_view(n, cx)));
    assert_eq!(
        gpui_design_system::seen::seen("long-list-scrollbar").unwrap_or(0.0),
        0.0,
        "no bar"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_compact_list_stays_as_wide_as_its_words(cx: &mut TestAppContext) {
    struct Pill;
    impl Render for Pill {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(600.)).p(px(16.)).child(
                Select::new(
                    "pill",
                    [
                        SelectOption::new("a", "A")
                            .line("A sentence that makes this list wider than its least"),
                        SelectOption::new("b", "B"),
                    ],
                    0,
                )
                .compact(),
            )
        }
    }
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Pill);
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, cx| window.click("pill", cx));
    advance(cx, ENTER * 2);
    let menu = bounds("pill-menu", cx);
    let line = bounds("pill-a-line", cx);
    assert!(menu.size.width > px(260.), "wider than 220 px: {menu:?}");
    assert!(
        line.right() <= menu.right() && line.size.height <= px(17.),
        "the sentence fits on one line: {line:?} in {menu:?}"
    );
}

#[gpui_kit::test]
fn a_compact_list_against_the_right_edge_lines_up_with_the_right_of_its_pill(
    cx: &mut TestAppContext,
) {
    struct Edge(&'static str);
    impl Render for Edge {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w_full().p(px(10.)).flex().justify_end().child(
                Select::new("pill", [SelectOption::new("a", "A").line(self.0)], 0)
                    .compact()
                    .width(px(170.)),
            )
        }
    }
    init(cx);
    let (view, cx) = cx.add_window_view(|_, _| Edge("Short"));
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    let pill = bounds("pill", cx);
    cx.update(|window, cx| window.click("pill", cx));
    advance(cx, ENTER * 2);
    let menu = bounds("pill-menu", cx);
    assert_eq!(menu.right(), pill.right(), "{menu:?} under {pill:?}");
    assert!(menu.top() >= pill.bottom(), "{menu:?} under {pill:?}");

    // Wider than its least, too.
    view.update(cx, |edge, cx| {
        edge.0 = "A sentence that makes this list wider than its least";
        cx.notify();
    });
    advance(cx, ENTER * 2);
    let menu = bounds("pill-menu", cx);
    assert!(menu.size.width > px(260.), "{menu:?}");
    assert_eq!(menu.right(), pill.right(), "{menu:?} under {pill:?}");
}

#[gpui_kit::test]
fn a_click_on_an_option_scrolled_to_with_the_wheel_picks_it_and_closes_the_list(
    cx: &mut TestAppContext,
) {
    let (picked, cx) = host(30, 24, 1200., cx);
    open(cx);
    assert!(in_view(25, cx));
    cx.update(|window, cx| {
        window.scroll(
            "long-list-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-3. * ROW))),
            cx,
        )
    });
    advance(cx, HOVER * 2);
    assert!(in_view(27, cx), "the wheel brought the 27th option in view");
    cx.update(|window, cx| window.click("long-o27", cx));
    advance(cx, ENTER * 2);
    assert_eq!(picked.get(), Some(26), "the click picks the 27th option");
    assert!(!listed("long-menu", cx), "and the list closes");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_list_opened_again_after_its_field_moved_shows_the_chosen_option(cx: &mut TestAppContext) {
    let (view, _, cx) = hosted(30, 24, 1200., cx);
    change(&view, cx, |host| host.above = 600.);
    open(cx);
    assert!(in_view(25, cx));
    // Scrolled back to the top before it closes: the next opening has to scroll again.
    cx.update(|window, cx| {
        window.scroll(
            "long-list-scroll",
            ScrollDelta::Pixels(point(px(0.), px(30. * ROW))),
            cx,
        )
    });
    advance(cx, HOVER * 2);
    assert!(in_view(1, cx) && !in_view(25, cx));
    press("escape", cx);
    advance(cx, ENTER * 2);
    assert!(!listed("long-menu", cx));
    change(&view, cx, |host| host.above = 16.);
    open(cx);
    assert!(in_view(25, cx), "the chosen option shows again");
    assert_eq!(pending_frames(cx), 0, "and holds still");
}

#[gpui_kit::test]
fn the_arrows_still_work_when_the_options_shrink_while_the_list_is_open(cx: &mut TestAppContext) {
    let (view, picked, cx) = hosted(30, 5, 1200., cx);
    open(cx);
    for _ in 0..20 {
        press("down", cx);
    }
    change(&view, cx, |host| host.count = 10);
    press("up", cx);
    press("down", cx);
    press("up", cx);
    press("enter", cx);
    advance(cx, ENTER * 2);
    assert_eq!(
        picked.get(),
        Some(8),
        "the active option came back within the ten left"
    );
}

#[gpui_kit::test]
fn an_open_list_with_no_option_asks_for_no_frame(cx: &mut TestAppContext) {
    let (_, cx) = host(0, 0, 600., cx);
    open(cx);
    assert_eq!(pending_frames(cx), 0);
}
