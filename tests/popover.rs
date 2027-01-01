//! An anchored popover: a panel under (or above) a trigger, on the list layer, that rises and
//! fades in over `PANEL`, fades out, closes on Escape, on a click outside and on the trigger
//! again, takes the focus into its content and gives it back to the trigger button, and draws no
//! frame at rest. Its trigger and its content read the owner's state.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, flick, init, pending_frames};
use gpui_design_system::motion::{PANEL, RISE};
use gpui_design_system::{
    Align, Badge, Button, DotKind, Icon, Popover, ProgressRing, dismiss_top_overlay, palette, seen,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, Modifiers, ParentElement, Pixels, Render,
    StatefulInteractiveElement as _, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, px, size,
};

/// A way to close the popover.
type Close = fn(&mut VisualTestContext);

/// Where the trigger is in a 600 x 400 window.
#[derive(Clone, Copy)]
enum Place {
    Top,
    Bottom,
}

/// What the owner keeps and both the trigger and the content read.
struct State {
    dot: Option<DotKind>,
    share: f32,
    /// How wide the content's bar is.
    bar: f32,
}

struct Host {
    popover: Entity<Popover>,
    place: Place,
    /// Somewhere else the focus can be, to see that a popover closed by a navigation leaves it.
    other: FocusHandle,
    /// How many times the block behind the popover was clicked, and how many times the pointer
    /// moved over it.
    behind: Rc<Cell<[usize; 2]>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (clicked, moved) = (self.behind.clone(), self.behind.clone());
        let spot = div().absolute().right(px(40.));
        let spot = match self.place {
            Place::Top => spot.top(px(10.)),
            Place::Bottom => spot.bottom(px(10.)),
        };
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("behind")
                    .absolute()
                    .size_full()
                    .on_click(move |_, _, _| {
                        let [clicks, moves] = clicked.get();
                        clicked.set([clicks + 1, moves]);
                    })
                    .on_mouse_move(move |_, _, _| {
                        let [clicks, moves] = moved.get();
                        moved.set([clicks, moves + 1]);
                    })
                    .test_support(),
            )
            .child(spot.child(self.popover.clone()))
            .child(
                div()
                    .id("other")
                    .track_focus(&self.other)
                    .ml(px(20.))
                    .mt(px(100.))
                    .w(px(100.))
                    .child("Other"),
            )
            .child(
                div()
                    .ml(px(20.))
                    .mt(px(100.))
                    .w(px(100.))
                    .child(Button::quiet("elsewhere", "Elsewhere").on_click(|_, _, _| {})),
            )
    }
}

fn content(
    state: Entity<State>,
    picked: Rc<Cell<usize>>,
) -> impl Fn(&mut Window, &mut gpui_kit::App) -> AnyElement {
    move |_, cx| {
        let (a, b) = (picked.clone(), picked.clone());
        let bar = state.read(cx).bar;
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .child(
                div()
                    .id("line-a")
                    .child("Something is ready")
                    .test_support(),
            )
            .child(
                div()
                    .id("line-b")
                    .child("It takes a moment to apply")
                    .test_support(),
            )
            .child(div().id("bar").h(px(4.)).w(px(bar)).test_support())
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        Button::primary("apply", "Apply")
                            .on_click(move |_, _, _| a.set(a.get() + 1)),
                    )
                    .child(
                        Button::quiet("later", "Later")
                            .on_click(move |_, _, _| b.set(b.get() + 10)),
                    ),
            )
            .into_any_element()
    }
}

struct Built {
    popover: Entity<Popover>,
    state: Entity<State>,
    other: FocusHandle,
    behind: Rc<Cell<[usize; 2]>>,
}

