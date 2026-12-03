//! `Field::trailing`: content at the right end of a field's label line, on its baseline, that the
//! label gives way to and that never moves the input. On GPUI's test platform.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::Field;
use gpui_design_system::motion::{HOVER, TOOLTIP};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, TestSupportExt, VisualTestContext, Window, div, px, size,
};

const SHORT: &str = "Name";
const LONG: &str = "The name every other person sees beside the messages written from here";

/// What the trailing content is: nothing, a small mark, or something taller than the line.
#[derive(Clone, Copy, PartialEq)]
enum Trailing {
    Nothing,
    Mark,
    Tall,
}

struct Host {
    width: f32,
    label: &'static str,
    trailing: Trailing,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let field = Field::new(
            "name",
            self.label,
            div().id("name-input").h(px(34.)).w_full().test_support(),
        );
        let field = match self.trailing {
            Trailing::Nothing => field,
            Trailing::Mark => field.trailing(div().id("mark").w(px(90.)).h(px(16.)).test_support()),
            Trailing::Tall => field.trailing(div().id("mark").w(px(60.)).h(px(40.)).test_support()),
        };
        div().w(px(self.width)).child(field)
    }
}

fn open<'a>(
    width: f32,
    label: &'static str,
    trailing: Trailing,
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        width,
        label,
        trailing,
    });
    cx.simulate_resize(size(px(800.), px(400.)));
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx)
}

fn set(view: &Entity<Host>, trailing: Trailing, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.trailing = trailing;
            cx.notify();
        })
    });
    cx.update(|window, cx| window.render_frame(cx));
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> gpui_kit::Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

#[gpui_kit::test]
fn a_field_s_trailing_content_sits_on_its_label_line(cx: &mut TestAppContext) {
    let (_, cx) = open(300., SHORT, Trailing::Mark, cx);
    let (label, mark, input, field) = (
        bounds("name-label", cx),
        bounds("mark", cx),
        bounds("name-input", cx),
        bounds("name", cx),
    );
    assert!(mark.left() >= label.right(), "after the label, not over it");
    assert_eq!(mark.right(), field.right(), "at the right end of the line");
    assert!(
        mark.top() < label.bottom() && mark.bottom() > label.top(),
        "on the label's line: {mark:?} / {label:?}"
    );
    assert!(mark.bottom() <= input.top() + px(1.), "above the input");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_long_label_is_cut_before_the_trailing_content_never_under_it(cx: &mut TestAppContext) {
    let (_, cx) = open(240., LONG, Trailing::Mark, cx);
    let (label, mark, field) = (
        bounds("name-label", cx),
        bounds("mark", cx),
        bounds("name", cx),
    );
    assert!(
        label.right() <= mark.left(),
        "the label ends where the trailing content begins: {label:?} / {mark:?}"
    );
    assert_eq!(
        mark.right(),
        field.right(),
        "the trailing content keeps its room"
    );
    assert_eq!(mark.size.width, px(90.), "whole, not squeezed");

    cx.update(|window, cx| window.hover("name-label-text", cx));
    advance(cx, TOOLTIP + HOVER * 2);
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, _| {
        let tip = window.find("name-label-text-tooltip");
        assert_eq!(
            tip.label(),
            Some(LONG),
            "the label says itself whole when cut"
        );
    });
}

#[gpui_kit::test]
fn a_label_that_fits_is_not_cut(cx: &mut TestAppContext) {
    let (_, cx) = open(240., SHORT, Trailing::Mark, cx);
    cx.update(|window, cx| window.hover("name-label-text", cx));
    advance(cx, TOOLTIP + HOVER * 2);
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, _| assert!(window.try_find("name-label-text-tooltip").is_none()));
}

#[gpui_kit::test]
fn the_input_does_not_move_when_the_trailing_content_changes(cx: &mut TestAppContext) {
    let (view, cx) = open(300., SHORT, Trailing::Nothing, cx);
    let before = bounds("name-input", cx);
    for trailing in [
        Trailing::Mark,
        Trailing::Tall,
        Trailing::Mark,
        Trailing::Nothing,
    ] {
        set(&view, trailing, cx);
        advance(cx, HOVER);
        assert_eq!(bounds("name-input", cx), before, "the input stays put");
    }
}
