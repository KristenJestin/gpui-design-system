//! `Chart`: bars or lines drawn from a few named series over the same labels, with a legend
//! under them; `ChartTable`: the same data as a table, the form a screen reader and a copy read.
//!
//! The drawing is gpui-component's charts, with their motion on the kit's durations ([`install`]):
//! the data draws in over [`COVER`] the first time it is painted (at once with reduced motion),
//! and a crosshair and a tooltip follow the pointer, fading in and out over [`HOVER`]. They read
//! gpui-component's theme for their grid, axes and tooltip. When the application has none, the kit
//! makes it and keeps those few colours to its palette ([`drawn_in`]); when the application has its
//! own (it uses gpui-component's widgets), the kit sets only the series' colours and the grid in it.
//!
//! The series take a categorical sequence that starts with the primary and never names a state:
//! no green, no red, nothing that reads as done, failed or waiting.
//!
//! Ids, from the chart's `id`: `<id>-plot` (the drawing), `<id>-legend` and its entries
//! `<id>-legend-<series>`. From the table's: `<id>-cell-<row>-<column>`, the header row 0 and the
//! labels column 0.

use std::rc::Rc;

use gpui_kit::base::{PlotMotion, PlotTheme, Spring, Theme as Base, Transition};
use gpui_kit::component::chart::{AreaChart, BarChart};
use gpui_kit::component::theme::Theme as Charts;
use gpui_kit::{
    App, ElementId, Global, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::look::{Shaped as _, Side, Surface};
use crate::motion::{COVER, HOVER};
use crate::theme::{Palette, palette, radius};
use crate::tokens::{Round, curve, lasting, rounded};
use crate::typography::{FontRole, Type as _};

/// The height of the drawing.
const HEIGHT: f32 = 220.;

/// One named run of values, one per label.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: SharedString,
    pub values: Vec<f64>,
}

impl Series {
    pub fn new(name: impl Into<SharedString>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: name.into(),
            values: values.into_iter().collect(),
        }
    }
}

/// The labels along the chart, its series, and the unit of their values.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartData {
    labels: Rc<[SharedString]>,
    series: Rc<[Series]>,
    unit: Option<SharedString>,
}

impl ChartData {
    /// A value a series lacks for a label is drawn and listed as 0.
    pub fn new<L: Into<SharedString>>(
        labels: impl IntoIterator<Item = L>,
        series: impl IntoIterator<Item = Series>,
    ) -> Self {
        Self {
            labels: labels.into_iter().map(Into::into).collect(),
            series: series.into_iter().collect(),
            unit: None,
        }
    }

    /// What the values count, said in the tooltip and the table's header.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into()).filter(|unit| !unit.is_empty());
        self
    }

    fn value(&self, series: usize, at: usize) -> f64 {
        self.series[series].values.get(at).copied().unwrap_or(0.)
    }

    fn heading(&self, series: usize) -> String {
        let name = &self.series[series].name;
        match &self.unit {
            Some(unit) => format!("{name} ({unit})"),
            None => name.to_string(),
        }
    }

    /// A cell of the text: a tab or a line break inside it would split the table.
    fn cell(text: &str) -> String {
        text.replace(['\t', '\n', '\r'], " ")
    }

    fn with_unit(&self, value: f64) -> SharedString {
        match &self.unit {
            Some(unit) => format!("{value} {unit}").into(),
            None => value.to_string().into(),
        }
    }

    /// The table as text: a line per label, its cells split by tabs, a header line first.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for series in 0..self.series.len() {
            text.push('\t');
            text.push_str(&Self::cell(&self.heading(series)));
        }
        text.push('\n');
        for (at, label) in self.labels.iter().enumerate() {
            text.push_str(&Self::cell(label));
            for series in 0..self.series.len() {
                text.push('\t');
                text.push_str(&self.value(series, at).to_string());
            }
            text.push('\n');
        }
        text
    }
}

/// Gives the plots of gpui-base the kit's motion: without it, they move in no time at all.
pub(crate) fn install(cx: &mut App) {
    let curve = curve(false);
    let ease = move |t: f32| curve.at(t);
    let motion = PlotMotion::default()
        // Sub-pixel, so the pointer's spring rests once nothing visible moves.
        .with_pointer(Spring::new(lasting(HOVER)).with_epsilon(0.1))
        .with_enter(Transition::new(lasting(HOVER)).ease(ease))
        .with_exit(Transition::new(lasting(HOVER)).ease(ease))
        .with_appear(Transition::new(lasting(COVER)).ease(ease));
    Base::global_mut(cx).plot = PlotTheme::new().with_motion(motion);
}

