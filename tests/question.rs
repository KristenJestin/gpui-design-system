//! A question with more than two ways out, on GPUI's test platform, under gpui-kit's root, which
//! moves the focus: the ways are told apart, Enter never takes the danger, the main action waits
//! for the name and says so, and what it is about stays in the dialog, the buttons in sight.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, MODAL, PANEL};
use gpui_design_system::{Button, DiffLine, DiffLines, Question, QuestionPicture, seen};
use gpui_kit::base::Root;
use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Image, ImageFormat, IntoElement,
    ParentElement, Pixels, Render, SharedString, Styled, TestAppContext, VisualTestContext, Window,
    div, point, px, size,
};

type Told = Rc<RefCell<Vec<String>>>;

struct Page {
    open: bool,
    /// How many pictures, and which one's name is asked.
    pictures: usize,
    asked: Option<usize>,
    named: bool,
    proposed: SharedString,
    /// Whether another way out is beside the danger.
    other: bool,
    /// How many lines it is about.
    lines: usize,
    focus: FocusHandle,
    told: Told,
}

/// A picture of its own ratio.
fn picture(n: usize) -> Arc<Image> {
    let (wide, high) = [(40, 30), (30, 90), (160, 20)][n % 3];
    let drawing = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{wide}" height="{high}"><rect width="{wide}" height="{high}"/></svg>"#
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, drawing.into_bytes()))
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        // Every way out closes the question, as an application does.
        let tell = move |what: String, cx: &mut gpui_kit::App| {
            view.update(cx, |page, cx| {
                page.told.borrow_mut().push(what);
                page.open = false;
                cx.notify();
            })
            .ok();
        };
        let act = |what: &'static str| {
            let tell = tell.clone();
            move |_: &mut Window, cx: &mut gpui_kit::App| tell(what.into(), cx)
        };
        let mut question = Question::new("leave", "Close the album?")
            .sentence("It is not kept.")
            .open(self.open)
            .pictures((0..self.pictures).map(|n| {
                let name = format!("A very long name of a picture taken by the sea_{n:02}");
                let picture = QuestionPicture::new(n.to_string(), name, picture(n));
                match self.asked == Some(n) {
                    true => picture.asked(),
                    false => picture,
                }
            }))
            .danger("Throw away", act("throw"))
            .on_cancel(act("cancel"));
        question = match self.named {
            false => question.action("Keep", act("keep")),
            true => {
                let tell = tell.clone();
                question.named_action(
                    self.proposed.clone(),
                    |typed, _| {
                        let label = if typed == "taken" { "Replace" } else { "Keep" };
                        let why = typed.contains('/').then(|| "A name has no slash".into());
                        (label.into(), why)
                    },
                    move |name, _, cx| {
                        if name == "locked" {
                            return Err("It cannot be written".into());
                        }
                        tell(format!("keep {name}"), cx);
                        Ok(())
                    },
                )
            }
        };
        if self.other {
            question = question.other("copy", "Keep a copy", act("copy"));
        }
        if self.lines > 0 {
            let lines = (0..self.lines).map(|n| DiffLine::added(format!("Line {n}")));
            question = question.body(DiffLines::new("changed", lines));
        }
        div()
            .size_full()
            .child(Button::quiet("behind", "Behind").track_focus(&self.focus))
            .child(question)
    }
}

struct Setup<'a> {
    told: Told,
    page: Entity<Page>,
    cx: &'a mut VisualTestContext,
}

fn setup(change: impl FnOnce(&mut Page), cx: &mut TestAppContext) -> Setup<'_> {
    init(cx);
    let told = Told::default();
    let given = told.clone();
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            open: false,
            pictures: 0,
            asked: None,
            named: false,
            proposed: SharedString::default(),
            other: false,
            lines: 0,
            focus: cx.focus_handle(),
            told: given,
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    let page = built.unwrap();
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.update(|window, cx| {
        window.activate_window();
        let focus = page.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
    });
    page.update(cx, |page, _| change(page));
    let mut setup = Setup { told, page, cx };
    setup.ask();
    setup
}

impl Setup<'_> {
    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.page.update(self.cx, |page, cx| {
            change(page);
            cx.notify();
        });
        self.settle();
    }

    fn ask(&mut self) {
        self.set(|page| page.open = true);
    }

    fn settle(&mut self) {
        self.cx.run_until_parked();
        advance(self.cx, MODAL.max(PANEL) * 2);
    }

    fn click(&mut self, id: &str) {
        let id = SharedString::from(id.to_owned());
        self.cx.update(|window, cx| window.click(id, cx));
        self.settle();
    }

    fn press(&mut self, key: &str) {
        self.cx.update(|window, cx| window.press(key, cx));
        self.settle();
    }

    fn types(&mut self, text: &str) {
        self.cx.update(|window, cx| window.input(text, cx));
        self.settle();
    }

    fn at(&mut self, id: &str) -> Bounds<Pixels> {
        let id = SharedString::from(id.to_owned());
        self.cx.update(|window, _| window.find(id).bounds())
    }

    fn label(&mut self, id: &str) -> Option<String> {
        let id = SharedString::from(id.to_owned());
        self.cx.update(|window, cx| {
            window.render_frame(cx);
            let found = window.try_find(id)?;
            found.label().map(str::to_owned)
        })
    }

    fn drawn(&mut self, id: &str) -> bool {
        let id = SharedString::from(id.to_owned());
        self.cx.update(|window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
    }

    /// What was told since the last time.
    fn told(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.told.borrow_mut())
    }

    /// Whether the focus is where it was before the question.
    fn is_back(&mut self) -> bool {
        self.cx
            .update(|window, cx| self.page.read(cx).focus.is_focused(window))
    }
}

