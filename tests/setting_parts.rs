//! The parts of a page of settings (#249): a switch and what it unfolds, a text edited elsewhere, the
//! line that was looked for and is lit, the list of subjects, how much is used, and nothing in it
//! yet. Each by the pointer and by the keyboard, animated, and jumping with reduced motion.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::lit::LIT;
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::seen::{colour, seen};
use gpui_design_system::{
    Button, EmptyLine, Excerpt, Icon, ListKeys, Lit, SearchField, SettingRow, Subject, Subjects,
    Switch, Usage, follow_theme, palette, presence,
};
use gpui_kit::base::Root;
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled, TestAppContext, VisualTestContext,
    Window, div, point, px, size,
};

/// A long name of invented words, longer than any column of these tests.
const LONG: &str = "Everything that was photographed on the way to the lake, on the way back, and \
                    on the two days it rained and nobody went anywhere";

type Draw<T> = fn(&T, Kept<T>, &mut Window, &mut App) -> AnyElement;
type Kept<T> = Rc<RefCell<T>>;

/// What a test draws from what it keeps, in a column 360 px wide, under gpui-kit's root.
struct Page<T> {
    kept: Kept<T>,
    draw: Draw<T>,
}

impl<T: 'static> Render for Page<T> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drawn = (self.draw)(&self.kept.borrow(), self.kept.clone(), window, cx);
        div()
            .size_full()
            .p(px(30.))
            .child(div().w(px(360.)).child(drawn))
    }
}

fn page<T: 'static>(
    cx: &mut TestAppContext,
    make: impl FnOnce(&mut Window, &mut App) -> T,
    draw: Draw<T>,
) -> (Kept<T>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let kept = Rc::new(RefCell::new(make(window, cx)));
        built = Some(kept.clone());
        let page = cx.new(|_| Page { kept, draw });
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(700.), px(800.)));
    frame(cx);
    (built.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
}

