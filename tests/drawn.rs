//! `DrawnBlock`: a block drawn from a text, on GPUI's test platform. Its text arrives, it is drawn
//! or it cannot be, and the user switches its faces, copies its source and opens it larger.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::DrawnBlock;
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    TestAppContext, TestSupportExt as _, VisualTestContext, Window, div, point, px,
};

const SOURCE: &str = "first line\nsecond line";

/// Where the block's text is.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Arriving,
    Drawn,
    Failed,
}

struct Host {
    stage: Stage,
    copied: Rc<Cell<usize>>,
    opened: Rc<Cell<usize>>,
}

/// A drawing 200 px high, far taller than the source.
fn drawing() -> AnyElement {
    div()
        .id("picture")
        .test_support()
        .w(px(300.))
        .h(px(200.))
        .into_any_element()
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (copied, opened) = (self.copied.clone(), self.opened.clone());
        let block = DrawnBlock::new("blk", "Figure", SOURCE)
            .meta("text · lines")
            .faces(("drawing", "Figure"), ("source", "Source"))
            .on_copy(move |_, _| copied.set(copied.get() + 1))
            .on_open(move |_, _| opened.set(opened.get() + 1));
        let block = match self.stage {
            Stage::Arriving => block.arriving("Drawn when complete"),
            Stage::Drawn => block.drawn(drawing(), DrawnBlock::source_face("blk", SOURCE)),
            Stage::Failed => block.failed("line 2: a mark is not closed"),
        };
        div().w(px(600.)).child(block)
    }
}

fn host(stage: Stage, cx: &mut TestAppContext) -> (gpui_kit::Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let (host, cx) = cx.add_window_view(move |_, _| Host {
        stage,
        copied: Rc::new(Cell::new(0)),
        opened: Rc::new(Cell::new(0)),
    });
    advance(cx, PANEL * 2);
    (host, cx)
}

fn present(cx: &mut VisualTestContext, id: &str) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn height(cx: &mut VisualTestContext, id: &str) -> f32 {
    let id = id.to_owned();
    cx.update(|window, _| f32::from(window.find(id).bounds().size.height))
}

fn label(cx: &mut VisualTestContext, id: &str) -> String {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).label().unwrap_or_default().to_owned())
}

