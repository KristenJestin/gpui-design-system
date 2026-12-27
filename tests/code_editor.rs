//! The editor of code, on GPUI's test platform, under gpui-kit's root, which moves the focus.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{advance, init};
use gpui_design_system::motion::{HOVER, PANEL};
use gpui_design_system::seen::seen;
use gpui_design_system::{Button, CodeEditor, CodeEvent, Coloured, Icon, Ink, LineMark, Tone};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement, ParentElement,
    Render, ScrollDelta, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};

struct Page {
    before: FocusHandle,
    code: Entity<CodeEditor>,
    after: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(400.))
            .flex()
            .flex_col()
            .child(Button::quiet("before", "Before").track_focus(&self.before))
            .child(div().h(px(200.)).child(self.code.clone()))
            .child(Button::quiet("after", "After").track_focus(&self.after))
    }
}

struct Shown<'a> {
    code: Entity<CodeEditor>,
    before: FocusHandle,
    text: FocusHandle,
    after: FocusHandle,
    told: Rc<RefCell<Vec<CodeEvent>>>,
    cx: &'a mut VisualTestContext,
}

impl Shown<'_> {
    fn value(&mut self) -> String {
        self.code
            .read_with(self.cx, |code, cx| code.text(cx).to_string())
    }

    fn line(&mut self) -> usize {
        self.code.read_with(self.cx, |code, cx| code.line(cx))
    }

    /// The first line in sight.
    fn top(&mut self) -> usize {
        self.code
            .read_with(self.cx, |code, cx| code.view(cx).unwrap().0)
    }

    fn update<R>(
        &mut self,
        f: impl FnOnce(&mut CodeEditor, &mut Window, &mut Context<CodeEditor>) -> R,
    ) -> R {
        let done = self
            .cx
            .update(|window, cx| self.code.update(cx, |code, cx| f(code, window, cx)));
        self.cx.run_until_parked();
        self.draw();
        done
    }

    fn draw(&mut self) {
        self.cx.update(|window, cx| window.render_frame(cx));
    }

    fn press(&mut self, key: &str) {
        self.cx.update(|window, cx| window.press(key, cx));
        self.cx.run_until_parked();
    }

    fn enter(&mut self) {
        self.cx.update(|window, cx| window.focus(&self.text, cx));
        self.draw();
    }

    fn focused(&mut self, handle: &FocusHandle) -> bool {
        self.cx.update(|window, _| handle.is_focused(window))
    }

    /// What was told since the last time.
    fn told(&mut self) -> Vec<CodeEvent> {
        self.told.borrow_mut().drain(..).collect()
    }
}

fn show<'a>(text: &str, cx: &'a mut TestAppContext) -> Shown<'a> {
    init(cx);
    show_at(None, text, cx)
}

/// The same, once the kit is initialised. A `line` is gone to before anything is drawn.
fn show_at<'a>(line: Option<usize>, text: &str, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut built = None;
    let text = text.to_owned();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            before: cx.focus_handle().tab_stop(true),
            code: cx.new(|cx| {
                let mut code = CodeEditor::new("code", "Code", text, window, cx);
                if let Some(line) = line {
                    code.go_to_line(line, cx);
                }
                code
            }),
            after: cx.focus_handle().tab_stop(true),
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let (code, before, after) = page.read_with(cx, |page, _| {
        (page.code.clone(), page.before.clone(), page.after.clone())
    });
    let text = cx.update(|_, cx| {
        let told = told.clone();
        cx.subscribe(&code, move |_, event: &CodeEvent, _| {
            told.borrow_mut().push(*event)
        })
        .detach();
        code.focus_handle(cx)
    });
    let mut shown = Shown {
        code,
        before,
        text,
        after,
        told,
        cx,
    };
    shown.draw();
    shown
}

