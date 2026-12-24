//! `KeyList::tree`: a long list whose rows are a tree. The keys unfold, fold and go in and out of
//! its branches; what a branch holds unfolds and folds away while what is under it slides, however
//! many rows it has, and only those in sight are built. What is not of a tree is the long list's
//! (`tests/long_list.rs`).

mod common;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{
    Button, GroupHeading, Icon, KeyList, ListKeys, SearchField, TreeNode, TreeRow, follow_theme,
    palette, seen, toggle_id,
};
use gpui_kit::base::Root;
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, Modifiers, ParentElement, Pixels, Render, ScrollDelta,
    ScrollEvent, ScrollHandle, Styled, TestAppContext, TouchPhase, VisualTestContext, Window, div,
    point, px,
};

const ROW: f32 = 28.;
const VIEW: f32 = 200.;
/// The rows a view shows, one cut at each end, the two built around on each side, and one more cut
/// at each end of a branch on its way.
const MOST: usize = 9 + 4 + 2;

/// An entry of the table of contents.
#[derive(Clone, Copy)]
struct Entry {
    level: usize,
    holds: bool,
}

/// A table of contents: parts, which hold chapters, which hold pages. An entry is its place in the
/// whole table, whatever is folded.
struct Host {
    entries: Vec<Entry>,
    folded: HashSet<usize>,
    chosen: Option<usize>,
    /// Whether several may be chosen.
    several: bool,
    /// Whether it is also given groups and tiles.
    mixed: bool,
    chose: Vec<(usize, Modifiers)>,
    folds: Vec<(usize, bool)>,
    pressed: usize,
    /// The entries built, for each time the list was drawn.
    built: Rc<RefCell<Vec<Vec<usize>>>>,
    scroll: ScrollHandle,
    keys: ListKeys,
    input: Entity<InputState>,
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
        let (chosen, built) = (self.chosen, self.built.clone());
        let host = cx.entity().downgrade();
        let (ids, nodes, folds, shown) = (rows.clone(), rows.clone(), rows.clone(), rows.clone());
        let list = KeyList::new("contents", "Contents", &self.scroll, px(VIEW))
            .moved_by(&self.keys)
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
        let list = match self.mixed {
            true => {
                let surface = palette(cx).bg;
                list.tiles(px(130.), px(4.))
                    .groups(surface, [rows.len()], |_, _, _| GroupHeading::new("All"))
            }
            false => list,
        };
        let pressed = host.clone();
        let list = list
            .uniform_rows(
                rows.len(),
                px(ROW),
                move |n| ids[n].0.into(),
                move |n, _, _| {
                    let (id, pressed) = (shown[n].0, pressed.clone());
                    built.borrow_mut().last_mut().unwrap().push(id);
                    let more =
                        Button::icon(("more", id), Icon::More, "More").on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            pressed.update(cx, |host, _| host.pressed += 1).ok();
                        });
                    TreeRow::new(at(id), format!("Entry {id}"))
                        .selected(chosen == Some(id))
                        .trailing(more)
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
            .w(px(400.))
            .child(div().track_focus(&self.before))
            .child(list)
            .child(SearchField::new("find", &self.input, "Search the entries").moves(&self.keys))
    }
}

/// The row of entry `id`.
fn at(id: usize) -> ElementId {
    ("entry", id).into()
}

/// `parts`, each holding as many chapters, each holding as many pages.
fn table(parts: usize, chapters: usize, pages: usize) -> Vec<Entry> {
    let entry = |level, holds| Entry { level, holds };
    let mut entries = Vec::new();
    for _ in 0..parts {
        entries.push(entry(1, chapters > 0));
        for _ in 0..chapters {
            entries.push(entry(2, pages > 0));
            entries.extend((0..pages).map(|_| entry(3, false)));
        }
    }
    entries
}

/// The table of contents with `folded` folded.
fn host(
    entries: Vec<Entry>,
    folded: impl IntoIterator<Item = usize>,
    chosen: Option<usize>,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let folded = folded.into_iter().collect();
    let mut made = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let host = cx.new(|cx| Host {
            entries,
            folded,
            chosen,
            several: false,
            mixed: false,
            chose: Vec::new(),
            folds: Vec::new(),
            pressed: 0,
            built: Rc::default(),
            scroll: ScrollHandle::new(),
            keys: ListKeys::new(),
            input,
            before: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        made = Some(host.clone());
        Root::new(host, window, cx)
    });
    // The pointer rests away from the rows.
    cx.simulate_mouse_move(point(px(700.), px(500.)), None, Default::default());
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (made.unwrap(), cx)
}

