//! `KeyList::groups` and `KeyList::tiles`: a long list in groups, whose headings stay at the top
//! while their rows pass under them, and its rows as tiles, in as many columns as fit. What is
//! not of groups or of tiles is the long list's (`tests/long_list.rs`).

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{GroupHeading, KeyList, palette, seen};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    Modifiers, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent, ScrollHandle,
    StatefulInteractiveElement as _, Styled, TestAppContext, TestSupportExt as _, TouchPhase,
    VisualTestContext, Window, div, point, px,
};

const VIEW: f32 = 300.;
const WIDTH: f32 = 400.;
const HEADING: f32 = 32.;
const ROW: f32 = 40.;
/// Three columns of 130 px in 400 px.
const TILE: f32 = 100.;
const GAP: f32 = 4.;
const LEAST: f32 = 130.;
/// How far a column, or a line of tiles, is from the next.
const ACROSS: f32 = LEAST + GAP;
const DOWN: f32 = TILE + GAP;
/// The rows a view shows, one cut at each end, and the two built around on each side.
const MOST_ROWS: usize = 9 + 4;
/// The same for tiles: four lines and four around.
const MOST_TILES: usize = (4 + 4) * 3;

/// The photographs built in a frame, and how many headings.
type Built = (Vec<usize>, usize);

/// Photographs by month, the newest first: one keeps its number as others come before it.
struct Host {
    months: Vec<usize>,
    /// The photographs that left, wherever they were.
    gone: Vec<usize>,
    tiles: bool,
    width: f32,
    /// The height of what the list is in, which it takes; at most `VIEW` when there is none.
    pane: Option<f32>,
    chosen: Option<usize>,
    /// Whether several may be chosen: the list says the keys held.
    several: bool,
    told: Vec<(usize, Modifiers)>,
    /// What was built each time the list was drawn.
    built: Rc<RefCell<Vec<Built>>>,
    /// How many times the list asked which photograph is at an index.
    asked: Rc<Cell<usize>>,
    scroll: ScrollHandle,
    before: FocusHandle,
    focus: FocusHandle,
}

impl Host {
    fn count(&self) -> usize {
        self.months.iter().sum()
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.built.borrow_mut().push(Default::default());
        let (count, built, asked) = (self.count(), self.built.clone(), self.asked.clone());
        let headings = built.clone();
        let numbers: Rc<Vec<usize>> = Rc::new(
            (1..=count + self.gone.len())
                .rev()
                .filter(|number| !self.gone.contains(number))
                .collect(),
        );
        let keys = numbers.clone();
        let this = cx.entity().downgrade();
        let tell = move |n: usize, held: Modifiers, cx: &mut gpui_kit::App| {
            this.update(cx, |host, cx| {
                host.chosen = Some(n);
                host.told.push((n, held));
                cx.notify();
            })
            .ok();
        };
        let clicked = tell.clone();
        let most = self.pane.is_none().then_some(px(VIEW));
        let list = KeyList::new("photos", "Photographs", &self.scroll, most)
            .track_focus(&self.focus)
            .chosen(self.chosen)
            .groups(palette(cx).bg, self.months.clone(), move |n, _, _| {
                headings.borrow_mut().last_mut().unwrap().1 += 1;
                GroupHeading::new(format!("Month {n}"))
            })
            .uniform_rows(
                count,
                px(if self.tiles { TILE } else { ROW }),
                move |n| {
                    asked.set(asked.get() + 1);
                    keys[n].into()
                },
                move |n, _, _| {
                    built.borrow_mut().last_mut().unwrap().0.push(n);
                    let clicked = clicked.clone();
                    div()
                        .id(("photo", numbers[n]))
                        .size_full()
                        .cursor_pointer()
                        .on_click(move |event, _, cx| clicked(n, event.modifiers(), cx))
                        .test_support()
                },
            );
        let list = match self.several {
            true => list.on_choose_with(move |n, held, _, cx| tell(n, held, cx)),
            false => list.on_choose(move |n, _, cx| tell(n, Modifiers::none(), cx)),
        };
        let list = match self.tiles {
            true => list.tiles(px(LEAST), px(GAP)),
            false => list,
        };
        div()
            .w(px(self.width))
            .child(div().track_focus(&self.before))
            .child(match self.pane {
                Some(height) => div().h(px(height)).child(list),
                None => div().child(list),
            })
    }
}

