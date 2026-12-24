//! A `ScrollStrip`: tiles on one line that scroll sideways, on GPUI's test platform.

mod common;

use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{ScrollStrip, StripHandle, fade};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Render, ScrollDelta,
    ScrollHandle, StatefulInteractiveElement as _, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, point, px,
};

const TILE: f32 = 50.;
const HEIGHT: f32 = 40.;
const WIDTH: f32 = 300.;
/// What stays in sight beside a revealed tile.
const BESIDE: f32 = 16.;

struct Host {
    tiles: usize,
    /// The last tile unfolds from no width once this is set.
    unfolded: Option<bool>,
    reveal: Option<(u64, usize)>,
    /// Not drawn while it is set.
    gone: bool,
    /// Inside a page that scrolls up and down.
    page: Option<ScrollHandle>,
    handle: StripHandle,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let last = self.unfolded.map_or(1.0, |unfolded| {
            fade("unfolding", unfolded, PANEL, window, cx)
        });
        let mut strip = ScrollStrip::new("strip", &self.handle);
        if let Some((request, index)) = self.reveal {
            strip = strip.reveal(request, index);
        }
        let count = self.tiles;
        let strip = strip.children((0..count).map(|n| {
            let part = if n + 1 == count { last } else { 1.0 };
            div()
                .id(("tile", n))
                .flex_none()
                .w(px(TILE * part))
                .h(px(HEIGHT))
                .test_support()
        }));
        let column = div()
            .id("page")
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .when(!self.gone, |d| d.child(strip))
            .child(div().id("after").h(px(20.)).flex_none().test_support());
        match &self.page {
            Some(page) => column
                .h(px(200.))
                .overflow_y_scroll()
                .track_scroll(page)
                .child(div().h(px(600.)).flex_none()),
            None => column,
        }
    }
}

fn host(tiles: usize, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        tiles,
        unfolded: None,
        reveal: None,
        gone: false,
        page: None,
        handle: StripHandle::default(),
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL);
    (view, cx)
}

