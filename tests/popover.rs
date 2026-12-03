//! An anchored popover: a panel under (or above) a trigger, on the list layer, that rises and
//! fades in over `PANEL`, fades out, closes on Escape, on a click outside and on the trigger
//! again, takes the focus in and gives it back, and draws no frame at rest.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{PANEL, RISE};
use gpui_design_system::{Align, Button, Icon, Popover, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, TestSupportExt as _,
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

struct Host {
    popover: Entity<Popover>,
    place: Place,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let spot = div().absolute().right(px(40.));
        let spot = match self.place {
            Place::Top => spot.top(px(10.)),
            Place::Bottom => spot.bottom(px(10.)),
        };
        div()
            .size_full()
            .relative()
            .child(spot.child(self.popover.clone()))
            .child(
                div()
                    .ml(px(20.))
                    .mt(px(200.))
                    .w(px(100.))
                    .child(Button::quiet("elsewhere", "Elsewhere").on_click(|_, _, _| {})),
            )
    }
}

fn content(picked: Rc<Cell<usize>>) -> impl Fn(&mut Window, &mut gpui_kit::App) -> AnyElement {
    move |_, _| {
        let (a, b) = (picked.clone(), picked.clone());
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

fn host(
    place: Place,
    picked: Rc<Cell<usize>>,
    cx: &mut TestAppContext,
) -> (Entity<Popover>, &mut VisualTestContext) {
    init(cx);
    let popover = Rc::new(std::cell::RefCell::new(None));
    let kept = popover.clone();
    let (_, cx) = cx.add_window_view(move |_, cx| {
        let entity = cx.new(|cx| {
            Popover::new(
                "pop",
                |open, toggle| {
                    Button::icon("bell", Icon::Bell, "Notifications")
                        .tooltip_hidden(open)
                        .on_click(move |_, window, cx| toggle(window, cx))
                        .into_any_element()
                },
                content(picked),
                cx,
            )
            .align(Align::End)
        });
        *kept.borrow_mut() = Some(entity.clone());
        Host {
            popover: entity,
            place,
        }
    });
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.update(|window, cx| window.render_frame(cx));
    let popover = popover.borrow().clone().unwrap();
    (popover, cx)
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn is_open(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    popover.read_with(cx, |popover, _| popover.is_open())
}

fn focused_in(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        popover
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
    })
}

fn focused_on_trigger(popover: &Entity<Popover>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| popover.read(cx).trigger_focus().is_focused(window))
}

#[gpui_kit::test]
fn a_popover_opens_under_its_trigger_and_rises_in(cx: &mut TestAppContext) {
    let (popover, cx) = host(Place::Top, Rc::default(), cx);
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

    // Its content is the owner's, and the focus is in.
    for id in ["line-a", "line-b", "apply", "later"] {
        let part = bounds(id, cx).unwrap();
        assert!(
            part.left() >= panel.left() && part.right() <= panel.right(),
            "{id} in {panel:?}"
        );
    }
    assert!(focused_in(&popover, cx), "the focus went in");
}

#[gpui_kit::test]
fn a_popover_closes_on_escape_outside_click_and_its_trigger(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(0));
    let (popover, cx) = host(Place::Top, picked.clone(), cx);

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
        assert!(
            focused_on_trigger(&popover, cx),
            "the focus is back after {name}"
        );
    }
    assert_eq!(picked.get(), 3, "the clicks inside reached the content");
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
