//! A `Group` (a header that folds its rows, which comes and goes with them) and `Grouped` (the
//! rows of several groups, one moving from a group to another), on GPUI's test platform.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::seen::colour;
use gpui_design_system::theme::palette;
use gpui_design_system::{CheckState, Group, Grouped, Identity, Item, Look, Tokens, Typeset};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Pixels, Render,
    StatefulInteractiveElement as _, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, px,
};

const GROUPS: [(&str, &str, &str); 2] = [
    ("asked", "Asked", "Always a card for you."),
    ("judged", "Judged", "The judge decides."),
];
const ROW: f32 = 24.;
const GAP: f32 = 12.;

struct Host {
    grouped: Grouped<&'static str, &'static str>,
    /// Each row: its key and its group.
    rows: Vec<(&'static str, &'static str)>,
    folded: Vec<&'static str>,
    /// What the tick of the "judged" header says, and what its clicks asked for.
    pick: CheckState,
    asked: Vec<CheckState>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        self.grouped.sync(
            GROUPS.map(|(group, ..)| group),
            self.rows
                .iter()
                .map(|(key, group)| (key.to_string(), *group, *key)),
            now,
            cx.reduce_motion(),
        );
        let this = cx.entity().downgrade();
        let mut column = div().w(px(400.)).flex().flex_col().gap(px(GAP));
        for (list, (group, title, sentence)) in self.grouped.groups().zip(GROUPS) {
            let this = this.clone();
            let pick = this.clone();
            let mut header = Group::new(group, title, list.len());
            if group == "judged" {
                header = header.select(self.pick, move |asked, _, cx| {
                    pick.update(cx, |this, _| this.asked.push(asked)).ok();
                });
            }
            column = column.child(
                header
                    .gap(px(GAP))
                    .sentence(sentence)
                    .open(!self.folded.contains(&group))
                    .on_toggle(move |open, _, cx| {
                        this.update(cx, |this, cx| {
                            this.folded.retain(|folded| *folded != group);
                            if !open {
                                this.folded.push(group);
                            }
                            cx.notify();
                        })
                        .ok();
                    })
                    .children(list.rows().map(|row| {
                        Item::new(row.id(), row.placement, div().h(px(ROW)).child(*row.value))
                            .into_any_element()
                    })),
            );
        }
        column.child(div().id("after").h(px(20.)).test_support())
    }
}

fn host<'a>(
    rows: &[(&'static str, &'static str)],
    reduce: bool,
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(reduce));
    drawn(rows, cx)
}

fn drawn<'a>(
    rows: &[(&'static str, &'static str)],
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    let rows = rows.to_vec();
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        grouped: Grouped::new("rows"),
        rows,
        folded: Vec::new(),
        pick: CheckState::Empty,
        asked: Vec::new(),
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (view, cx)
}

fn set(view: &Entity<Host>, rows: &[(&'static str, &'static str)], cx: &mut VisualTestContext) {
    let rows = rows.to_vec();
    view.update(cx, |this, cx| {
        this.rows = rows;
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn after(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| f32::from(window.find("after").bounds().origin.y))
}

fn shown(id: &str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id.to_owned()).is_some())
}

fn value(id: &str) -> Option<f32> {
    gpui_design_system::seen::seen(id.to_owned())
}

