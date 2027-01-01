//! `Month`: a small month, to choose a day. A header names the month between the two buttons that
//! turn it, over its days, a week a row. The chosen day is filled with the ink, which fades from
//! the day left to the day taken over [`PANEL`](crate::motion::PANEL); a day under the pointer
//! fades in over [`HOVER`]; the month turned to slides in from the side it comes from, and the
//! height follows its weeks. Put it in a [`Field`](crate::Field), which draws the label above it.
//!
//! The words are the application's ([`MonthWords`]): the names of the months, of the days of the
//! week and of a day in full, and which day a week starts on ([`Month::starts_on`]). What day it is
//! is the application's too ([`Month::today`]): the kit reads no clock.
//!
//! Its days are one stop of the Tab key: the left and right arrows choose the day before or after,
//! up and down the same day a week away, Page Up and Page Down a month away (its last day when it is
//! shorter), a year with Shift, Home and End the ends of the week. They start from the chosen day, or
//! from the same day of the month turned to. Nothing goes past [`Month::earliest`] nor
//! [`Month::latest`]. A screen reader is told the day in full as it changes.
//!
//! Ids, from the month's `id`: `<id>-before` and `<id>-after`, `<id>-name`, `<id>-days` (what takes
//! the keys), and a day `<id>-2027-01-31`.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::color::mix;
use crate::icons::Icon;
use crate::ids::part;
use crate::interact::{fade, focus_ring, selectable};
use crate::look::{Shaped as _, Surface};
use crate::motion::HOVER;
use crate::pager::sliding;
use crate::reveal::{changing, growing};
use crate::theme::palette;
use crate::tokens::{Round, hover_over};
use crate::typography::{FontRole, Type as _};

/// How high a day is, and the gap between two.
const DAY: f32 = 36.;
const GAP: f32 = 2.;
/// The size of a day's number, and of the names of the days of the week.
const TEXT: f32 = 13.5;
const NAMES: f32 = 11.5;
/// How much of its ink a day that cannot be taken loses.
const OUT: f32 = 0.65;
/// How far the ring of the keyboard stands out of a day.
const EDGE: f32 = 2.;

/// A day of the calendar. Two are compared as they follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    year: i32,
    month: u8,
    day: u8,
}

/// How many days the `month` (1 to 12) of `year` has.
fn length(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

impl Day {
    /// The `day` of the `month` (1 to 12) of `year`; none for one no calendar has.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let real = (1..=12).contains(&month) && (1..=length(year, month)).contains(&day);
        real.then_some(Self { year, month, day })
    }

    pub fn year(self) -> i32 {
        self.year
    }

    /// 1 for January, 12 for December.
    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// The day of the week, 0 for a Monday, 6 for a Sunday.
    pub fn weekday(self) -> u8 {
        // Days since a Monday, by the count of Howard Hinnant (`days_from_civil`).
        let (month, day) = (i64::from(self.month), i64::from(self.day));
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let of_era = year.rem_euclid(400);
        let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year;
        // 1 March of the year 0 was a Wednesday.
        (days + 2).rem_euclid(7) as u8
    }

    fn months(self, by: i32) -> Self {
        let months = self.year * 12 + i32::from(self.month) - 1 + by;
        let (year, month) = (months.div_euclid(12), months.rem_euclid(12) as u8 + 1);
        Self {
            year,
            month,
            day: self.day.min(length(year, month)),
        }
    }

    fn days(self, by: i32) -> Self {
        let (mut at, mut day) = (self, i32::from(self.day) + by);
        loop {
            let here = i32::from(length(at.year, at.month));
            if day < 1 {
                at = Self { day: 1, ..at }.months(-1);
                day += i32::from(length(at.year, at.month));
            } else if day > here {
                at = Self { day: 1, ..at }.months(1);
                day -= here;
            } else {
                return Self {
                    day: day as u8,
                    ..at
                };
            }
        }
    }

    /// Which month it is in, counted from the year 0.
    fn page(self) -> i32 {
        self.year * 12 + i32::from(self.month) - 1
    }
}

