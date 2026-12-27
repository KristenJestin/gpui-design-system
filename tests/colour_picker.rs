//! A custom colour beside the swatches: a last swatch that opens a `ColourPicker` in a popover,
//! a square of saturation and brightness, a hue slider and a hex field, each moved by the pointer
//! or the keyboard, the colour said live through `on_pick`. The picker on its own, in a `Field`.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, flick, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{ColourChange, ColourPicker, Field, Swatch, Swatches, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    Modifiers, MouseButton, ParentElement, Pixels, Render, Rgba, Styled, TestAppContext,
    TestSupportExt as _, VisualTestContext, Window, div, hsla, point, px, size,
};

/// What the owner keeps: the custom colour, the fixed swatch chosen, and every colour picked.
struct Host {
    custom: Option<Hsla>,
    chosen: usize,
    picked: Rc<RefCell<Vec<Hsla>>>,
    alone: bool,
    /// A tab stop before the picker, where Shift+Tab goes out of it.
    before: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let picked = self.picked.clone();
        let pick = move |colour: Hsla, _: &mut Window, cx: &mut gpui_kit::App| {
            picked.borrow_mut().push(colour);
            this.update(cx, |host, cx| {
                host.custom = Some(colour);
                cx.notify();
            })
            .ok();
        };
        if self.alone {
            return div()
                .size_full()
                .p(px(20.))
                // The window's tab order, backwards, as an application that hears the key.
                .on_key_down(|event: &KeyDownEvent, window, cx| {
                    let key = &event.keystroke;
                    if key.key == "tab" && key.modifiers.shift {
                        window.focus_prev(cx);
                    }
                })
                .child(
                    div()
                        .id("before")
                        .h(px(20.))
                        .test_support()
                        .track_focus(&self.before),
                )
                .child(Field::new(
                    "tint",
                    "Tint",
                    ColourPicker::new("tint-picker", self.custom.unwrap_or(red())).on_pick(pick),
                ))
                .into_any_element();
        }
        let this = cx.entity().downgrade();
        div()
            .size_full()
            .p(px(20.))
            .child(
                Swatches::new("colour", "Colour")
                    .swatch(Swatch::new("red", "Red", red()))
                    .swatch(Swatch::new("green", "Green", hsla(0.33, 0.7, 0.4, 1.)))
                    .swatch(Swatch::new("blue", "Blue", hsla(0.6, 0.7, 0.5, 1.)))
                    .chosen(self.chosen)
                    .on_choose(move |at, _, cx| {
                        this.update(cx, |host, cx| {
                            host.chosen = at;
                            cx.notify();
                        })
                        .ok();
                    })
                    .custom(self.custom, pick),
            )
            .into_any_element()
    }
}

fn red() -> Hsla {
    hsla(0., 1., 0.5, 1.)
}

