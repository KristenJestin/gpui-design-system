//! `Tabs` with something not kept in one of them: a dot stands where its cross is, fades into the
//! cross under the pointer, and the tab never changes its width for it.

mod common;

use common::{advance, init, init_look, pending_frames};
use gpui_design_system::motion::{HOVER, PANEL, TOOLTIP};
use gpui_design_system::seen::seen;
use gpui_design_system::{Corners, Look, Tabs};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, Modifiers, ParentElement, Pixels,
    Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};

const WORDS: &str = "changes not kept";
const LONG: &str = "The minutes of the meeting held on the first Monday of the month";

/// Two tabs that cannot be closed and two that can, some of them not kept.
struct Host {
    open: Vec<&'static str>,
    unkept: Vec<&'static str>,
    closed: Vec<usize>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let closed = cx.entity().downgrade();
        let mut tabs = Tabs::new("docs", "Documents", 0).on_close(move |index, _, cx| {
            closed
                .update(cx, |host, cx| {
                    host.closed.push(index);
                    host.open.remove(index);
                    cx.notify();
                })
                .ok();
        });
        for key in &self.open {
            let name = if *key == "minutes" { LONG } else { *key };
            tabs = tabs.tab(*key, name);
            if !["home", "about"].contains(key) {
                tabs = tabs.closable();
            }
            tabs = tabs.unkept(self.unkept.contains(key).then(|| SharedString::from(WORDS)));
        }
        div().w(px(900.)).child(tabs)
    }
}

fn host<'a>(
    unkept: &[&'static str],
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    let unkept = unkept.to_vec();
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|_| Host {
            open: vec!["home", "about", "letter", "notes", "minutes"],
            unkept,
            closed: Vec::new(),
        });
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    // Off the tabs: nothing is under the pointer.
    cx.simulate_mouse_move(point(px(0.), px(500.)), None, Modifiers::default());
    advance(cx, PANEL * 2);
    (built.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn change(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            f(host);
            cx.notify();
        })
    });
    frame(cx);
}

