//! Something carried from a list to a place that takes it: photographs from a `KeyList` to albums,
//! on GPUI's test platform.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{Carry, CarryPlace, KeyList, ListRow, carrying, presence, seen};
use gpui_kit::base::Root;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, Bounds, Context, CursorStyle, Entity, IntoElement, Modifiers, MouseButton,
    MouseExitEvent, ParentElement, Pixels, Point, Render, ScrollHandle, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

const PHOTOS: usize = 40;
const ROW: f32 = 36.;

/// What is carried: the numbers of the photographs.
#[derive(Clone)]
struct Photos(Vec<usize>);

/// Something else, which no album takes.
#[derive(Clone)]
struct Letter;

struct Host {
    scroll: ScrollHandle,
    chosen: usize,
    /// How many are carried with the one that is taken.
    several: usize,
    clicks: Vec<usize>,
    told: Vec<String>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = cx.entity();
        let (chosen, several) = (self.chosen, self.several);
        let (keys, clicked) = (host.clone(), host.clone());
        let list = KeyList::new("photos", "Photographs", &self.scroll, px(216.))
            .chosen(Some(chosen))
            .on_choose(move |n, _, cx| {
                keys.update(cx, |host, cx| {
                    host.chosen = n;
                    cx.notify();
                })
            })
            .uniform_rows(
                PHOTOS,
                px(ROW),
                |n| n.into(),
                move |n, _, _| {
                    let clicked = clicked.clone();
                    let photos = Photos((n..n + several).collect());
                    Carry::new(format!("take-{n}"), photos, format!("Photograph {n}"))
                        .count(several)
                        .child(
                            ListRow::new(format!("photo-{n}"), format!("Photograph {n}"))
                                .selected(n == chosen)
                                .on_click(move |_, _, cx| {
                                    clicked.update(cx, |host, _| host.clicks.push(n));
                                }),
                        )
                },
            );
        let place = |id: &'static str, takes: bool| {
            let host = host.clone();
            CarryPlace::new(id).takes(
                move |_: &Photos, _| takes,
                move |photos: &Photos, _, cx| {
                    let told = format!("{id} {:?}", photos.0);
                    host.update(cx, |host, _| host.told.push(told));
                },
            )
        };
        let row = |id: &'static str| ListRow::new(format!("{id}-row"), id);
        div()
            .flex()
            .gap(px(40.))
            .child(div().w(px(200.)).child(list))
            .child(
                div()
                    .w(px(200.))
                    .flex()
                    .flex_col()
                    .child(place("beach", true).child(row("beach")))
                    .child(place("closed", false).child(row("closed")))
                    .child(
                        place("trips", true)
                            .p(px(20.))
                            .child(place("alps", true).child(row("alps")))
                            .child(place("full", false).child(row("full"))),
                    )
                    .child(presence(
                        "coming",
                        carrying::<Photos>(cx).is_some(),
                        place("new", true).child(row("new")),
                    ))
                    .child(
                        Carry::new("take-letter", Letter, "Letter")
                            .child(ListRow::new("letter", "Letter")),
                    ),
            )
    }
}

impl Host {
    fn new() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            chosen: 0,
            several: 1,
            clicks: Vec::new(),
            told: Vec::new(),
        }
    }
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(|_, _| Host::new());
    frame(cx);
    advance(cx, PANEL * 2);
    (view, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn middle(id: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
    bounds(id, cx).center()
}

fn press(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    frame(cx);
}

fn pull(to: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    frame(cx);
}

fn release(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    frame(cx);
}

/// Takes what the row `id` stands for, and where from.
fn take(id: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
    let from = middle(id, cx);
    press(from, cx);
    pull(point(from.x + px(8.), from.y), cx);
    from
}

/// Holds it over `id` until everything is still.
fn over(id: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
    let at = middle(id, cx);
    pull(at, cx);
    advance(cx, PANEL * 2);
    at
}

fn carried(cx: &mut VisualTestContext) -> Option<Vec<usize>> {
    cx.update(|_, cx| carrying::<Photos>(cx).map(|photos| photos.0.clone()))
}

fn cursor(cx: &mut VisualTestContext) -> Option<CursorStyle> {
    cx.update(|_, cx| cx.active_drag_cursor_style())
}

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| view.read(cx).told.clone())
}