fn host(
    custom: Option<Hsla>,
    alone: bool,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, cx| Host {
        custom,
        chosen: 0,
        picked: Rc::default(),
        alone,
        before: cx.focus_handle().tab_stop(true),
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn picked(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<Hsla> {
    view.read_with(cx, |host, _| host.picked.borrow().clone())
}

fn last(view: &Entity<Host>, cx: &mut VisualTestContext) -> Hsla {
    *picked(view, cx).last().expect("a colour was picked")
}

fn open(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("colour-custom", cx));
    advance(cx, PANEL * 2);
}

/// Whether two colours are the same to the eye: each channel within a step of 255.
fn same(a: Hsla, b: Hsla) -> bool {
    let (a, b): (Rgba, Rgba) = (a.to_rgb(), b.to_rgb());
    let near = |x: f32, y: f32| (x - y).abs() < 1.5 / 255.;
    near(a.r, b.r) && near(a.g, b.g) && near(a.b, b.b)
}

fn rgb(r: f32, g: f32, b: f32) -> Hsla {
    Rgba { r, g, b, a: 1. }.into()
}

/// Drags the pointer over `id` from one fraction of its box to another, then lets go.
fn drag(id: &str, from: (f32, f32), to: (f32, f32), cx: &mut VisualTestContext) {
    let b = bounds(id, cx).unwrap();
    let at = |(x, y): (f32, f32)| point(b.left() + b.size.width * x, b.top() + b.size.height * y);
    let (from, to) = (at(from), at(to));
    cx.update(|window, cx| window.drag(from, to, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn focused(id: &str, cx: &mut VisualTestContext) -> Option<bool> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).focused())
}

#[gpui_kit::test]
fn the_custom_swatch_is_drawn_after_the_fixed_ones_and_opens_the_picker(cx: &mut TestAppContext) {
    let (_, cx) = host(None, false, cx);
    let (blue, custom) = (
        bounds("colour-blue", cx).unwrap(),
        bounds("colour-custom", cx).unwrap(),
    );
    assert!(custom.left() >= blue.right(), "{custom:?} after {blue:?}");
    assert_eq!(custom.size, blue.size, "a swatch as the others");
    cx.update(|window, _| {
        assert_eq!(window.find("colour-custom").label(), Some("Custom colour"));
        assert_eq!(window.find("colour-custom").selected(), Some(false));
    });
    assert!(bounds("colour-picker-square", cx).is_none(), "closed");

    cx.update(|window, cx| window.click("colour-custom", cx));
    advance(cx, PANEL / 4);
    let fading = seen::seen("colour-custom-pop-fade").unwrap();
    assert!(
        fading > 0.0 && fading < 1.0,
        "the popover fades in: {fading}"
    );
    advance(cx, PANEL * 2);
    let (panel, square) = (
        bounds("colour-custom-pop-menu", cx).unwrap(),
        bounds("colour-picker-square", cx).unwrap(),
    );
    assert!(panel.top() >= custom.bottom(), "{panel:?} under {custom:?}");
    for id in [
        "colour-picker-square",
        "colour-picker-hue",
        "colour-picker-hex-input",
        "colour-picker-preview",
    ] {
        let part = bounds(id, cx).unwrap_or_else(|| panic!("{id} is drawn"));
        assert!(
            part.left() >= panel.left() && part.right() <= panel.right(),
            "{id} in {panel:?}"
        );
    }
    assert!(square.size.width > px(100.), "a square to drag in");
    cx.update(|window, _| {
        assert_eq!(
            window.find("colour-picker-square").label(),
            Some("Saturation and brightness")
        );
        assert_eq!(window.find("colour-picker-hue").label(), Some("Hue"));
        assert_eq!(window.find("colour-picker-hex-input").label(), Some("Hex"));
    });
    assert_eq!(pending_frames(cx), 0, "at rest once open");
}

#[gpui_kit::test]
fn a_drag_on_the_square_calls_on_pick_with_the_expected_colour(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    // To the top right: the hue whole, at its brightest.
    drag("colour-picker-square", (0.5, 0.5), (1.0, 0.0), cx);
    assert!(picked(&view, cx).len() > 2, "live, as it is dragged");
    assert!(
        same(last(&view, cx), rgb(1., 0., 0.)),
        "{:?}",
        last(&view, cx)
    );
    // To the middle: half saturated, half bright.
    drag("colour-picker-square", (0.9, 0.1), (0.5, 0.5), cx);
    assert!(
        same(last(&view, cx), rgb(0.5, 0.25, 0.25)),
        "{:?}",
        last(&view, cx).to_rgb()
    );
    // Past the bottom edge: black, the pointer followed out of the square.
    drag("colour-picker-square", (0.5, 0.5), (0.5, 1.5), cx);
    assert!(same(last(&view, cx), rgb(0., 0., 0.)));
}

#[gpui_kit::test]
fn a_drag_on_the_hue_calls_on_pick_with_the_expected_colour(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    drag("colour-picker-hue", (0.0, 0.5), (1. / 3., 0.5), cx);
    assert!(picked(&view, cx).len() > 2, "live, as it is dragged");
    assert!(
        same(last(&view, cx), rgb(0., 1., 0.)),
        "{:?}",
        last(&view, cx).to_rgb()
    );
    drag("colour-picker-hue", (1. / 3., 0.5), (2. / 3., 0.5), cx);
    assert!(same(last(&view, cx), rgb(0., 0., 1.)));
}

#[gpui_kit::test]
fn a_valid_hex_applies_and_the_knob_moves_to_it(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    let square = bounds("colour-picker-square", cx).unwrap();
    let before = bounds("colour-picker-knob", cx).unwrap().center();
    assert_eq!(before.x, square.right(), "red is at the right edge");

    cx.update(|window, cx| window.click("colour-picker-hex-input", cx));
    cx.update(|window, cx| window.press("ctrl-a", cx));
    cx.update(|window, cx| window.input("#408040", cx));
    cx.update(|window, cx| window.render_frame(cx));
    assert!(same(
        last(&view, cx),
        rgb(64. / 255., 128. / 255., 64. / 255.)
    ));
    cx.update(|window, _| {
        assert!(
            window.try_find("colour-picker-hex-error").is_none(),
            "nothing said"
        );
    });

    // The knob glides to it, it does not jump.
    advance(cx, PANEL / 4);
    let moving = bounds("colour-picker-knob", cx).unwrap().center();
    advance(cx, PANEL * 2);
    let after = bounds("colour-picker-knob", cx).unwrap().center();
    assert!(
        moving.x < before.x && moving.x > after.x,
        "{before:?} {moving:?} {after:?}"
    );
    // Saturation 0.5 and brightness 0.5: the middle of the square.
    assert!(
        (after.x - square.center().x).abs() < px(1.),
        "{after:?} in {square:?}"
    );
    assert!(
        (after.y - square.center().y).abs() < px(1.),
        "{after:?} in {square:?}"
    );
    assert_eq!(pending_frames(cx), 0, "and rests");
}

#[gpui_kit::test]
fn an_invalid_hex_is_refused_and_said(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    cx.update(|window, cx| window.click("colour-picker-hex-input", cx));
    cx.update(|window, cx| window.press("ctrl-a", cx));
    cx.update(|window, cx| window.input("#40zz40", cx));
    advance(cx, PANEL * 2);
    assert!(picked(&view, cx).is_empty(), "not applied");
    cx.update(|window, _| {
        assert_eq!(
            window.find("colour-picker-hex-error").label(),
            Some("A colour is # and six hex digits")
        );
    });
    assert!(same(
        view.read_with(cx, |host, _| host.custom.unwrap()),
        red()
    ));

    // Put right, it applies and the complaint folds away.
    cx.update(|window, cx| window.press("ctrl-a", cx));
    cx.update(|window, cx| window.input("#0000ff", cx));
    advance(cx, PANEL * 2);
    assert!(same(last(&view, cx), rgb(0., 0., 1.)));
    assert!(bounds("colour-picker-hex-error", cx).is_none(), "gone");
}

#[gpui_kit::test]
fn escape_closes_the_picker_and_keeps_the_colour(cx: &mut TestAppContext) {
    let (view, cx) = host(None, false, cx);
    open(cx);
    drag("colour-picker-square", (0.5, 0.5), (1.0, 0.0), cx);
    let kept = last(&view, cx);
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert!(bounds("colour-custom-pop-menu", cx).is_none(), "closed");
    assert_eq!(view.read_with(cx, |host, _| host.custom), Some(kept));

    // From the hex field too.
    open(cx);
    cx.update(|window, cx| window.click("colour-picker-hex-input", cx));
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert!(
        bounds("colour-custom-pop-menu", cx).is_none(),
        "closed from the field"
    );
    assert_eq!(view.read_with(cx, |host, _| host.custom), Some(kept));
}

#[gpui_kit::test]
fn the_custom_swatch_shows_as_chosen_when_its_colour_is_picked(cx: &mut TestAppContext) {
    let (view, cx) = host(None, false, cx);
    open(cx);
    drag("colour-picker-hue", (0.0, 0.5), (0.6, 0.5), cx);
    assert!(
        pending_frames(cx) > 0,
        "the ring moves in, it does not jump"
    );
    advance(cx, PANEL * 2);
    cx.update(|window, _| {
        assert_eq!(window.find("colour-custom").selected(), Some(true));
        assert_eq!(window.find("colour-red").selected(), Some(false));
    });
    assert_eq!(
        seen::colour("colour-custom-fill"),
        Some(last(&view, cx)),
        "it shows the colour picked"
    );

    // A fixed swatch chosen again, the custom one is not.
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    cx.update(|window, cx| window.click("colour-red", cx));
    advance(cx, PANEL * 2);
    cx.update(|window, _| {
        assert_eq!(window.find("colour-custom").selected(), Some(false));
        assert_eq!(window.find("colour-red").selected(), Some(true));
    });
}

#[gpui_kit::test]
fn arrow_keys_move_the_knob_and_tab_goes_square_hue_hex(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(rgb(0.5, 0.25, 0.25)), false, cx);
    open(cx);
    assert_eq!(
        focused("colour-picker-square", cx),
        Some(true),
        "the square has the focus as the picker opens"
    );
    let before = bounds("colour-picker-knob", cx).unwrap().center();
    cx.update(|window, cx| window.press("right", cx));
    cx.update(|window, cx| window.press("up", cx));
    advance(cx, PANEL * 2);
    let after = bounds("colour-picker-knob", cx).unwrap().center();
    assert!(
        after.x > before.x && after.y < before.y,
        "{before:?} to {after:?}"
    );
    let colour = last(&view, cx).to_rgb();
    assert!(colour.r > 0.5, "brighter: {colour:?}");

    cx.update(|window, cx| window.press("tab", cx));
    assert_eq!(focused("colour-picker-hue", cx), Some(true), "then the hue");
    let before = bounds("colour-picker-hue-knob", cx).unwrap().center();
    let count = picked(&view, cx).len();
    cx.update(|window, cx| window.press("right", cx));
    advance(cx, PANEL * 2);
    let after = bounds("colour-picker-hue-knob", cx).unwrap().center();
    assert!(after.x > before.x, "{before:?} to {after:?}");
    assert_eq!(picked(&view, cx).len(), count + 1);

    cx.update(|window, cx| window.press("tab", cx));
    assert_eq!(
        focused("colour-picker-hex-input", cx),
        Some(true),
        "then the hex"
    );
}

#[gpui_kit::test]
fn with_reduced_motion_the_knob_jumps(cx: &mut TestAppContext) {
    let (_, cx) = host(Some(red()), false, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.click("colour-custom", cx));
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(
        seen::seen("colour-custom-pop-fade"),
        Some(1.0),
        "in at once"
    );
    cx.update(|window, cx| window.click("colour-picker-hex-input", cx));
    cx.update(|window, cx| window.press("ctrl-a", cx));
    cx.update(|window, cx| window.input("#408040", cx));
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, cx| window.render_frame(cx));
    let square = bounds("colour-picker-square", cx).unwrap();
    let knob = bounds("colour-picker-knob", cx).unwrap().center();
    assert!((knob.x - square.center().x).abs() < px(1.), "there at once");
}

