//! `Question`: a question with more than two ways out. [`Confirm`](crate::Confirm) has one action,
//! which is a danger; here there is a main action, which is the right thing to do most of the time,
//! one or two others beside it, one of which may be a danger, and Cancel. What it is about can be
//! shown, pictures side by side in as many as fit, and a name asked, which the main action waits
//! for.
//!
//! The ways out are told apart by their place and their look: the danger is alone at the left, its
//! words and its edge in the failure colour and never filled; then, at the right, Cancel, the
//! others, and the main action, the only one that is filled. Escape and the scrim are Cancel, and
//! the focus goes back where it was. Enter takes the main action, in the field of the name and on
//! the dialog as it opens: never the danger, which is pressed, or reached with Tab.
//!
//! What is not a picture (the lines that changed) is given whole to [`Question::body`].
//!
//! The name is asked as [`AskedName`](crate::AskedName) asks it: the button says what the name will
//! do, and what cannot be done is said, the field keeping what was typed. While the main action
//! waits, a line above the buttons says why, in sight whatever the pictures have scrolled to. The
//! line keeps its room: nothing moves as the name is typed.
//!
//! Past what the window or [`PICTURES_MAX`] leaves them, the pictures scroll, and the question and
//! the buttons stay in sight.
//!
//! ```ignore
//! Question::new("leave", "Close the album?")
//!     .open(self.leaving)
//!     .pictures([
//!         QuestionPicture::new("new", "Not named yet", picture).asked(),
//!         QuestionPicture::new("sea", "The sea at dusk", other),
//!     ])
//!     .named_action("", says, on_name)
//!     .danger("Throw away", throw)
//!     .on_cancel(stay)
//! ```
//!
//! Its parts, for a test: those of a [`Modal`], the main action `<id>-action`, the danger
//! `<id>-danger`, another way out `<id>-<key>`, the pictures `<id>-pictures` (a [`ScrollArea`]), the
//! place of each `<id>-picture-<key>`, what is drawn in it `<id>-picture-<key>-image` and its name
//! `<id>-picture-<key>-name`, the field `<id>-field`, and why the main action waits `<id>-waits`,
//! how far it is shown being in [`seen`](crate::seen).

use std::rc::Rc;

use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, Context, ElementId, Entity, Focusable as _, ImageSource, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    Styled, StyledImage as _, Subscription, TestSupportExt, Window, div, img, point, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::cut::CutText;
use crate::field::Field;
use crate::follow::FollowFocus;
use crate::held;
use crate::ids::part;
use crate::in_place;
use crate::interact::{fade, tint};
use crate::look::{Shaped as _, Surface, look};
use crate::modal::Modal;
use crate::motion::HOVER;
use crate::reveal::{changing, growing};
use crate::scroll_area::ScrollArea;
use crate::seen;
use crate::space;
use crate::theme::palette;
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _, drawn_line};

/// The tallest the pictures get before they scroll: two rows of them and the top of the next.
pub const PICTURES_MAX: Pixels = px(424.);
/// The least they are left in a small window, whose dialog then scrolls too.
const PICTURES_MIN: Pixels = px(150.);
/// What the dialog holds beside its pictures, and its margin from the window's edges.
const AROUND: Pixels = px(290.);
/// The least a picture is wide with another beside it, and the tallest it gets.
const PICTURE_LEAST: Pixels = px(150.);
const PICTURE_TALLEST: Pixels = px(240.);
/// The room of the bar beside the pictures that scroll.
const BAR_ROOM: Pixels = px(12.);

type Act = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type Says = Rc<dyn Fn(&str, &App) -> (SharedString, Option<SharedString>) + 'static>;
type OnName = Rc<dyn Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static>;

/// One picture of what a [`Question`] is about.
#[derive(Clone)]
pub struct QuestionPicture {
    key: SharedString,
    name: SharedString,
    source: ImageSource,
    asked: bool,
}

