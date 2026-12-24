//! Two versions of a picture, one over the other, and the line carried across them: it only says
//! where one stops and the other starts. Dragged or moved by the keys, it tells the application its
//! place as a share of the width.

mod common;

use common::{advance, flick, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{Curtain, CurtainChange, seen};
use gpui_kit::base::Root;
use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Render, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, point, px, size,
};

use CurtainChange::Done;

struct Host {
    share: f32,
    names: bool,
    gone: bool,
    told: Vec<CurtainChange>,
    /// What was pressed under the curtain, in order.
    pressed: Vec<&'static str>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let side = |id: &'static str| {
            let host = cx.entity().downgrade();
            div()
                .id(id)
                .size_full()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    host.update(cx, |host, _| host.pressed.push(id)).ok();
                })
                .child(id)
                .test_support()
        };
        let mut curtain = Curtain::new("curtain", "Place of the line", self.share)
            .before(side("first"))
            .after(side("second"))
            .on_move(move |change, _, cx| {
                this.update(cx, |host, cx| {
                    host.share = change.share();
                    host.told.push(change);
                    cx.notify();
                })
                .ok();
            });
        if self.names {
            curtain = curtain.names("Draft", "Final");
        }
        div().size_full().children((!self.gone).then_some(curtain))
    }
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|_| Host {
            share: 0.5,
            names: false,
            gone: false,
            told: Vec::new(),
            pressed: Vec::new(),
        });
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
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

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<CurtainChange> {
    cx.update(|_, cx| view.update(cx, |host, _| std::mem::take(&mut host.told)))
}

