//! `KeyList::uniform_rows`: a list of thousands of rows builds those in sight only, its keys, ring
//! and scroll being the short list's (`tests/key_list.rs`), and keeps its place as it fills.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{KeyList, ListRow, seen};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    Modifiers, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent, ScrollHandle, Styled,
    TestAppContext, TouchPhase, VisualTestContext, Window, div, point, px,
};

const MANY: usize = 20_000;
const ROW: f32 = 40.;
const VIEW: f32 = 200.;
/// The rows a view shows, one cut at each end, and the two built around on each side.
const MOST: usize = 6 + 4;

/// Messages, the newest first: message `n` keeps its number as others come above it.
struct Host {
    count: usize,
    /// The messages that left, wherever they were.
    gone: Vec<usize>,
    chosen: Option<usize>,
    told: Vec<usize>,
    /// The rows built, for each time the list was drawn.
    built: Rc<RefCell<Vec<Vec<usize>>>>,
    scroll: ScrollHandle,
    before: FocusHandle,
}

impl Host {
    /// `count` messages arrive above the others: all the application says is the new index.
    fn arrive(&mut self, count: usize) {
        self.count += count;
        self.chosen = self.chosen.map(|chosen| chosen + count);
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.built.borrow_mut().push(Vec::new());
        let (chosen, built) = (self.chosen, self.built.clone());
        let numbers: Rc<Vec<usize>> = Rc::new(
            (1..=self.count + self.gone.len())
                .rev()
                .filter(|number| !self.gone.contains(number))
                .collect(),
        );
        let (count, keys) = (self.count, numbers.clone());
        let this = cx.entity().downgrade();
        div()
            .w(px(400.))
            .child(div().track_focus(&self.before))
            .child(
                KeyList::new("inbox", "Messages", &self.scroll, px(VIEW))
                    .chosen(chosen)
                    .on_choose(move |index, _, cx| {
                        this.update(cx, |host, cx| {
                            host.chosen = Some(index);
                            host.told.push(index);
                            cx.notify();
                        })
                        .ok();
                    })
                    .uniform_rows(
                        count,
                        px(ROW),
                        move |n| keys[n].into(),
                        move |n, _, _| {
                            built.borrow_mut().last_mut().unwrap().push(n);
                            let number = numbers[n];
                            ListRow::new(("message", number), format!("Message {number}"))
                                .selected(chosen == Some(n))
                        },
                    ),
            )
    }
}

fn host(
    count: usize,
    chosen: Option<usize>,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut made = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            count,
            gone: Vec::new(),
            chosen,
            told: Vec::new(),
            built: Rc::default(),
            scroll: ScrollHandle::new(),
            before: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        made = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (made.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
    advance(cx, PANEL * 2);
}

/// The wheel goes `by` pixels down the list.
fn wheel(by: f32, cx: &mut VisualTestContext) {
    let position = bounds("inbox", cx).center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-by))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    advance(cx, HOVER * 2);
}

fn change(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            f(host);
            cx.notify();
        })
    });
    frame(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

/// Where the top of message `number` is, under the top of the list.
fn top(number: usize, cx: &mut VisualTestContext) -> f32 {
    let list = bounds("inbox", cx).top();
    let row = cx.update(|window, _| window.find(("message", number)).bounds());
    f32::from(row.top() - list)
}

fn offset(view: &Entity<Host>, cx: &mut VisualTestContext) -> f32 {
    cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y))
}

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| view.read(cx).told.clone())
}