impl QuestionPicture {
    /// The picture `<question id>-picture-<key>`, of any ratio, shown whole over its `name`, which
    /// is cut in its middle when it has no room.
    pub fn new(
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        source: impl Into<ImageSource>,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            source: source.into(),
            asked: false,
        }
    }

    /// The name the question asks is this one's: the field is under it, in the place of its name,
    /// which is then only said to a screen reader (`Not named yet`).
    pub fn asked(mut self) -> Self {
        self.asked = true;
        self
    }
}

#[derive(Clone)]
enum Main {
    Plain {
        label: SharedString,
        act: Act,
    },
    Named {
        proposed: SharedString,
        says: Says,
        on_name: OnName,
    },
}

struct Way {
    key: SharedString,
    label: SharedString,
    danger: bool,
    act: Act,
}

/// A question with a main action, one or two others and Cancel. Build it on every frame.
#[derive(IntoElement)]
pub struct Question {
    id: ElementId,
    question: SharedString,
    sentence: Option<SharedString>,
    pictures: Vec<QuestionPicture>,
    body: Option<AnyElement>,
    main: Option<Main>,
    ways: Vec<Way>,
    open: bool,
    on_cancel: Option<Act>,
}

impl Question {
    /// The dialog `id`, asking `question`, which names what it is about.
    pub fn new(id: impl Into<ElementId>, question: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            question: question.into(),
            sentence: None,
            pictures: Vec::new(),
            body: None,
            main: None,
            ways: Vec::new(),
            open: true,
            on_cancel: None,
        }
    }

    /// One sentence under the question.
    pub fn sentence(mut self, sentence: impl Into<SharedString>) -> Self {
        self.sentence = Some(sentence.into());
        self
    }

    /// What it is about.
    pub fn pictures(mut self, pictures: impl IntoIterator<Item = QuestionPicture>) -> Self {
        self.pictures = pictures.into_iter().collect();
        self
    }

    /// What it is about when that is not a picture (the lines that changed, a list), at the width of
    /// the dialog, under the sentence and the pictures. Give it on every frame, also while the
    /// question fades away. The dialog scrolls when the window has no room for it.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// The main action, which Enter takes.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.main = Some(Main::Plain {
            label: label.into(),
            act: Rc::new(act),
        });
        self
    }

    /// The main action, which needs a name: a field asks it, under the picture that is
    /// [`asked`](QuestionPicture::asked), else under them all, and has the focus as the question
    /// opens, `proposed` in it and all selected.
    ///
    /// `says` is told what is typed, trimmed, and answers what the button says for it (`Keep`,
    /// `Replace`) and why it cannot be done, if it cannot. `on_name` does it: `Err` is a sentence
    /// saying why it could not, for a question that stays open.
    pub fn named_action(
        mut self,
        proposed: impl Into<SharedString>,
        says: impl Fn(&str, &App) -> (SharedString, Option<SharedString>) + 'static,
        on_name: impl Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        self.main = Some(Main::Named {
            proposed: proposed.into(),
            says: Rc::new(says),
            on_name: Rc::new(on_name),
        });
        self
    }

    /// Another way out, the button `<id>-<key>` beside the main one. With the danger there are two
    /// at most; a third is a defect: it panics.
    pub fn other(
        self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.way(key.into(), label.into(), false, Rc::new(act))
    }

    /// The way out that loses something, away from the others. There is one at most.
    pub fn danger(
        self,
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.way("danger".into(), label.into(), true, Rc::new(act))
    }

    fn way(mut self, key: SharedString, label: SharedString, danger: bool, act: Act) -> Self {
        assert!(
            self.ways.len() < 2,
            "a question has at most two ways out beside its main action and Cancel"
        );
        assert!(
            !danger || self.ways.iter().all(|way| !way.danger),
            "a question has at most one danger"
        );
        self.ways.push(Way {
            key,
            label,
            danger,
            act,
        });
        self
    }

    /// Whether it is open, `true` unless said. Draw it on every frame: it fades away when it
    /// closes, and gives the focus back.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Escape, Cancel and the scrim call it.
    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

