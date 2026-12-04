//! A `Reorderable` list: rows dragged to their place, gathered in foldable groups that rows and
//! groups are dragged into and among, on GPUI's test platform.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{ReorderGroup, Reorderable, palette, seen};
use gpui_kit::Hsla;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Entity, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Render, StatefulInteractiveElement as _, Styled, TestAppContext,
    TestSupportExt as _, VisualTestContext, Window, div, point, px,
};

const ROW: f32 = 30.;
const GAP: f32 = 4.;
const PITCH: f32 = ROW + GAP;

struct Group {
    key: &'static str,
    open: bool,
    rows: Vec<&'static str>,
}

struct Host {
    groups: Vec<Group>,
    loose: Vec<&'static str>,
    /// What the list said, in order.
    said: Vec<String>,
    clicks: Vec<&'static str>,
    /// Whether the host applies a move it is told of: a refusal leaves the order as it was.
    accepts: bool,
    /// Whether each group's heading has a button of its own at its right.
    more: bool,
}

fn take(host: &mut Host, row: &str) -> &'static str {
    let key = host
        .groups
        .iter()
        .flat_map(|g| g.rows.iter())
        .chain(host.loose.iter())
        .copied()
        .find(|k| *k == row)
        .expect("a known row");
    host.groups
        .iter_mut()
        .for_each(|g| g.rows.retain(|k| *k != row));
    host.loose.retain(|k| *k != row);
    key
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let body = |key: &'static str, cx: &mut Context<Self>| {
            div()
                .id(format!("body-{key}"))
                .h(px(ROW))
                .w_full()
                .on_click(cx.listener(move |this, _, _, _| this.clicks.push(key)))
                .child(key)
        };
        let mut list = Reorderable::new("list").gap(px(GAP));
        for g in &self.groups {
            let mut group = ReorderGroup::new(g.key, g.key.to_uppercase()).open(g.open);
            let mark = g.key;
            group = group.mark(move |_, _| {
                div()
                    .id(format!("mark-{mark}"))
                    .w(px(12.))
                    .h(px(12.))
                    .test_support()
            });
            for key in &g.rows {
                group = group.row(*key, body(key, cx));
            }
            if self.more {
                let key = g.key;
                let host = view.clone();
                group = group.trailing(move |_, _| {
                    let host = host.clone();
                    div()
                        .id(format!("more-{key}"))
                        .w(px(20.))
                        .h(px(20.))
                        .on_click(move |_, _, cx| host.update(cx, |this, _| this.clicks.push(key)))
                        .test_support()
                });
            }
            list = list.group(group);
        }
        for key in &self.loose {
            list = list.row(*key, body(key, cx));
        }
        let (rows, groups, toggles) = (view.clone(), view.clone(), view);
        div().w(px(400.)).p(px(10.)).child(
            list.on_move_row(move |m, _, cx| {
                rows.update(cx, |this, cx| {
                    this.said.push(format!(
                        "row {} -> {} @{}",
                        m.row,
                        m.group.as_deref().unwrap_or("-"),
                        m.index
                    ));
                    if this.accepts {
                        let key = take(this, &m.row);
                        match m.group.as_deref() {
                            Some(g) => this
                                .groups
                                .iter_mut()
                                .find(|group| group.key == g)
                                .unwrap()
                                .rows
                                .insert(m.index, key),
                            None => this.loose.insert(m.index, key),
                        }
                    }
                    cx.notify();
                })
            })
            .on_move_group(move |key, index, _, cx| {
                groups.update(cx, |this, cx| {
                    this.said.push(format!("group {key} @{index}"));
                    if this.accepts {
                        let at = this.groups.iter().position(|g| g.key == key).unwrap();
                        let group = this.groups.remove(at);
                        this.groups.insert(index, group);
                    }
                    cx.notify();
                })
            })
            .on_toggle(move |key, open, _, cx| {
                toggles.update(cx, |this, cx| {
                    this.said.push(format!("toggle {key} {open}"));
                    this.groups.iter_mut().find(|g| g.key == key).unwrap().open = open;
                    cx.notify();
                })
            }),
        )
    }
}

fn host<'a>(
    groups: &[(&'static str, bool, &[&'static str])],
    loose: &[&'static str],
    reduce: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let groups = groups
        .iter()
        .map(|(key, open, rows)| Group {
            key,
            open: *open,
            rows: rows.to_vec(),
        })
        .collect();
    let loose = loose.to_vec();
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        groups,
        loose,
        said: Vec::new(),
        clicks: Vec::new(),
        accepts: true,
        more: false,
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (view, cx)
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn top(key: &str, cx: &mut VisualTestContext) -> f32 {
    f32::from(bounds(&format!("list-row-{key}"), cx).origin.y)
}

fn shown(id: &str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id.to_owned()).is_some())
}

