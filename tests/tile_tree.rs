//! `KeyList::tree` with `tiles`: one level of a grid. What a tile holds is in a band under its
//! line, with a notch at it, as smaller tiles; the keys go through what is seen, Space unfolds and
//! folds, and a band unfolds and folds while what is under it slides. The tree as lines is
//! `tests/tree_list.rs`.

mod common;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{KeyList, TreeNode, TreeRow, TreeTile, seen};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, Modifiers, ParentElement, Pixels, Render, ScrollHandle, Styled, TestAppContext,
    TestSupportExt as _, VisualTestContext, Window, div, point, px,
};

/// Four tiles to a line, 97 wide and 80 tall, 4 apart: a line is 84 down from the one before.
const WIDE: f32 = 400.;
const TILE: f32 = 80.;
const LINE: f32 = TILE + 4.;
/// In a band, five small tiles to a line, 73 wide and 40 tall, 8 in from its frame.
const SMALL: f32 = 40.;
/// The room for the notch over the frame of a band.
const NOTCH: f32 = 7.;
const PAD: f32 = 8.;
const VIEW: f32 = 300.;
/// The tiles a view and what is built around it hold, at the most.
const MOST: usize = 100;

/// How far down the column a band of `lines` lines of small tiles takes, the gap after it
/// included.
fn band(lines: usize) -> f32 {
    NOTCH + 2. * PAD + lines as f32 * (SMALL + 4.) - 4. + 4.
}

/// A recipe or one of its steps.
#[derive(Clone, Copy)]
struct Entry {
    level: usize,
    holds: bool,
}

/// Recipes and their steps. An entry is its place in the whole book, whatever is folded.
struct Host {
    entries: Vec<Entry>,
    folded: HashSet<usize>,
    chosen: Option<usize>,
    /// What each entry shows: two steps may be the same one.
    items: Vec<usize>,
    /// The items chosen.
    picked: HashSet<usize>,
    several: bool,
    tiles: bool,
    heading: bool,
    width: f32,
    chose: Vec<(usize, Modifiers)>,
    folds: Vec<(usize, bool)>,
    built: Rc<RefCell<Vec<Vec<usize>>>>,
    scroll: ScrollHandle,
    before: FocusHandle,
}

impl Host {
    /// The entries that no folded one holds.
    fn unfolded(&self) -> Vec<usize> {
        let mut under = usize::MAX;
        (0..self.entries.len())
            .filter(|id| {
                let level = self.entries[*id].level;
                if level > under {
                    return false;
                }
                under = match self.folded.contains(id) {
                    true => level,
                    false => usize::MAX,
                };
                true
            })
            .collect()
    }

    fn turn(&mut self, id: usize, unfold: bool) {
        match unfold {
            true => self.folded.remove(&id),
            false => self.folded.insert(id),
        };
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.built.borrow_mut().push(Vec::new());
        let rows: Rc<Vec<(usize, TreeNode)>> = Rc::new(
            self.unfolded()
                .into_iter()
                .map(|id| {
                    let Entry { level, holds } = self.entries[id];
                    let node = match holds {
                        true => TreeNode::branch(level, !self.folded.contains(&id)),
                        false => TreeNode::leaf(level),
                    };
                    (id, node)
                })
                .collect(),
        );
        let (chosen, built, tiles) = (self.chosen, self.built.clone(), self.tiles);
        let items = Rc::new(self.items.clone());
        let picked = Rc::new(self.picked.clone());
        let host = cx.entity().downgrade();
        let (ids, nodes, folds, shown) = (rows.clone(), rows.clone(), rows.clone(), rows.clone());
        let list = KeyList::new("recipes", "Recipes", &self.scroll, px(VIEW))
            .chosen(rows.iter().position(|(id, _)| chosen == Some(*id)));
        let choose = {
            let (host, rows) = (host.clone(), rows.clone());
            move |n: usize, held, cx: &mut gpui_kit::App| {
                host.update(cx, |host, cx| {
                    host.chosen = Some(rows[n].0);
                    host.chose.push((rows[n].0, held));
                    cx.notify();
                })
                .ok();
            }
        };
        let list = match self.several {
            true => list.on_choose_with(move |n, held, _, cx| choose(n, held, cx)),
            false => list.on_choose(move |n, _, cx| choose(n, Modifiers::none(), cx)),
        };
        let list = match tiles {
            true => list.tiles(px(90.), px(4.)).band(px(70.), px(SMALL)),
            false => list,
        };
        let titles = rows.clone();
        let list = match self.heading {
            true => list.band_heading(move |n, _, _| {
                div()
                    .id(("heading", titles[n].0))
                    .child(format!("Steps of {}", titles[n].0))
                    .test_support()
            }),
            false => list,
        };
        let list = list
            .uniform_rows(
                rows.len(),
                px(if tiles { TILE } else { 28. }),
                move |n| ids[n].0.into(),
                move |n, _, _| {
                    let id = shown[n].0;
                    built.borrow_mut().last_mut().unwrap().push(id);
                    let selected = picked.contains(&items[id]);
                    let mark = selected.then(|| div().id(("mark", id)).size(px(4.)).test_support());
                    match tiles {
                        true => TreeTile::new(at(id), format!("Entry {id}"))
                            .selected(selected)
                            .size_full()
                            .children(mark)
                            .into_any_element(),
                        false => TreeRow::new(at(id), format!("Entry {id}"))
                            .selected(selected)
                            .trailing(div().children(mark))
                            .into_any_element(),
                    }
                },
            )
            .tree(
                move |n| nodes[n].1,
                move |n, unfold, _, cx| {
                    host.update(cx, |host, cx| {
                        host.folds.push((folds[n].0, unfold));
                        host.turn(folds[n].0, unfold);
                        cx.notify();
                    })
                    .ok();
                },
            );
        div()
            .w(px(self.width))
            .child(div().track_focus(&self.before))
            .child(list)
    }
}