/// The name asked, from the opening of the question until it has faded out.
struct Name {
    input: Entity<InputState>,
    /// Why `on_name` could not do it.
    refused: Option<SharedString>,
    _events: Subscription,
}

struct State {
    open: bool,
    main: Option<Main>,
    name: Option<Name>,
    /// The last thing said of why the main action waits, and whether it is a refusal: it is still
    /// drawn while it fades out.
    said: (SharedString, bool),
    scroll: ScrollHandle,
}

fn typed(input: &Entity<InputState>, cx: &App) -> SharedString {
    input.read(cx).value().trim().to_owned().into()
}

/// Takes the main action, if it waits for nothing.
fn take(state: &Entity<State>, window: &mut Window, cx: &mut App) {
    let s = state.read(cx);
    if !s.open {
        return;
    }
    match s.main.clone() {
        Some(Main::Plain { act, .. }) => act(window, cx),
        Some(Main::Named { says, on_name, .. }) => {
            let Some(name) = s.name.as_ref().map(|name| typed(&name.input, cx)) else {
                return;
            };
            if name.is_empty() || says(&name, cx).1.is_some() {
                return;
            }
            if let Err(why) = on_name(name, window, cx) {
                state.update(cx, |s, cx| {
                    if let Some(name) = &mut s.name {
                        name.refused = Some(why);
                        cx.notify();
                    }
                });
            }
        }
        None => {}
    }
}

fn ask(proposed: &SharedString, window: &mut Window, cx: &mut Context<State>) -> Name {
    let input = in_place::input(proposed, 0..proposed.len(), window, cx);
    input.update(cx, |input, cx| input.set_placeholder("Name", window, cx));
    let events = cx.subscribe_in(
        &input,
        window,
        |state, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                let state = cx.entity();
                window.defer(cx, move |window, cx| take(&state, window, cx));
            }
            // Another text: what the button says follows, the last failure goes.
            InputEvent::Change => {
                if let Some(name) = &mut state.name {
                    name.refused = None;
                }
                cx.notify();
            }
            _ => {}
        },
    );
    // Once the dialog, built after this, has kept what had the focus, to give it back.
    let focus = input.focus_handle(cx);
    window.defer(cx, move |window, cx| {
        window.defer(cx, move |window, cx| window.focus(&focus, cx));
    });
    Name {
        input,
        refused: None,
        _events: events,
    }
}

