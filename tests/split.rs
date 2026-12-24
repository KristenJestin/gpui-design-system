//! The line between two panes: dragged, it changes the size of one of them, within a least and a
//! most, and the application is told of the size as it goes and once where it ended. It is also
//! moved by the keys, and by two clicks back to its usual size.

mod common;

use common::{advance, flick, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{Split, SplitChange, SplitPane, seen};
use gpui_kit::base::Root;
use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Render, StatefulInteractiveElement as _, Styled, TestAppContext,
    TestSupportExt as _, VisualTestContext, Window, div, point, px, size,
};

use SplitChange::{Changing, Done};

struct Host {
    size: Pixels,
    min: Pixels,
    max: Pixels,
    usual: Option<Pixels>,
    sized: SplitPane,
    gone: bool,
    told: Vec<SplitChange>,
    /// Each time the pointer came over what is in the other pane, or left it.
    hovered: Vec<bool>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let over = cx.entity().downgrade();
        let mut split = Split::new("split", "Width of the list", self.size)
            .sized(self.sized)
            .min(self.min)
            .max(self.max)
            .pane(div().size_full().child("Messages"))
            .rest(
                div()
                    .id("message")
                    .size_full()
                    .on_hover(move |on, _, cx| {
                        let on = *on;
                        over.update(cx, |host, _| host.hovered.push(on)).ok();
                    })
                    .child("Message")
                    .test_support(),
            )
            .on_resize(move |change, _, cx| {
                this.update(cx, |host, cx| {
                    host.size = change.size();
                    host.told.push(change);
                    cx.notify();
                })
                .ok();
            });
        if let Some(usual) = self.usual {
            split = split.usual(usual);
        }
        div().size_full().children((!self.gone).then_some(split))
    }
}

fn host_of(sized: SplitPane, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|_| Host {
            size: px(300.),
            min: px(200.),
            max: px(500.),
            usual: Some(px(280.)),
            sized,
            gone: false,
            told: Vec::new(),
            hovered: Vec::new(),
        });
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    host_of(SplitPane::Left, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn set(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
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

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<SplitChange> {
    cx.update(|_, cx| view.update(cx, |host, _| std::mem::take(&mut host.told)))
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> gpui_kit::Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

/// The width of the sized pane as it is drawn.
fn width(cx: &mut VisualTestContext) -> Pixels {
    bounds("split-pane", cx).size.width
}

/// A point of the line's zone, `aside` pixels off its middle.
fn on_line(aside: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
    bounds("split-handle", cx).center() + point(px(aside), px(0.))
}

fn down(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.pointer_move(at, None, cx);
        window.pointer_down(at, MouseButton::Left, cx);
    });
    frame(cx);
}

fn drag_on(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.pointer_move(at, Some(MouseButton::Left), cx));
    frame(cx);
}

fn up(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.pointer_up(at, MouseButton::Left, cx));
    frame(cx);
}

fn by(x: f32) -> Point<Pixels> {
    point(px(x), px(0.))
}

/// Puts the keyboard on the line.
fn tab(cx: &mut VisualTestContext) {
    press("tab", cx);
}

#[gpui_kit::test]
fn a_drag_says_the_size_as_it_goes_and_once_when_released(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    down(at, cx);
    assert_eq!(told(&view, cx), [], "taking it asks for nothing");
    drag_on(at + by(40.), cx);
    assert_eq!(told(&view, cx), [Changing(px(340.))]);
    assert_eq!(width(cx), px(340.), "the drag follows the hand, at once");
    drag_on(at + by(-20.), cx);
    up(at + by(-20.), cx);
    assert_eq!(told(&view, cx), [Changing(px(280.)), Done(px(280.))]);
    assert_eq!(width(cx), px(280.));
}

#[gpui_kit::test]
fn a_press_and_a_release_in_the_same_update_end_the_gesture(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    flick(at, at + by(40.), cx);
    assert_eq!(told(&view, cx), [Changing(px(340.)), Done(px(340.))]);
    frame(cx);
    assert!(cx.update(|window, _| window.try_find("split-sheet").is_none()));
    cx.simulate_mouse_move(at, None, Default::default());
    assert_eq!(told(&view, cx), [], "done once");
}

