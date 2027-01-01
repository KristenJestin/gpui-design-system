//! What a component says of itself to an accessibility client (a screen reader, a program
//! that drives the window): its role, its name, its state, and what a client can do to it.
//!
//! GPUI makes an accessibility node only for an element that has an id **and** a role: a label
//! without one is dropped, which `tests/said_roles.rs` refuses. With no client attached nothing of this
//! is built, and what costs something to read (a text) is not even read.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gpui_kit::accesskit::{ActionData, Node};
use gpui_kit::base::input::{InputBaseState, InputModeKind};
use gpui_kit::{
    A11ySubtreeBuilder, AccessibleAction, App, ClickEvent, Context, ElementId, Entity, Focusable,
    Global, KeyboardClickEvent, ParentElement, Pixels, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Toggled, Window, WindowId, canvas, px,
};

use crate::inert::is_inert;

/// The kit's own shorthands over GPUI's setters.
pub(crate) trait Says: StatefulInteractiveElement {
    /// Its role and its name, which only reach a client together.
    fn named(self, role: Role, name: impl Into<SharedString>) -> Self {
        self.role(role).aria_label(name)
    }

    /// [`named`](Self::named) for what may have no name of its own: its owner has not said one.
    fn maybe_named(self, role: Role, name: Option<SharedString>) -> Self {
        match name {
            Some(name) => self.named(role, name),
            None => self.role(role),
        }
    }

    /// A text that is read: AccessKit takes a label's words from its value.
    fn says(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.named(Role::Label, text.clone()).aria_value(text)
    }

    /// Words that what they are in already says (the label drawn in a menu's entry): a client is
    /// not told them twice, a test still finds them.
    fn says_again(self, text: impl Into<SharedString>) -> Self {
        self.says(text).noting(|node| node.set_hidden())
    }

    /// What GPUI has no setter for. An element keeps one such note, the last.
    fn noting(self, note: impl FnOnce(&mut Node) + 'static) -> Self {
        self.a11y_synthetic_children(move |builder| note(builder.parent_node()))
    }

    /// Its click, a person's or a client's. GPUI answers a client that clicks by pressing the
    /// mouse at the middle of the element: on one scrolled out of its list that is something
    /// else, whose click it would be. Here a client's click is the element's own handler.
    fn clicked(
        self,
        window: &mut Window,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        // A list that closes takes no click, a client's included.
        if is_inert() {
            return self.idle(false);
        }
        let f = Rc::new(f);
        let asked = f.clone();
        self.on_click(move |event, window, cx| f(event, window, cx))
            .asked(window, AccessibleAction::Click, move |window, cx| {
                // It has no pointer.
                let event = ClickEvent::Keyboard(KeyboardClickEvent::default());
                asked(&event, window, cx)
            })
    }

    /// A control that takes no click for now (`disabled`, or the chosen one of a set): a client's
    /// is dropped, never pressed on what is drawn there.
    fn idle(self, disabled: bool) -> Self {
        self.on_a11y_action(AccessibleAction::Click, |_, _, _| {})
            .noting(move |node| {
                node.remove_action(AccessibleAction::Click);
                if disabled {
                    node.set_disabled();
                }
            })
    }

    /// What a client can ask of the element, unless it is behind an open dialog.
    fn asked(
        self,
        window: &mut Window,
        action: AccessibleAction,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        if !window.is_a11y_active() {
            return self;
        }
        let place = Place::of(window);
        self.on_a11y_action(action, move |_, window, cx| {
            if place.is_reachable(window, cx) {
                f(window, cx)
            }
        })
    }

    /// On or off: a checkbox, a switch, the chosen one of a set.
    fn toggled(self, on: bool) -> Self {
        self.aria_toggled(if on { Toggled::True } else { Toggled::False })
    }

    /// How much of a transfer is done, from 0 to 1, said as a percentage.
    fn share(self, share: f32) -> Self {
        self.aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .aria_numeric_value((f64::from(share) * 100.).round())
    }

    /// Open or folded, `turn` being what opens or folds it for a client.
    fn folds(
        self,
        window: &mut Window,
        open: bool,
        turn: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let action = match open {
            true => AccessibleAction::Collapse,
            false => AccessibleAction::Expand,
        };
        self.aria_expanded(open).asked(window, action, turn)
    }

