//! The controls that edit a short list in place, and those that choose a number: a chip that opens,
//! a strip between two arrows, a stepper, a choice that is a number, a dashed "add" button, a cell
//! tied to the next one and a message the keyboard reaches. On GPUI's test platform, under
//! gpui-kit's root, which moves the focus.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER, PANEL};
use gpui_design_system::seen::seen;
use gpui_design_system::toast::{NOTICE_STAYS, STAYS_AFTER_HOVER};
use gpui_design_system::{
    Button, CELL_GAP, GridCell, Icon, RemovableChip, ScrollStrip, Segmented, Stepper, StripHandle,
    Toast, ToastStack, toast,
};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement, Pixels,
    Render, Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};

type Draw = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct Page {
    draw: Draw,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .child((self.draw)(window, cx))
    }
}

fn page(
    cx: &mut TestAppContext,
    draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|_| Page {
            draw: Box::new(draw),
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(700.), px(400.)));
    cx.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
    });
    (built.unwrap(), cx)
}

/// Draws the page as its state is now.
fn redraw(page: &Entity<Page>, cx: &mut VisualTestContext) {
    page.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn reduce(cx: &mut VisualTestContext) {
    cx.update(|_, cx| cx.set_reduce_motion(true));
}

fn click(id: &str, page: &Entity<Page>, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.click(id, cx));
    redraw(page, cx);
}

fn press(key: &str, page: &Entity<Page>, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    redraw(page, cx);
}

fn hover(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.hover(id, cx));
    cx.run_until_parked();
    // What the pointer changed is on its way from this frame on.
    cx.update(|window, cx| window.render_frame(cx));
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn focused(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| {
        window
            .try_find(id)
            .is_some_and(|found| found.focused() == Some(true))
    })
}

/// How far `id` was last drawn along its state.
fn at(id: &str) -> f32 {
    seen(id.to_owned()).unwrap_or(0.)
}

fn midway(id: &str) {
    let at = at(id);
    assert!(0. < at && at < 1., "{id} is on its way: {at}");
}

// ── A stepper ──────────────────────────────────────────────────────────────────────────────────

struct Number {
    value: Cell<i64>,
    told: RefCell<Vec<i64>>,
}

fn stepper(
    value: i64,
    cx: &mut TestAppContext,
) -> (Rc<Number>, Entity<Page>, &mut VisualTestContext) {
    let number = Rc::new(Number {
        value: Cell::new(value),
        told: RefCell::default(),
    });
    let shown = number.clone();
    let (page, cx) = page(cx, move |_, _| {
        let told = shown.clone();
        div()
            .child(
                Stepper::new("copies", "Copies", shown.value.get(), 1..=100)
                    .written(|copies| format!("{copies} ×"))
                    .on_change(move |to, _, _| {
                        told.value.set(to);
                        told.told.borrow_mut().push(to);
                    }),
            )
            .child(GridCell::new("next", "Next", false).on_click(|_, _| {}))
            .into_any_element()
    });
    (number, page, cx)
}

#[gpui_kit::test]
fn a_stepper_stops_at_its_limits(cx: &mut TestAppContext) {
    let (number, page, cx) = stepper(99, cx);
    click("copies-more", &page, cx);
    assert_eq!(*number.told.borrow(), [100]);
    click("copies-more", &page, cx);
    assert_eq!(*number.told.borrow(), [100], "nothing past the most");
    click("copies-less", &page, cx);
    assert_eq!(*number.told.borrow(), [100, 99]);
    number.value.set(1);
    redraw(&page, cx);
    click("copies-less", &page, cx);
    assert_eq!(*number.told.borrow(), [100, 99], "nor under the least");
}

#[gpui_kit::test]
fn a_stepper_is_one_stop_of_the_tab_key_and_the_arrows_step_it(cx: &mut TestAppContext) {
    let (number, page, cx) = stepper(50, cx);
    press("tab", &page, cx);
    assert!(focused("copies", cx));
    for (key, to) in [
        ("up", 51),
        ("right", 52),
        ("down", 51),
        ("left", 50),
        ("home", 1),
        ("end", 100),
    ] {
        press(key, &page, cx);
        assert_eq!(number.value.get(), to, "{key}");
    }
    press("up", &page, cx);
    press("end", &page, cx);
    assert_eq!(
        number.told.borrow().len(),
        6,
        "at its limit nothing is told"
    );
    press("tab", &page, cx);
    assert!(focused("next", cx), "its buttons are no stops");
}

