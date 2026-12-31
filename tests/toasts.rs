//! Where the toasts are and how long: at the top, in the middle, three at most, the newest in
//! front; unfolded by the pointer or the keyboard, which stop their time; the time left around what
//! can be undone; what goes on, then ends; never over a field nor an open list. On GPUI's test platform.

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::seen::seen;
use gpui_design_system::toast::{STAYS, UNDO_STAYS, uncovered};
use gpui_design_system::{
    Button, Dropdown, Icon, MenuItem, Modal, TextField, Toast, ToastStack, icon, toast,
};
use gpui_kit::base::Root;
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, Render, Styled, TestAppContext, TestSupportExt as _, VisualTestContext, Window, div,
    point, px, size,
};

const SECOND: Duration = Duration::from_secs(1);

struct Page {
    stack: Entity<ToastStack>,
    input: Entity<InputState>,
    /// How far down the field and the answers are; none: not drawn.
    field: Option<f32>,
    answers: Option<f32>,
    /// Whether the list at the top is open.
    list: bool,
    dialog: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let at = |top: f32| div().absolute().top(px(top)).left(px(300.)).w(px(400.));
        let field = (self.field).map(|top| {
            at(top)
                .id("field-frame")
                .child(TextField::new("field", &self.input, "Name"))
                .test_support()
        });
        let answers = self.answers.map(|top| {
            at(top)
                .id("answers")
                .h(px(40.))
                .child(uncovered("answers-place"))
                .test_support()
        });
        let picker = Dropdown::new("picker", "Pick")
            .open(self.list)
            .width(px(400.))
            .item(MenuItem::new("first", "First"))
            .on_toggle(|_, _| {});
        let page = cx.entity().downgrade();
        div()
            .size_full()
            .relative()
            .child(Button::choice("page", "Page", false))
            .children(field)
            .children(answers)
            .child(at(0.).child(picker))
            .child(
                Modal::new("form", "Form")
                    .open(self.dialog)
                    .on_close(move |_, cx| {
                        page.update(cx, |page, cx| {
                            page.dialog = false;
                            cx.notify();
                        })
                        .ok();
                    }),
            )
            .child(self.stack.clone())
    }
}

fn page(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            stack: cx.new(ToastStack::new),
            input: cx.new(|cx| InputState::new(window, cx)),
            field: None,
            answers: None,
            list: false,
            dialog: false,
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
}

fn say(said: Toast, cx: &mut VisualTestContext) {
    cx.update(|_, cx| toast(said, cx));
    advance(cx, PANEL * 2);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn focused(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| {
        window
            .try_find(id)
            .is_some_and(|found| found.focused() == Some(true))
    })
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn hover(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.hover(id, cx));
    advance(cx, PANEL * 2);
}

fn away(cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(point(px(10.), px(700.)), None, Default::default());
    advance(cx, PANEL * 2);
}

#[gpui_kit::test]
fn a_toast_is_as_wide_as_what_it_says(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    say(Toast::success("Copied"), cx);
    let short = bounds("toast-1", cx);
    assert!(short.size.width < px(200.), "{short:?}");
    assert!((short.size.height - px(44.)).abs() < px(1.), "{short:?}");
    assert!((short.center().x - px(500.)).abs() < px(1.), "{short:?}");
    assert!(
        bounds("toast-1-title", cx).size.height < px(30.),
        "one line"
    );
    say(
        Toast::failure("The folder was not removed").detail(
            "Four of its files are not saved anywhere else: save them or say that they go, then \
             remove the folder again from its menu.",
        ),
        cx,
    );
    let long = bounds("toast-2", cx);
    assert!((long.size.width - px(460.)).abs() < px(1.), "{long:?}");
    assert!((long.center().x - px(500.)).abs() < px(1.), "{long:?}");
    assert!(
        bounds("toast-2-detail", cx).size.height > px(30.),
        "wrapped"
    );
}