    /// [`folds`](Self::folds) for what its click opens and folds too.
    fn unfolds(
        self,
        window: &mut Window,
        open: bool,
        turn: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let turn = Rc::new(turn);
        let click = turn.clone();
        self.folds(window, open, move |window, cx| turn(window, cx))
            .clicked(window, move |_, window, cx| click(window, cx))
    }
}

impl<E: StatefulInteractiveElement> Says for E {}

/// The id of what is drawn over an open dialog and stays in reach: the toasts.
pub(crate) const OVER_DIALOGS: &str = "gpui-design-system-over-dialogs";

/// Where an element is: the ids above it when it is drawn.
#[derive(Default)]
struct Place(Vec<ElementId>);

/// Where `element` ends up, known once it is laid out: for one that is made before what holds it
/// is drawn (by an application, in its own `render`), whose place then is not yet its own.
fn placed<E: ParentElement>(element: E) -> (E, Rc<RefCell<Place>>) {
    let place = Rc::<RefCell<Place>>::default();
    let found = place.clone();
    let probe = canvas(
        move |_, window, _| *found.borrow_mut() = Place::of(window),
        |_, _, _, _| {},
    )
    .absolute()
    .size_0();
    (element.child(probe), place)
}

/// [`Says::asked`] for an element an application makes: see [`placed`].
pub(crate) fn asked_where_placed<E: StatefulInteractiveElement + ParentElement>(
    element: E,
    window: &Window,
    action: AccessibleAction,
    f: impl Fn(Option<&ActionData>, &mut Window, &mut App) + 'static,
) -> E {
    if !window.is_a11y_active() {
        return element;
    }
    let (element, place) = placed(element);
    element.on_a11y_action(action, move |data, window, cx| {
        if place.borrow().is_reachable(window, cx) {
            f(data, window, cx)
        }
    })
}

impl Place {
    fn of(window: &mut Window) -> Self {
        let mut path = path_to(ElementId::Integer(0), window);
        path.pop();
        Self(path)
    }

    /// Whether no open dialog is over it: it is in the topmost one, or none is open.
    fn is_reachable(&self, window: &Window, cx: &App) -> bool {
        let over = ElementId::from(OVER_DIALOGS);
        let here = window.window_handle().window_id();
        cx.try_global::<Dialogs>()
            .and_then(|dialogs| {
                dialogs
                    .0
                    .iter()
                    .rev()
                    .find(|d| d.window == here && d.drawn.strong_count() > 0)
            })
            .is_none_or(|top| self.0.starts_with(&top.path) || self.0.contains(&over))
    }
}

fn path_to(id: ElementId, window: &mut Window) -> Vec<ElementId> {
    window.with_global_id(id, |path, _| path.to_vec())
}

/// The dialogs that are open, the topmost last.
#[derive(Default)]
struct Dialogs(Vec<Dialog>);

impl Global for Dialogs {}

struct Dialog {
    window: WindowId,
    path: Vec<ElementId>,
    /// Dropped with the dialog's own state: one that is no longer drawn hides nothing.
    drawn: Weak<()>,
}

/// The dialog `id` says, each time it is drawn, whether it is open: what is behind it is then out
/// of a client's reach, as its scrim keeps it from the pointer. `drawn` is kept in its state.
pub(crate) fn dialog(
    id: &ElementId,
    open: bool,
    drawn: &Rc<()>,
    window: &mut Window,
    cx: &mut App,
) {
    if !window.is_a11y_active() {
        return;
    }
    let path = path_to(id.clone(), window);
    let here = window.window_handle().window_id();
    let dialogs = &mut cx.default_global::<Dialogs>().0;
    let this = |d: &Dialog| d.window == here && d.path == path;
    dialogs.retain(|d| d.drawn.strong_count() > 0 && (open || !this(d)));
    if open && !dialogs.iter().any(this) {
        dialogs.push(Dialog {
            window: here,
            path,
            drawn: Rc::downgrade(drawn),
        });
    }
}