fn change(
    view: &Entity<Host>,
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut Host) + 'static,
) {
    view.update(cx, |host, cx| {
        change(host);
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
}

/// How far the strip is scrolled.
fn scrolled(view: &Entity<Host>, cx: &mut VisualTestContext) -> f32 {
    view.read_with(cx, |host, _| -f32::from(host.handle.scroll().offset().x))
}

/// How far it is scrolled over `frames` frames of 16 ms.
fn glide(view: &Entity<Host>, frames: usize, cx: &mut VisualTestContext) -> Vec<f32> {
    (0..frames)
        .map(|_| {
            advance(cx, Duration::from_millis(16));
            scrolled(view, cx)
        })
        .collect()
}

fn bar(cx: &mut VisualTestContext) -> Option<f32> {
    cx.update(|window, _| window.try_find("strip-scrollbar").is_some())
        .then(|| gpui_design_system::seen::seen("strip-scrollbar").unwrap_or(0.0))
}

/// How far the strip scrolls to show tile `n` from its start.
fn to_show(n: usize) -> f32 {
    (n + 1) as f32 * TILE + BESIDE - WIDTH
}

#[gpui_kit::test]
fn twenty_tiles_are_as_tall_as_one(cx: &mut TestAppContext) {
    let (view, cx) = host(1, cx);
    let after = |cx: &mut VisualTestContext| {
        cx.update(|window, _| f32::from(window.find("after").bounds().origin.y))
    };
    assert_eq!(after(cx), HEIGHT);
    assert_eq!(bar(cx), None, "one tile fits: no bar");

    change(&view, cx, |host| host.tiles = 20);
    for _ in 0..30 {
        advance(cx, Duration::from_millis(16));
        assert_eq!(after(cx), HEIGHT, "not a pixel taller, its bar included");
    }
    assert_eq!(bar(cx), Some(1.0));
    let strip = cx.update(|window, _| window.find("strip").bounds());
    assert_eq!(f32::from(strip.size.width), WIDTH, "nor wider");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_wheel_scrolls_it_sideways_and_the_bar_follows(cx: &mut TestAppContext) {
    let (view, cx) = host(12, cx);
    // A mouse's wheel turns up and down only.
    cx.update(|window, cx| {
        window.scroll("strip", ScrollDelta::Pixels(point(px(0.), px(-150.))), cx)
    });
    advance(cx, HOVER);
    assert_eq!(scrolled(&view, cx), 150.);
    // Half of the 600 is shown and half of the rest is behind: the bar is in the middle.
    let thumb = cx.update(|window, _| window.find("strip-scrollbar").bounds());
    assert_eq!(f32::from(thumb.size.width), WIDTH / 2.);
    assert_eq!(f32::from(thumb.origin.x), WIDTH / 4.);
    assert_eq!(f32::from(thumb.bottom()), HEIGHT, "along its bottom");

    // A trackpad's sideways scroll reaches the last tile.
    cx.update(|window, cx| {
        window.scroll("strip", ScrollDelta::Pixels(point(px(-900.), px(0.))), cx)
    });
    advance(cx, HOVER);
    let last = cx.update(|window, _| window.find(("tile", 11usize)).bounds());
    assert_eq!(f32::from(last.right()), WIDTH);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_revealed_tile_glides_into_sight_once_per_request(cx: &mut TestAppContext) {
    let (view, cx) = host(20, cx);
    change(&view, cx, |host| host.reveal = Some((1, 9)));
    let seen = glide(&view, 40, cx);
    assert!(
        seen.iter().any(|&x| 0. < x && x < to_show(9) - 1.),
        "it glides, it does not jump: {seen:?}"
    );
    assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "{seen:?}");
    assert_eq!(
        scrolled(&view, cx),
        to_show(9),
        "its neighbour shows a little"
    );
    assert_eq!(pending_frames(cx), 0);

    // The same request again moves nothing; a new one for a tile in sight neither.
    change(&view, cx, |host| host.reveal = Some((1, 19)));
    advance(cx, PANEL * 2);
    assert_eq!(scrolled(&view, cx), to_show(9));
    change(&view, cx, |host| host.reveal = Some((2, 8)));
    advance(cx, PANEL * 2);
    assert_eq!(scrolled(&view, cx), to_show(9));

    // Backwards, to the very start.
    change(&view, cx, |host| host.reveal = Some((3, 0)));
    advance(cx, PANEL * 2);
    assert_eq!(scrolled(&view, cx), 0.);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_tile_that_unfolds_is_followed_to_its_end(cx: &mut TestAppContext) {
    let (view, cx) = host(10, cx);
    change(&view, cx, |host| {
        host.tiles = 11;
        host.unfolded = Some(false);
    });
    change(&view, cx, |host| {
        host.unfolded = Some(true);
        host.reveal = Some((1, 10));
    });
    advance(cx, PANEL * 2);
    let last = cx.update(|window, _| window.find(("tile", 10usize)).bounds());
    assert_eq!(f32::from(last.size.width), TILE);
    assert_eq!(f32::from(last.right()), WIDTH, "whole and in sight");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_tile_that_unfolds_is_followed_when_a_frame_is_slow_to_come(cx: &mut TestAppContext) {
    let (view, cx) = host(10, cx);
    change(&view, cx, |host| {
        host.tiles = 11;
        host.unfolded = Some(false);
    });
    change(&view, cx, |host| {
        host.unfolded = Some(true);
        host.reveal = Some((1, 10));
    });
    // Several frames before any time passes, then one after both motions are over: it is drawn
    // from a layout where the tile had no width yet.
    for _ in 0..3 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
    cx.executor().advance_clock(PANEL * 2);
    advance(cx, PANEL);
    let last = cx.update(|window, _| window.find(("tile", 10usize)).bounds());
    assert_eq!(f32::from(last.size.width), TILE);
    assert_eq!(f32::from(last.right()), WIDTH, "whole and in sight");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_scroll_of_the_user_s_stops_the_glide(cx: &mut TestAppContext) {
    let (view, cx) = host(20, cx);
    change(&view, cx, |host| host.reveal = Some((1, 19)));
    advance(cx, PANEL / 3);
    cx.update(|window, cx| window.scroll("strip", ScrollDelta::Pixels(point(px(0.), px(60.))), cx));
    let here = scrolled(&view, cx);
    assert!(here < to_show(18), "still on its way: {here}");
    advance(cx, PANEL * 2);
    assert_eq!(scrolled(&view, cx), here, "it stays where the user put it");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_bar_fades_in_and_out(cx: &mut TestAppContext) {
    let (view, cx) = host(2, cx);
    for (tiles, shown) in [(12, Some(1.0)), (2, None)] {
        change(&view, cx, move |host| host.tiles = tiles);
        let mut seen = Vec::new();
        for _ in 0..30 {
            advance(cx, Duration::from_millis(16));
            seen.extend(bar(cx));
        }
        assert!(
            seen.iter().any(|&t| 0.0 < t && t < 1.0),
            "it fades: {seen:?}"
        );
        assert_eq!(bar(cx), shown);
        assert_eq!(pending_frames(cx), 0);
    }
}

#[gpui_kit::test]
fn a_reveal_jumps_with_reduced_motion(cx: &mut TestAppContext) {
    let (view, cx) = host(20, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    change(&view, cx, |host| host.reveal = Some((1, 19)));
    assert_eq!(scrolled(&view, cx), 20. * TILE - WIDTH);
    advance(cx, Duration::from_millis(64));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_strip_gone_then_drawn_again_stays_where_it_was(cx: &mut TestAppContext) {
    let (view, cx) = host(20, cx);
    change(&view, cx, |host| host.reveal = Some((1, 19)));
    advance(cx, PANEL * 2);
    // Scrolled back to the start by the user, then the strip leaves the screen for a while.
    wheel(0., 5000., cx);
    assert_eq!(scrolled(&view, cx), 0.);
    change(&view, cx, |host| host.gone = true);
    advance(cx, PANEL);
    assert!(cx.update(|window, _| window.try_find("strip").is_none()));

    change(&view, cx, |host| host.gone = false);
    let seen = glide(&view, 40, cx);
    assert!(seen.iter().all(|&x| x == 0.), "no second glide: {seen:?}");
    // A new request still glides.
    change(&view, cx, |host| host.reveal = Some((2, 19)));
    advance(cx, PANEL * 2);
    assert_eq!(scrolled(&view, cx), 20. * TILE - WIDTH);
    assert_eq!(pending_frames(cx), 0);
}

/// A turn of the wheel over the strip.
fn wheel(x: f32, y: f32, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.scroll("strip", ScrollDelta::Pixels(point(px(x), px(y))), cx));
    advance(cx, Duration::from_millis(32));
}

#[gpui_kit::test]
fn the_wheel_moves_the_strip_or_what_is_behind_never_both(cx: &mut TestAppContext) {
    let (view, cx) = host(8, cx);
    let page = ScrollHandle::new();
    let behind = page.clone();
    change(&view, cx, move |host| host.page = Some(page));
    advance(cx, PANEL);
    let behind = move || -f32::from(behind.offset().y);

    // The strip has 100 to go: it takes the wheel, the one that brings it to its end included.
    wheel(0., -60., cx);
    assert_eq!((scrolled(&view, cx), behind()), (60., 0.));
    wheel(0., -60., cx);
    assert_eq!((scrolled(&view, cx), behind()), (100., 0.));
    // At its end the wheel is the page's.
    wheel(0., -10., cx);
    assert_eq!((scrolled(&view, cx), behind()), (100., 10.));
    // Back: the strip first, to its start, then the page.
    wheel(0., 100., cx);
    assert_eq!((scrolled(&view, cx), behind()), (0., 10.));
    wheel(0., 10., cx);
    assert_eq!((scrolled(&view, cx), behind()), (0., 0.));

    // A sideways push never moves the page, at the end either.
    wheel(-100., 0., cx);
    wheel(-30., 0., cx);
    assert_eq!((scrolled(&view, cx), behind()), (100., 0.));
}

#[gpui_kit::test]
fn a_strip_that_fits_leaves_the_wheel_to_what_is_behind(cx: &mut TestAppContext) {
    let (view, cx) = host(2, cx);
    let page = ScrollHandle::new();
    let behind = page.clone();
    change(&view, cx, move |host| host.page = Some(page));
    advance(cx, PANEL);
    wheel(0., -10., cx);
    assert_eq!(scrolled(&view, cx), 0.);
    assert_eq!(f32::from(behind.offset().y), -10.);
}
