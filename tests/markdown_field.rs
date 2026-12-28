//! The Markdown field: a page that is written where it is read. A click puts the caret, what is
//! typed goes into its Markdown there, the keys move by what is seen, a line in the margin and
//! what is under a passage come and go with their motion, and a long text builds what is in sight.

mod common;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init, pending_frames};
use gpui_design_system::{Button, MarkdownField, MarkdownFieldEvent, PassageKind, seen};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, ClipboardItem, Context, Entity, IntoElement, Modifiers, ParentElement,
    Pixels, Render, Styled, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

const NOTE: &str = "# The week\n\nTwo **incidents** closed.\n\n- Sign in\n- Export\n\n\
    | Name | Merged |\n|---|---:|\n| app | 8 |\n\nThe end.\n";

struct Host {
    field: Entity<MarkdownField>,
    told: Rc<RefCell<Vec<MarkdownFieldEvent>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.field.clone())
    }
}

type Told = Rc<RefCell<Vec<MarkdownFieldEvent>>>;

fn field<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<MarkdownField>, Told, &'a mut VisualTestContext) {
    init(cx);
    let text = text.to_owned();
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let field = cx.new(|cx| MarkdownField::new("page", "Text", &text, cx));
        let told = Told::default();
        let heard = told.clone();
        cx.subscribe(&field, move |_, _, event, _| {
            heard.borrow_mut().push(*event)
        })
        .detach();
        Host { field, told }
    });
    cx.simulate_resize(size(px(800.), px(700.)));
    frame(cx);
    let (field, told) = host.read_with(cx, |host, _| (host.field.clone(), host.told.clone()));
    (field, told, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn text(field: &Entity<MarkdownField>, cx: &mut VisualTestContext) -> String {
    field.read_with(cx, |field, _| field.text())
}

/// A click in passage `at`, past its last word.
fn click_after(at: usize, cx: &mut VisualTestContext) {
    let bounds = bounds(&format!("page-{at}"), cx).unwrap();
    let place = point(bounds.right() - px(2.), bounds.center().y);
    cx.simulate_click(place, Modifiers::default());
    frame(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    let key = key.to_owned();
    cx.update(|window, cx| window.press(&key, cx));
    frame(cx);
}

fn typed(words: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(words);
    frame(cx);
}

#[gpui_kit::test]
fn what_is_typed_goes_where_the_click_put_the_caret(cx: &mut TestAppContext) {
    let (field, told, cx) = field(NOTE, cx);
    click_after(1, cx);
    typed(" Well done.", cx);
    assert_eq!(
        text(&field, cx),
        NOTE.replace("closed.", "closed. Well done.")
    );
    assert!(told.borrow().contains(&MarkdownFieldEvent::Changed));
    // The rest is written as it was, its marks too.
    let kinds: Vec<PassageKind> =
        field.read_with(cx, |field, _| field.passages().map(|p| p.kind).collect());
    assert_eq!(kinds.len(), 7);
    assert_eq!(kinds[0], PassageKind::Title(1));
}

#[gpui_kit::test]
fn the_keys_make_passages_and_take_them_back(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    click_after(3, cx);
    press("enter", cx);
    typed("Search", cx);
    assert!(text(&field, cx).contains("- Sign in\n- Export\n- Search\n"));
    press("ctrl-z", cx);
    press("ctrl-z", cx);
    assert_eq!(text(&field, cx), NOTE);
    press("ctrl-shift-z", cx);
    press("ctrl-shift-z", cx);
    assert!(text(&field, cx).contains("- Search\n"));

    // Enter at an end makes a paragraph, which is nothing until something is in it.
    click_after(1, cx);
    press("enter", cx);
    let written = text(&field, cx);
    assert!(written.contains("closed.\n\n- Sign in"), "{written}");
    click_after(0, cx);
    assert_eq!(text(&field, cx), written);
    press("backspace", cx);
    assert!(text(&field, cx).starts_with("# The wee\n"));
}

#[gpui_kit::test]
fn the_caret_moves_by_what_is_seen(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    click_after(0, cx);
    press("down", cx);
    press("home", cx);
    typed("Good: ", cx);
    assert!(text(&field, cx).contains("\nGood: Two **incidents**"));
    // From a cell to the one under it, and out of the table.
    let head = bounds("page-4", cx).unwrap();
    cx.simulate_click(head.origin + point(px(4.), px(12.)), Modifiers::default());
    frame(cx);
    press("down", cx);
    press("end", cx);
    typed("s", cx);
    assert!(text(&field, cx).contains("| apps | 8 |"));
    press("down", cx);
    press("end", cx);
    typed("!", cx);
    assert!(text(&field, cx).ends_with("The end.!\n"));
}

#[gpui_kit::test]
fn what_is_selected_is_copied_cut_and_replaced(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    let words = bounds("page-1", cx).unwrap();
    let at = point(words.left() + px(10.), words.center().y);
    cx.simulate_event(gpui_kit::MouseDownEvent {
        position: at,
        click_count: 2,
        button: gpui_kit::MouseButton::Left,
        ..Default::default()
    });
    cx.simulate_mouse_up(at, gpui_kit::MouseButton::Left, Modifiers::default());
    frame(cx);
    press("ctrl-c", cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Two"));
    typed("Three", cx);
    assert!(text(&field, cx).contains("\nThree **incidents** closed."));

    press("ctrl-a", cx);
    cx.write_to_clipboard(ClipboardItem::new_string("One line.\n".into()));
    press("ctrl-v", cx);
    assert!(text(&field, cx).contains("One line."));
}

#[gpui_kit::test]
fn what_is_selected_is_said_with_where_it_stands(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    let said = |cx: &mut VisualTestContext| {
        field.read_with(cx, |field, _| (field.selected(), field.selection_bounds()))
    };
    click_after(1, cx);
    assert_eq!(said(cx), (None, None));

    // Pressed in one passage and let go in another: where it stands is said once it is let go.
    let (first, last) = (bounds("page-1", cx).unwrap(), bounds("page-3", cx).unwrap());
    let start = point(first.left() + px(1.), first.center().y);
    let end = point(last.right() - px(2.), last.center().y);
    let button = gpui_kit::MouseButton::Left;
    cx.simulate_mouse_down(start, button, Modifiers::default());
    cx.simulate_mouse_move(end, button, Modifiers::default());
    frame(cx);
    let (words, place) = said(cx);
    assert!(words.is_some());
    assert_eq!(place, None, "the pointer still selects");
    cx.simulate_mouse_up(end, button, Modifiers::default());
    frame(cx);
    let (words, place) = said(cx);
    assert_eq!(
        words.as_deref(),
        Some("Two **incidents** closed.\n\n- Sign in\n- Export")
    );
    let place = place.unwrap();
    assert!(place.top() >= first.top() - px(1.) && place.top() < first.bottom());
    assert!(place.bottom() > last.top() && place.bottom() <= last.bottom() + px(1.));

    // From an item, its mark comes with it.
    press("ctrl-home", cx);
    for _ in 0..2 {
        press("down", cx);
    }
    press("home", cx);
    press("shift-down", cx);
    press("shift-end", cx);
    assert_eq!(said(cx).0.as_deref(), Some("- Sign in\n- Export"));

    field.update(cx, |field, cx| field.clear_selection(cx));
    frame(cx);
    assert_eq!(said(cx), (None, None));
    assert_eq!(text(&field, cx), NOTE);
    // The fill under the pointer faded.
    advance(cx, Duration::from_millis(400));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn what_is_selected_out_of_sight_stands_nowhere(cx: &mut TestAppContext) {
    let long: String = (0..200).map(|n| format!("Line {n}.\n\n")).collect();
    let (field, _, cx) = field(&long, cx);
    click_after(0, cx);
    press("shift-home", cx);
    let place = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.selection_bounds());
    assert!(place(cx).is_some());
    field.update(cx, |field, cx| field.go_to(150, cx));
    advance(cx, Duration::from_millis(400));
    assert_eq!(place(cx), None);
    let words = field.read_with(cx, |field, _| field.selected());
    assert_eq!(words.as_deref(), Some("Line 0."));
}

#[gpui_kit::test]
fn one_that_is_only_read_takes_nothing(cx: &mut TestAppContext) {
    let (field, told, cx) = field(NOTE, cx);
    field.update(cx, |field, cx| field.set_editable(false, cx));
    frame(cx);
    click_after(1, cx);
    typed("no", cx);
    press("backspace", cx);
    press("enter", cx);
    assert_eq!(text(&field, cx), NOTE);
    assert!(!told.borrow().contains(&MarkdownFieldEvent::Changed));
}

#[gpui_kit::test]
fn the_line_in_the_margin_and_the_fill_fade(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    assert!(bounds("page-1-mark", cx).is_none());
    field.update(cx, |field, cx| {
        field.set_marked(HashSet::from([1]), "You corrected this", cx);
        field.set_lit(HashSet::from([2]), cx);
    });
    frame(cx);
    assert!(pending_frames(cx) > 0, "they fade");
    advance(cx, Duration::from_millis(400));
    let (mark, words) = (
        bounds("page-1-mark", cx).unwrap(),
        bounds("page-1", cx).unwrap(),
    );
    assert!(mark.right() < words.left(), "in the margin");
    assert_eq!(pending_frames(cx), 0);

    field.update(cx, |field, cx| field.set_marked(HashSet::new(), "", cx));
    advance(cx, Duration::from_millis(400));
    assert!(bounds("page-1-mark", cx).is_none());
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn what_is_under_a_passage_unfolds_and_folds_away_with_its_own_presses(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    let end = bounds("page-6", cx).unwrap().top();
    let pressed = Rc::new(RefCell::new(0));
    let count = pressed.clone();
    let draw = move |_: &mut Window, _: &mut gpui_kit::App| {
        let count = count.clone();
        div()
            .h(px(60.))
            .child(Button::secondary("keep", "Keep").on_click(move |_, _, _| {
                *count.borrow_mut() += 1;
            }))
            .into_any_element()
    };
    field.update(cx, |field, cx| {
        field.set_under(vec![(1, "one".into(), Rc::new(draw))], cx)
    });
    let mut tops = Vec::new();
    for _ in 0..25 {
        advance(cx, Duration::from_millis(16));
        tops.push(bounds("page-6", cx).unwrap().top());
    }
    let open = *tops.last().unwrap();
    assert!(open - end > px(60.), "{end:?} to {open:?}");
    assert!(
        tops.iter()
            .any(|top| *top > end + px(5.) && *top < open - px(5.))
    );

    cx.update(|window, cx| window.click("keep", cx));
    frame(cx);
    assert_eq!(*pressed.borrow(), 1);

    field.update(cx, |field, cx| field.set_under(Vec::new(), cx));
    advance(cx, Duration::from_millis(500));
    let closed = bounds("page-6", cx).unwrap().top();
    assert!((closed - end).abs() < px(1.), "{closed:?} is not {end:?}");
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn another_text_put_in_place_keeps_the_caret_in_its_passage(cx: &mut TestAppContext) {
    let (field, told, cx) = field(NOTE, cx);
    click_after(6, cx);
    told.borrow_mut().clear();
    let other = NOTE.replace("# The week\n", "# The week\n\nA line before.\n");
    field.update(cx, |field, cx| field.set_text(&other, cx));
    frame(cx);
    assert!(told.borrow().is_empty(), "the user changed nothing");
    typed("!", cx);
    assert!(text(&field, cx).ends_with("The end.!\n"));
}

#[gpui_kit::test]
fn a_long_text_builds_what_is_in_sight_and_goes_to_a_passage(cx: &mut TestAppContext) {
    let long: String = (0..400).map(|n| format!("Line {n}.\n\n")).collect();
    let (field, _, cx) = field(&long, cx);
    assert!(bounds("page-0", cx).is_some() && bounds("page-399", cx).is_none());
    field.update(cx, |field, cx| field.go_to(12, cx));
    advance(cx, Duration::from_millis(400));
    let top = field.read_with(cx, |field, _| field.top_of(12)).unwrap();
    assert!(top.abs() < px(1.), "{top:?}");
    // At rest it asks for no frame, its caret in it or not.
    click_after(14, cx);
    advance(cx, Duration::from_millis(400));
    assert_eq!(pending_frames(cx), 0);
    assert!(seen::seen("page-14").is_none());
}

#[gpui_kit::test]
fn a_word_being_composed_is_replaced_by_what_it_becomes(cx: &mut TestAppContext) {
    let (field, _, cx) = field("Caf\n", cx);
    click_after(0, cx);
    field.update_in(cx, |field, window, cx| {
        use gpui_kit::EntityInputHandler as _;
        field.replace_and_mark_text_in_range(None, "´", None, window, cx);
        assert_eq!(field.marked_text_range(window, cx), Some(3..4));
        field.replace_text_in_range(None, "é 😀", window, cx);
        assert_eq!(
            field.selected_text_range(false, window, cx).unwrap().range,
            7..7,
            "counted as the platform counts"
        );
    });
    frame(cx);
    assert_eq!(text(&field, cx), "Café 😀\n");
}

/// Every text a passage says, put together.
fn said(field: &Entity<MarkdownField>, cx: &mut VisualTestContext) -> Vec<String> {
    field.read_with(cx, |field, _| field.passages().map(|p| p.words).collect())
}

fn changes(told: &Told) -> usize {
    let told = told.borrow();
    told.iter()
        .filter(|event| **event == MarkdownFieldEvent::Changed)
        .count()
}

#[gpui_kit::test]
fn a_composition_is_one_change_and_an_outside_text_waits_for_it(cx: &mut TestAppContext) {
    let (field, told, cx) = field("Caf\n\nTwo\n", cx);
    click_after(0, cx);
    let compose = |words: &'static str, cx: &mut VisualTestContext| {
        field.update_in(cx, |field, window, cx| {
            use gpui_kit::EntityInputHandler as _;
            field.replace_and_mark_text_in_range(None, words, None, window, cx);
        });
        frame(cx);
    };
    compose("´", cx);
    compose("e", cx);
    assert_eq!(text(&field, cx), "Caf\n\nTwo\n", "not written yet");
    assert_eq!(changes(&told), 0);
    field.update(cx, |field, cx| field.set_text("Caf\n\nThree\n", cx));
    field.update_in(cx, |field, window, cx| {
        use gpui_kit::EntityInputHandler as _;
        field.replace_text_in_range(None, "é", window, cx);
    });
    frame(cx);
    assert_eq!(text(&field, cx), "Café\n\nTwo\n");
    assert_eq!(changes(&told), 1);
    press("ctrl-z", cx);
    assert_eq!(text(&field, cx), "Caf\n\nTwo\n");

    // Given up, it changes nothing, and the text that waited is there.
    compose("´", cx);
    field.update(cx, |field, cx| field.set_text("Caf\n\nThree\n", cx));
    compose("", cx);
    field.update_in(cx, |field, window, cx| {
        use gpui_kit::EntityInputHandler as _;
        field.unmark_text(window, cx);
    });
    frame(cx);
    assert_eq!(text(&field, cx), "Caf\n\nThree\n");
}

#[gpui_kit::test]
fn a_composition_given_up_by_a_key_or_a_press_is_followed_by_the_text_that_waited(
    cx: &mut TestAppContext,
) {
    let (field, _, cx) = field("Caf\n\nThe second one\n", cx);
    let compose = |words: &'static str, cx: &mut VisualTestContext| {
        field.update_in(cx, |field, window, cx| {
            use gpui_kit::EntityInputHandler as _;
            field.replace_and_mark_text_in_range(None, words, None, window, cx);
        });
        frame(cx);
    };
    for key in ["right", "left", "end", "ctrl-end", "backspace", "enter", ""] {
        field.update(cx, |field, cx| {
            field.set_text("Caf\n\nThe second one\n", cx)
        });
        frame(cx);
        click_after(1, cx);
        compose("´", cx);
        field.update(cx, |field, cx| field.set_text("A\n", cx));
        compose("", cx);
        match key {
            "" => click_after(0, cx),
            key => press(key, cx),
        }
        frame(cx);
        typed("x", cx);
        let text = text(&field, cx);
        assert!(text.len() <= 5 && text.contains('x'), "{key:?}: {text:?}");
    }
}

#[gpui_kit::test]
fn a_composition_that_starts_with_a_blank_marks_what_is_written_of_it(cx: &mut TestAppContext) {
    let (field, _, cx) = field("One\n\nTwo\n", cx);
    click_after(1, cx);
    press("home", cx);
    field.update_in(cx, |field, window, cx| {
        use gpui_kit::EntityInputHandler as _;
        // The blank before the first word is not written.
        field.replace_and_mark_text_in_range(None, " a", None, window, cx);
        assert_eq!(field.marked_text_range(window, cx), Some(0..1));
        field.replace_text_in_range(None, "b", window, cx);
    });
    frame(cx);
    assert_eq!(text(&field, cx), "One\n\nbTwo\n");
}

#[gpui_kit::test]
fn another_text_put_in_place_keeps_the_caret_on_its_empty_line(cx: &mut TestAppContext) {
    let (field, _, cx) = field("One\n\nTwo\n", cx);
    click_after(0, cx);
    press("enter", cx);
    let other = "Zero\n\nOne\n\nTwo\n";
    field.update(cx, |field, cx| field.set_text(other, cx));
    frame(cx);
    assert_eq!(text(&field, cx), other);
    typed("x", cx);
    assert_eq!(text(&field, cx), "Zero\n\nOne\n\nx\n\nTwo\n");
}

#[gpui_kit::test]
fn a_double_click_takes_the_word_under_it_whatever_the_caret_left(cx: &mut TestAppContext) {
    let (field, _, cx) = field("One\n\nTwo three\n\nFour\n", cx);
    click_after(0, cx);
    press("enter", cx);
    let words = bounds("page-1", cx).unwrap();
    let double = |at, cx: &mut VisualTestContext| {
        cx.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            click_count: 2,
            button: gpui_kit::MouseButton::Left,
            ..Default::default()
        });
        cx.simulate_mouse_up(at, gpui_kit::MouseButton::Left, Modifiers::default());
        frame(cx);
    };
    double(point(words.left() + px(8.), words.center().y), cx);
    press("ctrl-c", cx);
    let copied = |cx: &mut VisualTestContext| {
        let item = cx.read_from_clipboard().unwrap();
        item.text().unwrap()
    };
    assert_eq!(copied(cx), "Two");
    assert_eq!(text(&field, cx), "One\n\nTwo three\n\nFour\n");
    // Past the last letter, the last word.
    let words = bounds("page-1", cx).unwrap();
    double(point(words.right() - px(2.), words.center().y), cx);
    press("ctrl-c", cx);
    assert_eq!(copied(cx), "three");
}

#[gpui_kit::test]
fn what_is_cut_keeps_its_markdown_where_it_is_pasted(cx: &mut TestAppContext) {
    let (field, _, cx) = field(NOTE, cx);
    press("ctrl-a", cx);
    click_after(0, cx);
    press("ctrl-a", cx);
    press("ctrl-x", cx);
    assert_eq!(text(&field, cx), "");
    press("ctrl-v", cx);
    assert_eq!(text(&field, cx), NOTE);
    // Elsewhere, it is the words.
    let words = cx.read_from_clipboard().and_then(|item| item.text());
    assert!(
        words
            .unwrap()
            .starts_with("The week\nTwo incidents closed.")
    );
}

#[gpui_kit::test]
fn typing_in_a_long_passage_keeps_the_line_in_sight_where_it_is(cx: &mut TestAppContext) {
    let long = format!(
        "Start.\n\n{}\n\nEnd.\n",
        "One more word. ".repeat(400).trim_end()
    );
    let (field, _, cx) = field(&long, cx);
    let passage = bounds("page-1", cx).unwrap();
    assert!(passage.size.height > px(1_000.), "{passage:?}");
    // Down to its middle.
    cx.simulate_event(gpui_kit::ScrollEvent {
        position: point(px(300.), px(300.)),
        delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-600.))),
        ..Default::default()
    });
    frame(cx);
    cx.simulate_click(point(px(300.), px(300.)), Modifiers::default());
    frame(cx);
    let before = bounds("page-1", cx).unwrap().top();
    typed("x", cx);
    typed("y", cx);
    assert!(text(&field, cx).contains("xy"));
    let after = bounds("page-1", cx).unwrap().top();
    assert!((after - before).abs() < px(1.), "{before:?} to {after:?}");
    // To the end of the text, whose line comes in sight, and back.
    press("ctrl-end", cx);
    for _ in 0..4 {
        frame(cx);
    }
    typed("!", cx);
    assert!(text(&field, cx).ends_with("End.!\n"));
    let end = bounds("page-2", cx).unwrap();
    assert!(end.bottom() <= px(700.), "{end:?}");
    advance(cx, Duration::from_millis(100));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_page_down_and_up_moves_the_caret_by_what_is_in_sight(cx: &mut TestAppContext) {
    let long: String = (0..200).map(|n| format!("Line {n}.\n\n")).collect();
    let (field, _, cx) = field(&long, cx);
    click_after(0, cx);
    press("pagedown", cx);
    frame(cx);
    typed("x", cx);
    let at = said(&field, cx).iter().position(|line| line.contains('x'));
    assert!(at.is_some_and(|at| (8..40).contains(&at)), "{at:?}");
    press("pageup", cx);
    frame(cx);
    typed("y", cx);
    let back = said(&field, cx).iter().position(|line| line.contains('y'));
    assert!(back < at, "{back:?} {at:?}");
}