/// The hues after the primary, in turns: sky, magenta, olive, pink, lime. Each stays clear of
/// the hue of every state of the palette (done, failed, waiting, pending, away, running) and of
/// the others.
const HUES: [f32; 5] = [200., 300., 75., 330., 105.];

/// The colour of the `index`th series: the primary, then [`HUES`], lighter on a dark palette.
pub fn colour(p: &Palette, index: usize) -> Hsla {
    let count = HUES.len() + 1;
    match index % count {
        0 => p.acc,
        at => {
            let lightness = if p.bg.l < 0.5 { 0.66 } else { 0.42 };
            gpui_kit::hsla(HUES[at - 1] / 360., 0.55, lightness, 1.)
        }
    }
}

/// The colours gpui-component's charts take from its theme, as the kit gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnIn {
    /// The grid.
    pub grid: Hsla,
    /// The axes' labels.
    pub ink: Hsla,
    /// The tooltip's text.
    pub text: Hsla,
}

/// The colours the charts are drawn in now: gpui-component's theme's, or, before any chart was
/// drawn without one, those the kit will give it.
pub fn drawn_in(cx: &App) -> DrawnIn {
    match cx.try_global::<Charts>() {
        Some(theme) => DrawnIn {
            grid: theme.chart_grid,
            ink: theme.muted_foreground,
            text: theme.foreground,
        },
        None => {
            let p = palette(cx);
            DrawnIn {
                grid: p.line,
                ink: p.mute,
                text: p.text,
            }
        }
    }
}

/// gpui-component's theme is the kit's own: it made it, the application having none.
struct Made;

impl Global for Made {}

/// Gives gpui-component's theme the palette's colours where its charts read them. A theme the kit
/// made follows the palette whole; an application's own keeps everything but the series' colours
/// and the grid. Nothing of it is carried anywhere else: what the kit draws keeps its own look.
fn keep_to(p: &Palette, cx: &mut App) {
    if !cx.has_global::<Charts>() {
        cx.set_global(Charts::default());
        cx.set_global(Made);
    }
    let made = cx.has_global::<Made>();
    let wanted = |theme: &Charts| {
        theme.chart_grid == p.line
            && theme.chart_1 == colour(p, 0)
            && (!made
                || theme.muted_foreground == p.mute
                    && theme.foreground == p.text
                    && theme.background == p.card
                    && theme.border == p.line2)
    };
    if wanted(cx.global::<Charts>()) {
        return;
    }
    let theme = cx.global_mut::<Charts>();
    theme.chart_grid = p.line;
    theme.chart_1 = colour(p, 0);
    theme.chart_2 = colour(p, 1);
    theme.chart_3 = colour(p, 2);
    theme.chart_4 = colour(p, 3);
    theme.chart_5 = colour(p, 4);
    if made {
        theme.muted_foreground = p.mute;
        theme.foreground = p.text;
        theme.background = p.card;
        theme.border = p.line2;
        theme.radius = rounded(Round::Small, radius::PILL);
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Bar,
    Line,
}

#[derive(IntoElement)]
pub struct Chart {
    id: SharedString,
    kind: Kind,
    data: ChartData,
}

impl Chart {
    /// Bars: one series, the first of `data`.
    pub fn bar(id: impl Into<SharedString>, data: ChartData) -> Self {
        Self {
            id: id.into(),
            kind: Kind::Bar,
            data,
        }
    }

    /// A line per series of `data`.
    pub fn line(id: impl Into<SharedString>, data: ChartData) -> Self {
        Self {
            id: id.into(),
            kind: Kind::Line,
            data,
        }
    }
}

impl RenderOnce for Chart {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        keep_to(&p, cx);
        let id = self.id;
        let data = Rc::new(self.data);
        let count = data.labels.len();
        let shown = match self.kind {
            Kind::Bar => data.series.len().min(1),
            Kind::Line => data.series.len(),
        };
        let plot_id = ElementId::Name(format!("{id}-plot").into());
        let drawing = match self.kind {
            Kind::Bar if shown == 1 => {
                let (labels, values) = (data.clone(), data.clone());
                let told = data.clone();
                let fill = colour(&p, 0);
                BarChart::new(0..count)
                    .id(plot_id.clone())
                    .band(move |at: &usize| labels.labels[*at].clone())
                    .value(move |at: &usize| values.value(0, *at))
                    .fill(move |_, _, _, _| fill)
                    .value_axis(true)
                    .corner_radii(rounded(Round::Small, radius::PILL))
                    .name(data.series[0].name.clone())
                    .tooltip_value(move |_, value| told.with_unit(value))
                    .into_any_element()
            }
            Kind::Bar => div().into_any_element(),
            Kind::Line => {
                let labels = data.clone();
                let told = data.clone();
                let mut chart = AreaChart::new(0..count)
                    .id(plot_id.clone())
                    .x(move |at: &usize| labels.labels[*at].clone())
                    .y_axis(true)
                    .linear()
                    .tooltip_value(move |_, _, value| told.with_unit(value));
                for series in 0..shown {
                    let values = data.clone();
                    chart = chart
                        .y(move |at: &usize| values.value(series, *at))
                        .stroke(colour(&p, series))
                        .fill(Hsla::transparent_black())
                        .name(data.series[series].name.clone());
                }
                chart.into_any_element()
            }
        };
        let legend = div()
            .id(ElementId::Name(format!("{id}-legend").into()))
            .flex()
            .flex_wrap()
            .gap(px(12.))
            .children((0..shown).map(|series| {
                let name = data.series[series].name.clone();
                div()
                    .id(ElementId::Name(format!("{id}-legend-{series}").into()))
                    .says(name.clone())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_in(FontRole::Ui, 12.)
                    .text_color(p.mute)
                    .child(div().size(px(8.)).flex_none().surface(
                        Surface::new(Round::Small.or(radius::PILL)).fill(colour(&p, series)),
                    ))
                    .child(name)
                    .test_support()
            }));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .id(plot_id)
                    .w_full()
                    .h(px(HEIGHT))
                    .child(drawing)
                    .test_support(),
            )
            .child(legend)
    }
}

