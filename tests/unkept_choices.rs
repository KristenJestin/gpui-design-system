//! `Segmented` with something not kept behind one of its choices: a dot stands in the corner of its
//! segment, fades as it comes and goes, and moves nothing.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::Segmented;
use gpui_design_system::motion::PANEL;
use gpui_design_system::seen::seen;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};

struct Host {
    chosen: usize,
    unkept: Vec<usize>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = cx.entity().downgrade();
        let options = [("letter", "Letter"), ("notes", "Notes")];
        let mut sides =
            Segmented::new("side", "Side", options, self.chosen).on_choose(move |index, _, cx| {
                host.update(cx, |host, cx| {
                    host.chosen = index;
                    cx.notify();
                })
                .ok();
            });
        for index in &self.unkept {
            sides = sides.unkept(*index, "changes not kept");
        }
        div().w(px(400.)).flex().child(sides)
    }
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|_| Host {
            chosen: 0,
            unkept: Vec::new(),
        });
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
}

fn change(view: &Entity<Host>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Host)) {
    view.update(cx, |host, cx| {
        f(host);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.try_find(id).is_some())
}

#[gpui_kit::test]
fn a_dot_stands_in_the_corner_of_a_choice_that_is_not_kept(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let (side, notes) = (bounds("side", cx), bounds("side-notes", cx));
    assert!(!there("side-notes-dot", cx));
    change(&view, cx, |host| host.unkept = vec![1]);
    advance(cx, PANEL * 2);
    let dot = bounds("side-notes-dot", cx);
    assert!(dot.right() < notes.right() && dot.left() > notes.center().x);
    assert!(dot.top() > notes.top() && dot.bottom() < notes.center().y);
    assert!(!there("side-letter-dot", cx));
    // Nothing moved for it, and it is there on the chosen one too.
    assert_eq!(
        (bounds("side", cx), bounds("side-notes", cx)),
        (side, notes)
    );
    cx.update(|window, cx| window.click("side-notes", cx));
    advance(cx, PANEL * 2);
    assert_eq!(view.read_with(cx, |host, _| host.chosen), 1);
    assert!(there("side-notes-dot", cx));
    change(&view, cx, |host| host.unkept = vec![0, 1]);
    advance(cx, PANEL * 2);
    assert!(there("side-letter-dot", cx) && there("side-notes-dot", cx));
}

#[gpui_kit::test]
fn the_dot_of_a_choice_fades_in_and_out(cx: &mut TestAppContext) {
    let (view, cx) = host(cx);
    let shown = || seen("side-notes-dot").unwrap_or(0.);
    assert_eq!(shown(), 0.);
    change(&view, cx, |host| host.unkept = vec![1]);
    advance(cx, PANEL / 2);
    assert!(shown() > 0. && shown() < 1., "{}", shown());
    advance(cx, PANEL * 2);
    assert_eq!(shown(), 1.);
    change(&view, cx, |host| host.unkept.clear());
    advance(cx, PANEL / 2);
    assert!(shown() > 0. && shown() < 1., "{}", shown());
    advance(cx, PANEL * 2);
    assert_eq!(shown(), 0.);
    assert!(!there("side-notes-dot", cx));
    assert_eq!(pending_frames(cx), 0);
}