#[gpui_kit::test]
fn a_link_drawn_whole_opens_and_the_caret_goes_past_it(cx: &mut TestAppContext) {
    init(cx);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let heard = opened.clone();
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let field = cx.new(|cx| {
            let text = "See [#12](https://a.test/12) now.\n";
            MarkdownField::new("page", "Text", text, cx)
                .mono_links(|words| words.starts_with('#'))
                .on_link(move |url, _, _| heard.borrow_mut().push(url.to_owned()))
        });
        Host {
            field,
            told: Told::default(),
        }
    });
    cx.simulate_resize(size(px(800.), px(700.)));
    frame(cx);
    let field = host.read_with(cx, |host, _| host.field.clone());
    cx.update(|window, cx| window.click("whole-link-4", cx));
    frame(cx);
    assert_eq!(*opened.borrow(), ["https://a.test/12"]);
    click_after(0, cx);
    press("home", cx);
    for _ in 0..5 {
        press("right", cx);
    }
    typed("!", cx);
    assert_eq!(text(&field, cx), "See [#12](https://a.test/12)! now.\n");
    // Its end is where the last word ends.
    press("end", cx);
    typed("?", cx);
    assert_eq!(text(&field, cx), "See [#12](https://a.test/12)! now.?\n");
}

/// One key and one frame in a text as long as they get, said and, built for speed, held.
#[gpui_kit::test]
fn a_key_in_a_long_text_costs_less_than_a_frame(cx: &mut TestAppContext) {
    let line = "Two **words** of a [passage](https://a.test) of it.";
    let paragraphs: String = (0..2_000).map(|_| format!("{line}\n\n")).collect();
    let items: String = (0..2_000).map(|_| format!("- {line}\n")).collect();
    let refers = format!("{paragraphs}[one]: https://a.test\n");
    let mut over = Vec::new();
    for (what, long) in [
        ("paragraphs", paragraphs),
        ("one list", items),
        ("a definition", refers),
    ] {
        assert!(long.len() > 100_000);
        let (key, frame) = a_key_in(&long, cx);
        println!("{what}: a key {key:?}, a frame {frame:?}");
        // One block is read whole at each key, and so is all of a text with a definition, which
        // any of its links may be of: some fifty milliseconds when they are this long.
        let most = if what == "paragraphs" { 16 } else { 150 };
        if !cfg!(debug_assertions) && key + frame >= Duration::from_millis(most) {
            over.push((what, key, frame));
        }
    }
    assert!(over.is_empty(), "{over:?}");
}

/// What a key and a frame take in `long`, the middle one of twenty.
fn a_key_in(long: &str, cx: &mut TestAppContext) -> (Duration, Duration) {
    let (field, _, cx) = field(long, cx);
    click_after(6, cx);
    let (mut keys, mut frames) = (Vec::new(), Vec::new());
    for _ in 0..20 {
        let start = std::time::Instant::now();
        cx.simulate_input("x");
        let key = std::time::Instant::now();
        cx.update(|window, cx| window.render_frame(cx));
        keys.push(key - start);
        frames.push(key.elapsed());
    }
    keys.sort();
    frames.sort();
    assert!(text(&field, cx).contains("xxxx"));
    (keys[10], frames[10])
}