/// `months` of photographs, the one at `chosen` being the chosen one.
fn host(
    months: Vec<usize>,
    tiles: bool,
    chosen: Option<usize>,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut made = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            months,
            gone: Vec::new(),
            tiles,
            width: WIDTH,
            pane: None,
            chosen,
            several: false,
            told: Vec::new(),
            built: Rc::default(),
            asked: Rc::default(),
            scroll: ScrollHandle::new(),
            before: cx.focus_handle(),
            focus: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        made = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (made.unwrap(), cx)
}

/// Twenty thousand photographs in two hundred months.
fn many() -> Vec<usize> {
    vec![100; 200]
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
    let position = bounds("photos", cx).center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-by))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    advance(cx, HOVER * 2);
}

/// Draws the frame that follows a change, no time having passed.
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

/// Where `found` is from the top left of the list: left, top, width, height.
fn from_list(found: Bounds<Pixels>, cx: &mut VisualTestContext) -> [f32; 4] {
    let list = bounds("photos", cx).origin;
    [
        found.left() - list.x,
        found.top() - list.y,
        found.size.width,
        found.size.height,
    ]
    .map(f32::from)
}

/// Where the photograph at `n` is.
fn photo(view: &Entity<Host>, n: usize, cx: &mut VisualTestContext) -> [f32; 4] {
    let found = cx.update(|window, cx| {
        let number = view.read(cx).count() - n;
        window.find(("photo", number)).bounds()
    });
    from_list(found, cx)
}

/// Where the top of the heading of month `n` is.
fn heading(n: usize, cx: &mut VisualTestContext) -> f32 {
    let found = bounds(&format!("photos-heading-{n}"), cx);
    from_list(found, cx)[1]
}

/// The photographs the keys or the pointer asked for since the last call.
fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    said(view, cx).into_iter().map(|(n, _)| n).collect()
}

fn said(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<(usize, Modifiers)> {
    cx.update(|_, cx| view.update(cx, |host, _| std::mem::take(&mut host.told)))
}

/// The photographs built each time the list was drawn since the last call.
fn built(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<Vec<usize>> {
    let (built, most) = cx.update(|_, cx| {
        let host = view.read(cx);
        let most = if host.tiles { MOST_TILES } else { MOST_ROWS };
        (host.built.take(), most)
    });
    for (photos, headings) in &built {
        assert!(photos.len() <= most, "built at once: {photos:?}");
        assert!(*headings <= 2, "{headings} headings at once");
    }
    built.into_iter().map(|(photos, _)| photos).collect()
}

#[gpui_kit::test]
fn of_twenty_thousand_in_two_hundred_groups_only_those_in_sight_are_built(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, None, cx);
    let first = built(&view, cx).pop().unwrap();
    assert_eq!(first, (0..15).collect::<Vec<_>>());
    assert_eq!(bounds("photos", cx).size.height, px(VIEW));
    assert_eq!(pending_frames(cx), 0, "at rest nothing is drawn");

    // A month is its heading and 34 lines: the wheel goes to the start of the hundredth.
    let month = HEADING + 34. * DOWN - GAP;
    cx.update(|_, cx| view.read(cx).asked.set(0));
    wheel(100. * month, cx);
    let frames = built(&view, cx);
    let last = frames.last().expect("the wheel draws the list");
    assert_eq!(last, &(9_996..10_015).collect::<Vec<_>>());
    assert_eq!(photo(&view, 10_001, cx), [ACROSS, HEADING, LEAST, TILE]);
    let asked = cx.update(|_, cx| view.read(cx).asked.get());
    assert!(
        asked <= frames.len() * MOST_TILES * 3,
        "no frame walks through them: {asked} in {} frames",
        frames.len()
    );
    assert_eq!(pending_frames(cx), 0);

    change(&view, cx, |host| host.tiles = false);
    advance(cx, PANEL * 2);
    built(&view, cx);
}

#[gpui_kit::test]
fn the_heading_at_the_top_stays_until_the_next_one_pushes_it_away(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, None, cx);
    let month = HEADING + 100. * ROW;
    assert_eq!(heading(0, cx), 0.);
    assert_eq!(photo(&view, 0, cx), [0., HEADING, WIDTH, ROW]);
    wheel(500., cx);
    assert_eq!(heading(0, cx), 0., "it stays");
    // What passes under it is not what a press on it is for.
    cx.update(|window, cx| window.click("photos-heading-0", cx));
    assert!(told(&view, cx).is_empty());
    wheel(month - HEADING + 10. - 500., cx);
    assert_eq!(heading(0, cx), -10., "pushed");
    assert_eq!(heading(1, cx), HEADING - 10.);
    wheel(HEADING, cx);
    assert!(!there("photos-heading-0", cx), "gone");
    assert_eq!(heading(1, cx), 0.);
    let count = cx.update(|window, _| {
        let count = window.find("photos-heading-1-count");
        count.label().map(str::to_owned)
    });
    assert_eq!(count.as_deref(), Some("100"));
    built(&view, cx);
}

