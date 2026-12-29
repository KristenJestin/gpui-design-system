//! The slider: pressed or dragged along its line, moved by the keys, typed beside it, and the
//! application told of a change that goes on and of one that is done.

mod common;

use common::{advance, flick, init, init_as, pending_frames};
use gpui_design_system::appearance::{self, Appearance, Source};
use gpui_design_system::color::contrast;
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::theme::{Shade, palette};
use gpui_design_system::{Identity, NumberChange, Palette, Slider, Theme, seen};
use gpui_kit::base::Root;
use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, ParentElement, Pixels, Point, Render,
    ScrollDelta, ScrollHandle, StatefulInteractiveElement as _, Styled, TestAppContext,
    TestSupportExt as _, VisualTestContext, Window, div, point, px, size,
};

use NumberChange::{Changing, Done};

struct Host {
    value: f64,
    max: f64,
    step: f64,
    mark: Option<f64>,
    mixed: bool,
    disabled: bool,
    driven: bool,
    gone: bool,
    percent: bool,
    metres: bool,
    width: f32,
    told: Vec<NumberChange>,
    scroll: ScrollHandle,
    other: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let mut slider = Slider::new("s", "Amount", self.value, 0.0..=self.max)
            .step(self.step)
            .disabled(self.disabled)
            .driven(self.driven)
            .on_change(move |change, _, cx| {
                this.update(cx, |host, cx| {
                    host.value = change.value();
                    host.mixed = false;
                    host.told.push(change);
                    cx.notify();
                })
                .ok();
            });
        if let Some(mark) = self.mark {
            slider = slider.mark(mark);
        }
        if self.mixed {
            slider = slider.mixed("Mixed");
        }
        if self.percent {
            slider = slider.written(
                |value| format!("{value:.0} %"),
                |text| text.trim_end_matches('%').trim().parse().ok(),
            );
        }
        if self.metres {
            // Whole centimetres are written without their millimetres.
            slider = slider.written(
                |value| match format!("{value:.3}").strip_suffix('0') {
                    Some(short) => format!("{short} m"),
                    None => format!("{value:.3} m"),
                },
                |text| text.trim_end_matches('m').trim().parse().ok(),
            );
        }
        // A page that scrolls, the slider near its top.
        div().size_full().child(
            div()
                .id("page")
                .h(px(200.))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(div().track_focus(&self.other).h(px(20.)))
                .child(
                    div()
                        .w(px(self.width))
                        .children((!self.gone).then_some(slider)),
                )
                .child(div().h(px(600.)))
                .test_support(),
        )
    }
}

fn host(value: f64, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    window(value, cx)
}

fn window(value: f64, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            value,
            max: 100.,
            step: 1.,
            mark: None,
            mixed: false,
            disabled: false,
            driven: false,
            gone: false,
            percent: false,
            metres: false,
            width: 300.,
            told: Vec::new(),
            scroll: ScrollHandle::new(),
            other: cx.focus_handle(),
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

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<NumberChange> {
    cx.update(|_, cx| view.update(cx, |host, _| std::mem::take(&mut host.told)))
}

fn value(view: &Entity<Host>, cx: &mut VisualTestContext) -> f64 {
    cx.update(|_, cx| view.read(cx).value)
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

fn drawn(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id).is_some())
}

/// The point of the line that stands for `value`, between 0 and 100: the middle of the knob goes
/// from half a knob in from one end to half a knob in from the other.
fn at(value: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
    let line = bounds("s-track", cx);
    let x = line.left() + px(6.) + (line.size.width - px(12.)) * (value / 100.);
    point(x, line.center().y)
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

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click(id, cx));
    frame(cx);
}

fn input(text: &str, cx: &mut VisualTestContext) {
    let text = text.to_owned();
    cx.update(|window, cx| window.input(&text, cx));
    frame(cx);
}

/// What the open field, which has the focus, holds.
fn typed(cx: &mut VisualTestContext) -> String {
    press("ctrl-a", cx);
    press("ctrl-c", cx);
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default()
}

/// Puts the keyboard on the line: it is the window's one stop of the Tab key.
fn tab(cx: &mut VisualTestContext) {
    press("tab", cx);
}

fn key_down(key: &'static str, is_held: bool, cx: &mut VisualTestContext) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held,
        prefer_character_input: false,
    });
    frame(cx);
}

fn key_up(key: &'static str, cx: &mut VisualTestContext) {
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    });
    frame(cx);
}