fn clicks(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| view.read(cx).clicks.clone())
}

fn scrolled(view: &Entity<Host>, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|_, cx| view.read(cx).scroll.offset().y)
}

/// Nothing is in the air any more, once the card is back.
fn at_rest(cx: &mut VisualTestContext) {
    advance(cx, PANEL * 2);
    assert!(!there("carried", cx), "the card is gone");
    assert!(!there("new", cx), "and the place that came with it");
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn a_press_that_hardly_moves_is_the_click_of_the_row(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let at = middle("photo-1", cx);
    press(at, cx);
    let near = point(at.x + px(3.), at.y);
    pull(near, cx);
    assert_eq!(carried(cx), None);
    release(near, cx);
    assert_eq!(clicks(&view, cx), [1]);
}

#[gpui_kit::test]
fn what_is_carried_follows_the_pointer_and_says_how_many_there_are(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let from = take("photo-1", cx);
    assert_eq!(carried(cx), Some(vec![1]));
    let first = bounds("carried", cx);
    assert!(!there("carried-count", cx), "one is not counted");
    assert!(first.size.width > px(60.), "its name is read: {first:?}");
    assert!(first.size.width < px(200.), "it is small: {first:?}");
    assert!(first.left() > from.x && first.top() > from.y);
    let shown = seen::seen("carried").unwrap();
    assert!(shown < 1., "it fades in: {shown}");
    pull(point(from.x + px(58.), from.y + px(30.)), cx);
    let then = bounds("carried", cx);
    assert_eq!(then.left() - first.left(), px(50.));
    assert_eq!(then.top() - first.top(), px(30.));
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("carried"), Some(1.));
    release(from, cx);
    at_rest(cx);

    view.update(cx, |host, cx| {
        host.several = 3;
        cx.notify();
    });
    frame(cx);
    take("photo-1", cx);
    assert_eq!(carried(cx), Some(vec![1, 2, 3]));
    assert!(there("carried-count", cx));
    cx.update(|window, _| assert!(window.try_find_by_label("3").is_some()));
}

#[gpui_kit::test]
fn a_place_that_takes_it_is_lit_and_told(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    take("photo-1", cx);
    assert!(!there("beach-over", cx));
    let at = middle("beach", cx);
    pull(at, cx);
    advance(cx, HOVER / 2);
    let t = seen::seen("beach-over").unwrap();
    assert!(0. < t && t < 1., "its light fades in: {t}");
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("beach-over"), Some(1.));
    assert_eq!(bounds("beach-over", cx), bounds("beach", cx));
    assert_eq!(cursor(cx), Some(CursorStyle::ClosedHand));
    release(at, cx);
    assert_eq!(told(&view, cx), ["beach [1]"]);
    assert_eq!(carried(cx), None);
    assert!(there("carried", cx), "the card fades where it was dropped");
    at_rest(cx);
    assert!(!there("beach-over", cx));
    assert!(clicks(&view, cx).is_empty());
}

#[gpui_kit::test]
fn a_place_that_refuses_shows_nothing_and_changes_the_cursor(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    take("photo-1", cx);
    let at = over("closed", cx);
    assert!(!there("closed-over", cx));
    assert_eq!(cursor(cx), Some(CursorStyle::OperationNotAllowed));
    over("beach", cx);
    assert_eq!(cursor(cx), Some(CursorStyle::ClosedHand));
    over("closed", cx);
    release(at, cx);
    at_rest(cx);
    assert!(told(&view, cx).is_empty());
}