#[gpui_kit::test]
fn a_colour_picker_on_its_own_in_a_field(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), true, cx);
    let (label, square) = (
        bounds("tint-label", cx).unwrap(),
        bounds("tint-picker-square", cx).unwrap(),
    );
    assert!(
        square.top() >= label.bottom(),
        "the field's label is above it"
    );
    drag("tint-picker-hue", (0.0, 0.5), (1. / 3., 0.5), cx);
    assert!(same(last(&view, cx), rgb(0., 1., 0.)));
}

#[gpui_kit::test]
fn shift_tab_from_the_square_leaves_the_picker(cx: &mut TestAppContext) {
    let (_, cx) = host(Some(red()), true, cx);
    cx.update(|window, cx| window.click("tint-picker-square", cx));
    assert_eq!(focused("tint-picker-square", cx), Some(true));
    cx.update(|window, cx| window.press("shift-tab", cx));
    assert_eq!(
        focused("tint-picker-square", cx),
        Some(false),
        "it left the square"
    );
    assert_eq!(
        focused("before", cx),
        Some(true),
        "to the tab stop before it"
    );
}

#[gpui_kit::test]
fn shift_tab_from_the_hue_lands_on_the_square(cx: &mut TestAppContext) {
    let (_, cx) = host(Some(red()), false, cx);
    open(cx);
    cx.update(|window, cx| window.press("tab", cx));
    assert_eq!(focused("colour-picker-hue", cx), Some(true));
    cx.update(|window, cx| window.press("shift-tab", cx));
    assert_eq!(focused("colour-picker-square", cx), Some(true));
}

