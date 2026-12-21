//! A floating action, a quote chip and a quote block, on GPUI's test platform: the action fades in
//! by its point, never moving, and away when the point goes, a press on it is its own from its first
//! frame, reduced motion jumps;
//! a chip says its first words and what its remove button removes, a click toggles it, its slot
//! unfolds and folds away, its hover fades; a block wraps a long passage inside its frame, answers
//! a click and fades its hover; and nothing is drawn at rest.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL, PRESS};
use gpui_design_system::seen::seen;
use gpui_design_system::{FloatingAction, Icon, QuoteBlock, QuoteChip};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    Render, Styled, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

const PASSAGE: &str = "Which port should the preview server listen on?\nThe default one is taken.";

#[derive(Default)]
struct Host {
    at: Option<Point<Pixels>>,
    open: bool,
    toggles: Rc<Cell<usize>>,
    removes: Rc<Cell<usize>>,
    clicks: Rc<Cell<usize>>,
    /// The presses the page under everything heard.
    pressed: Rc<Cell<usize>>,
    /// The width the block and the chip are drawn in.
    narrow: bool,
    /// A click on the action takes its point away, as an application that acted on it does.
    goes_on_click: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let (removes, clicks) = (self.removes.clone(), self.clicks.clone());
        let action = FloatingAction::new("quote-it", "Quote")
            .leading(Icon::Quote)
            .at(self.at)
            .on_click({
                let clicks = clicks.clone();
                let goes = self.goes_on_click;
                let host = this.clone();
                move |_, _, cx| {
                    clicks.set(clicks.get() + 1);
                    if goes {
                        host.update(cx, |host, cx| {
                            host.at = None;
                            cx.notify();
                        })
                        .ok();
                    }
                }
            });
        let toggles = self.toggles.clone();
        let chip = QuoteChip::new("chip", PASSAGE)
            .open(self.open)
            .slot(div().h(px(60.)).child("Your answer"))
            .on_toggle(move |open, _, cx| {
                toggles.set(toggles.get() + 1);
                this.update(cx, |host, cx| {
                    host.open = open;
                    cx.notify();
                })
                .ok();
            })
            .on_remove(move |_, _, _| removes.set(removes.get() + 1));
        let long = format!("{} {}", "word ".repeat(80), "x".repeat(300));
        let block = QuoteBlock::new("block", long)
            .label("Show where it was written")
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
        let pressed = self.pressed.clone();
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                pressed.set(pressed.get() + 1)
            })
            .p(px(40.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .w(px(if self.narrow { 280. } else { 480. }))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(chip)
                    .child(block),
            )
            .child(action)
    }
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (host, cx) = cx.add_window_view(|_, _| Host::default());
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    (host, cx)
}

fn set(host: &Entity<Host>, cx: &mut VisualTestContext, change: impl FnOnce(&mut Host)) {
    host.update(cx, |host, cx| {
        change(host);
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn drawn(id: &str, cx: &mut VisualTestContext) -> Option<gpui_kit::Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window
            .try_find(id)
            .filter(|found| found.visible())
            .map(|found| found.bounds())
    })
}