#[gpui_kit::test]
fn the_innermost_place_is_the_one(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    take("photo-1", cx);
    let alps = over("alps", cx);
    assert!(there("alps-over", cx) && !there("trips-over", cx));
    // One that refuses inside one that takes it refuses.
    over("full", cx);
    assert!(!there("full-over", cx) && !there("trips-over", cx));
    let edge = bounds("trips", cx).origin + point(px(8.), px(8.));
    pull(edge, cx);
    advance(cx, HOVER * 2);
    assert!(there("trips-over", cx));
    over("alps", cx);
    release(alps, cx);
    assert_eq!(told(&view, cx), ["alps [1]"]);
}

#[gpui_kit::test]
fn a_place_takes_only_the_types_it_names(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    take("letter", cx);
    assert_eq!(carried(cx), None, "no photograph is carried");
    assert!(there("carried", cx));
    let at = over("beach", cx);
    assert!(!there("beach-over", cx));
    release(at, cx);
    at_rest(cx);
    assert!(told(&view, cx).is_empty());
}

#[gpui_kit::test]
fn a_place_may_exist_only_while_something_is_carried(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    assert!(!there("new", cx));
    let before = bounds("take-letter", cx).top();
    take("photo-2", cx);
    advance(cx, PANEL / 4);
    let mid = bounds("take-letter", cx).top();
    advance(cx, PANEL * 2);
    let whole = bounds("take-letter", cx).top();
    assert!(before < mid && mid < whole, "{before:?} {mid:?} {whole:?}");
    let at = over("new", cx);
    release(at, cx);
    assert_eq!(told(&view, cx), ["new [2]"]);
    at_rest(cx);
    assert_eq!(bounds("take-letter", cx).top(), before);
}

#[gpui_kit::test]
fn escape_gives_it_up_and_it_goes_back(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let from = take("photo-1", cx);
    let at = over("beach", cx);
    let held = bounds("carried", cx).left();
    cx.update(|window, cx| window.press("escape", cx));
    frame(cx);
    assert_eq!(carried(cx), None);
    advance(cx, PANEL / 4);
    let mid = bounds("carried", cx).left();
    assert!(from.x < mid && mid < held, "it is on its way: {mid:?}");
    // The button is still down: what it does next is nobody's.
    pull(from, cx);
    assert_eq!(carried(cx), None);
    release(from, cx);
    at_rest(cx);
    assert!(told(&view, cx).is_empty());
    assert!(clicks(&view, cx).is_empty());

    // And the next one is taken as the first was.
    take("photo-1", cx);
    over("beach", cx);
    release(at, cx);
    assert_eq!(told(&view, cx), ["beach [1]"]);
}

#[gpui_kit::test]
fn a_release_anywhere_else_gives_it_up(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let from = take("photo-1", cx);
    let nowhere = point(px(600.), px(500.));
    pull(nowhere, cx);
    release(nowhere, cx);
    assert_eq!(carried(cx), None);
    advance(cx, PANEL / 4);
    assert!(bounds("carried", cx).left() < nowhere.x, "it goes back");
    at_rest(cx);

    // Where it was taken from too, which is no click.
    take("photo-1", cx);
    release(from, cx);
    at_rest(cx);
    assert!(told(&view, cx).is_empty());
    assert!(clicks(&view, cx).is_empty());
    cx.update(|window, cx| window.click("photo-1", cx));
    assert_eq!(clicks(&view, cx), [1], "the row is clicked as before");
}