#[gpui_kit::test]
fn a_stepper_keeps_its_width_whatever_the_number(cx: &mut TestAppContext) {
    let (number, page, cx) = stepper(1, cx);
    let (whole, more) = (bounds("copies", cx), bounds("copies-more", cx));
    for value in [9, 10, 99, 100] {
        number.value.set(value);
        redraw(&page, cx);
        assert_eq!(bounds("copies", cx), whole, "{value}");
        assert_eq!(bounds("copies-more", cx), more, "{value}");
    }
}

#[gpui_kit::test]
fn a_button_of_a_stepper_fades_off_at_its_limit_and_lights_under_the_pointer(
    cx: &mut TestAppContext,
) {
    let (number, page, cx) = stepper(50, cx);
    assert_eq!(at("copies-more-off"), 0.);
    hover("copies-more", cx);
    advance(cx, HOVER / 3);
    midway("copies-more-hover");
    advance(cx, HOVER * 2);
    assert_eq!(at("copies-more-hover"), 1.);
    number.value.set(100);
    redraw(&page, cx);
    midway("copies-value");
    advance(cx, HOVER / 3);
    midway("copies-more-off");
    advance(cx, HOVER * 2);
    assert_eq!((at("copies-more-off"), at("copies-value")), (1., 1.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_a_stepper_jumps(cx: &mut TestAppContext) {
    let (number, page, cx) = stepper(50, cx);
    reduce(cx);
    number.value.set(100);
    redraw(&page, cx);
    assert_eq!((at("copies-more-off"), at("copies-value")), (1., 1.));
    hover("copies-less", cx);
    redraw(&page, cx);
    assert_eq!(at("copies-less-hover"), 1.);
}

// ── A choice that is a number ──────────────────────────────────────────────────────────────────

struct Span {
    chosen: Cell<usize>,
    weeks: Cell<i64>,
}

fn span(cx: &mut TestAppContext) -> (Rc<Span>, Entity<Page>, &mut VisualTestContext) {
    let span = Rc::new(Span {
        chosen: Cell::new(0),
        weeks: Cell::new(11),
    });
    let shown = span.clone();
    let (page, cx) = page(cx, move |_, _| {
        let (chosen, stepped) = (shown.clone(), shown.clone());
        let options = [("day", "A day"), ("weeks", ""), ("always", "Always")];
        let choices = Segmented::new("span", "Weeks", options, shown.chosen.get())
            .number(
                1,
                shown.weeks.get(),
                1..=12,
                |weeks| format!("{weeks} weeks"),
                move |weeks, _, _| {
                    stepped.weeks.set(weeks);
                    stepped.chosen.set(1);
                },
            )
            .on_choose(move |index, _, _| chosen.chosen.set(index));
        div().flex().child(choices).into_any_element()
    });
    (span, page, cx)
}

#[gpui_kit::test]
fn a_step_of_a_number_chooses_it_and_stops_at_its_limits(cx: &mut TestAppContext) {
    let (span, page, cx) = span(cx);
    let now = |span: &Span| (span.chosen.get(), span.weeks.get());
    click("span-more", &page, cx);
    assert_eq!(now(&span), (1, 12), "it is the choice from then on");
    click("span-more", &page, cx);
    assert_eq!(now(&span), (1, 12), "nothing past the most");
    click("span-always", &page, cx);
    click("span-weeks", &page, cx);
    assert_eq!(now(&span), (1, 12), "a click on the number chooses it");
    span.weeks.set(1);
    redraw(&page, cx);
    click("span-less", &page, cx);
    assert_eq!(now(&span), (1, 1), "nor under the least");
}

#[gpui_kit::test]
fn the_arrows_step_a_number_that_is_chosen_and_go_through_the_choices(cx: &mut TestAppContext) {
    let (span, page, cx) = span(cx);
    let now = |span: &Span| (span.chosen.get(), span.weeks.get());
    press("tab", &page, cx);
    assert!(focused("span", cx));
    press("right", &page, cx);
    assert_eq!(now(&span), (1, 11));
    press("up", &page, cx);
    press("up", &page, cx);
    assert_eq!(now(&span), (1, 12), "it stays on the number at its limit");
    press("down", &page, cx);
    assert_eq!(now(&span), (1, 11));
    press("right", &page, cx);
    assert_eq!(now(&span), (2, 11));
    press("up", &page, cx);
    assert_eq!(now(&span), (1, 11), "elsewhere up goes to the one before");
}

#[gpui_kit::test]
fn a_number_keeps_its_width_and_the_highlight_slides_over_it_whole(cx: &mut TestAppContext) {
    let (span, page, cx) = span(cx);
    let whole = bounds("span", cx);
    let less = bounds("span-less", cx);
    let more = bounds("span-more", cx);
    let first = bounds("span-mark", cx);
    span.chosen.set(1);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    let sliding = bounds("span-mark", cx);
    assert!(first.left() < sliding.left() && sliding.left() < less.left());
    advance(cx, PANEL * 2);
    let mark = bounds("span-mark", cx);
    assert!((mark.left() - less.left()).abs() < px(0.5));
    assert!((mark.right() - more.right()).abs() < px(0.5));
    for weeks in [1, 9, 12] {
        span.weeks.set(weeks);
        redraw(&page, cx);
        assert_eq!(bounds("span", cx), whole, "{weeks}");
        assert_eq!(bounds("span-more", cx), more, "{weeks}");
    }
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0);
    reduce(cx);
    span.chosen.set(0);
    redraw(&page, cx);
    assert_eq!(bounds("span-mark", cx), first, "at once");
}

// ── A chip that opens ──────────────────────────────────────────────────────────────────────────

struct Chips {
    present: Cell<bool>,
    under_way: Cell<bool>,
    told: RefCell<Vec<&'static str>>,
}

const LONG: &str = "The harbour before the sun is up, seen from the end of the longest pier";

fn chips(cx: &mut TestAppContext) -> (Rc<Chips>, Entity<Page>, &mut VisualTestContext) {
    let chips = Rc::new(Chips {
        present: Cell::new(true),
        under_way: Cell::new(false),
        told: RefCell::default(),
    });
    let shown = chips.clone();
    let (page, cx) = page(cx, move |_, _| {
        let (opened, removed) = (shown.clone(), shown.clone());
        div()
            .flex()
            .child(
                RemovableChip::new("dawn", "Dawn")
                    .at_rest()
                    .present(shown.present.get())
                    .under_way(shown.under_way.get())
                    .on_open(move |_, _, _| opened.told.borrow_mut().push("open"))
                    .on_remove(move |_, _, _| removed.told.borrow_mut().push("remove")),
            )
            .child(
                RemovableChip::new("long", LONG)
                    .at_rest()
                    .on_open(|_, _, _| {}),
            )
            .into_any_element()
    });
    (chips, page, cx)
}

#[gpui_kit::test]
fn the_name_of_a_chip_opens_it_and_its_cross_takes_it_out(cx: &mut TestAppContext) {
    let (chips, page, cx) = chips(cx);
    click("dawn-open", &page, cx);
    assert_eq!(*chips.told.borrow(), ["open"]);
    click("dawn-remove", &page, cx);
    assert_eq!(*chips.told.borrow(), ["open", "remove"]);
    cx.update(|window, _| {
        assert_eq!(window.find("dawn-open").label(), Some("Dawn"));
        assert_eq!(window.find("dawn-remove").label(), Some("Remove Dawn"));
    });
}

#[gpui_kit::test]
fn the_keyboard_opens_a_chip_and_takes_it_out(cx: &mut TestAppContext) {
    let (chips, page, cx) = chips(cx);
    press("tab", &page, cx);
    assert!(focused("dawn-open", cx));
    advance(cx, HOVER * 2);
    assert_eq!(at("dawn-open-focus-ring"), 1.);
    press("enter", &page, cx);
    assert_eq!(*chips.told.borrow(), ["open"]);
    press("tab", &page, cx);
    assert!(focused("dawn-remove", cx));
    press("enter", &page, cx);
    assert_eq!(*chips.told.borrow(), ["open", "remove"]);
}

#[gpui_kit::test]
fn a_chip_that_leaves_folds_away_and_is_asked_nothing_more(cx: &mut TestAppContext) {
    let (chips, page, cx) = chips(cx);
    let whole = bounds("dawn", cx).size.width;
    chips.present.set(false);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    let part = bounds("dawn", cx).size.width;
    assert!(px(0.) < part && part < whole, "{part:?} of {whole:?}");
    press("tab", &page, cx);
    assert!(focused("long-open", cx), "it is no stop any more");
    press("shift-tab", &page, cx);
    press("enter", &page, cx);
    assert_eq!(*chips.told.borrow(), Vec::<&str>::new());
    advance(cx, PANEL * 2);
    assert!(!there("dawn", cx));
    chips.present.set(true);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    let part = bounds("dawn", cx).size.width;
    assert!(px(0.) < part && part < whole, "and unfolds: {part:?}");
    advance(cx, PANEL * 2);
    assert_eq!(bounds("dawn", cx).size.width, whole);
    reduce(cx);
    chips.present.set(false);
    redraw(&page, cx);
    assert!(!there("dawn", cx), "with reduced motion, at once");
}

#[gpui_kit::test]
fn the_chip_under_way_is_outlined_and_moves_nothing(cx: &mut TestAppContext) {
    let (chips, page, cx) = chips(cx);
    let (dawn, long) = (bounds("dawn", cx), bounds("long", cx));
    let selected =
        |cx: &mut VisualTestContext| cx.update(|window, _| window.find("dawn").selected());
    assert_eq!(selected(cx), Some(false));
    chips.under_way.set(true);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    midway("dawn-under-way");
    advance(cx, PANEL * 2);
    assert_eq!(at("dawn-under-way"), 1.);
    assert_eq!(selected(cx), Some(true));
    assert_eq!((bounds("dawn", cx), bounds("long", cx)), (dawn, long));
    assert_eq!(pending_frames(cx), 0);
    reduce(cx);
    chips.under_way.set(false);
    redraw(&page, cx);
    assert_eq!(at("dawn-under-way"), 0.);
}

#[gpui_kit::test]
fn the_name_of_a_chip_lights_under_the_pointer(cx: &mut TestAppContext) {
    let (_, page, cx) = chips(cx);
    hover("dawn-open", cx);
    advance(cx, HOVER / 3);
    midway("dawn-open-hover");
    advance(cx, HOVER * 2);
    assert_eq!(at("dawn-open-hover"), 1.);
    reduce(cx);
    hover("long-open", cx);
    redraw(&page, cx);
    assert_eq!((at("dawn-open-hover"), at("long-open-hover")), (0., 1.));
}

#[gpui_kit::test]
fn a_chip_with_a_long_name_keeps_its_cross(cx: &mut TestAppContext) {
    let (_, _, cx) = chips(cx);
    let (chip, cross) = (bounds("long-body", cx), bounds("long-remove", cx));
    assert!(chip.size.width <= px(240.), "{chip:?}");
    assert!(cross.right() <= chip.right(), "{cross:?} in {chip:?}");
    assert!(bounds("long-open", cx).right() <= cross.left());
}

// ── A strip between two arrows ─────────────────────────────────────────────────────────────────

const TILE: f32 = 50.;
const WIDTH: f32 = 300.;

struct Tiles {
    count: Cell<usize>,
    reveal: Cell<Option<(u64, usize)>>,
    handle: StripHandle,
}

fn tiles(
    count: usize,
    cx: &mut TestAppContext,
) -> (Rc<Tiles>, Entity<Page>, &mut VisualTestContext) {
    let tiles = Rc::new(Tiles {
        count: Cell::new(count),
        reveal: Cell::new(None),
        handle: StripHandle::default(),
    });
    let shown = tiles.clone();
    let (page, cx) = page(cx, move |_, _| {
        let mut strip = ScrollStrip::new("strip", &shown.handle).arrows();
        if let Some((request, index)) = shown.reveal.get() {
            strip = strip.reveal(request, index);
        }
        let cells = (0..shown.count.get()).map(|n| {
            GridCell::new(format!("tile-{n}"), n.to_string(), false)
                .size(px(TILE), px(30.))
                .on_click(|_, _| {})
        });
        div()
            .w(px(WIDTH))
            .child(strip.children(cells))
            .into_any_element()
    });
    advance(cx, PANEL * 2);
    (tiles, page, cx)
}

fn scrolled(tiles: &Tiles) -> f32 {
    -f32::from(tiles.handle.scroll().offset().x)
}

/// Whether tile `n` is whole in what shows of the strip.
fn in_sight(n: usize, cx: &mut VisualTestContext) -> bool {
    let (tile, view) = (bounds(&format!("tile-{n}"), cx), bounds("strip-scroll", cx));
    tile.left() >= view.left() - px(0.5) && tile.right() <= view.right() + px(0.5)
}

#[gpui_kit::test]
fn the_arrows_of_a_strip_come_when_its_tiles_do_not_fit_and_go_when_they_do(
    cx: &mut TestAppContext,
) {
    let (tiles, page, cx) = tiles(3, cx);
    assert!(!there("strip-after", cx), "three fit");
    assert_eq!(bounds("strip-scroll", cx).size.width, px(WIDTH));
    tiles.count.set(12);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    midway("strip-arrows");
    advance(cx, PANEL * 2);
    assert_eq!(at("strip-arrows"), 1.);
    let (before, after) = (bounds("strip-before", cx), bounds("strip-after", cx));
    let (view, strip) = (bounds("strip-scroll", cx), bounds("strip", cx));
    assert!(before.left() >= strip.left() && before.right() <= view.left());
    assert!(after.left() >= view.right() && after.right() <= strip.right());
    assert_eq!(pending_frames(cx), 0);
    // Six fill the strip without the arrows, and would not fit between them.
    tiles.count.set(6);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    midway("strip-arrows");
    advance(cx, PANEL * 2);
    assert!(!there("strip-after", cx));
    assert_eq!(pending_frames(cx), 0, "they do not come and go in turn");
}

#[gpui_kit::test]
fn an_arrow_glides_the_strip_and_is_off_at_its_end(cx: &mut TestAppContext) {
    let (tiles, page, cx) = tiles(12, cx);
    let view = f32::from(bounds("strip-scroll", cx).size.width);
    click("strip-before", &page, cx);
    advance(cx, PANEL * 2);
    assert_eq!(scrolled(&tiles), 0., "nothing before the first");
    click("strip-after", &page, cx);
    advance(cx, PANEL / 3);
    let part = scrolled(&tiles);
    assert!(0. < part && part < view * 0.8, "it glides: {part}");
    advance(cx, PANEL * 2);
    assert!((scrolled(&tiles) - view * 0.8).abs() < 1.);
    // Two clicks in a row add up.
    click("strip-after", &page, cx);
    click("strip-after", &page, cx);
    advance(cx, PANEL * 2);
    let end = 12. * TILE - view;
    assert!((scrolled(&tiles) - end).abs() < 1., "{}", scrolled(&tiles));
    assert!(in_sight(11, cx));
    // The arrow's tooltip, under the pointer, has come too.
    advance(cx, PANEL * 4);
    assert_eq!(pending_frames(cx), 0);
    reduce(cx);
    click("strip-before", &page, cx);
    redraw(&page, cx);
    let jumped = scrolled(&tiles);
    assert!(
        (jumped - (end - view * 0.8)).abs() < 1.,
        "at once: {jumped}"
    );
}

#[gpui_kit::test]
fn the_keyboard_and_the_owner_bring_a_tile_into_sight(cx: &mut TestAppContext) {
    let (tiles, page, cx) = tiles(12, cx);
    for n in 0..12 {
        press("tab", &page, cx);
        advance(cx, PANEL * 2);
        assert!(focused(&format!("tile-{n}"), cx), "tile {n}");
        assert!(in_sight(n, cx), "tile {n} is brought into sight");
    }
    tiles.reveal.set(Some((1, 0)));
    redraw(&page, cx);
    advance(cx, PANEL * 3);
    assert_eq!(scrolled(&tiles), 0., "its owner brings one back");
    assert!(focused("tile-11", cx), "the keyboard stays where it is");
}

#[gpui_kit::test]
fn an_arrow_is_pressed_by_the_keyboard(cx: &mut TestAppContext) {
    let (tiles, page, cx) = tiles(12, cx);
    press("shift-tab", &page, cx);
    assert!(focused("strip-after", cx), "the last stop of the page");
    press("enter", &page, cx);
    advance(cx, PANEL * 2);
    assert!(scrolled(&tiles) > 0.);
}

// ── A dashed button that adds ──────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_dashed_button_is_a_stop_of_the_tab_key_and_adds(cx: &mut TestAppContext) {
    let added = Rc::new(Cell::new(0));
    let told = added.clone();
    let (page, cx) = page(cx, move |_, _| {
        let told = told.clone();
        div()
            .flex()
            .child(
                Button::secondary("add", "Add a place")
                    .leading(Icon::Plus)
                    .dashed()
                    .on_click(move |_, _, _| told.set(told.get() + 1)),
            )
            .child(Button::secondary("plain", "Add a place").leading(Icon::Plus))
            .into_any_element()
    });
    assert_eq!(
        bounds("add", cx).size,
        bounds("plain", cx).size,
        "as large as the others"
    );
    press("tab", &page, cx);
    assert!(focused("add", cx));
    press("enter", &page, cx);
    assert_eq!(added.get(), 1);
    click("add", &page, cx);
    assert_eq!(added.get(), 2);
    advance(cx, HOVER * 2);
}

// ── A cell tied to the next one ────────────────────────────────────────────────────────────────

fn cells(cx: &mut TestAppContext) -> (Rc<[Cell<bool>; 3]>, Entity<Page>, &mut VisualTestContext) {
    let on: Rc<[Cell<bool>; 3]> = Rc::default();
    let shown = on.clone();
    let (page, cx) = page(cx, move |_, _| {
        let cells = (0..3).map(|n| {
            let turned = shown.clone();
            GridCell::new(format!("day-{n}"), (n + 1).to_string(), shown[n].get())
                .says(format!("Monday {}", n + 1))
                .tied(shown.get(n + 1).is_some_and(Cell::get))
                .on_click(move |_, _| turned[n].set(!turned[n].get()))
        });
        div()
            .flex()
            .gap(CELL_GAP)
            .children(cells)
            .into_any_element()
    });
    (on, page, cx)
}

#[gpui_kit::test]
fn a_cell_is_turned_by_a_click_and_by_the_keyboard(cx: &mut TestAppContext) {
    let (on, page, cx) = cells(cx);
    let now = |on: &[Cell<bool>; 3]| on.each_ref().map(Cell::get);
    click("day-1", &page, cx);
    assert_eq!(now(&on), [false, true, false]);
    cx.update(|window, _| assert_eq!(window.find("day-1").label(), Some("Monday 2")));
    click("day-1", &page, cx);
    assert_eq!(now(&on), [false, false, false]);
    // The click left the keyboard on it.
    press("tab", &page, cx);
    assert!(focused("day-2", cx));
    press("space", &page, cx);
    assert_eq!(now(&on), [false, false, true]);
}

#[gpui_kit::test]
fn two_cells_that_are_in_are_tied_over_their_gap(cx: &mut TestAppContext) {
    let (on, page, cx) = cells(cx);
    let places = |cx: &mut VisualTestContext| [0, 1, 2].map(|n| bounds(&format!("day-{n}"), cx));
    let before = places(cx);
    on[0].set(true);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    midway("day-0");
    advance(cx, PANEL * 2);
    assert!(!there("day-0-tie", cx), "alone, it is tied to nothing");
    on[1].set(true);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    midway("day-0-tie");
    advance(cx, PANEL * 2);
    let tie = bounds("day-0-tie", cx);
    assert!(tie.left() < before[0].right() && tie.right() > before[1].left());
    assert_eq!(tie.size.height, before[0].size.height);
    assert_eq!(places(cx), before, "no cell moved for it");
    assert!(!there("day-1-tie", cx));
    on[1].set(false);
    redraw(&page, cx);
    advance(cx, PANEL / 3);
    midway("day-0-tie");
    advance(cx, PANEL * 2);
    assert!(!there("day-0-tie", cx));
    assert_eq!(pending_frames(cx), 0);
    reduce(cx);
    on[1].set(true);
    redraw(&page, cx);
    assert_eq!((at("day-1"), at("day-0-tie")), (1., 1.), "at once");
}

#[gpui_kit::test]
fn a_cell_lights_under_the_pointer(cx: &mut TestAppContext) {
    let (_, page, cx) = cells(cx);
    hover("day-0", cx);
    advance(cx, HOVER / 3);
    midway("day-0-hover");
    advance(cx, HOVER * 2);
    assert_eq!(at("day-0-hover"), 1.);
    reduce(cx);
    hover("day-2", cx);
    redraw(&page, cx);
    assert_eq!((at("day-0-hover"), at("day-2-hover")), (0., 1.));
}

// ── A message with one action ──────────────────────────────────────────────────────────────────

fn messages(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    let kept: RefCell<Option<Entity<ToastStack>>> = RefCell::default();
    page(cx, move |_, cx| {
        let mut kept = kept.borrow_mut();
        let stack = kept.get_or_insert_with(|| cx.new(ToastStack::new));
        stack.clone().into_any_element()
    })
}

fn taken_out(back: &Rc<Cell<usize>>) -> Toast {
    let back = back.clone();
    Toast::notice("Dawn is taken out").action("Put it back", move |_, _| back.set(back.get() + 1))
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_action_of_a_message_that_waits_for_it(cx: &mut TestAppContext) {
    let (page, cx) = messages(cx);
    let back = Rc::new(Cell::new(0));
    cx.update(|_, cx| toast(taken_out(&back).reachable(), cx));
    advance(cx, ENTER * 2);
    press("tab", &page, cx);
    assert!(focused("toast-1-action", cx));
    advance(cx, NOTICE_STAYS * 2);
    assert!(there("toast-1", cx), "it stays while the keyboard is on it");
    press("tab", &page, cx);
    assert!(focused("toast-1-dismiss", cx));
    press("shift-tab", &page, cx);
    press("enter", &page, cx);
    assert_eq!(back.get(), 1);
    advance(cx, PANEL * 2);
    assert!(!there("toast-1", cx));
    // Left by the keyboard, it goes.
    cx.update(|_, cx| toast(taken_out(&back).reachable(), cx));
    advance(cx, ENTER * 2);
    press("tab", &page, cx);
    advance(cx, NOTICE_STAYS * 2);
    assert!(there("toast-2", cx));
    cx.update(|window, cx| window.blur(cx));
    redraw(&page, cx);
    advance(cx, STAYS_AFTER_HOVER + PANEL * 2);
    assert!(!there("toast-2", cx));
}

// ── What does not ask for any of it is as it was ───────────────────────────────────────────────

#[gpui_kit::test]
fn without_the_new_options_nothing_changes(cx: &mut TestAppContext) {
    let handle = StripHandle::default();
    let kept: RefCell<Option<Entity<ToastStack>>> = RefCell::default();
    let (page, cx) = page(cx, move |_, cx| {
        let mut kept = kept.borrow_mut();
        let stack = kept.get_or_insert_with(|| cx.new(ToastStack::new)).clone();
        let tiles = (0..12).map(|n| {
            div()
                .flex_none()
                .w(px(TILE))
                .h(px(30.))
                .child(n.to_string())
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(
                RemovableChip::new("chip", "Dawn")
                    .at_rest()
                    .on_remove(|_, _, _| {}),
            )
            .child(Button::secondary("button", "Add").on_click(|_, _, _| {}))
            .child(
                div()
                    .w(px(WIDTH))
                    .child(ScrollStrip::new("strip", &handle).children(tiles)),
            )
            .child(Segmented::new("size", "Size", [("s", "S"), ("l", "L")], 0))
            .child(stack)
            .into_any_element()
    });
    let back = Rc::new(Cell::new(0));
    cx.update(|_, cx| toast(taken_out(&back), cx));
    advance(cx, PANEL * 2);
    assert_eq!(bounds("chip-body", cx).size.height, px(30.));
    assert!(!there("chip-open", cx) && !there("size-less", cx));
    let name = bounds("chip-label", cx);
    assert_eq!(name.left() - bounds("chip-body", cx).left(), px(10.));
    let selected = cx.update(|window, _| window.find("chip").selected());
    assert_eq!(selected, None, "it says nothing of being under way");
    assert!(!there("strip-before", cx) && !there("strip-after", cx));
    assert_eq!(bounds("strip-scroll", cx).size.width, px(WIDTH));
    let (small, large) = (bounds("size-s", cx), bounds("size-l", cx));
    assert_eq!(small.right(), large.left(), "nothing between two choices");
    // The one stop of the page is the segmented control's.
    press("tab", &page, cx);
    assert!(focused("size", cx));
    press("tab", &page, cx);
    assert!(focused("size", cx), "no other");
    advance(cx, NOTICE_STAYS + Duration::from_secs(1));
    assert!(!there("toast-1", cx), "a notice leaves after its time");
}
