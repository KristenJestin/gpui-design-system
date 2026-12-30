//! `FolderPicker`: a folder, walked through, made or typed. The kit reads no disk: the folders may
//! be another computer's. It draws what the application says a folder holds ([`FolderPlace`]) and
//! asks it for more ([`FolderEvent`]); until the answer comes ([`FolderPicker::show`], or
//! [`refuse`](FolderPicker::refuse)) the list waits, dimmed.
//!
//! A path is the application's too: the picker never takes one apart nor puts one together, so it
//! serves any system's. A folder has a key, which is what is asked for, and a name, which is read.
//!
//! The field holds where one is, and can be written in. Under it, the folders are one stop of the
//! Tab key: Up and Down go from one to another, Enter and Right open it, Left and Backspace go back
//! to the one around. What a folder holds arrives as it opens, over [`ENTER`](crate::motion::ENTER);
//! the line that names a new folder unfolds under the list.
//!
//! Its parts, for a test: the picker `<id>`, the field `<id>-path`, the list `<id>-list`, the folders
//! in it `<id>-folder-<n>` from 0, the way back `<id>-up`, what is said of an empty folder
//! `<id>-empty`, that it waits `<id>-waiting`, why it was refused `<id>-where-error`, the button
//! `<id>-make`, its field `<id>-name` and why it was not made `<id>-name-field-error`.

use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable as _, InteractiveElement, IntoElement, ParentElement, Pixels, Render, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled, Subscription,
    TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::color::mix;
use crate::field::{Field, follow_theme};
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::in_place::take_focus;
use crate::interact::{fade, selectable};
use crate::key_list::KeyList;
use crate::look::{Shaped as _, Surface};
use crate::motion::HOVER;
use crate::reveal::{enter, presence};
use crate::space;
use crate::text_field::TextField;
use crate::theme::{palette, radius};
use crate::tokens::{Round, card_line, hover_over, tokens};
use crate::typography::{FontRole, Type as _};

/// How tall the list is, however many folders it has: going through them moves nothing around it.
const HEIGHT: Pixels = px(236.);
/// The most the folders take of it before they scroll: less its padding and its border.
const LIST: Pixels = px(224.);
/// How much of its ink the list keeps while it waits.
const WAITING: f32 = 0.45;

/// Asked of the application, which answers with [`FolderPicker::show`] or
/// [`FolderPicker::refuse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderEvent {
    /// To go to the folder of this key.
    Open(SharedString),
    /// The user wrote this path: what it holds, when it is a folder. While it is not one yet, it can
    /// be left without an answer.
    Typed(SharedString),
    /// To make a folder of this name where one is, and go to it.
    Make(SharedString),
}

/// Where one is: its path, the folder around it and the folders in it, as the application says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderPlace {
    path: SharedString,
    up: Option<(SharedString, SharedString)>,
    folders: Vec<(SharedString, SharedString)>,
}

impl FolderPlace {
    /// The folder at `path`, as it is written in the field.
    pub fn new(path: impl Into<SharedString>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }

    /// The folder around it: its key, and the words that go back to it ("Back to music").
    pub fn up(mut self, key: impl Into<SharedString>, words: impl Into<SharedString>) -> Self {
        self.up = Some((key.into(), words.into()));
        self
    }

    /// A folder in it: its key and its name.
    pub fn folder(mut self, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        self.folders.push((key.into(), name.into()));
        self
    }
}

/// What the picker says, in the application's words; the default is in English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderWords {
    /// The label of the field.
    pub path: SharedString,
    /// The name of the list, to a screen reader.
    pub list: SharedString,
    /// Said of a folder with none in it.
    pub empty: SharedString,
    /// While the application is asked.
    pub waiting: SharedString,
    /// The button that makes a folder.
    pub make: SharedString,
    /// The label of the field that names it.
    pub name: SharedString,
}

impl Default for FolderWords {
    fn default() -> Self {
        Self {
            path: "Where".into(),
            list: "Folders".into(),
            empty: "No folder in it.".into(),
            waiting: "Looking…".into(),
            make: "New folder".into(),
            name: "Its name".into(),
        }
    }
}

pub struct FolderPicker {
    id: ElementId,
    words: FolderWords,
    place: FolderPlace,
    /// Which place it is, counted: what it holds enters once for each.
    shown: usize,
    path: Entity<InputState>,
    /// What the picker wrote in the field itself, which is not the user's writing.
    written: SharedString,
    /// Whether the user wrote in the field since a folder was last opened from the list.
    typed: bool,
    /// What the application is asked and has not answered. Something else can be asked meanwhile,
    /// so that an answer that never comes stops nothing.
    asked: Option<FolderEvent>,
    refused: Option<SharedString>,
    /// The row the keys are on, the way back being the first when there is one.
    at: Option<usize>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    naming: bool,
    name: Entity<InputState>,
    /// Why no folder of that name was made, until the name is written in.
    refused_name: Option<SharedString>,
    _changes: [Subscription; 2],
}

