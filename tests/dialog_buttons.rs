//! The buttons of a dialog are reached and pressed from the keyboard, and its body scrolls to the
//! stop that has the focus. On GPUI's test platform, under gpui-kit's root, which moves the focus.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, MODAL, PANEL};
use gpui_design_system::seen::seen;
use gpui_design_system::{Button, ChoiceRow, Confirm, Field, FollowFocus, Modal, follow_theme};
use gpui_kit::base::Root;
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, ScrollDelta, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, point, px, size,
};

/// The rows between the two fields of the form: more than the window shows.
const ROWS: usize = 20;

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Nothing,
    Form,
    Confirm,
    Large,
}

struct Page {
    shown: Shown,
    saving: bool,
    refused: bool,
    first: Entity<InputState>,
    last: Entity<InputState>,
    scroll: ScrollHandle,
    pressed: Vec<&'static str>,
}

impl Page {
    fn field(&self, id: &'static str, input: &Entity<InputState>) -> Field {
        let boxed = div().id(SharedString::from(format!("{id}-box")));
        Field::new(id, id, boxed.child(Input::new(input)).test_support())
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let press = move |what: &'static str| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut gpui_kit::App| {
                this.update(cx, |page, cx| {
                    page.pressed.push(what);
                    if matches!(what, "cancel" | "remove") {
                        page.shown = Shown::Nothing;
                    }
                    cx.notify();
                })
                .ok();
            }
        };
        let button = |button: Button, what: &'static str| {
            let press = press(what);
            button.on_click(move |_, window, cx| press(window, cx))
        };
        let rows = |of: &'static str| {
            let press = press("row");
            (0..ROWS).map(move |row| {
                ChoiceRow::new(SharedString::from(format!("{of}-row-{row}")), "Row")
                    .on_click(press.clone())
            })
        };
        div()
            .size_full()
            .child(
                Modal::new("form", "Form")
                    .open(self.shown == Shown::Form)
                    .on_close(press("cancel"))
                    .child(self.field("first", &self.first))
                    .children(rows("form"))
                    .child(self.field("last", &self.last))
                    // Wrapped, as what an owner gives may be.
                    .action(div().child(button(Button::secondary("form-try", "Try"), "try")))
                    .action(
                        button(Button::primary("form-save", "Save"), "save").disabled(self.saving),
                    ),
            )
            .child(
                Confirm::new("remove", "Remove it?")
                    .open(self.shown == Shown::Confirm)
                    .refused(self.refused.then(|| "It is in use.".into()))
                    .on_confirm(press("remove"))
                    .on_cancel(press("cancel")),
            )
            .child(
                Modal::new("large", "Large")
                    .large()
                    .open(self.shown == Shown::Large)
                    .on_close(press("cancel"))
                    .action(button(Button::quiet("large-copy", "Copy"), "copy"))
                    .child(FollowFocus::new(
                        "large-scroll",
                        &self.scroll,
                        div()
                            .id("large-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(rows("large"))
                            .test_support(),
                    )),
            )
    }
}

fn page(shown: Shown, cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let mut field = || {
            cx.new(|cx| {
                let mut field = InputState::new(window, cx);
                follow_theme(&mut field, cx);
                field
            })
        };
        let (first, last) = (field(), field());
        let page = cx.new(|_| Page {
            shown: Shown::Nothing,
            saving: false,
            refused: false,
            first,
            last,
            scroll: ScrollHandle::new(),
            pressed: Vec::new(),
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    cx.simulate_resize(size(px(900.), px(500.)));
    change(&page, |page| page.shown = shown, cx);
    (page, cx)
}

fn change(page: &Entity<Page>, f: impl FnOnce(&mut Page), cx: &mut VisualTestContext) {
    page.update(cx, |page, cx| {
        f(page);
        cx.notify();
    });
    advance(cx, MODAL * 2);
}

/// Gives the focus to the first field, or the last one, of the form.
fn focus(page: &Entity<Page>, last: bool, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let page = page.read(cx);
        let field = if last { &page.last } else { &page.first };
        let handle = field.focus_handle(cx);
        window.focus(&handle, cx);
        window.render_frame(cx);
    });
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    cx.run_until_parked();
}

fn on(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| {
        let found = window.try_find(id);
        found.and_then(|found| found.focused()) == Some(true)
    })
}

