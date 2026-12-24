//! A search field over a `KeyList` moves it (`ListKeys`): Up, Down, Page Up and Page Down do there
//! what they do on the list, rows, tiles and groups alike, the caret stays in the field, every
//! other key is the text's, and the chosen row has its ring while the field has the caret.

mod common;

use common::{advance, init};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::{
    GroupHeading, KeyList, ListKeys, ListRow, SearchField, follow_theme, palette, seen,
};
use gpui_kit::base::Root;
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, Keystroke, ParentElement, Pixels, Render, ScrollHandle, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};

/// How the list is shown: rows of one height, the same as tiles or in groups, or children.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Children,
    Rows,
    /// Three columns of 130 px in 400 px.
    Tiles,
    /// Tiles in groups of four and five: a line of three, one of one, then three and two.
    Grouped,
}

struct Host {
    shape: Shape,
    count: usize,
    drawn: bool,
    chosen: Option<usize>,
    told: Vec<usize>,
    scroll: ScrollHandle,
    keys: ListKeys,
    input: Entity<InputState>,
    elsewhere: FocusHandle,
    list: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let (count, chosen) = (self.count, self.chosen);
        let list = KeyList::new("inbox", "Messages", &self.scroll, px(200.))
            .track_focus(&self.list)
            .moved_by(&self.keys)
            .chosen(chosen)
            .on_choose(move |index, _, cx| {
                this.update(cx, |host, cx| {
                    host.chosen = Some(index);
                    host.told.push(index);
                    cx.notify();
                })
                .ok();
            });
        let row = move |n: usize| {
            ListRow::new(("message", n), format!("Message {n}")).selected(chosen == Some(n))
        };
        let long = move |list: KeyList| {
            list.uniform_rows(count, px(40.), |n| n.into(), move |n, _, _| row(n))
        };
        let list = match self.shape {
            Shape::Children => list.children((0..count).map(row)),
            Shape::Rows => long(list),
            Shape::Tiles => long(list).tiles(px(130.), px(4.)),
            Shape::Grouped => {
                long(list)
                    .tiles(px(130.), px(4.))
                    .groups(palette(cx).bg, [4, 5], |n, _, _| {
                        GroupHeading::new(["Today", "Yesterday"][n])
                    })
            }
        };
        div()
            .w(px(400.))
            .child(div().track_focus(&self.elsewhere))
            .child(SearchField::new("find", &self.input, "Search the messages").moves(&self.keys))
            .children(self.drawn.then_some(list))
    }
}

/// The host, the caret in its field.
fn host(
    shape: Shape,
    count: usize,
    chosen: Option<usize>,
    cx: &mut TestAppContext,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let host = cx.new(|cx| Host {
            shape,
            count,
            drawn: true,
            chosen,
            told: Vec::new(),
            scroll: ScrollHandle::new(),
            keys: ListKeys::new(),
            input,
            elsewhere: cx.focus_handle(),
            list: cx.focus_handle(),
        });
        built = Some(host.clone());
        Root::new(host, window, cx)
    });
    let view: Entity<Host> = built.unwrap();
    frame(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).input.focus_handle(cx);
        window.focus(&focus, cx);
    });
    frame(cx);
    advance(cx, PANEL * 2);
    (view, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
    advance(cx, PANEL * 2);
}

fn types(text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.input(text, cx));
    frame(cx);
}

fn text(view: &Entity<Host>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| view.read(cx).input.read(cx).value().to_string())
}

fn chosen(view: &Entity<Host>, cx: &mut VisualTestContext) -> Option<usize> {
    cx.update(|_, cx| view.read(cx).chosen)
}

fn told(view: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| view.read(cx).told.clone())
}

fn typing(view: &Entity<Host>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).input.focus_handle(cx).is_focused(window))
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

/// Whether the ring of the chosen row `n` is inside the list's frame.
fn in_sight(n: usize, cx: &mut VisualTestContext) {
    let ring = bounds(&format!("inbox-ring-{n}"), cx);
    let list = bounds("inbox", cx);
    assert!(
        ring.top() >= list.top() - px(1.) && ring.bottom() <= list.bottom() + px(1.),
        "{ring:?} in {list:?}"
    );
}

#[gpui_kit::test]
fn up_and_down_in_the_field_move_the_choice_and_the_caret_stays(cx: &mut TestAppContext) {
    for shape in [Shape::Children, Shape::Rows] {
        let (view, cx) = host(shape, 30, Some(0), cx);
        types("ab", cx);
        for key in ["down", "down", "up"] {
            press(key, cx);
        }
        assert_eq!(told(&view, cx), [1, 2, 1]);
        assert!(typing(&view, cx));
        types("c", cx);
        assert_eq!(text(&view, cx), "abc", "the caret did not move");
    }
}