#[gpui_kit::test]
fn the_keys_go_from_a_row_to_a_row_over_the_headings(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, Some(98), cx);
    press("tab", cx);
    for key in ["down", "down", "down", "up", "up", "right", "left"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [99, 100, 101, 100, 99]);
    // A row gone to upwards is not left under the heading.
    for _ in 0..10 {
        press("up", cx);
    }
    assert_eq!(photo(&view, 89, cx)[1], HEADING);
    press("home", cx);
    assert_eq!(photo(&view, 0, cx)[1], HEADING, "its heading is shown");
    // Under the heading a view holds six rows whole.
    press("pagedown", cx);
    press("end", cx);
    assert_eq!(told(&view, cx)[10..], [0, 5, 19_999]);
    assert_eq!(photo(&view, 19_999, cx)[1], VIEW - ROW);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn tiles_fill_the_width_and_the_ring_stands_around_the_chosen_one(cx: &mut TestAppContext) {
    let (view, cx) = host(vec![5, 7], true, Some(1), cx);
    assert_eq!(photo(&view, 0, cx), [0., HEADING, LEAST, TILE]);
    assert_eq!(photo(&view, 2, cx), [2. * ACROSS, HEADING, LEAST, TILE]);
    assert_eq!(photo(&view, 4, cx), [ACROSS, HEADING + DOWN, LEAST, TILE]);
    let second = HEADING + DOWN + TILE;
    assert_eq!(heading(1, cx), second);
    assert_eq!(photo(&view, 5, cx), [0., second + HEADING, LEAST, TILE]);
    assert_eq!(seen::seen("photos-in-5"), Some(1.), "there from the start");
    press("tab", cx);
    let ring = bounds("photos-ring-1", cx);
    assert_eq!(from_list(ring, cx), photo(&view, 1, cx));
}

#[gpui_kit::test]
fn left_and_right_move_by_one_and_up_and_down_keep_the_column(cx: &mut TestAppContext) {
    // Lines of 3 and 2, then of 3, 3 and 1.
    let (view, cx) = host(vec![5, 7], true, Some(2), cx);
    press("tab", cx);
    for key in ["down", "down", "down", "down", "down"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [4, 7, 10, 11], "past the short lines");
    for key in ["up", "up", "up", "up", "up"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [10, 7, 4, 2], "and back");
    for key in ["right", "right", "right", "left", "down"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [3, 4, 5, 4, 6], "the column of the last");
    for key in ["end", "right", "home", "left"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [11, 0]);
}