#[gpui_kit::test]
fn a_floating_action_fades_in_by_its_point_and_away(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    assert_eq!(drawn("quote-it", cx), None, "no point, nothing drawn");
    assert_eq!(pending_frames(cx), 0);

    let at = point(px(300.), px(200.));
    set(&host, cx, |host| host.at = Some(at));
    advance(cx, HOVER / 3);
    let part = seen("quote-it").unwrap();
    assert!(0.0 < part && part < 1.0, "it fades in: {part}");
    assert!(pending_frames(cx) > 0);
    let fading = drawn("quote-it", cx).expect("drawn while it fades in");
    advance(cx, HOVER * 2);
    assert_eq!(seen("quote-it"), Some(1.0));
    let frame = drawn("quote-it", cx).expect("shown by its point");
    assert_eq!(fading, frame, "it fades in where it stands, never moving");
    assert!(frame.bottom() <= at.y, "above the point: {frame:?}");
    assert!(at.y - frame.bottom() <= px(8.), "right above it: {frame:?}");
    let middle = frame.origin.x + frame.size.width / 2.;
    assert!((middle - at.x).abs() < px(1.), "centred on it: {frame:?}");
    assert_eq!(pending_frames(cx), 0, "nothing is redrawn once it is there");

    cx.update(|window, cx| window.click("quote-it-button", cx));
    assert_eq!(host.read_with(cx, |host, _| host.clicks.get()), 1);

    set(&host, cx, |host| host.at = None);
    advance(cx, HOVER / 3);
    let going = seen("quote-it").unwrap();
    assert!(0.0 < going && going < 1.0, "it fades out: {going}");
    assert_eq!(
        drawn("quote-it", cx),
        Some(frame),
        "where it was while it fades"
    );
    advance(cx, HOVER * 2);
    assert_eq!(drawn("quote-it", cx), None, "gone once it has faded");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_press_in_the_first_frame_of_a_floating_action_is_its_click(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    let at = point(px(300.), px(200.));
    // Where it stands once shown.
    set(&host, cx, |host| host.at = Some(at));
    advance(cx, HOVER * 2);
    let frame = drawn("quote-it", cx).unwrap();
    let button = drawn("quote-it-button", cx).unwrap();
    set(&host, cx, |host| host.at = None);
    advance(cx, HOVER * 2);
    assert_eq!(drawn("quote-it", cx), None);

    // Asked again, and pressed in the very frame it starts to fade in, where it will stand.
    set(&host, cx, |host| host.at = Some(at));
    assert!(seen("quote-it").unwrap() < 0.5, "it is only appearing");
    let pressed = host.read_with(cx, |host, _| host.pressed.clone());
    // Near its top, where a pointer coming from the selection below reaches it last.
    let top = point(button.center().x, button.top() + px(2.));
    cx.simulate_mouse_down(top, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(top, MouseButton::Left, Default::default());
    assert_eq!(
        host.read_with(cx, |host, _| host.clicks.get()),
        1,
        "its click"
    );
    assert_eq!(
        pressed.get(),
        0,
        "what it stands over never heard the press"
    );

    // Its edge, beside the button, is its own too.
    let edge = point(frame.origin.x + px(1.), frame.center().y);
    assert!(!button.contains(&edge));
    cx.simulate_mouse_down(edge, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(edge, MouseButton::Left, Default::default());
    assert_eq!(
        host.read_with(cx, |host, _| host.clicks.get()),
        2,
        "a press on its edge"
    );
    assert_eq!(pressed.get(), 0);
}

#[gpui_kit::test]
fn a_floating_action_stays_inside_the_window(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    set(&host, cx, |host| host.at = Some(point(px(2.), px(4.))));
    advance(cx, HOVER * 2);
    let frame = drawn("quote-it", cx).expect("shown");
    assert!(
        frame.origin.x >= px(0.) && frame.origin.y >= px(0.),
        "{frame:?}"
    );
}

#[gpui_kit::test]
fn a_press_on_the_floating_action_is_its_own(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    set(&host, cx, |host| host.at = Some(point(px(300.), px(400.))));
    advance(cx, HOVER * 2);
    cx.simulate_mouse_down(
        point(px(700.), px(500.)),
        MouseButton::Left,
        Default::default(),
    );
    cx.simulate_mouse_up(
        point(px(700.), px(500.)),
        MouseButton::Left,
        Default::default(),
    );
    let pressed = host.read_with(cx, |host, _| host.pressed.clone());
    assert_eq!(pressed.get(), 1, "the page hears a press beside it");
    let frame = drawn("quote-it", cx).unwrap();
    cx.simulate_mouse_down(frame.center(), MouseButton::Left, Default::default());
    cx.simulate_mouse_up(frame.center(), MouseButton::Left, Default::default());
    assert_eq!(pressed.get(), 1, "the press on it stopped there");
    assert_eq!(host.read_with(cx, |host, _| host.clicks.get()), 1);
}

#[gpui_kit::test]
fn reduced_motion_shows_the_floating_action_at_once(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    set(&host, cx, |host| host.at = Some(point(px(300.), px(200.))));
    assert_eq!(seen("quote-it"), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
    set(&host, cx, |host| host.at = None);
    assert_eq!(drawn("quote-it", cx), None);
}

#[gpui_kit::test]
fn a_quote_chip_says_its_first_words_and_what_it_removes(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    cx.update(|window, _| {
        assert_eq!(
            window.find("chip-line").label(),
            Some(
                "Quote: Which port should the preview server listen on? The default one is taken."
            )
        );
        assert_eq!(window.find("chip-remove").label(), Some("Remove quote"));
    });
    cx.update(|window, cx| window.click("chip-remove", cx));
    host.read_with(cx, |host, _| {
        assert_eq!(host.removes.get(), 1);
        assert_eq!(host.toggles.get(), 0, "the remove button does not open it");
    });
    // The button's press eases back, then nothing moves.
    advance(cx, PANEL);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_click_on_a_quote_chip_unfolds_its_slot_and_folds_it_away(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    assert_eq!(drawn("chip-slot", cx), None, "folded");
    cx.update(|window, cx| window.click("chip-line", cx));
    assert_eq!(host.read_with(cx, |host, _| host.toggles.get()), 1);
    advance(cx, PANEL / 3);
    let part = drawn("chip-slot", cx)
        .expect("drawn as it unfolds")
        .size
        .height;
    assert!(px(0.) < part, "{part:?}");
    assert!(pending_frames(cx) > 0);
    advance(cx, PANEL * 2);
    let whole = drawn("chip-slot", cx).unwrap().size.height;
    assert!(part < whole && whole >= px(60.), "{part:?} then {whole:?}");
    assert_eq!(seen("chip-chevron"), Some(0.0), "the chevron turned open");
    assert_eq!(pending_frames(cx), 0);

    cx.update(|window, cx| window.click("chip-line", cx));
    advance(cx, PANEL / 3);
    let folding = drawn("chip-slot", cx).unwrap().size.height;
    assert!(folding < whole, "{folding:?}");
    advance(cx, PANEL * 2);
    assert_eq!(drawn("chip-slot", cx), None, "folded away");
    assert_eq!(seen("chip-chevron"), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_hover_of_a_quote_chip_and_a_quote_block_fades(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    for id in ["chip-line", "block"] {
        cx.update(|window, cx| window.hover(id, cx));
        advance(cx, HOVER / 3);
        let part = seen(id).unwrap();
        assert!(0.0 < part && part < 1.0, "{id} fades in: {part}");
        advance(cx, HOVER * 2);
        assert_eq!(seen(id), Some(1.0), "{id}");
        assert_eq!(pending_frames(cx), 0, "{id} at rest under the pointer");
        cx.simulate_mouse_move(point(px(790.), px(590.)), None, Default::default());
        advance(cx, HOVER * 2);
        assert_eq!(seen(id), Some(0.0), "{id} fades back");
    }
}

#[gpui_kit::test]
fn a_quote_block_wraps_inside_its_frame_and_answers_a_click(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    set(&host, cx, |host| host.narrow = true);
    let frame = drawn("block", cx).unwrap();
    let text = drawn("block-text", cx).unwrap();
    assert!(frame.size.width <= px(280.), "{frame:?}");
    assert!(text.right() <= frame.right(), "{text:?} in {frame:?}");
    assert!(text.size.height > px(40.), "it wraps: {text:?}");
    cx.update(|window, _| {
        assert!(
            window
                .find("block")
                .label()
                .is_some_and(|label| label.starts_with("Show where it was written: word word")),
        );
    });
    cx.update(|window, cx| window.click("block", cx));
    assert_eq!(host.read_with(cx, |host, _| host.clicks.get()), 1);
}

#[gpui_kit::test]
fn a_double_click_on_a_floating_action_that_goes_acts_once(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    set(&host, cx, |host| {
        host.goes_on_click = true;
        host.at = Some(point(px(300.), px(200.)));
    });
    advance(cx, HOVER * 2);
    let button = drawn("quote-it-button", cx).unwrap();
    cx.simulate_mouse_down(button.center(), MouseButton::Left, Default::default());
    cx.simulate_mouse_up(button.center(), MouseButton::Left, Default::default());
    cx.update(|window, cx| window.render_frame(cx));
    // The second click of the pair lands on it while it fades out.
    assert!(seen("quote-it").unwrap() > 0.0, "still drawn, fading out");
    cx.simulate_mouse_down(button.center(), MouseButton::Left, Default::default());
    cx.simulate_mouse_up(button.center(), MouseButton::Left, Default::default());
    assert_eq!(
        host.read_with(cx, |host, _| host.clicks.get()),
        1,
        "acted once"
    );
    let pressed = host.read_with(cx, |host, _| host.pressed.clone());
    assert_eq!(pressed.get(), 0, "what is under it still does not hear it");
}

#[gpui_kit::test]
fn a_click_on_a_floating_action_leaves_its_button_released(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    set(&host, cx, |host| host.at = Some(point(px(300.), px(200.))));
    advance(cx, HOVER * 2);
    let rest = drawn("quote-it-button-surface", cx).unwrap();
    cx.update(|window, cx| window.click("quote-it-button", cx));
    advance(cx, PRESS * 3);
    assert_eq!(host.read_with(cx, |host, _| host.clicks.get()), 1);
    assert_eq!(
        drawn("quote-it-button-surface", cx),
        Some(rest),
        "drawn at rest again once released"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_edge_of_a_floating_action_fades_its_hover_and_its_press(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    set(&host, cx, |host| host.at = Some(point(px(300.), px(200.))));
    advance(cx, HOVER * 2);
    let frame = drawn("quote-it", cx).unwrap();
    let edge = point(frame.origin.x + px(1.), frame.center().y);
    cx.simulate_mouse_move(edge, None, Default::default());
    advance(cx, HOVER / 3);
    let part = seen("quote-it-frame").unwrap();
    assert!(0.0 < part && part < 1.0, "its hover fades in: {part}");
    advance(cx, HOVER * 2);
    assert_eq!(seen("quote-it-frame"), Some(1.0));
    cx.simulate_mouse_down(edge, MouseButton::Left, Default::default());
    advance(cx, PRESS / 3);
    let press = seen("quote-it-frame-press").unwrap();
    assert!(0.0 < press && press < 1.0, "its press moves: {press}");
    cx.simulate_mouse_up(edge, MouseButton::Left, Default::default());
    advance(cx, PRESS * 3);
    assert_eq!(seen("quote-it-frame-press"), Some(0.0), "released");
    assert_eq!(host.read_with(cx, |host, _| host.clicks.get()), 1);
}

#[gpui_kit::test]
fn the_remove_button_of_a_quote_chip_is_released_after_a_click(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    let rest = drawn("chip-remove-surface", cx).unwrap();
    cx.update(|window, cx| window.click("chip-remove", cx));
    advance(cx, PRESS * 3);
    assert_eq!(host.read_with(cx, |host, _| host.removes.get()), 1);
    assert_eq!(drawn("chip-remove-surface", cx), Some(rest));
}
