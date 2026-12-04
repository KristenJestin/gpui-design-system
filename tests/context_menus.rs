//! A row's menu as a context menu, on GPUI's test platform: a tree row or a group's heading given
//! a menu draws no button for it, on hover or otherwise; a right click opens it at the pointer,
//! the Menu key or Shift+F10 on the focused row below the row; it closes as any menu does.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init};
use gpui_design_system::motion::{ENTER, HOVER, PANEL};
use gpui_design_system::seen;
use gpui_design_system::{Icon, Menu, ReorderGroup, Reorderable, TreeRow};
use gpui_kit::test::{ClickOptions, TestWindowExt};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Render, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, point, px, size,
};

type Picked = Rc<RefCell<Vec<&'static str>>>;

struct Host {
    row: Entity<Menu>,
    group: Entity<Menu>,
    /// Where the focus is before a menu opens: a field of the page, say.
    elsewhere: gpui_kit::FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.))
            .flex()
            .flex_col()
            .w(px(300.))
            .child(TreeRow::new("row", "A row").menu(self.row.clone()))
            .child(
                Reorderable::new("list")
                    .group(ReorderGroup::new("g", "Group").menu(self.group.clone())),
            )
            .child(
                div()
                    .id("elsewhere")
                    .h(px(20.))
                    .test_support()
                    .track_focus(&self.elsewhere),
            )
    }
}

fn menu(id: &'static str, picked: &Picked, cx: &mut Context<Menu>) -> Menu {
    let (rename, remove) = (picked.clone(), picked.clone());
    Menu::new(id, "Row actions", cx)
        .context()
        .entry(
            format!("{id}-rename"),
            "Rename…",
            Some(Icon::Edit),
            move |_, _| rename.borrow_mut().push("rename"),
        )
        .danger(format!("{id}-remove"), "Remove", move |_, _| {
            remove.borrow_mut().push("remove")
        })
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, Picked, &mut VisualTestContext) {
    init(cx);
    let picked: Picked = Rc::default();
    let made = picked.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Host {
        row: cx.new(|cx| menu("row-menu", &made, cx)),
        group: cx.new(|cx| menu("group-menu", &made, cx)),
        elsewhere: cx.focus_handle(),
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, cx| window.render_frame(cx));
    (view, picked, cx)
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> gpui_kit::Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn shown(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn open(view: &Entity<Host>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| view.read(cx).row.read(cx).is_open())
}

/// A right click on `id`, `at` from its top left corner.
fn right_click(id: &str, at: Point<Pixels>, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.click_with_options(
            id,
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(at),
            cx,
        )
    });
    advance(cx, ENTER * 2);
}

/// The row focused, as the Tab key leaves it.
fn focus_row(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.focus_next(cx);
        window.render_frame(cx);
    });
    assert_eq!(
        cx.update(|window, _| window.find("row").focused()),
        Some(true),
        "a test reads the row's focus"
    );
}

#[gpui_kit::test]
fn a_tree_row_with_a_menu_shows_no_menu_button_on_hover(cx: &mut TestAppContext) {
    let (_, _, cx) = host(cx);
    cx.update(|window, cx| window.hover("row", cx));
    advance(cx, PANEL * 2);
    assert!(!shown("row-menu", cx), "no button on the hovered row");
    cx.update(|window, cx| window.hover("list-group-g-header", cx));
    advance(cx, PANEL * 2);
    assert!(!shown("group-menu", cx), "no button on the hovered heading");
}

#[gpui_kit::test]
fn a_right_click_on_a_tree_row_opens_its_menu_at_the_pointer(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    let row = bounds("row", cx);
    let at = point(px(120.), px(10.));
    right_click("row", at, cx);
    assert!(open(&view, cx));
    let list = bounds("row-menu-menu", cx);
    let pointer = row.origin + at;
    assert!(
        (list.left() - pointer.x).abs() <= px(1.),
        "{list:?} starts at the pointer {pointer:?}"
    );
    assert!(
        (list.top() - pointer.y).abs() <= px(1.),
        "{list:?} hangs from the pointer {pointer:?}"
    );
}

#[gpui_kit::test]
fn a_right_click_on_a_group_heading_opens_its_menu_at_the_pointer(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    let header = bounds("list-group-g-header", cx);
    let at = point(px(60.), px(12.));
    right_click("list-group-g-header", at, cx);
    assert!(cx.update(|_, cx| view.read(cx).group.read(cx).is_open()));
    let list = bounds("group-menu-menu", cx);
    let pointer = header.origin + at;
    assert!((list.left() - pointer.x).abs() <= px(1.), "{list:?}");
    assert!((list.top() - pointer.y).abs() <= px(1.), "{list:?}");
}

#[gpui_kit::test]
fn shift_f10_opens_the_focused_tree_row_s_menu_below_it(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    focus_row(cx);
    cx.update(|window, cx| window.press("shift-f10", cx));
    advance(cx, ENTER * 2);
    assert!(open(&view, cx));
    let (row, list) = (bounds("row", cx), bounds("row-menu-menu", cx));
    assert!(
        (list.left() - row.left()).abs() <= px(1.),
        "{list:?} under {row:?}"
    );
    assert!(
        list.top() >= row.bottom() - px(1.) && list.top() <= row.bottom() + px(8.),
        "{list:?} under {row:?}"
    );
}

#[gpui_kit::test]
fn the_menu_key_opens_the_focused_tree_row_s_menu(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    focus_row(cx);
    cx.update(|window, cx| window.press("menu", cx));
    advance(cx, ENTER * 2);
    assert!(open(&view, cx));
}

