//! A name changed in place, in a row ([`ListRow::rename`](crate::ListRow::rename),
//! [`TreeRow::rename`](crate::TreeRow::rename)): two clicks on the row or F2 ask to rename it, and
//! its title becomes a field at the same place and in the same face, the name all selected or up
//! to a part of it ([`Rename::select_before`]). Enter and leaving the field keep what is typed,
//! trimmed; Escape gives up. What the application cannot keep is said under the field, which
//! stays. While it is there the keys are its own, those of the list around it wait; Enter and
//! Escape give the focus back to what had it. The ring of the field fades in and out over
//! [`HOVER`].
//!
//! Which row is being renamed is the application's ([`Rename::new`]). A list whose focus is on
//! itself asks for F2 with [`KeyList::on_rename`](crate::KeyList::on_rename).
//!
//! Its parts, for a test: the field `<id>-rename`, what it was refused for `<id>-rename-refused`,
//! and how far its ring is in, `<id>-rename-ring` in [`seen`](crate::seen).

use std::rc::Rc;

use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, Context, ElementId, Entity, FocusHandle,
    Focusable as _, InteractiveElement, IntoElement, Keystroke, MouseButton, ParentElement, Role,
    SharedString, StatefulInteractiveElement as _, Styled, Subscription, TestSupportExt, Window,
    anchored, deferred, div, point, px,
};

use crate::a11y::{Says as _, text_input};
use crate::color::mix;
use crate::field::follow_theme;
use crate::ids::part;
use crate::interact::fade;
use crate::layer;
use crate::look::{Shaped as _, Surface};
use crate::motion::HOVER;
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

type OnEdit = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
type OnKeep = Rc<dyn Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static>;

/// How the name of a row is changed in place. Build it on every frame, with the row.
#[derive(Clone)]
pub struct Rename {
    editing: bool,
    before: Option<SharedString>,
    on_edit: OnEdit,
    on_keep: OnKeep,
}

impl Rename {
    /// `editing` says whether this row's name is being changed now. `on_edit` is told `true` when
    /// the row asks to be renamed (two clicks, F2 on the focused row) and `false` once the field
    /// is done with, kept or given up. `on_keep` is told the new name, trimmed, when it differs:
    /// `Err` is a sentence saying why it cannot be kept, and the field stays.
    pub fn new(
        editing: bool,
        on_edit: impl Fn(bool, &mut Window, &mut App) + 'static,
        on_keep: impl Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        Self {
            editing,
            before: None,
            on_edit: Rc::new(on_edit),
            on_keep: Rc::new(on_keep),
        }
    }

    /// The name is selected up to the last `part` of it (an extension, a number at its end),
    /// which typing then leaves; all of it when it has none.
    pub fn select_before(mut self, part: impl Into<SharedString>) -> Self {
        self.before = Some(part.into());
        self
    }

    /// Asks the application to rename the row.
    pub(crate) fn ask(&self, window: &mut Window, cx: &mut App) {
        (self.on_edit)(true, window, cx);
    }
}

/// The field while it is there.
struct Editing {
    input: Entity<InputState>,
    /// What had the focus when it opened.
    had: Option<FocusHandle>,
    refused: Option<SharedString>,
    _events: Subscription,
}

enum Phase {
    Idle,
    Editing(Editing),
    /// Kept or given up, the application not having said so yet.
    Done,
}

/// What a row remembers of its renaming: the callbacks and the name of the last frame.
struct State {
    phase: Phase,
    name: SharedString,
    rename: Rename,
}

/// How the field is left.
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Enter,
    Blur,
    Escape,
}

fn leave(state: &Entity<State>, how: Leave, window: &mut Window, cx: &mut App) {
    let s = state.read(cx);
    let Phase::Editing(editing) = &s.phase else {
        return;
    };
    let (input, had) = (editing.input.clone(), editing.had.clone());
    let (name, rename) = (s.name.clone(), s.rename.clone());
    let typed: SharedString = input.read(cx).value().trim().to_owned().into();
    if how != Leave::Escape
        && typed != name
        && let Err(why) = (rename.on_keep)(typed, window, cx)
    {
        state.update(cx, |s, cx| {
            if let Phase::Editing(editing) = &mut s.phase {
                editing.refused = Some(why);
                cx.notify();
            }
        });
        // It stays: a focus that left comes back to it.
        if how == Leave::Blur {
            window.defer(cx, move |window, cx| {
                window.focus(&input.focus_handle(cx), cx);
            });
        }
        return;
    }
    state.update(cx, |s, cx| {
        s.phase = Phase::Done;
        cx.notify();
    });
    // A focus that left went where it was wanted.
    if how != Leave::Blur
        && let Some(had) = had
    {
        window.focus(&had, cx);
    }
    (rename.on_edit)(false, window, cx);
}

