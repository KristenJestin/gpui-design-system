//! `KeyList`: the keys move the chosen row, a ring says where they go while the keyboard is on the
//! list, and the chosen row is brought into sight.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{KeyList, ListRow, seen};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, ScrollHandle, Styled, TestAppContext, VisualTestContext, Window,
    div, px,
};

const ROWS: usize = 30;

struct Host {
    chosen: Option<usize>,
    told: Vec<usize>,
    scroll: ScrollHandle,
    before: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let rows = (0..ROWS).map(|n| {
            let this = this.clone();
            ListRow::new(("message", n), format!("Message {n}"))
                .selected(self.chosen == Some(n))
                .on_click(move |_, _, cx| {
                    this.update(cx, |host, cx| {
                        host.chosen = Some(n);
                        cx.notify();
                    })
                    .ok();
                })
        });
        let chosen = this.clone();
        div()
            .w(px(400.))
            .child(div().track_focus(&self.before))
            .child(
                KeyList::new("inbox", "Messages", &self.scroll, px(200.))
                    .chosen(self.chosen)
                    .on_choose(move |index, _, cx| {
                        chosen
                            .update(cx, |host, cx| {
                                host.chosen = Some(index);
                                host.told.push(index);
                                cx.notify();
                            })
                            .ok();
                    })
                    .children(rows),
            )
    }
}

fn host(chosen: Option<usize>, cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            chosen,
            told: Vec::new(),
            scroll: ScrollHandle::new(),
            before: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2);
    (built.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
    advance(cx, PANEL * 2);
}

fn chosen(view: &Entity<Host>, cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| view.read(cx).chosen.expect("a chosen row"))
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

/// Whether the ring of the chosen row `n` is inside the list's frame.
fn in_sight(n: usize, cx: &mut VisualTestContext) {
    let ring = bounds(&format!("inbox-ring-{n}"), cx);
    let list = bounds("inbox", cx);
    assert!(
        ring.top() >= list.top() - px(1.) && ring.bottom() <= list.bottom() + px(1.),
        "{ring:?} in {list:?}"
    );
}

#[gpui_kit::test]
fn the_list_is_one_stop_and_the_arrows_home_and_end_move_the_choice(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(0), cx);
    press("tab", cx);
    for key in ["up", "down", "down", "up", "end", "down", "home"] {
        press(key, cx);
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).told, [1, 2, 1, ROWS - 1, 0]));
}

#[gpui_kit::test]
fn page_up_and_down_move_the_choice_by_a_view(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(0), cx);
    press("tab", cx);
    press("pagedown", cx);
    let first = chosen(&view, cx);
    assert!(first > 1 && first < 10, "a view of rows: {first}");
    in_sight(first, cx);
    press("pagedown", cx);
    assert!(chosen(&view, cx) > first);
    press("pageup", cx);
    assert_eq!(chosen(&view, cx), first);
    press("pageup", cx);
    assert_eq!(chosen(&view, cx), 0);
}

#[gpui_kit::test]
fn the_chosen_row_is_brought_into_sight(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(0), cx);
    press("tab", cx);
    press("end", cx);
    in_sight(ROWS - 1, cx);
    press("home", cx);
    in_sight(0, cx);
    assert_eq!(chosen(&view, cx), 0);
    assert_eq!(pending_frames(cx), 0, "it stopped once it was there");
}

#[gpui_kit::test]
fn the_ring_is_round_the_chosen_row_only_for_the_keyboard(cx: &mut TestAppContext) {
    let (_, cx) = host(Some(0), cx);
    cx.update(|window, cx| window.click(("message", 2usize), cx));
    frame(cx);
    advance(cx, HOVER * 2);
    assert!(!there("inbox-ring-2", cx), "the pointer shows none");
    press("down", cx);
    assert_eq!(seen::seen("inbox-ring-3"), Some(1.));
    assert!(there("inbox-ring-3", cx));
    assert!(!there("inbox-ring-2", cx));
}

#[gpui_kit::test]
fn with_none_chosen_the_ring_is_round_the_list_and_down_takes_the_first(cx: &mut TestAppContext) {
    let (view, cx) = host(None, cx);
    press("tab", cx);
    assert_eq!(bounds("inbox-ring", cx), bounds("inbox", cx));
    press("down", cx);
    assert_eq!(chosen(&view, cx), 0);
    assert!(!there("inbox-ring", cx));
}

#[gpui_kit::test]
fn with_reduced_motion_the_ring_and_the_scroll_jump(cx: &mut TestAppContext) {
    let (_, cx) = host(Some(0), cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.press("tab", cx));
    frame(cx);
    cx.update(|window, cx| window.press("end", cx));
    frame(cx);
    assert_eq!(seen::seen(format!("inbox-ring-{}", ROWS - 1)), Some(1.));
    // Three frames make sure the layout holds; no motion is waited for.
    advance(cx, std::time::Duration::from_millis(64));
    in_sight(ROWS - 1, cx);
}