fn pressed(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    page.update(cx, |page, _| std::mem::take(&mut page.pressed))
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

/// Whether `id` is whole between the title and the buttons of the form.
fn in_sight(id: &str, cx: &mut VisualTestContext) -> bool {
    let (title, cancel) = (bounds("form-title", cx), bounds("form-cancel", cx));
    let at = bounds(id, cx);
    at.top() >= title.bottom() && at.bottom() <= cancel.top()
}

#[gpui_kit::test]
fn cancel_and_the_main_button_are_stops_with_their_ring(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    focus(&page, true, cx);
    for id in ["form-cancel", "form-try", "form-save"] {
        press("tab", cx);
        assert!(on(id, cx), "Tab reaches {id}");
        advance(cx, HOVER / 2);
        let ring = seen(format!("{id}-focus-ring")).unwrap();
        assert!(ring > 0. && ring < 1., "the ring of {id} fades in: {ring}");
        advance(cx, HOVER * 2);
        assert_eq!(seen(format!("{id}-focus-ring")), Some(1.));
    }
    press("shift-tab", cx);
    assert!(on("form-try", cx), "and back");
    advance(cx, PANEL * 2);
    assert_eq!(seen("form-save-focus-ring"), Some(0.));
    assert_eq!(pending_frames(cx), 0, "nothing is drawn at rest");
}

#[gpui_kit::test]
fn enter_and_space_press_the_button_that_has_the_focus(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    focus(&page, true, cx);
    for _ in 0..3 {
        press("tab", cx);
    }
    press("enter", cx);
    press("space", cx);
    assert_eq!(pressed(&page, cx), ["save", "save"]);
    for key in ["enter", "space"] {
        change(&page, |page| page.shown = Shown::Confirm, cx);
        press("tab", cx);
        assert!(on("remove-cancel", cx));
        press(key, cx);
        assert_eq!(pressed(&page, cx), ["cancel"], "{key}");
        change(&page, |page| page.shown = Shown::Confirm, cx);
        press("tab", cx);
        press("tab", cx);
        assert!(on("remove-action", cx));
        press(key, cx);
        assert_eq!(pressed(&page, cx), ["remove"], "{key}");
        advance(cx, MODAL * 2);
    }
}

#[gpui_kit::test]
fn the_danger_button_never_has_the_focus_as_the_dialog_opens(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Confirm, cx);
    for _ in 0..2 {
        assert!(on("remove", cx), "the dialog has it");
        assert!(!on("remove-action", cx));
        press("enter", cx);
        press("space", cx);
        assert!(pressed(&page, cx).is_empty(), "so that neither key removes");
        // Left on the danger button, it is not there when the dialog opens again.
        press("tab", cx);
        press("tab", cx);
        assert!(on("remove-action", cx));
        press("escape", cx);
        advance(cx, MODAL * 2);
        assert_eq!(pressed(&page, cx), ["cancel"]);
        change(&page, |page| page.shown = Shown::Confirm, cx);
    }
}

#[gpui_kit::test]
fn a_disabled_button_is_skipped_and_keeps_a_focus_it_had(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Confirm, cx);
    change(&page, |page| page.refused = true, cx);
    for _ in 0..2 {
        press("tab", cx);
        assert!(on("remove-cancel", cx));
    }
    change(&page, |page| page.shown = Shown::Form, cx);
    focus(&page, true, cx);
    for _ in 0..3 {
        press("tab", cx);
    }
    // What it does is under way.
    change(&page, |page| page.saving = true, cx);
    assert!(on("form-save", cx));
    press("enter", cx);
    assert!(pressed(&page, cx).is_empty());
    change(&page, |page| page.saving = false, cx);
    press("enter", cx);
    assert_eq!(pressed(&page, cx), ["save"]);
}

#[gpui_kit::test]
fn enter_in_a_text_field_presses_no_button(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    for last in [false, true] {
        focus(&page, last, cx);
        press("enter", cx);
        assert!(pressed(&page, cx).is_empty());
    }
}

#[gpui_kit::test]
fn a_press_on_a_button_leaves_the_focus_in_the_field(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    focus(&page, false, cx);
    let field = page.read_with(cx, |page, cx| page.first.focus_handle(cx));
    for id in ["form-save", "form-try", "first-label"] {
        cx.update(|window, cx| window.click(id, cx));
        assert!(cx.update(|window, _| field.is_focused(window)), "{id}");
    }
    assert_eq!(pressed(&page, cx), ["save", "try"]);
}

