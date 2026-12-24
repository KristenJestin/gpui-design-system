//! A button that acts for as long as it is held: told `true` when it starts and `false` when it
//! ends, once each, whatever ends it.

mod common;

use common::{advance, init};
use gpui_design_system::{Button, motion};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, ParentElement, Pixels, Point, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};

struct Page {
    /// What the button told, in order.
    told: Vec<bool>,
    clicks: usize,
    disabled: bool,
    gone: bool,
    focus: FocusHandle,
    elsewhere: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = Button::secondary("before", "Before")
            .track_focus(&self.focus)
            .disabled(self.disabled)
            .on_click(cx.listener(|page, _, _, _| page.clicks += 1))
            .on_hold(cx.listener(|page, held: &bool, _, cx| {
                page.told.push(*held);
                cx.notify();
            }));
        div()
            .size_full()
            .flex()
            .gap(px(20.))
            .children((!self.gone).then_some(button))
            .child(div().track_focus(&self.elsewhere).size(px(20.)))
    }
}

fn page(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let (page, cx) = cx.add_window_view(|_, cx| Page {
        told: Vec::new(),
        clicks: 0,
        disabled: false,
        gone: false,
        focus: cx.focus_handle().tab_stop(true),
        elsewhere: cx.focus_handle(),
    });
    cx.simulate_resize(size(px(400.), px(200.)));
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (page, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn told(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<bool> {
    page.read_with(cx, |page, _| page.told.clone())
}

fn change(page: &Entity<Page>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Page)) {
    page.update(cx, |page, cx| {
        f(page);
        cx.notify();
    });
    draw(cx);
}

fn centre(cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.update(|window, _| window.find("before").bounds().center())
}

fn outside() -> Point<Pixels> {
    point(px(300.), px(150.))
}

fn press(cx: &mut VisualTestContext) {
    let at = centre(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
}

fn release(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
}

fn focus_button(page: &Entity<Page>, cx: &mut VisualTestContext) {
    let focus = page.read_with(cx, |page, _| page.focus.clone());
    cx.update(|window, cx| window.focus(&focus, cx));
    draw(cx);
}

fn focus_elsewhere(page: &Entity<Page>, cx: &mut VisualTestContext) {
    let focus = page.read_with(cx, |page, _| page.elsewhere.clone());
    cx.update(|window, cx| window.focus(&focus, cx));
    draw(cx);
}

fn key_down(key: &'static str, is_held: bool, cx: &mut VisualTestContext) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held,
        prefer_character_input: false,
    });
    draw(cx);
}

fn key_up(key: &'static str, cx: &mut VisualTestContext) {
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    });
    draw(cx);
}

/// How high the button's fill is drawn: a pressed one shrinks.
fn drawn(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.find("before-surface").bounds().size.height)
}

#[gpui_kit::test]
fn a_press_holds_and_its_release_lets_go(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    assert_eq!(told(&page, cx), [true]);
    let at = centre(cx);
    release(at, cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn released_outside_of_the_button_it_lets_go(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    cx.simulate_mouse_move(outside(), MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(told(&page, cx), [true], "leaving it does not let go");
    release(outside(), cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn another_mouse_button_holds_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let at = centre(cx);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    assert_eq!(told(&page, cx), Vec::<bool>::new());
}

#[gpui_kit::test]
fn space_and_enter_hold_while_they_are_down(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    focus_button(&page, cx);
    for key in ["space", "enter"] {
        page.update(cx, |page, _| page.told.clear());
        key_down(key, false, cx);
        assert_eq!(told(&page, cx), [true], "{key} down");
        key_up(key, cx);
        assert_eq!(told(&page, cx), [true, false], "{key} up");
    }
}

#[gpui_kit::test]
fn a_key_that_repeats_holds_once(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    focus_button(&page, cx);
    key_down("space", false, cx);
    key_down("space", true, cx);
    key_down("space", true, cx);
    key_up("space", cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn a_key_with_a_modifier_holds_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    focus_button(&page, cx);
    key_down("ctrl-space", false, cx);
    key_up("ctrl-space", cx);
    assert_eq!(told(&page, cx), Vec::<bool>::new());
}

#[gpui_kit::test]
fn what_started_the_hold_is_what_ends_it(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    focus_button(&page, cx);
    key_down("space", false, cx);
    press(cx);
    let at = centre(cx);
    release(at, cx);
    key_up("enter", cx);
    assert_eq!(told(&page, cx), [true], "space is still down");
    key_up("space", cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn the_focus_leaving_ends_a_hold_by_a_key(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    focus_button(&page, cx);
    key_down("space", false, cx);
    focus_elsewhere(&page, cx);
    assert_eq!(told(&page, cx), [true, false]);
    // Neither the repeat nor the release of the key, back on the button, says anything more.
    focus_button(&page, cx);
    key_down("space", true, cx);
    key_up("space", cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn the_focus_leaving_ends_a_hold_by_the_pointer(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    focus_elsewhere(&page, cx);
    assert_eq!(told(&page, cx), [true, false]);
    release(outside(), cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn a_window_no_longer_active_ends_the_hold(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    cx.deactivate_window();
    draw(cx);
    assert_eq!(told(&page, cx), [true, false]);
    release(outside(), cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn disabled_while_held_it_lets_go(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    change(&page, cx, |page| page.disabled = true);
    assert_eq!(told(&page, cx), [true, false]);
    release(outside(), cx);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn a_disabled_button_is_not_held(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, cx, |page| page.disabled = true);
    focus_button(&page, cx);
    press(cx);
    let at = centre(cx);
    release(at, cx);
    key_down("space", false, cx);
    key_up("space", cx);
    assert_eq!(told(&page, cx), Vec::<bool>::new());
}

#[gpui_kit::test]
fn no_longer_drawn_while_held_it_lets_go(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    change(&page, cx, |page| page.gone = true);
    assert_eq!(told(&page, cx), [true, false]);
    release(outside(), cx);
    change(&page, cx, |page| page.gone = false);
    assert_eq!(told(&page, cx), [true, false]);
}

#[gpui_kit::test]
fn a_held_button_is_not_clicked(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx);
    let at = centre(cx);
    release(at, cx);
    focus_button(&page, cx);
    key_down("enter", false, cx);
    key_up("enter", cx);
    page.read_with(cx, |page, _| {
        assert_eq!(page.clicks, 0);
        assert_eq!(page.told, [true, false, true, false]);
    });
}

#[gpui_kit::test]
fn held_it_is_drawn_pressed_and_comes_back_up(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    focus_button(&page, cx);
    let up = drawn(cx);
    key_down("space", false, cx);
    advance(cx, motion::PRESS * 3);
    draw(cx);
    assert!(drawn(cx) < up, "down while held");
    // Let go by what is not the key's release: it comes up all the same.
    cx.deactivate_window();
    draw(cx);
    advance(cx, motion::PRESS * 3);
    draw(cx);
    assert_eq!(drawn(cx), up);
}
