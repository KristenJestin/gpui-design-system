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
    AnyElement, App, Context, ElementId, Entity, FocusHandle, Focusable as _, InteractiveElement,
    IntoElement, ParentElement, SharedString, Styled, Subscription, TestSupportExt, Window, div,
    px,
};

use crate::a11y::text_input;
use crate::color::mix;
use crate::ids::part;
use crate::in_place;
use crate::interact::fade;
use crate::look::{Shaped as _, Surface};
use crate::motion::HOVER;
use crate::theme::palette;
use crate::tokens::Round;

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
    let input = in_place::input(name, 0..end, window, cx);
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
    let had = in_place::take_focus(&input, window, cx);
    Editing {
        input,
        had,
        refused: None,
        _events: events,
    }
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
                Surface::new(Round::Small.or(px(4.)))
                    .fill(p.field)
                    .line(mix(p.focus_line, p.fail, failed)),
            )
            .into_any_element()
    });
    let Some((input, refused)) = editing else {
        return Renaming { field: None, ring };
    };
    let said = fade(part(&id, "said"), refused.is_some(), HOVER, window, cx);
    let refused =
        refused.map(|why| in_place::said_under(part(&id, "refused"), why, px(4.), said, cx));
    let escape = state;
    let field = text_input(
        div().id(id.clone()).relative().w_full(),
        &input,
        "Name",
        window,
        cx,
    );
    let field = in_place::own_keys(field, move |window, cx| {
        leave(&escape, Leave::Escape, window, cx)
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