/// The tile of entry `id`.
fn at(id: usize) -> ElementId {
    ("entry", id).into()
}

/// `recipes`, each of `steps` steps: recipe `r` is entry `r (steps + 1)`, its steps follow it.
fn book(recipes: usize, steps: usize) -> Vec<Entry> {
    let mut entries = Vec::new();
    for _ in 0..recipes {
        entries.push(Entry {
            level: 1,
            holds: steps > 0,
        });
        entries.extend((0..steps).map(|_| Entry {
            level: 2,
            holds: false,
        }));
    }
    entries
}

/// The recipe of `book` at `r`, of `steps` steps.
fn recipe(r: usize, steps: usize) -> usize {
    r * (steps + 1)
}

/// Every recipe of a book of `recipes`, folded.
fn all(recipes: usize, steps: usize) -> impl Iterator<Item = usize> {
    (0..recipes).map(move |r| recipe(r, steps))
}

fn host(
    entries: Vec<Entry>,
    folded: impl IntoIterator<Item = usize>,
    chosen: Option<usize>,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let folded = folded.into_iter().collect();
    let items = (0..entries.len()).collect();
    let mut made = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            entries,
            folded,
            chosen,
            items,
            picked: HashSet::new(),
            several: false,
            tiles: true,
            heading: false,
            width: WIDE,
            chose: Vec::new(),
            folds: Vec::new(),
            built: Rc::default(),
            scroll: ScrollHandle::new(),
            before: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        made = Some(host.clone());
        Root::new(host, window, cx)
    });
    // The pointer rests away from the tiles.
    cx.simulate_mouse_move(point(px(700.), px(700.)), None, Default::default());
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (made.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

/// Presses `key`, whose change is drawn at its very start.
fn key(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
}

fn press(name: &str, cx: &mut VisualTestContext) {
    key(name, cx);
    advance(cx, PANEL * 2);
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

fn read<R>(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&Host) -> R) -> R {
    cx.update(|_, cx| f(view.read(cx)))
}

fn bounds(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.into();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> bool {
    let id = id.into();
    cx.update(|window, _| window.try_find(id).is_some())
}

/// Where `id` is, from the top left of the list.
fn place(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let list = bounds("recipes", cx).origin;
    let mut place = bounds(id, cx);
    place.origin = point(place.origin.x - list.x, place.origin.y - list.y);
    place
}

/// Where the top of entry `id` is, under the top of the list.
fn top(id: usize, cx: &mut VisualTestContext) -> f32 {
    f32::from(place(at(id), cx).top())
}

fn left(id: usize, cx: &mut VisualTestContext) -> f32 {
    f32::from(place(at(id), cx).left())
}

/// The middle of entry `id`, across.
fn middle(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> f32 {
    f32::from(place(id, cx).center().x)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

fn folds(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<(usize, bool)> {
    read(view, cx, |host| host.folds.clone())
}

fn chose(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    read(view, cx, |host| {
        host.chose.iter().map(|(id, _)| *id).collect()
    })
}

/// The entries built each time the list was drawn since the last call: never more than a view's.
fn built(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<Vec<usize>> {
    let built = read(view, cx, |host| host.built.take());
    for tiles in &built {
        assert!(tiles.len() <= MOST, "built at once: {}", tiles.len());
    }
    built
}

#[gpui_kit::test]
fn a_branch_unfolds_in_a_band_under_its_row_with_a_notch_at_it(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 3), all(8, 3), None, cx);
    change(&view, cx, |host| host.turn(4, true));
    advance(cx, PANEL * 2);
    // The second tile of the first line holds it.
    assert_eq!((top(4, cx), left(4, cx)), (0., 101.));
    let frame = place("recipes-band-1", cx);
    assert!(near(f32::from(frame.top()), LINE + NOTCH), "{frame:?}");
    assert_eq!(frame.size.width, px(WIDE), "as wide as the grid");
    assert!(near(middle("recipes-notch-1", cx), middle(at(4), cx)));
    assert!(f32::from(place("recipes-notch-1", cx).bottom()) <= f32::from(frame.top()) + 1.5);
    // Its steps, as small tiles in it.
    assert!(near(top(5, cx), LINE + NOTCH + PAD));
    assert_eq!(
        (left(5, cx), left(6, cx), left(7, cx)),
        (PAD, PAD + 77., PAD + 154.)
    );
    assert_eq!(place(at(5), cx).size.height, px(SMALL));
    assert!(near(top(16, cx), LINE + band(1)), "the next line under it");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn two_branches_of_one_row_unfold_in_bands_one_after_the_other(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 3), all(8, 3), None, cx);
    change(&view, cx, |host| host.turn(8, true));
    change(&view, cx, |host| host.turn(0, true));
    advance(cx, PANEL * 2);
    let first = LINE + NOTCH + PAD;
    assert!(near(top(1, cx), first), "the band of the first tile first");
    assert!(near(top(9, cx), first + band(1)), "then the third one's");
    assert!(near(middle("recipes-notch-0", cx), middle(at(0), cx)));
    assert!(near(middle("recipes-notch-5", cx), middle(at(8), cx)));
    assert!(near(top(16, cx), LINE + 2. * band(1)));
}

#[gpui_kit::test]
fn what_a_band_holds_is_on_as_many_lines_as_it_needs(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 12), all(8, 12), None, cx);
    change(&view, cx, |host| host.turn(0, true));
    advance(cx, PANEL * 2);
    let first = LINE + NOTCH + PAD;
    assert!(near(top(5, cx), first));
    assert!(
        near(top(6, cx), first + SMALL + 4.),
        "the sixth on a second line"
    );
    assert_eq!(left(6, cx), PAD);
    assert!(near(top(12, cx), first + 2. * (SMALL + 4.)));
    let frame = place("recipes-band-0", cx);
    assert!(near(
        f32::from(frame.size.height),
        2. * PAD + 3. * SMALL + 8.
    ));
    assert!(near(top(recipe(4, 12), cx), LINE + band(3)));
}

#[gpui_kit::test]
fn a_band_has_the_heading_the_application_gives(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 3), all(8, 3), None, cx);
    change(&view, cx, |host| {
        host.heading = true;
        host.turn(4, true);
    });
    advance(cx, PANEL * 2);
    let heading = place(("heading", 4_usize), cx);
    let frame = place("recipes-band-1", cx);
    assert!(heading.top() >= frame.top() && heading.bottom() <= frame.bottom());
    assert!(
        top(5, cx) >= f32::from(heading.bottom()),
        "the steps under it"
    );
    assert!(top(16, cx) > LINE + band(1), "the band is taller");
}

