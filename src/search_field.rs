//! `SearchField`: a text input that filters a list under it. A search icon at its start, the
//! placeholder that says what it searches (there is no label above it), and at its end a clear
//! button that unfolds and fades in over [`PANEL`] once the field holds text, and folds away when
//! it is empty again. Escape clears the field too. Its border moves to the focus colour over
//! [`HOVER`] as the pointer enters it or the focus does.
//!
//! Over a [`KeyList`](crate::KeyList) it [`moves`](SearchField::moves) the choice: Up, Down, Page
//! Up and Page Down go to the list, and the caret stays where it is.
//!
//! The text is the caller's: an `InputState` it made and styled with
//! [`follow_theme`](crate::follow_theme), as every text field of the window is.

use std::sync::Arc;

use gpui_kit::base::input::{
    Input, InputBaseState, InputEvent, InputModeKind, InputState, MoveDown, MovePageDown,
    MovePageUp, MoveUp,
};
use gpui_kit::{
    AnyElement, App, Context, ElementId, Entity, EntityId, Focusable, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Subscription,
    TestSupportExt, Window, div, px,
};

use crate::a11y::{Says as _, text_input};
use crate::button::Button;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::interact::{fade, hoverable};
use crate::key_list::ListKeys;
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{HOVER, PANEL};
use crate::theme::palette;
use crate::tokens::{Round, icon_side};
use crate::typography::{FontRole, Type as _};

/// The width of the clear button once it has unfolded: the icon button's.
const CLEAR: f32 = 28.;
/// The room between the text and the clear button.
const GAP: f32 = 8.;

/// Redraws the view that draws the field when its text or its focus changes (an `InputState`
/// notifies only itself, and a keyed state notifies the view that drew it). The input notifies on
/// every blink of its caret too, which must not redraw the caller twice a second: only a change
/// of the text or of the focus is passed on.
pub(crate) struct Watch {
    input: EntityId,
    text: SharedString,
    focused: bool,
    _changes: [Subscription; 2],
}

impl Watch {
    fn new<M: InputModeKind>(
        input: &Entity<InputBaseState<M>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            input: input.entity_id(),
            text: input.read(cx).value(),
            focused: input.focus_handle(cx).contains_focused(window, cx),
            _changes: [
                cx.observe_in(input, window, Self::check),
                cx.subscribe_in(input, window, |watch, input, _: &InputEvent, window, cx| {
                    watch.check(input.clone(), window, cx)
                }),
            ],
        }
    }

    /// Watches `input` for the field `id`, and says whether it holds text and has the focus.
    pub(crate) fn over<M: InputModeKind>(
        id: &ElementId,
        input: &Entity<InputBaseState<M>>,
        window: &mut Window,
        cx: &mut App,
    ) -> (bool, bool) {
        let watch = window.use_keyed_state(part(id, "watch"), cx, |window, cx| {
            Self::new(input, window, cx)
        });
        // The caller may hand the same id another input: it is the one to watch from now on.
        if watch.read(cx).input != input.entity_id() {
            watch.update(cx, |watch, cx| *watch = Self::new(input, window, cx));
        }
        let focused = input.focus_handle(cx).contains_focused(window, cx);
        (!input.read(cx).value().is_empty(), focused)
    }

    fn check<M: InputModeKind>(
        &mut self,
        input: Entity<InputBaseState<M>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = input.read(cx).value();
        let focused = input.focus_handle(cx).contains_focused(window, cx);
        if text != self.text || focused != self.focused {
            self.text = text;
            self.focused = focused;
            cx.notify();
        }
    }
}

#[derive(IntoElement)]
pub struct SearchField {
    id: ElementId,
    input: Entity<InputState>,
    label: SharedString,
    placeholder: Option<SharedString>,
    keys: Option<ListKeys>,
}

impl SearchField {
    /// The field `id`, its clear button `<id>-clear`. `label` is the accessible name: nothing is
    /// drawn above the field, its placeholder says what it searches.
    pub fn new(
        id: impl Into<ElementId>,
        input: &Entity<InputState>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            input: input.clone(),
            label: label.into(),
            placeholder: None,
            keys: None,
        }
    }

    /// What it searches ("Search 35 actions by name or description"); it follows a count that
    /// changes.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Up, Down, Page Up and Page Down move the choice of the list that takes `keys`
    /// ([`KeyList::moved_by`](crate::KeyList::moved_by)), and the keyboard stays here; Enter opens it
    /// when the list has an [`on_open`](crate::KeyList::on_open). Every other
    /// key is the text's, Left, Right, Home, End and the arrows with Shift included.
    pub fn moves(mut self, keys: &ListKeys) -> Self {
        self.keys = Some(keys.clone());
        self
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.into()),
    }
}

