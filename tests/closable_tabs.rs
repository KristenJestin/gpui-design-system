//! `Tabs` that come and go: a cross, the middle button and Delete close a closable one, the tabs
//! are one stop of the Tab key, one that comes grows in and one that goes shrinks out, a long name
//! is cut and said whole, and without the room they scroll with the chosen one in sight.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL, TOOLTIP};
use gpui_design_system::seen::colour;
use gpui_design_system::{Icon, Tabs, palette};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, Modifiers, MouseButton, ParentElement, Pixels, Point, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px,
};

const LONG: &str = "The minutes of the meeting held on the first Monday of the month";

/// A row of documents, the first of which cannot be closed.
struct Host {
    open: Vec<(&'static str, &'static str)>,
    chosen: usize,
    closed: Vec<usize>,
    told: Vec<usize>,
    menus: Vec<(usize, Point<Pixels>)>,
    width: f32,
    before: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = cx.entity().downgrade();
        let closed = chosen.clone();
        let asked = chosen.clone();
        let mut tabs = Tabs::new("docs", "Documents", self.chosen)
            .on_choose(move |index, _, cx| {
                chosen
                    .update(cx, |host, cx| {
                        host.chosen = index;
                        host.told.push(index);
                        cx.notify();
                    })
                    .ok();
            })
            .on_close(move |index, _, cx| {
                closed
                    .update(cx, |host, cx| {
                        host.closed.push(index);
                        host.open.remove(index);
                        if index < host.chosen || host.chosen >= host.open.len() {
                            host.chosen = host.chosen.saturating_sub(1);
                        }
                        cx.notify();
                    })
                    .ok();
            })
            .on_menu(move |index, at, _, cx| {
                asked
                    .update(cx, |host, _| host.menus.push((index, at)))
                    .ok();
            });
        for (key, name) in &self.open {
            tabs = tabs.tab(*key, *name);
            if *key != "home" {
                tabs = tabs.icon(Icon::File).closable();
            }
        }
        div()
            .w(px(self.width))
            .child(div().track_focus(&self.before))
            .child(tabs)
    }
}

const THREE: [(&str, &str); 3] = [("home", "Home"), ("letter", "Letter"), ("notes", "Notes")];

fn host<'a>(
    open: Vec<(&'static str, &'static str)>,
    chosen: usize,
    width: f32,
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            open,
            chosen,
            closed: Vec::new(),
            told: Vec::new(),
            menus: Vec::new(),
            width,
            before: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (built.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn change(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            f(host);
            cx.notify();
        })
    });
    frame(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.click(id, cx));
    frame(cx);
}

fn middle_click(id: &str, cx: &mut VisualTestContext) {
    let at = bounds(id, cx).center();
    cx.simulate_mouse_down(at, MouseButton::Middle, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Middle, Modifiers::default());
    frame(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn selected(id: &str, cx: &mut VisualTestContext) -> Option<bool> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).selected())
}

fn focused(cx: &mut VisualTestContext) -> Option<bool> {
    cx.update(|window, _| window.find("docs").focused())
}

#[gpui_kit::test]
fn a_closable_tab_has_an_icon_and_a_cross_and_another_has_none(cx: &mut TestAppContext) {
    let (_, cx) = host(THREE.to_vec(), 0, 600., cx);
    assert!(there("docs-letter-icon", cx) && there("docs-letter-close", cx));
    assert!(!there("docs-home-icon", cx) && !there("docs-home-close", cx));
}

#[gpui_kit::test]
fn the_cross_closes_its_tab_without_choosing_it(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 0, 600., cx);
    click("docs-notes-close", cx);
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).closed, [2]);
        assert!(view.read(cx).told.is_empty(), "not a click on the tab");
    });
}

#[gpui_kit::test]
fn the_middle_button_closes_a_closable_tab_and_no_other(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 0, 600., cx);
    middle_click("docs-home", cx);
    middle_click("docs-letter", cx);
    cx.update(|_, cx| assert_eq!(view.read(cx).closed, [1]));
}