fn said(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |this, _| this.said.clone())
}

fn value(id: &str) -> Option<f32> {
    gpui_design_system::seen::seen(id.to_owned())
}

const NONE: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};

fn press(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(at, None, NONE);
    cx.simulate_mouse_down(at, MouseButton::Left, NONE);
    advance(cx, FRAME);
}

const FRAME: std::time::Duration = std::time::Duration::from_millis(16);

/// Moves the held pointer to `to` in small steps, drawing a frame after each.
fn pull(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) {
    let steps = 6;
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        cx.simulate_mouse_move(at, Some(MouseButton::Left), NONE);
        advance(cx, FRAME);
    }
}

fn release(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_up(at, MouseButton::Left, NONE);
    advance(cx, FRAME);
}

/// Presses the row `id` and pulls it so that its centre is at `centre`, still held.
fn lift(id: &str, centre: f32, cx: &mut VisualTestContext) -> (Point<Pixels>, Point<Pixels>) {
    let from = bounds(id, cx).center();
    press(from, cx);
    let to = point(from.x, px(centre));
    pull(from, to, cx);
    (from, to)
}

fn drag(id: &str, centre: f32, cx: &mut VisualTestContext) {
    let (_, to) = lift(id, centre, cx);
    release(to, cx);
}

fn settle(cx: &mut VisualTestContext) {
    advance(cx, PANEL * 2);
}

fn centre(key: &str, cx: &mut VisualTestContext) -> f32 {
    f32::from(bounds(&format!("list-row-{key}"), cx).center().y)
}

