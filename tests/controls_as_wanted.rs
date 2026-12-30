//! What an application says of its controls and its dialogs beside its look (#246): the roles of the
//! palette they take, the size of their icons, the height of a switch, a dialog's frame. What is not
//! given is drawn as before.

mod common;
#[path = "../examples/own_look/mod.rs"]
mod own_look;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{HOVER, MODAL, PANEL, PRESS};
use gpui_design_system::seen::{colour, seen};
use gpui_design_system::segmented::highlight;
use gpui_design_system::theme::Shade;
use gpui_design_system::{
    Button, Icon, Identity, ListCard, ListRow, Menu, Modal, Paints, Palette, Segmented, Select,
    SelectOption, Switch, Theme, Tokens, Typeset, palette, tokens,
};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, Hsla, IntoElement, ParentElement, Pixels, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

struct Page {
    menu: Entity<Menu>,
    /// Which of the segments, and whether the switch is on.
    level: usize,
    on: bool,
    /// The dialog closed by a cross: whether it is open, with an action, and how often it closed.
    open: bool,
    acts: bool,
    closed: Rc<Cell<usize>>,
    /// The dialog that has a Cancel.
    asks: bool,
    pressed: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = [("one", "One"), ("two", "Two")];
        let select = options.map(|(key, title)| SelectOption::new(key, title));
        let pressed = self.pressed.clone();
        let closed = self.closed.clone();
        let this = cx.entity().downgrade();
        let action = Button::primary("form-save", "Save")
            .on_click(move |_, _, _| pressed.borrow_mut().push("save"));
        let form = Modal::new("form", "A letter")
            .crossed()
            .open(self.open)
            .child(div().child("Its words"))
            .on_close(move |_, cx| {
                closed.set(closed.get() + 1);
                this.update(cx, |page, cx| {
                    page.open = false;
                    cx.notify();
                })
                .ok();
            });
        let form = match self.acts {
            true => form.action(action),
            false => form,
        };
        div()
            .size_full()
            // Off the corner, where the pointer is until it moves.
            .p(px(20.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .child(Button::secondary("second", "Open").leading(Icon::File))
            .child(Button::secondary("dashed", "Add").dashed())
            .child(Button::quiet("quiet", "Later"))
            .child(Button::icon("copy", Icon::Copy, "Copy"))
            .child(Segmented::new("level", "Level", options, self.level))
            .child(Switch::new("switch", self.on, "Sound"))
            .child(div().w(px(200.)).child(Select::new("select", select, 0)))
            .child(div().w(px(400.)).child(
                ListCard::new("card").row(ListRow::new("row", "A letter").on_click(|_, _, _| {})),
            ))
            .child(self.menu.clone())
            .child(form)
            .child(
                Modal::new("asks", "Another")
                    .open(self.asks)
                    .action(Button::primary("asks-save", "Save")),
            )
    }
}

fn init_own(cx: &mut TestAppContext) {
    init_with(own_look::tokens(), cx);
}

fn init_with(tokens: Tokens, cx: &mut TestAppContext) {
    let identity = Identity::new("Kit").themes([Theme::new("own", "Own", own_look::palette)]);
    let look = own_look::look();
    cx.update(|cx| {
        gpui_design_system::init_with_tokens(identity, look, Typeset::default(), tokens, cx)
    });
    cx.run_until_parked();
}

fn page(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    let mut built = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| Page {
            menu: cx.new(|cx| {
                Menu::new("more", "More", cx)
                    .entry("edit", "Edit", Some(Icon::Edit), |_, _| {})
                    .danger("remove", "Remove…", |_, _| {})
            }),
            level: 0,
            on: false,
            open: false,
            acts: true,
            closed: Rc::default(),
            asks: false,
            pressed: Rc::default(),
        });
        built = Some(page.clone());
        Root::new(page, window, cx)
    });
    cx.simulate_resize(size(px(900.), px(900.)));
    cx.update(|window, cx| window.render_frame(cx));
    (built.unwrap(), cx)
}

