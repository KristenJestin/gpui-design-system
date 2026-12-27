//! A button with an arrow of its own: the button does the usual thing, the arrow at its end opens
//! the list of the others, in one shape of two parts.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{Button, Icon, Menu, Popover, SplitButton, seen};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    Modifiers, ParentElement, Pixels, Render, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, px, size,
};

/// What the first part is, and what it was told.
#[derive(Default)]
struct Told {
    acted: Cell<usize>,
    held: RefCell<Vec<bool>>,
    disabled: Cell<bool>,
    chosen: Cell<bool>,
}

type First = fn() -> Button;

struct Host {
    popover: Entity<Popover>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_start()
            .gap(px(8.))
            .p(px(20.))
            .child(Button::secondary("sizes", "Sizes"))
            .child(self.popover.clone())
            .child(Button::quiet("after", "After"))
    }
}

/// The content of what the arrow opens: narrower than the split button.
fn content(_: &mut Window, _: &mut gpui_kit::App) -> AnyElement {
    div()
        .id("kept-line")
        .w(px(20.))
        .child("Low")
        .test_support()
        .into_any_element()
}

fn page(
    first: First,
    told: Rc<Told>,
    cx: &mut TestAppContext,
) -> (Entity<Popover>, &mut VisualTestContext) {
    init(cx);
    let kept: Rc<RefCell<Option<Entity<Popover>>>> = Rc::default();
    let keep = kept.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let popover = cx.new(|cx| {
            Popover::new(
                "pop",
                move |open, toggle, _, _| {
                    let (click, hold) = (told.clone(), told.clone());
                    let mut button = first()
                        .disabled(told.disabled.get())
                        .on_click(move |_, _, _| click.acted.set(click.acted.get() + 1));
                    if told.chosen.get() {
                        button = button.chosen(true);
                    }
                    // Only the button that is held is told: a held one is not clicked.
                    if !told.held.borrow().is_empty() {
                        button = button
                            .on_hold(move |held: &bool, _, _| hold.held.borrow_mut().push(*held));
                    }
                    SplitButton::new(button, "Views kept", open, toggle).into_any_element()
                },
                content,
                cx,
            )
        });
        *keep.borrow_mut() = Some(popover.clone());
        let host = cx.new(|_| Host { popover });
        Root::new(host, window, cx)
    });
    cx.simulate_resize(size(px(700.), px(400.)));
    cx.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx)
    });
    let popover = kept.borrow_mut().take().unwrap();
    (popover, cx)
}

fn eye() -> Button {
    Button::secondary("views", "Eye level")
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

/// A click of the pointer where `id` is: it goes to whatever is on top there.
fn click(id: &str, cx: &mut VisualTestContext) {
    let at = bounds(id, cx).center();
    cx.simulate_click(at, Modifiers::default());
    cx.update(|window, cx| window.render_frame(cx));
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
}

fn is_open(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    popover.read_with(cx, |popover, _| popover.is_open())
}

fn focused(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).focused()) == Some(true)
}

#[gpui_kit::test]
fn the_button_acts_and_the_arrow_opens(cx: &mut TestAppContext) {
    let told: Rc<Told> = Rc::default();
    let (popover, cx) = page(eye, told.clone(), cx);
    click("views", cx);
    assert_eq!(told.acted.get(), 1);
    assert!(!is_open(&popover, cx), "the button opens nothing");
    click("views-arrow", cx);
    assert!(is_open(&popover, cx));
    assert_eq!(told.acted.get(), 1, "the arrow does not act");
}

#[gpui_kit::test]
fn the_two_parts_are_one_shape(cx: &mut TestAppContext) {
    let (_, cx) = page(eye, Rc::default(), cx);
    let (first, arrow, line) = (
        bounds("views", cx),
        bounds("views-arrow", cx),
        bounds("views-line", cx),
    );
    let beside = bounds("sizes", cx);
    assert_eq!(first.size.height, beside.size.height);
    assert_eq!(arrow.size.height, beside.size.height);
    assert_eq!(first.top(), beside.top());
    assert_eq!(arrow.top(), beside.top());
    // Nothing between them but the line.
    assert_eq!(line.left(), first.right());
    assert_eq!(line.right(), arrow.left());
    assert_eq!(line.size.width, px(1.));
    assert_eq!(line.size.height, first.size.height);
    let whole = bounds("views-split", cx);
    assert_eq!((whole.left(), whole.right()), (first.left(), arrow.right()));
    assert_eq!(arrow.size.width, px(27.));
}

#[gpui_kit::test]
fn every_kind_of_button_is_split_at_its_own_height(cx: &mut TestAppContext) {
    let kinds: [(First, f32, f32); 4] = [
        (|| Button::primary("views", "Keep"), 30., 27.),
        (eye, 30., 27.),
        (|| Button::quiet("views", "Keep"), 30., 27.),
        (|| Button::icon("views", Icon::Bell, "Keep"), 28., 19.),
    ];
    for (first, height, width) in kinds {
        let (_, cx) = page(first, Rc::default(), cx);
        let arrow = bounds("views-arrow", cx);
        assert_eq!(bounds("views", cx).size.height, px(height));
        assert_eq!(arrow.size.height, px(height));
        assert_eq!(arrow.size.width, px(width));
        assert!(seen::colour("views-line").is_some());
    }
}

#[gpui_kit::test]
fn each_part_is_a_stop_of_the_tab_key(cx: &mut TestAppContext) {
    let (popover, cx) = page(eye, Rc::default(), cx);
    press("tab", cx);
    assert!(focused("views", cx), "the first part");
    press("tab", cx);
    assert!(focused("views-arrow", cx), "then the arrow");
    press("shift-tab", cx);
    assert!(focused("views", cx));
    assert!(!is_open(&popover, cx));
}

