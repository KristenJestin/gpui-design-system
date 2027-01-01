//! The second click of a double click, on what fades: the first chose and closed, the second is
//! the same gesture going on and is not for what is behind. A single click a moment later is.
//! A dropdown's list, a pointed list and a modal, on GPUI's test platform.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, flick, init};
use gpui_design_system::motion::{ENTER, HOVER, MODAL};
use gpui_design_system::{Align, Button, Dropdown, MenuItem, Modal, PointedList, PointedRow};
use gpui_kit::base::Root;
use gpui_kit::test::{ClickOptions, TestWindowExt};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement, Render,
    StatefulInteractiveElement as _, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, px, size,
};

fn double() -> ClickOptions {
    ClickOptions::new().with_count(2)
}

// ── A dropdown ─────────────────────────────────────────────────────────────────────────────────

struct Menu {
    open: bool,
    picked: Vec<&'static str>,
    behind: usize,
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let dropdown = Dropdown::new("picker", "effort")
            .open(self.open)
            .align(Align::End)
            .width(px(200.))
            .on_toggle({
                let this = this.clone();
                move |_, cx| {
                    this.update(cx, |menu, cx| {
                        menu.open = !menu.open;
                        cx.notify();
                    })
                    .ok();
                }
            })
            .items(["low", "medium", "high"].map(|effort| {
                let this = this.clone();
                MenuItem::new(format!("choice-{effort}"), effort).on_click(move |_, cx| {
                    this.update(cx, |menu, cx| {
                        menu.picked.push(effort);
                        menu.open = false;
                        cx.notify();
                    })
                    .ok();
                })
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().h(px(28.)).flex().justify_end().child(dropdown))
            .child(
                div()
                    .id("under")
                    .h(px(300.))
                    .w_full()
                    .on_click(cx.listener(|menu, _, _, _| menu.behind += 1))
                    .test_support(),
            )
    }
}

#[gpui_kit::test]
fn the_second_click_of_a_double_click_on_an_entry_is_not_for_what_is_behind(
    cx: &mut TestAppContext,
) {
    init(cx);
    let (menu, cx) = cx.add_window_view(|_, _| Menu {
        open: false,
        picked: Vec::new(),
        behind: 0,
    });
    cx.simulate_resize(size(px(600.), px(500.)));
    cx.update(|window, cx| window.click("picker", cx));
    advance(cx, ENTER * 2);

    cx.update(|window, cx| window.click_with_options("choice-high", double(), cx));
    menu.read_with(cx, |menu, _| {
        assert_eq!(
            menu.picked,
            ["high"],
            "the first click chose, the second nothing"
        );
        assert_eq!(
            menu.behind, 0,
            "the second click did not reach the block behind"
        );
    });

    // A single click, a moment later, elsewhere on what fades.
    advance(cx, HOVER / 3);
    let list = cx.update(|window, cx| {
        window.render_frame(cx);
        window.find("picker-menu").bounds()
    });
    flick(list.center(), list.center(), cx);
    menu.read_with(cx, |menu, _| assert_eq!(menu.behind, 1));
}

// ── A pointed list ─────────────────────────────────────────────────────────────────────────────

struct Page {
    behind: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = ["Amber", "Blue", "Coral"]
            .into_iter()
            .map(|name| PointedRow::new(name, name));
        let list = PointedList::new("colours", "Colours", rows, move |open, toggle, _, _| {
            Button::secondary("trigger", "Colour")
                .expanded(open)
                .track_focus(toggle.focus())
                .on_click(move |_, window, cx| toggle.call(window, cx))
                .into_any_element()
        });
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("behind")
                    .absolute()
                    .left(px(20.))
                    .top(px(0.))
                    .w(px(400.))
                    .h(px(400.))
                    .on_click(cx.listener(|page, _, _, _| page.behind += 1))
                    .test_support(),
            )
            .child(div().absolute().left(px(40.)).top(px(20.)).child(list))
    }
}

#[gpui_kit::test]
fn the_second_click_of_a_double_click_on_a_row_is_not_for_what_is_behind(cx: &mut TestAppContext) {
    init(cx);
    let kept: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
    let keep = kept.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let page = cx.new(|_| Page { behind: 0 });
        *keep.borrow_mut() = Some(page.clone());
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    let page = kept.borrow().clone().unwrap();

    cx.update(|window, cx| window.click("trigger", cx));
    advance(cx, ENTER * 2);
    let before = page.read_with(cx, |page, _| page.behind);

    cx.update(|window, cx| window.click_with_options("colours-Coral", double(), cx));
    assert_eq!(
        page.read_with(cx, |page, _| page.behind),
        before,
        "the second click did not reach the block behind"
    );

    advance(cx, HOVER / 3);
    let list = drawn("colours-menu", cx);
    flick(list.center(), list.center(), cx);
    assert_eq!(page.read_with(cx, |page, _| page.behind), before + 1);
}

fn drawn(id: &'static str, cx: &mut VisualTestContext) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).bounds()
    })
}

// ── A modal ────────────────────────────────────────────────────────────────────────────────────

struct Dialog {
    open: bool,
    behind: usize,
}

impl Render for Dialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(
                div()
                    .id("under")
                    .size_full()
                    .on_click(cx.listener(|dialog, _, _, _| dialog.behind += 1))
                    .test_support(),
            )
            .child(
                Modal::new("dialog", "New folder")
                    .open(self.open)
                    .child(div().id("dialog-body").h(px(30.)).child("A name"))
                    .on_close({
                        let this = cx.entity().downgrade();
                        move |_, cx| {
                            this.update(cx, |dialog, cx| {
                                dialog.open = false;
                                cx.notify();
                            })
                            .ok();
                        }
                    }),
            )
    }
}

#[gpui_kit::test]
fn the_second_click_of_a_double_click_on_the_button_of_a_modal_is_not_for_what_is_behind(
    cx: &mut TestAppContext,
) {
    init(cx);
    let (dialog, cx) = cx.add_window_view(|_, _| Dialog {
        open: true,
        behind: 0,
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    advance(cx, MODAL * 2);

    cx.update(|window, cx| window.click_with_options("dialog-cancel", double(), cx));
    assert!(!dialog.read_with(cx, |dialog, _| dialog.open));
    assert_eq!(
        dialog.read_with(cx, |dialog, _| dialog.behind),
        0,
        "the second click did not reach the page"
    );

    // A single click, a moment later, on the panel and on the scrim.
    advance(cx, MODAL / 3);
    let panel = drawn("dialog", cx);
    flick(panel.center(), panel.center(), cx);
    let corner = gpui_kit::point(px(5.), px(5.));
    flick(corner, corner, cx);
    assert_eq!(dialog.read_with(cx, |dialog, _| dialog.behind), 2);
}