impl EventEmitter<FolderEvent> for FolderPicker {}

impl FolderPicker {
    /// The picker `id`, at `place`.
    pub fn new(
        id: impl Into<ElementId>,
        place: FolderPlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let name = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input
        });
        let written = place.path.clone();
        path.update(cx, |path, cx| path.set_value(written.clone(), window, cx));
        let changes = cx.subscribe(&path, |picker, path, event: &InputEvent, cx| {
            let text = path.read(cx).value();
            if matches!(event, InputEvent::Change) && text != picker.written {
                picker.written = text.clone();
                picker.typed = true;
                picker.asked = None;
                picker.refused = None;
                cx.emit(FolderEvent::Typed(text.trim().to_owned().into()));
                cx.notify();
            }
        });
        let named = cx.subscribe(&name, |picker, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && picker.refused_name.take().is_some() {
                cx.notify();
            }
        });
        Self {
            id: id.into(),
            words: FolderWords::default(),
            place,
            shown: 0,
            path,
            written,
            typed: false,
            asked: None,
            refused: None,
            at: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            naming: false,
            name,
            refused_name: None,
            _changes: [changes, named],
        }
    }

    pub fn words(mut self, words: FolderWords) -> Self {
        self.words = words;
        self
    }

    /// The path in the field, without the spaces around it: the folder chosen.
    pub fn path(&self, cx: &App) -> SharedString {
        self.path.read(cx).value().trim().to_owned().into()
    }

    /// The answer to what was asked: one is at `place` now. The field says its path, unless the
    /// user is writing in it: that is left alone while the caret is there.
    pub fn show(&mut self, place: FolderPlace, window: &mut Window, cx: &mut Context<Self>) {
        let made = matches!(self.asked.take(), Some(FolderEvent::Make(_)));
        self.refused = None;
        if made && self.naming {
            let named = self.name.focus_handle(cx).contains_focused(window, cx);
            self.naming = false;
            if named {
                window.focus(&self.focus, cx);
            }
        }
        let has_caret = self.path.focus_handle(cx).contains_focused(window, cx);
        if !(self.typed && has_caret) {
            self.typed = false;
            self.written = place.path.clone();
            let path = place.path.clone();
            self.path
                .update(cx, |input, cx| input.set_value(path, window, cx));
        }
        if place != self.place {
            // The keys go on from the first folder in it, or from the way back.
            let first = usize::from(place.up.is_some() && !place.folders.is_empty());
            self.at = self.focus.is_focused(window).then_some(first);
            self.place = place;
            self.shown += 1;
            self.scroll = ScrollHandle::new();
        }
        cx.notify();
    }

    /// The answer to what was asked, when it cannot be: `why` is said under the field, and one stays
    /// where one is. A folder that cannot be made says it under its name, which stays to be changed.
    pub fn refuse(&mut self, why: impl Into<SharedString>, cx: &mut Context<Self>) {
        match self.asked.take() {
            Some(FolderEvent::Make(_)) if self.naming => self.refused_name = Some(why.into()),
            _ => self.refused = Some(why.into()),
        }
        cx.notify();
    }

    /// The rows of the list: the way back, then the folders.
    fn rows(&self) -> impl Iterator<Item = &(SharedString, SharedString)> {
        self.place.up.iter().chain(&self.place.folders)
    }

    fn ask(&mut self, event: FolderEvent, cx: &mut Context<Self>) {
        if self.asked.as_ref() == Some(&event) {
            return;
        }
        self.asked = Some(event.clone());
        self.refused = None;
        self.refused_name = None;
        cx.emit(event);
        cx.notify();
    }

    fn open(&mut self, row: usize, cx: &mut Context<Self>) {
        let key = self.rows().nth(row).map(|(key, _)| key.clone());
        if let Some(key) = key {
            self.at = Some(row);
            self.typed = false;
            self.ask(FolderEvent::Open(key), cx);
        }
    }

    fn name_one(&mut self, naming: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = naming;
        self.refused_name = None;
        match naming {
            true => {
                self.name
                    .update(cx, |name, cx| name.set_value("", window, cx));
                take_focus(&self.name, window, cx);
            }
            false => window.focus(&self.focus, cx),
        }
        cx.notify();
    }

    fn make(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        if !name.is_empty() {
            self.ask(FolderEvent::Make(name.into()), cx);
        }
    }

    /// The row `n` of the list, which says `words`.
    fn row(
        &self,
        n: usize,
        words: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let back = n == 0 && self.place.up.is_some();
        let id = match back {
            true => part(&self.id, "up"),
            false => {
                let n = n - usize::from(self.place.up.is_some());
                part(&self.id, &format!("folder-{n}"))
            }
        };
        let on = self.at == Some(n);
        let row = div()
            .id(id)
            .named(Role::ListItem, words.clone())
            .aria_selected(on)
            .w_full()
            .min_h(tokens().height().row.unwrap_or(px(34.)))
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_lines(FontRole::Ui, 13., 18.)
            .cursor_pointer()
            .clicked(window, {
                let this = cx.entity().downgrade();
                move |_, _, cx| {
                    this.update(cx, |picker, cx| picker.open(n, cx)).ok();
                }
            });
        let glyph = if back { Icon::Previous } else { Icon::Folder };
        let over = hover_over(&p);
        let row = selectable(row, on, move |d, hover, on| {
            d.surface(Surface::new(Round::Control.or(radius::LIST_ROW)).fill(mix(
                over.opacity(hover),
                p.sel,
                on,
            )))
            .text_color(if back { p.mute } else { p.text })
            .child(icon(glyph).size(px(14.)).text_color(p.faint_over(on)))
            .child(div().flex_1().min_w_0().child(words))
        });
        enter(part(&self.id, &format!("enter-{}-{n}", self.shown)), n, row).into_any_element()
    }
}