/// Three parts of three chapters of two pages: part `p` is entry `10 p`, its chapter `c` is entry
/// `10 p + 1 + 3 c`, and its pages follow it.
fn small(
    folded: impl IntoIterator<Item = usize>,
    chosen: Option<usize>,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    host(table(3, 3, 2), folded, chosen, cx)
}

/// Every branch of [`small`].
fn all() -> impl Iterator<Item = usize> {
    (0..3).flat_map(|part| [0, 1, 4, 7].map(|entry| part * 10 + entry))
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

fn wheel(by: f32, cx: &mut VisualTestContext) {
    let position = bounds("contents", cx).center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-by))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    advance(cx, HOVER * 2);
}

fn bounds(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.into();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: impl Into<ElementId>, cx: &mut VisualTestContext) -> bool {
    let id = id.into();
    cx.update(|window, _| window.try_find(id).is_some())
}

/// Where the top of entry `id` is, under the top of the list.
fn top(id: usize, cx: &mut VisualTestContext) -> f32 {
    let list = bounds("contents", cx).top();
    f32::from(bounds(at(id), cx).top() - list)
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
    for rows in &built {
        assert!(rows.len() <= MOST, "built at once: {rows:?}");
    }
    built
}

#[gpui_kit::test]
fn right_unfolds_a_folded_row_then_goes_to_its_first_child(cx: &mut TestAppContext) {
    let (view, cx) = small(all(), Some(0), cx);
    press("tab", cx);
    press("right", cx);
    assert_eq!(folds(&view, cx), [(0, true)]);
    assert!(chose(&view, cx).is_empty(), "the keys stay on the branch");
    press("right", cx);
    assert_eq!(chose(&view, cx), [1]);
    press("right", cx);
    press("right", cx);
    assert_eq!(folds(&view, cx), [(0, true), (1, true)]);
    assert_eq!(chose(&view, cx), [1, 2]);
    press("right", cx);
    assert_eq!(chose(&view, cx), [1, 2], "a page holds nothing");
    assert_eq!(folds(&view, cx).len(), 2);
}

#[gpui_kit::test]
fn left_folds_an_unfolded_row_then_goes_to_its_parent(cx: &mut TestAppContext) {
    let (view, cx) = small([], Some(3), cx);
    press("tab", cx);
    press("left", cx);
    assert_eq!(chose(&view, cx), [1], "from a page to its chapter");
    press("left", cx);
    assert_eq!(folds(&view, cx), [(1, false)]);
    press("left", cx);
    assert_eq!(chose(&view, cx), [1, 0], "then to its part");
    press("left", cx);
    press("left", cx);
    assert_eq!(folds(&view, cx), [(1, false), (0, false)]);
    assert_eq!(chose(&view, cx), [1, 0], "a part has no parent");
}

#[gpui_kit::test]
fn up_down_home_and_end_go_through_the_rows_that_are_unfolded(cx: &mut TestAppContext) {
    let (view, cx) = small([0, 11, 14, 17, 20], Some(0), cx);
    press("tab", cx);
    for key in ["down", "down", "up", "end", "home", "pagedown"] {
        press(key, cx);
    }
    assert_eq!(chose(&view, cx), [10, 11, 10, 20, 0, 20]);
    assert!(folds(&view, cx).is_empty());
}

#[gpui_kit::test]
fn with_several_chosen_the_keys_held_are_told(cx: &mut TestAppContext) {
    let (view, cx) = small([], Some(0), cx);
    change(&view, cx, |host| host.several = true);
    press("tab", cx);
    press("shift-right", cx);
    press("shift-down", cx);
    let held = read(&view, cx, |host| host.chose.clone());
    assert_eq!(
        held.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [1, 2],
        "to the first child, then down"
    );
    assert!(held.iter().all(|(_, held)| held.shift));
}

