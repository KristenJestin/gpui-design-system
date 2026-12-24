//! A text of code beside another that is only read, at the widths a panel gives them: their
//! colours, which this example gives them, marks on their lines, a text that comes from outside.
//!
//! ```text
//! cargo run --example code_editor [-- --light]
//! ```
//!
//! Type in the left one. "Go to 30" shows a line without taking the focus, "From outside" gives it
//! another text, which one undo takes back, "Save" takes what it holds as saved.

mod shot;

use std::ops::Range;

use gpui_design_system::{
    Button, CodeEditor, CodeEvent, Coloured, Field, Icon, Icons, Identity, Ink, LineMark,
    LineState, Tone, Type, palette,
};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, TaskExt as _, Window, WindowBounds, WindowOptions, div, px, size,
};

const TEXT: &str = "\
/* Waves on a pond, one drop at a time.
   A drop is a place and an age. */
use maths::{length, sin};

const SPEED: f32 = 1.8;
const DAMPING: f32 = 0.35; // per second

struct Drop {
	place: Vec2,
	age: f32,
}

fn height(at: Vec2, drops: &[Drop]) -> f32 {
	let mut sum = 0.0;
	for drop in drops {
		let far = length(at - drop.place);
		let front = SPEED * drop.age;
		if far > front {
			continue;
		}
		sum += sin((far - front) * 12.0) * fade(drop.age) / (1.0 + far * far); // the ring thins as it widens
	}
	sum
}

fn fade(age: f32) -> f32 {
	exp(-DAMPING * age)
}
";

const READ: &str = "\
/* What the pond is
   drawn with. */
fn main() {
	let name = \"pond\";
	let size = 512;
	let pond = Pond::open(name, size, \"a long line goes on past the edge\");
	pond.draw();
}
";

const KEYWORDS: [&str; 11] = [
    "use", "const", "struct", "fn", "let", "mut", "for", "in", "if", "continue", "return",
];

/// The inks of a line of this small language; what is left to the next line is 1 inside a comment
/// that is still open.
fn colour(line: &str, open: LineState) -> Coloured {
    let mut inks: Vec<(Range<usize>, Ink)> = Vec::new();
    let mut at = 0;
    let mut then = open;
    while at < line.len() {
        let rest = &line[at..];
        let first = rest.chars().next().unwrap();
        let word = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let (len, ink) = if then == 1 || rest.starts_with("/*") {
            let end = rest.find("*/").map(|end| end + 2);
            then = end.is_none().into();
            (end.unwrap_or(rest.len()), Some(Ink::Comment))
        } else if rest.starts_with("//") {
            (rest.len(), Some(Ink::Comment))
        } else if first == '"' {
            let end = rest[1..].find('"').map_or(rest.len(), |end| end + 2);
            (end, Some(Ink::String))
        } else if first.is_ascii_digit() {
            let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
            (end.unwrap_or(rest.len()), Some(Ink::Number))
        } else if word > 0 {
            let name = &rest[..word];
            let ink = if KEYWORDS.contains(&name) {
                Some(Ink::Keyword)
            } else if name.len() > 1 && name.chars().all(|c| c.is_uppercase() || c == '_') {
                Some(Ink::Constant)
            } else if first.is_uppercase() || name == "f32" {
                Some(Ink::Type)
            } else if rest[word..].starts_with('(') {
                Some(Ink::Function)
            } else {
                None
            };
            (word, ink)
        } else {
            (first.len_utf8(), None)
        };
        inks.extend(ink.map(|ink| (at..at + len, ink)));
        at += len;
    }
    Coloured { inks, then }
}

fn main() {
    let mut light = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--light" => light = true,
            other => panic!("unknown argument {other}"),
        }
    }
    gpui_kit::application().with_assets(Icons).run(move |cx| {
        gpui_design_system::init(Identity::new("Code editor"), cx);
        if light {
            gpui_design_system::appearance::appear(
                gpui_design_system::Appearance {
                    source: gpui_design_system::Source::Theme("own".into()),
                    shade: gpui_design_system::theme::Shade::Light,
                },
                cx,
            );
        }
        let bounds = Bounds::centered(None, size(px(980.), px(620.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            shot::prepare(window, cx);
            cx.new(|cx| Page::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}

struct Page {
    written: Entity<CodeEditor>,
    read: Entity<CodeEditor>,
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let written = cx.new(|cx| {
            let mut code = CodeEditor::new("written", "Waves", TEXT, window, cx);
            code.set_colouring(colour, cx);
            code.set_marks(
                [
                    LineMark::new(6, Tone::Ok, Icon::Change),
                    LineMark::new(9, Tone::Strong, Icon::Choose),
                    LineMark::new(18, Tone::Wait, Icon::Clock),
                    LineMark::new(21, Tone::Fail, Icon::Warning),
                ],
                cx,
            );
            code
        });
        let read = cx.new(|cx| {
            let mut code = CodeEditor::new("read", "Pond", READ, window, cx);
            code.set_colouring(colour, cx);
            code.set_read_only(true, cx);
            code.set_marks([LineMark::new(4, Tone::Quiet, Icon::Next)], cx);
            code
        });
        cx.subscribe(&written, |_, _, _: &CodeEvent, cx| cx.notify())
            .detach();
        Self { written, read }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let written = self.written.read(cx);
        let state = SharedString::from(format!(
            "line {}{}",
            written.line(cx),
            if written.differs() { ", not saved" } else { "" }
        ));
        let (go, give, save) = (
            self.written.clone(),
            self.written.clone(),
            self.written.clone(),
        );
        let buttons = div()
            .flex()
            .gap(px(8.))
            .child(
                Button::secondary("go", "Go to 30").on_click(move |_, _, cx| {
                    go.update(cx, |code, cx| code.go_to_line(30, cx));
                }),
            )
            .child(
                Button::secondary("give", "From outside").on_click(move |_, window, cx| {
                    give.update(cx, |code, cx| {
                        let text = format!("// Given from outside.\n{}", code.text(cx));
                        code.set_text(text, window, cx);
                    });
                }),
            )
            .child(Button::primary("save", "Save").on_click(move |_, _, cx| {
                save.update(cx, |code, cx| {
                    let text = code.text(cx);
                    code.set_saved(text, cx);
                    cx.notify();
                });
            }));
        div()
            .size_full()
            .bg(p.body)
            .text_color(p.text)
            .ui_text()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(buttons)
            .child(
                div()
                    .flex()
                    .gap(px(24.))
                    .child(
                        div().w(px(600.)).child(
                            Field::new(
                                "waves",
                                "Waves",
                                div().h(px(460.)).child(self.written.clone()),
                            )
                            .trailing(div().mono(11.).text_color(p.faint).child(state)),
                        ),
                    )
                    .child(div().w(px(300.)).child(Field::new(
                        "pond",
                        "Pond, only read",
                        div().h(px(460.)).child(self.read.clone()),
                    ))),
            )
    }
}