#[gpui_kit::test]
fn a_fixed_swatch_is_chosen_while_the_custom_one_keeps_its_colour(cx: &mut TestAppContext) {
    let (view, cx) = host(None, false, cx);
    open(cx);
    drag("colour-picker-hue", (0.0, 0.5), (0.6, 0.5), cx);
    let custom = last(&view, cx);
    assert_eq!(
        view.read_with(cx, |host, _| host.chosen),
        3,
        "picking chose it"
    );
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);

    cx.update(|window, cx| window.click("colour-red", cx));
    advance(cx, PANEL * 2);
    cx.update(|window, _| {
        assert_eq!(window.find("colour-red").selected(), Some(true));
        assert_eq!(window.find("colour-custom").selected(), Some(false));
    });
    assert_eq!(
        view.read_with(cx, |host, _| host.custom),
        Some(custom),
        "kept"
    );
    assert_eq!(
        seen::colour("colour-custom-fill"),
        Some(custom),
        "and shown"
    );

    // Choosing it again picks that colour.
    cx.update(|window, cx| window.click("colour-custom", cx));
    advance(cx, PANEL * 2);
    assert_eq!(view.read_with(cx, |host, _| host.chosen), 3);
    cx.update(|window, _| {
        assert_eq!(window.find("colour-custom").selected(), Some(true));
        assert_eq!(window.find("colour-red").selected(), Some(false));
    });
    assert_eq!(view.read_with(cx, |host, _| host.custom), Some(custom));
}