fn host(
    place: Place,
    picked: Rc<Cell<usize>>,
    cx: &mut TestAppContext,
) -> (Built, &mut VisualTestContext) {
    init(cx);
    let behind = Rc::new(Cell::new([0, 0]));
    let kept = Rc::new(std::cell::RefCell::new(None));
    let keep = kept.clone();
    let under = behind.clone();
    let (_, cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|_| State {
            dot: None,
            share: 0.0,
            bar: 40.,
        });
        let read = state.clone();
        let popover = cx.new(|cx| {
            Popover::new(
                "pop",
                move |open, toggle, _, cx| {
                    // The trigger reads the owner's state on every frame.
                    let (dot, share) = {
                        let state = read.read(cx);
                        (state.dot, state.share)
                    };
                    let on = toggle.clone();
                    Button::icon("bell", Icon::Bell, "Notifications")
                        .tooltip_hidden(open)
                        .when_some(dot, |button, kind| button.badge(Badge::dot(kind)))
                        .when(share > 0.0, |button| {
                            button.ring(ProgressRing::new("pull", share))
                        })
                        .track_focus(toggle.focus())
                        .on_click(move |_, window, cx| on.call(window, cx))
                        .into_any_element()
                },
                content(state.clone(), picked),
                cx,
            )
            .align(Align::End)
        });
        let other = cx.focus_handle();
        *keep.borrow_mut() = Some(Built {
            popover: popover.clone(),
            state,
            other: other.clone(),
            behind: under.clone(),
        });
        Host {
            popover,
            place,
            other,
            behind: under,
        }
    });
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.update(|window, cx| window.render_frame(cx));
    let built = kept.borrow_mut().take().unwrap();
    (built, cx)
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn is_open(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    popover.read_with(cx, |popover, _| popover.is_open())
}

/// Whether the focus is in the popover's content: on a handle that is the panel's, whose
/// subtree does not hold the trigger.
fn focused_in_content(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        let content = popover.read(cx).focus_handle(cx);
        let trigger = popover.read(cx).trigger_focus();
        content.contains_focused(window, cx) && !content.contains(&trigger, window)
    })
}

/// Whether the focus is on the trigger button itself (which Enter and Space press).
fn focused_on_trigger(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| popover.read(cx).trigger_focus().is_focused(window))
}

fn change(built: &Built, f: impl FnOnce(&mut State), cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        built.state.update(cx, |state, cx| {
            f(state);
            cx.notify();
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn a_popover_opens_under_its_trigger_and_rises_in(cx: &mut TestAppContext) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    let popover = built.popover;
    assert!(bounds("pop-menu", cx).is_none(), "closed, nothing is drawn");
    cx.update(|window, cx| window.click("bell", cx));
    assert!(is_open(&popover, cx));

    // It rises while it fades in.
    advance(cx, PANEL / 4);
    let coming = bounds("pop-menu", cx).unwrap().top();
    let part = seen::seen("pop-fade").unwrap();
    assert!(part > 0.0 && part < 1.0, "{part}");
    advance(cx, PANEL * 2);
    let panel = bounds("pop-menu", cx).unwrap();
    assert!(
        coming > panel.top(),
        "it rose: {coming:?} to {:?}",
        panel.top()
    );
    assert!(coming - panel.top() <= px(RISE), "by RISE at most");
    assert_eq!(seen::seen("pop-fade"), Some(1.0));

    // Under the trigger, lined up with its right edge, as wide as its content (not the window).
    let trigger = bounds("bell", cx).unwrap();
    assert!(
        panel.top() >= trigger.bottom() && panel.top() - trigger.bottom() < px(12.),
        "{panel:?} under {trigger:?}"
    );
    assert_eq!(panel.right(), trigger.right(), "lined up on the right");
    assert!(
        panel.size.width > px(120.) && panel.size.width < px(420.),
        "from its content: {panel:?}"
    );

    // Its content is the owner's.
    for id in ["line-a", "line-b", "apply", "later"] {
        let part = bounds(id, cx).unwrap();
        assert!(
            part.left() >= panel.left() && part.right() <= panel.right(),
            "{id} in {panel:?}"
        );
    }
}

#[gpui_kit::test]
fn a_popover_takes_the_focus_into_its_content_and_gives_it_back_to_its_trigger_button(
    cx: &mut TestAppContext,
) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    let popover = built.popover;

    let closes: [(&str, Close); 3] = [
        ("Escape", |cx| {
            cx.update(|window, cx| window.press("escape", cx))
        }),
        ("a click outside", |cx| {
            cx.update(|window, cx| window.click("elsewhere", cx))
        }),
        ("its trigger again", |cx| {
            cx.update(|window, cx| window.click("bell", cx))
        }),
    ];
    for (name, close) in closes {
        cx.update(|window, cx| window.click("bell", cx));
        advance(cx, PANEL * 2);
        assert!(
            focused_in_content(&popover, cx) && !focused_on_trigger(&popover, cx),
            "the focus is in the content, not on the trigger, before {name}"
        );
        close(cx);
        advance(cx, PANEL * 2);
        assert!(!is_open(&popover, cx), "closed by {name}");
        assert!(
            focused_on_trigger(&popover, cx),
            "the focus is on the trigger button after {name}"
        );
    }

    // The button is what has it: Enter and Space press it, so they open the popover again.
    for key in ["enter", "space"] {
        cx.update(|window, cx| window.press(key, cx));
        assert!(is_open(&popover, cx), "{key} on the trigger opens it");
        advance(cx, PANEL * 2);
        cx.update(|window, cx| window.press("escape", cx));
        advance(cx, PANEL * 2);
        assert!(!is_open(&popover, cx));
    }
}

#[gpui_kit::test]
fn a_popover_closed_by_a_navigation_leaves_the_focus_alone(cx: &mut TestAppContext) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    let (popover, other) = (built.popover, built.other);
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    // The owner moved the focus on, to somewhere else, as it navigates.
    cx.update(|window, cx| window.focus(&other, cx));
    assert!(cx.update(|window, _| other.is_focused(window)));

    assert!(cx.update(dismiss_top_overlay));
    assert!(!is_open(&popover, cx), "closed");
    advance(cx, PANEL * 2);
    assert!(
        cx.update(|window, _| other.is_focused(window)),
        "the focus stays where the owner put it"
    );
    assert!(
        !focused_on_trigger(&popover, cx),
        "not taken by the trigger"
    );
}

