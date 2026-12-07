//! `Section::trailing` and `Section::under`: a mark at the right end of a section's title row, and
//! a line under its title and sentence with no gap of its own. A section without them is laid out
//! as before. On GPUI's test platform.

mod common;

use common::init;
use gpui_design_system::{Button, Section};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, TestSupportExt, VisualTestContext, Window, div, px, size,
};

/// What the section holds beside its title, sentence and content.
#[derive(Clone, Copy)]
struct Parts {
    trailing: bool,
    action: bool,
    under: bool,
}

struct Host(Parts);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let Parts {
            trailing,
            action,
            under,
        } = self.0;
        let mut section = Section::new("section", "Look").sentence("How every page looks.");
        if trailing {
            section = section.trailing(div().id("mark").w(px(90.)).h(px(16.)).test_support());
        }
        if action {
            section = section.action(Button::secondary("add", "Add"));
        }
        if under {
            section = section.under(
                div()
                    .id("under")
                    .pt(px(8.))
                    .child(div().h(px(18.)).child("Stays on this device."))
                    .test_support(),
            );
        }
        let section = section.child(div().id("content").h(px(40.)).test_support());
        // The section is as wide as what holds it: its edges are the host's.
        div().id("host").w(px(600.)).child(section).test_support()
    }
}

fn open(parts: Parts, cx: &mut TestAppContext) -> &mut VisualTestContext {
    init(cx);
    let (_, cx) = cx.add_window_view(move |_, _| Host(parts));
    cx.simulate_resize(size(px(800.), px(400.)));
    cx.update(|window, cx| window.render_frame(cx));
    cx
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> gpui_kit::Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

const NONE: Parts = Parts {
    trailing: false,
    action: false,
    under: false,
};

#[gpui_kit::test]
fn a_section_s_trailing_content_sits_at_the_right_of_its_title(cx: &mut TestAppContext) {
    let cx = open(
        Parts {
            trailing: true,
            ..NONE
        },
        cx,
    );
    let (section, title, mark) = (
        bounds("host", cx),
        bounds("section-title", cx),
        bounds("mark", cx),
    );
    assert_eq!(mark.right(), section.right(), "at the right end of the row");
    assert!(mark.left() >= title.right(), "after the title, not over it");
    assert_eq!(
        mark.center().y,
        title.center().y,
        "on the title's line, centred on it"
    );
}

#[gpui_kit::test]
fn a_section_s_trailing_content_comes_before_its_buttons(cx: &mut TestAppContext) {
    let cx = open(
        Parts {
            trailing: true,
            action: true,
            ..NONE
        },
        cx,
    );
    let (section, mark, add) = (bounds("host", cx), bounds("mark", cx), bounds("add", cx));
    assert_eq!(add.right(), section.right(), "the button keeps the end");
    assert!(mark.right() < add.left(), "the mark just before it");
}

#[gpui_kit::test]
fn what_is_under_a_section_s_title_follows_its_sentence(cx: &mut TestAppContext) {
    let cx = open(
        Parts {
            under: true,
            ..NONE
        },
        cx,
    );
    let (sentence, under, content) = (
        bounds("section-sentence", cx),
        bounds("under", cx),
        bounds("content", cx),
    );
    assert_eq!(under.top(), sentence.bottom(), "no gap of its own");
    assert_eq!(
        content.top(),
        under.bottom() + px(12.),
        "the content 12 px under"
    );
}

#[gpui_kit::test]
fn a_section_without_them_keeps_its_layout(cx: &mut TestAppContext) {
    let cx = open(NONE, cx);
    let (section, sentence, content) = (
        bounds("host", cx),
        bounds("section-sentence", cx),
        bounds("content", cx),
    );
    assert_eq!(
        sentence.top(),
        section.top() + px(30.) + px(6.),
        "the sentence 6 px under the row"
    );
    assert_eq!(
        content.top(),
        sentence.bottom() + px(12.),
        "the content 12 px under"
    );
}
