//! What a name typed in place shares ([`Rename`](crate::Rename),
//! [`AskedName`](crate::AskedName), [`Question`](crate::Question)): the field takes the focus, its
//! keys and clicks are its own, and what is refused is said under it.

use std::ops::Range;

use gpui_kit::base::input::{Input, InputState};
use gpui_kit::{
    Anchor, App, AppContext as _, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement, IntoElement, Keystroke, MouseButton, ParentElement, Pixels, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled, TestSupportExt, Window,
    anchored, deferred, div, point, px,
};

use crate::a11y::{Says as _, text_input};
use crate::color::mix;
use crate::field::follow_theme;
use crate::layer;
use crate::look::{Shaped as _, Surface, look};
use crate::theme::{palette, radius};
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _};

/// A field holding `value`, the part `selected` of it selected.
pub(crate) fn input(
    value: &SharedString,
    selected: Range<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let input = cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        follow_theme(&mut input, cx);
        input
    });
    input.update(cx, |input, cx| {
        input.set_value(value.clone(), window, cx);
        input.set_selected_range(selected, cx);
    });
    input
}

/// Gives `input` the focus, once it is drawn, and returns what had it.
pub(crate) fn take_focus(
    input: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<FocusHandle> {
    let had = window.focused(cx);
    let focus = input.focus_handle(cx);
    window.defer(cx, move |window, cx| window.focus(&focus, cx));
    had
}

/// The frame of a field for a name around its `input`, its line red as far as `red` (0 to 1).
pub(crate) fn name_field(
    id: ElementId,
    input: &Entity<InputState>,
    red: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<gpui_kit::Div> {
    let p = palette(cx);
    let frame = div()
        .id(id)
        .relative()
        .h(look().sizes.button)
        .px(px(9.))
        .flex()
        .items_center()
        .surface(
            Surface::new(Round::Control.or(radius::BUTTON))
                .fill(p.field)
                .line(mix(p.focus_line, p.fail, red)),
        )
        .ui_text()
        .text_in(FontRole::Ui, 13.);
    text_input(frame, input, "Name", window, cx).child(div().w_full().child(Input::new(input)))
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

/// The field's clicks and keys are its own: what is around is not clicked, its keys wait, and
/// `escape` gives up. A key that types goes on: stopped, its text would never reach the field.
pub(crate) fn own_keys(
    field: Stateful<gpui_kit::Div>,
    escape: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<gpui_kit::Div> {
    field
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .on_key_down(move |event, window, cx| {
            match event.keystroke.key.as_str() {
                "tab" => return,
                "escape" => escape(window, cx),
                _ if types(&event.keystroke) => return,
                _ => {}
            }
            cx.stop_propagation();
        })
}

/// Why it cannot be done, under the field, in no room of its own: put it in the field's element.
/// `out` is how far left of the field it starts, `shown` how far it has come in.
pub(crate) fn said_under(
    id: ElementId,
    why: SharedString,
    out: Pixels,
    shown: f32,
    cx: &App,
) -> impl IntoElement + use<> {
    let p = palette(cx);
    let bubble = div()
        .id(id)
        .named(Role::Alert, why.clone())
        .px(px(8.))
        .py(px(4.))
        .surface(
            Surface::new(Round::Small.or(px(6.)))
                .fill(p.card2)
                .line(p.fail),
        )
        .text_color(p.fail)
        .ui_text()
        .text_in(FontRole::Ui, 12.)
        .opacity(shown)
        .child(why)
        .test_support();
    let under = anchored()
        .anchor(Anchor::TopLeft)
        .offset(point(-out, px(6.)))
        .child(bubble);
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .child(deferred(under).priority(layer::TOOLTIP))
}
