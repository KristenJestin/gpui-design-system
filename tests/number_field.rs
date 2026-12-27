//! The number field: its buttons step and repeat while held, the arrows and the wheel step it,
//! a number typed is checked on Enter or as the focus leaves, Escape gives back the value, and
//! the application is told of a change that goes on and of one that is done.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::TOOLTIP;
use gpui_design_system::{NumberChange, NumberField, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement, Point, Render, ScrollDelta, ScrollHandle, StatefulInteractiveElement as _,
    Styled, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div, point, px,
};

use NumberChange::{Changing, Done};

struct Host {
    value: f64,
    disabled: bool,
    gone: bool,
    told: Vec<NumberChange>,
    scroll: ScrollHandle,
    other: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let field = NumberField::new("delay", "Delay", self.value)
            .min(0.)
            .max(100.)
            .step(5.)
            .decimals(1)
            .unit("ms")
            .disabled(self.disabled)
            .on_change(move |change, _, cx| {
                this.update(cx, |host, cx| {
                    host.value = change.value();
                    host.told.push(change);
                    cx.notify();
                })
                .ok();
            });
        // A page that scrolls, the field near its top.
        div().size_full().child(
            div()
                .id("page")
                .h(px(200.))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(div().track_focus(&self.other).h(px(20.)))
                .child(div().w(px(200.)).children((!self.gone).then_some(field)))
                .child(div().h(px(600.)))
                .test_support(),
        )
    }
}

fn host(value: f64, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, cx| Host {
        value,
        disabled: false,
        gone: false,
        told: Vec::new(),
        scroll: ScrollHandle::new(),
        other: cx.focus_handle(),
    });
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click(id, cx));
    frame(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
}

/// Types `text` over what the field holds, which has the focus.
fn retype(text: &str, cx: &mut VisualTestContext) {
    press("ctrl-a", cx);
    let text = text.to_owned();
    cx.update(|window, cx| window.input(&text, cx));
    frame(cx);
}

/// What the field, which has the focus, shows.
fn shown(cx: &mut VisualTestContext) -> String {
    press("ctrl-a", cx);
    press("ctrl-c", cx);
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default()
}

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<NumberChange> {
    cx.update(|_, cx| view.read(cx).told.clone())
}

fn forget(view: &Entity<Host>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| view.update(cx, |host, _| host.told.clear()));
}

fn value(view: &Entity<Host>, cx: &mut VisualTestContext) -> f64 {
    cx.update(|_, cx| view.read(cx).value)
}

fn middle(id: &'static str, cx: &mut VisualTestContext) -> Point<gpui_kit::Pixels> {
    cx.update(|window, _| window.find(id).bounds().center())
}

fn page(view: &Entity<Host>, cx: &mut VisualTestContext) -> f32 {
    cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y))
}

fn wheel(lines: f32, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.scroll("delay", ScrollDelta::Lines(point(0., lines)), cx);
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_arrows_step_the_number_and_shift_steps_ten_times(cx: &mut TestAppContext) {
    let (view, cx) = host(20., cx);
    click("delay-text", cx);
    press("up", cx);
    assert_eq!(told(&view, cx), [Changing(25.), Done(25.)]);
    forget(&view, cx);
    press("shift-up", cx);
    assert_eq!(value(&view, cx), 75.);
    press("down", cx);
    assert_eq!(value(&view, cx), 70.);
    press("shift-down", cx);
    assert_eq!(value(&view, cx), 20.);
    assert_eq!(shown(cx), "20.0");
}

#[gpui_kit::test]
fn a_number_never_leaves_its_limits(cx: &mut TestAppContext) {
    let (view, cx) = host(98., cx);
    click("delay-text", cx);
    press("up", cx);
    assert_eq!(value(&view, cx), 100.);
    forget(&view, cx);
    press("up", cx);
    click("delay-increase", cx);
    assert_eq!(told(&view, cx), [], "nothing moves past the most");
    click("delay-decrease", cx);
    assert_eq!(told(&view, cx), [Changing(95.), Done(95.)]);
}

#[gpui_kit::test]
fn a_held_button_repeats_and_is_done_on_release(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    let at = middle("delay-increase", cx);
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    assert_eq!(told(&view, cx), [Changing(55.)], "a step as it goes down");
    advance(cx, Duration::from_millis(700));
    let held = told(&view, cx);
    assert!(held.len() > 3, "it repeats: {held:?}");
    assert!(held.iter().all(|c| matches!(c, Changing(_))), "{held:?}");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    let all = told(&view, cx);
    let last = value(&view, cx);
    assert_eq!(all.last(), Some(&Done(last)));
    forget(&view, cx);
    advance(cx, Duration::from_millis(600));
    assert_eq!(told(&view, cx), [], "nothing after the release");
}

#[gpui_kit::test]
fn a_field_that_goes_while_held_says_where_it_ended(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    let at = middle("delay-increase", cx);
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.gone = true;
            cx.notify();
        })
    });
    frame(cx);
    frame(cx);
    assert_eq!(told(&view, cx), [Changing(55.), Done(55.)]);
}