#[gpui_kit::test]
fn a_group_header_says_its_name_its_count_and_its_sentence(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("a", "judged"), ("b", "judged")], false, cx);
    cx.update(|window, _| {
        let header = window.find("judged");
        assert_eq!(header.expanded(), Some(true));
        assert_eq!(window.find("judged-title").label(), Some("Judged"));
        assert_eq!(window.find("judged-count").label(), Some("2"));
        assert_eq!(
            window.find("judged-sentence").label(),
            Some("The judge decides.")
        );
    });
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_header_folds_its_rows(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("a", "judged"), ("b", "judged")], false, cx);
    let open = after(cx);
    assert_eq!(value("judged-chevron"), Some(0.0));

    cx.update(|window, cx| window.click("judged", cx));
    assert_eq!(
        view.read_with(cx, |this, _| this.folded.clone()),
        ["judged"]
    );
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL / 3);
    let part = after(cx);
    assert!(open - 2. * ROW < part && part < open, "folding: {part}");
    let turned = value("judged-chevron").unwrap();
    assert!(0.0 < turned && turned < 1.0, "turning: {turned}");
    advance(cx, PANEL * 2);
    assert_eq!(
        after(cx),
        open - 2. * ROW,
        "the header stays, its rows went"
    );
    assert_eq!(value("judged-chevron"), Some(1.0));
    assert!(!shown("rows-1-a", cx));
    assert_eq!(pending_frames(cx), 0);

    cx.update(|window, cx| window.click("judged", cx));
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL / 3);
    let unfolding = after(cx);
    assert!(
        open - 2. * ROW < unfolding && unfolding < open,
        "unfolding: {unfolding}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(after(cx), open, "no jump at the end");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn an_emptied_group_folds_away(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("a", "asked"), ("b", "judged")], false, cx);
    let full = after(cx);
    assert!(shown("asked", cx));

    set(&view, &[("b", "judged")], cx);
    advance(cx, PANEL / 3);
    assert!(shown("asked", cx), "its header is still there, folding");
    assert_eq!(
        cx.update(|window, _| window
            .try_find("asked-count")
            .and_then(|count| count.label().map(str::to_owned))),
        Some("1".to_owned()),
        "it keeps saying what it held while it folds"
    );
    let part = after(cx);
    assert!(part < full, "folding away: {part}");
    advance(cx, PANEL * 2);
    assert!(!shown("asked", cx), "the header is gone");
    assert!(after(cx) < full - ROW, "and the room it took");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_that_gets_its_first_row_unfolds(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("b", "judged")], false, cx);
    let empty = after(cx);
    assert!(!shown("asked", cx), "an empty group has no header");

    set(&view, &[("a", "asked"), ("b", "judged")], cx);
    let first = after(cx);
    assert!(
        (first - empty).abs() < 2.,
        "it starts from nothing, the gap around it included: {first} for {empty}"
    );
    let heights = trace(cx, after);
    assert!(shown("asked", cx));
    assert!(
        heights.windows(2).all(|pair| pair[0] <= pair[1]),
        "it only grows: {heights:?}"
    );
    let full = after(cx);
    // What it takes in the end: its own height and the gap the column puts around it.
    let group = cx.update(|window, _| f32::from(window.find("asked-group").bounds().size.height));
    assert!(
        (full - empty - (group + GAP)).abs() < 1.,
        "{full} - {empty} is {group} and the gap"
    );
    assert!(group > ROW, "its header and its row");
    assert_eq!(pending_frames(cx), 0);
}

/// The height of the element `id`, 0 while it is not drawn.
fn height(id: &str, cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| {
        window
            .try_find(id.to_owned())
            .map_or(0., |found| f32::from(found.bounds().size.height))
    })
}

/// `read` on the frame just drawn and after each frame of the next two folds.
fn trace(cx: &mut VisualTestContext, read: impl Fn(&mut VisualTestContext) -> f32) -> Vec<f32> {
    let mut seen = vec![read(cx)];
    for _ in 0..(PANEL * 2).as_millis() / 16 {
        advance(cx, Duration::from_millis(16));
        seen.push(read(cx));
    }
    seen
}