#[gpui_kit::test]
fn a_popover_closes_on_escape_outside_click_and_its_trigger(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(0));
    let (built, cx) = host(Place::Top, picked.clone(), cx);
    let popover = built.popover;

    let closes: [(&str, Close); 3] = [
        ("Escape", |cx| {
            cx.update(|window, cx| window.press("escape", cx))
        }),
        ("a click outside", |cx| {
            cx.update(|window, cx| window.click("elsewhere", cx))
        }),
        ("its trigger again", |cx| {
            cx.update(|window, cx| window.click("bell", cx))
        }),
    ];
    for (name, close) in closes {
        cx.update(|window, cx| window.click("bell", cx));
        advance(cx, PANEL * 2);
        assert!(is_open(&popover, cx), "open before {name}");

        // A click inside does not close it.
        cx.update(|window, cx| window.click("apply", cx));
        advance(cx, PANEL);
        assert!(is_open(&popover, cx), "a click inside leaves it open");

        close(cx);
        assert!(!is_open(&popover, cx), "closed by {name}");
        advance(cx, PANEL / 4);
        let fading = seen::seen("pop-fade").unwrap();
        assert!(fading > 0.0 && fading < 1.0, "it fades out: {fading}");
        assert!(
            bounds("pop-menu", cx).is_some(),
            "still drawn while it fades"
        );
        advance(cx, PANEL * 2);
        assert!(bounds("pop-menu", cx).is_none(), "gone after {name}");
    }
    assert_eq!(picked.get(), 3, "the clicks inside reached the content");
}

/// Opens the popover, closes it with Escape, and lets a third of the close go by: the panel is
/// still drawn, leaving. Where it is.
fn leaving(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    assert!(is_open(popover, cx));
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL / 3);
    bounds("pop-menu", cx).expect("it is still leaving")
}

#[gpui_kit::test]
fn a_click_at_once_behind_a_popover_closed_by_escape_is_for_what_is_behind(
    cx: &mut TestAppContext,
) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    let panel = leaving(&built.popover, cx);
    let before = built.behind.get()[0];
    flick(panel.center(), panel.center(), cx);
    assert_eq!(built.behind.get()[0], before + 1);
}

#[gpui_kit::test]
fn a_move_at_once_behind_a_popover_closed_by_escape_is_seen_by_what_is_behind(
    cx: &mut TestAppContext,
) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    let panel = leaving(&built.popover, cx);
    let before = built.behind.get()[1];
    cx.simulate_mouse_move(panel.center(), None, Modifiers::default());
    assert!(built.behind.get()[1] > before);
}

#[gpui_kit::test]
fn a_button_of_a_popover_that_fades_does_nothing(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(0));
    let (built, cx) = host(Place::Top, picked.clone(), cx);
    leaving(&built.popover, cx);
    cx.update(|window, cx| window.click("apply", cx));
    cx.update(|window, cx| window.click("later", cx));
    assert_eq!(picked.get(), 0, "neither button was pressed");
}