/// Changes what the page keeps, and draws it.
fn set<T>(kept: &Kept<T>, change: impl FnOnce(&mut T), cx: &mut VisualTestContext) {
    change(&mut kept.borrow_mut());
    frame(cx);
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let id = SharedString::from(id.to_owned());
    cx.update(|window, cx| window.click(id, cx));
    frame(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    frame(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = SharedString::from(id.to_owned());
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn height(id: &str, cx: &mut VisualTestContext) -> Pixels {
    bounds(id, cx).expect(id).size.height
}

fn top(id: &str, cx: &mut VisualTestContext) -> Pixels {
    bounds(id, cx).expect(id).top()
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    bounds(id, cx).is_some()
}

fn label(id: &str, cx: &mut VisualTestContext) -> String {
    let id = SharedString::from(id.to_owned());
    cx.update(|window, _| window.find(id).label().unwrap_or_default().to_owned())
}

// ── A switch and what it unfolds ───────────────────────────────────────────────────────────────

fn quiet(on: &bool, kept: Kept<bool>, _: &mut Window, _: &mut App) -> AnyElement {
    let on = *on;
    let switch = Switch::new("quiet-on", on, "Quiet at night")
        .unlabelled()
        .tab_stop()
        .on_click(move |_, window, _| {
            *kept.borrow_mut() = !on;
            window.refresh();
        });
    div()
        .child(
            SettingRow::new("quiet", "Quiet at night")
                .control(switch)
                .unfolds(
                    on,
                    [SettingRow::new("from", LONG), SettingRow::new("to", "To")],
                ),
        )
        .child(SettingRow::new("after", "After"))
        .into_any_element()
}

#[gpui_kit::test]
fn a_switch_unfolds_the_lines_that_mean_something_while_it_is_on(cx: &mut TestAppContext) {
    let (on, cx) = page(cx, |_, _| false, quiet);
    assert!(!there("from", cx));
    let folded = top("after", cx);
    click("quiet-on", cx);
    assert!(*on.borrow());
    advance(cx, PANEL / 3);
    let part = top("after", cx);
    advance(cx, PANEL * 2);
    let open = top("after", cx);
    assert!(folded < part && part < open, "{folded:?} {part:?} {open:?}");
    assert!(top("to", cx) >= bounds("from", cx).unwrap().bottom());
    assert!(height("from-name", cx) > px(39.), "a long name wraps");
    assert_eq!(pending_frames(cx), 0);
    click("quiet-on", cx);
    advance(cx, PANEL * 2);
    assert_eq!(top("after", cx), folded);
    assert!(!there("from", cx));
}

#[gpui_kit::test]
fn a_switch_that_is_a_stop_is_turned_by_the_keyboard(cx: &mut TestAppContext) {
    let (on, cx) = page(cx, |_, _| false, quiet);
    press("tab", cx);
    advance(cx, HOVER * 2);
    assert_eq!(seen("quiet-on-focus-ring"), Some(1.));
    press("space", cx);
    assert!(*on.borrow());
    press("enter", cx);
    assert!(!*on.borrow());
}

#[gpui_kit::test]
fn with_reduced_motion_what_a_switch_unfolds_is_there_at_once(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |_, _| false, quiet);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let folded = top("after", cx);
    click("quiet-on", cx);
    frame(cx);
    assert!(top("after", cx) > folded + px(80.));
    assert_eq!(pending_frames(cx), 0);
}

// ── A text edited elsewhere ────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_text_edited_elsewhere_shows_four_lines_at_most(cx: &mut TestAppContext) {
    let (text, cx) = page(
        cx,
        |_, _| String::new(),
        |text, _, _, _| {
            Excerpt::new("rules", "The rules", text.clone())
                .none("No rule yet.")
                .action(Button::secondary("edit", "Edit"))
                .into_any_element()
        },
    );
    assert_eq!(label("rules-text", cx), "No rule yet.");
    let one = height("rules-text", cx);
    set(&text, |text| *text = "One\nTwo".into(), cx);
    advance(cx, PANEL * 2);
    assert_eq!(height("rules-text", cx), one * 2.);
    let two = height("rules", cx);
    set(&text, |text| *text = LONG.repeat(9), cx);
    advance(cx, PANEL / 3);
    let part = height("rules", cx);
    advance(cx, PANEL * 2);
    assert!(two < part && part < height("rules", cx), "it eases");
    assert_eq!(height("rules-text", cx), one * 4.);
    assert_eq!(label("rules-text", cx), LONG.repeat(9), "all of it is said");
    let (words, edit) = (bounds("rules-text", cx), bounds("edit", cx));
    assert!(words.unwrap().right() <= edit.unwrap().left());
    assert_eq!(pending_frames(cx), 0);
}

// ── Finding, then lighting ─────────────────────────────────────────────────────────────────────

struct Long {
    scroll: ScrollHandle,
    asked: Option<(usize, usize)>,
}

fn long(page: &Long, _: Kept<Long>, _: &mut Window, _: &mut App) -> AnyElement {
    let rows = (0..30).map(|n| {
        let request = page
            .asked
            .filter(|(row, _)| *row == n)
            .map(|(_, asked)| asked);
        let row = SettingRow::new(format!("row-{n}"), format!("Line {n}"))
            .control(Button::quiet(format!("set-{n}"), "Set").dashed());
        Lit::new(format!("lit-{n}"), format!("Line {n}"), request, row).scrolled_by(&page.scroll)
    });
    div()
        .id("column")
        .h(px(300.))
        .overflow_y_scroll()
        .track_scroll(&page.scroll)
        .children(rows)
        .into_any_element()
}

fn new_long(_: &mut Window, _: &mut App) -> Long {
    Long {
        scroll: ScrollHandle::new(),
        asked: None,
    }
}

#[gpui_kit::test]
fn the_line_found_comes_into_sight_and_is_lit_for_a_moment(cx: &mut TestAppContext) {
    let (page, cx) = page(cx, new_long, long);
    let before = top("row-20", cx);
    set(&page, |page| page.asked = Some((20, 1)), cx);
    advance(cx, PANEL / 3);
    let part = top("row-20", cx);
    let light = seen("lit-20-light").unwrap();
    assert!(0. < light && light < 1., "it fades in: {light}");
    advance(cx, PANEL * 2);
    let after = top("row-20", cx);
    assert!(after < part && part < before, "it glides: {part:?}");
    let row = bounds("row-20", cx).unwrap();
    assert!((row.center().y - px(180.)).abs() < px(2.), "in the middle");
    assert_eq!(seen("lit-20-light"), Some(1.));
    assert_eq!(seen("lit-3-light"), Some(0.));
    assert_eq!(pending_frames(cx), 0, "lit, nothing moves");
    advance(cx, LIT);
    assert_eq!(seen("lit-20-light"), Some(0.));
    assert_eq!(pending_frames(cx), 0);

    // The same request again lights nothing, another one does. In sight, nothing scrolls.
    frame(cx);
    assert_eq!(seen("lit-20-light"), Some(0.));
    set(&page, |page| page.asked = Some((21, 2)), cx);
    advance(cx, PANEL * 2);
    assert_eq!(seen("lit-21-light"), Some(1.));
    assert_eq!(top("row-20", cx), after);
}

#[gpui_kit::test]
fn the_keyboard_goes_to_the_line_found(cx: &mut TestAppContext) {
    let (page, cx) = page(cx, new_long, long);
    set(&page, |page| page.asked = Some((20, 1)), cx);
    advance(cx, PANEL * 2);
    press("tab", cx);
    advance(cx, HOVER * 2);
    assert_eq!(seen("set-20-focus-ring"), Some(1.), "Tab goes on from it");
}

#[gpui_kit::test]
fn with_reduced_motion_the_line_found_is_there_at_once(cx: &mut TestAppContext) {
    let (page, cx) = page(cx, new_long, long);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    set(&page, |page| page.asked = Some((20, 1)), cx);
    frame(cx);
    frame(cx);
    let row = bounds("row-20", cx).unwrap();
    assert!((row.center().y - px(180.)).abs() < px(2.));
    assert_eq!(seen("lit-20-light"), Some(1.));
}

// ── The list of subjects ───────────────────────────────────────────────────────────────────────

struct Pages {
    scroll: ScrollHandle,
    chosen: SharedString,
    off: bool,
}

fn subjects(page: &Pages, kept: Kept<Pages>, _: &mut Window, _: &mut App) -> AnyElement {
    let off = page.off.then(|| "Off".into());
    Subjects::new("pages", "Pages", &page.scroll, px(500.))
        .subject(Subject::new("look", "Look").leading(Icon::Settings))
        .group("The house")
        .subject(Subject::new("rooms", "Rooms").leading(Icon::Folder))
        .subject(Subject::new("heating", "Heating").inside().off(off))
        .subject(Subject::new("long", LONG))
        .chosen(Some(page.chosen.clone()))
        .on_choose(move |key, window, _| {
            kept.borrow_mut().chosen = key.clone();
            window.refresh();
        })
        .into_any_element()
}

fn pages(_: &mut Window, _: &mut App) -> Pages {
    Pages {
        scroll: ScrollHandle::new(),
        chosen: "look".into(),
        off: false,
    }
}

#[gpui_kit::test]
fn the_list_of_subjects_has_groups_and_a_subject_inside_another(cx: &mut TestAppContext) {
    let (page, cx) = page(cx, pages, subjects);
    assert_eq!(label("pages-group-0", cx), "The house");
    let (look, group) = (
        bounds("pages-subject-look", cx),
        height("pages-group-0", cx),
    );
    assert!(
        group > px(30.),
        "apart from what is above: {group:?}, {look:?}"
    );
    let (rooms, heating) = (
        bounds("pages-subject-rooms", cx).unwrap(),
        bounds("pages-subject-heating", cx).unwrap(),
    );
    assert!(heating.left() > rooms.left() && heating.right() <= rooms.right());
    assert!(
        height("pages-subject-long", cx) > height("pages-subject-look", cx) * 1.5,
        "wraps"
    );
    click("pages-subject-heating", cx);
    assert_eq!(page.borrow().chosen, "heating");
    advance(cx, PANEL * 2);

    set(&page, |page| page.off = true, cx);
    advance(cx, PANEL / 3);
    let part = seen("pages-subject-heating-word").unwrap();
    assert!(0. < part && part < 1., "the word fades in: {part}");
    advance(cx, PANEL * 2);
    assert!(there("pages-subject-heating-word", cx));
    set(&page, |page| page.off = false, cx);
    advance(cx, PANEL * 2);
    assert!(!there("pages-subject-heating-word", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_list_of_subjects_by_the_keyboard(cx: &mut TestAppContext) {
    let (page, cx) = page(cx, pages, subjects);
    press("tab", cx);
    press("down", cx);
    assert_eq!(page.borrow().chosen, "rooms", "over the name of the group");
    press("end", cx);
    assert_eq!(page.borrow().chosen, "long");
    press("up", cx);
    assert_eq!(page.borrow().chosen, "heating");
    press("home", cx);
    assert_eq!(page.borrow().chosen, "look");
}

struct Search {
    input: Entity<InputState>,
    keys: ListKeys,
    scroll: ScrollHandle,
    at: SharedString,
    opened: Vec<SharedString>,
}

#[gpui_kit::test]
fn what_a_search_found_is_gone_through_from_the_field(cx: &mut TestAppContext) {
    let (page, cx) = page(
        cx,
        |window, cx| Search {
            input: cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                follow_theme(&mut input, cx);
                input
            }),
            keys: ListKeys::new(),
            scroll: ScrollHandle::new(),
            at: "a".into(),
            opened: Vec::new(),
        },
        |page, kept, _, _| {
            let opens = kept.clone();
            div()
                .child(SearchField::new("find", &page.input, "Find").moves(&page.keys))
                .child(
                    Subjects::new("found", "Found", &page.scroll, px(400.))
                        .subject(Subject::new("a", "Heating").line("The house"))
                        .subject(Subject::new("b", "Rooms").line("The house"))
                        .moved_by(&page.keys)
                        .chosen(Some(page.at.clone()))
                        .on_choose(move |key, window, _| {
                            kept.borrow_mut().at = key.clone();
                            window.refresh();
                        })
                        .on_open(move |key, _, _| opens.borrow_mut().opened.push(key.clone())),
                )
                .into_any_element()
        },
    );
    let input = page.borrow().input.clone();
    cx.update(|window, cx| {
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
    });
    frame(cx);
    press("down", cx);
    assert_eq!(page.borrow().at, "b");
    assert!(page.borrow().opened.is_empty(), "an arrow opens nothing");
    press("enter", cx);
    assert_eq!(page.borrow().opened, ["b"], "Enter in the field does");
    press("tab", cx);
    press("up", cx);
    press("enter", cx);
    assert_eq!(page.borrow().opened, ["b", "a"], "and on the list");
    click("found-subject-a", cx);
    assert_eq!(page.borrow().opened, ["b", "a", "a"]);
}

// ── How much is used ───────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn how_much_is_used_goes_up_and_comes_back_and_changes_colour_near_its_end(
    cx: &mut TestAppContext,
) {
    let (share, cx) = page(
        cx,
        |_, _| 0.5_f32,
        |share, _, _, _| {
            Usage::new("disk", format!("{:.0} % used", share * 100.), *share)
                .back("Emptied on Monday")
                .into_any_element()
        },
    );
    let wait = cx.update(|_, cx| palette(cx).wait);
    let filled = |cx: &mut VisualTestContext| bounds("disk-bar-fill", cx).unwrap().size.width;
    assert_eq!(label("disk", cx), "50 % used");
    assert_eq!(filled(cx), px(180.));
    let quiet = colour("disk-bar-ink").unwrap();
    assert_ne!(quiet, wait);
    set(&share, |share| *share = 0.9, cx);
    advance(cx, PANEL / 3);
    let part = filled(cx);
    assert!(px(180.) < part && part < px(324.), "it eases: {part:?}");
    advance(cx, PANEL * 2);
    assert_eq!(filled(cx), px(324.));
    assert_eq!(colour("disk-bar-ink"), Some(wait));
    set(&share, |share| *share = 0.1, cx);
    advance(cx, PANEL * 2);
    assert_eq!(filled(cx), px(36.), "it comes back down");
    assert_eq!(colour("disk-bar-ink"), Some(quiet));
    assert_eq!(pending_frames(cx), 0);
}

// ── Nothing in it yet ──────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn nothing_in_it_yet_says_what_goes_there_inside_a_card(cx: &mut TestAppContext) {
    let (framed, cx) = page(
        cx,
        |_, _| true,
        |framed, _, _, _| {
            let line =
                EmptyLine::new("none", Icon::Folder, LONG).action(Button::secondary("add", "Add"));
            match framed {
                true => line.into_any_element(),
                false => line.in_card().into_any_element(),
            }
        },
    );
    let with = height("none", cx);
    set(&framed, |framed| *framed = false, cx);
    assert!(
        height("none", cx) < with,
        "the card has the frame and the room"
    );
    let (line, add) = (bounds("none", cx).unwrap(), bounds("add", cx).unwrap());
    assert!(line.size.height > px(50.), "a long sentence wraps");
    assert!(add.right() <= line.right());
}

