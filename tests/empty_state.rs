//! `EmptyState`: an icon, a title, up to two lines and two buttons in the middle of the room, and
//! still whole in a small one.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, MAX_STAGGER, STAGGER};
use gpui_design_system::{Button, EmptyState, Icon};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, Modifiers,
    MouseButton, ParentElement, Pixels, Render, Styled, TestAppContext, VisualTestContext, Window,
    div, point, px,
};

struct Room {
    width: f32,
    height: f32,
    made: Rc<Cell<usize>>,
}

impl Render for Room {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let made = self.made.clone();
        div().w(px(self.width)).h(px(self.height)).child(
            EmptyState::new("empty", Icon::File, "No document yet")
                .line("Write one, or bring one from a folder.")
                .line("What you write is saved as you go.")
                .action(
                    Button::primary("new", "New document")
                        .on_click(move |_, _, _| made.set(made.get() + 1)),
                )
                .action(Button::secondary("open", "Open a folder")),
        )
    }
}

fn room(
    width: f32,
    height: f32,
    reduce: bool,
    cx: &mut TestAppContext,
) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(reduce));
    let made = Rc::new(Cell::new(0));
    let seen = made.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Room {
        width,
        height,
        made: seen,
    });
    cx.update(|window, cx| window.render_frame(cx));
    (made, cx)
}

fn settle(cx: &mut VisualTestContext) {
    advance(cx, ENTER + STAGGER * MAX_STAGGER as u32);
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

#[gpui_kit::test]
fn it_stands_in_the_middle_of_its_room(cx: &mut TestAppContext) {
    let (_, cx) = room(800., 600., false, cx);
    settle(cx);
    let (icon, actions) = (bounds("empty-icon", cx), bounds("empty-actions", cx));
    let title = bounds("empty-title", cx);
    assert!((title.center().x - px(400.)).abs() <= px(1.), "{title:?}");
    let middle = (icon.top() + actions.bottom()) / 2.;
    assert!((middle - px(300.)).abs() <= px(8.), "{middle:?}");
    assert!(bounds("empty-line-0", cx).bottom() <= bounds("empty-line-1", cx).top());
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn in_a_small_room_it_starts_at_the_top_and_keeps_to_its_width(cx: &mut TestAppContext) {
    let (_, cx) = room(200., 120., false, cx);
    settle(cx);
    assert!(
        bounds("empty-icon", cx).top() >= px(0.),
        "nothing cut above"
    );
    for part in [
        "empty-title",
        "empty-line-0",
        "empty-actions",
        "new",
        "open",
    ] {
        let at = bounds(part, cx);
        assert!(
            at.left() >= px(0.) && at.right() <= px(200.),
            "{part} {at:?}"
        );
    }
}

#[gpui_kit::test]
fn its_parts_arrive_and_with_reduced_motion_are_simply_there(cx: &mut TestAppContext) {
    let (_, cx) = room(800., 600., true, cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn its_button_is_clicked(cx: &mut TestAppContext) {
    let (made, cx) = room(800., 600., true, cx);
    cx.update(|window, cx| window.click("new", cx));
    assert_eq!(made.get(), 1);
}

const WHY: &str = "Line 12 is not closed.";

struct Failed {
    is_selectable: bool,
    focus: FocusHandle,
}

impl Render for Failed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let empty = EmptyState::new("empty", Icon::Warning, "It cannot be read").line(WHY);
        let around = div().size_full().track_focus(&self.focus);
        around.child(match self.is_selectable {
            true => empty.selectable(),
            false => empty,
        })
    }
}

/// What is on the clipboard once the line was dragged over and copied.
fn copied(is_selectable: bool, cx: &mut TestAppContext) -> Option<String> {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        // The keys are for something of the page.
        window.focus(&focus, cx);
        let failed = cx.new(|_| Failed {
            is_selectable,
            focus,
        });
        Root::new(failed, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    let line = bounds("empty-line-0", cx);
    let (from, to) = (
        point(line.left() + px(1.), line.center().y),
        point(line.right() - px(1.), line.center().y),
    );
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.render_frame(cx));
    cx.simulate_keystrokes("ctrl-c");
    cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[gpui_kit::test]
fn its_lines_are_selected_and_copied_when_it_says_so(cx: &mut TestAppContext) {
    assert_eq!(copied(true, cx).as_deref(), Some(WHY));
}

#[gpui_kit::test]
fn its_lines_are_not_selected_unless_it_says_so(cx: &mut TestAppContext) {
    assert_eq!(copied(false, cx), None);
}

#[test]
#[should_panic(expected = "at most two lines")]
fn it_refuses_a_third_line() {
    let _ = EmptyState::new("empty", Icon::File, "Nothing")
        .line("One")
        .line("Two")
        .line("Three");
}

#[test]
#[should_panic(expected = "at most two actions")]
fn it_refuses_a_third_action() {
    let _ = EmptyState::new("empty", Icon::File, "Nothing")
        .action(Button::quiet("a", "One"))
        .action(Button::quiet("b", "Two"))
        .action(Button::quiet("c", "Three"));
}
