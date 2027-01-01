//! The space an application wants between two lines one can touch: the kit's lists, menus and
//! choices keep it, none when it gives none, and a line that folds away takes it with it.

mod common;

use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, PANEL};
use gpui_design_system::{
    Dropdown, Icon, Identity, Look, Menu, MenuItem, RadioChoices, Select, SelectOption, Subject,
    Subjects, Tokens, Typeset, tokens,
};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement, Pixels,
    Render, ScrollHandle, Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};

const GAP: Pixels = px(2.);

type Draw = Rc<dyn Fn(&mut Window, &mut Context<Host>) -> AnyElement>;

struct Host {
    draw: Draw,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = (self.draw.clone())(window, cx);
        div().w(px(500.)).p(px(16.)).child(content)
    }
}

fn host(
    apart: Option<Pixels>,
    cx: &mut TestAppContext,
    draw: impl Fn(&mut Window, &mut Context<Host>) -> AnyElement + 'static,
) -> &mut VisualTestContext {
    match apart {
        Some(gap) => {
            let identity = Identity::new("Kit");
            let tokens = Tokens::new().apart(gap);
            cx.update(|cx| {
                let (look, typeset) = (Look::default(), Typeset::default());
                gpui_design_system::init_with_tokens(identity, look, typeset, tokens, cx)
            });
            cx.run_until_parked();
        }
        None => init(cx),
    }
    let (_, cx) = cx.add_window_view(move |_, _| Host {
        draw: Rc::new(draw),
    });
    cx.simulate_resize(size(px(1000.), px(900.)));
    settle(cx);
    cx
}

fn settle(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2 + ENTER * 2);
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.click(id, cx));
    settle(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

/// What is between each of `ids` and the next.
fn between(ids: &[&str], cx: &mut VisualTestContext) -> Vec<Pixels> {
    let at: Vec<Bounds<Pixels>> = ids.iter().map(|id| bounds(id, cx)).collect();
    at.windows(2)
        .map(|two| two[1].top() - two[0].bottom())
        .collect()
}

fn days(n: usize) -> impl Iterator<Item = SelectOption> {
    (1..=n).map(|day| SelectOption::new(format!("{day}"), format!("Day {day}")))
}

fn menu(kept: &std::cell::RefCell<Option<Entity<Menu>>>, cx: &mut Context<Host>) -> Entity<Menu> {
    kept.borrow_mut()
        .get_or_insert_with(|| {
            cx.new(|cx| {
                Menu::new("more", "More", cx)
                    .entry("edit", "Edit", Some(Icon::Text), |_, _| {})
                    .entry("copy", "Copy", Some(Icon::Copy), |_, _| {})
                    .danger("remove", "Remove", |_, _| {})
            })
        })
        .clone()
}

#[gpui_kit::test]
fn an_application_that_gives_none_has_its_lines_as_before(cx: &mut TestAppContext) {
    let kept = Default::default();
    let cx = host(None, cx, move |_, cx| {
        div()
            .child(Select::new("day", days(3), 0))
            .child(menu(&kept, cx))
            .into_any_element()
    });
    assert_eq!(tokens().lines_apart(), px(0.));
    click("day", cx);
    assert_eq!(between(&["day-1", "day-2", "day-3"], cx), [px(0.), px(0.)]);
    let (list, last) = (bounds("day-menu", cx), bounds("day-3", cx));
    assert_eq!(
        list.bottom() - last.bottom(),
        px(5.),
        "its padding, its edge"
    );
    click("day", cx);
    click("more", cx);
    assert_eq!(between(&["edit", "copy"], cx), [px(0.)]);
    assert_eq!(between(&["copy", "remove"], cx), [px(9.)], "a rule");
}

#[gpui_kit::test]
fn two_lines_of_each_list_are_the_same_space_apart(cx: &mut TestAppContext) {
    let (kept, scroll) = (Default::default(), ScrollHandle::new());
    let cx = host(Some(GAP), cx, move |_, cx| {
        div()
            .child(Select::new("day", days(3), 0))
            .child(
                Dropdown::new("where", "Where")
                    .open(true)
                    .entries(["a", "b"].map(|name| MenuItem::new(format!("where-{name}"), name))),
            )
            .child(
                RadioChoices::new("kind", "Kind")
                    .choice("one", "One", "Alone")
                    .choice("two", "Two", "Together"),
            )
            .child(
                Subjects::new("pages", "Pages", &scroll, px(400.))
                    .subject(Subject::new("look", "Look"))
                    .subject(Subject::new("rooms", "Rooms")),
            )
            .child(menu(&kept, cx))
            .into_any_element()
    });
    assert_eq!(between(&["where-a", "where-b"], cx), [GAP]);
    assert_eq!(between(&["kind-one", "kind-two"], cx), [GAP]);
    assert_eq!(
        between(&["pages-subject-look", "pages-subject-rooms"], cx),
        [GAP]
    );
}

#[gpui_kit::test]
fn a_menu_keeps_the_space_between_its_entries_and_none_more_around_its_rule(
    cx: &mut TestAppContext,
) {
    let kept = Default::default();
    let cx = host(Some(GAP), cx, move |_, cx| {
        menu(&kept, cx).into_any_element()
    });
    click("more", cx);
    assert_eq!(between(&["edit", "copy"], cx), [GAP]);
    assert_eq!(between(&["copy", "remove"], cx), [px(9.)]);
}

#[gpui_kit::test]
fn a_list_of_eight_lines_does_not_scroll_for_it(cx: &mut TestAppContext) {
    let cx = host(Some(GAP), cx, |_, _| {
        Select::new("day", days(8), 0).into_any_element()
    });
    click("day", cx);
    assert_eq!(between(&["day-1", "day-2"], cx), [GAP]);
    let (list, last) = (bounds("day-menu", cx), bounds("day-8", cx));
    assert_eq!(
        list.bottom() - last.bottom(),
        px(5.),
        "nothing more at its end"
    );
    assert_eq!(
        gpui_design_system::seen::seen("day-list-scrollbar"),
        Some(0.)
    );
}

#[gpui_kit::test]
fn a_line_that_folds_away_takes_its_space_with_it(cx: &mut TestAppContext) {
    let cx = host(Some(GAP), cx, |_, _| {
        let names = ["Atlas", "Bern", "Atoll"].map(|name| SelectOption::new(name, name));
        Select::new("name", names, 0)
            .searchable("Search")
            .into_any_element()
    });
    click("name", cx);
    assert_eq!(
        between(&["name-Atlas", "name-Bern", "name-Atoll"], cx),
        [GAP, GAP]
    );
    cx.update(|window, cx| window.input("at", cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL / 3);
    let folding = between(&["name-Atlas", "name-Atoll"], cx)[0];
    settle(cx);
    let folded = between(&["name-Atlas", "name-Atoll"], cx)[0];
    assert!(folding > folded, "{folding} then {folded}");
    assert_eq!(folded, GAP);
    assert_eq!(pending_frames(cx), 0);
}