fn start(
    name: &SharedString,
    before: Option<&SharedString>,
    window: &mut Window,
    cx: &mut Context<State>,
) -> Editing {
    let end = before
        .and_then(|before| name.rfind(before.as_ref()))
        .filter(|at| *at > 0)
        .unwrap_or(name.len());
    let input = cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        follow_theme(&mut input, cx);
        input
    });
    input.update(cx, |input, cx| {
        input.set_value(name.clone(), window, cx);
        input.set_selected_range(0..end, cx);
    });
    let events = cx.subscribe_in(
        &input,
        window,
        |state, _, event: &InputEvent, window, cx| {
            let how = match event {
                InputEvent::PressEnter { .. } => Leave::Enter,
                InputEvent::Blur => Leave::Blur,
                // Another text: the sentence about the last one goes.
                InputEvent::Change => {
                    if let Phase::Editing(editing) = &mut state.phase
                        && editing.refused.take().is_some()
                    {
                        cx.notify();
                    }
                    return;
                }
                _ => return,
            };
            let state = cx.entity();
            window.defer(cx, move |window, cx| leave(&state, how, window, cx));
        },
    );
    let had = window.focused(cx);
    let focus = input.focus_handle(cx);
    window.defer(cx, move |window, cx| window.focus(&focus, cx));
    Editing {
        input,
        had,
        refused: None,
        _events: events,
    }
}

/// Whether `key` puts text in a field.
fn types(key: &Keystroke) -> bool {
    !key.modifiers.control
        && !key.modifiers.platform
        && key
            .key_char
            .as_ref()
            .is_some_and(|text| !text.chars().any(char::is_control))
}

/// What a row draws of its renaming: the field in place of its title while its name is changed,
/// and the ring, which stays over the title while it fades out.
pub(crate) struct Renaming {
    pub field: Option<AnyElement>,
    pub ring: Option<AnyElement>,
}

/// The field and the ring of the row `id` named `name`. The field takes the room the row gives it,
/// in the face set on the element it is put in.
pub(crate) fn renaming(
    rename: &Rename,
    id: &ElementId,
    name: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Renaming {
    let p = palette(cx);
    let id = part(id, "rename");
    let state = window.use_keyed_state(part(&id, "state"), cx, |_, _| State {
        phase: Phase::Idle,
        name: name.clone(),
        rename: rename.clone(),
    });
    let editing = state.update(cx, |s, cx| {
        s.name = name.clone();
        s.rename = rename.clone();
        let idle = matches!(s.phase, Phase::Idle);
        if rename.editing && idle {
            s.phase = Phase::Editing(start(name, rename.before.as_ref(), window, cx));
        } else if !rename.editing && !idle {
            s.phase = Phase::Idle;
        }
        match &s.phase {
            Phase::Editing(editing) => Some((editing.input.clone(), editing.refused.clone())),
            _ => None,
        }
    });
    let shown = fade(part(&id, "shown"), editing.is_some(), HOVER, window, cx);
    let failed = editing
        .as_ref()
        .is_some_and(|(_, refused)| refused.is_some());
    let failed = fade(part(&id, "failed"), failed, HOVER, window, cx);
    crate::seen::note(&part(&id, "ring"), shown);
    // Drawn around the text and behind it, in no room of its own.
    let ring = (shown > 0.0).then(|| {
        div()
            .absolute()
            .top(px(-2.))
            .bottom(px(-2.))
            .left(px(-4.))
            .right(px(-4.))
            .opacity(shown)
            .surface(
                Surface::new(px(4.))
                    .fill(p.field)
                    .line(mix(p.focus_line, p.fail, failed)),
            )
            .into_any_element()
    });
    let Some((input, refused)) = editing else {
        return Renaming { field: None, ring };
    };
    let said = fade(part(&id, "said"), refused.is_some(), HOVER, window, cx);
    let refused = refused.map(|why| {
        let bubble = div()
            .id(part(&id, "refused"))
            .named(Role::Alert, why.clone())
            .px(px(8.))
            .py(px(4.))
            .surface(Surface::new(px(6.)).fill(p.card2).line(p.fail))
            .text_color(p.fail)
            .ui_text()
            .text_in(FontRole::Ui, 12.)
            .opacity(said)
            .child(why)
            .test_support();
        let under = anchored()
            .anchor(Anchor::TopLeft)
            .offset(point(px(-4.), px(6.)))
            .child(bubble);
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .child(deferred(under).priority(layer::TOOLTIP))
    });
    let escape = state;
    let field = text_input(
        div().id(id.clone()).relative().w_full(),
        &input,
        "Name",
        window,
        cx,
    )
    // The field's clicks and keys are its own: the row is not clicked, the list's keys wait. A key
    // that types goes on: stopped, its text would never reach the field.
    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    .on_click(|_, _, cx| cx.stop_propagation())
    .on_key_down(move |event, window, cx| {
        match event.keystroke.key.as_str() {
            "tab" => return,
            "escape" => leave(&escape, Leave::Escape, window, cx),
            _ if types(&event.keystroke) => return,
            _ => {}
        }
        cx.stop_propagation();
    })
    .children(ring)
    .child(div().relative().w_full().child(Input::new(&input)))
    .children(refused)
    .test_support()
    .into_any_element();
    Renaming {
        field: Some(field),
        ring: None,
    }
}
