//! A searched `Select` that adds what is typed, and one whose choice is mixed, on GPUI's test
//! platform.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, PANEL};
use gpui_design_system::{Select, SelectOption};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

const ALBUMS: [&str; 3] = ["Été à la mer", "Holidays", "Portraits"];

#[derive(Default)]
struct Asked {
    added: RefCell<Vec<SharedString>>,
    picked: RefCell<Vec<usize>>,
}

struct Host {
    mixed: bool,
    asked: Rc<Asked>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let options = ALBUMS.iter().map(|name| SelectOption::new(*name, *name));
        let (added, picked) = (self.asked.clone(), self.asked.clone());
        let mut select = Select::new("album", options, 1)
            .searchable("Search albums")
            .on_add(move |name, _, _| {
                if name.contains('/') {
                    return Err("A name has no slash".into());
                }
                added.added.borrow_mut().push(name);
                Ok(())
            })
            .on_choose(move |index, _, _| picked.picked.borrow_mut().push(index));
        if self.mixed {
            select = select.mixed("Mixed");
        }
        div().p(px(16.)).w(px(320.)).child(select)
    }
}

fn host(mixed: bool, cx: &mut TestAppContext) -> (Rc<Asked>, &mut VisualTestContext) {
    init(cx);
    let asked = Rc::new(Asked::default());
    let given = asked.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Host {
        mixed,
        asked: given,
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    (asked, cx)
}

fn open(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("album", cx));
    advance(cx, ENTER * 2);
}

fn types(text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.input(text, cx));
    cx.run_until_parked();
    advance(cx, PANEL * 2);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    advance(cx, PANEL * 2);
}

fn drawn(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

fn label(id: &str, cx: &mut VisualTestContext) -> String {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).label().unwrap_or_default().to_owned())
}

#[gpui_kit::test]
fn what_no_choice_is_named_can_be_added_trimmed_and_by_enter(cx: &mut TestAppContext) {
    let (asked, cx) = host(false, cx);
    open(cx);
    assert!(!drawn("album-add", cx), "nothing typed: nothing to add");
    types("  Winter  ", cx);
    assert_eq!(label("album-add", cx), "Add “Winter”");
    assert!(!drawn("album-no-match", cx), "the line says it");
    press("enter", cx);
    assert_eq!(asked.added.borrow().as_slice(), ["Winter"]);
    assert!(!drawn("album-menu", cx), "added, the list closes");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_name_that_exists_case_and_accents_aside_is_not_added(cx: &mut TestAppContext) {
    let (asked, cx) = host(false, cx);
    open(cx);
    types("ete a la MER", cx);
    assert!(!drawn("album-add", cx));
    press("enter", cx);
    assert!(asked.added.borrow().is_empty());
    assert_eq!(asked.picked.borrow().as_slice(), [0]);
}

#[gpui_kit::test]
fn enter_takes_a_match_first_and_the_arrows_reach_the_line_to_add(cx: &mut TestAppContext) {
    let (asked, cx) = host(false, cx);
    open(cx);
    types("Port", cx);
    assert!(
        drawn("album-add", cx),
        "a match, and yet no choice of that name"
    );
    press("down", cx);
    press("enter", cx);
    assert_eq!(asked.added.borrow().as_slice(), ["Port"]);
    assert!(asked.picked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_refusal_is_said_under_the_line_until_the_text_changes(cx: &mut TestAppContext) {
    let (asked, cx) = host(false, cx);
    open(cx);
    types("a/b", cx);
    press("enter", cx);
    assert!(drawn("album-menu", cx), "still open");
    assert_eq!(label("album-add-refused", cx), "A name has no slash");
    types("c", cx);
    assert!(!drawn("album-add-refused", cx));
    assert!(asked.added.borrow().is_empty());
}

#[gpui_kit::test]
fn with_reduced_motion_the_line_to_add_is_there_at_once(cx: &mut TestAppContext) {
    let (_, cx) = host(false, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    open(cx);
    cx.update(|window, cx| window.input("a/b", cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.press("enter", cx));
    cx.run_until_parked();
    assert!(drawn("album-add-refused", cx));
}

#[gpui_kit::test]
fn a_mixed_choice_says_its_word_and_marks_no_line(cx: &mut TestAppContext) {
    let (asked, cx) = host(true, cx);
    assert_eq!(label("album", cx), "Mixed");
    open(cx);
    // Nothing is marked: Enter picks nothing, and the list stays.
    press("enter", cx);
    assert!(drawn("album-menu", cx));
    assert!(asked.picked.borrow().is_empty());
    // The line the choice would have been on is picked as any other.
    cx.update(|window, cx| window.click("album-Holidays", cx));
    advance(cx, ENTER * 2);
    assert_eq!(asked.picked.borrow().as_slice(), [1]);
}

#[gpui_kit::test]
fn the_arrows_start_from_the_first_line_of_a_mixed_choice(cx: &mut TestAppContext) {
    let (asked, cx) = host(true, cx);
    open(cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(asked.picked.borrow().as_slice(), [0]);
}