/// The rows built each time the list was drawn since the last call: never more than a view's.
fn built(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<Vec<usize>> {
    let built = cx.update(|_, cx| view.read(cx).built.take());
    for rows in &built {
        assert!(rows.len() <= MOST, "built at once: {rows:?}");
    }
    built
}

/// Whether the ring of the chosen row `n` is inside the list's frame.
fn in_sight(n: usize, cx: &mut VisualTestContext) {
    let ring = bounds(&format!("inbox-ring-{n}"), cx);
    let list = bounds("inbox", cx);
    assert!(
        ring.top() >= list.top() - px(1.) && ring.bottom() <= list.bottom() + px(1.),
        "{ring:?} in {list:?}"
    );
}

#[gpui_kit::test]
fn of_twenty_thousand_rows_only_those_in_sight_are_built(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, Some(0), cx);
    let first = built(&view, cx);
    assert_eq!(first.last().unwrap(), &[0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(bounds("inbox", cx).size.height, px(VIEW));
    assert_eq!(pending_frames(cx), 0, "at rest nothing is drawn");

    // The wheel builds the rows it brings.
    wheel(100. * ROW + 10., cx);
    let last = built(&view, cx).pop().expect("the wheel draws the list");
    assert_eq!(last, (98..108).collect::<Vec<_>>());
    assert_eq!(top(MANY - 100, cx), -10.);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_few_rows_are_as_tall_as_they_are(cx: &mut TestAppContext) {
    let (_, cx) = host(3, Some(0), cx);
    assert_eq!(bounds("inbox", cx).size.height, px(3. * ROW));
    assert!(!there("inbox-area-scrollbar", cx));
}

#[gpui_kit::test]
fn the_keys_move_the_choice_at_both_ends_and_by_a_view(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, Some(0), cx);
    press("tab", cx);
    for key in ["up", "down", "home", "pagedown", "pageup"] {
        press(key, cx);
    }
    // A view holds five rows: the fifth is a page after the first.
    assert_eq!(told(&view, cx), [1, 0, 4, 0]);
    for key in ["end", "down", "pagedown", "pageup", "up", "end"] {
        press(key, cx);
    }
    let last = MANY - 1;
    assert_eq!(told(&view, cx)[4..], [last, last - 4, last - 5, last]);
    in_sight(last, cx);
}

#[gpui_kit::test]
fn a_far_row_is_brought_into_sight_building_only_what_is_seen_on_the_way(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, Some(0), cx);
    press("tab", cx);
    built(&view, cx);
    press("end", cx);
    let on_the_way = built(&view, cx);
    assert!(
        on_the_way.len() > 5,
        "it glides: {} frames",
        on_the_way.len()
    );
    assert!(on_the_way.len() < 60, "it stops: {}", on_the_way.len());
    in_sight(MANY - 1, cx);
    assert_eq!(seen::seen(format!("inbox-ring-{}", MANY - 1)), Some(1.));
    assert_eq!(pending_frames(cx), 0, "it stopped once it was there");
    press("home", cx);
    built(&view, cx);
    in_sight(0, cx);
}

#[gpui_kit::test]
fn rows_added_above_leave_the_chosen_row_and_its_ring_where_they_are(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, Some(0), cx);
    press("tab", cx);
    press("down", cx);
    press("down", cx);
    let number = MANY - 2;
    assert_eq!(top(number, cx), 2. * ROW);
    for more in [1, 100, 5_000] {
        change(&view, cx, |host| host.arrive(more));
        assert_eq!(top(number, cx), 2. * ROW, "at once, {more} more");
        let ring = cx.update(|_, cx| view.read(cx).chosen.unwrap());
        assert_eq!(seen::seen(format!("inbox-ring-{ring}")), Some(1.));
        advance(cx, PANEL * 2);
        assert_eq!(top(number, cx), 2. * ROW, "and later, {more} more");
        assert_eq!(pending_frames(cx), 0);
    }
    built(&view, cx);
    // Those that go above leave it there too.
    change(&view, cx, |host| {
        host.count -= 50;
        host.chosen = host.chosen.map(|chosen| chosen - 50);
    });
    assert_eq!(told(&view, cx), [1, 2], "the list chooses nothing itself");
}

#[gpui_kit::test]
fn rows_added_above_leave_the_view_where_the_user_scrolled_it(cx: &mut TestAppContext) {
    scrolled_away(Some(2), cx);
}

#[gpui_kit::test]
fn rows_added_above_leave_the_view_in_place_with_none_chosen(cx: &mut TestAppContext) {
    scrolled_away(None, cx);
}

fn scrolled_away(chosen: Option<usize>, cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, chosen, cx);
    wheel(1_000. * ROW + 10., cx);
    let number = MANY - 1_000;
    assert_eq!(top(number, cx), -10.);
    change(&view, cx, |host| host.arrive(300));
    assert_eq!(top(number, cx), -10., "at once");
    advance(cx, PANEL * 2);
    assert_eq!(top(number, cx), -10., "not gone back to the chosen row");
    assert_eq!(pending_frames(cx), 0);
    built(&view, cx);
}

/// The messages of `numbers` leave.
fn leave(host: &mut Host, numbers: impl IntoIterator<Item = usize>) {
    let before = host.gone.len();
    host.gone.extend(numbers);
    host.count -= host.gone.len() - before;
}

/// Scrolled far down, the message returned being the first in sight, ten pixels cut.
fn far_down(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext, usize) {
    let (view, cx) = host(MANY, None, cx);
    wheel(1_000. * ROW + 10., cx);
    let first = MANY - 1_000;
    assert_eq!(top(first, cx), -10.);
    (view, cx, first)
}

/// `number` is at `at` at once and stays there.
fn holds(number: usize, at: f32, view: &Entity<Host>, cx: &mut VisualTestContext) {
    assert_eq!(top(number, cx), at, "at once");
    advance(cx, PANEL * 2);
    assert_eq!(top(number, cx), at, "and later");
    assert_eq!(pending_frames(cx), 0);
    built(view, cx);
}

