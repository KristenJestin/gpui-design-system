//! `Stepper`: a whole number chosen between a "-" and a "+", never typed. Each button is off at its
//! limit, fading over [`HOVER`], and the number keeps the width of its widest writing: the "+" stays
//! under the pointer while the number grows. A number that is typed, held or has decimals is a
//! [`NumberField`](crate::NumberField)'s; one among other choices is a
//! [`Segmented`](crate::Segmented)'s ([`number`](crate::Segmented::number)).
//!
//! It is one stop of the Tab key: the up and right arrows add a step, the down and left ones take one
//! away, Home and End go to the limits. Put it in a [`Field`](crate::Field), which draws its label.
//!
//! Its parts, for a test: the control `<id>`, its buttons `<id>-less` and `<id>-more`, its number
//! `<id>-value`.

use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui_kit::{
    AccessibleAction, AnyElement, App, ElementId, Font, FontWeight, Hsla, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, TextRun, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::FOCUS_GAP;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{fade, focus_ring, pressable};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::HOVER;
use crate::reveal::changed;
use crate::theme::{palette, radius};
use crate::tokens::{Round, hover_over, label_weight};
use crate::typography::{FontRole, Type as _, control_font, drawn, tabular};

type OnChange = Rc<dyn Fn(i64, &mut Window, &mut App) + 'static>;
type Written = Rc<dyn Fn(i64) -> SharedString + 'static>;

/// The size of the number.
const TEXT: f32 = 13.;
/// The space on each side of the number, and around the buttons.
const BESIDE: f32 = 6.;
const INSET: f32 = 3.;
/// How much of its opacity a button at its limit loses.
const OFF: f32 = 0.65;

#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    label: SharedString,
    value: i64,
    limits: RangeInclusive<i64>,
    step: i64,
    written: Written,
    on_change: Option<OnChange>,
}