/// What was told, in hundredths, so that a float's last digit is not what a scenario is about.
fn hundredths(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<(bool, i32)> {
    told(view, cx)
        .into_iter()
        .map(|change| {
            let done = matches!(change, Done(_));
            (done, (change.share() * 100.).round() as i32)
        })
        .collect()
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

/// Where the line is drawn, from the left of the curtain.
fn line_at(cx: &mut VisualTestContext) -> Pixels {
    bounds("curtain-line", cx).center().x
}

/// The middle of the knob.
fn on_line(cx: &mut VisualTestContext) -> Point<Pixels> {
    bounds("curtain-handle", cx).center()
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

#[gpui_kit::test]
fn a_press_and_a_release_in_the_same_update_end_the_gesture(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(cx);
    flick(at, at + point(px(80.), px(0.)), cx);
    assert_eq!(hundredths(&view, cx), [(false, 60), (true, 60)]);
    frame(cx);
    cx.simulate_mouse_move(at, None, Default::default());
    assert_eq!(hundredths(&view, cx), [], "done once");
}

#[gpui_kit::test]
fn a_curtain_that_goes_while_held_says_where_it_ended(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(cx);
    down(at, cx);
    cx.update(|window, cx| {
        window.pointer_move(at + point(px(80.), px(0.)), Some(MouseButton::Left), cx)
    });
    frame(cx);
    set(&view, cx, |host| host.gone = true);
    frame(cx);
    assert_eq!(hundredths(&view, cx), [(false, 60), (true, 60)]);
}

#[gpui_kit::test]
fn the_line_uncovers_without_moving(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let whole = bounds("curtain", cx);
    assert_eq!(whole.size, size(px(800.), px(600.)));
    for share in [0.5, 0.2, 0., 1.] {
        set(&view, cx, |host| host.share = share);
        advance(cx, PANEL * 2);
        for id in ["curtain-before", "curtain-after", "first", "second"] {
            assert_eq!(bounds(id, cx), whole, "{id} at {share}");
        }
        assert!(
            (line_at(cx) - px(800. * share)).abs() <= px(1.),
            "the line at {share}: {}",
            line_at(cx)
        );
    }
}

#[gpui_kit::test]
fn the_line_follows_the_pointer_out_of_the_window(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(cx);
    down(at, cx);
    assert_eq!(told(&view, cx), [], "taking it asks for nothing");
    drag_on(at + by(80.), cx);
    assert_eq!(hundredths(&view, cx), [(false, 60)]);
    assert!((line_at(cx) - px(480.)).abs() <= px(1.), "at once");
    assert_eq!(bounds("curtain-sheet", cx).size, size(px(800.), px(600.)));
    drag_on(point(px(-50.), px(900.)), cx);
    up(point(px(-50.), px(900.)), cx);
    assert_eq!(hundredths(&view, cx), [(false, 0), (true, 0)]);
    drag_on(at, cx);
    assert_eq!(told(&view, cx), [], "the line is let go");
    assert!(cx.update(|window, _| window.try_find("curtain-sheet").is_none()));
}

#[gpui_kit::test]
fn escape_gives_back_the_place_from_before(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = on_line(cx);
    down(at, cx);
    drag_on(at + by(160.), cx);
    press("escape", cx);
    assert_eq!(hundredths(&view, cx), [(false, 70), (true, 50)]);
    drag_on(at + by(200.), cx);
    up(at + by(200.), cx);
    assert_eq!(told(&view, cx), [], "the drag is over");
    advance(cx, PANEL * 2);
    assert!((line_at(cx) - px(400.)).abs() <= px(1.));
}

#[gpui_kit::test]
fn the_line_moves_with_the_keys(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    press("tab", cx);
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("curtain-focus-ring"), Some(1.0));
    press("right", cx);
    assert_eq!(hundredths(&view, cx), [(false, 51), (true, 51)]);
    press("shift-right", cx);
    assert_eq!(hundredths(&view, cx), [(false, 61), (true, 61)]);
    press("left", cx);
    press("shift-left", cx);
    assert_eq!(hundredths(&view, cx).last(), Some(&(true, 50)));
    press("home", cx);
    press("end", cx);
    assert_eq!(hundredths(&view, cx), [(true, 0), (true, 100)]);
    press("right", cx);
    assert_eq!(told(&view, cx), [], "nothing moves past the end");
    press("shift-left", cx);
    told(&view, cx);
    advance(cx, PANEL * 2);
    cx.update(|window, cx| window.double_click("curtain-handle", cx));
    frame(cx);
    assert_eq!(hundredths(&view, cx), [(true, 50)], "the middle");
}

#[gpui_kit::test]
fn the_rest_of_the_picture_stays_the_application_s(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    for x in [100., 700.] {
        let at = point(px(x), px(100.));
        down(at, cx);
        drag_on(at + by(150.), cx);
        up(at + by(150.), cx);
    }
    assert_eq!(
        told(&view, cx),
        [],
        "a drag from elsewhere is not the line's"
    );
    // Each side takes the pointer on its own side of the line, and there alone.
    let pressed = cx.update(|_, cx| view.read(cx).pressed.clone());
    assert_eq!(pressed, ["first", "second"]);
}

#[gpui_kit::test]
fn a_place_the_hand_did_not_drag_is_reached_over_a_moment(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    press("tab", cx);
    press("end", cx);
    advance(cx, PANEL / 4);
    let on_the_way = line_at(cx);
    assert!(
        px(400.) < on_the_way && on_the_way < px(800.),
        "{on_the_way}"
    );
    advance(cx, PANEL * 2);
    assert!((line_at(cx) - px(800.)).abs() <= px(1.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_curtain_jumps(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    press("tab", cx);
    press("end", cx);
    assert!((line_at(cx) - px(800.)).abs() <= px(1.));
}

#[gpui_kit::test]
fn a_name_fades_while_the_line_is_over_it(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    set(&view, cx, |host| host.names = true);
    advance(cx, PANEL * 2);
    let first = bounds("curtain-before-name", cx);
    let second = bounds("curtain-after-name", cx);
    assert!(first.right() < px(400.) && second.left() > px(400.));
    assert_eq!(seen::seen("curtain-before-name"), Some(1.));
    assert_eq!(seen::seen("curtain-after-name"), Some(1.));
    set(&view, cx, |host| {
        host.share = f32::from(first.center().x) / 800.
    });
    advance(cx, PANEL * 3);
    assert_eq!(seen::seen("curtain-before-name"), Some(0.));
    assert_eq!(seen::seen("curtain-after-name"), Some(1.));
    set(&view, cx, |host| {
        host.share = f32::from(second.center().x) / 800.
    });
    advance(cx, PANEL * 3);
    assert_eq!(seen::seen("curtain-before-name"), Some(1.));
    assert_eq!(seen::seen("curtain-after-name"), Some(0.));
}