#[gpui_kit::test]
fn a_right_click_on_a_tab_asks_for_its_menu_and_does_not_choose_it(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 0, 600., cx);
    let at = bounds("docs-notes", cx).center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    frame(cx);
    cx.update(|_, cx| {
        let host = view.read(cx);
        assert_eq!(host.menus, [(2, at)]);
        assert!(host.told.is_empty() && host.closed.is_empty());
    });
    assert_eq!(focused(cx), Some(false));
}

#[gpui_kit::test]
fn the_menu_key_and_shift_f10_ask_for_the_menu_under_the_chosen_tab(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 2, 600., cx);
    press("tab", cx);
    // Too narrow for its tabs, the row is scrolled to the chosen one.
    for width in [600., 160.] {
        change(&view, cx, |host| {
            host.width = width;
            host.menus.clear();
        });
        advance(cx, PANEL * 2);
        let (tab, row) = (bounds("docs-notes", cx), bounds("docs", cx));
        press("menu", cx);
        press("shift-f10", cx);
        cx.update(|_, cx| {
            let menus = &view.read(cx).menus;
            assert_eq!(menus.len(), 2);
            for (index, at) in menus {
                assert_eq!(*index, 2);
                assert!((at.x - tab.left()).abs() < px(1.), "{at:?} {tab:?}");
                assert_eq!(at.y, row.bottom());
            }
        });
        assert_eq!(focused(cx), Some(true));
    }
}

#[gpui_kit::test]
fn the_tabs_are_one_stop_and_the_arrows_home_and_end_choose(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 0, 600., cx);
    press("tab", cx);
    assert_eq!(focused(cx), Some(true));
    for key in ["right", "right", "right", "left", "home", "end"] {
        press(key, cx);
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).told, [1, 2, 0, 2, 0, 2]));
}

#[gpui_kit::test]
fn delete_closes_the_tab_that_has_the_focus_and_a_neighbour_takes_it(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 1, 600., cx);
    press("tab", cx);
    press("delete", cx);
    assert_eq!(focused(cx), Some(true), "never nowhere");
    assert_eq!(selected("docs-notes", cx), Some(true));
    press("delete", cx);
    assert_eq!(selected("docs-home", cx), Some(true));
    // The first one is never closed.
    press("delete", cx);
    cx.update(|_, cx| assert_eq!(view.read(cx).closed, [1, 1]));
    assert_eq!(focused(cx), Some(true));
}

#[gpui_kit::test]
fn the_ring_shows_only_for_the_keyboard(cx: &mut TestAppContext) {
    let (_, cx) = host(THREE.to_vec(), 0, 600., cx);
    click("docs-letter", cx);
    advance(cx, HOVER * 2);
    assert_eq!(gpui_design_system::seen::seen("docs-focus-ring"), Some(0.));
    assert_eq!(focused(cx), Some(false), "a press leaves the focus");
    press("tab", cx);
    advance(cx, HOVER * 2);
    assert_eq!(gpui_design_system::seen::seen("docs-focus-ring"), Some(1.));
}

