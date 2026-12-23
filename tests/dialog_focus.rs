//! The keys while a dialog is open are the dialog's: Tab and Shift+Tab go round its stops, the
//! focus is in it once it is open and back where it was once it closes, and nothing behind it is
//! pressed. On GPUI's test platform, under gpui-kit's root, which moves the focus.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, MODAL, PANEL};
use gpui_design_system::{Button, ChoiceRow, Confirm, Modal, Popover};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

/// The stops of the page, then those of the form, of the popover it opens, of the second dialog.
const STOPS: [&str; 7] = [
    "page-a", "page-b", "form-a", "form-b", "pop-a", "pop-b", "over-a",
];

struct Page {
    stops: Vec<FocusHandle>,
    popover: Entity<Popover>,
    form: bool,
    over: bool,
    confirm: bool,
    /// The form is on its first step, which has no `form-b`.
    first: bool,
    pressed: Vec<&'static str>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |at: usize| {
            let this = cx.entity().downgrade();
            Button::quiet(STOPS[at], STOPS[at])
                .track_focus(&self.stops[at])
                .on_click(move |_, _, cx| {
                    this.update(cx, |page, _| page.pressed.push(STOPS[at])).ok();
                })
        };
        let close = |shut: fn(&mut Page)| {
            let this = cx.entity().downgrade();
            move |_: &mut Window, cx: &mut gpui_kit::App| {
                this.update(cx, |page, cx| {
                    shut(page);
                    cx.notify();
                })
                .ok();
            }
        };
        let this = cx.entity().downgrade();
        div()
            .size_full()
            .child(button(0))
            .child(
                Modal::new("form", "Form")
                    .open(self.form)
                    .on_close(close(|page| page.form = false))
                    .child(button(2))
                    .child(self.popover.clone())
                    .children((!self.first).then(|| button(3))),
            )
            .child(
                Modal::new("over", "Over")
                    .open(self.over)
                    .on_close(close(|page| page.over = false))
                    .child(button(6)),
            )
            .child(
                Confirm::new("remove", "Remove it?")
                    .open(self.confirm)
                    .on_cancel(close(|page| page.confirm = false)),
            )
            .child(ChoiceRow::new("page-row", "Row").on_click(move |_, cx| {
                this.update(cx, |page, _| page.pressed.push("page-row"))
                    .ok();
            }))
            .child(button(1))
    }
}

/// The page, the focus on its second button.
fn page(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| {
            let stops: Vec<_> = STOPS
                .iter()
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect();
            let (a, b) = (stops[4].clone(), stops[5].clone());
            let popover = cx.new(|cx| {
                Popover::new(
                    "pop",
                    |_, toggle, _, _| {
                        Button::quiet("pop-trigger", "More")
                            .track_focus(toggle.focus())
                            .on_click(move |_, window, cx| toggle.call(window, cx))
                            .into_any_element()
                    },
                    move |_, _| {
                        div()
                            .child(Button::quiet("pop-a", "A").track_focus(&a))
                            .child(Button::quiet("pop-b", "B").track_focus(&b))
                            .into_any_element()
                    },
                    cx,
                )
            });
            Page {
                stops,
                popover,
                form: false,
                over: false,
                confirm: false,
                first: false,
                pressed: Vec::new(),
            }
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    cx.simulate_resize(size(px(900.), px(700.)));
    focus(&page, "page-b", cx);
    (page, cx)
}

fn focus(page: &Entity<Page>, stop: &str, cx: &mut VisualTestContext) {
    let at = STOPS.iter().position(|known| *known == stop).unwrap();
    cx.update(|window, cx| {
        let handle = page.read(cx).stops[at].clone();
        window.focus(&handle, cx);
        window.render_frame(cx);
    });
}

fn change(page: &Entity<Page>, f: impl FnOnce(&mut Page), cx: &mut VisualTestContext) {
    page.update(cx, |page, cx| {
        f(page);
        cx.notify();
    });
    advance(cx, MODAL * 2);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    cx.run_until_parked();
}

/// The stop that has the focus.
fn on(page: &Entity<Page>, cx: &mut VisualTestContext) -> Option<&'static str> {
    cx.update(|window, cx| {
        let stops = &page.read(cx).stops;
        let at = stops.iter().position(|stop| stop.is_focused(window))?;
        Some(STOPS[at])
    })
}