#[gpui_kit::test]
fn of_ten_thousand_tiles_only_those_in_sight_are_built(cx: &mut TestAppContext) {
    let (view, cx) = host(book(10_000, 2), all(10_000, 2).skip(1), Some(0), cx);
    press("tab", cx);
    press("end", cx);
    assert_eq!(chose(&view, cx), [recipe(9_999, 2)]);
    press("space", cx);
    press("down", cx);
    // The last tile of its line, over the last of its two steps.
    let last = recipe(9_999, 2) + 2;
    assert_eq!(chose(&view, cx), [recipe(9_999, 2), last]);
    assert!(there(at(last), cx));
    press("home", cx);
    assert!(there(at(1), cx), "the band of the first one");
    built(&view, cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_band_of_ten_thousand_tiles_builds_only_those_in_sight(cx: &mut TestAppContext) {
    let (view, cx) = host(book(2, 10_000), [], Some(0), cx);
    press("tab", cx);
    press("end", cx);
    assert_eq!(chose(&view, cx), [recipe(1, 10_000) + 10_000]);
    assert!(there(at(recipe(1, 10_000) + 10_000), cx));
    press("home", cx);
    built(&view, cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn down_goes_into_the_band_near_the_same_place_and_out_of_it_to_the_next_row(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(book(8, 7), all(8, 7).skip(2), Some(8), cx);
    change(&view, cx, |host| host.turn(0, false));
    change(&view, cx, |host| host.turn(8, true));
    advance(cx, PANEL * 2);
    press("tab", cx);
    for key in ["down", "down", "down", "up", "up", "up"] {
        press(key, cx);
    }
    // Under the second tile, the second step; then the second of the next line of steps; then
    // the second tile of the next line, and back.
    assert_eq!(chose(&view, cx), [10, 15, 40, 15, 10, 8]);
}

#[gpui_kit::test]
fn left_and_right_go_from_tile_to_tile_into_the_band_and_out_of_it(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 7), all(8, 7).filter(|r| *r != 8), Some(24), cx);
    press("tab", cx);
    for key in ["right", "left", "left"] {
        press(key, cx);
    }
    assert_eq!(
        chose(&view, cx),
        [9, 24, 16],
        "from the end of the line to its first band"
    );
    change(&view, cx, |host| host.chosen = Some(15));
    press("right", cx);
    assert_eq!(
        chose(&view, cx),
        [9, 24, 16, 32],
        "from the band to the next line"
    );
}

#[gpui_kit::test]
fn home_end_and_page_keys_keep_their_meaning(cx: &mut TestAppContext) {
    let (view, cx) = host(book(40, 3), all(39, 3), Some(0), cx);
    press("tab", cx);
    for key in ["end", "home", "pagedown", "pageup"] {
        press(key, cx);
    }
    // The last is the last step of the last recipe; a page holds three lines.
    assert_eq!(chose(&view, cx), [159, 0, 32, 0]);
    change(&view, cx, |host| host.several = true);
    press("shift-right", cx);
    let held = read(&view, cx, |host| host.chose.last().copied());
    assert_eq!(held.map(|(id, held)| (id, held.shift)), Some((4, true)));
}

#[gpui_kit::test]
fn space_unfolds_and_folds_a_tile_and_folds_the_band_of_a_small_tile(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 3), all(8, 3), Some(0), cx);
    press("tab", cx);
    press("space", cx);
    assert_eq!(folds(&view, cx), [(0, true)]);
    assert!(there(at(1), cx));
    press("down", cx);
    assert_eq!(chose(&view, cx), [1], "into the band");
    press("space", cx);
    assert_eq!(folds(&view, cx), [(0, true), (0, false)]);
    assert_eq!(chose(&view, cx), [1, 0], "the keys are on its tile");
    assert!(!there(at(1), cx));
    press("space", cx);
    assert_eq!(folds(&view, cx), [(0, true), (0, false), (0, true)]);
}