#[gpui_kit::test]
fn a_split_that_goes_while_held_says_where_it_ended(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    down(at, cx);
    drag_on(at + by(40.), cx);
    set(&view, cx, |host| host.gone = true);
    frame(cx);
    assert_eq!(told(&view, cx), [Changing(px(340.)), Done(px(340.))]);
}

#[gpui_kit::test]
fn a_click_on_the_line_that_does_not_move_says_nothing(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    cx.update(|window, cx| window.click("split-handle", cx));
    frame(cx);
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn what_takes_the_pointer_is_wider_than_the_line_and_moves_no_pane(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let (line, zone) = (bounds("split-line", cx), bounds("split-handle", cx));
    let (pane, rest) = (bounds("split-pane", cx), bounds("split-rest", cx));
    assert_eq!(line.size.width, px(1.));
    assert_eq!(line.left(), pane.right());
    assert_eq!(rest.left(), line.right(), "only the line lies between them");
    assert!(zone.left() < pane.right() && zone.right() > rest.left());
    // Taken from over either pane.
    for aside in [-3., 3.] {
        let at = on_line(aside, cx);
        down(at, cx);
        drag_on(at + by(10.), cx);
        up(at + by(10.), cx);
    }
    assert_eq!(width(cx), px(320.));
    assert_eq!(told(&view, cx).len(), 4);
}

#[gpui_kit::test]
fn nothing_else_takes_the_pointer_while_the_line_is_dragged(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    down(at, cx);
    let sheet = bounds("split-sheet", cx);
    assert_eq!(sheet.origin, point(px(0.), px(0.)));
    assert_eq!(sheet.size, size(px(800.), px(600.)));
    // Past the most: the line stays, the pointer is well off it and over the other pane.
    drag_on(at + by(400.), cx);
    assert_eq!(told(&view, cx), [Changing(px(500.))]);
    assert!(cx.update(|_, cx| view.read(cx).hovered.is_empty()));
    up(at + by(400.), cx);
    assert!(cx.update(|window, _| window.try_find("split-sheet").is_none()));
}

#[gpui_kit::test]
fn a_release_outside_of_the_window_ends_the_drag(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    down(at, cx);
    up(point(px(-50.), px(900.)), cx);
    assert_eq!(told(&view, cx), [Changing(px(200.)), Done(px(200.))]);
    drag_on(at + by(100.), cx);
    assert_eq!(told(&view, cx), [], "the line is let go");
}

#[gpui_kit::test]
fn a_move_with_no_button_down_ends_the_drag(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    down(at, cx);
    drag_on(at + by(30.), cx);
    cx.update(|window, cx| window.pointer_move(at + by(90.), None, cx));
    frame(cx);
    assert_eq!(told(&view, cx), [Changing(px(330.)), Done(px(330.))]);
}

#[gpui_kit::test]
fn escape_during_a_drag_gives_back_the_size_from_before(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(0., cx);
    down(at, cx);
    drag_on(at + by(80.), cx);
    press("escape", cx);
    assert_eq!(told(&view, cx), [Changing(px(380.)), Done(px(300.))]);
    drag_on(at + by(150.), cx);
    up(at + by(150.), cx);
    assert_eq!(told(&view, cx), [], "the drag is over");
    advance(cx, PANEL * 2);
    assert_eq!(width(cx), px(300.));
}

#[gpui_kit::test]
fn the_line_is_one_stop_of_the_tab_key_with_the_ring(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    assert_eq!(seen::seen("split-focus-ring"), Some(0.0));
    tab(cx);
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("split-focus-ring"), Some(1.0));
    assert_eq!(
        cx.update(|window, _| window.find("split-handle").focused()),
        Some(true)
    );
}