#[gpui_kit::test]
fn page_up_and_down_in_the_field_go_by_a_view_as_on_the_list(cx: &mut TestAppContext) {
    for shape in [Shape::Children, Shape::Rows] {
        let (view, cx) = host(shape, 30, Some(0), cx);
        for key in ["pagedown", "pagedown", "pageup", "pageup"] {
            press(key, cx);
        }
        let by_the_field = told(&view, cx);
        assert!(
            by_the_field[0] > 1 && by_the_field[0] < 10,
            "{by_the_field:?}"
        );
        assert_eq!(by_the_field[3], 0);
        // The list's own keys, from the same row, go to the same ones.
        cx.update(|window, cx| {
            let list = view.read(cx).list.clone();
            window.focus(&list, cx);
        });
        frame(cx);
        for key in ["pagedown", "pagedown", "pageup", "pageup"] {
            press(key, cx);
        }
        assert_eq!(told(&view, cx)[4..], by_the_field);
    }
}

#[gpui_kit::test]
fn left_right_home_end_and_shifted_arrows_stay_with_the_text(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Tiles, 9, Some(4), cx);
    types("abc", cx);
    press("home", cx);
    types("1", cx);
    press("right", cx);
    types("2", cx);
    press("left", cx);
    types("3", cx);
    press("end", cx);
    types("4", cx);
    press("shift-up", cx);
    press("shift-down", cx);
    assert_eq!(text(&view, cx), "1a32bc4");
    assert_eq!(told(&view, cx), [] as [usize; 0]);
}

#[gpui_kit::test]
fn tiles_keep_their_column_from_the_field(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Tiles, 8, Some(2), cx);
    // The last line holds two: the third column is kept past it.
    for key in ["down", "down", "up", "up"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [5, 7, 5, 2]);
}

#[gpui_kit::test]
fn groups_are_crossed_from_the_field(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Grouped, 9, Some(2), cx);
    // Over the line of one and the next heading, in the third column.
    for key in ["down", "down", "up"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [3, 6, 3]);
    press("pagedown", cx);
    assert!(chosen(&view, cx) > Some(3), "a page down");
}

#[gpui_kit::test]
fn a_choice_that_is_not_in_the_list_is_none(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Rows, 5, Some(40), cx);
    press("down", cx);
    assert_eq!(chosen(&view, cx), Some(0));
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.chosen = None;
            cx.notify();
        })
    });
    frame(cx);
    press("up", cx);
    assert_eq!(chosen(&view, cx), Some(4));
}

#[gpui_kit::test]
fn an_end_of_the_list_and_an_empty_list_tell_nothing(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Rows, 3, Some(0), cx);
    press("up", cx);
    assert_eq!(told(&view, cx), [] as [usize; 0]);
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            (host.count, host.chosen) = (0, None);
            cx.notify();
        })
    });
    frame(cx);
    for key in ["up", "down", "pageup", "pagedown"] {
        press(key, cx);
    }
    assert_eq!(told(&view, cx), [] as [usize; 0]);
    assert!(typing(&view, cx));
}

#[gpui_kit::test]
fn the_chosen_row_has_its_ring_while_the_field_has_the_caret(cx: &mut TestAppContext) {
    // The caret was put there with no key: the ring is there all the same.
    let (view, cx) = host(Shape::Rows, 30, Some(1), cx);
    assert_eq!(seen::seen("inbox-ring-1"), Some(1.));
    assert!(there("inbox-ring-1", cx));
    cx.update(|window, cx| {
        let elsewhere = view.read(cx).elsewhere.clone();
        window.focus(&elsewhere, cx);
    });
    frame(cx);
    advance(cx, HOVER * 2);
    assert!(!there("inbox-ring-1", cx));
}

#[gpui_kit::test]
fn with_none_chosen_the_field_puts_no_ring_round_the_list(cx: &mut TestAppContext) {
    let (_, cx) = host(Shape::Rows, 30, None, cx);
    assert!(!there("inbox-ring", cx));
}

#[gpui_kit::test]
fn the_row_the_field_moves_to_is_brought_into_sight(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Rows, 30, Some(0), cx);
    for _ in 0..3 {
        press("pagedown", cx);
    }
    let at = chosen(&view, cx).unwrap();
    assert!(at > 5, "it went down: {at}");
    in_sight(at, cx);
}

#[gpui_kit::test]
fn a_held_key_repeats(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Rows, 30, Some(0), cx);
    for is_held in [false, true, true] {
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse("down").unwrap(),
            is_held,
            prefer_character_input: false,
        });
    }
    frame(cx);
    assert_eq!(told(&view, cx), [1, 2, 3]);
}

#[gpui_kit::test]
fn a_list_that_is_no_longer_drawn_is_not_moved(cx: &mut TestAppContext) {
    let (view, cx) = host(Shape::Rows, 30, Some(0), cx);
    cx.update(|_, cx| {
        view.update(cx, |host, cx| {
            host.drawn = false;
            cx.notify();
        })
    });
    // Two frames: what the list kept goes with the second.
    frame(cx);
    advance(cx, PANEL);
    cx.update(|_, cx| view.update(cx, |_, cx| cx.notify()));
    frame(cx);
    press("down", cx);
    assert_eq!(told(&view, cx), [] as [usize; 0]);
}
