//! `Segmented::optional`: a choice among any number of words where none may be chosen. Its mark
//! comes and goes, the keys go round its words, it is one stop of Tab, and without the room it
//! scrolls sideways.

mod common;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::PANEL;
use gpui_design_system::{Segmented, seen};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, Styled, TestAppContext, VisualTestContext, Window, div, px,
};

const WORDS: [(&str, &str); 6] = [
    ("day", "Day"),
    ("week", "Week"),
    ("month", "Month"),
    ("quarter", "Quarter"),
    ("year", "Year"),
    ("decade", "Decade"),
];

struct Host {
    chosen: Option<usize>,
    told: Vec<usize>,
    width: f32,
    before: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        div()
            .w(px(self.width))
            .child(div().track_focus(&self.before))
            .child(
                Segmented::optional("span", "Span", WORDS, self.chosen).on_choose(
                    move |index, _, cx| {
                        this.update(cx, |host, cx| {
                            host.chosen = Some(index);
                            host.told.push(index);
                            cx.notify();
                        })
                        .ok();
                    },
                ),
            )
            .child(Segmented::new(
                "side",
                "Side",
                [("left", "Left"), ("right", "Right")],
                0,
            ))
    }
}

fn host(
    chosen: Option<usize>,
    width: f32,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| Host {
            chosen,
            told: Vec::new(),
            width,
            before: cx.focus_handle(),
        });
        window.focus(&host.read(cx).before.clone(), cx);
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn set(view: &Entity<Host>, chosen: Option<usize>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.chosen = chosen;
            cx.notify();
        })
    });
    frame(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn mark() -> f32 {
    seen::seen("span-mark").expect("the control was drawn")
}

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| view.read(cx).told.clone())
}

#[gpui_kit::test]
fn six_words_may_have_none_chosen(cx: &mut TestAppContext) {
    let (view, cx) = host(None, 600., cx);
    assert_eq!(mark(), 0.0);
    for (key, _) in WORDS {
        let id = format!("span-{key}");
        assert_eq!(
            cx.update(|window, _| window.find(id).selected()),
            Some(false),
            "{key}"
        );
    }
    cx.update(|window, cx| window.click("span-quarter", cx));
    frame(cx);
    assert_eq!(told(&view, cx), [3]);
}

#[gpui_kit::test]
fn the_mark_comes_where_it_is_wanted_and_goes_where_it_is(cx: &mut TestAppContext) {
    let (view, cx) = host(None, 600., cx);
    set(&view, Some(4), cx);
    advance(cx, PANEL / 3);
    assert!(mark() > 0.0 && mark() < 1.0, "fading in: {}", mark());
    assert_eq!(
        bounds("span-mark", cx),
        bounds("span-year", cx),
        "no sliding from nowhere"
    );
    advance(cx, PANEL * 2);
    assert_eq!(mark(), 1.0);

    // From one to another it slides.
    set(&view, Some(0), cx);
    advance(cx, PANEL / 3);
    let part = bounds("span-mark", cx).left();
    assert!(part > bounds("span-day", cx).left() && part < bounds("span-year", cx).left());
    advance(cx, PANEL * 2);

    set(&view, None, cx);
    advance(cx, PANEL / 3);
    assert!(mark() > 0.0 && mark() < 1.0, "fading out: {}", mark());
    assert_eq!(bounds("span-mark", cx), bounds("span-day", cx));
    advance(cx, PANEL * 2);
    assert_eq!(mark(), 0.0);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn with_reduced_motion_the_mark_jumps(cx: &mut TestAppContext) {
    let (view, cx) = host(None, 600., cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    set(&view, Some(2), cx);
    assert_eq!(mark(), 1.0);
    set(&view, Some(5), cx);
    assert_eq!(bounds("span-mark", cx), bounds("span-decade", cx));
    set(&view, None, cx);
    assert_eq!(mark(), 0.0);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn it_is_one_stop_of_tab_and_the_keys_choose(cx: &mut TestAppContext) {
    let (view, cx) = host(None, 600., cx);
    press("tab", cx);
    assert_eq!(
        cx.update(|window, _| window.find("span").focused()),
        Some(true)
    );
    press("right", cx);
    press("right", cx);
    press("left", cx);
    press("left", cx);
    press("end", cx);
    press("home", cx);
    // Round the start: the one before the first is the last.
    press("left", cx);
    assert_eq!(told(&view, cx), [0, 1, 0, 5, 0, 5]);
    press("tab", cx);
    assert_eq!(
        cx.update(|window, _| window.find("side").focused()),
        Some(true),
        "one stop, whatever its words"
    );
}

#[gpui_kit::test]
fn a_press_leaves_the_focus_where_it_was(cx: &mut TestAppContext) {
    let (view, cx) = host(None, 600., cx);
    cx.update(|window, cx| window.click("span-week", cx));
    frame(cx);
    assert_eq!(told(&view, cx), [1]);
    assert_eq!(
        cx.update(|window, _| window.find("span").focused()),
        Some(false)
    );
}

#[gpui_kit::test]
fn without_the_room_it_scrolls_and_shows_the_chosen_one(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(5), 180., cx);
    advance(cx, PANEL);
    let frame_of = bounds("span", cx);
    assert!(frame_of.size.width <= px(180.), "it does not overflow");
    let view_of = bounds("span-scroll", cx);
    let last = bounds("span-decade", cx);
    assert!(
        last.right() <= view_of.right() + px(1.) && last.left() >= view_of.left(),
        "{last:?} in {view_of:?}"
    );
    set(&view, Some(0), cx);
    advance(cx, PANEL * 2);
    let first = bounds("span-day", cx);
    assert!(
        first.left() + px(1.) >= view_of.left(),
        "{first:?} in {view_of:?}"
    );
    assert_eq!(pending_frames(cx), 0);
}

fn widen(view: &Entity<Host>, width: f32, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.width = width;
            cx.notify();
        })
    });
    frame(cx);
}

/// The mark covers the segment of `key`, from side to side.
fn marks(key: &str, cx: &mut VisualTestContext) {
    let (mark, segment) = (bounds("span-mark", cx), bounds(&format!("span-{key}"), cx));
    assert_eq!(
        (mark.left(), mark.size.width),
        (segment.left(), segment.size.width)
    );
}

#[gpui_kit::test]
fn with_no_width_it_asks_for_no_frame(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(5), 0., cx);
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "it is at rest");
    widen(&view, 180., cx);
    advance(cx, PANEL * 2);
    let (view_of, last) = (bounds("span-scroll", cx), bounds("span-decade", cx));
    assert!(
        last.right() <= view_of.right() + px(1.) && last.left() >= view_of.left(),
        "brought into sight once it has a width: {last:?} in {view_of:?}"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn when_the_width_comes_back_the_mark_is_at_its_place(cx: &mut TestAppContext) {
    let (view, cx) = host(Some(1), 600., cx);
    advance(cx, PANEL);
    widen(&view, 0., cx);
    advance(cx, PANEL * 2);
    assert_eq!(pending_frames(cx), 0, "it is at rest");
    widen(&view, 600., cx);
    marks("week", cx);
    assert_eq!(pending_frames(cx), 0, "nothing slides");
}
