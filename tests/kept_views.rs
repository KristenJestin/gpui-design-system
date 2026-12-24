//! A window whose root and dialogs are views of their own: GPUI draws again only those that
//! changed, and the keys follow the dialogs that are open all the same.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::MODAL;
use gpui_design_system::{Modal, dismiss_top_overlay, keys_held};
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
    /// What moves beside the dialog.
    beside: Entity<Beside>,
}

struct Beside;

/// What the dialog belongs to: gone, its dialog is too.
struct Page {
    dialog: Option<Entity<Dialog>>,
}

struct Dialog {
    open: bool,
    /// How many times it was rendered.
    renders: usize,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        div()
            .size_full()
            .child(format!("line {}", self.line))
            .child(self.page.clone())
            .child(self.beside.clone())
    }
}

impl Render for Beside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("beside")
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.dialog.clone())
    }
}

impl Render for Dialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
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
        let dialog = cx.new(|_| Dialog {
            open: false,
            renders: 0,
        });
        let page = cx.new(|_| Page {
            dialog: Some(dialog),
        });
        Root {
            line: 0,
            renders: 0,
            page,
            beside: cx.new(|_| Beside),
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

#[gpui_kit::test]
fn with_a_dialog_open_neither_the_window_nor_the_dialog_is_drawn_again_for_a_view_beside_it(
    cx: &mut TestAppContext,
) {
    let (root, _, dialog, cx) = opened(cx);
    let beside = root.read_with(cx, |root, _| root.beside.clone());
    let renders = |cx: &mut VisualTestContext| {
        let window = root.read_with(cx, |root, _| root.renders);
        (window, dialog.read_with(cx, |dialog, _| dialog.renders))
    };
    let before = renders(cx);
    for _ in 0..5 {
        beside.update(cx, |_, cx| cx.notify());
        advance(cx, MODAL / 4);
    }
    assert_eq!(renders(cx), before, "only the view beside is");
    assert!(held(cx), "and the dialog holds the keys all the same");
}

#[gpui_kit::test]
fn a_dialog_drawn_again_under_another_stays_under_it(cx: &mut TestAppContext) {
    init(cx);
    let told = Rc::new(RefCell::new(Vec::new()));
    let (stack, cx) = cx.add_window_view(|_, cx| Stack {
        dialogs: ["below", "above"].map(|id| {
            let told = told.clone();
            cx.new(|_| Told { id, told })
        }),
    });
    advance(cx, MODAL * 2);
    let below = stack.read_with(cx, |stack, _| stack.dialogs[0].clone());
    below.update(cx, |_, cx| cx.notify());
    advance(cx, MODAL / 4);
    assert!(cx.update(dismiss_top_overlay));
    assert_eq!(*told.borrow(), ["above"]);
}

/// Two dialogs open, a view each, one over the other.
struct Stack {
    dialogs: [Entity<Told>; 2],
}

impl Render for Stack {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.dialogs.clone())
    }
}

/// A dialog that tells when it is dismissed.
struct Told {
    id: &'static str,
    told: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Told {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (id, told) = (self.id, self.told.clone());
        Modal::new(id, "A dialog").on_close(move |_, _| told.borrow_mut().push(id))
    }
}