#[gpui_kit::test]
fn a_tab_that_comes_grows_in_and_the_marker_slides_to_it(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 0, 600., cx);
    let from = bounds("docs-marker", cx).left();
    change(&view, cx, |host| {
        host.open.push(("plan", "Plan"));
        host.chosen = 3;
    });
    advance(cx, PANEL / 4);
    let part = bounds("docs-plan", cx).size.width;
    let mark = bounds("docs-marker", cx).left();
    advance(cx, PANEL * 2);
    let whole = bounds("docs-plan", cx);
    assert!(part > px(0.) && part < whole.size.width, "{part:?}");
    assert!(mark > from && mark < whole.left(), "{mark:?}");
    assert_eq!(bounds("docs-marker", cx).left(), whole.left());
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_tab_that_goes_shrinks_out_before_it_is_gone(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 2, 600., cx);
    let whole = bounds("docs-letter", cx).size.width;
    change(&view, cx, |host| {
        host.open.remove(1);
        host.chosen = 1;
    });
    advance(cx, PANEL / 4);
    let part = bounds("docs-letter", cx).size.width;
    assert!(part > px(0.) && part < whole, "{part:?} of {whole:?}");
    advance(cx, PANEL * 2);
    assert!(!there("docs-letter", cx));
    assert_eq!(
        bounds("docs-marker", cx).left(),
        bounds("docs-notes", cx).left()
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_a_tab_comes_and_goes_at_once(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 0, 600., cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    change(&view, cx, |host| {
        host.open.remove(1);
        host.open.push(("plan", "Plan"));
        host.chosen = 2;
    });
    assert!(!there("docs-letter", cx));
    let (plan, mark) = (bounds("docs-plan", cx), bounds("docs-marker", cx));
    assert_eq!(mark.left(), plan.left());
    assert_eq!(mark.size.width, plan.size.width);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_long_name_is_cut_and_said_whole_in_a_tooltip(cx: &mut TestAppContext) {
    let (_, cx) = host(vec![("home", "Home"), ("minutes", LONG)], 0, 600., cx);
    assert_eq!(bounds("docs-minutes-name", cx).size.width, px(180.));
    cx.update(|window, _| assert_eq!(window.find("docs-minutes").label(), Some(LONG)));
    cx.update(|window, cx| window.hover("docs-minutes-name", cx));
    advance(cx, TOOLTIP + HOVER * 2);
    assert!(there("docs-minutes-name-tooltip", cx));
}

#[gpui_kit::test]
fn more_tabs_than_room_scroll_and_the_chosen_one_is_brought_into_sight(cx: &mut TestAppContext) {
    let many = vec![
        ("home", "Home"),
        ("letter", "Letter"),
        ("notes", "Notes"),
        ("plan", "Plan"),
        ("budget", "Budget"),
        ("agenda", "Agenda"),
        ("minutes", "Minutes"),
    ];
    let (view, cx) = host(many, 6, 260., cx);
    let in_sight = |id: &str, cx: &mut VisualTestContext| {
        let (tab, list) = (bounds(id, cx), bounds("docs", cx));
        assert!(
            tab.left() >= list.left() - px(1.) && tab.right() <= list.right() + px(1.),
            "{tab:?} in {list:?}"
        );
        assert!(tab.size.width >= px(40.), "not shrunk: {tab:?}");
    };
    in_sight("docs-minutes", cx);
    change(&view, cx, |host| host.chosen = 0);
    advance(cx, PANEL * 2);
    in_sight("docs-home", cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_no_width_they_ask_for_no_frame_and_the_marker_is_at_its_place_after(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(THREE.to_vec(), 2, 0., cx);
    assert_eq!(pending_frames(cx), 0, "at rest");
    // Off the tabs: one that comes back under the pointer fades its hover in.
    cx.simulate_mouse_move(point(px(0.), px(500.)), None, Modifiers::default());
    change(&view, cx, |host| host.width = 600.);
    let (tab, mark) = (bounds("docs-notes", cx), bounds("docs-marker", cx));
    assert_eq!(
        (mark.left(), mark.size.width),
        (tab.left(), tab.size.width),
        "at its place from the first frame"
    );
    assert_eq!(pending_frames(cx), 0, "nothing slides");
}

#[gpui_kit::test]
fn an_icon_has_the_ink_of_its_words(cx: &mut TestAppContext) {
    let (view, cx) = host(THREE.to_vec(), 1, 600., cx);
    let (faint, text) = cx.update(|_, cx| (palette(cx).faint, palette(cx).text));
    // The ink is a mix, computed in RGB: a rounding away from the tone of the palette.
    let drawn = |id: &'static str, tone: Hsla| {
        let (seen, tone) = (colour(id).unwrap().to_rgb(), tone.to_rgb());
        assert!(
            (seen.r - tone.r).abs() < 0.01
                && (seen.g - tone.g).abs() < 0.01
                && (seen.b - tone.b).abs() < 0.01,
            "{id} is drawn in {seen:?}, not in {tone:?}"
        );
    };
    drawn("docs-letter-icon", text);
    drawn("docs-notes-icon", faint);
    change(&view, cx, |host| host.chosen = 2);
    advance(cx, PANEL * 2);
    drawn("docs-letter-icon", faint);
    drawn("docs-notes-icon", text);
}