#[gpui_kit::test]
fn a_row_is_dragged_to_its_place_and_the_list_says_the_new_order(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c", "d"], false, cx);
    let (a, c) = (top("a", cx), centre("c", cx));
    assert_eq!(top("c", cx), a + 2. * PITCH);

    drag("list-row-a", c + 5., cx);
    assert_eq!(said(&view, cx), ["row a -> - @2"]);
    settle(cx);
    let order: Vec<f32> = ["b", "c", "a", "d"].map(|k| top(k, cx)).to_vec();
    assert_eq!(order, [a, a + PITCH, a + 2. * PITCH, a + 3. * PITCH]);
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn the_rows_around_slide_aside_while_the_row_is_held(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c", "d"], false, cx);
    let (a, b, c, d) = (top("a", cx), top("b", cx), top("c", cx), top("d", cx));
    let to = centre("c", cx) + 5.;

    let (from, held) = lift("list-row-a", to, cx);
    advance(cx, PANEL * 2);
    assert_eq!(top("b", cx), b - PITCH, "b made way");
    assert_eq!(top("c", cx), c - PITCH, "c made way");
    assert_eq!(top("d", cx), d, "d is out of the way");
    let held_at = top("a", cx);
    assert!(
        (held_at - (a + f32::from(held.y - from.y))).abs() < 1.,
        "the row follows the pointer: {held_at}"
    );
    assert!(
        said(&view, cx).is_empty(),
        "nothing is said before the drop"
    );
    release(held, cx);
}

#[gpui_kit::test]
fn the_rows_slide_over_the_panel_time_and_not_at_once(cx: &mut TestAppContext) {
    let (_, cx) = host(&[], &["a", "b", "c"], false, cx);
    let b = top("b", cx);
    let to = centre("b", cx) + 5.;
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    // A single jump of the pointer, then a frame at a time.
    cx.simulate_mouse_move(point(from.x, px(to)), Some(MouseButton::Left), NONE);
    advance(cx, PANEL / 3);
    let mid = top("b", cx);
    assert!(b - PITCH < mid && mid < b, "b is on its way: {mid}");
    advance(cx, PANEL * 2);
    assert_eq!(top("b", cx), b - PITCH);
    release(point(from.x, px(to)), cx);
}

#[gpui_kit::test]
fn a_dashed_slot_shows_where_the_row_lands(cx: &mut TestAppContext) {
    let (_, cx) = host(&[], &["a", "b", "c", "d"], false, cx);
    let a = top("a", cx);
    assert!(!shown("list-slot", cx), "no slot at rest");
    let to = centre("c", cx) + 5.;
    let (_, held) = lift("list-row-a", to, cx);
    advance(cx, PANEL * 2);
    let slot = bounds("list-slot", cx);
    assert_eq!(f32::from(slot.origin.y), a + 2. * PITCH);
    assert_eq!(f32::from(slot.size.height), ROW);
    release(held, cx);
    settle(cx);
    assert!(
        !shown("list-slot", cx),
        "the slot is gone once the row settled"
    );
}

#[gpui_kit::test]
fn a_press_that_does_not_move_is_a_click_and_a_drag_is_not(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c"], false, cx);
    cx.update(|window, cx| window.click("list-row-b", cx));
    advance(cx, PANEL);
    assert_eq!(view.read_with(cx, |h, _| h.clicks.clone()), ["b"]);
    assert!(said(&view, cx).is_empty());

    // Dropped where it was: not a move, and not a click either.
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    pull(from, point(from.x, from.y + px(10.)), cx);
    release(point(from.x, from.y + px(10.)), cx);
    settle(cx);
    assert!(
        said(&view, cx).is_empty(),
        "a row dropped in its place says nothing"
    );
    assert_eq!(view.read_with(cx, |h, _| h.clicks.clone()), ["b"]);
    assert_eq!(top("a", cx), 10.);
}

#[gpui_kit::test]
fn the_dropped_row_settles_into_its_place(cx: &mut TestAppContext) {
    let (_, cx) = host(&[], &["a", "b", "c"], false, cx);
    let a = top("a", cx);
    let to = centre("c", cx) + 5.;
    let (_, held) = lift("list-row-a", to, cx);
    advance(cx, PANEL * 2);
    let held_at = top("a", cx);
    release(held, cx);
    // It is where it was let go, then eases to the slot.
    let at_drop = top("a", cx);
    assert!(
        (at_drop - held_at).abs() < 6.,
        "no jump at the drop: {at_drop} {held_at}"
    );
    advance(cx, PANEL / 3);
    let mid = top("a", cx);
    assert!(mid != at_drop && mid != a + 2. * PITCH, "on its way: {mid}");
    advance(cx, PANEL * 2);
    assert_eq!(top("a", cx), a + 2. * PITCH);
    assert_eq!(top("c", cx), a + PITCH);
}

#[gpui_kit::test]
fn a_refused_move_slides_everything_back(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c"], false, cx);
    view.update(cx, |h, _| h.accepts = false);
    let tops = ["a", "b", "c"].map(|k| top(k, cx));
    drag("list-row-a", centre("c", cx) + 5., cx);
    assert_eq!(said(&view, cx).len(), 1, "it asked");
    settle(cx);
    assert_eq!(["a", "b", "c"].map(|k| top(k, cx)), tops);
}

#[gpui_kit::test]
fn escape_cancels_the_drag_and_the_row_slides_back(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c"], false, cx);
    let tops = ["a", "b", "c"].map(|k| top(k, cx));
    let (_, held) = lift("list-row-a", centre("c", cx) + 5., cx);
    advance(cx, PANEL);
    assert_ne!(top("b", cx), tops[1], "the others made way");
    cx.simulate_keystrokes("escape");
    advance(cx, PANEL * 2);
    assert_eq!(["a", "b", "c"].map(|k| top(k, cx)), tops);
    assert!(!shown("list-slot", cx));
    // The button comes up afterwards: it moves nothing.
    release(held, cx);
    settle(cx);
    assert!(said(&view, cx).is_empty(), "a cancelled drag says nothing");
    assert_eq!(["a", "b", "c"].map(|k| top(k, cx)), tops);
}

#[gpui_kit::test]
fn a_drop_outside_the_list_cancels(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c"], false, cx);
    let tops = ["a", "b", "c"].map(|k| top(k, cx));
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    let away = point(px(700.), from.y + px(20.));
    pull(from, away, cx);
    release(away, cx);
    settle(cx);
    assert!(said(&view, cx).is_empty());
    assert_eq!(["a", "b", "c"].map(|k| top(k, cx)), tops);
}

#[gpui_kit::test]
fn a_row_is_dragged_into_a_group_and_out_of_it(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x", "y"])], &["a", "b"], false, cx);
    // Between x and y.
    let between =
        f32::from(bounds("list-row-x", cx).bottom() + bounds("list-row-y", cx).top()) / 2.;
    drag("list-row-a", between, cx);
    assert_eq!(said(&view, cx), ["row a -> g @1"]);
    settle(cx);
    let tops = ["x", "a", "y", "b"].map(|k| top(k, cx));
    assert!(
        tops.windows(2).all(|w| w[0] < w[1]),
        "x, a, y, b in order: {tops:?}"
    );
    assert_eq!(top("a", cx) - top("x", cx), PITCH);

    // Out again, below the group.
    let below = centre("b", cx) + 5.;
    drag("list-row-x", below, cx);
    assert_eq!(said(&view, cx)[1], "row x -> - @1");
    settle(cx);
    let tops = ["a", "y", "b", "x"].map(|k| top(k, cx));
    assert!(
        tops.windows(2).all(|w| w[0] < w[1]),
        "a, y, b, x in order: {tops:?}"
    );
}

#[gpui_kit::test]
fn the_first_place_of_a_group_is_its_header(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a"], false, cx);
    let header = bounds("list-group-g-header", cx).center().y;
    drag("list-row-a", f32::from(header), cx);
    assert_eq!(said(&view, cx), ["row a -> g @0"]);
}

#[gpui_kit::test]
fn a_row_dropped_on_a_folded_group_goes_to_its_end(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", false, &["x"])], &["a"], false, cx);
    let header = bounds("list-group-g-header", cx).center().y;
    drag("list-row-a", f32::from(header), cx);
    assert_eq!(said(&view, cx), ["row a -> g @1"]);
}

#[gpui_kit::test]
fn a_group_is_dragged_among_the_groups(cx: &mut TestAppContext) {
    let (view, cx) = host(
        &[
            ("g1", true, &["x"]),
            ("g2", true, &["y"]),
            ("g3", false, &[]),
        ],
        &["a"],
        false,
        cx,
    );
    let g1 = bounds("list-group-g1-header", cx).top();
    let g2_end = bounds("list-row-y", cx).bottom();
    let held = bounds("list-group-g1-header", cx).center();
    // The group is moved by its header, and goes by its middle: that is what is put below g2.
    let middle = bounds("list-group-g1", cx).center().y;
    press(held, cx);
    let to = point(held.x, held.y + (g2_end - middle));
    pull(held, to, cx);
    advance(cx, PANEL * 2);
    // g2 made way above it.
    assert_eq!(bounds("list-group-g2-header", cx).top(), g1);
    release(to, cx);
    assert_eq!(said(&view, cx), ["group g1 @1"]);
    settle(cx);
    assert!(bounds("list-group-g2-header", cx).top() < bounds("list-group-g1-header", cx).top());
    // The loose row stays below the groups.
    assert!(top("a", cx) > f32::from(bounds("list-group-g3-header", cx).bottom()) - 1.);
}

#[gpui_kit::test]
fn a_group_is_not_dragged_below_the_rows_outside_any_group(cx: &mut TestAppContext) {
    let (view, cx) = host(
        &[("g1", true, &["x"]), ("g2", true, &["y"])],
        &["a", "b"],
        false,
        cx,
    );
    let held = bounds("list-group-g1-header", cx).center();
    press(held, cx);
    let to = point(held.x, bounds("list-row-b", cx).bottom() + px(100.));
    pull(held, to, cx);
    release(to, cx);
    assert_eq!(said(&view, cx), ["group g1 @1"]);
}

#[gpui_kit::test]
fn a_group_folds_and_unfolds_with_its_count_and_its_mark(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x", "y"])], &["a"], false, cx);
    assert!(!shown("mark-g", cx), "no mark while it is open");
    let a = top("a", cx);
    let open_height = bounds("list-group-g-body", cx).size.height;
    assert_eq!(value("list-group-g-chevron"), Some(0.0));

    cx.update(|window, cx| window.click("list-group-g-header", cx));
    assert_eq!(said(&view, cx), ["toggle g false"]);
    advance(cx, PANEL / 3);
    let mid = bounds("list-group-g-body", cx).size.height;
    assert!(px(0.) < mid && mid < open_height, "folding: {mid:?}");
    let turned = value("list-group-g-chevron").unwrap();
    assert!(0.0 < turned && turned < 1.0, "the chevron turns: {turned}");
    assert!(top("a", cx) < a, "what is below follows");
    advance(cx, PANEL * 2);
    assert!(!shown("list-group-g-body", cx));
    assert_eq!(value("list-group-g-chevron"), Some(1.0));
    assert!(shown("mark-g", cx), "a folded group shows its mark");
    assert_eq!(pending_frames(cx), 0);

    cx.update(|window, cx| window.click("list-group-g-header", cx));
    assert_eq!(said(&view, cx)[1], "toggle g true");
    advance(cx, PANEL * 2);
    assert_eq!(top("a", cx), a);
    assert!(!shown("mark-g", cx));
    assert_eq!(pending_frames(cx), 0);
}

fn ink(id: &str) -> Hsla {
    seen::colour(id.to_owned()).unwrap_or_else(|| panic!("{id} was drawn in a colour"))
}

fn near(a: Hsla, b: Hsla) -> bool {
    (a.h - b.h).abs() < 0.01
        && (a.s - b.s).abs() < 0.01
        && (a.l - b.l).abs() < 0.01
        && (a.a - b.a).abs() < 0.01
}

#[gpui_kit::test]
fn a_group_heading_is_a_divider_with_its_name_and_count(cx: &mut TestAppContext) {
    let (_, cx) = host(
        &[("g", true, &["x", "y"]), ("h", true, &["z"])],
        &[],
        false,
        cx,
    );
    let group = bounds("list-group-h", cx);
    let header = bounds("list-group-h-header", cx);
    assert_eq!(header.size.height, px(26.), "the heading is 26 px high");
    assert_eq!(header.top() - group.top(), px(6.), "with 6 px above it");

    // In order: the chevron, the name, the rule that fills the row, the mark's slot, the count.
    let chevron = bounds("list-group-h-chevron", cx);
    let title = bounds("list-group-h-title", cx);
    let rule = bounds("list-group-h-rule", cx);
    let slot = bounds("list-group-h-mark-slot", cx);
    let count = bounds("list-group-h-count", cx);
    assert!(
        chevron.right() <= title.left(),
        "{chevron:?} then {title:?}"
    );
    assert!(title.right() < rule.left(), "{title:?} then {rule:?}");
    assert!(rule.right() <= slot.left(), "{rule:?} then {slot:?}");
    assert!(slot.right() <= count.left(), "{slot:?} then {count:?}");
    assert_eq!(rule.size.height, px(1.), "the rule is a 1 px line");
    assert!(
        rule.size.width > header.size.width / 2.,
        "it fills the rest of the row: {rule:?} in {header:?}"
    );
    assert_eq!(slot.size.width, px(14.), "the mark has a fixed slot");
    assert!(
        header.right() - count.right() <= px(8.),
        "the count sits at the right end: {count:?} in {header:?}"
    );
    let label = cx.update(|window, _| window.find("list-group-h-title").label().map(str::to_owned));
    assert_eq!(label.as_deref(), Some("H"), "the name as given");

    let p = cx.update(|_, cx| palette(cx));
    assert!(
        near(ink("list-group-h-chevron"), p.faint),
        "the chevron is faint"
    );
    assert!(near(ink("list-group-h-title"), p.mute), "the name is muted");
    assert!(
        near(ink("list-group-h-count"), p.faint),
        "the count is faint"
    );
    assert!(near(ink("list-group-h-rule"), p.line), "the rule is a line");
}

#[gpui_kit::test]
fn a_group_heading_s_ink_goes_to_the_text_colour_on_hover_over_the_hover_time(
    cx: &mut TestAppContext,
) {
    let (_, cx) = host(&[("g", true, &["x"])], &[], false, cx);
    let p = cx.update(|_, cx| palette(cx));
    cx.update(|window, cx| window.hover("list-group-g-header", cx));
    advance(cx, HOVER / 3);
    let mid = ink("list-group-g-title");
    assert!(
        !near(mid, p.mute) && !near(mid, p.text),
        "the name's ink fades: {mid:?}"
    );
    advance(cx, HOVER * 2);
    assert!(near(ink("list-group-g-title"), p.text));
    assert!(near(ink("list-group-g-chevron"), p.text));
    assert!(near(ink("list-group-g-count"), p.text));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_folded_group_shows_its_mark_in_its_slot_without_moving_its_name(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("g", true, &["x"])], &[], false, cx);
    let (title, count) = (
        bounds("list-group-g-title", cx),
        bounds("list-group-g-count", cx),
    );
    assert!(!shown("mark-g", cx));

    cx.update(|window, cx| window.click("list-group-g-header", cx));
    advance(cx, PANEL / 3);
    let fading = value("list-group-g-mark").expect("the mark is drawn as the group folds");
    assert!(0. < fading && fading < 1., "it fades in: {fading}");
    assert_eq!(
        bounds("list-group-g-title", cx),
        title,
        "the name never moves"
    );
    assert_eq!(bounds("list-group-g-count", cx), count, "nor the count");
    advance(cx, PANEL * 2);
    assert_eq!(value("list-group-g-mark"), Some(1.));
    let (slot, mark) = (bounds("list-group-g-mark-slot", cx), bounds("mark-g", cx));
    assert!(
        slot.contains(&mark.center()),
        "the mark is in its slot: {mark:?} in {slot:?}"
    );
    assert_eq!(bounds("list-group-g-title", cx), title);
    assert_eq!(bounds("list-group-g-count", cx), count);

    cx.update(|window, cx| window.click("list-group-g-header", cx));
    advance(cx, PANEL / 3);
    let fading = value("list-group-g-mark").expect("it is drawn as it fades out");
    assert!(0. < fading && fading < 1., "it fades out: {fading}");
    assert_eq!(bounds("list-group-g-title", cx), title);
    advance(cx, PANEL * 2);
    assert!(!shown("mark-g", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_says_how_many_rows_it_holds(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("g", true, &["x", "y"])], &[], false, cx);
    let label = cx.update(|window, _| window.find("list-group-g-count").label().map(str::to_owned));
    assert_eq!(label.as_deref(), Some("2"));
}

#[gpui_kit::test]
fn with_reduced_motion_the_rows_jump(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c"], true, cx);
    let (b, a) = (top("b", cx), top("a", cx));
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    let to = point(from.x, px(centre("c", cx) + 5.));
    cx.simulate_mouse_move(to, Some(MouseButton::Left), NONE);
    advance(cx, FRAME);
    assert_eq!(
        top("b", cx),
        b - PITCH,
        "b is at its place in the first frame"
    );
    release(to, cx);
    advance(cx, FRAME);
    assert_eq!(said(&view, cx), ["row a -> - @2"]);
    assert_eq!(top("a", cx), a + 2. * PITCH, "settled at once");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_press_on_a_row_lifts_it_only_once_it_moved(cx: &mut TestAppContext) {
    let (_, cx) = host(&[], &["a", "b"], false, cx);
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    advance(cx, PANEL);
    assert!(!shown("list-slot", cx), "a press alone starts nothing");
    cx.simulate_mouse_move(
        point(from.x, from.y + px(1.)),
        Some(MouseButton::Left),
        NONE,
    );
    advance(cx, PANEL);
    assert!(!shown("list-slot", cx), "a tremor starts nothing");
    cx.simulate_mouse_move(
        point(from.x, from.y + px(12.)),
        Some(MouseButton::Left),
        NONE,
    );
    advance(cx, HOVER);
    assert!(shown("list-slot", cx), "past the threshold it is lifted");
    release(point(from.x, from.y + px(12.)), cx);
}

#[gpui_kit::test]
fn nothing_redraws_at_rest_before_and_after_a_drag(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("g", true, &["x"])], &["a", "b"], false, cx);
    assert_eq!(pending_frames(cx), 0);
    drag("list-row-a", centre("x", cx) + 5., cx);
    settle(cx);
    assert_eq!(pending_frames(cx), 0);
}