fn change(page: &Entity<Page>, cx: &mut VisualTestContext, f: impl FnOnce(&mut Page)) {
    page.update(cx, |page, cx| {
        f(page);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn there(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).is_some())
}

/// How wide the only `glyph` drawn in `id` is.
fn glyph(id: &'static str, glyph: Icon, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| {
        let found = window.within(id).find(glyph.glyph_id()).bounds();
        found.size.width
    })
}

fn hover(id: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.hover(id, cx));
}

fn away(cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(point(px(890.), px(890.)), None, Default::default());
}

fn press(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.press(key, cx));
    cx.run_until_parked();
}

fn focused(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).and_then(|found| found.focused()) == Some(true))
}

/// Whether two colours are drawn the same: a mix goes through RGB and back.
fn same(a: Hsla, b: Hsla) -> bool {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let near = |x: f32, y: f32| (x - y).abs() < 0.004;
    // One that is clear has no colour.
    near(a.a, b.a) && (a.a < 0.004 || (near(a.r, b.r) && near(a.g, b.g) && near(a.b, b.b)))
}

#[track_caller]
fn drawn(id: &'static str, expected: Hsla) {
    let found = colour(id).unwrap_or_else(|| panic!("{id} was not drawn"));
    assert!(same(found, expected), "{id}: {found:?}, not {expected:?}");
}

fn colours(cx: &mut VisualTestContext) -> Palette {
    cx.update(|_, cx| palette(cx))
}

// ── 1. Every picture of the gallery with the default look is the same before and after (compared
//       byte for byte in the pull request) ─────────────────────────────────────────────────────────

#[gpui_kit::test]
fn the_default_look_is_the_same_before_and_after(cx: &mut TestAppContext) {
    init(cx);
    let (page, cx) = page(cx);
    let p = colours(cx);
    let clear = p.hover.opacity(0.);
    for id in ["second-fill", "dashed-fill", "quiet-fill", "copy-fill"] {
        drawn(id, clear);
    }
    drawn("level-mark", p.acc);
    drawn("select-fill", p.field);
    drawn("card-line", p.line);
    for id in ["second", "quiet", "copy", "row"] {
        hover(id, cx);
        advance(cx, HOVER * 2);
    }
    drawn("row-fill", p.hover);
    hover("quiet", cx);
    advance(cx, HOVER * 2);
    drawn("quiet-fill", p.hover);
    hover("select", cx);
    advance(cx, HOVER * 2);
    drawn("select-fill", p.field);
    assert_eq!(glyph("second", Icon::File, cx), px(14.));
    assert_eq!(glyph("copy", Icon::Copy, cx), px(15.));
    assert_eq!(bounds("switch-track", cx).size, size(px(30.), px(18.)));
    assert_eq!(bounds("switch-knob", cx).size, size(px(12.), px(12.)));

    cx.update(|window, cx| window.click("select", cx));
    advance(cx, PANEL * 2);
    assert_eq!(bounds("select-two", cx).size.height, px(30.));
    press("escape", cx);
    advance(cx, PANEL * 2);
    cx.update(|window, cx| window.click("more", cx));
    away(cx);
    advance(cx, PANEL * 2);
    drawn("edit-ink", p.mute);
    drawn("edit-leading", p.faint);
    drawn("remove-ink", p.fail);
    drawn("remove-leading", p.faint);
    press("escape", cx);
    advance(cx, PANEL * 2);

    change(&page, cx, |page| page.asks = true);
    advance(cx, MODAL * 2);
    drawn("asks-fill", p.card);
    let dialog = bounds("asks", cx);
    assert_eq!(dialog.size.width, px(520.));
    // The border, then 24 px.
    assert_eq!(bounds("asks-title", cx).left() - dialog.left(), px(25.));
    assert_eq!(bounds("asks-title", cx).size.height, px(22.));
    assert!(there("asks-cancel", cx) && !there("asks-close", cx));
}

// ── 2. Hover, press, focus and every change of state are animated ──────────────────────────────

