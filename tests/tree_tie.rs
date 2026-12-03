//! `tree_tie`: the connector that ties a row to its lead's runs where the application's rows put
//! their mark: the step of a level, the line under the lead's mark, the turn ending against the
//! row's own, a first row's line leaving from under its lead's mark a row up, the lines past a
//! block between the rows, and the ink it is given. Its default keeps the kit's own geometry.
//! On GPUI's test platform, measuring the drawn bounds.

mod common;

use common::init;
use gpui_design_system::seen::colour;
use gpui_design_system::{
    Tie, TieAt, tie_below_id, tie_through_id, tie_turn_id, tree_through, tree_tie, tree_tie_at,
};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, Hsla, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, hsla, px,
};

/// The height of a row, and where its connector turns into it.
const ROW: f32 = 40.;
const FIRST_LINE: f32 = 14.;

/// One row at `top`, its connector drawn over it with `at` (the kit's own when `None`), or the
/// lines past a block when `block`.
struct Rows {
    tie: Tie,
    at: Option<TieAt>,
    block: bool,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tie = match (self.block, &self.at) {
            (true, at) => tree_through(
                "row",
                &self.tie.through,
                &at.clone().unwrap_or_default(),
                cx,
            )
            .into_any_element(),
            (false, Some(at)) => {
                tree_tie_at("row", &self.tie, FIRST_LINE, 1., at, cx).into_any_element()
            }
            (false, None) => tree_tie("row", &self.tie, FIRST_LINE, 1., cx).into_any_element(),
        };
        div()
            .pt(px(100.))
            .child(div().relative().w(px(300.)).h(px(ROW)).child(tie))
    }
}

fn open<'a>(
    tie: Tie,
    at: Option<TieAt>,
    block: bool,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    init(cx);
    let (_, cx) = cx.add_window_view(move |_, _| Rows { tie, at, block });
    cx.update(|window, cx| window.render_frame(cx));
    cx
}

fn bounds(id: gpui_kit::ElementId, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

fn near(a: Pixels, b: f32) -> bool {
    (f32::from(a) - b).abs() < 0.01
}

/// A row two levels under the first, whose first level goes on past it, and with a row after it.
fn second_level() -> Tie {
    Tie {
        through: vec![true],
        last: false,
    }
}

fn ours() -> TieAt {
    TieAt {
        indent: 16.,
        line: 15.5,
        into: 12.,
        from: 0.,
        ink: None,
    }
}

#[gpui_kit::test]
fn the_default_tie_keeps_today_s_geometry(cx: &mut TestAppContext) {
    let cx = open(second_level(), None, false, cx);

    let turn = bounds(tie_turn_id("row"), cx);
    let through = bounds(tie_through_id("row", 0), cx);
    let below = bounds(tie_below_id("row"), cx);
    // Its line 14 px into a level of 24 px, the turn 4 px past the next level.
    assert!(near(through.left(), 14.), "{through:?}");
    assert!(near(turn.left(), 14. + 24.), "{turn:?}");
    assert!(near(turn.right(), 24. * 2. + 4.), "{turn:?}");
    assert!(
        near(turn.top(), 100.) && near(turn.bottom(), 100. + FIRST_LINE),
        "{turn:?}"
    );
    assert!(near(below.left(), f32::from(turn.left())) && near(below.top(), 100. + FIRST_LINE));
    assert_eq!(
        TieAt::default(),
        TieAt {
            indent: 24.,
            line: 14.,
            into: 4.,
            from: 0.,
            ink: None
        }
    );
}

#[gpui_kit::test]
fn a_tie_s_line_runs_where_the_geometry_says(cx: &mut TestAppContext) {
    let cx = open(second_level(), Some(ours()), false, cx);

    let through = bounds(tie_through_id("row", 0), cx);
    let turn = bounds(tie_turn_id("row"), cx);
    let below = bounds(tie_below_id("row"), cx);
    assert!(near(through.left(), 15.5), "level 0: {through:?}");
    assert!(near(turn.left(), 16. + 15.5), "level 1: {turn:?}");
    assert!(near(below.left(), 16. + 15.5), "level 1: {below:?}");
}

#[gpui_kit::test]
fn a_tie_s_turn_ends_where_the_geometry_says(cx: &mut TestAppContext) {
    let cx = open(second_level(), Some(ours()), false, cx);

    let turn = bounds(tie_turn_id("row"), cx);
    assert!(near(turn.right(), 16. * 2. + 12.), "{turn:?}");
}

#[gpui_kit::test]
fn a_first_child_s_turn_starts_above_its_row(cx: &mut TestAppContext) {
    let at = TieAt {
        from: 18.,
        ..ours()
    };
    let cx = open(second_level(), Some(at), false, cx);

    let turn = bounds(tie_turn_id("row"), cx);
    assert!(near(turn.top(), 100. - 18.), "{turn:?}");
    assert!(near(turn.bottom(), 100. + FIRST_LINE), "{turn:?}");
}

#[gpui_kit::test]
fn the_lines_go_on_past_a_block_between_rows(cx: &mut TestAppContext) {
    let tie = Tie {
        through: vec![true, false, true],
        last: false,
    };
    let cx = open(tie, Some(ours()), true, cx);

    let first = bounds(tie_through_id("row", 0), cx);
    let third = bounds(tie_through_id("row", 2), cx);
    assert!(near(first.left(), 15.5) && near(third.left(), 32. + 15.5));
    assert!(
        near(first.top(), 100.) && near(first.bottom(), 100. + ROW),
        "{first:?}"
    );
    cx.update(|window, _| {
        assert!(
            window.try_find(tie_through_id("row", 1)).is_none(),
            "a line that stopped"
        );
        assert!(
            window.try_find(tie_turn_id("row")).is_none(),
            "no turn past a block"
        );
    });
}

#[gpui_kit::test]
fn a_tie_is_drawn_in_the_ink_it_is_given(cx: &mut TestAppContext) {
    let ink: Hsla = hsla(0.3, 0.5, 0.5, 1.);
    let at = TieAt {
        ink: Some(ink),
        ..ours()
    };
    let cx = open(second_level(), Some(at), false, cx);
    cx.update(|window, cx| window.render_frame(cx));

    assert_eq!(colour(gpui_design_system::tie_id("row")), Some(ink));
}