/// The same place, the rounding to a pixel aside.
fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() <= px(1.)
}

const BUTTONS: [&str; 4] = ["leave-danger", "leave-cancel", "leave-copy", "leave-action"];

#[gpui_kit::test]
fn each_way_out_is_told_apart(cx: &mut TestAppContext) {
    let mut s = setup(|page| page.other = true, cx);
    let [danger, cancel, copy, keep] = BUTTONS.map(|id| s.at(id));
    let dialog = s.at("leave");
    assert!(danger.right() < cancel.left() && cancel.right() < copy.left());
    assert!(copy.right() < keep.left());
    // The danger is alone at its end, the main action at the other.
    assert!(near(
        danger.left() - dialog.left(),
        dialog.right() - keep.right()
    ));
    assert!(cancel.left() - danger.right() > px(8.) * 2.);
    for (id, told) in BUTTONS.into_iter().zip(["throw", "cancel", "copy", "keep"]) {
        s.click(id);
        assert_eq!(s.told(), [told]);
        assert!(!s.drawn("leave"), "{id}");
        assert!(s.is_back(), "{id}: the focus is where it was");
        assert_eq!(pending_frames(s.cx), 0);
        s.ask();
    }
    // With the danger alone beside it, the others keep their ends.
    s.set(|page| page.other = false);
    assert_eq!(s.at("leave-danger"), danger);
    assert_eq!(s.at("leave-action"), keep);
    s.press("escape");
    assert_eq!(s.told(), ["cancel"]);
    assert!(s.is_back());
    s.ask();
    s.cx.update(|window, cx| window.click_at("leave-scrim", point(px(5.), px(5.)), cx));
    s.settle();
    assert_eq!(s.told(), ["cancel"]);
    assert!(s.is_back());
}

#[gpui_kit::test]
fn what_it_is_about_can_be_any_element(cx: &mut TestAppContext) {
    let mut s = setup(|page| page.lines = 3, cx);
    let (dialog, lines, keep) = (s.at("leave"), s.at("changed"), s.at("leave-action"));
    // As wide as the dialog leaves it, over the buttons.
    assert!(near(
        lines.left() - dialog.left(),
        dialog.right() - lines.right()
    ));
    assert!(near(lines.right(), keep.right()));
    assert!(lines.top() > dialog.top() && lines.bottom() < keep.top());
    s.press("enter");
    assert_eq!(s.told(), ["keep"]);
    assert!(s.is_back());
}

#[gpui_kit::test]
fn the_danger_is_never_the_one_enter_takes(cx: &mut TestAppContext) {
    let mut s = setup(|_| {}, cx);
    // The key that opened it, still down, answers nothing.
    s.cx.update(|window, cx| window.key_down("enter", true, cx));
    s.settle();
    assert!(s.told().is_empty());
    s.press("enter");
    assert_eq!(s.told(), ["keep"]);
    // On a button, Enter is that button's.
    for told in ["throw", "cancel", "keep"] {
        s.ask();
        s.press("tab");
        if told != "throw" {
            s.press("tab");
        }
        if told == "keep" {
            s.press("tab");
        }
        s.press("enter");
        assert_eq!(s.told(), [told]);
    }
    s.set(|page| page.named = true);
    s.ask();
    s.press("enter");
    assert!(s.told().is_empty(), "nor when the main action waits");
    s.types("Dusk");
    s.press("enter");
    assert_eq!(s.told(), ["keep Dusk"]);
    assert!(s.is_back());
}

#[gpui_kit::test]
fn the_main_action_waits_for_the_name(cx: &mut TestAppContext) {
    let mut s = setup(|page| page.named = true, cx);
    assert_eq!(
        s.label("leave-waits").as_deref(),
        Some("“Keep” needs a name.")
    );
    s.click("leave-action");
    assert!(s.told().is_empty() && s.drawn("leave"));
    let action = s.at("leave-action");
    s.types("  Evening ");
    assert!(!s.drawn("leave-waits"));
    assert_eq!(s.at("leave-action"), action, "nothing moves");
    s.click("leave-action");
    assert_eq!(s.told(), ["keep Evening"]);

    s.ask();
    s.types("a/b");
    assert_eq!(
        s.label("leave-waits").as_deref(),
        Some("A name has no slash")
    );
    s.press("enter");
    s.click("leave-action");
    assert!(s.told().is_empty() && s.drawn("leave"));
    s.press("escape");
    assert_eq!(s.told(), ["cancel"]);

    // What only doing it finds out: what was typed stays.
    s.ask();
    s.types("locked");
    s.press("enter");
    assert_eq!(
        s.label("leave-waits").as_deref(),
        Some("It cannot be written")
    );
    s.types("x");
    assert!(!s.drawn("leave-waits"), "another text");
    // Leaving the field keeps it too.
    s.press("tab");
    s.click("leave-action");
    assert_eq!(s.told(), ["keep lockedx"]);

    // The one proposed is all selected, and the button says what the name will do.
    s.set(|page| page.proposed = "Morning".into());
    s.ask();
    s.press("enter");
    assert_eq!(s.told(), ["keep Morning"]);
    s.ask();
    s.types("taken");
    assert_eq!(s.label("leave-action").as_deref(), Some("Replace"));
}

