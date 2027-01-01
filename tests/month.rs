//! `Month`: a day chosen in a small month, by the pointer or by the keyboard alone, its words the
//! application's, and what moves as it is.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{Day, Month, MonthWords, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

fn day(year: i32, month: u8, day: u8) -> Day {
    Day::new(year, month, day).unwrap()
}

/// Words of no language, to see that they are the application's.
fn words() -> MonthWords {
    MonthWords::new(
        |year, month| format!("m{month} of {year}").into(),
        |day| format!("day {} of m{} of {}", day.day(), day.month(), day.year()).into(),
        ["w0", "w1", "w2", "w3", "w4", "w5", "w6"].map(Into::into),
        "before",
        "after",
    )
}

struct Host {
    chosen: Rc<Cell<Option<Day>>>,
    starts_on: u8,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (chosen, this) = (self.chosen.clone(), cx.entity().downgrade());
        div().w(px(360.)).child(
            Month::new("month", "Which day", words(), self.chosen.get())
                .starts_on(self.starts_on)
                .today(day(2027, 1, 6))
                .earliest(day(2027, 1, 6))
                .latest(day(2028, 1, 6))
                .on_choose(move |day, _, cx| {
                    chosen.set(Some(day));
                    this.update(cx, |_, cx| cx.notify()).ok();
                }),
        )
    }
}

fn host(
    cx: &mut TestAppContext,
    at: Option<Day>,
    starts_on: u8,
) -> (Rc<Cell<Option<Day>>>, &mut VisualTestContext) {
    init(cx);
    let chosen = Rc::new(Cell::new(at));
    let held = chosen.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Host {
        chosen: held,
        starts_on,
    });
    cx.simulate_resize(size(px(600.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    (chosen, cx)
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    advance(cx, PANEL * 2);
}

fn on_the_days(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.render_frame(cx);
    });
    // After the two buttons of the header, those that can be pressed.
    for _ in 0..3 {
        if cx.update(|window, _| window.find("month-days").focused()) == Some(true) {
            return;
        }
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.render_frame(cx);
        });
    }
    panic!("the days take the keys");
}

fn name(cx: &mut VisualTestContext) -> Option<SharedString> {
    cx.update(|window, _| {
        window
            .find("month-name")
            .label()
            .map(|name| name.to_owned().into())
    })
}