#[gpui_kit::test]
fn the_down_arrow_on_the_first_part_opens_too(cx: &mut TestAppContext) {
    let told: Rc<Told> = Rc::default();
    let (popover, cx) = page(eye, told.clone(), cx);
    press("tab", cx);
    press("down", cx);
    assert!(is_open(&popover, cx));
    assert_eq!(told.acted.get(), 0);
}

#[gpui_kit::test]
fn the_list_is_under_the_whole_shape(cx: &mut TestAppContext) {
    let (_, cx) = page(eye, Rc::default(), cx);
    click("views-arrow", cx);
    advance(cx, PANEL * 2);
    let (whole, list) = (bounds("views-split", cx), bounds("pop-menu", cx));
    assert_eq!(list.right(), whole.right(), "at the shape's edge");
    assert!(list.top() >= whole.bottom() && list.top() - whole.bottom() < px(12.));
    assert!(
        list.size.width >= whole.size.width,
        "as wide as it at least: {list:?} {whole:?}"
    );
}

#[gpui_kit::test]
fn a_disabled_action_leaves_the_arrow(cx: &mut TestAppContext) {
    let told: Rc<Told> = Rc::default();
    told.disabled.set(true);
    let (popover, cx) = page(eye, told.clone(), cx);
    click("views", cx);
    assert_eq!(told.acted.get(), 0);
    press("tab", cx);
    assert!(focused("sizes", cx) || focused("views-arrow", cx));
    click("views-arrow", cx);
    assert!(is_open(&popover, cx));
}

#[gpui_kit::test]
fn a_click_on_the_arrow_of_an_open_list_closes_it(cx: &mut TestAppContext) {
    let (popover, cx) = page(eye, Rc::default(), cx);
    click("views-arrow", cx);
    advance(cx, PANEL * 2);
    click("views-arrow", cx);
    assert!(!is_open(&popover, cx), "closed, and not opened again");
    advance(cx, PANEL * 2);
    assert!(!is_open(&popover, cx));
}

#[gpui_kit::test]
fn escape_closes_the_list_and_the_focus_comes_back_to_the_arrow(cx: &mut TestAppContext) {
    let (popover, cx) = page(eye, Rc::default(), cx);
    click("views-arrow", cx);
    advance(cx, PANEL * 2);
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(!is_open(&popover, cx));
    assert!(focused("views-arrow", cx));
}

#[gpui_kit::test]
fn the_first_part_is_held_as_any_button(cx: &mut TestAppContext) {
    let told: Rc<Told> = Rc::default();
    told.held.borrow_mut().push(false);
    let (popover, cx) = page(eye, told.clone(), cx);
    click("views", cx);
    assert_eq!(told.held.borrow()[1..], [true, false]);
    assert!(!is_open(&popover, cx));
}

#[gpui_kit::test]
fn the_arrow_turns_as_the_list_opens_and_then_stops(cx: &mut TestAppContext) {
    let (_, cx) = page(eye, Rc::default(), cx);
    assert_eq!(seen::seen("views-arrow-chevron"), Some(0.0));
    click("views-arrow", cx);
    advance(cx, PANEL / 4);
    let part = seen::seen("views-arrow-chevron").unwrap();
    assert!(part > 0.0 && part < 1.0, "it turns over frames: {part}");
    advance(cx, PANEL * 2);
    assert_eq!(seen::seen("views-arrow-chevron"), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_chosen_first_part_fills_the_shape_and_its_line_stays_seen(cx: &mut TestAppContext) {
    let told: Rc<Told> = Rc::default();
    let (_, cx) = page(eye, told.clone(), cx);
    let rest = seen::colour("views-line").unwrap();
    told.chosen.set(true);
    cx.update(|window, cx| {
        window.refresh();
        window.render_frame(cx)
    });
    advance(cx, PANEL * 2);
    let chosen = seen::colour("views-line").unwrap();
    assert_ne!(rest, chosen, "the line reads on the accent");
}

#[gpui_kit::test]
fn a_menu_opens_from_the_arrow_and_gives_the_focus_back_to_it(cx: &mut TestAppContext) {
    init(cx);
    let kept: Rc<RefCell<Option<Entity<Menu>>>> = Rc::default();
    let keep = kept.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let menu = cx.new(|cx| {
            Menu::new("kept", "Views kept", cx)
                .split(|_, _| Button::secondary("views", "Eye level, from the low side"))
                .width(px(100.))
                .entry("low", "Low", None, |_, _| {})
        });
        *keep.borrow_mut() = Some(menu.clone());
        let view = cx.new(|_| Alone(menu));
        Root::new(view, window, cx)
    });
    cx.simulate_resize(size(px(700.), px(400.)));
    cx.update(|window, cx| window.render_frame(cx));
    let menu = kept.borrow_mut().take().unwrap();
    let open = |cx: &mut VisualTestContext| menu.read_with(cx, |menu, _| menu.is_open());

    click("views-arrow", cx);
    advance(cx, PANEL * 2);
    assert!(open(cx));
    let (whole, list) = (bounds("views-split", cx), bounds("kept-menu", cx));
    assert_eq!(list.right(), whole.right());
    assert!(list.top() >= whole.bottom());
    assert!(list.size.width >= whole.size.width, "{list:?} {whole:?}");

    click("views-arrow", cx);
    advance(cx, PANEL * 2);
    assert!(!open(cx), "closed, and not opened again");

    click("views-arrow", cx);
    advance(cx, PANEL * 2);
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(!open(cx));
    assert!(focused("views-arrow", cx));
}

struct Alone(Entity<Menu>);

impl Render for Alone {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(40.))
            .child(self.0.clone())
    }
}