#[gpui_kit::test]
fn a_grey_or_a_black_keeps_the_hue_knob_still(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    drag("colour-picker-hue", (0.0, 0.5), (1. / 3., 0.5), cx);
    advance(cx, PANEL * 2);
    let hue = bounds("colour-picker-hue-knob", cx).unwrap().center();
    // To the bottom: black; to the left: a grey.
    drag("colour-picker-square", (0.5, 0.5), (0.5, 1.5), cx);
    assert!(same(last(&view, cx), rgb(0., 0., 0.)));
    drag("colour-picker-square", (0.5, 0.5), (-0.5, 0.5), cx);
    assert_eq!(last(&view, cx).s, 0., "a grey");
    advance(cx, PANEL * 2);
    assert_eq!(bounds("colour-picker-hue-knob", cx).unwrap().center(), hue);
    cx.update(|window, _| {
        assert_eq!(window.find("colour-picker-hue").value(), Some("120°"));
    });
}

#[gpui_kit::test]
fn a_move_after_a_release_outside_the_square_picks_nothing(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    drag("colour-picker-square", (0.5, 0.5), (0.5, 1.5), cx);
    let count = picked(&view, cx).len();
    let square = bounds("colour-picker-square", cx).unwrap();
    for at in [
        square.center(),
        point(square.left() + px(10.), square.top() + px(10.)),
    ] {
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.run_until_parked();
    }
    assert_eq!(
        picked(&view, cx).len(),
        count,
        "the drag ended with the release"
    );
}

#[gpui_kit::test]
fn a_click_outside_closes_the_picker_and_keeps_the_colour(cx: &mut TestAppContext) {
    let (view, cx) = host(None, false, cx);
    open(cx);
    drag("colour-picker-hue", (0.0, 0.5), (0.6, 0.5), cx);
    let kept = last(&view, cx);
    let far = point(px(700.), px(550.));
    cx.simulate_mouse_move(far, None, Modifiers::default());
    cx.simulate_mouse_down(far, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(far, MouseButton::Left, Modifiers::default());
    advance(cx, PANEL * 2);
    assert!(bounds("colour-custom-pop-menu", cx).is_none(), "closed");
    assert_eq!(view.read_with(cx, |host, _| host.custom), Some(kept));
}

#[gpui_kit::test]
fn a_picker_told_nothing_keeps_its_width_and_leaves_escape_to_its_popover(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(red()), false, cx);
    open(cx);
    let square = bounds("colour-picker-square", cx).unwrap();
    assert_eq!(square.size.width, px(224.));
    let hue = bounds("colour-picker-hue", cx).unwrap();
    assert_eq!(hue.size.width, px(224.));

    // Its owner is told of colours alone: Escape in the middle of a drag closes, the colour stays.
    cx.simulate_mouse_move(square.center(), None, Modifiers::default());
    cx.simulate_mouse_down(square.center(), MouseButton::Left, Modifiers::default());
    let kept = last(&view, cx);
    let count = picked(&view, cx).len();
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert!(bounds("colour-custom-pop-menu", cx).is_none(), "closed");
    assert_eq!(picked(&view, cx).len(), count);
    assert_eq!(view.read_with(cx, |host, _| host.custom), Some(kept));
}

/// The picker alone, its owner told of where a colour ends too.
struct Ending {
    told: Rc<RefCell<Vec<ColourChange>>>,
}

impl Render for Ending {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let told = self.told.clone();
        div().size_full().p(px(20.)).child(
            ColourPicker::new("tint", red())
                .on_change(move |change, _, _| told.borrow_mut().push(change)),
        )
    }
}

#[gpui_kit::test]
fn a_press_and_a_release_in_the_same_update_end_the_gesture(cx: &mut TestAppContext) {
    init(cx);
    let told: Rc<RefCell<Vec<ColourChange>>> = Rc::default();
    let kept = told.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Ending { told: kept });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    for id in ["tint-square", "tint-hue"] {
        let at = bounds(id, cx).unwrap().center();
        flick(at, at, cx);
        let all = std::mem::take(&mut *told.borrow_mut());
        assert!(
            matches!(
                all[..],
                [ColourChange::Changing(a), ColourChange::Done(b)] if a == b
            ),
            "{id}: {all:?}"
        );
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
        cx.simulate_mouse_move(at, None, Modifiers::default());
        assert_eq!(told.borrow().len(), 0, "{id}: done once");
    }
}