#[gpui_kit::test]
fn the_buttons_of_a_large_dialog_are_stops(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Large, cx);
    for id in ["large-copy", "large-close", "large-row-0"] {
        press("tab", cx);
        assert!(on(id, cx), "Tab reaches {id}");
    }
    press("shift-tab", cx);
    press("enter", cx);
    assert_eq!(pressed(&page, cx), ["cancel"]);
}

#[gpui_kit::test]
fn a_dialog_scrolls_to_the_stop_that_has_the_focus(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    for reduce in [false, true] {
        cx.update(|_, cx| cx.set_reduce_motion(reduce));
        focus(&page, false, cx);
        advance(cx, PANEL * 2);
        assert!(in_sight("first-box", cx));
        for row in 0..ROWS {
            press("tab", cx);
            advance(cx, PANEL * 2);
            let id = format!("form-row-{row}");
            assert!(on(&id, cx) && in_sight(&id, cx), "{id}, reduced: {reduce}");
        }
        press("tab", cx);
        advance(cx, PANEL * 2);
        assert!(in_sight("last-box", cx), "a text field too");
        let before = bounds("last-box", cx);
        press("tab", cx);
        advance(cx, PANEL * 2);
        assert!(on("form-cancel", cx));
        assert_eq!(bounds("last-box", cx), before, "the buttons move nothing");
        assert_eq!(pending_frames(cx), 0, "nothing is drawn at rest");
        press("shift-tab", cx);
        for row in (0..ROWS).rev() {
            press("shift-tab", cx);
            advance(cx, PANEL * 2);
            let id = format!("form-row-{row}");
            assert!(on(&id, cx) && in_sight(&id, cx), "back to {id}");
        }
    }
}

#[gpui_kit::test]
fn a_dialog_glides_to_a_stop_far_away(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    let start = bounds("last-box", cx).top();
    focus(&page, false, cx);
    for _ in 0..4 {
        press("shift-tab", cx);
    }
    // Save, Try, Cancel, then the last field.
    advance(cx, PANEL / 2);
    let halfway = bounds("last-box", cx).top();
    advance(cx, PANEL * 2);
    let end = bounds("last-box", cx).top();
    assert!(
        start > halfway && halfway > end,
        "it moves over PANEL: {start:?} {halfway:?} {end:?}"
    );
    assert!(in_sight("last-box", cx));
}

#[gpui_kit::test]
fn a_scroll_of_the_user_s_stops_the_glide(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    focus(&page, false, cx);
    for _ in 0..4 {
        press("shift-tab", cx);
    }
    advance(cx, PANEL / 4);
    let top = |cx: &mut VisualTestContext| bounds("last-box", cx).top();
    let wheel = |by: f32, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let delta = ScrollDelta::Pixels(point(px(0.), px(by)));
            window.scroll("form", delta, cx);
        });
    };
    wheel(3000., cx);
    advance(cx, PANEL * 2);
    let left = top(cx);
    assert!(!in_sight("last-box", cx), "it stays where the user put it");
    advance(cx, PANEL * 2);
    assert_eq!(top(cx), left);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_column_of_a_large_dialog_follows_the_focus(cx: &mut TestAppContext) {
    let (_, cx) = page(Shown::Large, cx);
    press("tab", cx);
    press("tab", cx);
    for row in 0..ROWS {
        press("tab", cx);
        advance(cx, PANEL * 2);
        let id = format!("large-row-{row}");
        let (at, view) = (bounds(&id, cx), bounds("large-scroll", cx));
        assert!(on(&id, cx));
        assert!(at.top() >= view.top() && at.bottom() <= view.bottom());
    }
}

#[gpui_kit::test]
fn a_dialog_opened_again_is_at_its_top(cx: &mut TestAppContext) {
    let (page, cx) = page(Shown::Form, cx);
    let start = bounds("first-box", cx);
    focus(&page, true, cx);
    advance(cx, PANEL * 2);
    assert_ne!(bounds("first-box", cx), start);
    change(&page, |page| page.shown = Shown::Nothing, cx);
    change(&page, |page| page.shown = Shown::Form, cx);
    assert_eq!(bounds("first-box", cx), start);
}
