//! A `ScrollArea`: rows that grow up to a maximum height, then scroll inside it with a bar, on
//! GPUI's test platform.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{Item, Listing, ScrollArea};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, Modifiers, ParentElement, Render,
    ScrollDelta, ScrollEvent, ScrollHandle, Styled, TestAppContext, TestSupportExt as _,
    TouchPhase, VisualTestContext, Window, div, point, px,
};

const ROW: f32 = 24.;
const MAX: f32 = 4. * ROW;

struct Host {
    rows: Vec<String>,
    /// The rows drawn as they are, not as a `Listing`'s items that unfold.
    plain: bool,
    list: Listing<String>,
    scroll: ScrollHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        self.list.sync(
            self.rows.iter().map(|row| (row.clone(), row.clone())),
            now,
            cx.reduce_motion(),
        );
        let rows: Vec<_> = match self.plain {
            true => self
                .rows
                .iter()
                .map(|row| div().h(px(ROW)).child(row.clone()).into_any_element())
                .collect(),
            false => self
                .list
                .rows()
                .map(|row| {
                    Item::new(
                        format!("item-{}", row.key),
                        row.placement,
                        div().h(px(ROW)).child(row.value.clone()),
                    )
                    .into_any_element()
                })
                .collect(),
        };
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .child(
                ScrollArea::new("area", &self.scroll, px(MAX))
                    .fading(gpui_kit::white())
                    .children(rows),
            )
            .child(div().id("after").h(px(20.)).test_support())
    }
}

fn names(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("row {n}")).collect()
}

fn host(count: usize, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        rows: names(count),
        plain: false,
        list: Listing::default(),
        scroll: ScrollHandle::new(),
    });
    cx.update(|window, cx| window.render_frame(cx));
    // The rows arrive staggered: the last one has unfolded after the stagger and a fold.
    advance(cx, PANEL * 4);
    (view, cx)
}