#[gpui_kit::test]
fn many_pictures_stay_in_the_dialog(cx: &mut TestAppContext) {
    let mut s = setup(|page| page.other = true, cx);
    for (wide, high) in [(1000., 800.), (700., 480.), (340., 560.)] {
        s.cx.simulate_resize(size(px(wide), px(high)));
        for count in [1, 2, 5, 20] {
            s.set(|page| page.pictures = count);
            let case = format!("{count} in {wide} by {high}");
            let (dialog, area) = (s.at("leave"), s.at("leave-pictures"));
            assert!(
                dialog.top() >= px(0.) && dialog.bottom() <= px(high),
                "{case}"
            );
            assert!(
                dialog.left() >= px(0.) && dialog.right() <= px(wide),
                "{case}"
            );
            for id in BUTTONS.into_iter().chain(["leave-title"]) {
                let at = s.at(id);
                assert!(at.top() >= dialog.top(), "{case}: {id}");
                assert!(at.bottom() <= dialog.bottom(), "{case}: {id}");
                assert!(at.left() >= dialog.left(), "{case}: {id}");
                assert!(at.right() <= dialog.right(), "{case}: {id}");
            }
            let first = s.at("leave-picture-0");
            assert!(first.size.height <= area.size.height, "{case}");
            for n in 0..count {
                let at = s.at(&format!("leave-picture-{n}"));
                assert!(at.left() >= area.left(), "{case}: {n}");
                assert!(at.right() <= area.right(), "{case}: {n}");
                let same = near(at.size.width, first.size.width)
                    && near(at.size.height, first.size.height);
                assert!(same, "{case}: whatever its ratio");
                let image = s.at(&format!("leave-picture-{n}-image"));
                assert!(
                    near(image.top(), at.top()) && near(image.bottom(), at.bottom()),
                    "{case}: {n} keeps off its name"
                );
            }
            let last = s.at(&format!("leave-picture-{}", count - 1));
            let scrolls = last.bottom() > area.bottom();
            assert_eq!(seen::seen("leave-pictures-scrollbar") > Some(0.), scrolls);
            if (wide, high) == (1000., 800.) {
                assert_eq!(scrolls, count == 20, "{case}");
                if count > 1 {
                    assert_eq!(s.at("leave-picture-1").top(), first.top(), "side by side");
                }
            }
        }
    }
    // A name too long for its column keeps both its ends.
    let shown = s.label("leave-picture-0-name-shown").unwrap();
    assert!(shown.contains('…') && shown.ends_with("_00"), "{shown}");
    // The field of one out of sight is scrolled to: the name can be typed at once.
    s.cx.simulate_resize(size(px(1000.), px(800.)));
    s.press("escape");
    s.set(|page| (page.named, page.asked) = (true, Some(16)));
    s.ask();
    let (field, area) = (s.at("leave-field"), s.at("leave-pictures"));
    assert!(field.top() >= area.top() && field.bottom() <= area.bottom());
    assert!(near(field.left(), s.at("leave-picture-16").left()));
}

#[gpui_kit::test]
fn the_buttons_with_no_room_go_onto_other_lines(cx: &mut TestAppContext) {
    let mut s = setup(|page| page.other = true, cx);
    s.cx.simulate_resize(size(px(400.), px(560.)));
    s.settle();
    let [danger, cancel, copy, keep] = BUTTONS.map(|id| s.at(id));
    assert!(danger.bottom() < cancel.top(), "the danger is alone");
    assert_eq!(cancel.top(), copy.top());
    assert_eq!(copy.top(), keep.top());
}

#[gpui_kit::test]
fn why_it_waits_fades_out_and_jumps_with_reduced_motion(cx: &mut TestAppContext) {
    let mut s = setup(|page| page.named = true, cx);
    assert_eq!(seen::seen("leave-waits"), Some(1.));
    s.cx.update(|window, cx| window.input("D", cx));
    s.cx.run_until_parked();
    advance(s.cx, HOVER / 3);
    let now = seen::seen("leave-waits").unwrap();
    assert!(0. < now && now < 1., "{now}");
    s.settle();
    assert_eq!(seen::seen("leave-waits"), Some(0.));
    s.cx.update(|_, cx| cx.set_reduce_motion(true));
    s.cx.update(|window, cx| window.press("backspace", cx));
    s.cx.run_until_parked();
    s.cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(seen::seen("leave-waits"), Some(1.));
}