/// Whether the focus is somewhere in the dialog `id`.
fn within(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| {
        let found = window.try_find(id);
        found.and_then(|found| found.focused()) == Some(true)
    })
}

fn pressed(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    page.read_with(cx, |page, _| page.pressed.clone())
}

#[gpui_kit::test]
fn tab_goes_round_the_stops_of_an_open_dialog(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.form = true, cx);
    for key in ["tab", "shift-tab"] {
        let mut seen = Vec::new();
        for _ in 0..7 {
            press(key, cx);
            assert!(within("form", cx), "{key} stays in it, after {seen:?}");
            seen.push(on(&page, cx));
        }
        assert!(seen.contains(&Some("form-a")) && seen.contains(&Some("form-b")));
    }
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0, "nothing is drawn at rest");
}

#[gpui_kit::test]
fn an_open_dialog_has_the_focus_its_owner_gave_to_nothing(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.form = true, cx);
    assert!(within("form", cx));
    press("space", cx);
    press("enter", cx);
    assert!(pressed(&page, cx).is_empty(), "nothing behind it");
    press("escape", cx);
    assert!(
        !page.read_with(cx, |page, _| page.form),
        "Escape reaches it"
    );
}

#[gpui_kit::test]
fn a_dialog_leaves_the_focus_its_owner_gave_to_a_stop_of_it(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let field = page.read_with(cx, |page, _| page.stops[3].clone());
    cx.update(|window, cx| {
        window.focus(&field, cx);
        page.update(cx, |page, cx| {
            page.form = true;
            cx.notify();
        });
    });
    advance(cx, MODAL * 2);
    assert_eq!(on(&page, cx), Some("form-b"));
    press("escape", cx);
    advance(cx, MODAL * 2);
    assert_eq!(on(&page, cx), Some("page-b"), "and gives it back");
}

#[gpui_kit::test]
fn a_dialog_that_closes_gives_the_focus_back(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    for reduce in [false, true] {
        cx.update(|_, cx| cx.set_reduce_motion(reduce));
        change(&page, |page| page.form = true, cx);
        press("tab", cx);
        press("escape", cx);
        assert_eq!(on(&page, cx), Some("page-b"), "at once");
        advance(cx, MODAL * 2);
        assert_eq!(on(&page, cx), Some("page-b"));
        change(&page, |page| page.confirm = true, cx);
        assert!(within("remove", cx));
        press("escape", cx);
        advance(cx, MODAL * 2);
        assert_eq!(on(&page, cx), Some("page-b"), "a confirmation too");
    }
    // What its owner gives the focus to as it closes keeps it.
    change(&page, |page| page.form = true, cx);
    let other = page.read_with(cx, |page, _| page.stops[0].clone());
    cx.update(|window, cx| window.focus(&other, cx));
    change(&page, |page| page.form = false, cx);
    assert_eq!(on(&page, cx), Some("page-a"));
}

#[gpui_kit::test]
fn a_confirmation_keeps_the_keys_on_its_buttons(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.confirm = true, cx);
    for key in ["tab", "tab", "tab", "shift-tab", "shift-tab"] {
        press(key, cx);
        let on = within("remove-cancel", cx) || within("remove-action", cx);
        assert!(on, "{key}");
    }
    assert!(pressed(&page, cx).is_empty());
}

