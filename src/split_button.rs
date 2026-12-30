//! `SplitButton`: a button with an arrow of its own. The button does the usual thing, the arrow at
//! its end opens the list of the others: one shape, one line between its two parts, each with its
//! own hover, focus, name and state.
//!
//! The first part is a [`Button`]: any kind, clicked, held ([`Button::on_hold`]) or chosen
//! ([`Button::chosen`], which fills the arrow too). Disabled, it leaves the arrow as it is. The
//! down arrow on its focus opens the list, as the arrow does.
//!
//! What opens is the application's: a [`Popover`](crate::Popover) or a
//! [`PointedList`](crate::PointedList) whose trigger is the split button, or a
//! [`Menu::split`](crate::Menu::split). It hangs from the whole shape and is as wide as it at
//! least. Escape, a click outside and a click on the arrow close it, and the focus goes back to
//! the arrow.
//!
//! Its parts, for a test: the first button under its own id `<id>`, the arrow `<id>-arrow`, its
//! chevron `<id>-arrow-chevron` (how far it has turned, 0 to 1), the line `<id>-line` and the
//! whole shape `<id>-split`.

use std::f32::consts::PI;

use gpui_kit::{
    App, InteractiveElement as _, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    TestSupportExt as _, Window, canvas, div,
};

use crate::button::{Button, ButtonKind, Joined};
use crate::color::mix;
use crate::icons::Icon;
use crate::ids::part;
use crate::interact::fade;
use crate::look::look;
use crate::motion::PANEL;
use crate::popover::Toggle;
use crate::rows::turning;
use crate::theme::palette;
use crate::tokens::paint;

/// How much of the accent's ink the line has on a filled shape: seen, without cutting it in two.
const ON_FILL: f32 = 0.3;

#[derive(IntoElement)]
pub struct SplitButton {
    first: Button,
    name: SharedString,
    open: bool,
    toggle: Toggle,
}

impl SplitButton {
    /// `first` and, at its end, an arrow named `name` (its tooltip too) that calls `toggle`;
    /// `open` is whether what it opens is open. Both are what a [`Popover`](crate::Popover) or a
    /// [`PointedList`](crate::PointedList) gives its trigger.
    pub fn new(first: Button, name: impl Into<SharedString>, open: bool, toggle: Toggle) -> Self {
        Self {
            first,
            name: name.into(),
            open,
            toggle,
        }
    }
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let Self {
            mut first,
            name,
            open,
            toggle,
        } = self;
        let id = first.id.clone();
        let focus = match first.focus.take() {
            Some(focus) => focus,
            None => window
                .use_keyed_state(part(&id, "focus"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone(),
        };
        first.focus = Some(focus.tab_stop(!first.disabled));
        first.joined = Some(Joined::First);
        first.full_width = false;

        let arrow_id = part(&id, "arrow");
        let chevron_id = part(&arrow_id, "chevron");
        let turned = 1.0 - turning(chevron_id.clone(), open, window, cx);
        crate::seen::note(&chevron_id, turned);
        let click = toggle.clone();
        let mut arrow = Button::icon(arrow_id, Icon::Chevron, name)
            .expanded(open)
            .tooltip_hidden(open)
            .track_focus(&toggle.focus().clone().tab_stop(true))
            .on_click(move |_, window, cx| click.call(window, cx));
        arrow.kind = first.kind;
        arrow.joined = Some(Joined::Last {
            narrow: first.kind == ButtonKind::Icon,
        });
        arrow.turned = Some(PI * turned);
        arrow.chosen = first.chosen;
        arrow.ghost = first.ghost;
        arrow.outlined = first.outlined;

        // The line reads on what the parts are filled with.
        let filled = match first.kind {
            ButtonKind::Primary | ButtonKind::Round => Some((p.acc, p.on_acc)),
            ButtonKind::Danger if !first.outlined => Some((p.fail, p.on_fail)),
            // Filled by the application, it has no border for the line to go on.
            ButtonKind::Secondary => {
                paint(&p, |paints| paints.secondary).map(|fill| (fill, p.text))
            }
            _ => None,
        };
        let rest = filled.map_or(p.line2, |(fill, ink)| mix(fill, ink, ON_FILL));
        let chosen = first.chosen == Some(true) && !first.ghost;
        let t = fade(part(&id, "line-chosen"), chosen, PANEL, window, cx);
        let line = mix(rest, mix(p.acc, p.on_acc, ON_FILL), t);
        let line_id = part(&id, "line");
        crate::seen::note_colour(&line_id, line);
        let enabled = !first.disabled;

        let shape = toggle.shape();
        let measure = canvas(
            move |bounds, window, _| {
                // What opens was sized before this was drawn: again, if the shape has changed.
                if shape.replace(bounds.size) != bounds.size && open {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        div()
            .id(part(&id, "split"))
            .relative()
            .flex()
            .flex_none()
            .child(
                div()
                    .flex()
                    .on_key_down(move |event, window, cx| {
                        let key = &event.keystroke;
                        if !open && enabled && key.key == "down" && !key.modifiers.modified() {
                            cx.stop_propagation();
                            toggle.call(window, cx);
                        }
                    })
                    .child(first),
            )
            .child(
                div()
                    .id(line_id)
                    .flex_none()
                    .w(look().border)
                    .bg(line)
                    .test_support(),
            )
            .child(arrow)
            .child(measure)
            .test_support()
    }
}
