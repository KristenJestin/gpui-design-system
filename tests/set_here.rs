//! `SetHere`: the mark of a value set at one level over the one it inherits: a dot, its words and
//! a way back, unfolding under the control while the value is set and folding away when it is not.

mod common;

use common::{advance, count_redraws, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{SetHere, Tag};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, TestSupportExt as _, VisualTestContext, Window, div, point, px,
};

struct Row {
    set: bool,
    reset: usize,
}

impl Render for Row {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        div()
            .w(px(400.))
            .flex()
            .flex_col()
            .child(
                SetHere::new(
                    "lang",
                    div().id("control").h(px(30.)).test_support(),
                    "set here",
                    "Use the default",
                )
                .set(self.set)
                .on_reset(move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.reset += 1;
                        this.set = false;
                        cx.notify();
                    })
                    .ok();
                }),
            )
            .child(div().id("after").h(px(20.)).test_support())
    }
}

fn row(set: bool, cx: &mut TestAppContext) -> (Entity<Row>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Row { set, reset: 0 });
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn top(id: &str, cx: &mut VisualTestContext) -> Pixels {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds().origin.y)
}

fn toggle(view: &Entity<Row>, set: bool, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |row, cx| {
            row.set = set;
            cx.notify();
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn a_value_set_here_says_it_in_the_apps_words_and_offers_the_way_back(cx: &mut TestAppContext) {
    let (_, cx) = row(true, cx);
    cx.update(|window, _| {
        assert_eq!(window.find("lang-set").label(), Some("set here"));
        assert_eq!(window.find("lang-reset").label(), Some("Use the default"));
    });
    assert!(
        top("lang-set", cx) > top("control", cx),
        "under the control"
    );
}

#[gpui_kit::test]
fn a_value_that_is_not_set_here_draws_no_mark(cx: &mut TestAppContext) {
    let (_, cx) = row(false, cx);
    cx.update(|window, _| {
        assert!(window.try_find("lang-set").is_none());
        assert!(window.try_find("lang-reset").is_none());
        assert!(window.try_find("control").is_some(), "the control is there");
    });
}

#[gpui_kit::test]
fn the_way_back_tells_the_screen_and_the_mark_folds_away(cx: &mut TestAppContext) {
    let (view, cx) = row(true, cx);
    cx.update(|window, cx| window.click("lang-reset", cx));
    assert_eq!(view.read_with(cx, |row, _| row.reset), 1);
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    cx.update(|window, _| assert!(window.try_find("lang-set").is_none()));
}

#[gpui_kit::test]
fn the_mark_unfolds_under_the_control_and_pushes_what_follows_down_part_way(
    cx: &mut TestAppContext,
) {
    let (view, cx) = row(false, cx);
    let closed = top("after", cx);
    toggle(&view, true, cx);
    advance(cx, PANEL / 3);
    let part = top("after", cx);
    assert!(closed < part, "pushed down part way: {closed:?} < {part:?}");
    advance(cx, PANEL * 2);
    let open = top("after", cx);
    assert!(part < open, "and all the way: {part:?} < {open:?}");
    assert_eq!(pending_frames(cx), 0);

    toggle(&view, false, cx);
    advance(cx, PANEL / 3);
    let folding = top("after", cx);
    assert!(
        closed < folding && folding < open,
        "pulled back: {folding:?}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(top("after", cx), closed, "no jump at the end");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_mark_comes_and_goes_at_once(cx: &mut TestAppContext) {
    let (view, cx) = row(false, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let closed = top("after", cx);
    toggle(&view, true, cx);
    assert!(top("after", cx) > closed);
    assert_eq!(pending_frames(cx), 0);
    toggle(&view, false, cx);
    assert_eq!(top("after", cx), closed);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_mark_at_rest_draws_nothing(cx: &mut TestAppContext) {
    let (view, cx) = row(true, cx);
    let redraws = count_redraws(&view, cx);
    advance(cx, PANEL * 2);
    assert_eq!(redraws.get(), 0);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_way_back_fades_its_ink_in_and_out_on_hover(cx: &mut TestAppContext) {
    let (_, cx) = row(true, cx);
    assert_eq!(
        pending_frames(cx),
        0,
        "nothing moves before the pointer comes"
    );

    cx.update(|window, cx| window.hover("lang-reset", cx));
    assert!(
        pending_frames(cx) > 0,
        "the ink is on its way, not switched at once"
    );
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0, "and it stops once it has arrived");

    cx.simulate_mouse_move(point(px(600.), px(400.)), None, Default::default());
    assert!(pending_frames(cx) > 0, "it goes out the same way");
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_way_back_changes_ink_at_once(cx: &mut TestAppContext) {
    let (_, cx) = row(true, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.hover("lang-reset", cx));
    advance(cx, std::time::Duration::from_millis(16));
    assert_eq!(pending_frames(cx), 0);
}

// ── With a tag: the line that sits on a field's label line ─────────────────────────────────────

struct Tagged {
    set: bool,
}

impl Render for Tagged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.)).flex().justify_end().child(
            SetHere::new("lang", div(), "", "Use the shared value")
                .tag(Tag::new("lang-tag", "Shared"))
                .set(self.set),
        )
    }
}

fn tagged(set: bool, cx: &mut TestAppContext) -> (Entity<Tagged>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Tagged { set });
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn tag_left(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.find("lang-tag").bounds().left())
}

fn flip(view: &Entity<Tagged>, set: bool, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |tagged, cx| {
            tagged.set = set;
            cx.notify();
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn set_here_with_a_tag_slides_the_tag_when_its_way_back_comes_and_goes(cx: &mut TestAppContext) {
    let (view, cx) = tagged(false, cx);
    cx.update(|window, _| {
        assert_eq!(window.find("lang-tag").label(), Some("Shared"));
        assert!(window.try_find("lang-reset").is_none());
    });
    let alone = tag_left(cx);

    flip(&view, true, cx);
    advance(cx, PANEL / 3);
    let part = tag_left(cx);
    assert!(
        part < alone,
        "sliding left, not jumping: {part:?} < {alone:?}"
    );
    advance(cx, PANEL * 2);
    let beside = tag_left(cx);
    assert!(beside < part, "and all the way: {beside:?} < {part:?}");
    cx.update(|window, _| {
        let (tag, back) = (
            window.find("lang-tag").bounds(),
            window.find("lang-reset").bounds(),
        );
        assert!(tag.right() <= back.left(), "the tag is before its way back");
        assert_eq!(back.right(), px(400.), "which ends the line");
        assert_eq!(
            window.find("lang-reset").label(),
            Some("Use the shared value")
        );
    });
    assert_eq!(pending_frames(cx), 0);

    flip(&view, false, cx);
    advance(cx, PANEL / 3);
    let back_part = tag_left(cx);
    assert!(
        beside < back_part && back_part < alone,
        "sliding back: {back_part:?}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(tag_left(cx), alone, "no jump at the end");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_tag_in_set_here_at_rest_draws_nothing_and_jumps_with_reduced_motion(cx: &mut TestAppContext) {
    let (view, cx) = tagged(true, cx);
    let redraws = count_redraws(&view, cx);
    advance(cx, PANEL * 2);
    assert_eq!(redraws.get(), 0);
    assert_eq!(pending_frames(cx), 0);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    let beside = tag_left(cx);
    flip(&view, false, cx);
    assert!(tag_left(cx) > beside, "gone at once");
    assert_eq!(pending_frames(cx), 0);
}

/// What the way back shows of itself, with the room before it: the line's end less the tag's.
fn back_width(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| px(400.) - window.find("lang-tag").bounds().right())
}

#[gpui_kit::test]
fn the_way_back_of_a_tagged_set_here_grows_in_steps_to_its_width(cx: &mut TestAppContext) {
    let (view, cx) = tagged(true, cx);
    let whole = back_width(cx);
    assert!(whole > px(40.), "a real width: {whole:?}");

    flip(&view, false, cx);
    advance(cx, PANEL * 2);
    flip(&view, true, cx);
    let step = std::time::Duration::from_millis(16);
    let mut seen = vec![back_width(cx)];
    for _ in 0..(PANEL.as_millis() as u64 / 16 + 4) {
        advance(cx, step);
        seen.push(back_width(cx));
    }
    let share = whole / 4.;
    for pair in seen.windows(2) {
        assert!(
            pair[0] <= pair[1] && pair[1] - pair[0] <= share,
            "grows in steps, never jumps: {seen:?}"
        );
    }
    assert!(
        seen.iter().any(|w| *w > px(2.) && *w < whole - px(2.)),
        "takes in-between values: {seen:?}"
    );
    assert_eq!(*seen.last().unwrap(), whole, "and ends at its width");

    flip(&view, false, cx);
    let mut seen = vec![back_width(cx)];
    for _ in 0..(PANEL.as_millis() as u64 / 16 + 4) {
        advance(cx, step);
        seen.push(back_width(cx));
    }
    for pair in seen.windows(2) {
        assert!(
            pair[1] <= pair[0] && pair[0] - pair[1] <= share,
            "shrinks in steps, never jumps: {seen:?}"
        );
    }
    assert!(
        seen.iter().any(|w| *w > px(2.) && *w < whole - px(2.)),
        "takes in-between values: {seen:?}"
    );
}
