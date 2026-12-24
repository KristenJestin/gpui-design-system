//! A name changed in place, in a row, on GPUI's test platform: two clicks or F2 ask for it, the
//! field takes the title's place with the name selected, Enter and leaving keep, Escape gives up,
//! a refusal stays, the list's keys wait and the focus comes back.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{KeyList, ListRow, Rename, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, FocusHandle, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, ParentElement, Pixels, Render, ScrollHandle, SharedString, Styled,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

#[derive(Default)]
struct Told {
    kept: RefCell<Vec<SharedString>>,
}

struct Host {
    names: Vec<SharedString>,
    chosen: usize,
    renaming: Option<usize>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    told: Rc<Told>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let rows = self.names.iter().enumerate().map(|(n, name)| {
            let (edits, keeps) = (view.downgrade(), view.downgrade());
            let rename = Rename::new(
                self.renaming == Some(n),
                move |on, _, cx| {
                    edits
                        .update(cx, |host, cx| {
                            host.renaming = on.then_some(n);
                            cx.notify();
                        })
                        .ok();
                },
                move |typed, _, cx| {
                    if typed.contains('/') {
                        return Err("A name has no slash".into());
                    }
                    keeps
                        .update(cx, |host, cx| {
                            host.told.kept.borrow_mut().push(typed.clone());
                            host.names[n] = typed;
                            cx.notify();
                        })
                        .ok();
                    Ok(())
                },
            )
            .select_before(".jpg");
            ListRow::new(SharedString::from(format!("photo-{n}")), name.clone())
                .selected(n == self.chosen)
                .rename(rename)
        });
        let (choose, ask) = (view.downgrade(), view.downgrade());
        let list = KeyList::new("photos", "Photographs", &self.scroll, px(300.))
            .track_focus(&self.focus)
            .chosen(Some(self.chosen))
            .on_choose(move |n, _, cx| {
                choose
                    .update(cx, |host, cx| {
                        host.chosen = n;
                        cx.notify();
                    })
                    .ok();
            })
            .on_rename(move |n, _, cx| {
                ask.update(cx, |host, cx| {
                    host.renaming = Some(n);
                    cx.notify();
                })
                .ok();
            })
            .children(rows);
        div().p(px(16.)).w(px(320.)).child(list)
    }
}

fn host(cx: &mut TestAppContext) -> (Rc<Told>, &mut VisualTestContext) {
    init(cx);
    let told = Rc::new(Told::default());
    let given = told.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Host {
        names: vec!["beach.jpg".into(), "harbour.jpg".into()],
        chosen: 0,
        renaming: None,
        scroll: ScrollHandle::new(),
        focus: cx.focus_handle(),
        told: given,
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| {
        // A window that is not active tells no focus or blur, which leaving the field is.
        window.activate_window();
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
    });
    (told, cx)
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    cx.run_until_parked();
    advance(cx, PANEL * 2);
}

fn types(text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.input(text, cx));
    cx.run_until_parked();
    advance(cx, PANEL * 2);
}

fn drawn(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

#[gpui_kit::test]
fn f2_turns_the_title_into_a_field_at_its_place_and_enter_keeps(cx: &mut TestAppContext) {
    let (told, cx) = host(cx);
    let title = bounds("photo-0-title", cx);
    press("f2", cx);
    let at = bounds("photo-0-rename", cx);
    assert_eq!(at.origin.x, title.origin.x, "the text stays where it was");
    assert_eq!(at.size.height, title.size.height, "and as high");
    assert!(!drawn("photo-0-title", cx));
    // The name is selected up to its ending, which typing leaves.
    types("sunset ", cx);
    press("enter", cx);
    assert_eq!(told.kept.borrow().as_slice(), ["sunset .jpg"]);
    assert!(!drawn("photo-0-rename", cx));
    assert_eq!(pending_frames(cx), 0);
    // The focus is back on the list: its keys go again.
    press("down", cx);
    press("f2", cx);
    assert!(drawn("photo-1-rename", cx));
}

#[gpui_kit::test]
fn the_keys_of_the_list_wait_and_escape_gives_up(cx: &mut TestAppContext) {
    let (told, cx) = host(cx);
    press("f2", cx);
    press("down", cx);
    assert!(drawn("photo-0-rename", cx));
    types("x", cx);
    press("escape", cx);
    assert!(told.kept.borrow().is_empty());
    assert!(!drawn("photo-0-rename", cx));
    press("f2", cx);
    assert!(drawn("photo-0-rename", cx), "the chosen row has not moved");
}

#[gpui_kit::test]
fn what_cannot_be_kept_is_said_and_the_field_stays(cx: &mut TestAppContext) {
    let (told, cx) = host(cx);
    press("f2", cx);
    types("a/b", cx);
    press("enter", cx);
    assert!(drawn("photo-0-rename", cx));
    cx.update(|window, _| {
        assert_eq!(
            window.find("photo-0-rename-refused").label(),
            Some("A name has no slash")
        );
    });
    types("c", cx);
    assert!(!drawn("photo-0-rename-refused", cx), "another text");
    assert!(told.kept.borrow().is_empty());
}

#[gpui_kit::test]
fn two_clicks_ask_for_it_and_leaving_the_field_keeps(cx: &mut TestAppContext) {
    let (told, cx) = host(cx);
    let at = bounds("photo-1", cx).center();
    for click_count in [1, 2] {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count,
        });
    }
    cx.run_until_parked();
    advance(cx, PANEL * 2);
    assert!(drawn("photo-1-rename", cx));
    types("port", cx);
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    advance(cx, PANEL * 2);
    assert_eq!(told.kept.borrow().as_slice(), ["port.jpg"]);
    assert!(!drawn("photo-1-rename", cx));
}

#[gpui_kit::test]
fn the_ring_fades_in_and_is_there_at_once_with_reduced_motion(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    let ring = |cx: &mut VisualTestContext| {
        cx.update(|_, _| seen::seen("photo-0-rename-ring").unwrap_or(0.))
    };
    cx.update(|window, cx| window.press("f2", cx));
    cx.run_until_parked();
    advance(cx, HOVER / 2);
    let part = ring(cx);
    assert!(0. < part && part < 1., "{part}");
    press("escape", cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.press("f2", cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(ring(cx), 1.);
}