/// The pictures in rows of as many as fit in `width`, `field` in the place of the name asked.
fn pictures(
    id: &ElementId,
    pictures: Vec<QuestionPicture>,
    mut field: Option<AnyElement>,
    width: Pixels,
    scroll: &ScrollHandle,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    let (gap, under) = (space::MD, space::SM);
    let name_height = look().sizes.button;
    let fit = ((width + gap) / (PICTURE_LEAST + gap)).floor().max(1.) as usize;
    let columns = fit.min(pictures.len());
    let rows = pictures.len().div_ceil(columns);
    let room = window.viewport_size().height - AROUND;
    let room = room.clamp(PICTURES_MIN, PICTURES_MAX);
    // A row is never taller than what shows it.
    let column = |width: Pixels| (width - gap * (columns - 1) as f32) / columns as f32;
    let height = |column: Pixels| {
        let tallest = PICTURE_TALLEST.min(room - under - name_height);
        (column * 0.75).min(tallest)
    };
    let row = height(column(width)) + under + name_height;
    let scrolls = row * rows as f32 + gap * (rows - 1) as f32 > room;
    let bar = if scrolls { BAR_ROOM } else { px(0.) };
    let column = column(width - bar);
    let height = height(column);

    let mut tiles = pictures
        .into_iter()
        .map(|picture| {
            let id = part(id, &format!("picture-{}", picture.key));
            let mut place = div()
                .id(id.clone())
                .named(Role::Image, picture.name.clone())
                .w_full()
                .h(height)
                .surface(Surface::new(Round::Control.or(px(7.))).fill(p.card2));
            // With no ratio of its own, it takes the picture's, whatever height it is given.
            let mut image = img(picture.source)
                .size_full()
                .aspect_ratio(column / height)
                .object_fit(ObjectFit::Contain);
            // A clip is square: the picture has the corners of its place.
            image.style().corner_radii = place.style().corner_radii.clone();
            let field = picture.asked.then(|| field.take()).flatten();
            let name = field.unwrap_or_else(|| {
                div()
                    .h(name_height)
                    .flex()
                    .flex_col()
                    .justify_center()
                    .text_lines(FontRole::Ui, 13., 18.)
                    .medium()
                    // The picture says it.
                    .child(CutText::new(part(&id, "name"), picture.name).said())
                    .into_any_element()
            });
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(under)
                .child(
                    place
                        .child(image.id(part(&id, "image")).test_support())
                        .test_support(),
                )
                .child(name)
        })
        .collect::<Vec<_>>()
        .into_iter();
    let grid = div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(gap)
        .pr(bar)
        .children((0..rows).map(|_| {
            // The last row keeps the width of the columns.
            let row: Vec<_> = tiles.by_ref().take(columns).collect();
            let missing = columns - row.len();
            div()
                .flex()
                .gap(gap)
                .children(row)
                .children((0..missing).map(|_| div().flex_1()))
        }));
    let area = ScrollArea::new(part(id, "pictures"), scroll, room)
        .fading(p.card)
        .child(grid);
    // To the field, when its picture is out of sight.
    FollowFocus::new(part(id, "pictures"), scroll, area).into_any_element()
}

/// Why the main action waits, right above it: it fades in and out in a room it always has.
fn waiting(
    id: &ElementId,
    waits: Option<(SharedString, bool)>,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let p = palette(cx);
    let id = part(id, "waits");
    let shown = fade(id.clone(), waits.is_some(), HOVER, window, cx);
    seen::note(&id, shown);
    let (why, refused) = state.update(cx, |s, _| {
        if let Some(waits) = waits {
            s.said = waits;
        }
        s.said.clone()
    });
    let (role, ink) = match refused {
        true => (Role::Alert, p.fail),
        false => (Role::Status, p.mute),
    };
    let ink = tint(id.clone(), ink, HOVER, window, cx);
    let line = (shown > 0.).then(|| {
        div()
            .id(id.clone())
            .named(role, why.clone())
            .text_color(ink)
            .opacity(shown)
            .child(changing(part(&id, "words"), why, |why| {
                div().child(why).into_any_element()
            }))
            .test_support()
    });
    let room = div()
        .min_h(px(drawn_line(FontRole::Ui, 12.5, 18.)))
        .text_lines(FontRole::Ui, 12.5, 18.)
        .text_right()
        .children(line);
    growing(part(&id, "room"), room)
}