#[gpui_kit::test]
fn a_click_outside_an_open_popover_only_closes_it(cx: &mut TestAppContext) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    let before = built.behind.get()[0];
    cx.update(|window, cx| {
        window.click_at("pop-backdrop", gpui_kit::point(px(100.), px(300.)), cx)
    });
    advance(cx, PANEL * 2);
    assert!(!is_open(&built.popover, cx));
    assert_eq!(
        built.behind.get()[0],
        before,
        "the block behind took nothing"
    );
}

#[gpui_kit::test]
fn a_popover_opens_above_when_there_is_no_room_below(cx: &mut TestAppContext) {
    let (_, cx) = host(Place::Bottom, Rc::default(), cx);
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    let (panel, trigger) = (bounds("pop-menu", cx).unwrap(), bounds("bell", cx).unwrap());
    assert!(
        panel.bottom() <= trigger.top(),
        "{panel:?} above {trigger:?}"
    );
    assert!(trigger.top() - panel.bottom() < px(12.), "close to it");
    assert!(panel.top() >= px(0.), "inside the window");
}

#[gpui_kit::test]
fn a_popover_redraws_nothing_at_rest(cx: &mut TestAppContext) {
    let (_, cx) = host(Place::Top, Rc::default(), cx);
    assert_eq!(pending_frames(cx), 0, "closed");
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "open");
    cx.update(|window, cx| window.press("escape", cx));
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "closed again");
}

#[gpui_kit::test]
fn a_trigger_follows_the_state_of_its_owner(cx: &mut TestAppContext) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    let p = cx.update(|_, cx| palette(cx));
    assert!(bounds("bell-dot", cx).is_none(), "no state, no dot");
    assert!(seen::seen("pull").is_none(), "and no ring");

    // The dot follows an entity of the owner, popover closed.
    change(&built, |state| state.dot = Some(DotKind::Needs), cx);
    advance(cx, PANEL * 2);
    assert_eq!(seen::colour("bell-dot-fill"), Some(p.wait));
    change(&built, |state| state.dot = Some(DotKind::Run), cx);
    advance(cx, PANEL * 2);
    assert_eq!(seen::colour("bell-dot-fill"), Some(p.run), "it changed");

    // So does the ring.
    change(&built, |state| state.share = 0.3, cx);
    advance(cx, PANEL * 2);
    assert_eq!(seen::seen("pull"), Some(0.3));
    change(&built, |state| state.share = 0.7, cx);
    advance(cx, PANEL * 2);
    assert_eq!(seen::seen("pull"), Some(0.7));

    // Open, it still follows; and the dot still goes away.
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    change(&built, |state| state.dot = Some(DotKind::Ok), cx);
    advance(cx, PANEL * 2);
    assert_eq!(seen::colour("bell-dot-fill"), Some(p.ok), "while open");
    change(&built, |state| state.dot = None, cx);
    advance(cx, PANEL * 2);
    assert!(bounds("bell-dot", cx).is_none(), "gone");
    assert_eq!(pending_frames(cx), 0, "and at rest");
}

#[gpui_kit::test]
fn the_content_shows_what_changes_while_it_is_open(cx: &mut TestAppContext) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    cx.update(|window, cx| window.click("bell", cx));
    advance(cx, PANEL * 2);
    assert_eq!(bounds("bar", cx).unwrap().size.width, px(40.));

    change(&built, |state| state.bar = 90., cx);
    advance(cx, PANEL);
    assert_eq!(
        bounds("bar", cx).unwrap().size.width,
        px(90.),
        "the content read the entity again"
    );
    assert_eq!(pending_frames(cx), 0, "and rests");
}

#[gpui_kit::test]
fn with_reduced_motion_a_popover_jumps(cx: &mut TestAppContext) {
    let (built, cx) = host(Place::Top, Rc::default(), cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let popover = built.popover;

    cx.update(|window, cx| window.click("bell", cx));
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(seen::seen("pop-fade"), Some(1.0), "in at once");
    let (panel, trigger) = (bounds("pop-menu", cx).unwrap(), bounds("bell", cx).unwrap());
    assert!(panel.top() - trigger.bottom() < px(12.), "and in place");

    cx.update(|window, cx| window.press("escape", cx));
    cx.update(|window, cx| window.render_frame(cx));
    assert!(!is_open(&popover, cx));
    assert!(bounds("pop-menu", cx).is_none(), "gone at once");
}