#[gpui_kit::test]
fn typing_is_free_until_enter_and_a_comma_is_a_point(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    click("delay-text", cx);
    retype("12,5", cx);
    assert_eq!(told(&view, cx), [], "nothing is said while it is typed");
    press("enter", cx);
    assert_eq!(told(&view, cx), [Done(12.5)]);
    assert_eq!(shown(cx), "12.5");
}

#[gpui_kit::test]
fn what_was_typed_is_checked_as_the_focus_leaves(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    // GPUI tells of a focus that leaves only in an active window.
    cx.update(|window, _| window.activate_window());
    frame(cx);
    click("delay-text", cx);
    retype("400", cx);
    let other = cx.update(|_, cx| view.read(cx).other.clone());
    cx.update(|window, cx| window.focus(&other, cx));
    frame(cx);
    assert_eq!(told(&view, cx), [Done(100.)]);
    click("delay-text", cx);
    assert_eq!(shown(cx), "100.0");
}

#[gpui_kit::test]
fn what_is_no_number_gives_way_to_the_value(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    click("delay-text", cx);
    retype("soon", cx);
    press("enter", cx);
    assert_eq!(told(&view, cx), []);
    assert_eq!(shown(cx), "50.0");
}

#[gpui_kit::test]
fn escape_gives_back_the_value_before(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    click("delay-text", cx);
    retype("7", cx);
    press("escape", cx);
    assert_eq!(told(&view, cx), []);
    assert_eq!(shown(cx), "50.0");
}

#[gpui_kit::test]
fn the_wheel_steps_a_field_that_has_the_focus_and_the_page_stays(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    click("delay-text", cx);
    wheel(1., cx);
    assert_eq!(told(&view, cx), [Changing(55.)]);
    forget(&view, cx);
    wheel(-1., cx);
    wheel(-1., cx);
    assert_eq!(value(&view, cx), 45.);
    assert_eq!(page(&view, cx), 0., "the page behind does not scroll");
    advance(cx, Duration::from_millis(500));
    assert_eq!(told(&view, cx).last(), Some(&Done(45.)));
}

#[gpui_kit::test]
fn a_wheel_passing_over_a_field_scrolls_the_page(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    wheel(-1., cx);
    assert_eq!(told(&view, cx), []);
    assert!(page(&view, cx) < 0., "the page scrolled");
}

#[gpui_kit::test]
fn the_wheel_steps_a_field_the_pointer_rests_on(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    cx.update(|window, cx| window.hover("delay", cx));
    advance(cx, TOOLTIP * 2);
    wheel(-1., cx);
    assert_eq!(told(&view, cx), [Changing(45.)]);
    assert_eq!(page(&view, cx), 0.);
}

#[gpui_kit::test]
fn a_disabled_number_field_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.disabled = true;
            cx.notify();
        })
    });
    frame(cx);
    click("delay-increase", cx);
    click("delay-text", cx);
    press("up", cx);
    cx.update(|window, cx| window.hover("delay", cx));
    advance(cx, TOOLTIP * 2);
    wheel(-1., cx);
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn the_unit_stands_beside_the_number(cx: &mut TestAppContext) {
    let (_, cx) = host(50., cx);
    let (text, unit) = cx.update(|window, _| {
        (
            window.find("delay-text").bounds(),
            window.find("delay-unit").bounds(),
        )
    });
    assert!(unit.left() >= text.right(), "{text:?} {unit:?}");
    click("delay-text", cx);
    assert_eq!(shown(cx), "50.0", "it is not part of what is typed");
}

#[gpui_kit::test]
fn a_value_the_application_changes_is_shown(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.value = 8.;
            cx.notify();
        })
    });
    frame(cx);
    click("delay-text", cx);
    assert_eq!(shown(cx), "8.0");
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn with_reduced_motion_the_ring_of_a_number_field_jumps(cx: &mut TestAppContext) {
    let (_, cx) = host(50., cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click("delay-text", cx);
    assert_eq!(seen::seen("delay-ring"), Some(1.0));
    // What the click itself asked for, then nothing more.
    pending_frames(cx);
    assert_eq!(pending_frames(cx), 0);
}