impl RenderOnce for Question {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (id, open) = (self.id, self.open);
        let state = window.use_keyed_state(part(&id, "state"), cx, |_, _| State {
            open: false,
            main: None,
            name: None,
            said: (SharedString::default(), false),
            scroll: ScrollHandle::new(),
        });
        let main = self.main;
        let (name, scroll) = state.update(cx, |s, cx| {
            if open && !s.open {
                s.name = None;
                s.scroll.set_offset(point(px(0.), px(0.)));
            }
            match &main {
                Some(Main::Named { proposed, .. }) if open && s.name.is_none() => {
                    s.name = Some(ask(proposed, window, cx));
                }
                Some(Main::Plain { .. }) | None => s.name = None,
                _ => {}
            }
            (s.open, s.main) = (open, main.clone());
            let name = s.name.as_ref();
            let name = name.map(|name| (name.input.clone(), name.refused.clone()));
            (name, s.scroll.clone())
        });
        // Once it closes, nothing of it is taken a second time.
        let when_open = |act: Act| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                if state.read(cx).open {
                    act(window, cx);
                }
            }
        };

        // What the main action says, why it waits and whether that is a refusal.
        let (label, waits, cannot) = match (&main, &name) {
            (Some(Main::Plain { label, .. }), _) => (Some(label.clone()), None, false),
            (Some(Main::Named { says, .. }), Some((input, refused))) => {
                let typed = typed(input, cx);
                let (label, why) = says(&typed, cx);
                let empty = typed.is_empty();
                let cannot = empty || why.is_some();
                let waits = match empty {
                    true => Some((format!("“{label}” needs a name.").into(), false)),
                    false => why.or(refused.clone()).map(|why| (why, true)),
                };
                (Some(label), waits, cannot)
            }
            _ => (None, None, false),
        };
        // The field, and the line that says why the main action waits.
        let (field, line) = match name {
            None => (None, None),
            Some((input, _)) => {
                let refused = waits.as_ref().is_some_and(|(_, refused)| *refused);
                let red = fade(part(&id, "failed"), refused, HOVER, window, cx);
                let line = waiting(&id, waits, &state, window, cx);
                let field = in_place::name_field(part(&id, "field"), &input, red, window, cx)
                    .w_full()
                    .test_support()
                    .into_any_element();
                (Some(field), Some(line))
            }
        };

        let (cancel, enter) = (self.on_cancel, state.clone());
        let mut modal = Modal::new(id.clone(), self.question)
            .open(open)
            .alert()
            .on_close(move |window, cx| {
                if let Some(cancel) = &cancel {
                    cancel(window, cx);
                }
            })
            .on_key(move |event, window, cx| {
                let key = &event.keystroke;
                // A repeat is of the press that opened the question.
                if key.key != "enter" || key.modifiers.modified() || event.is_held {
                    return;
                }
                // On a button, it is that button's.
                if held::top(window, cx).is_some_and(|dialog| dialog.is_focused(window)) {
                    cx.stop_propagation();
                    take(&enter, window, cx);
                }
            });
        if field.is_none() {
            modal = modal.takes_focus();
        }
        if let Some(sentence) = self.sentence {
            modal = modal.sentence(sentence);
        }
        let many = self.pictures.len() > 2;
        if many {
            modal = modal.wide();
        }
        let in_pictures = self.pictures.iter().any(|picture| picture.asked);
        let (under, below) = match in_pictures {
            true => (field, None),
            false => (None, field),
        };
        if !self.pictures.is_empty() {
            let width = if many {
                space::DIALOG_WIDE
            } else {
                space::DIALOG
            };
            let width = width.min(window.viewport_size().width - space::XXXL) - space::XL * 2.;
            let shown = pictures(&id, self.pictures, under, width, &scroll, window, cx);
            modal = modal.child(shown);
        }
        modal = modal.children(self.body);
        modal = modal.children(below.map(|field| Field::new(part(&id, "name"), "Name", field)));
        if let Some(line) = line {
            modal = modal.kept(line);
        }

        for way in self.ways {
            let (way_id, act) = (part(&id, &way.key), when_open(way.act));
            let button = match way.danger {
                true => Button::danger(way_id, way.label).outlined(),
                false => Button::secondary(way_id, way.label),
            };
            let button = button.on_click(move |_, window, cx| act(window, cx));
            modal = match way.danger {
                true => modal.aside(button),
                false => modal.action(button),
            };
        }
        if let Some(label) = label {
            let action_id = part(&id, "action");
            modal = modal.action(changing(part(&id, "says"), label, move |label| {
                Button::primary(action_id, label)
                    .disabled(cannot)
                    .on_click(move |_, window, cx| take(&state, window, cx))
                    .into_any_element()
            }));
        }
        modal
    }
}