/// Part of the way from `from` to `to`, on neither end.
#[track_caller]
fn between(id: &'static str, from: Hsla, to: Hsla) {
    let at = colour(id).unwrap();
    assert!(!same(at, from) && !same(at, to), "{id} is on its way");
}

#[gpui_kit::test]
fn hover_press_focus_and_every_change_of_state_are_animated(cx: &mut TestAppContext) {
    init_own(cx);
    let (page, cx) = page(cx);
    let p = colours(cx);
    for (id, fill, rest, over) in [
        ("second", "second-fill", p.card2, None),
        ("quiet", "quiet-fill", p.sel.opacity(0.), Some(p.sel)),
        ("select", "select-fill", p.field, Some(p.card2)),
        ("row", "row-fill", p.sel.opacity(0.), Some(p.sel)),
    ] {
        drawn(fill, rest);
        hover(id, cx);
        advance(cx, HOVER / 3);
        between(fill, rest, over.unwrap_or(p.text));
        advance(cx, HOVER * 3);
        match over {
            Some(over) => drawn(fill, over),
            None => assert!(
                !same(colour(fill).unwrap(), rest),
                "{id} answers the pointer"
            ),
        }
        away(cx);
        advance(cx, HOVER * 3);
        drawn(fill, rest);
    }
    let surface = |cx: &mut VisualTestContext| bounds("second-surface", cx).size.height;
    let rest = surface(cx);
    let at = bounds("second", cx).center();
    cx.simulate_mouse_down(at, gpui_kit::MouseButton::Left, Default::default());
    assert_eq!(surface(cx), rest, "not at once");
    advance(cx, PRESS * 2);
    assert!(surface(cx) < rest, "it shrinks");
    cx.simulate_mouse_up(at, gpui_kit::MouseButton::Left, Default::default());
    away(cx);
    advance(cx, HOVER * 3);

    let knob = |cx: &mut VisualTestContext| bounds("switch-knob", cx).left();
    let mark = |cx: &mut VisualTestContext| bounds("level-mark", cx).left();
    let (off, first) = (knob(cx), mark(cx));
    change(&page, cx, |page| (page.on, page.level) = (true, 1));
    advance(cx, PANEL / 8);
    let (knob_going, mark_going) = (knob(cx), mark(cx));
    advance(cx, PANEL * 3);
    assert!(off < knob_going && knob_going < knob(cx));
    assert!(first < mark_going && mark_going < mark(cx));

    // The cross of a dialog, as any button.
    change(&page, cx, |page| page.open = true);
    advance(cx, MODAL * 2);
    press("tab", cx);
    advance(cx, HOVER / 3);
    let ring = seen("form-close-focus-ring").unwrap();
    assert!(0. < ring && ring < 1., "its ring fades in: {ring}");
    hover("form-close", cx);
    advance(cx, HOVER / 3);
    between("form-close-fill", p.sel.opacity(0.), p.sel);
    advance(cx, HOVER * 3);
    drawn("form-close-fill", p.sel);
    assert_eq!(pending_frames(cx), 0, "nothing is drawn at rest");
}