#[gpui_kit::test]
fn a_dialog_over_a_dialog_keeps_its_own_stops(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.form = true, cx);
    focus(&page, "form-b", cx);
    change(&page, |page| page.over = true, cx);
    for key in ["tab", "tab", "shift-tab"] {
        press(key, cx);
        assert!(within("over", cx), "{key}");
    }
    press("escape", cx);
    advance(cx, MODAL * 2);
    assert_eq!(on(&page, cx), Some("form-b"), "back in the one below");
    press("tab", cx);
    assert!(within("form", cx));
    // Closed together, or the one below first: the page has it back.
    change(&page, |page| page.over = true, cx);
    change(&page, |page| page.form = false, cx);
    assert!(within("over", cx));
    press("escape", cx);
    advance(cx, MODAL * 2);
    assert_eq!(on(&page, cx), Some("page-b"));
}

#[gpui_kit::test]
fn a_popover_opened_from_a_dialog_keeps_its_own_stops(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.form = true, cx);
    let popover = page.read_with(cx, |page, _| page.popover.clone());
    popover.update_in(cx, |popover, window, cx| popover.open(window, cx));
    advance(cx, PANEL * 2);
    for (key, stop) in [
        ("tab", "pop-a"),
        ("tab", "pop-b"),
        ("tab", "pop-a"),
        ("shift-tab", "pop-b"),
    ] {
        press(key, cx);
        assert_eq!(on(&page, cx), Some(stop), "{key}");
    }
    press("escape", cx);
    advance(cx, PANEL * 2);
    popover.read_with(cx, |popover, _| assert!(!popover.is_open()));
    assert!(page.read_with(cx, |page, _| page.form), "the dialog stays");
    let trigger = popover.read_with(cx, |popover, _| popover.trigger_focus());
    assert!(cx.update(|window, _| trigger.is_focused(window)));
    assert!(within("form", cx));
}

#[gpui_kit::test]
fn a_key_never_presses_what_is_behind_a_dialog(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.form = true, cx);
    for key in ["space", "enter", "tab"] {
        // The owner gives the focus to the page while its dialog is open.
        focus(&page, "page-a", cx);
        press(key, cx);
        assert!(within("form", cx), "{key} brings the focus back in it");
    }
    assert!(pressed(&page, cx).is_empty());
    // Closed, the page has its keys.
    change(&page, |page| page.form = false, cx);
    focus(&page, "page-a", cx);
    press("space", cx);
    assert_eq!(pressed(&page, cx), ["page-a"]);
}

#[gpui_kit::test]
fn a_press_in_a_dialog_leaves_the_focus_in_its_field(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    change(&page, |page| page.form = true, cx);
    focus(&page, "form-b", cx);
    cx.update(|window, cx| window.click("form-title", cx));
    assert_eq!(on(&page, cx), Some("form-b"));
}

#[gpui_kit::test]
fn a_field_its_owner_gave_the_focus_to_has_it_once_it_is_drawn(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let field = page.read_with(cx, |page, _| page.stops[3].clone());
    cx.update(|window, cx| {
        window.focus(&field, cx);
        page.update(cx, |page, cx| {
            (page.first, page.form) = (true, true);
            cx.notify();
        });
    });
    advance(cx, MODAL * 2);
    assert!(within("form", cx), "the dialog has it meanwhile");
    change(&page, |page| page.first = false, cx);
    assert_eq!(on(&page, cx), Some("form-b"));
    press("escape", cx);
    advance(cx, MODAL * 2);
    assert_eq!(on(&page, cx), Some("page-b"), "back where it was");
}

#[gpui_kit::test]
fn the_keys_reach_a_dialog_whose_focused_stop_is_gone(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    for key in ["tab", "escape"] {
        change(&page, |page| page.form = true, cx);
        focus(&page, "form-b", cx);
        change(&page, |page| page.first = true, cx);
        press(key, cx);
        match key {
            "tab" => assert_eq!(on(&page, cx), Some("form-a")),
            _ => assert!(!page.read_with(cx, |page, _| page.form), "closed at once"),
        }
        change(&page, |page| (page.first, page.form) = (false, false), cx);
    }
}
