//! A window whose root and dialogs are views of their own: GPUI draws again only those that
//! changed, and the keys follow the dialogs that are open all the same.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::MODAL;
use gpui_design_system::{Modal, forget_overlays, keys_held};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div,
};

/// The window's root, which has nothing of the dialog but the view around it.
struct Root {
    line: usize,
    /// How many times it was rendered.
    renders: usize,
    page: Entity<Page>,
}

/// What the dialog belongs to: gone, its dialog is too.
struct Page {
    dialog: Option<Entity<Dialog>>,
}

struct Dialog {
    open: bool,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_overlays(cx);
        self.renders += 1;
        div()
            .size_full()
            .child(format!("line {}", self.line))
            .child(self.page.clone())
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.dialog.clone())
    }
}

impl Render for Dialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(
            Modal::new("dialog", "A dialog")
                .open(self.open)
                .child("body"),
        )
    }
}

/// The window with its dialog open and still.
fn opened(
    cx: &mut TestAppContext,
) -> (
    Entity<Root>,
    Entity<Page>,
    Entity<Dialog>,
    &mut VisualTestContext,
) {
    init(cx);
    let (root, cx) = cx.add_window_view(|_, cx| {
        let dialog = cx.new(|_| Dialog { open: false });
        let page = cx.new(|_| Page {
            dialog: Some(dialog),
        });
        Root {
            line: 0,
            renders: 0,
            page,
        }
    });
    let page = root.read_with(cx, |root, _| root.page.clone());
    let dialog = page.read_with(cx, |page, _| page.dialog.clone().unwrap());
    dialog.update(cx, |dialog, cx| {
        dialog.open = true;
        cx.notify();
    });
    advance(cx, MODAL * 2);
    assert!(held(cx), "it is open");
    (root, page, dialog, cx)
}

fn held(cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| keys_held(cx))
}

#[gpui_kit::test]
fn an_open_dialog_holds_the_keys_when_only_the_window_around_it_is_drawn_again(
    cx: &mut TestAppContext,
) {
    let (root, _, _, cx) = opened(cx);
    for line in 1..4 {
        root.update(cx, |root, cx| {
            root.line = line;
            cx.notify();
        });
        advance(cx, MODAL / 4);
        assert!(held(cx), "after line {line}");
    }
    assert_eq!(pending_frames(cx), 0, "and nothing is drawn at rest");
}

#[gpui_kit::test]
fn a_dialog_that_closes_lets_the_keys_go_when_only_it_is_drawn_again(cx: &mut TestAppContext) {
    let (_, _, dialog, cx) = opened(cx);
    dialog.update(cx, |dialog, cx| {
        dialog.open = false;
        cx.notify();
    });
    advance(cx, MODAL * 2);
    assert!(!held(cx));
}

#[gpui_kit::test]
fn a_dialog_gone_with_its_page_lets_the_keys_go(cx: &mut TestAppContext) {
    let (_, page, _, cx) = opened(cx);
    page.update(cx, |page, cx| {
        page.dialog = None;
        cx.notify();
    });
    advance(cx, MODAL * 2);
    assert!(!held(cx));
}

#[gpui_kit::test]
fn with_no_dialog_open_the_window_is_not_drawn_again_for_a_view_in_it(cx: &mut TestAppContext) {
    let (root, page, dialog, cx) = opened(cx);
    dialog.update(cx, |dialog, cx| {
        dialog.open = false;
        cx.notify();
    });
    advance(cx, MODAL * 2);
    let renders = |cx: &mut VisualTestContext| root.read_with(cx, |root, _| root.renders);
    let before = renders(cx);
    for _ in 0..5 {
        page.update(cx, |_, cx| cx.notify());
        advance(cx, MODAL / 4);
    }
    assert_eq!(renders(cx), before, "only the page is");
}