#[gpui_kit::test]
fn with_reduced_motion_every_change_of_state_jumps(cx: &mut TestAppContext) {
    init_own(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (page, cx) = page(cx);
    let p = colours(cx);
    hover("select", cx);
    advance(cx, HOVER / 10);
    drawn("select-fill", p.card2);
    change(&page, cx, |page| page.on = true);
    let on = bounds("switch-knob", cx).left();
    advance(cx, PANEL * 2);
    assert_eq!(bounds("switch-knob", cx).left(), on);
    assert_eq!(pending_frames(cx), 0);
}

// ── 3. All of it by keyboard; the names read by a screen reader do not change ──────────────────

#[gpui_kit::test]
fn a_dialog_closed_by_a_cross_is_used_by_keyboard(cx: &mut TestAppContext) {
    init(cx);
    let (page, cx) = page(cx);
    change(&page, cx, |page| page.open = true);
    advance(cx, MODAL * 2);
    assert!(focused("form", cx), "the dialog has the focus");
    for id in ["form-close", "form-save", "form-close"] {
        press("tab", cx);
        assert!(focused(id, cx), "Tab goes to {id}");
    }
    press("shift-tab", cx);
    press("enter", cx);
    let read = |page: &Entity<Page>, cx: &mut VisualTestContext| {
        page.read_with(cx, |page, _| {
            (page.pressed.borrow().clone(), page.closed.get())
        })
    };
    assert_eq!(read(&page, cx), (vec!["save"], 0));
    press("tab", cx);
    press("enter", cx);
    advance(cx, MODAL * 2);
    assert_eq!(read(&page, cx).1, 1, "Enter on the cross closes it");
    assert!(!there("form", cx));
    change(&page, cx, |page| page.open = true);
    advance(cx, MODAL * 2);
    press("escape", cx);
    advance(cx, MODAL * 2);
    assert_eq!(read(&page, cx).1, 2, "and so does Escape");
    change(&page, cx, |page| page.open = true);
    advance(cx, MODAL * 2);
    cx.simulate_click(point(px(5.), px(5.)), Default::default());
    advance(cx, MODAL * 2);
    assert_eq!(read(&page, cx).1, 3, "and a click outside");
}

/// The names of what is on the page, its menu and its dialog open in turn.
fn names(cx: &mut TestAppContext) -> Vec<Option<String>> {
    let (page, cx) = page(cx);
    let mut found = Vec::new();
    let mut read = |ids: &[&'static str], cx: &mut VisualTestContext| {
        for id in ids {
            let label = cx.update(|window, _| window.find(*id).label().map(|l| l.to_string()));
            found.push(label);
        }
    };
    read(
        &[
            "second",
            "quiet",
            "copy",
            "level",
            "level-one",
            "switch",
            "select",
            "row",
            "more",
        ],
        cx,
    );
    cx.update(|window, cx| window.click("more", cx));
    advance(cx, PANEL * 2);
    read(&["edit", "remove"], cx);
    press("escape", cx);
    advance(cx, PANEL * 2);
    change(&page, cx, |page| page.asks = true);
    advance(cx, MODAL * 2);
    read(&["asks", "asks-title", "asks-cancel", "asks-save"], cx);
    found
}

const NAMES: [&str; 15] = [
    "Open",
    "Later",
    "Copy",
    "Level",
    "One",
    "Sound",
    "One",
    "A letter",
    "More",
    "Edit",
    "Remove…",
    "Another",
    "Another",
    "Cancel",
    "Save",
];

#[gpui_kit::test]
fn the_names_read_by_a_screen_reader_are_what_they_were(cx: &mut TestAppContext) {
    init(cx);
    assert_eq!(names(cx), NAMES.map(|name| Some(name.to_owned())));
}

#[gpui_kit::test]
fn the_names_read_by_a_screen_reader_do_not_change_with_an_invented_look(cx: &mut TestAppContext) {
    init_own(cx);
    assert_eq!(names(cx), NAMES.map(|name| Some(name.to_owned())));
}

// ── 4. With an invented look, each new value reaches its control ───────────────────────────────

#[gpui_kit::test]
fn each_role_given_reaches_its_control(cx: &mut TestAppContext) {
    init_own(cx);
    let (page, cx) = page(cx);
    let p = colours(cx);
    drawn("second-fill", p.card2);
    drawn("dashed-fill", p.sel.opacity(0.));
    drawn("level-mark", p.sel);
    drawn("card-line", p.line2);
    for (id, fill, over) in [
        ("quiet", "quiet-fill", p.sel),
        ("copy", "copy-fill", p.sel),
        ("row", "row-fill", p.sel),
        ("select", "select-fill", p.card2),
    ] {
        hover(id, cx);
        advance(cx, HOVER * 3);
        drawn(fill, over);
    }
    cx.update(|window, cx| window.click("more", cx));
    away(cx);
    advance(cx, PANEL * 2);
    drawn("edit-ink", p.text);
    drawn("edit-leading", p.mute);
    drawn("remove-ink", p.fail);
    drawn("remove-leading", p.fail);
    hover("edit", cx);
    advance(cx, HOVER * 3);
    drawn("edit-fill", p.sel);
    press("escape", cx);
    advance(cx, PANEL * 2);
    change(&page, cx, |page| page.asks = true);
    advance(cx, MODAL * 2);
    drawn("asks-fill", p.bg);
}

#[gpui_kit::test]
fn the_highlight_given_to_a_segmented_control_keeps_the_alarm(cx: &mut TestAppContext) {
    init_own(cx);
    let p = own_look::palette(Shade::Dark);
    let (fill, ink) = highlight(&p, Some(1), 0.);
    assert!(same(fill, p.sel) && same(ink, p.text));
    let (fill, ink) = highlight(&p, Some(1), 1.);
    assert!(same(fill, p.fail) && same(ink, p.on_fail));
}

#[gpui_kit::test]
fn a_role_given_follows_the_theme(cx: &mut TestAppContext) {
    init_own(cx);
    let (_, cx) = page(cx);
    let day = own_look::palette(Shade::Light);
    cx.update(|_, cx| gpui_design_system::theme::set_palette(day, cx));
    advance(cx, gpui_design_system::motion::COVER * 2);
    drawn("second-fill", day.card2);
    drawn("level-mark", day.sel);
}

#[gpui_kit::test]
fn the_size_of_an_icon_and_the_heights_reach_their_controls(cx: &mut TestAppContext) {
    init_own(cx);
    let (_, cx) = page(cx);
    assert_eq!(glyph("second", Icon::File, cx), px(20.));
    assert_eq!(glyph("copy", Icon::Copy, cx), px(20.));
    let (track, knob) = (bounds("switch-track", cx), bounds("switch-knob", cx));
    assert_eq!(track.size, size(px(40.), px(24.)));
    assert_eq!(knob.size, size(px(18.), px(18.)));
    assert_eq!(knob.center().y, track.center().y);
    assert_eq!(knob.left() - track.left(), px(3.));
    let label = bounds("switch-label", cx);
    let off = (track.center().y - label.center().y).abs();
    assert!(off <= px(1.), "beside its words: {off:?}");
    cx.update(|window, cx| window.click("select", cx));
    advance(cx, PANEL * 2);
    let row = tokens().height().row.unwrap();
    assert_eq!(bounds("select-two", cx).size.height, row);
}

#[gpui_kit::test]
fn the_frame_given_to_a_dialog_reaches_it(cx: &mut TestAppContext) {
    init_own(cx);
    let (page, cx) = page(cx);
    change(&page, cx, |page| page.asks = true);
    advance(cx, MODAL * 2);
    let (dialog, title) = (bounds("asks", cx), bounds("asks-title", cx));
    assert_eq!(dialog.size.width, px(600.));
    assert_eq!(title.left() - dialog.left(), px(37.));
    assert_eq!(title.size.height, px(34.), "the line of its step");
    let save = bounds("asks-save", cx);
    assert_eq!(dialog.right() - save.right(), px(37.));
}

#[gpui_kit::test]
fn a_dialog_closed_by_a_cross_has_no_cancel_and_no_footer_without_an_action(
    cx: &mut TestAppContext,
) {
    init(cx);
    let (page, cx) = page(cx);
    change(&page, cx, |page| page.open = true);
    advance(cx, MODAL * 2);
    assert!(there("form-close", cx) && there("form-save", cx));
    assert!(!there("form-cancel", cx));
    let (title, cross) = (bounds("form-title", cx), bounds("form-close", cx));
    assert_eq!(title.center().y, cross.center().y, "on the title's line");
    let tall = bounds("form", cx).size.height;
    change(&page, cx, |page| page.acts = false);
    assert!(bounds("form", cx).size.height < tall - px(30.));
}

#[test]
fn what_waits_for_someone_has_an_icon_of_its_own() {
    assert!(Icon::ALL.contains(&Icon::Someone));
    assert_eq!(Icon::Someone.path(), "icons/ellipsis.svg");
}

#[test]
fn nothing_is_given_until_an_application_says_it() {
    assert_eq!(Tokens::new().paints(Paints::default()), Tokens::default());
}