// ── What the first reading of these parts found ────────────────────────────────────────────────

/// A column whose last line is in a group that unfolds.
struct Folded {
    scroll: ScrollHandle,
    above: usize,
    open: bool,
    asked: Option<usize>,
}

fn folded(page: &Folded, _: Kept<Folded>, _: &mut Window, _: &mut App) -> AnyElement {
    let line = |n: usize| SettingRow::new(format!("line-{n}"), format!("Line {n}"));
    let found = Lit::new(
        "lit",
        "Found",
        page.asked,
        SettingRow::new("found", "Found"),
    );
    let group = div()
        .children((100..106).map(line))
        .child(found.scrolled_by(&page.scroll));
    div()
        .id("column")
        .h(px(300.))
        .overflow_y_scroll()
        .track_scroll(&page.scroll)
        .children((0..page.above).map(line))
        .child(presence("group", page.open, group))
        .into_any_element()
}

fn unfolds_and_finds(above: usize, reduced: bool, cx: &mut TestAppContext) {
    let (page, cx) = page(
        cx,
        move |_, _| Folded {
            scroll: ScrollHandle::new(),
            above,
            open: false,
            asked: None,
        },
        folded,
    );
    cx.update(|_, cx| cx.set_reduce_motion(reduced));
    let scroll = page.borrow().scroll.clone();
    let end = scroll.max_offset().y;
    scroll.set_offset(point(px(0.), -end));
    frame(cx);
    set(&page, |page| (page.open, page.asked) = (true, Some(1)), cx);
    advance(cx, PANEL * 4);
    let row = bounds("found", cx).unwrap();
    assert!(
        row.top() >= px(30.) && row.bottom() <= px(331.),
        "in sight: {row:?}"
    );
    assert_eq!(seen("lit-light"), Some(1.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_line_under_a_group_that_unfolds_is_found_where_nothing_scrolled(cx: &mut TestAppContext) {
    unfolds_and_finds(2, false, cx);
}

#[gpui_kit::test]
fn a_line_under_a_group_that_unfolds_is_found_at_the_end_of_a_column(cx: &mut TestAppContext) {
    unfolds_and_finds(12, false, cx);
}

#[gpui_kit::test]
fn with_reduced_motion_a_line_under_a_group_that_unfolds_is_found(cx: &mut TestAppContext) {
    unfolds_and_finds(2, true, cx);
}

#[gpui_kit::test]
fn a_second_request_as_it_glides_goes_to_the_second_line_alone(cx: &mut TestAppContext) {
    for (first, second) in [(12, 25), (25, 12)] {
        let (page, cx) = page(cx, new_long, long);
        set(&page, |page| page.asked = Some((first, 1)), cx);
        advance(cx, PANEL / 2);
        set(&page, |page| page.asked = Some((second, 2)), cx);
        advance(cx, PANEL * 2);
        let row = bounds(&format!("row-{second}"), cx).unwrap();
        assert!((row.center().y - px(180.)).abs() < px(3.), "{row:?}");
        assert_eq!(seen(format!("lit-{second}-light")), Some(1.));
        assert_eq!(seen(format!("lit-{first}-light")), Some(0.));
        advance(cx, LIT);
        assert_eq!(seen(format!("lit-{second}-light")), Some(0.));
    }
}

#[gpui_kit::test]
fn a_press_on_a_blank_part_of_a_line_leaves_the_caret_where_it_is(cx: &mut TestAppContext) {
    let (input, cx) = page(
        cx,
        |window, cx| {
            cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                follow_theme(&mut input, cx);
                input
            })
        },
        |input, _, _, _| {
            div()
                .child(SearchField::new("find", input, "Find"))
                .child(Lit::new(
                    "lit",
                    "A line",
                    None,
                    SettingRow::new("row", "A line"),
                ))
                .into_any_element()
        },
    );
    let focus = cx.update(|_, cx| input.borrow().focus_handle(cx));
    cx.update(|window, cx| window.focus(&focus, cx));
    frame(cx);
    click("row", cx);
    assert!(cx.update(|window, _| focus.is_focused(window)));
}

#[gpui_kit::test]
fn how_much_is_used_of_a_limit_of_nothing_is_not_known(cx: &mut TestAppContext) {
    let (share, cx) = page(
        cx,
        |_, _| f32::INFINITY,
        |share, _, _, _| Usage::new("disk", "No limit", *share).into_any_element(),
    );
    let wait = cx.update(|_, cx| palette(cx).wait);
    let value = |cx: &mut VisualTestContext| {
        assert_ne!(colour("disk-bar-ink"), Some(wait));
        let filled = bounds("disk-bar-fill", cx).map_or(px(0.), |fill| fill.size.width);
        assert_eq!(filled, px(0.));
        cx.update(|window, _| window.find("disk").numeric_value())
    };
    assert_eq!(value(cx), None);
    set(&share, |share| *share = f32::NAN, cx);
    advance(cx, PANEL * 2);
    assert_eq!(value(cx), None);
}