#[gpui_kit::test]
fn the_row_that_holds_the_place_leaves_alone_and_the_next_one_is_there(cx: &mut TestAppContext) {
    let (view, cx, first) = far_down(cx);
    change(&view, cx, |host| leave(host, [first]));
    holds(first - 1, -10., &view, cx);
}

#[gpui_kit::test]
fn the_row_that_holds_the_place_leaves_with_rows_above_it(cx: &mut TestAppContext) {
    let (view, cx, first) = far_down(cx);
    change(&view, cx, |host| {
        leave(host, (first + 100..first + 110).chain([first]))
    });
    holds(first - 1, -10., &view, cx);
    // With the two after it, and others that come above.
    change(&view, cx, |host| {
        leave(host, first - 3..first);
        host.count += 7;
    });
    holds(first - 4, -10., &view, cx);
}

/// Far down, the third message in sight is chosen: it holds the place.
fn chosen_in_sight(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext, usize) {
    let (view, cx, first) = far_down(cx);
    change(&view, cx, |host| host.chosen = Some(1_002));
    advance(cx, PANEL * 2);
    assert_eq!(top(first - 2, cx), 70.);
    (view, cx, first)
}

#[gpui_kit::test]
fn a_chosen_row_that_leaves_hands_its_place_to_the_next_one(cx: &mut TestAppContext) {
    let (view, cx, first) = chosen_in_sight(cx);
    // The one before it goes too: those after it come first.
    change(&view, cx, |host| {
        host.chosen = None;
        leave(
            host,
            (first + 100..first + 110).chain([first - 2, first - 1]),
        );
    });
    holds(first - 3, 70., &view, cx);
    assert_eq!(top(first, cx), 30., "what was above stays above");
}

#[gpui_kit::test]
fn with_none_after_it_in_sight_the_one_before_holds_the_place(cx: &mut TestAppContext) {
    let (view, cx, first) = chosen_in_sight(cx);
    change(&view, cx, |host| {
        host.chosen = None;
        leave(host, (first + 100..first + 110).chain(first - 5..first - 1));
    });
    holds(first - 1, 30., &view, cx);
}

#[gpui_kit::test]
fn all_the_rows_in_sight_leave_at_once_and_the_scroll_stays(cx: &mut TestAppContext) {
    let (view, cx, first) = far_down(cx);
    let was = offset(&view, cx);
    change(&view, cx, |host| {
        leave(host, (first + 100..first + 110).chain(first - 5..=first))
    });
    assert_eq!(offset(&view, cx), was);
    holds(first - 16, -10., &view, cx);
}

#[gpui_kit::test]
fn a_list_at_its_top_with_none_chosen_shows_the_rows_that_come(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, None, cx);
    change(&view, cx, |host| host.arrive(10));
    advance(cx, PANEL * 2);
    assert_eq!(offset(&view, cx), 0.);
    assert_eq!(top(MANY + 10, cx), 0.);
}

#[gpui_kit::test]
fn rows_added_on_the_way_to_a_far_row_do_not_stop_it(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, Some(0), cx);
    press("tab", cx);
    cx.update(|window, cx| window.press("end", cx));
    frame(cx);
    advance(cx, PANEL / 2);
    let before = offset(&view, cx);
    assert!(before < 0. && before > -(MANY as f32) * ROW + VIEW);
    change(&view, cx, |host| host.arrive(500));
    advance(cx, PANEL * 2);
    in_sight(MANY + 499, cx);
    assert_eq!(pending_frames(cx), 0);
    built(&view, cx);
}

#[gpui_kit::test]
fn an_empty_long_list_is_no_stop_and_fills(cx: &mut TestAppContext) {
    let (view, cx) = host(0, None, cx);
    assert_eq!(bounds("inbox", cx).size.height, px(0.));
    press("tab", cx);
    press("down", cx);
    assert!(told(&view, cx).is_empty());
    assert!(!there("inbox-ring", cx));
    assert_eq!(pending_frames(cx), 0);
    change(&view, cx, |host| host.count = MANY);
    advance(cx, PANEL * 2);
    assert_eq!(bounds("inbox", cx).size.height, px(VIEW));
    press("tab", cx);
    press("down", cx);
    assert_eq!(told(&view, cx), [0]);
    built(&view, cx);
}

#[gpui_kit::test]
fn with_reduced_motion_a_far_row_is_there_at_once(cx: &mut TestAppContext) {
    let (view, cx) = host(MANY, Some(0), cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.press("tab", cx));
    frame(cx);
    built(&view, cx);
    cx.update(|window, cx| window.press("end", cx));
    frame(cx);
    // Three frames make sure the layout holds; no motion is waited for.
    advance(cx, Duration::from_millis(64));
    in_sight(MANY - 1, cx);
    let rows: Vec<usize> = built(&view, cx).concat();
    assert!(
        rows.iter().all(|n| *n < 10 || *n > MANY - 10),
        "nothing on the way: {rows:?}"
    );
}