#[gpui_kit::test]
fn a_window_that_loses_the_focus_or_the_pointer_gives_it_up(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let from = take("photo-1", cx);
    let at = over("beach", cx);
    cx.deactivate_window();
    frame(cx);
    assert_eq!(carried(cx), None, "the focus");
    release(at, cx);
    at_rest(cx);

    take("photo-1", cx);
    cx.simulate_event(MouseExitEvent {
        position: at,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    frame(cx);
    assert_eq!(carried(cx), None, "the pointer");
    release(from, cx);
    at_rest(cx);

    // The button came up where nothing told of it.
    take("photo-1", cx);
    cx.simulate_mouse_move(at, None, Modifiers::default());
    frame(cx);
    assert_eq!(carried(cx), None, "the button");
    at_rest(cx);
    assert!(told(&view, cx).is_empty());
}

#[gpui_kit::test]
fn a_long_list_scrolls_when_something_is_held_near_its_edges(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let from = take("photo-1", cx);
    let list = bounds("photos", cx);
    pull(point(from.x, list.bottom() - px(4.)), cx);
    advance(cx, Duration::from_millis(600));
    let down = scrolled(&view, cx);
    assert!(down < px(-150.), "it scrolls by itself: {down:?}");
    pull(list.center(), cx);
    let held = scrolled(&view, cx);
    advance(cx, Duration::from_millis(200));
    assert_eq!(scrolled(&view, cx), held, "its middle holds it still");
    // The row it was taken from is out of sight: the card goes to the edge it went past.
    assert!(!there("photo-1", cx));
    let start = bounds("carried", cx).top();
    cx.update(|window, cx| window.press("escape", cx));
    frame(cx);
    advance(cx, PANEL / 2);
    let mid = bounds("carried", cx).top();
    assert!(list.top() < mid && mid < start, "{mid:?} under {start:?}");
    release(list.center(), cx);
    at_rest(cx);

    let edge = point(from.x, list.top() + px(4.));
    take("letter", cx);
    pull(edge, cx);
    advance(cx, Duration::from_secs(3));
    assert_eq!(scrolled(&view, cx), px(0.), "up to its very top");
    release(edge, cx);
    at_rest(cx);
}

#[gpui_kit::test]
fn a_place_that_moves_under_a_still_pointer_is_found(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    let from = take("photo-1", cx);
    advance(cx, PANEL * 2);
    let at = middle("new", cx);
    release(from, cx);
    at_rest(cx);
    // Held where the place is not yet: it unfolds under the pointer, which does not move again.
    press(from, cx);
    pull(at, cx);
    assert!(!there("new-over", cx));
    advance(cx, PANEL * 2);
    assert!(there("new-over", cx));
}

#[gpui_kit::test]
fn the_keys_of_the_list_go_on_and_carry_nothing(cx: &mut TestAppContext) {
    init(cx);
    // In the root of an application's window, which moves the focus with Tab.
    let view = cx.new(|_| Host::new());
    let inside = view.clone();
    let (_, cx) = cx.add_window_view(|window, cx| Root::new(inside, window, cx));
    frame(cx);
    advance(cx, PANEL * 2);
    for key in ["tab", "down", "down", "space", "enter"] {
        cx.update(|window, cx| window.press(key, cx));
        frame(cx);
    }
    assert_eq!(cx.update(|_, cx| view.read(cx).chosen), 2);
    assert_eq!(carried(cx), None);
    // Escape is the list's again once nothing is carried.
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_everything_jumps(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    take("photo-1", cx);
    assert_eq!(seen::seen("carried"), Some(1.));
    let at = middle("beach", cx);
    pull(at, cx);
    frame(cx);
    assert_eq!(seen::seen("beach-over"), Some(1.));
    cx.update(|window, cx| window.press("escape", cx));
    frame(cx);
    assert!(!there("carried", cx), "it is back at once");
    assert!(!there("beach-over", cx));
    release(at, cx);
    // Scrolling is what the hand asks for, not a decoration.
    let list = bounds("photos", cx);
    take("photo-1", cx);
    pull(point(list.center().x, list.bottom() - px(4.)), cx);
    advance(cx, Duration::from_millis(300));
    assert!(scrolled(&view, cx) < px(-50.));
}