impl Render for FolderPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id.clone();
        let words = self.words.clone();
        let names: Vec<_> = self.rows().map(|(_, name)| name.clone()).collect();
        let count = names.len();
        let rows: Vec<_> = names
            .into_iter()
            .enumerate()
            .map(|(n, name)| self.row(n, name, window, cx))
            .collect();
        let choose = cx.entity().downgrade();
        let list = KeyList::new(part(&id, "list"), words.list, &self.scroll, LIST)
            .track_focus(&self.focus)
            .chosen(self.at)
            .on_choose(move |n, _, cx| {
                choose
                    .update(cx, |picker, cx| {
                        picker.at = Some(n);
                        cx.notify();
                    })
                    .ok();
            })
            .children(rows);
        let empty = self.place.folders.is_empty().then(|| {
            let said = div()
                .id(part(&id, "empty"))
                .says(words.empty.clone())
                .p(px(10.))
                .text_lines(FontRole::Ui, 12.5, 18.)
                .text_color(p.mute)
                .child(words.empty)
                .test_support();
            enter(part(&id, &format!("enter-{}-empty", self.shown)), 1, said)
        });
        let waiting = fade(part(&id, "waits"), self.asked.is_some(), HOVER, window, cx);
        let waiting_id = part(&id, "waiting");
        crate::seen::note(&waiting_id, waiting);
        let list = div()
            .id(part(&id, "frame"))
            .relative()
            .w_full()
            .h(HEIGHT)
            .p(px(5.))
            .surface(
                Surface::new(Round::Card.or(radius::CARD))
                    .fill(p.card)
                    .line(card_line(&p)),
            )
            .opacity(1. - (1. - WAITING) * waiting)
            .on_key_down(
                cx.listener(move |picker, event: &gpui_kit::KeyDownEvent, _, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let row = match event.keystroke.key.as_str() {
                        "enter" | "right" => picker.at,
                        "left" | "backspace" => picker.place.up.as_ref().map(|_| 0),
                        _ => return,
                    };
                    cx.stop_propagation();
                    if let Some(row) = row.filter(|row| *row < count) {
                        picker.open(row, cx);
                    }
                }),
            )
            .child(list)
            // Under the way back, which is then the only row.
            .children(empty)
            .test_support();
        let path = TextField::new(part(&id, "path"), &self.path, words.path.clone());
        let path = Field::new(part(&id, "where"), words.path, path).error(self.refused.clone());
        let naming = self.naming;
        let turn = cx.listener(move |picker, _: &gpui_kit::ClickEvent, window, cx| {
            picker.name_one(!naming, window, cx)
        });
        let make = Button::quiet(part(&id, "make"), words.make)
            .leading(Icon::Plus)
            .expanded(naming)
            .own_stop()
            .on_click(turn);
        let name = TextField::new(part(&id, "name"), &self.name, words.name.clone());
        let name = div()
            .on_key_down(
                cx.listener(|picker, event: &gpui_kit::KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "enter" => picker.make(cx),
                        "escape" => picker.name_one(false, window, cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                }),
            )
            .child(
                Field::new(part(&id, "name-field"), words.name, name)
                    .error(self.refused_name.clone()),
            );
        let waits = self.asked.is_some().then(|| words.waiting.clone());
        let waiting = (waiting > 0.).then(|| {
            div()
                .id(waiting_id)
                .named(Role::Status, waits.unwrap_or_default())
                .text_in(FontRole::Ui, 12.)
                .text_color(p.faint)
                .opacity(waiting)
                .child(words.waiting)
                .test_support()
        });
        div()
            .id(id.clone())
            .role(Role::Group)
            .w_full()
            .flex()
            .flex_col()
            .ui_text()
            .text_color(p.text)
            .child(path)
            .child(div().pt(space::step(space::MD)).child(list))
            .child(
                div()
                    .pt(space::step(space::SM))
                    .flex()
                    .items_center()
                    .gap(space::step(space::SM))
                    .child(make)
                    .children(waiting),
            )
            .child(presence(part(&id, "naming"), naming, name).space(space::step(space::SM)))
            .test_support()
    }
}