#[gpui_kit::test]
fn a_press_on_the_row_takes_the_value_there_and_is_done_on_release(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    let track = bounds("s-track", cx);
    assert!(
        track.size.height >= px(26.),
        "the whole row takes the press"
    );
    // At the top of the row, well off the line.
    let high = point(at(30., cx).x, track.top() + px(1.));
    down(high, cx);
    assert_eq!(told(&view, cx), [Changing(30.)]);
    up(high, cx);
    assert_eq!(told(&view, cx), [Done(30.)]);
    // Where it already is: nothing to say.
    let same = at(30., cx);
    down(same, cx);
    up(same, cx);
    assert_eq!(told(&view, cx), []);
    assert_eq!(
        seen::seen("s-focus-ring"),
        Some(0.),
        "a press shows no ring"
    );
}

#[gpui_kit::test]
fn a_drag_is_followed_outside_the_window_and_is_one_change_done(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    let start = at(50., cx);
    down(start, cx);
    drag_on(point(px(2000.), px(900.)), cx);
    assert_eq!(told(&view, cx), [Changing(100.)]);
    drag_on(point(px(-400.), px(-50.)), cx);
    assert_eq!(told(&view, cx), [Changing(0.)]);
    up(point(px(-400.), px(-50.)), cx);
    assert_eq!(told(&view, cx), [Done(0.)]);
    // Let go: the pointer moves nothing any more.
    let past = at(70., cx);
    cx.simulate_mouse_move(past, None, Default::default());
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn a_line_disabled_under_a_drag_says_where_it_ended(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    down(at(60., cx), cx);
    set(&view, cx, |host| host.disabled = true);
    assert_eq!(told(&view, cx), [Changing(60.), Done(60.)]);
    assert!(!drawn("s-sheet", cx));
}

#[gpui_kit::test]
fn a_press_and_a_release_in_the_same_update_end_the_gesture(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    let spot = at(30., cx);
    flick(spot, spot, cx);
    assert_eq!(told(&view, cx), [Changing(30.), Done(30.)]);
    frame(cx);
    assert!(!drawn("s-sheet", cx));
    let past = at(70., cx);
    cx.simulate_mouse_move(past, None, Default::default());
    assert_eq!(told(&view, cx), [], "done once");
}

#[gpui_kit::test]
fn a_slider_that_goes_while_held_says_where_it_ended(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    down(at(60., cx), cx);
    set(&view, cx, |host| host.gone = true);
    frame(cx);
    assert_eq!(told(&view, cx), [Changing(60.), Done(60.)]);
}

#[gpui_kit::test]
fn the_wheel_scrolls_the_page_and_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    // Even with the keyboard on the line.
    tab(cx);
    cx.update(|window, cx| {
        window.scroll("s-track", ScrollDelta::Lines(point(0., -2.)), cx);
    });
    frame(cx);
    assert_eq!(told(&view, cx), []);
    let offset = cx.update(|_, cx| view.read(cx).scroll.offset().y);
    assert!(offset < px(0.), "the page scrolled: {offset:?}");
}

#[gpui_kit::test]
fn the_keys_step_the_value_and_a_key_held_is_done_on_release(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    tab(cx);
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("s-focus-ring"), Some(1.), "the keyboard is seen");
    for (key, to) in [
        ("right", 51.),
        ("shift-right", 61.),
        ("left", 60.),
        ("shift-left", 50.),
        ("up", 51.),
        ("down", 50.),
        ("pageup", 60.),
        ("pagedown", 50.),
        ("home", 0.),
        ("end", 100.),
    ] {
        press(key, cx);
        assert_eq!(told(&view, cx), [Changing(to), Done(to)], "{key}");
    }
    press("right", cx);
    assert_eq!(told(&view, cx), [], "nothing past the end");

    key_down("left", false, cx);
    key_down("left", true, cx);
    key_down("left", true, cx);
    assert_eq!(
        told(&view, cx),
        [Changing(99.), Changing(98.), Changing(97.)]
    );
    key_up("left", cx);
    assert_eq!(told(&view, cx), [Done(97.)]);

    // The focus leaves with the key still down.
    key_down("left", false, cx);
    let other = cx.update(|_, cx| view.read(cx).other.clone());
    cx.update(|window, cx| window.focus(&other, cx));
    frame(cx);
    assert_eq!(told(&view, cx), [Changing(96.), Done(96.)]);
}