type MonthNamed = Rc<dyn Fn(i32, u8) -> SharedString>;
type DayNamed = Rc<dyn Fn(Day) -> SharedString>;

/// What a [`Month`] says, in the application's language.
#[derive(Clone)]
pub struct MonthWords {
    month: MonthNamed,
    day: DayNamed,
    week: [SharedString; 7],
    before: SharedString,
    after: SharedString,
}

impl MonthWords {
    /// `month` names a month over its days, by its year and its number (1 to 12), `day` a day in
    /// full for a screen reader; `week` the days of the week in two or three letters, a Monday
    /// first whatever day a week starts on; `before` and `after` the buttons that turn the month.
    pub fn new(
        month: impl Fn(i32, u8) -> SharedString + 'static,
        day: impl Fn(Day) -> SharedString + 'static,
        week: [SharedString; 7],
        before: impl Into<SharedString>,
        after: impl Into<SharedString>,
    ) -> Self {
        Self {
            month: Rc::new(month),
            day: Rc::new(day),
            week,
            before: before.into(),
            after: after.into(),
        }
    }
}

type OnChoose = Rc<dyn Fn(Day, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Month {
    id: ElementId,
    label: SharedString,
    words: MonthWords,
    chosen: Option<Day>,
    starts_on: u8,
    today: Option<Day>,
    earliest: Option<Day>,
    latest: Option<Day>,
    on_choose: Option<OnChoose>,
}

impl Month {
    /// `label` says what the day is for (its accessible name); `chosen` is none until one is.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        words: MonthWords,
        chosen: impl Into<Option<Day>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            words,
            chosen: chosen.into(),
            starts_on: 0,
            today: None,
            earliest: None,
            latest: None,
            on_choose: None,
        }
    }

    /// The day a week starts on, 0 for a Monday (when nothing is said), 6 for a Sunday.
    pub fn starts_on(mut self, weekday: u8) -> Self {
        self.starts_on = weekday % 7;
        self
    }

    /// The day it is, in a stronger weight, and the month first shown while no day is chosen.
    pub fn today(mut self, today: Day) -> Self {
        self.today = Some(today);
        self
    }

    /// The first day that can be chosen: those before are faint, and no month before its own is
    /// shown.
    pub fn earliest(mut self, day: Day) -> Self {
        self.earliest = Some(day);
        self
    }

    /// The last day that can be chosen, as [`earliest`](Self::earliest) is the first.
    pub fn latest(mut self, day: Day) -> Self {
        self.latest = Some(day);
        self
    }

    /// Called with the day clicked or reached by a key, when it is not the chosen one.
    pub fn on_choose(mut self, f: impl Fn(Day, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// `day`, or the nearest that can be chosen.
    fn within(&self, day: Day) -> Day {
        let day = self.earliest.map_or(day, |first| day.max(first));
        self.latest.map_or(day, |last| day.min(last))
    }
}

/// The month shown, and the chosen day it last followed: a day chosen elsewhere brings its month.
struct Shown {
    page: i32,
    followed: Option<Day>,
}

impl RenderOnce for Month {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let start = self.chosen.or(self.today).or(self.earliest);
        let start = self.within(start.unwrap_or(Day {
            year: 2000,
            month: 1,
            day: 1,
        }));
        let followed = self.chosen;
        let shown = window.use_keyed_state(part(&self.id, "shown"), cx, move |_, _| Shown {
            page: start.page(),
            followed,
        });
        let page = shown.update(cx, |shown, _| {
            if shown.followed != followed {
                shown.followed = followed;
                shown.page = start.page();
            }
            shown.page
        });
        let first = Day {
            day: 1,
            ..start.months(page - start.page())
        };
        // Where the keys start from: the chosen day, or the same one of the month turned to.
        let at = self.within(start.months(page - start.page()));

        let turn = |what: &str, glyph: Icon, words: &SharedString, by: i32, off: bool| {
            let shown = shown.clone();
            Button::icon(part(&self.id, what), glyph, words.clone())
                .disabled(off)
                .on_click(move |_, _, cx| {
                    shown.update(cx, |shown, cx| {
                        shown.page += by;
                        cx.notify();
                    });
                })
        };
        let none_before = self.earliest.is_some_and(|day| page <= day.page());
        let none_after = self.latest.is_some_and(|day| page >= day.page());
        let name_id = part(&self.id, "name");
        let ink = p.text;
        let header = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(8.))
            .child(div().flex_1().min_w_0().child(changing(
                part(&self.id, "name-fade"),
                (self.words.month)(first.year, first.month),
                move |name| {
                    div()
                        .id(name_id)
                        .says(name.clone())
                        .text_in(FontRole::Ui, TEXT)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink)
                        .child(name)
                        .test_support()
                        .into_any_element()
                },
            )))
            .child(turn(
                "before",
                Icon::ChevronLeft,
                &self.words.before,
                -1,
                none_before,
            ))
            .child(turn(
                "after",
                Icon::ChevronRight,
                &self.words.after,
                1,
                none_after,
            ));

        let days_id = part(&self.id, "days");
        let focus = window
            .use_keyed_state(part(&self.id, "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(true);
        let (ring, ring_ink) = focus_ring(&days_id, &focus, window, cx);

        let week = (0..7u8).map(|n| {
            let name = self.words.week[usize::from((self.starts_on + n) % 7)].clone();
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_in(FontRole::Ui, NAMES)
                .text_color(p.faint)
                .child(name)
        });
        let blank = (first.weekday() + 7 - self.starts_on) % 7;
        let days: Vec<Option<Day>> = std::iter::repeat_n(None, usize::from(blank))
            .chain((1..=length(first.year, first.month)).map(|day| Some(Day { day, ..first })))
            .collect();
        let mut rows = Vec::new();
        for week in days.chunks(7) {
            let mut row = div().flex().gap(px(GAP));
            for n in 0..7 {
                let Some(day) = week.get(n).copied().flatten() else {
                    row = row.child(div().flex_1().h(px(DAY)));
                    continue;
                };
                row =
                    row.child(self.cell(day, (day == at).then_some((ring, ring_ink)), window, cx));
            }
            rows.push(row);
        }

        let mut grid = div()
            .id(days_id)
            .named(Role::RadioGroup, self.label.clone())
            // The day the keys are on, told as it changes: the focus stays on the group.
            .aria_value((self.words.day)(at))
            // Before the focus, which a test is told of from there on.
            .test_support()
            .track_focus(&focus)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(div().flex().gap(px(GAP)).px(px(EDGE)).children(week))
                    .child(growing(
                        part(&self.id, "height"),
                        sliding(
                            part(&self.id, "page"),
                            usize::try_from(page).unwrap_or_default(),
                            // Its frame clips: the ring of a day at its edge has its room.
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(GAP))
                                .p(px(EDGE))
                                .children(rows),
                        ),
                    )),
            )
            .children(crate::follow::stop(focus.is_focused(window)));
        if let Some(on_choose) = self.on_choose.clone() {
            let (chosen, starts_on) = (self.chosen, self.starts_on);
            let (earliest, latest) = (self.earliest, self.latest);
            grid = grid.on_key_down(move |event, window, cx| {
                let held = event.keystroke.modifiers;
                if held.control || held.alt || held.platform || held.function {
                    return;
                }
                let of_week = i32::from((at.weekday() + 7 - starts_on) % 7);
                let months = if held.shift { 12 } else { 1 };
                let to = match event.keystroke.key.as_str() {
                    "left" => at.days(-1),
                    "right" => at.days(1),
                    "up" => at.days(-7),
                    "down" => at.days(7),
                    "pageup" => at.months(-months),
                    "pagedown" => at.months(months),
                    "home" => at.days(-of_week),
                    "end" => at.days(6 - of_week),
                    "space" | "enter" if chosen != Some(at) => at,
                    _ => return,
                };
                cx.stop_propagation();
                // The first key of one with no day yet takes the day it starts from.
                let to = if chosen.is_none() { at } else { to };
                let to = earliest.map_or(to, |first| to.max(first));
                let to = latest.map_or(to, |last| to.min(last));
                if chosen != Some(to) {
                    on_choose(to, window, cx);
                }
            });
        }
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .gap(px(4.))
            .pt(px(8.))
            .px(px(10.))
            .pb(px(10.))
            .surface(Surface::new(Round::Card.or(px(14.))).fill(p.field))
            .child(header)
            .child(grid)
            .test_support()
    }
}

