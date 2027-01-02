//! A list that opens under another element than its own trigger, on GPUI's test platform: a bar
//! whose select, list of shades and menu went into a "More" popover. A line of the popover
//! closes it and opens the list under "More", lined up with its end, the keyboard in it; Escape
//! gives the keyboard back to "More"; the application's key opens the select there too.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init};
use gpui_design_system::motion::PANEL;
use gpui_design_system::popover::Toggle;
use gpui_design_system::{
    Align, Button, Icon, ListAnchor, Menu, MenuItem, PointedList, PointedRow, Popover, Select,
    SelectOpener, SelectOption,
};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement, Pixels, Render, Styled, TestAppContext,
    VisualTestContext, WeakEntity, Window, actions, div, px, size,
};

actions!(list_under, [ChangeFruit]);

struct Bar {
    more: ListAnchor,
    popover: Entity<Popover>,
    opener: SelectOpener,
    /// The toggle of the list of shades, kept to open it from the popover.
    toggle: Rc<RefCell<Option<Toggle>>>,
    sort: Entity<Menu>,
    /// The three are in "More".
    folded: bool,
    elsewhere: FocusHandle,
}

impl Render for Bar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let under = self.folded.then_some(&self.more);
        let fruits = ["Lemon", "Lime", "Peach"].map(|name| SelectOption::new(name, name));
        let select = Select::new("fruit", fruits, 0)
            .compact()
            .opened_by(&self.opener)
            .under(under);
        let kept = self.toggle.clone();
        let rows = ["Amber", "Coral"].map(|name| PointedRow::new(name, name));
        let shades = PointedList::new("shades", "Shades", rows, move |open, toggle, _, _| {
            *kept.borrow_mut() = Some(toggle.clone());
            Button::secondary("shades-button", "Amber")
                .expanded(open)
                .track_focus(toggle.focus())
                .on_click(move |_, window, cx| toggle.call(window, cx))
                .into_any_element()
        })
        .current(Some(0))
        .under(under);
        div()
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(|bar, _: &ChangeFruit, window, cx| {
                bar.opener.open(window, cx);
            }))
            .child(
                div()
                    .id("elsewhere")
                    .track_focus(&self.elsewhere)
                    .size(px(20.)),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(8.))
                    .pr(px(16.))
                    .child(select)
                    .child(shades)
                    .child(self.sort.clone())
                    .child(self.more.around(self.popover.clone())),
            )
    }
}

/// A line of "More": it closes the popover, then opens what it stands for.
fn line(
    more: &WeakEntity<Popover>,
    id: &'static str,
    label: &'static str,
    then: impl Fn(&mut Window, &mut App) + 'static,
) -> MenuItem {
    let more = more.clone();
    MenuItem::new(id, label).on_click(move |window, cx| {
        more.update(cx, |more, cx| more.close(window, cx)).ok();
        then(window, cx);
    })
}

fn bar(folded: bool, cx: &mut TestAppContext) -> (Entity<Bar>, &mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("c", ChangeFruit, None)]));
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let bar = cx.new(|cx: &mut Context<Bar>| {
            let more = ListAnchor::new(Align::End);
            let opener = SelectOpener::new();
            let toggle: Rc<RefCell<Option<Toggle>>> = Rc::default();
            let sort = cx.new(|cx| {
                Menu::new("sort", "Sort", cx)
                    .entry("sort-name", "By name", None, |_, _| {})
                    .entry("sort-date", "By date", None, |_, _| {})
            });
            let (fruit, shades, sorts) = (opener.clone(), toggle.clone(), sort.clone());
            let popover = cx.new(|cx: &mut Context<Popover>| {
                let this = cx.weak_entity();
                Popover::new(
                    "more",
                    |open, toggle, _, _| {
                        let on = toggle.clone();
                        Button::icon("more", Icon::More, "More")
                            .tooltip_hidden(open)
                            .expanded(open)
                            .track_focus(toggle.focus())
                            .on_click(move |_, window, cx| on.call(window, cx))
                            .into_any_element()
                    },
                    move |_, _| {
                        let fruit = fruit.clone();
                        let shades = shades.clone();
                        let sorts = sorts.clone();
                        div()
                            .flex()
                            .flex_col()
                            .child(line(&this, "line-fruit", "Fruit…", move |window, cx| {
                                fruit.open(window, cx)
                            }))
                            .child(line(
                                &this,
                                "line-shades",
                                "Shades…",
                                move |window, cx| {
                                    let toggle = shades.borrow().clone();
                                    if let Some(toggle) = toggle {
                                        toggle.call(window, cx);
                                    }
                                },
                            ))
                            .child(line(&this, "line-sort", "Sort", move |window, cx| {
                                sorts.update(cx, |sort, cx| sort.open(window, cx))
                            }))
                            .into_any_element()
                    },
                    cx,
                )
            });
            Bar {
                more,
                popover,
                opener,
                toggle,
                sort,
                folded: false,
                elsewhere: cx.focus_handle(),
            }
        });
        built = Some(bar.clone());
        Root::new(bar, window, cx)
    });
    let bar = built.unwrap();
    cx.simulate_resize(size(px(900.), px(600.)));
    advance(cx, PANEL * 2);
    fold(&bar, folded, cx);
    (bar, cx)
}

