//! A name asked in the place of the button that needs it, on GPUI's test platform: the field takes
//! the room of what it is put around, Enter does it, Escape and leaving the empty field give the
//! button back, the button says what the name will do, a refusal stays, the focus comes back and
//! the keys of the window wait.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{AskedName, Button, forget_overlays, keys_held, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Bounds, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, TestAppContext, TestSupportExt, VisualTestContext, Window, div, px, size,
};

#[derive(Default)]
struct Told {
    named: RefCell<Vec<SharedString>>,
    keys: RefCell<Vec<String>>,
    others: Cell<usize>,
}

struct Host {
    width: f32,
    asking: bool,
    proposed: SharedString,
    focus: FocusHandle,
    elsewhere: FocusHandle,
    told: Rc<Told>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        forget_overlays(cx);
        let view = cx.entity().downgrade();
        let (done, keep, other) = (view.clone(), view.clone(), self.told.clone());
        let told = self.told.clone();
        let asked = AskedName::new(
            "name",
            self.asking,
            move |_, cx| {
                done.update(cx, |host, cx| {
                    host.asking = false;
                    cx.notify();
                })
                .ok();
            },
            |typed, _| {
                let label = if typed == "taken" { "Replace" } else { "Keep" };
                let why = typed.contains('/').then(|| "A name has no slash".into());
                (label.into(), why)
            },
            move |typed, _, _| {
                if typed == "locked" {
                    return Err("It cannot be written".into());
                }
                told.named.borrow_mut().push(typed);
                Ok(())
            },
        )
        .proposed(self.proposed.clone())
        .child(
            div()
                .id("row")
                .w_full()
                .h(px(47.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(Button::quiet("other", "Undo").on_click(move |_, _, _| {
                    other.others.set(other.others.get() + 1);
                }))
                .child(div().flex_1())
                .child(Button::primary("keep", "Keep").on_click(move |_, _, cx| {
                    keep.update(cx, |host, cx| {
                        host.asking = true;
                        cx.notify();
                    })
                    .ok();
                }))
                .test_support(),
        );
        let keys = self.told.clone();
        div()
            .track_focus(&self.focus)
            .on_key_down(move |event, _, cx| {
                if !keys_held(cx) {
                    keys.keys.borrow_mut().push(event.keystroke.key.clone());
                }
            })
            .w(px(self.width))
            .child(div().track_focus(&self.elsewhere).h(px(20.)))
            .child(asked)
            .child(div().id("below").h(px(20.)).test_support())
    }
}

fn host(width: f32, cx: &mut TestAppContext) -> Setup<'_> {
    init(cx);
    let told = Rc::new(Told::default());
    let given = told.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Host {
        width,
        asking: false,
        proposed: SharedString::default(),
        focus: cx.focus_handle(),
        elsewhere: cx.focus_handle(),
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
    Setup { told, view, cx }
}

struct Setup<'a> {
    told: Rc<Told>,
    view: gpui_kit::Entity<Host>,
    cx: &'a mut VisualTestContext,
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    advance(cx, PANEL * 2);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    settle(cx);
}

fn types(text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.input(text, cx));
    settle(cx);
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click(id, cx));
    settle(cx);
}

fn drawn(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

fn label(id: &'static str, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.find(id).label().map(str::to_owned)
    })
}

#[gpui_kit::test]
fn a_button_becomes_a_field_and_comes_back(cx: &mut TestAppContext) {
    let Setup { told, cx, .. } = host(320., cx);
    let places =
        |cx: &mut VisualTestContext| ["row", "other", "keep", "below"].map(|id| bounds(id, cx));
    let before = places(cx);
    let other = bounds("other", cx).center();
    click("keep", cx);
    assert!(drawn("name-field", cx));
    assert_eq!(places(cx), before, "nothing around moves");
    let (row, field) = (before[0], bounds("name-field", cx));
    assert_eq!(field.left(), row.left());
    assert!(field.top() >= row.top() && field.bottom() <= row.bottom());
    // What is under the field takes no click.
    cx.simulate_click(other, Default::default());
    settle(cx);
    assert_eq!(told.others.get(), 0);
    press("escape", cx);
    assert!(!drawn("name-field", cx));
    assert_eq!(places(cx), before);
    assert_eq!(pending_frames(cx), 0);
    click("keep", cx);
    assert!(drawn("name-field", cx), "it can be asked again");
}

#[gpui_kit::test]
fn enter_gives_the_name_and_escape_nothing(cx: &mut TestAppContext) {
    let Setup { told, view, cx } = host(320., cx);
    cx.update(|_, cx| view.update(cx, |host, _| host.proposed = "Morning".into()));
    click("keep", cx);
    // What is proposed is all selected: typing takes its place.
    types("  Evening ", cx);
    press("enter", cx);
    assert_eq!(told.named.borrow().as_slice(), ["Evening"]);
    assert!(!drawn("name-field", cx));
    click("keep", cx);
    press("enter", cx);
    assert_eq!(told.named.borrow().as_slice(), ["Evening", "Morning"]);
    click("keep", cx);
    types("Night", cx);
    press("escape", cx);
    click("keep", cx);
    types("Night", cx);
    click("name-cancel", cx);
    assert!(!drawn("name-field", cx));
    assert_eq!(told.named.borrow().len(), 2);
    click("keep", cx);
    types("Noon", cx);
    click("name-do", cx);
    assert_eq!(told.named.borrow().last().unwrap(), "Noon");
}