impl Month {
    fn cell(
        &self,
        day: Day,
        ring: Option<(f32, Hsla)>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let p = palette(cx);
        let id = part(
            &self.id,
            &format!("{}-{:02}-{:02}", day.year, day.month, day.day),
        );
        let chosen = self.chosen == Some(day);
        let taken = self.within(day) != day;
        let out = fade(part(&id, "out"), taken, HOVER, window, cx);
        let mut cell = div()
            .id(id.clone())
            .named(Role::RadioButton, (self.words.day)(day))
            .aria_selected(chosen)
            .toggled(chosen)
            .relative()
            .flex_1()
            .h(px(DAY))
            .flex()
            .items_center()
            .justify_center()
            .text_in(FontRole::Ui, TEXT)
            .when(self.today == Some(day), |d| d.font_weight(FontWeight::BOLD));
        let takes = self.on_choose.clone().filter(|_| !chosen && !taken);
        cell = match takes {
            Some(on_choose) => cell
                .cursor_pointer()
                .clicked(window, move |_, window, cx| on_choose(day, window, cx)),
            None => cell.idle(taken),
        };
        let note = id.clone();
        selectable(cell, chosen, move |d, hover, on| {
            crate::seen::note(&note, on);
            let lit = hover_over(&p).opacity(hover * (1. - out));
            let round = Round::Control.or(px(10.));
            let ink = mix(p.text, p.bg, on).opacity(1. - OUT * out);
            d.text_color(ink)
                .surface(Surface::new(round).fill(mix(lit, p.text, on)))
                .child(SharedString::from(day.day.to_string()))
                .when_some(ring.filter(|(ring, _)| *ring > 0.), |d, (ring, ink)| {
                    d.child(
                        div().absolute().inset(px(-EDGE)).surface(
                            Surface::new(Round::Control.or(px(10.)).grown(EDGE))
                                .ring(ink.opacity(ring)),
                        ),
                    )
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u8, day: u8) -> Day {
        Day::new(year, month, day).unwrap()
    }

    #[test]
    fn a_day_no_calendar_has_is_none() {
        for (year, month, of) in [(2027, 2, 29), (2027, 13, 1), (2027, 4, 31), (2027, 1, 0)] {
            assert_eq!(Day::new(year, month, of), None, "{year}-{month}-{of}");
        }
        assert!(Day::new(2028, 2, 29).is_some());
        assert!(Day::new(2100, 2, 29).is_none());
    }

    #[test]
    fn a_day_knows_its_day_of_the_week() {
        for (at, weekday) in [
            (day(2027, 1, 11), 0),
            (day(2027, 1, 31), 6),
            (day(2028, 2, 29), 1),
            (day(1970, 1, 1), 3),
            (day(2000, 3, 1), 2),
        ] {
            assert_eq!(at.weekday(), weekday, "{at:?}");
        }
    }

    #[test]
    fn a_step_goes_over_the_end_of_a_month_and_of_a_year() {
        assert_eq!(day(2026, 12, 31).days(1), day(2027, 1, 1));
        assert_eq!(day(2027, 3, 3).days(-7), day(2027, 2, 24));
        assert_eq!(day(2027, 1, 31).months(1), day(2027, 2, 28));
        assert_eq!(day(2027, 1, 31).months(-2), day(2026, 11, 30));
        assert_eq!(day(2028, 2, 29).months(12), day(2029, 2, 28));
    }
}