/// Puts the three into "More", or gives them their place in the bar back.
fn fold(bar: &Entity<Bar>, folded: bool, cx: &mut VisualTestContext) {
    bar.update(cx, |bar, cx| {
        bar.folded = folded;
        let more = bar.more.clone();
        bar.sort
            .update(cx, |sort, cx| sort.under(folded.then_some(&more), cx));
        cx.notify();
    });
    advance(cx, PANEL * 2);
}

fn shown(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click(id, cx));
    advance(cx, PANEL * 2);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    advance(cx, PANEL * 2);
}

/// Opens "More" and picks its line `id`.
fn choose(id: &'static str, cx: &mut VisualTestContext) {
    click("more", cx);
    assert!(shown("more-menu", cx), "More opens");
    click(id, cx);
}

/// The list `list` hangs from `from`'s bottom edge, lined up with its right one.
fn hangs_from(list: &'static str, from: &'static str, cx: &mut VisualTestContext) {
    let (list_at, from_at) = (bounds(list, cx), bounds(from, cx));
    let apart = |a: Pixels, b: Pixels| f32::from(a - b).abs();
    assert!(
        apart(list_at.top(), from_at.bottom()) <= 1.,
        "{list} hangs from {from}: {list_at:?} under {from_at:?}"
    );
    assert!(
        apart(list_at.right(), from_at.right()) <= 1.,
        "{list} lines up with the end of {from}: {list_at:?} under {from_at:?}"
    );
}

fn more_focused(bar: &Entity<Bar>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        let focus = bar.read(cx).popover.read(cx).trigger_focus();
        focus.is_focused(window)
    })
}

#[gpui_kit::test]
fn a_select_opens_under_another_element(cx: &mut TestAppContext) {
    let (bar, cx) = bar(true, cx);
    assert!(!shown("fruit", cx), "its field is in More, not drawn");
    choose("line-fruit", cx);
    assert!(!shown("more-menu", cx), "More closed");
    assert!(
        shown("fruit-menu", cx),
        "the click that chose the line left it open"
    );
    hangs_from("fruit-menu", "more", cx);

    // The window widens while it is open: the field comes back, and the list is under it alone.
    fold(&bar, false, cx);
    assert!(shown("fruit-menu", cx), "it stays open");
    let (list, field) = (bounds("fruit-menu", cx), bounds("fruit", cx));
    assert!(
        f32::from(list.top() - field.bottom()).abs() <= 1.,
        "under its field now: {list:?} under {field:?}"
    );
    press("escape", cx);
    assert!(!shown("fruit-menu", cx));
}

#[gpui_kit::test]
fn a_pointed_list_opens_under_another_element(cx: &mut TestAppContext) {
    let (_, cx) = bar(true, cx);
    assert!(!shown("shades-button", cx), "its trigger is in More");
    choose("line-shades", cx);
    assert!(
        shown("shades-menu", cx),
        "the click that chose the line left it open"
    );
    hangs_from("shades-menu", "more", cx);
}

#[gpui_kit::test]
fn a_menu_opens_under_another_element(cx: &mut TestAppContext) {
    let (_, cx) = bar(true, cx);
    assert!(!shown("sort", cx), "its button is in More");
    choose("line-sort", cx);
    assert!(
        shown("sort-menu", cx),
        "the click that chose the line left it open"
    );
    hangs_from("sort-menu", "more", cx);
}

#[gpui_kit::test]
fn a_list_under_another_element_gives_the_keyboard_back_to_it(cx: &mut TestAppContext) {
    let (bar, cx) = bar(true, cx);
    for (line, list) in [
        ("line-fruit", "fruit-menu"),
        ("line-shades", "shades-menu"),
        ("line-sort", "sort-menu"),
    ] {
        choose(line, cx);
        assert!(shown(list, cx), "{line} opens {list}");
        assert!(!more_focused(&bar, cx), "the keyboard is in {list}");
        press("escape", cx);
        assert!(!shown(list, cx), "Escape closes {list}");
        assert!(
            more_focused(&bar, cx),
            "{list} gives the keyboard back to More"
        );
    }
}

#[gpui_kit::test]
fn the_opener_of_a_select_works_while_its_trigger_is_not_drawn(cx: &mut TestAppContext) {
    let (bar, cx) = bar(true, cx);
    cx.update(|window, cx| {
        let elsewhere = bar.read(cx).elsewhere.clone();
        window.focus(&elsewhere, cx);
    });
    press("c", cx);
    assert!(!shown("fruit", cx), "its field is not drawn");
    assert!(shown("fruit-menu", cx), "the key opens it");
    hangs_from("fruit-menu", "more", cx);
    press("escape", cx);
    assert!(!shown("fruit-menu", cx));
    let back = cx.update(|window, cx| bar.read(cx).elsewhere.is_focused(window));
    assert!(back, "the keyboard is back where it was");
}