fn set(host: &gpui_kit::Entity<Host>, stage: Stage, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        host.update(cx, |host, cx| {
            host.stage = stage;
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn an_arriving_block_shows_its_source_the_waiting_line_and_inactive_controls(
    cx: &mut TestAppContext,
) {
    let (host, cx) = host(Stage::Arriving, cx);

    assert!(present(cx, "blk-source"), "its source is shown");
    assert_eq!(label(cx, "blk-arriving"), "Drawn when complete");
    assert!(!present(cx, "picture"));
    assert_eq!(label(cx, "blk-title"), "Figure");
    assert_eq!(label(cx, "blk-meta"), "text · lines");
    cx.update(|window, cx| window.click("blk-copy", cx));
    cx.update(|window, cx| window.click("blk-open", cx));
    let (copied, opened) = host.read_with(cx, |h, _| (h.copied.get(), h.opened.get()));
    assert_eq!(
        (copied, opened),
        (0, 0),
        "the controls wait for the drawing"
    );
    // The spinner turns while the text arrives: frames are asked for.
    assert!(pending_frames(cx) > 0);
}

#[gpui_kit::test]
fn a_block_drawn_after_arriving_cross_fades_to_its_drawing_while_its_height_moves(
    cx: &mut TestAppContext,
) {
    let (host, cx) = host(Stage::Arriving, cx);
    let before = height(cx, "blk-body");

    set(&host, Stage::Drawn, cx);
    advance(cx, PANEL / 3);
    assert!(present(cx, "picture"), "the drawing fades in");
    assert!(present(cx, "blk-source"), "the source fades out over it");
    let moving = height(cx, "blk-body");
    advance(cx, PANEL * 2);
    let after = height(cx, "blk-body");
    assert!(
        before < moving && moving < after,
        "the height moves: {before} → {moving} → {after}"
    );
    assert!(!present(cx, "blk-source"), "the source is gone");
    advance(cx, PANEL * 2);
    assert!(!present(cx, "blk-arriving"), "the waiting line folded away");
    assert_eq!(pending_frames(cx), 0, "nothing moves at rest");
}

#[gpui_kit::test]
fn the_faces_switch_copy_and_open_call_back_and_a_click_on_the_drawing_opens_it(
    cx: &mut TestAppContext,
) {
    let (host, cx) = host(Stage::Drawn, cx);
    assert!(
        present(cx, "picture"),
        "a block drawn at once shows its drawing"
    );
    assert!(!present(cx, "blk-source"));

    cx.update(|window, cx| window.click("blk-faces-source", cx));
    advance(cx, PANEL * 2);
    assert!(present(cx, "blk-source"));
    assert!(!present(cx, "picture"));
    cx.update(|window, cx| window.click("blk-faces-drawing", cx));
    advance(cx, PANEL * 2);
    assert!(present(cx, "picture"));

    cx.update(|window, cx| window.click("blk-copy", cx));
    cx.update(|window, cx| window.click("blk-open", cx));
    cx.update(|window, cx| window.click("blk-drawing", cx));
    let (copied, opened) = host.read_with(cx, |h, _| (h.copied.get(), h.opened.get()));
    assert_eq!((copied, opened), (1, 2));
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_block_that_cannot_be_drawn_shows_its_source_and_its_reason(cx: &mut TestAppContext) {
    let (host, cx) = host(Stage::Arriving, cx);

    set(&host, Stage::Failed, cx);
    advance(cx, PANEL * 2);
    assert!(present(cx, "blk-source"));
    assert!(!present(cx, "picture"));
    assert_eq!(label(cx, "blk-reason"), "line 2: a mark is not closed");
    cx.update(|window, cx| window.click("blk-copy", cx));
    cx.update(|window, cx| window.click("blk-open", cx));
    let (copied, opened) = host.read_with(cx, |h, _| (h.copied.get(), h.opened.get()));
    assert_eq!((copied, opened), (1, 0), "its source copies, nothing opens");
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_cross_fade_jumps(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (host, cx) = cx.add_window_view(move |_, _| Host {
        stage: Stage::Arriving,
        copied: Rc::new(Cell::new(0)),
        opened: Rc::new(Cell::new(0)),
    });
    cx.run_until_parked();
    // The body measures its height on its first frame.
    pending_frames(cx);
    assert_eq!(
        pending_frames(cx),
        0,
        "no spinner turns with reduced motion"
    );

    set(&host, Stage::Drawn, cx);
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, cx| window.render_frame(cx));
    assert!(present(cx, "picture"));
    assert!(!present(cx, "blk-source"), "the source is gone at once");
    // The body takes the height it measured, at once.
    pending_frames(cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_waiting_line_keeps_its_words_while_it_folds_away(cx: &mut TestAppContext) {
    let (host, cx) = host(Stage::Arriving, cx);

    set(&host, Stage::Drawn, cx);
    advance(cx, PANEL / 3);
    assert_eq!(
        label(cx, "blk-arriving"),
        "Drawn when complete",
        "it folds away whole"
    );
    advance(cx, PANEL * 2);
    assert!(!present(cx, "blk-arriving"));
}

#[gpui_kit::test]
fn the_drawing_fades_its_hover_in_and_out(cx: &mut TestAppContext) {
    let (_, cx) = host(Stage::Drawn, cx);
    assert_eq!(pending_frames(cx), 0);

    cx.update(|window, cx| window.hover("blk-drawing", cx));
    advance(cx, HOVER / 3);
    assert!(pending_frames(cx) > 0, "the hover is on its way in");
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0, "and stops once in");

    cx.simulate_mouse_move(point(px(900.), px(900.)), None, Default::default());
    advance(cx, HOVER / 3);
    assert!(pending_frames(cx) > 0, "the hover is on its way out");
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0);
}

struct Table;

impl Render for Table {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let source = DrawnBlock::new("blk", "Figure", SOURCE).failed("no data");
        let table = DrawnBlock::new("tbl", "Chart", SOURCE)
            .faces(("chart", "Chart"), ("table", "Table"))
            .copies("Copy the table")
            .failed("no data");
        div().w(px(600.)).child(source).child(table)
    }
}

#[gpui_kit::test]
fn copy_says_what_it_copies(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Table);
    cx.run_until_parked();

    assert_eq!(
        label(cx, "blk-copy"),
        "Copy the source",
        "the source unless told"
    );
    assert_eq!(label(cx, "tbl-copy"), "Copy the table");
}