#[gpui_kit::test]
fn a_row_that_changes_group_leaves_one_and_arrives_in_the_other(cx: &mut TestAppContext) {
    // Both groups are already there: no header comes or goes.
    let (view, cx) = host(
        &[("x", "asked"), ("a", "judged"), ("b", "judged")],
        false,
        cx,
    );
    let before = after(cx);

    set(
        &view,
        &[("x", "asked"), ("a", "asked"), ("b", "judged")],
        cx,
    );
    let leaving = trace(cx, |cx| height("rows-1-a", cx));
    set(
        &view,
        &[("x", "asked"), ("a", "judged"), ("b", "judged")],
        cx,
    );
    // Run the move again, to read the arriving copy at the same instants.
    advance(cx, PANEL * 2);
    set(
        &view,
        &[("x", "asked"), ("a", "asked"), ("b", "judged")],
        cx,
    );
    let arriving = trace(cx, |cx| height("rows-0-a", cx));

    assert!(
        (leaving[0] - ROW).abs() < 0.5,
        "it starts whole: {leaving:?}"
    );
    assert!(
        leaving.windows(2).all(|pair| pair[0] >= pair[1]),
        "it only folds: {leaving:?}"
    );
    assert!(leaving.iter().any(|h| 0. < *h && *h < ROW), "{leaving:?}");
    assert_eq!(*leaving.last().unwrap(), 0., "and is gone");
    assert!(
        arriving[0] < 0.5,
        "the other starts from nothing: {arriving:?}"
    );
    assert!(
        arriving.windows(2).all(|pair| pair[0] <= pair[1]),
        "it only grows: {arriving:?}"
    );
    assert!(arriving.iter().any(|h| 0. < *h && *h < ROW), "{arriving:?}");
    assert!((arriving.last().unwrap() - ROW).abs() < 0.5, "and is whole");
    assert!(shown("rows-1-b", cx), "the other row stayed");
    cx.update(|window, _| assert_eq!(window.find("asked-count").label(), Some("2")));
    assert_eq!(after(cx), before, "the same rows, the same height");
}

#[gpui_kit::test]
fn a_row_that_changes_group_keeps_the_total_height_while_it_moves(cx: &mut TestAppContext) {
    let (view, cx) = host(
        &[("x", "asked"), ("a", "judged"), ("b", "judged")],
        false,
        cx,
    );
    let before = after(cx);
    set(
        &view,
        &[("x", "asked"), ("a", "asked"), ("b", "judged")],
        cx,
    );
    let totals = trace(cx, after);
    assert!(
        totals.iter().all(|total| (total - before).abs() < 2.),
        "the rows below do not move: {totals:?} for {before}"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_row_moved_back_mid_way_does_not_jump(cx: &mut TestAppContext) {
    let (view, cx) = host(
        &[("x", "asked"), ("a", "judged"), ("b", "judged")],
        false,
        cx,
    );
    let before = after(cx);
    set(
        &view,
        &[("x", "asked"), ("a", "asked"), ("b", "judged")],
        cx,
    );
    advance(cx, PANEL / 2);
    let (left, came, total) = (height("rows-1-a", cx), height("rows-0-a", cx), after(cx));
    assert!(
        0. < left && left < ROW && 0. < came && came < ROW,
        "mid-way"
    );

    set(
        &view,
        &[("x", "asked"), ("a", "judged"), ("b", "judged")],
        cx,
    );
    let (back, away, now) = (height("rows-1-a", cx), height("rows-0-a", cx), after(cx));
    assert!(
        (back - left).abs() < 2. && (away - came).abs() < 2. && (now - total).abs() < 2.,
        "nothing jumps when it turns back: {left}/{back}, {came}/{away}, {total}/{now}"
    );
    let totals = trace(cx, after);
    assert!(
        totals.iter().all(|total| (total - before).abs() < 2.),
        "{totals:?}"
    );
    assert!(!shown("rows-0-a", cx), "it left the group it had reached");
    assert!((height("rows-1-a", cx) - ROW).abs() < 0.5, "and is home");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_header_fades_its_hover(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("a", "judged")], false, cx);
    // The pointer starts at the window's corner, on the header: it rests elsewhere first.
    cx.update(|window, cx| window.hover("after", cx));
    advance(cx, HOVER * 2);
    assert_eq!(value("judged"), Some(0.0));
    cx.update(|window, cx| window.hover("judged", cx));
    advance(cx, HOVER / 3);
    let part = value("judged").unwrap();
    assert!(0.0 < part && part < 1.0, "part way: {part}");
    advance(cx, HOVER * 2);
    assert_eq!(value("judged"), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_s_heading_shows_its_chevron_in_the_faint_ink(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("a", "judged")], false, cx);
    let p = cx.update(|_, cx| palette(cx));
    cx.update(|window, cx| window.hover("after", cx));
    advance(cx, HOVER * 2);
    // An icon paints with its own ink only: one that inherits none is not drawn at all.
    assert_eq!(colour("judged-chevron"), Some(p.faint), "faint at rest");
    cx.update(|window, cx| window.hover("judged", cx));
    advance(cx, HOVER / 3);
    let part = colour("judged-chevron").unwrap();
    assert!(part != p.faint && part != p.text, "fading: {part:?}");
    advance(cx, HOVER * 2);
    assert_eq!(
        colour("judged-chevron"),
        Some(p.text),
        "the header's ink under the pointer"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_s_chevron_turns_when_the_group_folds(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("a", "judged")], false, cx);
    assert_eq!(value("judged-chevron"), Some(0.0), "open, it points down");
    cx.update(|window, cx| window.click("judged", cx));
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL / 3);
    let turned = value("judged-chevron").unwrap();
    assert!(0.0 < turned && turned < 1.0, "turning: {turned}");
    advance(cx, PANEL * 2);
    assert_eq!(
        value("judged-chevron"),
        Some(1.0),
        "folded, it points right"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_jumps_with_reduced_motion(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("b", "judged")], true, cx);
    set(&view, &[("a", "asked"), ("b", "judged")], cx);
    advance(cx, Duration::from_millis(16));
    assert!(shown("asked", cx), "the header is there at once");
    assert_eq!(pending_frames(cx), 0);
    set(&view, &[("b", "judged")], cx);
    advance(cx, Duration::from_millis(16));
    assert!(!shown("asked", cx), "and gone at once");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_tick_asks_for_the_next_state_and_does_not_fold_the_group(cx: &mut TestAppContext) {
    let (view, cx) = host(&[("a", "judged"), ("b", "judged")], false, cx);
    assert_eq!(
        cx.update(|window, _| window.find("judged-pick").label().map(str::to_owned)),
        Some("Select every row of Judged".to_owned())
    );
    cx.update(|window, cx| window.click("judged-pick", cx));
    assert_eq!(
        view.read_with(cx, |this, _| this.asked.clone()),
        [CheckState::Checked]
    );
    assert!(
        view.read_with(cx, |this, _| this.folded.is_empty()),
        "the tick is not the header's click"
    );

    view.update(cx, |this, cx| {
        this.pick = CheckState::Mixed;
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, cx| window.click("judged-pick", cx));
    assert_eq!(
        view.read_with(cx, |this, _| this.asked.clone()),
        [CheckState::Checked, CheckState::Checked],
        "a mixed tick asks for all"
    );
    cx.update(|window, _| assert_eq!(window.find("judged-pick").value(), Some("mixed")));
}

#[gpui_kit::test]
fn a_group_without_a_tick_draws_none(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("a", "asked")], false, cx);
    assert!(!shown("asked-pick", cx));
}