impl RenderOnce for SearchField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let (filled, focused) = Watch::over(&self.id, &self.input, window, cx);
        if let Some(placeholder) = self.placeholder
            && self.input.read(cx).presentation().placeholder() != &placeholder
        {
            self.input.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx)
            });
        }
        let ring = fade(part(&self.id, "focus"), focused, HOVER, window, cx);
        // Present while there is text, and while it folds away after it has gone.
        let shown = fade(part(&self.id, "clear-shown"), filled, PANEL, window, cx);
        crate::seen::note(&part(&self.id, "clear"), shown);
        let clear = (shown > 0.0).then(|| {
            let input = self.input.clone();
            // The gap before the button is part of what unfolds, so that it grows and shrinks
            // with it instead of appearing at once.
            div()
                .flex_none()
                .overflow_hidden()
                .w(px((GAP + CLEAR) * shown))
                .pl(px(GAP * shown))
                .opacity(shown)
                .child(
                    Button::icon(part(&self.id, "clear"), Icon::Close, "Clear")
                        .ghost()
                        .on_click(move |_, window, cx| {
                            input.update(cx, |input, cx| input.clean(window, cx));
                        }),
                )
        });
        let (input, opens) = (self.input.clone(), self.keys.clone());
        // The parts go in after the surface, whose border the hover paints.
        let content: Vec<AnyElement> = [
            icon(Icon::Search)
                .size(px(icon_side(13.)))
                .mr(px(8.))
                .text_color(p.faint)
                .into_any_element(),
            text_input(
                div()
                    .id(part(&self.id, "text"))
                    .test_support()
                    .flex_1()
                    .min_w_0(),
                &self.input,
                self.label.clone(),
                window,
                cx,
            )
            .child(Input::new(&self.input))
            .into_any_element(),
        ]
        .into_iter()
        .chain(clear.map(IntoElement::into_any_element))
        .collect();
        // The height of the field, as a select's.
        let sizes = look().sizes;
        let field = div()
            .id(self.id.clone())
            .named(Role::Group, self.label)
            .w_full()
            .h(sizes.field)
            .pl(sizes.field_padding)
            .pr(px(3.))
            .flex()
            .items_center()
            .text_in(FontRole::Ui, 13.)
            .text_color(p.text)
            .on_key_down(move |event, window, cx| {
                // Escape leaves a dialog around the field when there is nothing to clear.
                if event.keystroke.key == "escape" && !input.read(cx).value().is_empty() {
                    cx.stop_propagation();
                    input.update(cx, |input, cx| input.clean(window, cx));
                }
                // The list's, when it opens its chosen row.
                if let ("enter", Some(keys)) = (event.keystroke.key.as_str(), &opens) {
                    keys.press("enter", window, cx);
                }
            });
        // Taken on the way down to the input, which binds them to its caret.
        let field = match self.keys {
            Some(keys) => {
                keys.field(self.input.focus_handle(cx));
                let (up, down, page) = (keys.clone(), keys.clone(), keys.clone());
                field
                    .capture_action(move |_: &MoveUp, window, cx| up.press("up", window, cx))
                    .capture_action(move |_: &MoveDown, window, cx| down.press("down", window, cx))
                    .capture_action(move |_: &MovePageUp, window, cx| {
                        page.press("pageup", window, cx)
                    })
                    .capture_action(move |_: &MovePageDown, window, cx| {
                        keys.press("pagedown", window, cx)
                    })
            }
            None => field,
        };
        let ring_id = part(&self.id, "ring");
        hoverable(field, move |d, hover| {
            let on = hover.max(ring);
            crate::seen::note(&ring_id, on);
            d.surface(
                Surface::new(Round::Control.or(px(8.)))
                    .fill(p.field)
                    .line(mix(p.field_line, p.focus_line, on)),
            )
            .children(content)
        })
    }
}