fn hover(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.hover(id, cx));
    frame(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

/// How far the dot and the cross of a tab were last drawn.
fn drawn(key: &str) -> (f32, f32) {
    let part = |name: &str| seen(SharedString::from(format!("docs-{key}-{name}"))).unwrap_or(0.);
    (part("dot"), part("cross"))
}

#[gpui_kit::test]
fn a_dot_stands_where_the_cross_is_and_the_tab_keeps_its_width(cx: &mut TestAppContext) {
    init(cx);
    let (view, cx) = host(&[], cx);
    let tab = bounds("docs-letter", cx);
    assert!(!there("docs-letter-dot", cx));
    assert_eq!(drawn("letter"), (0., 1.));
    change(&view, cx, |host| host.unkept = vec!["letter"]);
    advance(cx, PANEL * 2);
    assert_eq!(bounds("docs-letter", cx), tab);
    assert_eq!(drawn("letter"), (1., 0.));
    let (dot, cross) = (
        bounds("docs-letter-dot", cx),
        bounds("docs-letter-close", cx),
    );
    assert!(
        (dot.center().x - cross.center().x).abs() <= px(0.5),
        "{dot:?}"
    );
    assert!(
        (dot.center().y - cross.center().y).abs() <= px(0.5),
        "{dot:?}"
    );
    assert_eq!(drawn("notes"), (0., 1.), "another one has its cross");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn under_the_pointer_the_dot_fades_into_the_cross(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = host(&["home", "letter", "notes"], cx);
    // The chosen tab and another one.
    for key in ["letter", "notes"] {
        hover(&format!("docs-{key}"), cx);
        advance(cx, HOVER / 2);
        let (dot, cross) = drawn(key);
        assert!(
            dot > 0. && dot < 1. && cross > 0. && cross < 1.,
            "{key}: {dot} {cross}"
        );
        advance(cx, HOVER * 2);
        assert_eq!(drawn(key), (0., 1.), "{key}");
    }
    assert_eq!(drawn("letter"), (1., 0.), "the pointer has left");
    hover("docs-home", cx);
    advance(cx, HOVER * 2);
    assert_eq!(drawn("home").0, 1., "no cross to give its place to");
}

#[gpui_kit::test]
fn the_cross_is_pressed_before_it_is_seen(cx: &mut TestAppContext) {
    init(cx);
    let (view, cx) = host(&["letter"], cx);
    assert_eq!(drawn("letter"), (1., 0.));
    let at = bounds("docs-letter-close", cx).center();
    cx.simulate_click(at, Modifiers::default());
    frame(cx);
    cx.update(|_, cx| assert_eq!(view.read(cx).closed, [2]));
}

#[gpui_kit::test]
fn the_dot_fades_in_and_out(cx: &mut TestAppContext) {
    init(cx);
    let (view, cx) = host(&[], cx);
    change(&view, cx, |host| host.unkept = vec!["letter"]);
    advance(cx, PANEL / 2);
    let (dot, cross) = drawn("letter");
    assert!(
        dot > 0. && dot < 1. && cross > 0. && cross < 1.,
        "{dot} {cross}"
    );
    advance(cx, PANEL * 2);
    change(&view, cx, |host| host.unkept.clear());
    advance(cx, PANEL / 2);
    let (dot, _) = drawn("letter");
    assert!(dot > 0. && dot < 1., "{dot}");
    advance(cx, PANEL * 2);
    assert!(!there("docs-letter-dot", cx));
    assert_eq!(drawn("letter"), (0., 1.));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_dot_jumps(cx: &mut TestAppContext) {
    init(cx);
    let (view, cx) = host(&[], cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    change(&view, cx, |host| host.unkept = vec!["letter"]);
    assert_eq!(drawn("letter"), (1., 0.));
    hover("docs-letter", cx);
    frame(cx);
    assert_eq!(drawn("letter"), (0., 1.));
    change(&view, cx, |host| host.unkept.clear());
    assert!(!there("docs-letter-dot", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_dot_leaves_with_its_tab(cx: &mut TestAppContext) {
    init(cx);
    let (view, cx) = host(&["letter"], cx);
    change(&view, cx, |host| {
        host.open.retain(|key| *key != "letter");
    });
    advance(cx, PANEL / 4);
    assert!(there("docs-letter-dot", cx), "it goes with its tab");
    advance(cx, PANEL * 2);
    assert!(!there("docs-letter", cx) && !there("docs-letter-dot", cx));
    assert_eq!(pending_frames(cx), 0);
}

/// A dot after the words of a tab without a cross, inside the tab, which is no wider for it.
fn stands_in_the_end_padding(cx: &mut TestAppContext) {
    let (view, cx) = host(&[], cx);
    let tab = bounds("docs-home", cx);
    change(&view, cx, |host| host.unkept = vec!["home", "letter"]);
    advance(cx, PANEL * 2);
    assert_eq!(bounds("docs-home", cx), tab);
    let dot = bounds("docs-home-dot", cx);
    let padding = gpui_design_system::look::look().sizes.tab_padding;
    assert!(
        dot.left() >= tab.right() - padding && dot.right() <= tab.right(),
        "{dot:?} in the last {padding:?} of {tab:?}"
    );
    let (dot, cross) = (
        bounds("docs-letter-dot", cx),
        bounds("docs-letter-close", cx),
    );
    assert!(
        (dot.center().x - cross.center().x).abs() <= px(0.5),
        "{dot:?}"
    );
}

#[gpui_kit::test]
fn a_tab_that_is_not_closable_has_its_dot_in_its_end_padding(cx: &mut TestAppContext) {
    init(cx);
    stands_in_the_end_padding(cx);
}

#[gpui_kit::test]
fn the_dot_has_its_place_in_a_pixel_look(cx: &mut TestAppContext) {
    let pixel = Look {
        corners: Corners::Notch {
            step: px(2.),
            steps: 1,
        },
        border: px(2.),
        grid: Some(px(4.)),
        ..Look::default()
    };
    init_look(pixel, cx);
    stands_in_the_end_padding(cx);
}

#[gpui_kit::test]
fn the_words_are_in_the_tooltip_of_a_cut_name(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = host(&["minutes"], cx);
    hover("docs-minutes-name", cx);
    advance(cx, TOOLTIP + HOVER * 2);
    let said = format!("{LONG}\n{WORDS}");
    cx.update(|window, _| {
        assert_eq!(
            window.find("docs-minutes-name-tooltip").label(),
            Some(said.as_str())
        )
    });
}
