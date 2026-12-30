//! The parts of a form (#248): several options or all of them, words that each turn on, several
//! values of one field, a list one adds to, a long text, a folder walked through, steps in an order, a
//! bubble held by its button and the line of a card they are made of. Each by the pointer and by the
//! keyboard, animated, and jumping with reduced motion.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER, PANEL};
use gpui_design_system::seen::seen;
use gpui_design_system::{
    Align, Button, FieldList, FieldListEvent, FolderEvent, FolderPicker, FolderPlace, ListPicker,
    Popover, Reorderable, Select, SelectOption, SettingRow, TextField, ToggleChips, follow_theme,
};
use gpui_kit::base::Root;
use gpui_kit::base::input::TextareaState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _,
    IntoElement, ParentElement, Pixels, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px, size,
};

/// A long name of invented words, longer than any column of these tests.
const LONG: &str = "Everything that was photographed on the way to the lake, on the way back, and \
                    on the two days it rained and nobody went anywhere";

type Draw = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// What a test draws, in a column `width` wide, under gpui-kit's root, which moves the focus.
struct Page {
    width: Pixels,
    draw: Draw,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(30.))
            .child(div().w(self.width).child((self.draw)(window, cx)))
    }
}

fn page(
    cx: &mut TestAppContext,
    make: impl FnOnce(&mut Window, &mut App) -> Draw,
) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let draw = make(window, cx);
        let page = cx.new(|_| Page {
            width: px(360.),
            draw,
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(700.), px(800.)));
    frame(cx);
    (built.unwrap(), cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.render_frame(cx);
    });
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let id = SharedString::from(id.to_owned());
    cx.update(|window, cx| window.click(id, cx));
    frame(cx);
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    frame(cx);
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = SharedString::from(id.to_owned());
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn height(id: &str, cx: &mut VisualTestContext) -> Pixels {
    bounds(id, cx).expect(id).size.height
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    bounds(id, cx).is_some()
}

fn label(id: &str, cx: &mut VisualTestContext) -> String {
    let id = SharedString::from(id.to_owned());
    cx.update(|window, _| window.find(id).label().unwrap_or_default().to_owned())
}

/// The page is drawn again when `kept` changes: it holds what the application does.
type Kept<T> = Rc<RefCell<T>>;

// ── Several, or all ────────────────────────────────────────────────────────────────────────────

fn albums(cx: &mut TestAppContext) -> (Kept<Vec<usize>>, FocusHandle, &mut VisualTestContext) {
    let kept = Kept::<Vec<usize>>::default();
    let chosen = kept.clone();
    let mut given = None;
    let (_, cx) = page(cx, |_, cx| {
        let focus = cx.focus_handle();
        given = Some(focus.clone());
        Box::new(move |_, _| {
            let told = chosen.clone();
            let names = ["Harbour", "Garden", LONG, "Portraits"];
            let options = names
                .iter()
                .enumerate()
                .map(|(n, name)| SelectOption::new(format!("{n}"), *name));
            let now = chosen.borrow().clone();
            Select::several("albums", "Every album", options, now)
                .track_focus(&focus)
                .on_change(move |chosen, window, _| {
                    *told.borrow_mut() = chosen;
                    window.refresh();
                })
                .into_any_element()
        })
    });
    (kept, given.unwrap(), cx)
}

#[gpui_kit::test]
fn several_or_all_the_list_stays_open_while_one_ticks(cx: &mut TestAppContext) {
    let (chosen, _, cx) = albums(cx);
    assert_eq!(label("albums", cx), "Every album");
    click("albums", cx);
    advance(cx, ENTER * 2);
    click("albums-option-1", cx);
    click("albums-option-3", cx);
    advance(cx, PANEL * 2);
    assert!(there("albums-menu", cx), "it stays open");
    assert_eq!(*chosen.borrow(), [1, 3], "in the order they were ticked");
    assert_eq!(label("albums", cx), "Garden, Portraits");

    click("albums-option-0", cx);
    assert_eq!(label("albums", cx), "Garden, Portraits +1");
    click("albums-option-3", cx);
    assert_eq!(*chosen.borrow(), [1, 0], "a second click unticks");
    click("albums-all", cx);
    assert!(chosen.borrow().is_empty(), "the first line means all");
    assert_eq!(label("albums", cx), "Every album");

    click("albums-backdrop", cx);
    advance(cx, PANEL * 2);
    assert!(!there("albums-menu", cx), "a click outside closes it");
}