impl Stepper {
    /// The stepper `id` showing `value`, which its buttons and its keys keep within `limits`.
    /// `label` is its accessible name: the label a person reads is the [`Field`](crate::Field)'s
    /// around it.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: i64,
        limits: RangeInclusive<i64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            limits,
            step: 1,
            written: Rc::new(|value| value.to_string().into()),
            on_change: None,
        }
    }

    /// What a button or an arrow adds or takes away: 1 unless told. The last step stops at the limit.
    pub fn step(mut self, step: i64) -> Self {
        self.step = step.max(1);
        self
    }

    /// How a value is written ("80 %", "3 copies"): as a number unless told.
    pub fn written<W: Into<SharedString>>(mut self, f: impl Fn(i64) -> W + 'static) -> Self {
        self.written = Rc::new(move |value| f(value).into());
        self
    }

    /// Told of the number a button or a key asks for, never the one it is. The value is the
    /// application's.
    pub fn on_change(mut self, f: impl Fn(i64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// Where `steps` steps of `step` lead from `value` within `limits`; none when nothing is left that
/// way. A value out of its limits is not brought back by a step the other way.
pub(crate) fn stepped(
    value: i64,
    steps: i64,
    step: i64,
    limits: &RangeInclusive<i64>,
) -> Option<i64> {
    let to = value
        .saturating_add(step.saturating_mul(steps))
        .min(*limits.end())
        .max(*limits.start());
    ((steps > 0 && to > value) || (steps < 0 && to < value)).then_some(to)
}

/// The width of the widest of `texts` set as a control's words of `size` px.
pub(crate) fn widest(
    texts: impl IntoIterator<Item = SharedString>,
    size: f32,
    weight: FontWeight,
    window: &Window,
) -> f32 {
    let font = Font {
        weight,
        features: tabular(),
        ..control_font()
    };
    let size = px(drawn(FontRole::Control, size));
    texts
        .into_iter()
        .map(|text| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(text, size, &[run], None);
            f32::from(line.width).ceil()
        })
        .fold(0., f32::max)
}

/// How a [`step_button`] is drawn: `side` px wide and high, its icon's colour at rest and lit, and
/// its fill's once lit.
#[derive(Clone, Copy)]
pub(crate) struct StepFace {
    pub side: f32,
    pub rest: Hsla,
    pub lit: Hsla,
    pub fill: Hsla,
}

/// The "-" or the "+" (`glyph`) beside a number; off without an `act`. It is no stop of the Tab
/// key: the arrows of what holds it do its work.
pub(crate) fn step_button(
    id: ElementId,
    name: SharedString,
    glyph: Icon,
    face: StepFace,
    act: Option<impl Fn(&mut Window, &mut App) + 'static>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let off = act.is_none();
    let gone = fade(part(&id, "off"), off, HOVER, window, cx);
    crate::seen::note(&part(&id, "off"), gone);
    let hover_id = part(&id, "hover");
    let mut button = div()
        .id(id)
        .named(Role::Button, name)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(face.side))
        .opacity(1.0 - OFF * gone);
    button = match act {
        Some(act) => button
            .cursor_pointer()
            .clicked(window, move |_, window, cx| act(window, cx)),
        None => button.idle(true),
    };
    pressable(button, move |d, hover, pressed| {
        // The light under the pointer leaves with it, as the button goes off.
        let lit = hover.max(pressed) * (1.0 - gone);
        crate::seen::note(&hover_id, lit);
        d.surface(Surface::new(Round::Small.or(px(6.))).fill(face.fill.opacity(lit)))
            .child(
                icon(glyph)
                    .size(px(13.))
                    .text_color(mix(face.rest, face.lit, lit)),
            )
    })
    .into_any_element()
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let look = look();
        let (value, step, limits) = (self.value, self.step, self.limits);
        let text = (self.written)(value);
        let ends = [*limits.start(), *limits.end()].map(|end| (self.written)(end));
        let room = widest(
            ends.into_iter().chain([text.clone()]),
            TEXT,
            label_weight(),
            window,
        ) + 2. * BESIDE;
        let on_change = self.on_change;
        // What goes to a number, unless it is the one there is.
        let go = move |to: Option<i64>| {
            let to = to.filter(|to| *to != value)?;
            let on_change = on_change.clone()?;
            Some(move |window: &mut Window, cx: &mut App| on_change(to, window, cx))
        };
        let by = |steps: i64| stepped(value, steps, step, &limits);
        let side = f32::from(look.sizes.icon_button);
        let face = StepFace {
            side,
            rest: p.mute,
            lit: p.text,
            fill: hover_over(&p),
        };
        let less = step_button(
            part(&self.id, "less"),
            format!("Decrease {}", self.label).into(),
            Icon::Minus,
            face,
            go(by(-1)),
            window,
            cx,
        );
        let more = step_button(
            part(&self.id, "more"),
            format!("Increase {}", self.label).into(),
            Icon::Plus,
            face,
            go(by(1)),
            window,
            cx,
        );
        let value_id = part(&self.id, "value");
        let fading = changed(&value_id, &text, window, cx);
        crate::seen::note(&value_id, fading);
        let number = div()
            .id(value_id)
            .says_again(text.clone())
            .flex_none()
            .w(px(room))
            .flex()
            .justify_center()
            .whitespace_nowrap()
            .opacity(fading)
            .child(text.clone())
            .test_support();
        let focus = window
            .use_keyed_state(part(&self.id, "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(true);
        let (ring, ink) = focus_ring(&self.id, &focus, window, cx);
        let (first, last) = (*limits.start(), *limits.end());
        let (up, down) = (by(1), by(-1));
        let keys = go.clone();
        let mut control = div()
            .id(self.id.clone())
            .named(Role::SpinButton, self.label.clone())
            .aria_value(text)
            .aria_numeric_value(value as f64)
            .aria_numeric_value_step(step as f64)
            .aria_min_numeric_value(first as f64)
            .aria_max_numeric_value(last as f64)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            // Its own width whatever it is in: a column would stretch it.
            .w(px(room + 2. * (side + INSET) + 2. * f32::from(look.border)))
            .h(look.sizes.field)
            .px(px(INSET))
            .surface(
                Surface::new(Round::Control.or(radius::BUTTON))
                    .fill(p.field)
                    .line(p.field_line),
            )
            .text_color(p.text)
            .control_text()
            .text_in(FontRole::Control, TEXT)
            .medium()
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let to = match event.keystroke.key.as_str() {
                    "up" | "right" => up,
                    "down" | "left" => down,
                    "home" => Some(first),
                    "end" => Some(last),
                    _ => return,
                };
                cx.stop_propagation();
                if let Some(act) = keys(to) {
                    act(window, cx);
                }
            })
            .child(less)
            .child(number)
            .child(more)
            .children(crate::follow::stop(focus.is_focused(window)));
        for (action, to) in [
            (AccessibleAction::Increment, up),
            (AccessibleAction::Decrement, down),
        ] {
            if let Some(act) = go(to) {
                control = control.asked(window, action, act);
            }
        }
        if ring > 0.0 {
            control = control.child(
                div().absolute().inset(px(-FOCUS_GAP)).surface(
                    Surface::new(Round::Control.or(radius::BUTTON).grown(FOCUS_GAP))
                        .ring(ink.opacity(ring)),
                ),
            );
        }
        control
            .test_support()
            // After `test_support`, which tells a test only of a focus given from there on.
            .track_focus(&focus)
    }
}

#[cfg(test)]
mod tests {
    use super::stepped;

    #[test]
    fn a_step_stops_at_the_limits() {
        let limits = 1..=10;
        assert_eq!(stepped(5, 1, 1, &limits), Some(6));
        assert_eq!(stepped(8, 1, 5, &limits), Some(10), "the last one is cut");
        assert_eq!(stepped(10, 1, 1, &limits), None);
        assert_eq!(stepped(1, -1, 1, &limits), None);
        assert_eq!(stepped(12, 1, 1, &limits), None, "never further out");
        assert_eq!(stepped(12, -1, 1, &limits), Some(10));
        assert_eq!(stepped(i64::MAX, 1, 1, &(0..=i64::MAX)), None);
    }
}