/// The data of a chart as a table: its labels down the first column, a column per series.
#[derive(IntoElement)]
pub struct ChartTable {
    id: SharedString,
    data: ChartData,
}

impl ChartTable {
    pub fn new(id: impl Into<SharedString>, data: ChartData) -> Self {
        Self {
            id: id.into(),
            data,
        }
    }
}

impl RenderOnce for ChartTable {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let data = self.data;
        let columns = data.series.len() + 1;
        let cell = |row: usize, column: usize, text: SharedString| {
            let head = row == 0;
            let cell = div()
                .id(ElementId::Name(format!("{id}-cell-{row}-{column}").into()))
                .named(
                    match (row, column) {
                        (0, _) => Role::ColumnHeader,
                        (_, 0) => Role::RowHeader,
                        _ => Role::Cell,
                    },
                    text.clone(),
                )
                .flex_1()
                .min_w_0()
                .px(px(10.))
                .py(px(6.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_in(FontRole::Ui, 12.)
                .text_color(if head { p.mute } else { p.text });
            let cell = match column {
                0 => cell,
                _ => cell.flex().justify_end().mono(12.),
            };
            cell.child(text).test_support()
        };
        let row = |index: usize, cells: Vec<SharedString>| {
            let line = div()
                .id(ElementId::Name(format!("{id}-row-{index}").into()))
                .role(Role::Row)
                .w_full()
                .flex();
            let line = match index {
                0 => line.bg(p.card),
                _ => line.edge(Side::Top, p.line),
            };
            line.children(
                cells
                    .into_iter()
                    .enumerate()
                    .map(|(column, text)| cell(index, column, text)),
            )
        };
        let header = std::iter::once(SharedString::default())
            .chain((0..columns - 1).map(|series| data.heading(series).into()))
            .collect();
        let rows = data.labels.iter().enumerate().map(|(at, label)| {
            std::iter::once(label.clone())
                .chain((0..columns - 1).map(|series| data.value(series, at).to_string().into()))
                .collect()
        });
        div()
            .id(ElementId::Name(format!("{id}-table").into()))
            .role(Role::Table)
            .w_full()
            .flex()
            .flex_col()
            .child(row(0, header))
            .children(rows.enumerate().map(|(at, cells)| row(at + 1, cells)))
    }
}