/// One group whose header is given its height, as a side panel's headings have one.
struct Tall;

impl Render for Tall {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(300.)).child(
            Group::new("tall", "Tall", 1)
                .header_height(px(32.))
                .child(div().h(px(ROW))),
        )
    }
}

#[gpui_kit::test]
fn a_group_header_takes_the_height_it_is_given(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Tall);
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    let (header, title) = cx.update(|window, _| {
        (
            window.find("tall").bounds(),
            window.find("tall-title").bounds(),
        )
    });
    assert_eq!(f32::from(header.size.height), 32.);
    assert_eq!(
        header.center().y,
        title.center().y,
        "its line in the middle of it"
    );
    assert_eq!(pending_frames(cx), 0);
}

/// One group that stays with no rows, a control at the end of its header.
struct Kept {
    rows: usize,
    open: bool,
    toggled: usize,
    pressed: usize,
}

impl Render for Kept {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (toggle, press) = (cx.entity().downgrade(), cx.entity().downgrade());
        div().w(px(300.)).child(
            Group::new("kept", "Kept", self.rows)
                .kept()
                .open(self.open)
                .on_toggle(move |open, _, cx| {
                    toggle
                        .update(cx, |this, cx| {
                            this.open = open;
                            this.toggled += 1;
                            cx.notify();
                        })
                        .ok();
                })
                .trailing(
                    div()
                        .id("kept-action")
                        .w(px(20.))
                        .h(px(20.))
                        .on_click(move |_, _, cx| {
                            press.update(cx, |this, _| this.pressed += 1).ok();
                        })
                        .test_support(),
                )
                .children((0..self.rows).map(|_| div().h(px(ROW)).into_any_element())),
        )
    }
}