#[gpui_kit::test]
fn the_drag_stops_lightly_on_the_mark_and_keys_and_typing_do_not(cx: &mut TestAppContext) {
    let (view, cx) = host(70., cx);
    set(&view, cx, |host| host.mark = Some(40.));
    let mark = at(40., cx);
    assert!(
        (bounds("s-notch", cx).center().x - mark.x).abs() <= px(1.),
        "the notch is where the value 40 is"
    );
    down(mark + point(px(3.), px(0.)), cx);
    assert_eq!(told(&view, cx), [Changing(40.)]);
    drag_on(mark - point(px(3.), px(0.)), cx);
    assert_eq!(told(&view, cx), [], "still on it");
    drag_on(mark + point(px(8.), px(0.)), cx);
    let past = value(&view, cx);
    assert!(past > 40. && past < 46., "free a few pixels away: {past}");
    up(mark + point(px(8.), px(0.)), cx);
    told(&view, cx);

    set(&view, cx, |host| host.value = 39.);
    press("right", cx);
    press("right", cx);
    assert_eq!(value(&view, cx), 41.);
    click("s-value", cx);
    input("39", cx);
    press("enter", cx);
    assert_eq!(value(&view, cx), 39.);
}

#[gpui_kit::test]
fn a_value_is_typed_after_a_click_or_enter_with_a_comma_for_a_point(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    set(&view, cx, |host| host.step = 0.5);
    click("s-value", cx);
    assert_eq!(typed(cx), "50.0");
    input("12,5", cx);
    assert_eq!(told(&view, cx), [], "nothing is said while it is typed");
    press("enter", cx);
    assert_eq!(told(&view, cx), [Done(12.5)]);
    assert!(!drawn("s-text", cx));
    // The keyboard is back on the line, and Enter opens the value again.
    press("enter", cx);
    assert!(drawn("s-text", cx));
    input("400", cx);
    press("enter", cx);
    assert_eq!(told(&view, cx), [Done(100.)], "held within the range");

    // What the application writes is read by the application.
    set(&view, cx, |host| host.percent = true);
    click("s-value", cx);
    assert_eq!(typed(cx), "100 %");
    input("40 %", cx);
    press("enter", cx);
    assert_eq!(told(&view, cx), [Done(40.)]);

    // Leaving the field takes what was typed, and a press on the line then has the last word.
    cx.update(|window, _| window.activate_window());
    frame(cx);
    click("s-value", cx);
    input("7", cx);
    let other = cx.update(|_, cx| view.read(cx).other.clone());
    cx.update(|window, cx| window.focus(&other, cx));
    frame(cx);
    assert_eq!(told(&view, cx), [Done(7.)]);
    click("s-value", cx);
    input("9", cx);
    let to = at(80., cx);
    down(to, cx);
    up(to, cx);
    assert_eq!(told(&view, cx), [Done(9.), Changing(80.), Done(80.)]);
    assert!(!drawn("s-text", cx));
}

#[gpui_kit::test]
fn what_is_no_number_and_escape_keep_the_value(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    click("s-value", cx);
    input("soon", cx);
    press("enter", cx);
    assert!(!drawn("s-text", cx));
    click("s-value", cx);
    assert_eq!(typed(cx), "50");
    input("7", cx);
    press("escape", cx);
    assert!(!drawn("s-text", cx));
    assert_eq!(told(&view, cx), []);
    // Escape gave the keyboard back to the line.
    press("right", cx);
    assert_eq!(told(&view, cx), [Changing(51.), Done(51.)]);
}

#[gpui_kit::test]
fn a_mixed_slider_shows_no_knob_and_moving_it_gives_one_value(cx: &mut TestAppContext) {
    let (view, cx) = host(100., cx);
    set(&view, cx, |host| host.mixed = true);
    advance(cx, PANEL * 2);
    assert!(!drawn("s-knob", cx), "no knob pretends to be the value");

    // A field opened and left as it is changes nothing.
    click("s-value", cx);
    assert_eq!(typed(cx), "");
    press("enter", cx);
    assert_eq!(told(&view, cx), []);

    // The end it already has is still given to all of them.
    press("end", cx);
    assert_eq!(told(&view, cx), [Changing(100.), Done(100.)]);
    advance(cx, PANEL * 2);
    assert!(drawn("s-knob", cx));

    set(&view, cx, |host| host.mixed = true);
    advance(cx, PANEL * 2);
    let same = at(100., cx);
    down(same, cx);
    up(same, cx);
    assert_eq!(told(&view, cx), [Changing(100.), Done(100.)]);
}

#[gpui_kit::test]
fn a_disabled_slider_takes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    set(&view, cx, |host| host.disabled = true);
    let to = at(80., cx);
    down(to, cx);
    up(to, cx);
    tab(cx);
    press("right", cx);
    press("enter", cx);
    click("s-value", cx);
    assert!(!drawn("s-text", cx));
    assert_eq!(told(&view, cx), []);
}