#[gpui_kit::test]
fn the_button_says_what_the_name_will_do(cx: &mut TestAppContext) {
    let Setup { told, cx, .. } = host(320., cx);
    click("keep", cx);
    assert_eq!(label("name-do", cx).as_deref(), Some("Keep"));
    // No name yet: nothing to do.
    click("name-do", cx);
    press("enter", cx);
    assert!(told.named.borrow().is_empty());
    assert!(drawn("name-field", cx));
    types("take", cx);
    assert_eq!(label("name-do", cx).as_deref(), Some("Keep"));
    types("n", cx);
    assert_eq!(label("name-do", cx).as_deref(), Some("Replace"));
}

#[gpui_kit::test]
fn a_name_that_is_refused_says_why_and_the_field_stays(cx: &mut TestAppContext) {
    let Setup { told, cx, .. } = host(320., cx);
    click("keep", cx);
    let below = bounds("below", cx);
    types("a/b", cx);
    assert_eq!(
        label("name-refused", cx).as_deref(),
        Some("A name has no slash"),
        "said as it is typed"
    );
    assert_eq!(bounds("below", cx), below, "in no room of the row");
    press("enter", cx);
    click("name-do", cx);
    assert!(drawn("name-field", cx));
    assert!(told.named.borrow().is_empty());
    press("escape", cx);
    // What only doing it finds out.
    click("keep", cx);
    types("locked", cx);
    press("enter", cx);
    assert_eq!(
        label("name-refused", cx).as_deref(),
        Some("It cannot be written")
    );
    assert!(drawn("name-field", cx));
    types("x", cx);
    assert!(!drawn("name-refused", cx), "another text");
}

#[gpui_kit::test]
fn the_focus_comes_back_where_it_was(cx: &mut TestAppContext) {
    let Setup { view, cx, .. } = host(320., cx);
    let focused = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).elsewhere.is_focused(window))
    };
    let ask = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let elsewhere = view.read(cx).elsewhere.clone();
            window.focus(&elsewhere, cx);
            view.update(cx, |host, cx| {
                host.asking = true;
                cx.notify();
            });
        });
        settle(cx);
    };
    for way in ["escape", "enter"] {
        ask(cx);
        assert!(!focused(cx));
        types("Dusk", cx);
        press(way, cx);
        assert!(focused(cx), "{way}");
    }
    // The application takes its question back.
    ask(cx);
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.asking = false;
            cx.notify();
        })
    });
    settle(cx);
    assert!(focused(cx));
    assert!(!drawn("name-field", cx));
}

#[gpui_kit::test]
fn the_keys_of_the_window_wait_while_a_name_is_typed(cx: &mut TestAppContext) {
    let Setup { told, cx, .. } = host(320., cx);
    click("keep", cx);
    for key in ["down", "f2", "ctrl-s"] {
        press(key, cx);
    }
    types("g", cx);
    assert!(told.keys.borrow().is_empty(), "{:?}", told.keys.borrow());
    press("escape", cx);
    press("down", cx);
    assert_eq!(told.keys.borrow().as_slice(), ["down"]);
}

#[gpui_kit::test]
fn a_narrow_place_keeps_the_field_usable(cx: &mut TestAppContext) {
    let Setup { told, cx, .. } = host(180., cx);
    click("keep", cx);
    let (row, field) = (bounds("row", cx), bounds("name-field", cx));
    let button = bounds("name-do", cx);
    assert!(field.size.width >= px(80.), "{field:?}");
    assert!(button.right() <= row.right(), "{button:?}");
    assert!(!drawn("name-cancel", cx), "the field has its room");
    types("taken", cx);
    press("enter", cx);
    assert_eq!(told.named.borrow().as_slice(), ["taken"]);
}

#[gpui_kit::test]
fn leaving_the_empty_field_gives_the_button_back_and_a_typed_name_stays(cx: &mut TestAppContext) {
    let Setup { told, view, cx } = host(320., cx);
    let leave = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let elsewhere = view.read(cx).elsewhere.clone();
            window.focus(&elsewhere, cx);
        });
        settle(cx);
    };
    click("keep", cx);
    leave(cx);
    assert!(!drawn("name-field", cx));
    // What was proposed and not touched was not typed.
    cx.update(|_, cx| view.update(cx, |host, _| host.proposed = "Morning".into()));
    click("keep", cx);
    leave(cx);
    assert!(!drawn("name-field", cx));
    click("keep", cx);
    types("Evening", cx);
    leave(cx);
    assert!(drawn("name-field", cx));
    assert!(told.named.borrow().is_empty(), "leaving does nothing");
    click("name-do", cx);
    assert_eq!(told.named.borrow().as_slice(), ["Evening"]);
}

#[gpui_kit::test]
fn the_field_fades_in_and_out_and_jumps_with_reduced_motion(cx: &mut TestAppContext) {
    let Setup { cx, .. } = host(320., cx);
    let shown = |cx: &mut VisualTestContext| cx.update(|_, _| seen::seen("name-shown"));
    let part = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        advance(cx, PANEL / 3);
        let now = shown(cx).unwrap_or(0.);
        assert!(0. < now && now < 1., "{now}");
        settle(cx);
    };
    cx.update(|window, cx| window.click("keep", cx));
    part(cx);
    cx.update(|window, cx| window.press("escape", cx));
    part(cx);
    assert!(!drawn("name-field", cx));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|window, cx| window.click("keep", cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(shown(cx), Some(1.));
}
