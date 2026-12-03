//! A `ScrollArea`: rows that grow up to a maximum height, then scroll inside it with a bar, on
//! GPUI's test platform.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{Item, Listing, ScrollArea};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div, point, px,
};

const ROW: f32 = 24.;
const MAX: f32 = 4. * ROW;

struct Host {
    rows: Vec<String>,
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
        let rows: Vec<_> = self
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
            .collect();
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .child(ScrollArea::new("area", &self.scroll, px(MAX)).children(rows))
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
    advance(cx, PANEL / 3);
    let growing = height("area", cx);
    assert!(
        4. * ROW <= growing && growing <= MAX,
        "the area never grows past its maximum: {growing}"
    );
    advance(cx, PANEL * 2);
    assert_eq!(height("area", cx), MAX);
    assert_eq!(bar(cx), Some(1.0));
    assert_eq!(pending_frames(cx), 0);

    set(&view, 2, cx);
    advance(cx, PANEL * 2);
    assert_eq!(height("area", cx), 2. * ROW, "it shrinks with its rows");
    advance(cx, HOVER * 2);
    assert_eq!(bar(cx), None, "the bar faded out and is gone");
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
