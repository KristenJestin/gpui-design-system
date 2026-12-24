//! A colour in a panel of settings: its picker unfolds under the row, and the application is told
//! of a change that goes on, of one that is done and of one given up.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{ColourChange, ColourRow, SetHere, seen};
use gpui_kit::base::Root;
use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, ParentElement, Pixels, Point,
    Render, Rgba, Styled, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div,
    hsla, point, px, size,
};

/// The colour of a calendar, over the one all calendars share.
struct Host {
    colour: Hsla,
    shared: Hsla,
    /// Several calendars are chosen, whose colours are not the same.
    mixed: bool,
    open: bool,
    width: f32,
    /// What there was before the change that goes on.
    before: Option<(Hsla, bool)>,
    told: Vec<String>,
    other: FocusHandle,
}

impl Host {
    fn change(&mut self, change: ColourChange) {
        let kind = match change {
            ColourChange::Changing(_) => "changing",
            ColourChange::Done(_) => "done",
            ColourChange::Cancelled(_) => "cancelled",
        };
        self.told.push(format!("{kind} {}", hex(change.value())));
        let before = *self.before.get_or_insert((self.colour, self.mixed));
        (self.colour, self.mixed) = match change {
            ColourChange::Changing(colour) | ColourChange::Done(colour) => (colour, false),
            ColourChange::Cancelled(_) => before,
        };
        if !matches!(change, ColourChange::Changing(_)) {
            self.before = None;
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (toggle, change, reset) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let mut row = ColourRow::new("row", "Calendar", self.colour, self.open)
            .on_toggle(move |open, _, cx| {
                toggle
                    .update(cx, |host, cx| {
                        host.open = open;
                        cx.notify();
                    })
                    .ok();
            })
            .on_change(move |to, _, cx| {
                change
                    .update(cx, |host, cx| {
                        host.change(to);
                        cx.notify();
                    })
                    .ok();
            });
        if self.mixed {
            row = row.mixed("Mixed");
        }
        let row = SetHere::new("mark", row, "set here", "Use the shared one")
            .set(self.colour != self.shared)
            .on_reset(move |_, cx| {
                reset
                    .update(cx, |host, cx| {
                        host.colour = host.shared;
                        cx.notify();
                    })
                    .ok();
            });
        div().size_full().child(
            div().w(px(self.width)).flex().flex_col().child(row).child(
                div()
                    .id("after")
                    .h(px(20.))
                    .test_support()
                    .track_focus(&self.other),
            ),
        )
    }
}

fn red() -> Hsla {
    hsla(0., 1., 0.5, 1.)
}

fn hex(colour: Hsla) -> String {
    let c: Rgba = colour.to_rgb();
    let byte = |v: f32| (v * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            colour: red(),
            shared: red(),
            mixed: false,
            open: false,
            width: 240.,
            before: None,
            told: Vec::new(),
            other: cx.focus_handle().tab_stop(true),
        });
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    frame(cx);
    (built.unwrap(), cx)
}

/// [`host`], its row unfolded by a click.
fn unfolded(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    let (view, cx) = host(cx);
    click("row", cx);
    advance(cx, PANEL * 2);
    (view, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn set(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    view.update(cx, |host, cx| {
        f(host);
        cx.notify();
    });
    frame(cx);
}

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<String> {
    view.update(cx, |host, _| std::mem::take(&mut host.told))
}

fn is_open(view: &Entity<Host>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |host, _| host.open)
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

fn drawn(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id).is_some())
}

fn focused(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.find(id).focused() == Some(true))
}

/// What the row says its colour is.
fn value(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| {
        let said = window.find("row").value().unwrap_or_default().to_owned();
        assert_eq!(window.find("row-value").label(), Some(said.as_str()));
        said
    })
}

fn after(cx: &mut VisualTestContext) -> f32 {
    f32::from(bounds("after", cx).top())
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

fn input(text: &str, cx: &mut VisualTestContext) {
    let text = text.to_owned();
    cx.update(|window, cx| window.input(&text, cx));
    frame(cx);
}

fn key_down(key: &'static str, is_held: bool, cx: &mut VisualTestContext) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held,
        prefer_character_input: false,
    });
    frame(cx);
}