#[gpui_kit::test]
fn every_toast_has_its_cross(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let all = [
        Toast::success("Kept"),
        Toast::success("Taken out").undo("Undo", |_, _| {}),
        Toast::failure("Not kept"),
        Toast::notice("Somebody asks"),
        Toast::running("Copying").share(0.4),
    ];
    for (at, said) in all.into_iter().enumerate() {
        say(said, cx);
        let (card, cross) = (
            format!("toast-{}", at + 1),
            format!("toast-{}-dismiss", at + 1),
        );
        let (whole, cross_at) = (bounds(&card, cx), bounds(&cross, cx));
        assert!(whole.contains(&cross_at.origin) && whole.contains(&cross_at.bottom_right()));
        cx.update(|window, cx| window.click(cross, cx));
        advance(cx, PANEL * 2);
        assert!(!there(&card, cx), "{card} is closed");
    }
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn three_at_most_the_newest_in_front(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    for number in 1..=4 {
        say(Toast::failure(format!("Not kept, {number}")), cx);
    }
    assert!(!there("toast-1", cx), "the fourth makes the first give way");
    let [third, second, front] = ["toast-2", "toast-3", "toast-4"].map(|id| bounds(id, cx));
    assert!(front.top() < second.top() && second.top() < third.top());
    assert!(front.bottom() < second.bottom() && second.bottom() < third.bottom());
    assert!(front.size.width > second.size.width && second.size.width > third.size.width);
    assert!(third.bottom() - front.bottom() < px(20.), "they only show");
    // A failure is never lost: there is room for it again.
    cx.update(|window, cx| window.click("toast-4-dismiss", cx));
    advance(cx, PANEL * 2);
    assert!(there("toast-1", cx) && !there("toast-4", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_pointer_unfolds_them_and_stops_their_time(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    say(Toast::success("One"), cx);
    say(Toast::success("Two, which says a little more"), cx);
    let one = bounds("toast-1", cx);
    hover("toast-2", cx);
    let (first, under) = (bounds("toast-2", cx), bounds("toast-1", cx));
    assert!(first.bottom() < under.top(), "one under the other");
    assert!(under.size.width < one.size.width, "at its own size");
    advance(cx, STAYS * 3);
    assert!(there("toast-1", cx) && there("toast-2", cx));
    // Both are answered where they are.
    cx.update(|window, cx| window.click("toast-1-dismiss", cx));
    advance(cx, PANEL * 2);
    assert!(!there("toast-1", cx) && there("toast-2", cx));
    away(cx);
    assert!(there("toast-2", cx), "it goes on with the time it had");
    advance(cx, STAYS);
    assert!(!there("toast-2", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_time_left_goes_around_what_can_be_undone(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let back = Rc::new(Cell::new(0));
    let undo = || {
        let back = back.clone();
        Toast::success("The note is forgotten").undo("Undo", move |_, _| back.set(back.get() + 1))
    };
    say(undo(), cx);
    assert!(there("toast-1-left", cx));
    let early = seen("toast-1-left").unwrap();
    advance(cx, SECOND * 2);
    let later = seen("toast-1-left").unwrap();
    let gone = 2. / UNDO_STAYS.as_secs_f32();
    assert!(
        early < 1. && (early - later - gone).abs() < 0.03,
        "{early} {later}"
    );
    hover("toast-1", cx);
    let held = seen("toast-1-left").unwrap();
    advance(cx, UNDO_STAYS);
    assert_eq!(seen("toast-1-left"), Some(held), "it stands still");
    cx.update(|window, cx| window.click("toast-1-action", cx));
    assert_eq!(back.get(), 1);
    advance(cx, PANEL * 2);
    assert!(!there("toast-1", cx));

    away(cx);
    say(undo(), cx);
    advance(cx, UNDO_STAYS);
    assert!(
        !there("toast-2", cx),
        "past its time it can no longer be undone"
    );
    assert_eq!(back.get(), 1);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    say(undo(), cx);
    advance(cx, SECOND);
    assert_eq!(seen("toast-3-left"), Some(1.), "nothing moves");
}

#[gpui_kit::test]
fn what_goes_on_ends_as_the_same_toast(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let goes = |share: f32| {
        Toast::running("Copying recipes")
            .detail("12 of 48 MB")
            .share(share)
            .keyed("copy")
    };
    say(goes(0.25), cx);
    let track = bounds("toast-1-bar", cx).size.width;
    let quarter = bounds("toast-1-bar-fill", cx).size.width;
    assert!((quarter - track * 0.25).abs() < px(1.));
    advance(cx, STAYS * 3);
    say(goes(0.5), cx);
    assert!((bounds("toast-1-bar-fill", cx).size.width - track * 0.5).abs() < px(1.));
    assert!(!there("toast-2", cx), "the same one");
    say(Toast::success("recipes is copied").keyed("copy"), cx);
    assert!(there("toast-1", cx) && !there("toast-1-bar", cx));
    assert!((bounds("toast-1", cx).size.height - px(44.)).abs() < px(1.));
    assert_eq!(pending_frames(cx), 0, "it no longer turns");
    advance(cx, STAYS);
    assert!(!there("toast-1", cx), "ended, it leaves");
}

#[gpui_kit::test]
fn a_toast_that_waits_for_an_answer_stays(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let asks = Toast::notice("Nina wants to send it")
        .leading(|_, _| {
            div()
                .id("who")
                .size(px(36.))
                .child(icon(Icon::Bell))
                .test_support()
                .into_any_element()
        })
        .quiet_action("Deny", |_, _| {})
        .primary_action("Allow", |_, _| {})
        .stays();
    say(asks, cx);
    let (who, words) = (bounds("who", cx), bounds("toast-1-title", cx));
    let deny = bounds("toast-1-action", cx);
    assert!(who.right() < words.left() && words.right() < deny.left());
    advance(cx, SECOND * 60);
    assert!(there("toast-1", cx));
}

#[gpui_kit::test]
fn a_toast_never_covers_a_field_nor_what_is_said_uncovered(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let place = |field: Option<f32>, answers: Option<f32>, cx: &mut VisualTestContext| {
        page.update(cx, |page, cx| {
            (page.field, page.answers) = (field, answers);
            cx.notify();
        });
        cx.run_until_parked();
        advance(cx, PANEL * 3);
    };
    place(Some(20.), None, cx);
    say(Toast::failure("Not kept"), cx);
    let field = bounds("field-frame", cx);
    assert!(
        bounds("toast-1", cx).top() >= field.bottom(),
        "it goes under"
    );

    // What comes where it is moves it, one after the other.
    place(Some(20.), Some(70.), cx);
    assert!(bounds("toast-1", cx).top() >= bounds("answers", cx).bottom());
    assert_eq!(pending_frames(cx), 0);

    // Nothing in its way: at the top.
    place(Some(300.), Some(400.), cx);
    assert!((bounds("toast-1", cx).top() - px(14.)).abs() < px(1.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_toast_never_covers_an_open_list(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    say(Toast::failure("Not kept"), cx);
    let open = |list: bool, cx: &mut VisualTestContext| {
        page.update(cx, |page, cx| {
            page.list = list;
            cx.notify();
        });
        cx.run_until_parked();
        advance(cx, PANEL * 3);
        bounds("toast-1", cx).top()
    };
    let closed = open(false, cx);

    // It was there first: it goes under the list that opens, and comes back once it is closed.
    let under = open(true, cx);
    assert!(under >= bounds("picker-menu", cx).bottom());
    assert_eq!(pending_frames(cx), 0);
    assert!((open(false, cx) - closed).abs() < px(1.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn escape_closes_the_one_in_front_once_nothing_else_is_open(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    say(Toast::failure("One"), cx);
    say(Toast::failure("Two"), cx);
    page.update(cx, |page, cx| {
        page.dialog = true;
        cx.notify();
    });
    cx.run_until_parked();
    advance(cx, PANEL * 2);
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(
        !page.read_with(cx, |page, _| page.dialog),
        "the dialog first"
    );
    assert!(there("toast-1", cx) && there("toast-2", cx));
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(there("toast-1", cx) && !there("toast-2", cx));
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(!there("toast-1", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_keyboard_reaches_them_and_goes_back_where_it_was(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    page.update(cx, |page, cx| {
        page.field = Some(300.);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let input = page.read(cx).input.clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        window.render_frame(cx);
    });
    say(Toast::failure("One"), cx);
    say(Toast::failure("Two"), cx);
    press("tab", cx);
    advance(cx, PANEL * 2);
    let there_first = ["toast-1-dismiss", "toast-2-dismiss"].map(|id| focused(id, cx));
    assert!(there_first.contains(&true), "Tab goes to them");
    assert!(
        bounds("toast-2", cx).bottom() < bounds("toast-1", cx).top(),
        "the keyboard unfolds them too"
    );
    for _ in 0..2 {
        press("escape", cx);
        advance(cx, PANEL * 2);
    }
    assert!(!there("toast-1", cx) && !there("toast-2", cx));
    let back = cx.update(|window, cx| {
        use gpui_kit::Focusable as _;
        let input = page.read(cx).input.clone();
        input.focus_handle(cx).is_focused(window)
    });
    assert!(back, "the focus is where it was");
}

#[gpui_kit::test]
fn in_a_narrow_window_the_buttons_go_under_the_words(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    cx.simulate_resize(size(px(360.), px(600.)));
    say(
        Toast::notice("Somebody asks for something that takes a few words to say")
            .detail("It says what it is about, on a line of its own.")
            .quiet_action("Not this time", |_, _| {})
            .primary_action("Yes, go on", |_, _| {})
            .stays(),
        cx,
    );
    let card = bounds("toast-1", cx);
    assert!(
        card.left() >= px(12.) && card.right() <= px(348.),
        "{card:?}"
    );
    let words = bounds("toast-1-detail", cx);
    for id in ["toast-1-action", "toast-1-action-2"] {
        let button = bounds(id, cx);
        assert!(
            button.top() >= words.bottom(),
            "{button:?} is under {words:?}"
        );
        assert!(card.contains(&button.origin) && card.contains(&button.bottom_right()));
    }
}

#[gpui_kit::test]
fn with_reduced_motion_they_are_simply_there(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.update(|_, cx| toast(Toast::failure("Not kept"), cx));
    advance(cx, HOVER / 4);
    let card = bounds("toast-1", cx);
    assert!((card.top() - px(14.)).abs() < px(1.), "{card:?}");
    cx.update(|window, cx| window.click("toast-1-dismiss", cx));
    cx.run_until_parked();
    assert!(!there("toast-1", cx), "and gone at once");
    advance(cx, HOVER);
    assert_eq!(pending_frames(cx), 0);
}
