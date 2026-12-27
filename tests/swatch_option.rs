//! An option of a select can lead with a round mark filled with a colour, on GPUI's test platform.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER};
use gpui_design_system::seen::{colour, seen};
use gpui_design_system::{Select, SelectOption};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, Hsla, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

const TEAL: Hsla = Hsla {
    h: 0.47,
    s: 0.6,
    l: 0.5,
    a: 1.,
};
const WHITE: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 1.,
    a: 1.,
};

struct Host {
    chosen: usize,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let options = [
            SelectOption::new("teal", "Teal").swatch(TEAL),
            SelectOption::new("white", "White").swatch(WHITE),
            SelectOption::new("other", "Other"),
        ];
        div()
            .w(px(700.))
            .p(px(16.))
            .child(Select::new("paint", options, self.chosen).fit())
    }
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host { chosen: 0 });
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, ENTER * 2);
    (view, cx)
}

#[gpui_kit::test]
fn an_option_leads_with_a_round_mark_of_its_colour(cx: &mut TestAppContext) {
    let (_, cx) = host(cx);
    assert_eq!(colour("paint-leading"), Some(TEAL), "on the field");
    cx.update(|window, cx| window.click("paint", cx));
    advance(cx, ENTER * 2);
    assert_eq!(colour("paint-teal-leading"), Some(TEAL));
    assert_eq!(colour("paint-white-leading"), Some(WHITE));
    assert_eq!(colour("paint-other-leading"), None);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_mark_of_the_field_follows_the_choice(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let mut choose = |at: usize| {
        view.update(cx, |host, cx| {
            host.chosen = at;
            cx.notify();
        });
        cx.update(|window, cx| window.render_frame(cx));
        advance(cx, HOVER / 3);
        let midway = seen("paint-leading");
        advance(cx, HOVER * 2);
        midway
    };
    let midway = choose(1).unwrap();
    assert!(midway < 1.0, "it fades in over HOVER: {midway}");
    assert_eq!(colour("paint-leading"), Some(WHITE));
    assert_eq!(seen("paint-leading"), Some(1.0));
}