/// The point of the square at that share of its width and of its height.
fn at(x: f32, y: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
    let square = bounds("row-picker-square", cx);
    point(
        square.left() + square.size.width * x,
        square.top() + square.size.height * y,
    )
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

#[gpui_kit::test]
fn a_click_unfolds_the_picker_under_the_row_and_what_is_below_slides(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let closed = after(cx);
    assert!(!drawn("row-picker-square", cx));
    assert_eq!(value(cx), "#ff0000");
    cx.update(|window, _| assert_eq!(window.find("row").expanded(), Some(false)));

    click("row", cx);
    assert!(is_open(&view, cx));
    advance(cx, PANEL / 3);
    let part = after(cx);
    advance(cx, PANEL * 2);
    let full = after(cx);
    assert!(
        closed < part && part < full,
        "it slides: {closed} {part} {full}"
    );
    let (row, square, preview) = (
        bounds("row", cx),
        bounds("row-picker-square", cx),
        bounds("row-picker-preview", cx),
    );
    assert!(square.top() >= row.bottom(), "under the row");
    assert!(
        f32::from(preview.bottom()) <= full,
        "and over nothing below"
    );
    cx.update(|window, _| assert_eq!(window.find("row").expanded(), Some(true)));
    assert_eq!(pending_frames(cx), 0, "at rest nothing is drawn");

    click("row", cx);
    advance(cx, PANEL * 2);
    assert!(!is_open(&view, cx));
    assert_eq!(after(cx), closed);
    assert!(!drawn("row-picker-square", cx));
    assert_eq!(pending_frames(cx), 0);
    assert_eq!(told(&view, cx), [""; 0], "it picked nothing");
}

#[gpui_kit::test]
fn a_row_turned_back_half_way_goes_on_from_where_it_is(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    let closed = after(cx);
    click("row", cx);
    advance(cx, PANEL / 2);
    let part = after(cx);
    assert!(part > closed);
    click("row", cx);
    let turned = after(cx);
    assert!(
        (turned - part).abs() < 2.,
        "it turns back from there: {part} then {turned}"
    );
    let mut last = turned;
    for _ in 0..(PANEL * 2).as_millis() / 16 {
        advance(cx, Duration::from_millis(16));
        let here = after(cx);
        assert!(here <= last, "it folds on: {last} then {here}");
        last = here;
    }
    assert_eq!(last, closed);
}

#[gpui_kit::test]
fn with_reduced_motion_the_picker_is_there_at_once(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let closed = after(cx);
    click("row", cx);
    let open = after(cx);
    assert!(open > closed + 150., "{closed} then {open}");
    assert_eq!(seen::seen("row-chevron"), Some(0.));
    advance(cx, PANEL);
    assert_eq!(after(cx), open);
    click("row", cx);
    assert_eq!(after(cx), closed);
}

#[gpui_kit::test]
fn the_picker_takes_the_width_it_is_given(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    for width in [200., 216., 340.] {
        set(&view, cx, |host| {
            host.width = width;
            host.colour = red();
        });
        advance(cx, PANEL * 2);
        let row = bounds("row", cx);
        assert_eq!(row.size.width, px(width));
        for id in [
            "row-value",
            "row-chevron",
            "row-picker-square",
            "row-picker-hue",
            "row-picker-hex-input",
            "row-picker-preview",
        ] {
            let part = bounds(id, cx);
            assert!(
                part.left() >= row.left() && part.right() <= row.right(),
                "{id} at {width}: {part:?} in {row:?}"
            );
        }
        let square = bounds("row-picker-square", cx);
        assert_eq!(square.size.width, px(width - 16.));
        assert_eq!(bounds("row-picker-hue", cx).size.width, square.size.width);
        assert!(bounds("row-picker-hex-input", cx).size.width > px(100.));
        // The knob is where the colour is, and the pointer picks what is under it.
        assert!((bounds("row-picker-knob", cx).center().x - square.right()).abs() < px(1.));
        let to = at(0.5, 0.2, cx);
        down(to, cx);
        up(to, cx);
        assert_eq!(value(cx), "#cc6666");
        let knob = bounds("row-picker-knob", cx).center();
        assert!((knob.x - to.x).abs() < px(1.) && (knob.y - to.y).abs() < px(1.));
    }
}

#[gpui_kit::test]
fn a_drag_is_one_change_done(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    let (from, to) = (at(0.5, 0.2, cx), at(0.2, 0.2, cx));
    down(from, cx);
    assert_eq!(told(&view, cx), ["changing #cc6666"]);
    drag_on(to, cx);
    assert_eq!(told(&view, cx), ["changing #cca3a3"]);
    up(to, cx);
    assert_eq!(told(&view, cx), ["done #cca3a3"]);
    // Where it already is: nothing to say.
    down(to, cx);
    up(to, cx);
    assert_eq!(told(&view, cx), [""; 0]);
    // And the button that came up where nothing told of it.
    down(from, cx);
    cx.update(|window, cx| window.pointer_move(to, None, cx));
    frame(cx);
    assert_eq!(told(&view, cx), ["changing #cc6666", "done #cc6666"]);
}

#[gpui_kit::test]
fn a_key_held_is_one_change_done(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    assert!(focused("row-picker-square", cx), "the focus went in");
    key_down("left", false, cx);
    key_down("left", true, cx);
    key_down("left", true, cx);
    assert_eq!(
        told(&view, cx),
        ["changing #ff0505", "changing #ff0a0a", "changing #ff0f0f"]
    );
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("left").unwrap(),
    });
    frame(cx);
    assert_eq!(told(&view, cx), ["done #ff0f0f"]);

    // The focus leaves with the key still down.
    key_down("right", false, cx);
    let other = view.read_with(cx, |host, _| host.other.clone());
    cx.update(|window, cx| window.focus(&other, cx));
    frame(cx);
    assert_eq!(told(&view, cx), ["changing #ff0a0a", "done #ff0a0a"]);
}