#[gpui_kit::test]
fn a_page_of_tiles_keeps_the_column(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, Some(1), cx);
    press("tab", cx);
    // Two lines are whole under the heading.
    for key in ["pagedown", "pagedown", "pageup"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [4, 7, 4]);
    built(&view, cx);
}

#[gpui_kit::test]
fn an_empty_group_has_its_heading_and_the_keys_pass_over_it(cx: &mut TestAppContext) {
    let (view, cx) = host(vec![0, 2, 0, 1, 0], false, None, cx);
    assert_eq!(heading(0, cx), 0.);
    assert_eq!(heading(1, cx), HEADING);
    assert_eq!(heading(2, cx), 2. * HEADING + 2. * ROW);
    assert_eq!(heading(4, cx), 4. * HEADING + 3. * ROW);
    press("tab", cx);
    for key in ["down", "down", "down", "down", "up"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [0, 1, 2, 1]);
    change(&view, cx, |host| {
        (host.months, host.chosen) = (vec![], None)
    });
    advance(cx, PANEL * 2);
    assert_eq!(bounds("photos", cx).size.height, px(0.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn from_rows_to_tiles_and_back_the_chosen_one_stays_where_it_is(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, Some(5_004), cx);
    let top = photo(&view, 5_004, cx)[1];
    wheel(top - 100., cx);
    assert_eq!(photo(&view, 5_004, cx)[1], 100.);
    built(&view, cx);
    for tiles in [true, false, true, false] {
        change(&view, cx, |host| host.tiles = tiles);
        advance(cx, PANEL * 2);
        let [left, top, ..] = photo(&view, 5_004, cx);
        assert_eq!(top, 100., "tiles: {tiles}");
        assert_eq!(left, if tiles { ACROSS } else { 0. });
        assert_eq!(pending_frames(cx), 0);
        built(&view, cx);
    }
    assert!(
        told(&view, cx).is_empty(),
        "the list chooses nothing itself"
    );
}

#[gpui_kit::test]
fn from_rows_to_tiles_and_back_the_first_in_sight_stays_when_the_chosen_one_is_not(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(many(), false, Some(0), cx);
    // The eleventh of a month is the first under its heading.
    wheel(50. * (HEADING + 100. * ROW) + 10. * ROW, cx);
    assert_eq!(photo(&view, 5_010, cx)[1], HEADING);
    for tiles in [true, false, true, false] {
        change(&view, cx, |host| host.tiles = tiles);
        advance(cx, PANEL * 2);
        assert_eq!(photo(&view, 5_010, cx)[1], HEADING, "tiles: {tiles}");
    }
}

#[gpui_kit::test]
fn a_chosen_one_cut_by_the_bottom_is_whole_as_a_tile(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, Some(50), cx);
    assert_eq!(photo(&view, 50, cx)[1], VIEW - ROW);
    change(&view, cx, |host| host.tiles = true);
    advance(cx, PANEL * 2);
    assert_eq!(photo(&view, 50, cx)[1], VIEW - TILE);
}

#[gpui_kit::test]
fn what_is_in_sight_glides_to_its_new_place_and_what_comes_fades_in(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, Some(5_004), cx);
    let top = photo(&view, 5_004, cx)[1];
    wheel(top - 100., cx);
    let from = photo(&view, 5_005, cx);
    assert_eq!(from, [0., 140., WIDTH, ROW]);
    change(&view, cx, |host| host.tiles = true);
    assert_eq!(photo(&view, 5_005, cx), from, "it starts from its row");
    // The last line of tiles in sight was far under the last row.
    assert_eq!(seen::seen("photos-in-5014"), Some(0.));
    assert_eq!(seen::seen("photos-in-5005"), Some(1.));
    advance(cx, PANEL / 2);
    let [left, top, width, height] = photo(&view, 5_005, cx);
    assert!(left > 0. && left < 2. * ACROSS, "{left}");
    assert!(top > 100. && top < 140., "{top}");
    assert!(width > LEAST && width < WIDTH, "{width}");
    assert!(height > ROW && height < TILE, "{height}");
    let coming = seen::seen("photos-in-5014").unwrap();
    assert!(coming > 0. && coming < 1., "{coming}");
    // Back before it is there: from where it is.
    let here = photo(&view, 5_005, cx);
    change(&view, cx, |host| host.tiles = false);
    let turned = photo(&view, 5_005, cx);
    for (was, is) in here.into_iter().zip(turned) {
        assert!((was - is).abs() < 1., "{here:?} then {turned:?}");
    }
    advance(cx, PANEL * 2);
    assert_eq!(photo(&view, 5_005, cx), from);
    assert_eq!(pending_frames(cx), 0, "it stopped once it was there");
}