#[gpui_kit::test]
fn the_knob_glides_to_a_key_and_follows_a_drag_at_once(cx: &mut TestAppContext) {
    let (view, cx) = host(0., cx);
    advance(cx, PANEL);
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
    let knob = |cx: &mut VisualTestContext| bounds("s-knob", cx).center().x;
    let start = knob(cx);

    set(&view, cx, |host| host.value = 100.);
    advance(cx, PANEL / 3);
    let part = knob(cx);
    let end = at(100., cx).x;
    assert!(start < part && part < end, "on its way: {part:?}");
    advance(cx, PANEL * 2);
    assert!((knob(cx) - end).abs() <= px(1.));
    assert_eq!(pending_frames(cx), 0);

    let to = at(30., cx);
    down(to, cx);
    assert!((knob(cx) - to.x).abs() <= px(1.), "the hand is followed");
    up(to, cx);

    // Under the pointer it grows, over HOVER.
    let over = at(90., cx);
    cx.simulate_mouse_move(over, None, Default::default());
    advance(cx, HOVER * 2);
    assert!(bounds("s-knob", cx).size.width > px(13.));

    cx.update(|_, cx| cx.set_reduce_motion(true));
    set(&view, cx, |host| host.value = 100.);
    assert!((knob(cx) - end).abs() <= px(1.), "it jumps");
}

#[gpui_kit::test]
fn the_knob_is_where_a_value_that_goes_by_itself_is(cx: &mut TestAppContext) {
    let (view, cx) = host(0., cx);
    advance(cx, PANEL);
    let knob = |cx: &mut VisualTestContext| bounds("s-knob", cx).center().x;
    // A glide that was going on ends there too.
    set(&view, cx, |host| host.value = 90.);
    advance(cx, PANEL / 3);
    for value in [10., 20., 30.] {
        set(&view, cx, |host| {
            host.driven = true;
            host.value = f64::from(value);
        });
        let to = at(value, cx).x;
        assert!((knob(cx) - to).abs() <= px(1.), "it lags at {value}");
    }
    advance(cx, PANEL / 3);
    assert_eq!(pending_frames(cx), 0, "it asks for no frame of its own");

    // The value goes no more: a change glides again.
    set(&view, cx, |host| host.driven = false);
    set(&view, cx, |host| host.value = 100.);
    advance(cx, PANEL / 3);
    let end = at(100., cx).x;
    assert!(at(30., cx).x < knob(cx) && knob(cx) < end, "on its way");
}

#[gpui_kit::test]
fn with_no_width_it_asks_for_no_frame(cx: &mut TestAppContext) {
    let (view, cx) = host(50., cx);
    set(&view, cx, |host| {
        host.width = 0.;
        host.mark = Some(20.);
    });
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0);
    set(&view, cx, |host| host.value = 80.);
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0);

    // Narrow, the line is still there and the row still fits.
    set(&view, cx, |host| host.width = 110.);
    advance(cx, PANEL * 2);
    assert!(bounds("s-track", cx).size.width > px(30.));
    assert!(bounds("s-value", cx).right() <= bounds("s", cx).right());
}

#[gpui_kit::test]
fn the_line_keeps_its_length_whatever_the_decimals_written(cx: &mut TestAppContext) {
    let (view, cx) = host(24., cx);
    set(&view, cx, |host| {
        host.max = 24.;
        host.step = 0.001;
        host.metres = true;
    });
    let line = bounds("s-track", cx);
    let end = bounds("s-value", cx).right();
    for value in [23.141, 24., 9.999, 10., 9.999, 0., 0.001, 23.999, 12.5] {
        set(&view, cx, |host| host.value = value);
        advance(cx, PANEL * 2);
        assert_eq!(bounds("s-track", cx), line, "at {value}");
        assert_eq!(bounds("s-value", cx).right(), end, "at {value}");
    }
}

/// An application with one theme, the kit's own colours, in both shades.
fn plain() -> Identity {
    Identity::new("Notes").themes([Theme::new("plain", "Plain", Palette::own)])
}

#[gpui_kit::test]
fn the_line_and_the_notch_are_seen_in_both_shades(cx: &mut TestAppContext) {
    init_as(plain(), cx);
    let (view, cx) = window(50., cx);
    set(&view, cx, |host| host.mark = Some(20.));
    for shade in [Shade::Light, Shade::Dark] {
        cx.update(|_, cx| {
            let source = Source::Theme("plain".into());
            appearance::appear(Appearance { source, shade }, cx);
        });
        advance(cx, std::time::Duration::from_secs(1));
        frame(cx);
        let p = cx.update(|_, cx| palette(cx));
        assert_eq!(p, Palette::own(shade));
        let line = contrast(seen::colour("s-line").unwrap(), p.card);
        let notch = contrast(seen::colour("s-notch").unwrap(), p.card);
        assert!(line >= 1.5, "{shade:?}: the line {line}");
        assert!(notch >= 3., "{shade:?}: the notch {notch}");
    }
}