#[gpui_kit::test]
fn a_typed_colour_is_done_as_the_field_is_left(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    click("row-picker-hex-input", cx);
    press("ctrl-a", cx);
    input("#408040", cx);
    assert_eq!(told(&view, cx), ["changing #408040"]);
    // Put right before it is left: still the same change.
    press("backspace", cx);
    input("1", cx);
    assert_eq!(told(&view, cx), ["changing #408041"]);
    press("enter", cx);
    assert_eq!(told(&view, cx), ["done #408041"]);

    press("ctrl-a", cx);
    input("#0000ff", cx);
    let to = at(0.5, 0.2, cx);
    down(to, cx);
    up(to, cx);
    assert_eq!(
        told(&view, cx),
        [
            "changing #0000ff",
            "done #0000ff",
            "changing #6666cc",
            "done #6666cc"
        ],
        "what was typed is done before the drag starts"
    );
}

#[gpui_kit::test]
fn a_gesture_cut_by_the_fold_is_done(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click("row-picker-hex-input", cx);
    press("ctrl-a", cx);
    input("#408040", cx);
    press("escape", cx);
    assert!(!drawn("row-picker-square", cx), "gone at once");
    assert_eq!(told(&view, cx), ["changing #408040", "done #408040"]);

    // Folded by the application, a knob in the hand.
    click("row", cx);
    let to = at(0.5, 0.2, cx);
    down(to, cx);
    set(&view, cx, |host| host.open = false);
    frame(cx);
    frame(cx);
    let told = told(&view, cx);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[1].starts_with("done"), "{told:?}");
}

#[gpui_kit::test]
fn escape_during_a_drag_gives_back_the_colour_of_its_start(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    let (from, to) = (at(0.5, 0.2, cx), at(0.2, 0.2, cx));
    down(from, cx);
    drag_on(to, cx);
    told(&view, cx);
    press("escape", cx);
    assert_eq!(told(&view, cx), ["cancelled #ff0000"]);
    assert_eq!(value(cx), "#ff0000");
    assert!(is_open(&view, cx), "the row stays unfolded");
    // The hand still holds the button: it holds nothing else.
    drag_on(from, cx);
    up(from, cx);
    assert_eq!(told(&view, cx), [""; 0]);
    advance(cx, PANEL * 2);
    let square = bounds("row-picker-square", cx);
    let knob = bounds("row-picker-knob", cx).center();
    assert!(
        (knob.x - square.right()).abs() < px(1.) && (knob.y - square.top()).abs() < px(1.),
        "the knob is back"
    );
    // The next one is for the row.
    press("escape", cx);
    assert!(!is_open(&view, cx));
}

#[gpui_kit::test]
fn escape_folds_the_row_and_the_focus_comes_back_to_it(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    for from in ["row-picker-square", "row-picker-hex-input"] {
        assert!(is_open(&view, cx));
        if from != "row-picker-square" {
            click(from, cx);
        }
        press("escape", cx);
        assert!(!is_open(&view, cx), "from {from}");
        assert!(focused("row", cx), "from {from}");
        advance(cx, PANEL * 2);
        assert!(focused("row", cx), "and it stays there");
        // The keys unfold it again, and the focus goes in.
        press("enter", cx);
        assert!(is_open(&view, cx));
        advance(cx, PANEL * 2);
        assert!(focused("row-picker-square", cx));
    }
    told(&view, cx);

    // On the line too, and with a click, and when the application folds it.
    click("row", cx);
    assert!(!is_open(&view, cx) && focused("row", cx), "a click");
    advance(cx, PANEL * 2);
    press("space", cx);
    advance(cx, PANEL * 2);
    assert!(focused("row-picker-square", cx));
    set(&view, cx, |host| host.open = false);
    frame(cx);
    assert!(focused("row", cx), "folded by the application");

    // A focus that is elsewhere is left there.
    set(&view, cx, |host| host.open = true);
    advance(cx, PANEL * 2);
    let other = view.read_with(cx, |host, _| host.other.clone());
    cx.update(|window, cx| window.focus(&other, cx));
    set(&view, cx, |host| host.open = false);
    advance(cx, PANEL * 2);
    assert!(focused("after", cx));
}