#[gpui_kit::test]
fn the_arrows_move_the_line_by_a_step_and_shift_by_a_large_one(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    tab(cx);
    press("right", cx);
    assert_eq!(told(&view, cx), [Changing(px(310.)), Done(px(310.))]);
    press("shift-right", cx);
    assert_eq!(told(&view, cx), [Changing(px(410.)), Done(px(410.))]);
    press("left", cx);
    press("shift-left", cx);
    press("up", cx);
    advance(cx, PANEL * 2);
    assert_eq!(width(cx), px(300.), "up and down are not the line's");
}

#[gpui_kit::test]
fn home_and_end_go_to_the_least_and_the_most(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    tab(cx);
    press("home", cx);
    press("end", cx);
    assert_eq!(told(&view, cx), [Done(px(200.)), Done(px(500.))]);
    press("end", cx);
    press("right", cx);
    assert_eq!(told(&view, cx), [], "nothing moves past the most");
}

#[gpui_kit::test]
fn two_clicks_give_the_usual_size_back(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    cx.update(|window, cx| window.double_click("split-handle", cx));
    frame(cx);
    assert_eq!(told(&view, cx), [Done(px(280.))]);
    set(&view, cx, |host| {
        host.usual = None;
        host.size = px(400.);
    });
    advance(cx, PANEL * 2);
    cx.update(|window, cx| window.double_click("split-handle", cx));
    frame(cx);
    assert_eq!(
        told(&view, cx),
        [],
        "without a usual size, they ask nothing"
    );
}

#[gpui_kit::test]
fn a_size_given_outside_of_the_limits_is_drawn_within_them_and_nothing_is_said(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(cx);
    set(&view, cx, |host| host.max = px(250.));
    assert_eq!(width(cx), px(250.), "a window become smaller: at once");
    set(&view, cx, |host| host.max = px(500.));
    assert_eq!(width(cx), px(300.), "the application's size is there again");
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn the_least_wins_over_a_most_under_it(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    set(&view, cx, |host| host.max = px(120.));
    assert_eq!(width(cx), px(200.));
    let at = on_line(0., cx);
    down(at, cx);
    drag_on(at + by(100.), cx);
    drag_on(at + by(-100.), cx);
    up(at + by(-100.), cx);
    tab(cx);
    press("end", cx);
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn a_size_the_hand_did_not_drag_is_reached_over_a_moment(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    tab(cx);
    press("end", cx);
    advance(cx, PANEL / 4);
    let on_the_way = width(cx);
    assert!(
        px(300.) < on_the_way && on_the_way < px(500.),
        "{on_the_way}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(width(cx), px(500.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_line_jumps(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    tab(cx);
    press("end", cx);
    assert_eq!(width(cx), px(500.));
}

#[gpui_kit::test]
fn a_pane_on_the_right_grows_as_the_line_goes_left(cx: &mut TestAppContext) {
    let (view, cx) = host_of(SplitPane::Right, cx);
    let (pane, rest) = (bounds("split-pane", cx), bounds("split-rest", cx));
    assert!(rest.left() < pane.left());
    assert_eq!(pane.size.width, px(300.));
    let at = on_line(0., cx);
    down(at, cx);
    drag_on(at + by(-30.), cx);
    up(at + by(-30.), cx);
    assert_eq!(told(&view, cx), [Changing(px(330.)), Done(px(330.))]);
    tab(cx);
    press("left", cx);
    assert_eq!(told(&view, cx).last(), Some(&Done(px(340.))));
}

#[gpui_kit::test]
fn a_pane_above_changes_its_height(cx: &mut TestAppContext) {
    let (view, cx) = host_of(SplitPane::Above, cx);
    let (pane, rest) = (bounds("split-pane", cx), bounds("split-rest", cx));
    assert_eq!(pane.size.height, px(300.));
    assert_eq!(pane.size.width, px(800.));
    assert_eq!(rest.top(), pane.bottom() + px(1.));
    let at = bounds("split-handle", cx).center();
    down(at, cx);
    drag_on(at + point(px(0.), px(25.)), cx);
    up(at + point(px(0.), px(25.)), cx);
    assert_eq!(told(&view, cx), [Changing(px(325.)), Done(px(325.))]);
    tab(cx);
    press("down", cx);
    assert_eq!(told(&view, cx).last(), Some(&Done(px(335.))));
}