#[gpui_kit::test]
fn several_or_all_by_the_keyboard(cx: &mut TestAppContext) {
    let (chosen, focus, cx) = albums(cx);
    cx.update(|window, cx| window.focus(&focus, cx));
    press("down", cx);
    advance(cx, ENTER * 2);
    press("down", cx);
    press("space", cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(*chosen.borrow(), [0, 1]);
    assert!(there("albums-menu", cx));
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(!there("albums-menu", cx));
    assert!(
        cx.update(|window, _| focus.is_focused(window)),
        "the select keeps the keyboard"
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_long_name_wraps_in_the_field_and_the_list_of_several(cx: &mut TestAppContext) {
    let (_, _, cx) = albums(cx);
    let one = height("albums", cx);
    click("albums", cx);
    advance(cx, ENTER * 2);
    let (short, long) = (height("albums-option-1", cx), height("albums-option-2", cx));
    assert!(long > short * 1.5, "{long:?} is several lines of {short:?}");
    let menu = bounds("albums-menu", cx).unwrap();
    assert!(bounds("albums-option-2", cx).unwrap().right() <= menu.right());

    click("albums-option-2", cx);
    advance(cx, PANEL / 3);
    let part = height("albums", cx);
    advance(cx, PANEL * 2);
    let whole = height("albums", cx);
    assert!(one < part && part < whole, "{one:?} < {part:?} < {whole:?}");
}

// ── Several words ──────────────────────────────────────────────────────────────────────────────

fn days(cx: &mut TestAppContext) -> (Kept<[bool; 3]>, &mut VisualTestContext) {
    let kept = Kept::<[bool; 3]>::default();
    let days = kept.clone();
    let (_, cx) = page(cx, |_, _| {
        Box::new(move |_, _| {
            let told = days.clone();
            let [a, b, c] = *days.borrow();
            ToggleChips::new("days", "Days")
                .word("mon", "Mon", a)
                .word("tue", "Tue", b)
                .word("long", LONG, c)
                .on_turn(move |day, on, window, _| {
                    told.borrow_mut()[day] = on;
                    window.refresh();
                })
                .into_any_element()
        })
    });
    (kept, cx)
}

#[gpui_kit::test]
fn several_words_each_turn_on_alone(cx: &mut TestAppContext) {
    let (days, cx) = days(cx);
    click("days-mon", cx);
    advance(cx, PANEL / 3);
    let part = seen("days-mon").unwrap();
    assert!(0. < part && part < 1., "its fill moves: {part}");
    click("days-tue", cx);
    advance(cx, PANEL * 2);
    assert_eq!(*days.borrow(), [true, true, false]);
    assert_eq!(seen("days-mon"), Some(1.));
    click("days-mon", cx);
    assert_eq!(*days.borrow(), [false, true, false]);
    advance(cx, PANEL * 2);
    // The pointer is still on it: its light is whole, and nothing moves.
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn several_words_by_the_keyboard(cx: &mut TestAppContext) {
    let (days, cx) = days(cx);
    press("tab", cx);
    press("tab", cx);
    advance(cx, HOVER * 2);
    assert_eq!(seen("days-tue-focus-ring"), Some(1.), "each is a stop");
    press("space", cx);
    assert_eq!(*days.borrow(), [false, true, false]);
    press("enter", cx);
    assert_eq!(*days.borrow(), [false; 3]);
}

#[gpui_kit::test]
fn a_long_word_wraps_inside_its_chip(cx: &mut TestAppContext) {
    let (_, cx) = days(cx);
    let (short, long) = (
        bounds("days-mon", cx).unwrap(),
        bounds("days-long", cx).unwrap(),
    );
    assert!(long.size.height > short.size.height * 1.5);
    assert!(long.size.width <= px(360.), "within its column: {long:?}");
}

#[gpui_kit::test]
fn with_reduced_motion_a_word_turns_on_at_once(cx: &mut TestAppContext) {
    let (_, cx) = days(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click("days-mon", cx);
    assert_eq!(seen("days-mon"), Some(1.));
}

// ── Several values of one field ────────────────────────────────────────────────────────────────

fn addresses<'a>(
    values: &'static [&'static str],
    cx: &'a mut TestAppContext,
) -> (Entity<FieldList>, Kept<usize>, &'a mut VisualTestContext) {
    let mut built = None;
    let told = Kept::<usize>::default();
    let changes = told.clone();
    let (_, cx) = page(cx, |window, cx| {
        let values = values.iter().map(|value| SharedString::from(*value));
        let list = cx.new(|cx| FieldList::new("to", "Address", values, window, cx));
        cx.subscribe(&list, move |_, _: &FieldListEvent, _| {
            *changes.borrow_mut() += 1
        })
        .detach();
        built = Some(list.clone());
        Box::new(move |_, _| list.clone().into_any_element())
    });
    (built.unwrap(), told, cx)
}

fn values(list: &Entity<FieldList>, cx: &mut VisualTestContext) -> Vec<String> {
    list.read_with(cx, |list, cx| {
        list.values(cx)
            .iter()
            .map(|value| value.to_string())
            .collect()
    })
}

#[gpui_kit::test]
fn several_values_of_a_field_have_a_first_one(cx: &mut TestAppContext) {
    let (list, told, cx) = addresses(&["The quay", "The lake", "The hill"], cx);
    assert_eq!(label("to-0-first", cx), "First");
    assert_eq!(label("to-2-first", cx), "Make first");
    let before = bounds("to-2", cx).unwrap().top();
    click("to-2-first", cx);
    advance(cx, PANEL / 3);
    let part = bounds("to-2", cx).unwrap().top();
    advance(cx, PANEL * 2);
    let after = bounds("to-2", cx).unwrap().top();
    assert!(after < part && part < before, "it slides to the top");
    assert_eq!(values(&list, cx), ["The hill", "The quay", "The lake"]);
    assert_eq!(label("to-2-first", cx), "First");
    assert_eq!(label("to-0-first", cx), "Make first");
    assert_eq!(*told.borrow(), 1);
    // The button that slid under the pointer is lit, until it leaves.
    cx.simulate_mouse_move(point(px(690.), px(790.)), None, Default::default());
    advance(cx, HOVER * 2);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_value_is_added_with_the_caret_in_it_and_removed(cx: &mut TestAppContext) {
    let (list, _, cx) = addresses(&["The quay"], cx);
    assert!(!there("to-0-remove", cx), "alone, it is a plain field");
    assert!(!there("to-0-first", cx));
    let alone = height("to", cx);
    click("to-add", cx);
    advance(cx, PANEL / 3);
    let part = height("to", cx);
    advance(cx, PANEL * 2);
    let two = height("to", cx);
    assert!(alone < part && part < two, "it unfolds");
    cx.update(|window, cx| window.input("The lake", cx));
    frame(cx);
    assert_eq!(values(&list, cx), ["The quay", "The lake"]);

    click("to-0-remove", cx);
    advance(cx, PANEL / 3);
    let folding = height("to", cx);
    assert!(alone < folding && folding < two, "it folds away");
    advance(cx, PANEL * 2);
    assert_eq!(height("to", cx), alone);
    assert_eq!(values(&list, cx), ["The lake"]);
    assert!(!there("to-1-remove", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn several_values_by_the_keyboard(cx: &mut TestAppContext) {
    let (list, _, cx) = addresses(&["The quay", "The lake"], cx);
    // The first value, its cross, the second one, its button.
    for _ in 0..4 {
        press("tab", cx);
    }
    press("enter", cx);
    assert_eq!(values(&list, cx), ["The lake", "The quay"]);
    advance(cx, PANEL * 2);
    // The button that was pressed is gone: the caret is in the value it made the first.
    cx.update(|window, cx| window.input("!", cx));
    assert!(values(&list, cx)[0].contains('!'));
}

// ── A list one adds to ─────────────────────────────────────────────────────────────────────────

fn guests(cx: &mut TestAppContext) -> (Kept<Vec<SharedString>>, &mut VisualTestContext) {
    let kept = Kept::<Vec<SharedString>>::default();
    let guests = kept.clone();
    let (_, cx) = page(cx, |_, _| {
        Box::new(move |_, _| {
            let told = guests.clone();
            let options = [("ada", "Ada"), ("noor", "Noor"), ("all", LONG)]
                .map(|(key, name)| SelectOption::new(key, name).line("Brings something"));
            ListPicker::new("guests", "Guests", options, guests.borrow().clone())
                .adds("Add a guest")
                .none("Nobody yet.")
                .on_change(move |next, window, _| {
                    *told.borrow_mut() = next;
                    window.refresh();
                })
                .into_any_element()
        })
    });
    (kept, cx)
}

#[gpui_kit::test]
fn a_list_one_adds_to_has_a_line_for_each(cx: &mut TestAppContext) {
    let (guests, cx) = guests(cx);
    assert_eq!(label("guests-none", cx), "Nobody yet.");
    click("guests-add", cx);
    advance(cx, ENTER * 2);
    click("guests-add-option-noor", cx);
    advance(cx, PANEL * 2);
    assert_eq!(*guests.borrow(), ["noor"]);
    assert!(there("guests-line-noor", cx) && !there("guests-none", cx));
    let one = height("guests", cx);

    click("guests-add", cx);
    advance(cx, ENTER * 2);
    assert!(
        !there("guests-add-option-noor", cx),
        "only what is left is offered"
    );
    click("guests-add-option-all", cx);
    advance(cx, PANEL / 3);
    let part = height("guests", cx);
    advance(cx, PANEL * 2);
    let two = height("guests", cx);
    assert!(one < part && part < two, "it unfolds");
    let (short, long) = (
        height("guests-line-noor", cx),
        height("guests-line-all", cx),
    );
    assert!(long > short, "a long name wraps: {long:?} > {short:?}");

    click("guests-line-all-remove", cx);
    advance(cx, PANEL / 3);
    assert!(
        there("guests-line-all", cx),
        "it is still there as it folds"
    );
    advance(cx, PANEL * 2);
    assert!(!there("guests-line-all", cx));
    click("guests-line-noor-remove", cx);
    advance(cx, PANEL * 2);
    assert!(guests.borrow().is_empty() && there("guests-none", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_list_one_adds_to_by_the_keyboard(cx: &mut TestAppContext) {
    let (guests, cx) = guests(cx);
    press("tab", cx);
    press("enter", cx);
    advance(cx, ENTER * 2);
    press("down", cx);
    press("enter", cx);
    advance(cx, PANEL * 2);
    assert_eq!(*guests.borrow(), ["ada"]);
    press("shift-tab", cx);
    press("enter", cx);
    advance(cx, PANEL * 2);
    assert!(guests.borrow().is_empty(), "its cross is a stop");
    press("enter", cx);
    advance(cx, ENTER * 2);
    assert!(there("guests-add-menu", cx), "then the button has the keys");
}

// ── A long text ────────────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_long_text_grows_with_what_is_written_up_to_a_height(cx: &mut TestAppContext) {
    let mut built = None;
    let (_, cx) = page(cx, |window, cx| {
        let input = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        built = Some(input.clone());
        Box::new(move |_, _| {
            TextField::long("about", &input, "About")
                .rows(2, 5)
                .into_any_element()
        })
    });
    let input = built.unwrap();
    advance(cx, PANEL * 2);
    let empty = height("about", cx);
    cx.update(|window, cx| {
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
    });
    frame(cx);
    let write = |text: &str, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            input.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx))
        });
        frame(cx);
    };
    write("one\ntwo\nthree\nfour", cx);
    advance(cx, PANEL / 3);
    let part = height("about", cx);
    advance(cx, PANEL * 2);
    let four = height("about", cx);
    assert!(empty < part && part < four, "{empty:?} {part:?} {four:?}");
    write(&"a line\n".repeat(40), cx);
    advance(cx, PANEL * 2);
    let most = height("about", cx);
    assert!(four < most && most < four * 1.5, "it stops: {most:?}");
    write("", cx);
    advance(cx, PANEL * 2);
    assert_eq!(height("about", cx), empty);
    assert_eq!(pending_frames(cx), 0);
}

// ── A folder ───────────────────────────────────────────────────────────────────────────────────

fn home() -> FolderPlace {
    FolderPlace::new("~")
        .folder("k-music", "music")
        .folder("k-long", LONG)
}

fn music() -> FolderPlace {
    FolderPlace::new("~/music").up("k-home", "Back to your home")
}

fn folder(
    cx: &mut TestAppContext,
) -> (
    Entity<FolderPicker>,
    Kept<Vec<FolderEvent>>,
    &mut VisualTestContext,
) {
    let mut built = None;
    let asked = Kept::<Vec<FolderEvent>>::default();
    let told = asked.clone();
    let (_, cx) = page(cx, |window, cx| {
        let picker = cx.new(|cx| FolderPicker::new("f", home(), window, cx));
        cx.subscribe(&picker, move |_, event: &FolderEvent, _| {
            told.borrow_mut().push(event.clone())
        })
        .detach();
        built = Some(picker.clone());
        Box::new(move |_, _| picker.clone().into_any_element())
    });
    advance(cx, ENTER * 3);
    (built.unwrap(), asked, cx)
}

fn show(picker: &Entity<FolderPicker>, place: FolderPlace, cx: &mut VisualTestContext) {
    cx.update(|window, cx| picker.update(cx, |picker, cx| picker.show(place, window, cx)));
    frame(cx);
}

fn path(picker: &Entity<FolderPicker>, cx: &mut VisualTestContext) -> String {
    picker.read_with(cx, |picker, cx| picker.path(cx).to_string())
}

#[gpui_kit::test]
fn a_folder_is_walked_through_by_what_the_application_answers(cx: &mut TestAppContext) {
    let (picker, asked, cx) = folder(cx);
    assert_eq!(path(&picker, cx), "~");
    assert!(height("f-folder-1", cx) > height("f-folder-0", cx) * 1.5);
    click("f-folder-0", cx);
    assert_eq!(asked.take(), [FolderEvent::Open("k-music".into())]);
    advance(cx, HOVER * 2);
    assert_eq!(seen("f-waiting"), Some(1.), "it waits for the answer");
    assert_eq!(path(&picker, cx), "~", "and goes nowhere by itself");
    click("f-folder-0", cx);
    assert!(asked.take().is_empty(), "it asks once");

    show(&picker, music(), cx);
    advance(cx, ENTER * 3);
    assert_eq!(path(&picker, cx), "~/music");
    assert_eq!(seen("f-waiting"), Some(0.));
    assert_eq!(label("f-empty", cx), "No folder in it.");
    click("f-up", cx);
    assert_eq!(asked.take(), [FolderEvent::Open("k-home".into())]);
    show(&picker, home(), cx);
    advance(cx, ENTER * 3);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_folder_by_the_keyboard(cx: &mut TestAppContext) {
    let (picker, asked, cx) = folder(cx);
    press("tab", cx);
    press("tab", cx);
    press("down", cx);
    press("enter", cx);
    assert_eq!(asked.take(), [FolderEvent::Open("k-music".into())]);
    show(&picker, music(), cx);
    press("left", cx);
    assert_eq!(asked.take(), [FolderEvent::Open("k-home".into())]);
    show(&picker, home(), cx);
    press("down", cx);
    press("right", cx);
    assert_eq!(asked.take(), [FolderEvent::Open("k-long".into())]);
}

#[gpui_kit::test]
fn a_folder_is_typed_and_what_is_written_is_left_alone(cx: &mut TestAppContext) {
    let (picker, asked, cx) = folder(cx);
    press("tab", cx);
    press("end", cx);
    cx.update(|window, cx| window.input("/music/", cx));
    frame(cx);
    let last = asked.take().pop();
    assert_eq!(last, Some(FolderEvent::Typed("~/music/".into())));
    show(&picker, music(), cx);
    assert_eq!(path(&picker, cx), "~/music/", "the caret is in it");
    assert!(there("f-up", cx) && !there("f-folder-0", cx));
    cx.update(|_, cx| picker.update(cx, |picker, cx| picker.refuse("Not a folder.", cx)));
    frame(cx);
    advance(cx, PANEL * 2);
    assert_eq!(label("f-where-error", cx), "Not a folder.");
}

#[gpui_kit::test]
fn a_folder_is_made_where_one_is(cx: &mut TestAppContext) {
    let (_, asked, cx) = folder(cx);
    let folded = height("f", cx);
    click("f-make", cx);
    advance(cx, PANEL / 3);
    let part = height("f", cx);
    advance(cx, PANEL * 2);
    assert!(folded < part && part < height("f", cx), "its field unfolds");
    cx.update(|window, cx| window.input("  winter ", cx));
    press("enter", cx);
    assert_eq!(asked.take(), [FolderEvent::Make("winter".into())]);
    advance(cx, PANEL * 2);
    assert_eq!(height("f", cx), folded);
    assert!(!there("f-name", cx));
    assert_eq!(pending_frames(cx), 0);
}

// ── Steps in an order ──────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn steps_in_an_order_are_moved_by_their_number_with_the_arrows(cx: &mut TestAppContext) {
    let steps: Kept<Vec<&'static str>> = Rc::new(RefCell::new(vec!["soak", "light", "serve"]));
    let kept = steps.clone();
    let (_, cx) = page(cx, |_, _| {
        Box::new(move |_, _| {
            let told = kept.clone();
            kept.borrow()
                .iter()
                .fold(Reorderable::new("steps"), |list, step| {
                    list.row(*step, SettingRow::new(*step, *step))
                })
                .numbered(|place| format!("Step {place}"))
                .on_move_row(move |mv, window, _| {
                    let mut steps = told.borrow_mut();
                    let at = steps.iter().position(|step| mv.row == *step).unwrap();
                    let step = steps.remove(at);
                    steps.insert(mv.index, step);
                    window.refresh();
                })
                .into_any_element()
        })
    });
    assert_eq!(label("steps-row-light-number", cx), "Step 2");
    press("tab", cx);
    let top = |cx: &mut VisualTestContext| bounds("steps-row-soak", cx).unwrap().top();
    let first = top(cx);
    press("down", cx);
    assert_eq!(*steps.borrow(), ["light", "soak", "serve"]);
    advance(cx, PANEL / 3);
    let part = top(cx);
    advance(cx, PANEL * 2);
    assert!(first < part && part < top(cx), "it slides there");
    assert_eq!(label("steps-row-soak-number", cx), "Step 2");
    press("down", cx);
    press("down", cx);
    assert_eq!(
        *steps.borrow(),
        ["light", "serve", "soak"],
        "the keyboard stays on the row, which stops at the end"
    );
    press("up", cx);
    assert_eq!(*steps.borrow(), ["light", "soak", "serve"]);
    advance(cx, PANEL * 3);
    assert_eq!(pending_frames(cx), 0);
}

// ── A bubble held by its button ────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_bubble_is_held_by_its_button_and_the_rest_steps_back(cx: &mut TestAppContext) {
    let (_, cx) = page(cx, |_, cx| {
        let help = cx.new(|cx| {
            Popover::new(
                "help",
                |open, toggle, _, _| {
                    Button::secondary("ask", "Help me")
                        .expanded(open)
                        .track_focus(toggle.focus())
                        .on_click(move |_, window, cx| toggle.call(window, cx))
                        .into_any_element()
                },
                |_, _| {
                    div()
                        .w(px(260.))
                        .h(px(80.))
                        .child("In a few words")
                        .into_any_element()
                },
                cx,
            )
            .align(Align::Start)
            .held()
        });
        Box::new(move |_, _| help.clone().into_any_element())
    });
    click("ask", cx);
    advance(cx, PANEL / 3);
    let part = seen("help-veil").unwrap();
    assert!(0. < part && part < 1., "the page steps back: {part}");
    advance(cx, PANEL * 2);
    let (button, panel) = (bounds("ask", cx).unwrap(), bounds("help-menu", cx).unwrap());
    let gap = panel.top() - button.bottom();
    assert!(px(6.) < gap && gap < px(16.), "under it, close: {gap:?}");
    let tail = px(seen("help-tail").unwrap());
    assert!((tail - button.center().x).abs() < px(1.), "at its middle");
    press("escape", cx);
    advance(cx, PANEL * 2);
    assert!(!there("help-menu", cx));
    assert_eq!(pending_frames(cx), 0);
}

// ── The line of a card ─────────────────────────────────────────────────────────────────────────

#[gpui_kit::test]
fn a_long_name_wraps_beside_its_control_and_over_it_when_there_is_no_room(cx: &mut TestAppContext) {
    let (page, cx) = page(cx, |_, _| {
        Box::new(|_, _| {
            SettingRow::new("row", LONG)
                .line(LONG)
                .control(Button::secondary("change", "Change it all"))
                .into_any_element()
        })
    });
    let find = |cx: &mut VisualTestContext| {
        (
            bounds("row", cx).unwrap(),
            bounds("row-name", cx).unwrap(),
            bounds("change", cx).unwrap(),
        )
    };
    let (row, name, control) = find(cx);
    assert!(name.size.height > px(39.), "several lines: {name:?}");
    assert!(name.right() <= control.left() && control.right() <= row.right());

    page.update(cx, |page, cx| {
        page.width = px(220.);
        cx.notify();
    });
    frame(cx);
    let (row, name, control) = find(cx);
    assert!(control.top() >= name.bottom(), "under the words");
    assert!(name.right() <= row.right() && control.right() <= row.right());
}
