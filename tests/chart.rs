//! `Chart` and `ChartTable`: bars or lines drawn from a few named series over the same labels, on
//! GPUI's test platform. The chart draws in, answers the pointer, and says its series in a legend;
//! the table is the same data as text.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{COVER, HOVER, PANEL};
use gpui_design_system::{Chart, ChartData, ChartTable, Series, palette};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    div, px,
};
use std::time::Duration;

/// Longer than a chart takes to draw its data in.
const DRAWN_IN: Duration = Duration::from_millis(COVER.as_millis() as u64 * 2);

#[derive(Clone, Copy)]
enum Shown {
    Bar,
    Line,
    Table,
}

struct Host(Shown);

fn data() -> ChartData {
    ChartData::new(
        ["Mon", "Tue", "Wed"],
        vec![
            Series::new("Builds", [3.0, 7.5, 5.0]),
            Series::new("Failures", [1.0, 0.0, 2.0]),
        ],
    )
    .unit("runs")
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = match self.0 {
            Shown::Bar => Chart::bar("ch", data()).into_any_element(),
            Shown::Line => Chart::line("ch", data()).into_any_element(),
            Shown::Table => ChartTable::new("tb", data()).into_any_element(),
        };
        div().w(px(600.)).child(shown)
    }
}

fn host(shown: Shown, cx: &mut TestAppContext) -> &mut VisualTestContext {
    init(cx);
    let (_, cx) = cx.add_window_view(move |_, _| Host(shown));
    cx.run_until_parked();
    cx
}

fn present(cx: &mut VisualTestContext, id: &str) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn label(cx: &mut VisualTestContext, id: &str) -> String {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).label().unwrap_or_default().to_owned())
}

fn hover_plot(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.hover("ch-plot", cx));
}

#[gpui_kit::test]
fn a_bar_chart_draws_its_series_and_names_it_in_its_legend(cx: &mut TestAppContext) {
    let cx = host(Shown::Bar, cx);

    assert!(present(cx, "ch-plot"), "the chart is drawn");
    let height = cx.update(|window, _| f32::from(window.find("ch-plot").bounds().size.height));
    assert!(height > 100.0, "the chart has room: {height}");
    assert_eq!(label(cx, "ch-legend-0"), "Builds");
    assert!(
        !present(cx, "ch-legend-1"),
        "a bar chart draws one series, the first"
    );
}

#[gpui_kit::test]
fn a_line_chart_draws_each_series_and_names_each_in_its_legend(cx: &mut TestAppContext) {
    let cx = host(Shown::Line, cx);

    assert!(present(cx, "ch-plot"));
    assert_eq!(label(cx, "ch-legend-0"), "Builds");
    assert_eq!(label(cx, "ch-legend-1"), "Failures");
}

#[gpui_kit::test]
fn a_chart_draws_its_data_in_then_nothing_moves_at_rest(cx: &mut TestAppContext) {
    let cx = host(Shown::Line, cx);

    advance(cx, COVER / 2);
    assert!(
        pending_frames(cx) > 0,
        "the data draws in over the kit's COVER"
    );
    advance(cx, COVER);
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn with_reduced_motion_a_chart_is_drawn_at_once(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_, cx) = cx.add_window_view(move |_, _| Host(Shown::Bar));
    cx.run_until_parked();
    advance(cx, PANEL / 4);

    assert_eq!(pending_frames(cx), 0, "nothing draws in");
}

#[gpui_kit::test]
fn a_pointer_over_a_chart_moves_its_hover_then_it_rests(cx: &mut TestAppContext) {
    let cx = host(Shown::Bar, cx);
    advance(cx, DRAWN_IN);

    hover_plot(cx);
    advance(cx, Duration::from_millis(16));
    assert!(pending_frames(cx) > 0, "the hover fades in");
    advance(cx, HOVER * 4);
    assert_eq!(pending_frames(cx), 0, "and rests");
}

#[gpui_kit::test]
fn a_chart_draws_in_the_palette_s_colours(cx: &mut TestAppContext) {
    let cx = host(Shown::Line, cx);

    let (drawn, p) = cx.update(|_, cx| (gpui_design_system::chart::drawn_in(cx), palette(cx)));
    assert_eq!(drawn.grid, p.line, "the grid is the palette's line");
    assert_eq!(drawn.ink, p.mute, "the axes are its quiet ink");
    assert_eq!(drawn.text, p.text, "the tooltip reads in its text");
}

#[gpui_kit::test]
fn a_table_lists_each_label_with_each_series_value(cx: &mut TestAppContext) {
    let cx = host(Shown::Table, cx);

    assert_eq!(label(cx, "tb-cell-0-1"), "Builds (runs)");
    assert_eq!(label(cx, "tb-cell-0-2"), "Failures (runs)");
    assert_eq!(label(cx, "tb-cell-2-0"), "Tue");
    assert_eq!(label(cx, "tb-cell-2-1"), "7.5");
    assert_eq!(label(cx, "tb-cell-3-2"), "2");
}

#[test]
fn the_table_as_text_is_one_line_per_label_split_by_tabs() {
    assert_eq!(
        data().text(),
        "\tBuilds (runs)\tFailures (runs)\nMon\t3\t1\nTue\t7.5\t0\nWed\t5\t2\n"
    );
}