fn shown(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

#[gpui_kit::test]
fn a_day_clicked_is_chosen_and_the_chosen_one_chooses_nothing(cx: &mut TestAppContext) {
    let (chosen, cx) = host(cx, Some(day(2027, 1, 11)), 0);
    assert_eq!(name(cx).as_deref(), Some("m1 of 2027"));
    cx.update(|window, _| {
        let at = window.find("month-2027-01-11");
        assert_eq!(at.label(), Some("day 11 of m1 of 2027"));
        assert_eq!(at.selected(), Some(true));
    });
    cx.update(|window, cx| window.click("month-2027-01-20", cx));
    assert_eq!(chosen.get(), Some(day(2027, 1, 20)));
    advance(cx, PANEL * 2);
    cx.update(|window, _| {
        assert_eq!(window.find("month-2027-01-20").selected(), Some(true));
        assert_eq!(window.find("month-2027-01-11").selected(), Some(false));
    });
}

#[gpui_kit::test]
fn a_day_before_the_earliest_is_not_taken_and_no_month_past_a_limit_is_shown(
    cx: &mut TestAppContext,
) {
    let (chosen, cx) = host(cx, Some(day(2027, 1, 11)), 0);
    cx.update(|window, cx| window.click("month-2027-01-05", cx));
    cx.update(|window, cx| window.click("month-before", cx));
    advance(cx, PANEL * 2);
    assert_eq!(chosen.get(), Some(day(2027, 1, 11)));
    assert_eq!(name(cx).as_deref(), Some("m1 of 2027"));
    for _ in 0..14 {
        cx.update(|window, cx| window.click("month-after", cx));
        advance(cx, PANEL * 2);
    }
    assert_eq!(name(cx).as_deref(), Some("m1 of 2028"), "a year ahead");
}

#[gpui_kit::test]
fn the_keyboard_alone_chooses_a_day_over_the_ends_of_the_months(cx: &mut TestAppContext) {
    let (chosen, cx) = host(cx, Some(day(2027, 1, 30)), 0);
    on_the_days(cx);
    for (keys, to) in [
        ("right", day(2027, 1, 31)),
        // The last day of a shorter month.
        ("pagedown", day(2027, 2, 28)),
        ("right", day(2027, 3, 1)),
        ("up", day(2027, 2, 22)),
        ("end", day(2027, 2, 28)),
        ("home", day(2027, 2, 22)),
        ("down", day(2027, 3, 1)),
        ("pageup", day(2027, 2, 1)),
        // Never past what can be chosen.
        ("shift-pagedown", day(2028, 1, 6)),
        ("right", day(2028, 1, 6)),
        ("shift-pageup", day(2027, 1, 6)),
        ("left", day(2027, 1, 6)),
    ] {
        press(keys, cx);
        assert_eq!(chosen.get(), Some(to), "{keys}");
    }
    assert_eq!(name(cx).as_deref(), Some("m1 of 2027"));
}

#[gpui_kit::test]
fn the_keys_start_from_the_month_turned_to(cx: &mut TestAppContext) {
    let (chosen, cx) = host(cx, Some(day(2027, 1, 31)), 0);
    cx.update(|window, cx| window.click("month-after", cx));
    advance(cx, PANEL * 2);
    assert_eq!(chosen.get(), Some(day(2027, 1, 31)), "turning chooses none");
    on_the_days(cx);
    press("left", cx);
    assert_eq!(chosen.get(), Some(day(2027, 2, 27)));
}

#[gpui_kit::test]
fn with_no_day_chosen_the_first_key_takes_today(cx: &mut TestAppContext) {
    let (chosen, cx) = host(cx, None, 0);
    on_the_days(cx);
    press("down", cx);
    assert_eq!(chosen.get(), Some(day(2027, 1, 6)));
    press("down", cx);
    assert_eq!(chosen.get(), Some(day(2027, 1, 13)));
}

#[gpui_kit::test]
fn a_week_starts_on_the_day_asked(cx: &mut TestAppContext) {
    // 3 January 2027 is a Sunday: the first of its row once a week starts on one.
    for (starts_on, first) in [(0, "month-2027-01-04"), (6, "month-2027-01-03")] {
        let (_, cx) = host(cx, None, starts_on);
        cx.update(|window, _| {
            let left = |id: &'static str| window.find(id).bounds().left();
            assert!(
                (left(first) - left("month-days")).abs() < px(4.),
                "{first} is the first of its week"
            );
        });
    }
}

#[gpui_kit::test]
fn the_fill_and_the_month_move_and_nothing_is_drawn_once_they_arrived(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, Some(day(2027, 1, 11)), 0);
    cx.update(|window, cx| window.click("month-2027-01-20", cx));
    advance(cx, PANEL / 3);
    let on = seen::seen("month-2027-01-20").unwrap();
    assert!(on > 0. && on < 1., "the fill is on its way: {on}");
    advance(cx, PANEL * 2);
    assert_eq!(seen::seen("month-2027-01-20"), Some(1.));

    cx.update(|window, cx| window.click("month-after", cx));
    advance(cx, PANEL / 3);
    let slid = seen::seen("month-page").unwrap();
    assert!(slid > 0. && slid < 1., "the month slides in: {slid}");
    advance(cx, PANEL * 2 + HOVER);
    assert!(shown("month-2027-02-28", cx) && !shown("month-2027-02-29", cx));
    assert_eq!(pending_frames(cx), 0);
}
