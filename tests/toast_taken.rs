//! The toasts stay off what an application says is taken at the bottom and at the right of its
//! window ([`keep_off`]), and follow it when it changes. On GPUI's test platform.

mod common;

use common::{advance, count_redraws, init, pending_frames};
use gpui_design_system::motion::{ENTER, PANEL};
use gpui_design_system::toast::keep_off;
use gpui_design_system::{Toast, ToastStack, toast};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

/// A window whose shell says, as it is drawn, what its controls take.
struct Host {
    stack: Entity<ToastStack>,
    /// What is taken at the bottom and at the right; `None`: the shell says nothing.
    taken: Option<(Pixels, Pixels)>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((bottom, right)) = self.taken {
            keep_off(bottom, right, cx);
        }
        div().size_full().relative().child(self.stack.clone())
    }
}

fn window(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        stack: cx.new(ToastStack::new),
        taken: None,
    });
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.update(|window, cx| window.render_frame(cx));
    (host, cx)
}

fn take(host: &Entity<Host>, bottom: f32, right: f32, cx: &mut VisualTestContext) {
    host.update(cx, |host, cx| {
        host.taken = Some((px(bottom), px(right)));
        cx.notify();
    });
    cx.run_until_parked();
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).bounds()
    })
}

fn say(cx: &mut VisualTestContext) {
    cx.update(|_, cx| toast(Toast::failure("The folder was not removed"), cx));
    advance(cx, ENTER * 2);
}

#[gpui_kit::test]
fn toasts_stay_off_what_is_taken(cx: &mut TestAppContext) {
    let (host, cx) = window(cx);
    say(cx);
    let free = bounds("toast-1", cx);
    take(&host, 56., 240., cx);
    advance(cx, PANEL * 2);
    let off = bounds("toast-1", cx);
    assert_eq!(off.bottom(), free.bottom() - px(56.));
    assert_eq!(off.right(), free.right() - px(240.));
    assert_eq!(off.size, free.size);

    // A toast that comes afterwards comes at that place.
    cx.update(|window, cx| window.click("toast-1-dismiss", cx));
    advance(cx, PANEL * 2);
    say(cx);
    assert_eq!(bounds("toast-2", cx), off);

    // In a small window, what is taken gives way before a toast goes out of it.
    cx.simulate_resize(size(px(420.), px(300.)));
    take(&host, 600., 600., cx);
    advance(cx, PANEL * 2);
    let small = bounds("toast-2", cx);
    assert!(
        small.left() >= px(0.)
            && small.top() >= px(0.)
            && small.right() <= px(420.)
            && small.bottom() <= px(300.),
        "{small:?} stays in the window"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn toasts_follow_a_bar_that_comes_and_goes(cx: &mut TestAppContext) {
    let (host, cx) = window(cx);
    say(cx);
    let free = bounds("toast-1", cx);
    let above = free.bottom() - px(56.);

    take(&host, 56., 0., cx);
    advance(cx, PANEL / 2);
    let on_the_way = bounds("toast-1", cx).bottom();
    assert!(
        above < on_the_way && on_the_way < free.bottom(),
        "{on_the_way:?} is between its two places"
    );
    advance(cx, PANEL);
    assert_eq!(bounds("toast-1", cx).bottom(), above);
    assert_eq!(pending_frames(cx), 0);

    take(&host, 0., 0., cx);
    advance(cx, PANEL / 2);
    let on_the_way = bounds("toast-1", cx).bottom();
    assert!(above < on_the_way && on_the_way < free.bottom());
    advance(cx, PANEL);
    assert_eq!(bounds("toast-1", cx), free);
    assert_eq!(pending_frames(cx), 0);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    take(&host, 56., 0., cx);
    assert_eq!(bounds("toast-1", cx).bottom(), above, "at once");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn nothing_taken_changes_nothing(cx: &mut TestAppContext) {
    let (host, cx) = window(cx);
    say(cx);
    let free = bounds("toast-1", cx);
    assert_eq!(free.right(), px(980.), "20 px off the right edge");

    let stack = host.read_with(cx, |host, _| host.stack.clone());
    let redraws = count_redraws(&stack, cx);
    for _ in 0..3 {
        take(&host, 0., 0., cx);
    }
    cx.update(|_, cx| keep_off(px(0.), px(0.), cx));
    cx.run_until_parked();
    assert_eq!(redraws.get(), 0, "the same value costs nothing");
    assert_eq!(bounds("toast-1", cx), free);
    assert_eq!(pending_frames(cx), 0);
}