/// `count` lines, each saying its number.
fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| format!("let value_{n} = {n};"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The first word of a line is a keyword, all of it a comment from a `/*` to a `*/`.
fn colour(line: &str, open: u32) -> Coloured {
    let then = match (line.contains("*/"), line.contains("/*")) {
        (true, _) => 0,
        (_, true) => 1,
        _ => open,
    };
    let inks = if open == 1 {
        vec![(0..line.len(), Ink::Comment)]
    } else {
        vec![(0..line.find(' ').unwrap_or(line.len()), Ink::Keyword)]
    };
    Coloured { inks, then }
}

#[gpui_kit::test]
fn ten_thousand_lines_are_typed_in_without_waiting(cx: &mut TestAppContext) {
    let mut shown = show(&lines(10_000), cx);
    let whole = shown.value().len();
    let read = Rc::new(Cell::new(0));
    let counted = read.clone();
    shown.update(|code, _, cx| {
        code.set_colouring(
            move |line, open| {
                counted.set(counted.get() + line.len());
                colour(line, open)
            },
            cx,
        );
    });
    // What is in sight has its inks at once, and the end once the window had time for it.
    assert_eq!(shown.code.read_with(shown.cx, |c, _| c.inks(1).len()), 1);
    assert!(read.get() < whole / 4, "{} of {whole}", read.get());
    advance(shown.cx, Duration::from_secs(1));
    let inks = |shown: &mut Shown| shown.code.read_with(shown.cx, |code, _| code.inks(10_000));
    assert_eq!(inks(&mut shown), [(0..3, Ink::Keyword)]);
    assert_eq!(read.get(), whole - 9_999, "each line is read once");

    // A key reads the line it is typed in and no other.
    shown.enter();
    shown.update(|code, _, cx| code.go_to_line(5_000, cx));
    read.set(0);
    shown.cx.simulate_input("x");
    assert!((1..100).contains(&read.get()), "{}", read.get());

    // One that changes all that follows does not read it all before it is drawn.
    shown.update(|code, _, cx| code.go_to_line(1, cx));
    shown.cx.simulate_input("/");
    read.set(0);
    shown.cx.simulate_input("*");
    assert!(read.get() < whole / 4, "{} of {whole}", read.get());
    assert!(shown.value().starts_with("/*let"));
    advance(shown.cx, Duration::from_secs(1));
    assert_eq!(inks(&mut shown)[0].1, Ink::Comment);
}

#[gpui_kit::test]
fn the_colouring_is_given_by_who_uses_it(cx: &mut TestAppContext) {
    let mut shown = show("let a\nlet b */\nlet c", cx);
    let inks = |shown: &mut Shown, line| shown.code.read_with(shown.cx, |code, _| code.inks(line));
    assert!(
        inks(&mut shown, 1).is_empty(),
        "the kit has none of its own"
    );

    shown.update(|code, _, cx| code.set_colouring(colour, cx));
    assert_eq!(inks(&mut shown, 1), [(0..3, Ink::Keyword)]);
    assert_eq!(inks(&mut shown, 2), [(0..3, Ink::Keyword)]);

    shown.enter();
    shown.cx.simulate_input("/*");
    assert_eq!(inks(&mut shown, 2), [(0..8, Ink::Comment)]);
    assert_eq!(inks(&mut shown, 3), [(0..3, Ink::Keyword)]);

    // Another one takes its place, and a text from outside has its inks too.
    shown.update(|code, window, cx| {
        code.set_colouring(
            |line, _| Coloured {
                inks: vec![(0..line.len(), Ink::String)],
                then: 0,
            },
            cx,
        );
        code.set_text("one\ntwo", window, cx);
    });
    assert_eq!(inks(&mut shown, 2), [(0..3, Ink::String)]);
}

#[gpui_kit::test]
fn a_line_is_marked_with_a_tone_and_a_sign(cx: &mut TestAppContext) {
    let mut shown = show(&lines(5), cx);
    let wrong = LineMark::new(2, Tone::Fail, Icon::Warning);
    let changed = LineMark::new(4, Tone::Ok, Icon::Change);
    shown.update(|code, _, cx| code.set_marks([wrong, changed], cx));
    assert!(seen("code-mark-2").unwrap() < 0.5, "it fades in");
    advance(shown.cx, HOVER * 2);
    assert_eq!(seen("code-mark-2"), Some(1.));
    assert_eq!(seen("code-mark-4"), Some(1.));

    // Each follows its line, whoever adds one above.
    shown.enter();
    shown.press("enter");
    shown.draw();
    assert_eq!(seen("code-mark-3"), Some(1.));
    assert_eq!(seen("code-mark-5"), Some(1.));
    let longer = format!("first\n{}", shown.value());
    shown.update(|code, window, cx| {
        code.set_text(longer, window, cx);
        code.set_marks([LineMark { line: 4, ..wrong }], cx);
    });
    assert_eq!(seen("code-mark-4"), Some(1.), "it was there: it stays");
    assert!(seen("code-mark-6").unwrap() > 0.5, "it fades out");
    advance(shown.cx, HOVER * 2);
    let left = seen("code-mark-6").unwrap();
    assert!(left < 0.1, "{left}");
}

#[gpui_kit::test]
fn the_line_of_the_caret_is_told(cx: &mut TestAppContext) {
    let mut shown = show("one\ntwo\nthree", cx);
    shown.enter();
    assert_eq!(shown.line(), 1);
    assert_eq!(shown.told(), []);
    shown.press("down");
    assert_eq!(shown.line(), 2);
    assert_eq!(shown.told(), [CodeEvent::CaretLine(2)]);
    shown.press("right");
    assert_eq!(shown.told(), [], "on the same line");
    shown.press("enter");
    let mut told = shown.told();
    told.sort_by_key(|event| *event == CodeEvent::Changed);
    assert_eq!(told, [CodeEvent::CaretLine(3), CodeEvent::Changed]);
}

#[gpui_kit::test]
fn going_to_a_line_does_not_take_the_focus(cx: &mut TestAppContext) {
    let mut shown = show(&lines(1_000), cx);
    let before = shown.before.clone();
    shown.cx.update(|window, cx| window.focus(&before, cx));
    shown.update(|code, _, cx| code.go_to_line(500, cx));
    assert!(shown.focused(&before));
    assert_eq!(shown.line(), 500);
    assert_eq!(shown.told(), [], "who asked for it knows");

    // The view glides there.
    advance(shown.cx, PANEL / 4);
    let part = shown.top();
    assert!((2..480).contains(&part), "{part}");
    advance(shown.cx, PANEL * 2);
    let top = shown.top();
    assert!((480..=500).contains(&top), "{top}");

    // A line in sight moves nothing, and one past the end is the last.
    shown.update(|code, _, cx| code.go_to_line(501, cx));
    advance(shown.cx, PANEL * 2);
    assert_eq!(shown.top(), top);
    shown.update(|code, _, cx| code.go_to_line(5_000, cx));
    assert_eq!(shown.line(), 1_000);
    assert!(shown.focused(&before));

    // A scroll of the person's stops it.
    advance(shown.cx, PANEL / 4);
    shown.cx.update(|window, cx| {
        let up = ScrollDelta::Pixels(point(px(0.), px(2_000.)));
        window.scroll("code-text", up, cx);
    });
    shown.draw();
    let stopped = shown.top();
    advance(shown.cx, PANEL * 2);
    assert_eq!(shown.top(), stopped);
}

#[gpui_kit::test]
fn a_line_gone_to_before_the_first_image_is_in_the_middle(cx: &mut TestAppContext) {
    init(cx);
    // Near the start and the end, it is as near to the middle as the text allows.
    for line in [500, 3, 1_000] {
        let mut shown = show_at(Some(line), &lines(1_000), cx);
        assert_eq!(shown.line(), line);
        let first = shown.top();
        advance(shown.cx, PANEL * 2);
        assert_eq!(shown.top(), first, "{line}: nothing glides");

        // Where a text that was drawn shows it, coming from out of sight.
        let far = if line == 500 { 1 } else { 500 };
        for line in [far, line] {
            shown.update(|code, _, cx| code.go_to_line(line, cx));
            advance(shown.cx, PANEL * 2);
        }
        assert_eq!(shown.top(), first, "{line}");
    }
}

#[gpui_kit::test]
fn a_text_from_outside_keeps_the_caret_and_the_view(cx: &mut TestAppContext) {
    let mut shown = show(&lines(1_000), cx);
    shown.enter();
    shown.update(|code, _, cx| code.go_to_line(500, cx));
    advance(shown.cx, PANEL * 2);
    shown.press("right");
    let top = shown.top();
    shown.told();

    let longer = format!("a\nb\n{}", lines(1_000));
    shown.update(|code, window, cx| code.set_text(longer.clone(), window, cx));
    assert_eq!(shown.value(), longer);
    assert_eq!(shown.line(), 502);
    assert_eq!(shown.top(), top + 2);
    assert_eq!(shown.told(), [CodeEvent::CaretLine(502)]);
    let text = shown.text.clone();
    assert!(shown.focused(&text));

    // It is on the character it was on.
    shown.cx.simulate_input("X");
    assert!(shown.value().contains("\nlXet value_500 "));
    assert_eq!(shown.told(), [CodeEvent::Changed]);
}

#[gpui_kit::test]
fn a_text_from_outside_is_undone(cx: &mut TestAppContext) {
    let mut shown = show("one\ntwo", cx);
    shown.enter();
    shown.cx.simulate_input("x");
    shown.update(|code, window, cx| code.set_text("zero\nxone\nthree", window, cx));
    assert_eq!(shown.line(), 2);
    shown.told();

    shown.press("ctrl-z");
    assert_eq!(shown.value(), "xone\ntwo", "it alone");
    assert_eq!(shown.line(), 1);
    assert!(shown.told().contains(&CodeEvent::Changed));
    shown.press("ctrl-z");
    assert_eq!(shown.value(), "one\ntwo");
    shown.press("ctrl-y");
    shown.press("ctrl-y");
    assert_eq!(shown.value(), "zero\nxone\nthree");
}

#[gpui_kit::test]
fn escape_leaves_the_text(cx: &mut TestAppContext) {
    let mut shown = show("one\ntwo", cx);
    let (before, text, after) = (
        shown.before.clone(),
        shown.text.clone(),
        shown.after.clone(),
    );
    shown.cx.update(|window, cx| window.focus(&before, cx));
    shown.press("tab");
    assert!(shown.focused(&text), "Tab enters");
    shown.cx.simulate_input("x");
    shown.press("tab");
    assert!(shown.focused(&text), "Tab stays");
    assert_eq!(shown.value(), "x\tone\ntwo", "Tab writes a tab");
    shown.told();

    shown.press("escape");
    assert!(!shown.focused(&text));
    assert_eq!(shown.told(), [CodeEvent::Left]);
    shown.press("tab");
    assert!(shown.focused(&after), "Tab goes on");
    shown.press("shift-tab");
    assert!(shown.focused(&text), "Shift+Tab comes back");
    shown.press("escape");
    shown.press("shift-tab");
    assert!(shown.focused(&text), "from where Escape left too");
}

#[gpui_kit::test]
fn a_text_that_is_only_read_takes_no_typing(cx: &mut TestAppContext) {
    let mut shown = show("one\ntwo", cx);
    shown.update(|code, _, cx| code.set_read_only(true, cx));
    shown.enter();
    shown.cx.simulate_input("x");
    assert_eq!(shown.value(), "one\ntwo");
    shown.press("down");
    assert_eq!(shown.line(), 2, "the caret still goes through it");
    shown.update(|code, window, cx| code.set_text("one\ntwo\nthree", window, cx));
    assert_eq!(shown.value(), "one\ntwo\nthree");
    let after = shown.after.clone();
    shown.press("tab");
    assert!(shown.focused(&after), "Tab goes on");
}

#[gpui_kit::test]
fn the_text_says_whether_it_differs_from_what_is_saved(cx: &mut TestAppContext) {
    let mut shown = show("one", cx);
    let differs = |shown: &mut Shown| shown.code.read_with(shown.cx, |code, _| code.differs());
    assert!(!differs(&mut shown));
    shown.enter();
    shown.cx.simulate_input("x");
    assert!(differs(&mut shown));
    shown.press("backspace");
    assert!(!differs(&mut shown), "typed back");
    shown.update(|code, window, cx| code.set_text("two", window, cx));
    assert!(differs(&mut shown));
    shown.update(|code, _, cx| code.set_saved("two", cx));
    assert!(!differs(&mut shown));
}