#[gpui_kit::test]
fn a_context_menu_closes_on_escape(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    right_click("row", point(px(40.), px(10.)), cx);
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert!(!open(&view, cx));
    assert!(!shown("row-menu-menu", cx), "it faded out");
}

#[gpui_kit::test]
fn a_context_menu_closes_on_a_click_outside(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    right_click("row", point(px(40.), px(10.)), cx);
    cx.update(|window, cx| window.click("row-menu-backdrop", cx));
    advance(cx, PANEL * 2);
    assert!(!open(&view, cx));
}

#[gpui_kit::test]
fn picking_an_entry_of_a_context_menu_closes_it_and_runs_it(cx: &mut TestAppContext) {
    let (view, picked, cx) = host(cx);
    right_click("row", point(px(40.), px(10.)), cx);
    cx.update(|window, cx| window.click("row-menu-rename", cx));
    advance(cx, PANEL * 2);
    assert!(!open(&view, cx));
    assert_eq!(*picked.borrow(), vec!["rename"]);
}

#[gpui_kit::test]
fn a_focused_row_with_a_menu_lights_up_over_the_hover_time(cx: &mut TestAppContext) {
    let (_, _, cx) = host(cx);
    let rest = seen::colour("row-title").expect("the title was drawn");
    focus_row(cx);
    advance(cx, HOVER / 3);
    let midway = seen::colour("row-title").expect("the title was drawn");
    advance(cx, HOVER * 2);
    let lit = seen::colour("row-title").expect("the title was drawn");
    assert_ne!(rest, lit, "the focus lights the row");
    assert!(midway != rest && midway != lit, "it fades, never jumps");
}

#[gpui_kit::test]
fn a_click_on_a_row_with_a_menu_leaves_the_focus_where_it_was(cx: &mut TestAppContext) {
    let (_, _, cx) = host(cx);
    cx.update(|window, cx| window.click("row", cx));
    advance(cx, HOVER * 2);
    assert_eq!(
        cx.update(|window, _| window.find("row").focused()),
        Some(false),
        "a press does not take the focus: what the click opens may"
    );
}

fn focused(id: &str, cx: &mut VisualTestContext) -> Option<bool> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).focused())
}

/// The focus put elsewhere, as a field of the page holds it.
fn focus_elsewhere(view: &Entity<Host>, cx: &mut VisualTestContext) {
    let focus = cx.update(|_, cx| view.read(cx).elsewhere.clone());
    cx.update(|window, cx| {
        window.focus(&focus, cx);
        window.render_frame(cx);
    });
    assert_eq!(focused("elsewhere", cx), Some(true));
}

#[gpui_kit::test]
fn a_right_clicked_row_is_not_lit_once_its_menu_closes(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    let rest = seen::colour("row-title").expect("the title was drawn");
    focus_elsewhere(&view, cx);
    right_click("row", point(px(40.), px(10.)), cx);
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert_eq!(
        focused("row", cx),
        Some(false),
        "the row does not keep the focus"
    );
    assert_eq!(
        seen::colour("row-title"),
        Some(rest),
        "the row is not lit once its menu closed"
    );
}

#[gpui_kit::test]
fn the_focus_goes_back_where_it_was_when_a_right_clicked_menu_closes(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    for close in ["escape", "outside", "entry"] {
        focus_elsewhere(&view, cx);
        right_click("row", point(px(40.), px(10.)), cx);
        cx.update(|window, cx| match close {
            "escape" => window.press("escape", cx),
            "outside" => window.click("row-menu-backdrop", cx),
            _ => window.click("row-menu-rename", cx),
        });
        advance(cx, PANEL * 2);
        assert_eq!(focused("elsewhere", cx), Some(true), "back after {close}");
    }
}

#[gpui_kit::test]
fn a_menu_opened_from_the_keyboard_gives_the_focus_back_to_its_row(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    focus_row(cx);
    cx.update(|window, cx| window.press("shift-f10", cx));
    advance(cx, ENTER * 2);
    assert!(open(&view, cx));
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert_eq!(
        focused("row", cx),
        Some(true),
        "the row has the focus again"
    );
}

#[gpui_kit::test]
fn a_right_click_outside_closes_an_open_menu(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    right_click("row", point(px(40.), px(10.)), cx);
    assert!(open(&view, cx));
    cx.update(|window, cx| {
        window.click_with_options(
            "row-menu-backdrop",
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(point(px(700.), px(500.))),
            cx,
        )
    });
    advance(cx, PANEL * 2);
    assert!(!open(&view, cx));
}

#[gpui_kit::test]
fn a_right_click_on_another_row_opens_its_menu_instead(cx: &mut TestAppContext) {
    let (view, _, cx) = host(cx);
    right_click("row", point(px(40.), px(10.)), cx);
    assert!(open(&view, cx));
    let header = bounds("list-group-g-header", cx);
    // Left of the open list, which hangs over the heading.
    let at = header.origin + point(px(10.), px(12.));
    assert!(
        at.x < bounds("row-menu-menu", cx).left(),
        "outside the list"
    );
    cx.update(|window, cx| {
        window.click_with_options(
            "row-menu-backdrop",
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(at),
            cx,
        )
    });
    advance(cx, ENTER * 2);
    assert!(!open(&view, cx), "the first menu closed");
    assert!(
        cx.update(|_, cx| view.read(cx).group.read(cx).is_open()),
        "the other row's menu opened"
    );
    let list = bounds("group-menu-menu", cx);
    assert!((list.left() - at.x).abs() <= px(1.), "{list:?} at {at:?}");
}