#[gpui_kit::test]
fn with_reduced_motion_the_tiles_are_there_at_once(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, Some(3), cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    change(&view, cx, |host| host.tiles = true);
    assert_eq!(photo(&view, 4, cx), [ACROSS, HEADING + DOWN, LEAST, TILE]);
    assert_eq!(seen::seen("photos-in-9"), Some(1.));
}

#[gpui_kit::test]
fn the_columns_follow_the_width_and_the_chosen_one_stays_in_sight(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, Some(5_050), cx);
    let top = photo(&view, 5_050, cx)[1];
    wheel(top - 100., cx);
    assert_eq!(photo(&view, 5_050, cx), [2. * ACROSS, 100., LEAST, TILE]);
    // Wider by less than a column: the tiles take it, in the same places.
    change(&view, cx, |host| host.width = WIDTH + 30.);
    advance(cx, PANEL * 2);
    let wide = LEAST + 10.;
    assert_eq!(
        photo(&view, 5_050, cx),
        [2. * (wide + GAP), 100., wide, TILE]
    );
    // Two columns, then four.
    change(&view, cx, |host| host.width = 2. * ACROSS);
    advance(cx, PANEL * 2);
    assert_eq!(photo(&view, 5_050, cx)[..2], [0., 100.]);
    assert_eq!(photo(&view, 5_051, cx)[..2], [ACROSS + 2., 100.]);
    change(&view, cx, |host| host.width = 4. * ACROSS);
    advance(cx, PANEL * 2);
    assert_eq!(photo(&view, 5_050, cx)[..2], [2. * (ACROSS + 1.), 100.]);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn those_that_come_above_leave_the_tiles_in_sight_where_they_are(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, None, cx);
    wheel(50_000., cx);
    let first = built(&view, cx).pop().unwrap()[9];
    let was = photo(&view, first, cx);
    // Lines more in the first month, and a month before it.
    change(&view, cx, |host| {
        host.months[0] += 30;
        host.months.insert(0, 50);
    });
    assert_eq!(photo(&view, first + 80, cx), was, "at once");
    advance(cx, PANEL * 2);
    assert_eq!(photo(&view, first + 80, cx), was, "and later");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_keys_held_with_an_arrow_or_a_click_are_told(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, Some(0), cx);
    press("tab", cx);
    press("shift-down", cx);
    assert!(said(&view, cx).is_empty(), "one is chosen at a time");

    change(&view, cx, |host| host.several = true);
    let shift = Modifiers::shift();
    let ctrl = cx.update(|_, cx| Modifiers::secondary_key(cx));
    let ctrl_right = match ctrl.platform {
        true => "cmd-right",
        false => "ctrl-right",
    };
    for key in ["shift-down", ctrl_right, "right", "alt-right", "home", "up"] {
        press(key, cx);
    }
    let none = Modifiers::none();
    assert_eq!(
        said(&view, cx),
        [(3, shift), (4, ctrl), (5, none), (0, none), (0, none)]
    );
    assert!(there("photos-ring-0", cx), "the ring is where the keys are");
    let number = cx.update(|_, cx| view.read(cx).count() - 2);
    cx.update(|window, cx| window.click_with_modifiers(("photo", number), ctrl, cx));
    assert_eq!(said(&view, cx), [(2, ctrl)]);
}