#[gpui_kit::test]
fn what_a_branch_holds_unfolds_while_the_rows_below_slide(cx: &mut TestAppContext) {
    let (_, cx) = small(all(), Some(0), cx);
    press("tab", cx);
    assert_eq!((top(10, cx), top(20, cx)), (ROW, 2. * ROW));
    key("right", cx);
    assert!(near(top(10, cx), ROW), "it starts from where it is");
    assert!(pending_frames(cx) > 0);
    advance(cx, PANEL / 3);
    let partway = top(10, cx);
    assert!(ROW < partway && partway < 4. * ROW, "part way: {partway}");
    assert!(near(top(20, cx), partway + ROW), "all the rows below");
    assert_eq!(top(0, cx), 0., "the branch stays where it is");
    let shown = seen::seen("contents-in-1").expect("the first child is drawn");
    assert!(0. < shown && shown < 1., "it fades in: {shown}");
    advance(cx, PANEL * 2);
    assert!(near(top(10, cx), 4. * ROW));
    assert_eq!(seen::seen("contents-in-1"), Some(1.));
    assert_eq!(pending_frames(cx), 0, "at rest nothing is drawn");
}

#[gpui_kit::test]
fn what_a_branch_holds_folds_away_and_is_seen_until_it_is_gone(cx: &mut TestAppContext) {
    let (_, cx) = small([1, 4, 7, 10, 20], Some(0), cx);
    press("tab", cx);
    assert!(near(top(10, cx), 4. * ROW));
    key("left", cx);
    assert!(near(top(10, cx), 4. * ROW), "it starts from where it is");
    advance(cx, PANEL / 3);
    let partway = top(10, cx);
    assert!(ROW < partway && partway < 4. * ROW, "part way: {partway}");
    assert!(there(at(1), cx), "what it held is still drawn");
    advance(cx, PANEL * 2);
    assert!(near(top(10, cx), ROW));
    assert!(!there(at(1), cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn folding_while_it_unfolds_starts_from_where_it_is_and_back(cx: &mut TestAppContext) {
    let (_, cx) = small(all(), Some(0), cx);
    press("tab", cx);
    key("right", cx);
    advance(cx, PANEL / 4);
    let up = top(10, cx);
    assert!(up > ROW);
    key("left", cx);
    assert!(near(top(10, cx), up), "{} from {up}", top(10, cx));
    advance(cx, PANEL / 4);
    let down = top(10, cx);
    assert!(ROW < down && down < up, "{down} on its way from {up}");
    key("right", cx);
    assert!(near(top(10, cx), down), "{} from {down}", top(10, cx));
    advance(cx, PANEL * 2);
    assert!(near(top(10, cx), 4. * ROW));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_branch_that_unfolds_in_another_one_on_its_way_moves_nothing_at_once(cx: &mut TestAppContext) {
    let (_, cx) = small(all(), Some(0), cx);
    press("tab", cx);
    key("right", cx);
    advance(cx, PANEL / 4);
    let before = top(10, cx);
    key("right", cx);
    key("right", cx);
    assert!(near(top(10, cx), before), "{} from {before}", top(10, cx));
    advance(cx, PANEL * 2);
    // Three chapters and the two pages of the first.
    assert!(near(top(10, cx), 6. * ROW));
    key("left", cx);
    advance(cx, PANEL / 4);
    let before = top(10, cx);
    key("left", cx);
    key("left", cx);
    assert!(near(top(10, cx), before), "{} from {before}", top(10, cx));
    advance(cx, PANEL * 2);
    assert!(near(top(10, cx), ROW));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_branch_of_ten_thousand_rows_unfolds_and_folds_building_only_those_in_sight(
    cx: &mut TestAppContext,
) {
    let next = 10_001;
    let (view, cx) = host(table(2, 10_000, 0), [0, next], Some(0), cx);
    press("tab", cx);
    built(&view, cx);
    key("right", cx);
    assert!(near(top(next, cx), ROW));
    advance(cx, PANEL / 4);
    let partway = top(next, cx);
    assert!(ROW < partway && partway < VIEW, "it slides: {partway}");
    advance(cx, PANEL * 2);
    assert!(!there(at(next), cx), "it is far below");
    assert_eq!(top(1, cx), ROW);
    let frames = built(&view, cx);
    assert_eq!(frames.last().unwrap(), &(0..10).collect::<Vec<_>>());

    key("left", cx);
    advance(cx, PANEL / 4);
    let partway = top(next, cx);
    assert!(ROW < partway && partway < VIEW, "it slides back: {partway}");
    advance(cx, PANEL * 2);
    assert!(near(top(next, cx), ROW));
    built(&view, cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_branch_turned_above_the_view_leaves_what_is_in_sight_in_place(cx: &mut TestAppContext) {
    let (view, cx) = host(table(200, 3, 0), [], None, cx);
    wheel(400. * ROW + 10., cx);
    // Four rows to a part: the hundredth one.
    assert_eq!(top(400, cx), -10.);
    for unfold in [false, true] {
        change(&view, cx, |host| host.turn(0, unfold));
        assert_eq!(top(400, cx), -10., "at once");
        advance(cx, PANEL * 2);
        assert_eq!(top(400, cx), -10., "and later");
        assert_eq!(pending_frames(cx), 0);
    }
}

#[gpui_kit::test]
fn a_branch_folded_over_the_chosen_row_is_asked_for(cx: &mut TestAppContext) {
    let (view, cx) = small([], Some(2), cx);
    press("tab", cx);
    // Its part is folded with the pointer, or by the application.
    cx.update(|window, cx| window.click(toggle_id(at(0)), cx));
    frame(cx);
    assert_eq!(folds(&view, cx), [(0, false)]);
    assert_eq!(chose(&view, cx), [0], "the keys are on a row that is there");
    advance(cx, PANEL * 2);
    press("down", cx);
    assert_eq!(chose(&view, cx), [0, 10], "and go on from it");
}

#[gpui_kit::test]
fn with_reduced_motion_a_branch_unfolds_and_folds_at_once(cx: &mut TestAppContext) {
    let (_, cx) = small(all(), Some(0), cx);
    press("tab", cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    key("right", cx);
    assert!(near(top(10, cx), 4. * ROW));
    key("left", cx);
    assert!(near(top(10, cx), ROW));
    assert!(!there(at(1), cx));
    advance(cx, Duration::from_millis(64));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_tree_is_neither_in_groups_nor_tiles(cx: &mut TestAppContext) {
    let (view, cx) = small([1, 4, 7, 10, 20], Some(0), cx);
    change(&view, cx, |host| host.mixed = true);
    advance(cx, PANEL * 2);
    assert!(!there("contents-heading-0", cx));
    assert_eq!((top(0, cx), top(1, cx)), (0., ROW), "one under the other");
    press("tab", cx);
    press("left", cx);
    assert_eq!(folds(&view, cx), [(0, false)]);
}

#[gpui_kit::test]
fn a_field_over_a_tree_moves_the_choice_and_keeps_left_and_right(cx: &mut TestAppContext) {
    let (view, cx) = small([1, 4, 7, 10, 20], Some(0), cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).input.focus_handle(cx);
        window.focus(&focus, cx);
    });
    frame(cx);
    for key in ["down", "right", "left"] {
        press(key, cx);
    }
    assert_eq!(chose(&view, cx), [1]);
    assert!(folds(&view, cx).is_empty(), "they are the text's");
}

#[gpui_kit::test]
fn a_tree_row_is_indented_by_its_level_and_keeps_the_place_of_a_chevron(cx: &mut TestAppContext) {
    let (view, cx) = small([4, 7, 10, 20], Some(0), cx);
    let left = |id: ElementId, cx: &mut VisualTestContext| f32::from(bounds(id, cx).left());
    let title = |id: usize| ElementId::from(format!("{}-title", at(id)));
    let part = left(title(0), cx);
    let step = left(title(1), cx) - part;
    assert!(step > 0.);
    assert!(
        near(left(title(2), cx), part + 2. * step),
        "a page holds nothing: its title is where a branch's would be"
    );
    let (row, list) = (bounds(at(2), cx), bounds("contents", cx));
    assert_eq!(row.size.width, list.size.width, "its fill is not indented");
    assert_eq!(row.size.height, px(ROW));

    // A click where its chevron would be folds nothing.
    let place = bounds(toggle_id(at(2)), cx).center();
    cx.simulate_click(place, Modifiers::none());
    assert!(folds(&view, cx).is_empty());
    cx.update(|window, cx| window.click(toggle_id(at(1)), cx));
    frame(cx);
    assert_eq!(folds(&view, cx), [(1, false)]);
}

#[gpui_kit::test]
fn a_button_at_the_end_of_a_tree_row_is_pressed(cx: &mut TestAppContext) {
    let (view, cx) = small([], Some(0), cx);
    cx.update(|window, cx| window.click(("more", 1_usize), cx));
    assert_eq!(read(&view, cx, |host| host.pressed), 1);
    assert!(folds(&view, cx).is_empty());
}