fn kept(rows: usize, cx: &mut TestAppContext) -> (Entity<Kept>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Kept {
        rows,
        open: true,
        toggled: 0,
        pressed: 0,
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (view, cx)
}

#[gpui_kit::test]
fn a_kept_group_stays_with_no_rows(cx: &mut TestAppContext) {
    let (view, cx) = kept(0, cx);
    assert!(shown("kept", cx), "the header is drawn with no row");
    assert_eq!(
        cx.update(|window, _| window.find("kept-title").label().map(str::to_owned)),
        Some("Kept".to_owned())
    );
    assert_eq!(
        cx.update(|window, _| window.find("kept-count").label().map(str::to_owned)),
        Some(String::new()),
        "no count while it holds none"
    );
    view.update(cx, |this, cx| {
        this.rows = 2;
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    assert_eq!(
        cx.update(|window, _| window.find("kept-count").label().map(str::to_owned)),
        Some("2".to_owned())
    );
    view.update(cx, |this, cx| {
        this.rows = 0;
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    assert!(shown("kept", cx), "emptied, it stays");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_group_s_trailing_control_does_not_fold_it(cx: &mut TestAppContext) {
    let (view, cx) = kept(1, cx);
    let (header, action) = cx.update(|window, _| {
        (
            window.find("kept").bounds(),
            window.find("kept-action").bounds(),
        )
    });
    assert_eq!(
        header.right(),
        action.right() + px(8.),
        "at the end of the header, within its padding"
    );
    cx.update(|window, cx| window.click("kept-action", cx));
    assert_eq!(
        view.read_with(cx, |this, _| (this.pressed, this.toggled)),
        (1, 0)
    );
    cx.update(|window, cx| window.click("kept-title", cx));
    assert_eq!(
        view.read_with(cx, |this, _| (this.pressed, this.toggled)),
        (1, 1)
    );
    assert!(
        !view.read_with(cx, |this, _| this.open),
        "the header's own click folds it"
    );
}

/// A host whose application wants its headings in plain words.
fn plain<'a>(
    rows: &[(&'static str, &'static str)],
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_design_system::init_with_tokens(
            Identity::new("Kit"),
            Look::default(),
            Typeset::default(),
            Tokens::new().plain_headings(),
            cx,
        )
    });
    cx.run_until_parked();
    drawn(rows, cx)
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id.to_owned()).bounds())
}

#[gpui_kit::test]
fn a_heading_in_plain_words_has_its_count_beside_it_and_its_chevron_after(cx: &mut TestAppContext) {
    let (_, cx) = plain(&[("a", "judged"), ("b", "judged")], cx);
    let [pick, title, count, chevron, sentence] = ["pick", "title", "count", "chevron", "sentence"]
        .map(|part| bounds(&format!("judged-{part}"), cx));
    assert!(pick.right() < title.left());
    assert_eq!(count.left() - title.right(), px(6.));
    assert_eq!(chevron.left() - count.right(), px(6.));
    assert!(chevron.right() < sentence.left());
    assert_eq!(title.size.height, count.size.height, "the same face");
    // It folds as the other does.
    cx.update(|window, cx| window.click("judged-title", cx));
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL / 3);
    let turned = value("judged-chevron").unwrap();
    assert!(0.0 < turned && turned < 1.0, "{turned}");
    advance(cx, PANEL * 2);
    assert_eq!(value("judged-chevron"), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_heading_is_in_mono_capitals_after_its_chevron_otherwise(cx: &mut TestAppContext) {
    let (_, cx) = host(&[("a", "judged")], false, cx);
    let (chevron, title) = (bounds("judged-chevron", cx), bounds("judged-title", cx));
    assert!(chevron.right() < title.left());
}
