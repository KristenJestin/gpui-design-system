//! What a component says of itself to an accessibility client (a screen reader, a program
//! that drives the window): its role, its name, its state, and what a client can do to it.
//!
//! GPUI makes an accessibility node only for an element that has an id **and** a role: a label
//! without one is dropped, which `tests/said_roles.rs` refuses. With no client attached nothing of this
//! is built, and what costs something to read (a text) is not even read.

use gpui_kit::accesskit::{ActionData, Node};
use gpui_kit::base::input::{InputBaseState, InputModeKind};
use gpui_kit::{
    A11ySubtreeBuilder, AccessibleAction, App, Context, ElementId, Entity, Focusable, Role,
    SharedString, StatefulInteractiveElement, Subscription, Toggled, Window,
};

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

    /// Out of use for now, when `disabled`.
    fn unavailable(self, disabled: bool) -> Self {
        match disabled {
            true => self.noting(|node| node.set_disabled()),
            false => self,
        }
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

    /// Open or folded, `turn` being what opens or folds it: what its click does.
    fn unfolds(self, open: bool, turn: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        let action = match open {
            true => AccessibleAction::Collapse,
            false => AccessibleAction::Expand,
        };
        self.aria_expanded(open)
            .on_a11y_action(action, move |_, window, cx| turn(window, cx))
    }
}

impl<E: StatefulInteractiveElement> Says for E {}

/// Redraws the view that draws a field when its text changes: a client is told the text by that
/// view, which nothing else asks to draw again. The input notifies on every blink of its caret
/// too, which is not passed on.
struct Reading {
    text: SharedString,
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

/// Says that `element` is a text field named `label`: gpui-kit's `Input` and `Textarea` say
/// nothing of themselves. `element` has an id and is drawn tight around the input of `state`:
///
/// ```ignore
/// text_input(div().id("title-text").flex_1(), &self.title, "Title", window, cx)
///     .child(Input::new(&self.title))
/// ```
///
/// A client reads its text (a masked one's is kept), can replace it as a person who selects all
/// and types does (an `InputEvent::Change`, undone at once), and can give it the focus.
pub fn text_input<E: StatefulInteractiveElement, M: InputModeKind>(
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
    // The input inside keeps its place in the Tab order: this one is no second stop.
    let mut focus = state.focus_handle(cx);
    focus.tab_stop = false;
    let element = element.named(role, label).track_focus(&focus);
    if !window.is_a11y_active() {
        return element;
    }
    let key = ElementId::from(("text-input", state.entity_id()));
    window.use_keyed_state(key, cx, |_, cx: &mut Context<Reading>| Reading {
        text: state.read(cx).value(),
        _changes: cx.observe(state, |reading, state, cx| {
            let text = state.read(cx).value();
            if text != reading.text {
                reading.text = text;
                cx.notify();
            }
        }),
    });
    let mut element = element.aria_placeholder(field.placeholder().clone());
    let text = (!field.is_masked()).then(|| state.read(cx).value());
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
        element = element.on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
            if let Some(ActionData::Value(text)) = data {
                let text = SharedString::from(text.to_string());
                state.update(cx, |state, cx| state.replace_all(text, window, cx));
            }
        });
    }
    element
}