fn change(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    view.update(cx, |this, cx| {
        f(this);
        cx.notify();
    });
}

#[gpui_kit::test]
fn a_group_that_is_added_unfolds_and_fades_in(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a"], false, cx);
    let a = top("a", cx);

    change(&view, cx, |this| {
        this.groups.push(Group {
            key: "h",
            open: true,
            rows: Vec::new(),
        })
    });
    advance(cx, FRAME);
    let first = top("a", cx);
    advance(cx, PANEL / 3);
    let mid = top("a", cx);
    assert!(first < mid, "it unfolds: {mid}");
    assert!(shown("list-group-h-header", cx), "its heading is there");
    advance(cx, PANEL * 2);
    let end = top("a", cx);
    assert!(end > mid, "the rows below made room: {mid} < {end}");
    assert!(first - a < (end - a) / 2., "no jump when it comes: {first}");
    let heading = bounds("list-group-h-header", cx).size.height;
    assert!(heading > px(0.));
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn a_group_that_is_removed_folds_away_and_fades_out(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x", "y"])], &["a"], false, cx);
    let a = top("a", cx);

    // The group goes; its rows go back to the list, at its end.
    change(&view, cx, |this| {
        this.groups.clear();
        this.loose.extend(["x", "y"]);
    });
    advance(cx, FRAME);
    assert!(
        shown("list-group-g-header", cx),
        "its heading is still there, folding"
    );
    advance(cx, PANEL / 3);
    assert!(shown("list-group-g-header", cx));
    let mid = top("a", cx);
    assert!(mid < a, "what is below slides up: {mid} < {a}");
    advance(cx, PANEL * 2);
    assert!(!shown("list-group-g-header", cx), "folded away");
    assert!(top("a", cx) < a, "the space of the group is gone");
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn groups_changed_from_outside_slide_to_their_new_places(cx: &mut TestAppContext) {
    let (view, cx) = host(
        &[("g1", true, &["x"]), ("g2", true, &["y"])],
        &["a"],
        false,
        cx,
    );
    let (h1, h2) = (
        bounds("list-group-g1-header", cx).origin.y,
        bounds("list-group-g2-header", cx).origin.y,
    );
    let (x, y) = (top("x", cx), top("y", cx));

    change(&view, cx, |this| {
        this.groups.reverse();
    });
    advance(cx, FRAME);
    let first = bounds("list-group-g1-header", cx).origin.y;
    assert!(
        first >= h1 && first - h1 < (h2 - h1) / 2.,
        "no jump at once: {first:?}"
    );
    advance(cx, PANEL / 3);
    let mid = bounds("list-group-g1-header", cx).origin.y;
    assert!(h1 < mid && mid < h2, "its heading is on its way: {mid:?}");
    let mid_row = top("x", cx);
    assert!(x < mid_row && mid_row < y, "and so is its row: {mid_row}");
    advance(cx, PANEL * 2);
    assert_eq!(bounds("list-group-g1-header", cx).origin.y, h2);
    assert_eq!(top("x", cx), y);
    assert_eq!(top("y", cx), x);
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn a_row_moved_between_groups_from_outside_slides(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a", "b"], false, cx);
    let (a, b) = (top("a", cx), top("b", cx));
    let x = top("x", cx);

    change(&view, cx, |this| {
        this.loose.retain(|k| *k != "b");
        this.groups[0].rows.push("b");
    });
    advance(cx, FRAME);
    assert!((top("b", cx) - b).abs() < 8., "it starts where it was");
    advance(cx, PANEL / 3);
    let mid = top("b", cx);
    assert!(x < mid && mid < b, "it is on its way: {mid}");
    advance(cx, PANEL * 2);
    assert_eq!(top("b", cx), x + PITCH);
    assert_eq!(top("a", cx), a + PITCH, "the group grew by a row");
}

#[gpui_kit::test]
fn a_row_moved_into_a_group_that_comes_slides_while_the_heading_unfolds(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a", "b"], false, cx);
    let before = top("b", cx);

    change(&view, cx, |this| {
        this.loose.retain(|k| *k != "b");
        this.groups.push(Group {
            key: "h",
            open: true,
            rows: vec!["b"],
        })
    });
    advance(cx, FRAME);
    let first = top("b", cx);
    advance(cx, PANEL / 3);
    let mid = top("b", cx);
    advance(cx, PANEL * 2);
    let end = top("b", cx);
    assert!(end < before, "the row moved up into the group");
    assert!(
        before - first < (before - end) / 2.,
        "no jump at once: {before} -> {first} -> {end}"
    );
    assert!(end < mid && mid < first, "it is on its way: {mid}");
    assert!(shown("list-group-h-header", cx));
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn with_reduced_motion_a_group_added_or_removed_is_there_at_once(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a"], true, cx);
    change(&view, cx, |this| {
        this.groups.push(Group {
            key: "h",
            open: true,
            rows: Vec::new(),
        })
    });
    advance(cx, FRAME);
    let full = bounds("list-group-h-header", cx).size.height;
    assert!(full > px(0.), "it is at its full height at once");
    change(&view, cx, |this| this.groups.truncate(1));
    advance(cx, FRAME);
    assert!(!shown("list-group-h-header", cx), "and gone at once");
}

#[gpui_kit::test]
fn a_click_in_the_trailing_slot_neither_drags_nor_toggles(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a"], false, cx);
    change(&view, cx, |this| this.more = true);
    advance(cx, PANEL);
    assert!(shown("more-g", cx), "the heading has its own button");

    cx.update(|window, cx| window.click("more-g", cx));
    assert_eq!(view.read_with(cx, |this, _| this.clicks.clone()), ["g"]);
    assert_eq!(
        said(&view, cx),
        Vec::<String>::new(),
        "the group did not toggle"
    );

    // A press on it that moves is no drag either.
    let from = bounds("more-g", cx).center();
    press(from, cx);
    pull(from, point(from.x, from.y + px(80.)), cx);
    assert!(!shown("list-slot", cx), "no drag started");
    release(point(from.x, from.y + px(80.)), cx);
    assert_eq!(said(&view, cx), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_heading_that_leaves_keeps_its_mark_and_its_trailing_element_while_it_folds_away(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(&[("g", false, &["x", "y"])], &["a"], false, cx);
    change(&view, cx, |this| this.more = true);
    advance(cx, PANEL * 2);
    assert!(shown("mark-g", cx) && shown("more-g", cx), "drawn at rest");

    change(&view, cx, |this| {
        this.groups.clear();
        this.loose.extend(["x", "y"]);
    });
    advance(cx, FRAME);
    assert!(shown("list-group-g-header", cx), "the heading is folding");
    assert!(shown("mark-g", cx), "its mark is still drawn");
    assert!(shown("more-g", cx), "and so is its trailing element");
    advance(cx, PANEL / 3);
    assert!(shown("mark-g", cx) && shown("more-g", cx));
    advance(cx, PANEL * 2);
    assert!(!shown("list-group-g-header", cx), "folded away");
    assert!(
        !shown("mark-g", cx) && !shown("more-g", cx),
        "and they went with it"
    );
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn a_heading_that_leaves_takes_no_press_on_its_trailing_element(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a"], false, cx);
    change(&view, cx, |this| this.more = true);
    advance(cx, PANEL * 2);

    change(&view, cx, |this| {
        this.groups.clear();
        this.loose.push("x");
    });
    advance(cx, FRAME);
    assert!(shown("more-g", cx));
    let at = bounds("more-g", cx).center();
    cx.simulate_mouse_move(at, None, NONE);
    cx.simulate_mouse_down(at, MouseButton::Left, NONE);
    cx.simulate_mouse_up(at, MouseButton::Left, NONE);
    advance(cx, FRAME);
    assert!(
        view.read_with(cx, |this, _| !this.clicks.contains(&"g")),
        "a group that is gone is not pressed"
    );
}

#[gpui_kit::test]
fn groups_changed_from_outside_during_a_drag_slide_to_their_new_places(cx: &mut TestAppContext) {
    let (view, cx) = host(
        &[("g1", true, &["x"]), ("g2", true, &["y"])],
        &["a", "b"],
        false,
        cx,
    );
    let (h1, h2) = (
        bounds("list-group-g1-header", cx).origin.y,
        bounds("list-group-g2-header", cx).origin.y,
    );
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    let held = point(from.x, from.y + px(8.));
    pull(from, held, cx);
    assert!(shown("list-slot", cx), "a row is held");

    change(&view, cx, |this| this.groups.reverse());
    advance(cx, FRAME);
    let first = bounds("list-group-g1-header", cx).origin.y;
    assert!(
        first >= h1 && first - h1 < (h2 - h1) / 2.,
        "no jump at once: {first:?}"
    );
    advance(cx, PANEL / 3);
    let mid = bounds("list-group-g1-header", cx).origin.y;
    assert!(h1 < mid && mid < h2, "its heading is on its way: {mid:?}");
    advance(cx, PANEL * 2);
    assert_eq!(bounds("list-group-g1-header", cx).origin.y, h2);
    release(held, cx);
    settle(cx);
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn a_row_moved_from_outside_during_a_drag_slides(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("g", true, &["x"])], &["a", "b", "c"], false, cx);
    let (b, x) = (top("b", cx), top("x", cx));
    let from = bounds("list-row-a", cx).center();
    press(from, cx);
    let held = point(from.x, from.y + px(8.));
    pull(from, held, cx);

    change(&view, cx, |this| {
        this.loose.retain(|k| *k != "b");
        this.groups[0].rows.push("b");
    });
    advance(cx, FRAME);
    assert!((top("b", cx) - b).abs() < 12., "it starts where it was");
    advance(cx, PANEL / 3);
    let mid = top("b", cx);
    assert!(x < mid && mid < b, "it is on its way: {mid}");
    release(held, cx);
}

#[gpui_kit::test]
fn the_row_held_stays_under_the_pointer_when_the_list_changes_from_outside(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(
        &[("g1", true, &["x", "z"]), ("g2", true, &["y"])],
        &["a"],
        false,
        cx,
    );
    let from = bounds("list-row-y", cx).center();
    press(from, cx);
    let held = point(from.x, from.y + px(8.));
    pull(from, held, cx);
    advance(cx, PANEL * 2);
    let before = top("y", cx);

    change(&view, cx, |this| this.groups.reverse());
    advance(cx, FRAME);
    assert!(
        (top("y", cx) - before).abs() < 2.,
        "it does not jump with the list: {} -> {before}",
        top("y", cx)
    );
    advance(cx, PANEL * 2);
    assert!((top("y", cx) - before).abs() < 2., "and stays there");
    release(held, cx);
}

#[gpui_kit::test]
fn the_row_held_does_not_jump_when_a_second_change_comes_while_its_group_still_slides(
    cx: &mut TestAppContext,
) {
    let (view, cx) = host(
        &[("g1", true, &["x", "z"]), ("g2", true, &["y"])],
        &["a"],
        false,
        cx,
    );
    let from = bounds("list-row-y", cx).center();
    press(from, cx);
    let held = point(from.x, from.y + px(8.));
    pull(from, held, cx);
    advance(cx, PANEL * 2);
    let before = top("y", cx);

    change(&view, cx, |this| this.groups.reverse());
    advance(cx, PANEL / 3);
    assert!(
        (top("y", cx) - before).abs() < 2.,
        "it stays under the pointer while its group slides: {} -> {before}",
        top("y", cx)
    );
    change(&view, cx, |this| this.groups.reverse());
    for _ in 0..8 {
        advance(cx, FRAME);
        assert!(
            (top("y", cx) - before).abs() < 2.,
            "a second change does not move it: {} -> {before}",
            top("y", cx)
        );
    }
    advance(cx, PANEL * 2);
    assert!((top("y", cx) - before).abs() < 2., "and it stays there");
    release(held, cx);
}

#[gpui_kit::test]
fn a_drop_after_a_change_from_outside_lands_in_the_new_shape(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], &["a", "b", "c", "d"], false, cx);
    let to = centre("d", cx) + 5.;
    let (_, held) = lift("list-row-c", to, cx);
    assert!(said(&view, cx).is_empty());

    // The row above it goes: what is under the pointer is now the end of the list.
    change(&view, cx, |this| this.loose.retain(|k| *k != "a"));
    advance(cx, PANEL * 2);
    release(held, cx);
    assert_eq!(said(&view, cx), ["row c -> - @2"]);
    settle(cx);
    assert_eq!(
        view.read_with(cx, |this, _| this.loose.clone()),
        ["b", "d", "c"]
    );
}