fn set(view: &Entity<Host>, count: usize, cx: &mut VisualTestContext) {
    view.update(cx, |this, cx| {
        this.rows = names(count);
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn height(id: &str, cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| f32::from(window.find(id.to_owned()).bounds().size.height))
}

/// How far the bar was drawn shown on the last frame, 0 when it was not drawn.
fn shown() -> f32 {
    gpui_design_system::seen::seen("area-scrollbar").unwrap_or(0.0)
}

/// The bar's values over `frames` frames of 16 ms.
fn frames_of_bar(frames: usize, cx: &mut VisualTestContext) -> Vec<f32> {
    (0..frames)
        .map(|_| {
            advance(cx, Duration::from_millis(16));
            shown()
        })
        .collect()
}

fn bar(cx: &mut VisualTestContext) -> Option<f32> {
    cx.update(|window, _| window.try_find("area-scrollbar").is_some())
        .then(|| gpui_design_system::seen::seen("area-scrollbar").unwrap_or(0.0))
}

#[gpui_kit::test]
fn rows_under_the_maximum_take_their_own_height_with_no_bar(cx: &mut TestAppContext) {
    let (_, cx) = host(2, cx);
    assert_eq!(height("area", cx), 2. * ROW, "no empty space");
    assert_eq!(bar(cx), None, "no bar");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn rows_past_the_maximum_scroll_inside_it_with_a_bar(cx: &mut TestAppContext) {
    let (view, cx) = host(8, cx);
    assert_eq!(height("area", cx), MAX, "it stops at the maximum");
    assert_eq!(
        cx.update(|window, _| f32::from(window.find("after").bounds().origin.y)),
        MAX,
        "what is under it stays in sight"
    );
    assert_eq!(bar(cx), Some(1.0), "a bar says it scrolls");
    // The bar shows half the rows: half the area's height, at its top.
    let thumb = cx.update(|window, _| window.find("area-scrollbar").bounds());
    assert_eq!(f32::from(thumb.size.height), MAX / 2.);
    assert_eq!(f32::from(thumb.origin.y), 0.);

    // Scrolled to the end, the bar is at the bottom.
    view.update(cx, |this, cx| {
        this.scroll.set_offset(point(px(0.), px(-4. * ROW)));
        cx.notify();
    });
    advance(cx, HOVER);
    let thumb = cx.update(|window, _| window.find("area-scrollbar").bounds());
    assert_eq!(f32::from(thumb.origin.y), MAX / 2.);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_bar_fades_in_when_the_rows_outgrow_the_area(cx: &mut TestAppContext) {
    let (view, cx) = host(4, cx);
    assert_eq!(bar(cx), None);

    set(&view, 6, cx);
    let mut seen = Vec::new();
    for _ in 0..60 {
        advance(cx, Duration::from_millis(16));
        let growing = height("area", cx);
        assert!(
            4. * ROW <= growing && growing <= MAX,
            "the area never grows past its maximum: {growing}"
        );
        seen.push(shown());
    }
    assert!(
        seen.iter().any(|&t| 0.0 < t && t < 1.0),
        "the bar fades in, it does not appear: {seen:?}"
    );
    assert!(
        seen.windows(2).all(|pair| pair[0] <= pair[1]),
        "it only fades in: {seen:?}"
    );
    assert_eq!(height("area", cx), MAX);
    assert_eq!(bar(cx), Some(1.0));
    assert_eq!(pending_frames(cx), 0);

    set(&view, 2, cx);
    let seen = frames_of_bar(60, cx);
    assert!(
        seen.iter().any(|&t| 0.0 < t && t < 1.0),
        "the bar fades out, it does not vanish: {seen:?}"
    );
    assert!(
        seen.windows(2).all(|pair| pair[0] >= pair[1]),
        "it only fades out: {seen:?}"
    );
    assert_eq!(height("area", cx), 2. * ROW, "it shrinks with its rows");
    assert_eq!(bar(cx), None, "the bar faded out and is gone");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn an_area_that_opens_overflowing_fades_its_bar_in(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(move |_, _| Host {
        rows: names(8),
        plain: true,
        list: Listing::default(),
        scroll: ScrollHandle::new(),
    });
    // Its first frame has no layout to follow yet: the area is at its maximum at once, the bar
    // not drawn.
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(height("area", cx), MAX);
    assert_eq!(bar(cx), None, "the first frame follows no layout");
    let seen = frames_of_bar(30, cx);
    assert!(
        seen.iter().any(|&t| 0.0 < t && t < 1.0),
        "then the bar fades in from what the layout measured: {seen:?}"
    );
    assert_eq!(bar(cx), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_wheel_scrolls_the_area_and_the_bar_follows(cx: &mut TestAppContext) {
    let (view, cx) = host(8, cx);
    let at = cx.update(|window, _| window.find("area").bounds().center());
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-2. * ROW))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
    advance(cx, HOVER);
    assert_eq!(
        view.read_with(cx, |this, _| f32::from(this.scroll.offset().y)),
        -2. * ROW,
        "the wheel scrolled the rows"
    );
    // Two rows of four hidden: the bar is halfway down the room it has.
    let thumb = cx.update(|window, _| window.find("area-scrollbar").bounds());
    assert_eq!(f32::from(thumb.origin.y), MAX / 4.);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_bar_jumps_with_reduced_motion(cx: &mut TestAppContext) {
    let (view, cx) = host(2, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    set(&view, 8, cx);
    advance(cx, HOVER / 4);
    assert_eq!(bar(cx), Some(1.0));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn nothing_is_redrawn_at_rest(cx: &mut TestAppContext) {
    let (_, cx) = host(8, cx);
    advance(cx, PANEL * 4);
    assert_eq!(pending_frames(cx), 0);
}

/// How far the top and the bottom edge fade.
fn edges() -> (f32, f32) {
    let edge = |name: &str| gpui_design_system::seen::seen(format!("area-{name}"));
    (
        edge("edge-top").unwrap_or(0.),
        edge("edge-bottom").unwrap_or(0.),
    )
}

#[gpui_kit::test]
fn the_edge_that_hides_rows_fades_and_the_other_does_not(cx: &mut TestAppContext) {
    let (view, cx) = host(8, cx);
    assert_eq!(edges(), (0., 1.), "at the top, more is under");
    let (area, edge) = cx.update(|window, _| {
        (
            window.find("area").bounds(),
            window.find("area-edge-bottom").bounds(),
        )
    });
    assert_eq!(
        (edge.bottom(), edge.size.width),
        (area.bottom(), area.size.width)
    );

    for (by, faded) in [
        (-4., (0.25, 1.)),
        (-2. * ROW, (1., 1.)),
        (-4. * ROW, (1., 0.)),
    ] {
        view.update(cx, |this, cx| {
            this.scroll.set_offset(point(px(0.), px(by)));
            cx.notify();
        });
        advance(cx, HOVER);
        assert_eq!(edges(), faded, "scrolled by {by}");
        assert_eq!(pending_frames(cx), 0);
    }
    assert!(
        cx.update(|window, _| window.try_find("area-edge-bottom").is_none()),
        "nothing over the last row at the end"
    );
}

#[gpui_kit::test]
fn rows_that_fit_fade_at_no_edge(cx: &mut TestAppContext) {
    let (_, cx) = host(3, cx);
    assert_eq!(edges(), (0., 0.));
    assert_eq!(pending_frames(cx), 0);
}