#[gpui_kit::test]
fn a_list_with_no_maximum_is_as_tall_as_what_it_is_in(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), false, Some(0), cx);
    for (height, last) in [(200., 7), (280., 9), (120., 5)] {
        change(&view, cx, |host| host.pane = Some(height));
        advance(cx, PANEL * 2);
        assert_eq!(bounds("photos", cx).size.height, px(height));
        let rows = cx.update(|_, cx| view.read(cx).built.take()).pop().unwrap();
        assert_eq!(rows.0, (0..last).collect::<Vec<_>>(), "in {height} px");
        assert_eq!(pending_frames(cx), 0);
    }
    // A few rows leave the rest of it empty.
    change(&view, cx, |host| host.months = vec![1]);
    advance(cx, PANEL * 2);
    assert_eq!(bounds("photos", cx).size.height, px(120.));
    assert!(!there("photos-area-scrollbar", cx));
}

#[gpui_kit::test]
fn the_screen_puts_the_keyboard_on_the_list(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, Some(0), cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    press("right", cx);
    assert_eq!(told(&view, cx), [1]);
    assert_eq!(seen::seen("photos-ring-1"), Some(1.));
}

/// Where the photograph `number` is.
fn numbered(number: usize, cx: &mut VisualTestContext) -> [f32; 4] {
    let found = cx.update(|window, _| window.find(("photo", number)).bounds());
    from_list(found, cx)
}

#[gpui_kit::test]
fn the_row_that_holds_the_place_leaves_with_its_whole_group(cx: &mut TestAppContext) {
    let (view, cx) = host(vec![30, 1, 30, 30], false, None, cx);
    // The only photograph of the second month is the first under its heading.
    wheel(HEADING + 30. * ROW, cx);
    assert_eq!(numbered(61, cx)[1], HEADING);
    // It goes, and its month with it, and ten rows above.
    change(&view, cx, |host| {
        host.gone.extend((77..87).chain([61]));
        host.months = vec![20, 30, 30];
    });
    assert_eq!(numbered(60, cx)[1], HEADING, "at once");
    assert_eq!(heading(1, cx), 0.);
    advance(cx, PANEL * 2);
    assert_eq!(numbered(60, cx)[1], HEADING, "and later");
    // The row goes as a month comes before the others.
    change(&view, cx, |host| {
        host.gone.push(60);
        host.months = vec![5, 20, 29, 30];
    });
    advance(cx, PANEL * 2);
    assert_eq!(numbered(59, cx)[1], HEADING);
    assert_eq!(pending_frames(cx), 0);
    built(&view, cx);
}

#[gpui_kit::test]
fn the_line_that_holds_the_place_of_tiles_stays_when_its_first_one_leaves(cx: &mut TestAppContext) {
    let (view, cx) = host(many(), true, None, cx);
    wheel(50_000., cx);
    // The second line of the fifteenth month is the first under its heading.
    assert_eq!(numbered(18_597, cx), [0., HEADING, LEAST, TILE]);
    built(&view, cx);
    // Its first tile goes, and ten lines of the first month.
    cx.update(|_, cx| view.read(cx).asked.set(0));
    change(&view, cx, |host| {
        host.gone.extend((19_971..=20_000).chain([18_597]));
        host.months[0] -= 30;
        host.months[14] -= 1;
    });
    assert_eq!(numbered(18_596, cx), [0., HEADING, LEAST, TILE], "at once");
    let asked = cx.update(|_, cx| view.read(cx).asked.get());
    assert!(
        asked <= 20_000 + MOST_TILES * 3,
        "they are gone through once: {asked}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(
        numbered(18_596, cx),
        [0., HEADING, LEAST, TILE],
        "and later"
    );
    // The whole line goes.
    change(&view, cx, |host| {
        host.gone.extend([18_596, 18_595, 18_594]);
        host.months[14] -= 3;
    });
    advance(cx, PANEL * 2);
    assert_eq!(numbered(18_593, cx), [0., HEADING, LEAST, TILE]);
    assert_eq!(pending_frames(cx), 0);
    built(&view, cx);
}