/// Redraws the view that draws a field when its text changes: a client is told the text by that
/// view, which nothing else asks to draw again. The input notifies on every blink of its caret
/// too, which is not passed on.
struct Reading {
    /// Nothing for a masked field, whose text is kept nowhere.
    text: Option<SharedString>,
    _changes: Subscription,
}

/// The text of a field as AccessKit's own lines, under its node: a client on Linux reads a field
/// by these alone, never by its value.
fn write_lines(text: &str, builder: &mut A11ySubtreeBuilder) {
    let bounds = builder.parent_node().bounds();
    let mut lines = text.split('\n').enumerate().peekable();
    while let Some((at, line)) = lines.next() {
        // A line holds its own break; what follows the last one is a line too, empty or not.
        let line = match lines.peek() {
            Some(_) => format!("{line}\n"),
            None => line.to_owned(),
        };
        let mut run = Node::new(Role::TextRun);
        run.set_character_lengths(line.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        run.set_value(line);
        if let Some(bounds) = bounds {
            run.set_bounds(bounds);
        }
        builder.push_child(builder.synthetic_node_id(at), run);
    }
}

/// What a client may be told of the text of `state`: nothing of a masked one's.
fn told<M: InputModeKind>(state: &InputBaseState<M>) -> Option<SharedString> {
    (!state.presentation().is_masked()).then(|| state.value())
}

/// What the frame of a field takes around its text, which no toast covers either.
const FRAME: Pixels = px(10.);

/// Says that `element` is a text field named `label`: the `Input` and `Textarea` of
/// `gpui_kit::base::input` say nothing of themselves. `element` has an id and is drawn tight around the input of `state`:
///
/// ```ignore
/// text_input(div().id("title-text").flex_1(), &self.title, "Title", window, cx)
///     .child(Input::new(&self.title))
/// ```
///
/// A client reads its text (a masked one's is kept), can replace it as a person who selects all
/// and types does (an `InputEvent::Change`, undone at once), and can give it the focus.
pub fn text_input<E: StatefulInteractiveElement + ParentElement, M: InputModeKind>(
    element: E,
    state: &Entity<InputBaseState<M>>,
    label: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> E {
    let field = state.read(cx).presentation();
    let role = match (field.is_multi_line(), field.is_masked()) {
        (true, _) => Role::MultilineTextInput,
        (_, true) => Role::PasswordInput,
        _ => Role::TextInput,
    };
    let place = ElementId::from(("text-input-place", state.entity_id()));
    let element = element
        .named(role, label)
        .children(crate::follow::stop(
            state.focus_handle(cx).is_focused(window),
        ))
        .child(crate::uncovered::uncovered(place).around(FRAME));
    if !window.is_a11y_active() {
        return element;
    }
    // A client is told what has the focus by the element that tracks it. In the Tab order that
    // element is then the input's stop a second time, just before it (GPUI keeps whether it is a
    // stop with the handle, not with the element), and Shift+Tab from the input stays on it: so
    // only for a client.
    let element = element.track_focus(&state.focus_handle(cx));
    let key = ElementId::from(("text-input", state.entity_id()));
    window.use_keyed_state(key, cx, |_, cx: &mut Context<Reading>| Reading {
        text: told(state.read(cx)),
        _changes: cx.observe(state, |reading, state, cx| {
            let text = told(state.read(cx));
            if text != reading.text {
                reading.text = text;
                cx.notify();
            }
        }),
    });
    let mut element = element.aria_placeholder(field.placeholder().clone());
    let text = told(state.read(cx));
    if let Some(text) = text.clone() {
        element = element.aria_value(text);
    }
    let disabled = field.is_disabled();
    element = element.a11y_synthetic_children(move |builder| {
        if disabled {
            builder.parent_node().set_disabled();
        }
        if let Some(text) = &text {
            write_lines(text, builder);
        }
    });
    if field.is_editable() {
        let state = state.clone();
        element = asked_where_placed(
            element,
            window,
            AccessibleAction::SetValue,
            move |data, window, cx| {
                if let Some(ActionData::Value(text)) = data {
                    let text = SharedString::from(text.to_string());
                    state.update(cx, |state, cx| state.replace_all(text, window, cx));
                }
            },
        );
    }
    element
}