#[gpui_kit::test]
fn a_folded_row_is_one_stop_of_the_tab_key(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    press("tab", cx);
    assert!(focused("row", cx));
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("row-focus-ring"), Some(1.), "it is seen");
    press("tab", cx);
    assert!(focused("after", cx));
    press("shift-tab", cx);
    assert!(focused("row", cx));

    // Unfolded, the picker's own stops come after the line.
    press("enter", cx);
    advance(cx, PANEL * 2);
    assert!(focused("row-picker-square", cx));
    press("shift-tab", cx);
    assert!(focused("row", cx));
}

#[gpui_kit::test]
fn a_mixed_row_says_so_and_the_first_pick_gives_one_colour(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    assert_eq!(seen::seen("row-swatch"), Some(1.));
    set(&view, cx, |host| host.mixed = true);
    advance(cx, HOVER / 3);
    let part = seen::seen("row-swatch").unwrap();
    assert!(0. < part && part < 1., "its colour fades: {part}");
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("row-swatch"), Some(0.));
    assert_eq!(value(cx), "Mixed");

    click("row", cx);
    advance(cx, PANEL * 2);
    for knob in ["row-picker-knob", "row-picker-hue-knob"] {
        assert!(!drawn(knob, cx), "no knob pretends to be the colour");
    }
    cx.update(|window, _| {
        assert_eq!(window.find("row-picker-square").value(), Some("Mixed"));
        assert_eq!(window.find("row-picker-preview").label(), Some("Mixed"));
    });
    // The field entered and left as it is changes nothing and complains of nothing.
    cx.update(|window, _| window.activate_window());
    frame(cx);
    click("row-picker-hex-input", cx);
    press("shift-tab", cx);
    press("shift-tab", cx);
    assert!(focused("row-picker-square", cx));
    advance(cx, PANEL * 2);
    assert!(!drawn("row-picker-hex-error", cx));
    assert_eq!(told(&view, cx), [""; 0]);

    // The colour it was given, at the end of the square, is still given to all.
    press("right", cx);
    assert_eq!(told(&view, cx), ["changing #ff0000", "done #ff0000"]);
    assert_eq!(value(cx), "#ff0000");
    advance(cx, PANEL * 2);
    assert!(drawn("row-picker-knob", cx));
    assert_eq!(seen::seen("row-swatch"), Some(1.));

    // Typed, too.
    set(&view, cx, |host| host.mixed = true);
    click("row-picker-hex-input", cx);
    input("#ff0000", cx);
    press("enter", cx);
    assert_eq!(told(&view, cx), ["changing #ff0000", "done #ff0000"]);
}

#[gpui_kit::test]
fn escape_during_a_drag_from_several_colours_gives_them_back(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    set(&view, cx, |host| host.mixed = true);
    let from = at(0.5, 0.2, cx);
    down(from, cx);
    assert_eq!(value(cx), "#cc6666");
    press("escape", cx);
    up(from, cx);
    assert_eq!(told(&view, cx), ["changing #cc6666", "cancelled #ff0000"]);
    assert_eq!(value(cx), "Mixed");
    advance(cx, PANEL * 2);
    assert!(!drawn("row-picker-knob", cx));
}

#[gpui_kit::test]
fn a_colour_set_here_is_put_back(cx: &mut TestAppContext) {
    let (view, cx) = unfolded(cx);
    assert!(!drawn("mark-set", cx));
    let to = at(0.5, 0.2, cx);
    down(to, cx);
    up(to, cx);
    advance(cx, PANEL * 2);
    assert!(drawn("mark-set", cx));
    click("mark-reset", cx);
    assert_eq!(value(cx), "#ff0000");
    advance(cx, PANEL * 2);
    assert!(!drawn("mark-set", cx));
    let square = bounds("row-picker-square", cx);
    let knob = bounds("row-picker-knob", cx).center();
    assert!((knob.x - square.right()).abs() < px(1.), "the knob is back");
    assert!(is_open(&view, cx));
}

#[gpui_kit::test]
fn the_row_fades_its_hover(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    assert_eq!(seen::seen("row"), Some(0.));
    cx.update(|window, cx| window.hover("row", cx));
    advance(cx, HOVER / 3);
    let part = seen::seen("row").unwrap();
    assert!(0. < part && part < 1., "part way: {part}");
    advance(cx, HOVER * 2);
    assert_eq!(seen::seen("row"), Some(1.));
    assert_eq!(pending_frames(cx), 0);
}