#[gpui_kit::test]
fn folding_the_band_that_holds_the_chosen_tile_asks_for_its_branch(cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 3), all(8, 3).skip(1), Some(2), cx);
    press("tab", cx);
    change(&view, cx, |host| host.turn(0, false));
    assert_eq!(
        chose(&view, cx),
        [0],
        "the keys are on a tile that is there"
    );
    advance(cx, PANEL * 2);
    press("down", cx);
    assert_eq!(chose(&view, cx), [0, 16], "and go on from it");
}

#[gpui_kit::test]
fn a_band_unfolds_and_folds_while_the_rows_below_slide(cx: &mut TestAppContext) {
    let (_, cx) = host(book(8, 3), all(8, 3), Some(0), cx);
    press("tab", cx);
    assert_eq!(top(16, cx), LINE);
    key("space", cx);
    assert!(near(top(16, cx), LINE), "it starts from where it is");
    assert!(pending_frames(cx) > 0);
    advance(cx, PANEL / 3);
    let partway = top(16, cx);
    assert!(
        LINE < partway && partway < LINE + band(1),
        "part way: {partway}"
    );
    assert!(near(top(20, cx), partway), "the whole line");
    assert_eq!(top(0, cx), 0., "its tile stays where it is");
    let shown = seen::seen("recipes-in-1").expect("the first step is drawn");
    assert!(0. < shown && shown < 1., "it fades in: {shown}");
    advance(cx, PANEL * 2);
    assert!(near(top(16, cx), LINE + band(1)));
    assert_eq!(seen::seen("recipes-in-1"), Some(1.));
    assert_eq!(pending_frames(cx), 0, "at rest nothing is drawn");

    key("space", cx);
    assert!(
        near(top(16, cx), LINE + band(1)),
        "it starts from where it is"
    );
    advance(cx, PANEL / 3);
    let partway = top(16, cx);
    assert!(
        LINE < partway && partway < LINE + band(1),
        "part way: {partway}"
    );
    assert!(there(at(1), cx), "what it held is still drawn");
    advance(cx, PANEL * 2);
    assert!(near(top(16, cx), LINE));
    assert!(!there(at(1), cx));
    assert!(!there("recipes-band-0", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn folding_while_it_unfolds_starts_from_where_it_is(cx: &mut TestAppContext) {
    let (_, cx) = host(book(8, 3), all(8, 3), Some(0), cx);
    press("tab", cx);
    key("space", cx);
    advance(cx, PANEL / 4);
    let down = top(16, cx);
    assert!(down > LINE);
    key("space", cx);
    assert!(near(top(16, cx), down), "{} from {down}", top(16, cx));
    advance(cx, PANEL / 4);
    let up = top(16, cx);
    assert!(LINE < up && up < down, "{up} on its way from {down}");
    key("space", cx);
    assert!(near(top(16, cx), up), "{} from {up}", top(16, cx));
    advance(cx, PANEL * 2);
    assert!(near(top(16, cx), LINE + band(1)));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_a_band_is_there_and_gone_at_once(cx: &mut TestAppContext) {
    let (_, cx) = host(book(8, 3), all(8, 3), Some(0), cx);
    press("tab", cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    key("space", cx);
    assert!(near(top(16, cx), LINE + band(1)));
    key("space", cx);
    assert!(near(top(16, cx), LINE));
    assert!(!there(at(1), cx));
    advance(cx, Duration::from_millis(64));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn when_the_columns_change_the_notch_follows_its_tile_and_the_page_stays(cx: &mut TestAppContext) {
    // The fourth tile of the first line, then the first of the second one.
    let (view, cx) = host(book(12, 3), all(12, 3).filter(|r| *r != 12), Some(12), cx);
    press("tab", cx);
    assert_eq!((top(12, cx), left(12, cx)), (0., 303.));
    change(&view, cx, |host| host.width = 300.);
    frame(cx);
    assert!(
        near(top(12, cx), 0.),
        "the page does not jump: {}",
        top(12, cx)
    );
    advance(cx, PANEL / 3);
    assert!(
        near(middle("recipes-notch-3", cx), middle(at(12), cx)),
        "it follows its tile"
    );
    let across = left(12, cx);
    assert!(0. < across && across < 303., "on its way: {across}");
    advance(cx, PANEL * 2);
    assert_eq!(left(12, cx), 0.);
    assert!(
        near(top(12, cx), 0.),
        "where it was looked at: {}",
        top(12, cx)
    );
    assert!(near(middle("recipes-notch-3", cx), middle(at(12), cx)));
    assert!(near(top(13, cx), LINE + NOTCH + PAD));
    assert_eq!(pending_frames(cx), 0);
}

/// Two steps of two recipes that are the same one, chosen: each is drawn chosen, the keys are on
/// one only.
fn same_item_twice(tiles: bool, cx: &mut TestAppContext) {
    let (view, cx) = host(book(8, 3), all(8, 3).skip(2), Some(2), cx);
    change(&view, cx, |host| {
        host.tiles = tiles;
        host.items[6] = 2;
        host.picked = HashSet::from([2]);
    });
    advance(cx, PANEL * 2);
    press("tab", cx);
    assert!(there(("mark", 2_usize), cx) && there(("mark", 6_usize), cx));
    // Entries 0 to 7 are rows 0 to 7.
    assert!(there("recipes-ring-2", cx));
    assert!(!there("recipes-ring-6", cx), "the keys are on one");
    press("down", cx);
    let to = chose(&view, cx);
    assert_eq!(to.len(), 1);
    assert_ne!(to[0], 2);
    assert!(
        there(("mark", 6_usize), cx),
        "the other row is still chosen"
    );
}

#[gpui_kit::test]
fn the_same_item_in_two_bands_is_chosen_in_both_and_the_keys_are_on_one(cx: &mut TestAppContext) {
    same_item_twice(true, cx);
}

#[gpui_kit::test]
fn one_item_on_several_rows_is_chosen_on_each_and_the_keys_are_on_one(cx: &mut TestAppContext) {
    same_item_twice(false, cx);
}
