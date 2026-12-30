//! `NumberField`: a number with its unit, between a button that takes a step away and one that
//! adds one. Held, a button repeats. In the field, the up and down arrows step (Shift: ten
//! steps), and so does the wheel, once the field has the focus or the pointer has rested on it for
//! [`TOOLTIP`]; the page behind then stays put. A wheel that only passes over it scrolls the page.
//!
//! Typing is free and checked on Enter or as the focus leaves: a comma is read as a point, the
//! number is held within its limits and rounded to its decimals, and what is no number gives way
//! to the value. Escape gives back the value too. The unit is shown beside the number and is not
//! part of what is typed. Put it in a [`Field`](crate::Field), which draws its label.
//!
//! The value is the application's, told of each change by
//! [`on_change`](NumberField::on_change): [`NumberChange::Changing`] while a button, a key or the
//! wheel is still at it, then one [`NumberChange::Done`] with where it ended (the release, or a
//! moment without the wheel). A number typed is only ever `Done`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::accesskit::ActionData;
use gpui_kit::base::actions::{SelectDown, SelectUp};
use gpui_kit::base::input::{Escape, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::{
    AccessibleAction, AnyElement, App, AppContext as _, Context, DispatchPhase, ElementId, Entity,
    Focusable, HitboxBehavior, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent,
    ParentElement, RenderOnce, Role, ScrollDelta, ScrollEvent, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, TestSupportExt, TextAlign, Window,
    canvas, div, px,
};

use crate::a11y::{Says as _, asked_where_placed, text_input};
use crate::color::mix;
use crate::field::follow_theme;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{fade, hoverable, pressable};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{HOVER, TOOLTIP};
use crate::theme::palette;
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _};

/// How long a button is held before it repeats, and how often it then does.
const HELD: Duration = Duration::from_millis(400);
const REPEAT: Duration = Duration::from_millis(75);
/// A moment without the wheel ends what it was changing.
const WHEEL_DONE: Duration = Duration::from_millis(300);
/// How far a trackpad goes for one step.
const WHEEL_STEP: f32 = 20.;
/// The most decimals taken from a step.
const MAX_DECIMALS: usize = 10;

/// A change of the number, with the value it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberChange {
    /// A step of something that goes on: a button held, an arrow held, the wheel.
    Changing(f64),
    /// Where it ended: what to keep, to save or to undo to.
    Done(f64),
}

impl NumberChange {
    pub fn value(self) -> f64 {
        match self {
            Self::Changing(value) | Self::Done(value) => value,
        }
    }
}

type OnChange = Rc<dyn Fn(NumberChange, &mut Window, &mut App) + 'static>;

/// The limits of a number and how it moves and reads.
#[derive(Clone, Copy)]
pub(crate) struct Scale {
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
    pub(crate) decimals: usize,
}

impl Scale {
    /// `value` rounded to the decimals and held within the limits.
    pub(crate) fn fit(&self, value: f64) -> f64 {
        let by = 10f64.powi(self.decimals as i32);
        let rounded = (value * by).round() / by;
        let value = if rounded.is_finite() { rounded } else { value };
        value.max(self.min).min(self.max)
    }

    pub(crate) fn text(&self, value: f64) -> String {
        // Never "-0".
        let value = if value == 0.0 { 0.0 } else { value };
        format!("{value:.*}", self.decimals)
    }
}

/// A number typed: a comma is a point.
pub(crate) fn read(text: &str) -> Option<f64> {
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    number.is_finite().then_some(number)
}

pub(crate) fn decimals_of(step: f64) -> usize {
    let text = format!("{step}");
    let decimals = text.split_once('.').map_or(0, |(_, after)| after.len());
    decimals.min(MAX_DECIMALS)
}

#[derive(IntoElement)]
pub struct NumberField {
    id: ElementId,
    label: SharedString,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    decimals: Option<usize>,
    unit: Option<SharedString>,
    disabled: bool,
    on_change: Option<OnChange>,
}

impl NumberField {
    /// The field `id` showing `value`, its buttons `<id>-decrease` and `<id>-increase`, its text
    /// `<id>-text` and its unit `<id>-unit`. `label` is the accessible name: the label a person
    /// reads is the [`Field`](crate::Field)'s around it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.,
            decimals: None,
            unit: None,
            disabled: false,
            on_change: None,
        }
    }

    /// The least it can be.
    pub fn min(mut self, min: f64) -> Self {
        self.min = min;
        self
    }

    /// The most it can be.
    pub fn max(mut self, max: f64) -> Self {
        self.max = max;
        self
    }

    /// What a button, an arrow or a notch of the wheel adds or takes away (1 unless told).
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// The decimals shown and kept: the step's unless told.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// Shown after the number, never typed ("ms", "%").
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Faded, and nothing changes it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, f: impl Fn(NumberChange, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// What the field remembers between frames.
struct State {
    input: Entity<InputState>,
    /// The text the field put in the input: another one was typed and is not checked yet.
    shown: SharedString,
    value: f64,
    scale: Scale,
    disabled: bool,
    on_change: Option<OnChange>,
    /// A `Changing` was said and its `Done` is still to come.
    going: bool,
    repeat: Option<Task<()>>,
    wheel: Option<Task<()>>,
    /// How far a trackpad has gone towards its next step.
    pixels: f32,
    /// Since when the pointer has been over the field, the wheel not passing through.
    over: Option<Instant>,
    _input: Subscription,
}

impl State {
    fn new(scale: Scale, value: f64, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shown = SharedString::from(scale.text(value));
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).default_value(shown.clone());
            follow_theme(&mut input, cx);
            input.set_text_align(TextAlign::Right, cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |state, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    state.commit(window, cx);
                    state.end(window, cx);
                }
                InputEvent::Blur => {
                    state.commit(window, cx);
                    state.end(window, cx);
                    cx.notify();
                }
                InputEvent::Focus => cx.notify(),
                InputEvent::Change => {}
            },
        );
        // The state goes with the field: one no longer drawn ends what was going on.
        cx.on_release_in(window, |state, window, cx| state.end(window, cx))
            .detach();
        Self {
            input,
            shown,
            value,
            scale,
            disabled: false,
            on_change: None,
            going: false,
            repeat: None,
            wheel: None,
            pixels: 0.,
            over: None,
            _input: subscription,
        }
    }

    fn typed(&self, cx: &App) -> bool {
        self.input.read(cx).value() != self.shown
    }

    /// Puts the value's text in the input, over whatever it holds.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = self.scale.text(self.value).into();
        if self.input.read(cx).value() != self.shown {
            let text = self.shown.clone();
            self.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    fn tell(&self, change: NumberChange, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = self.on_change.clone() {
            on_change(change, window, cx);
        }
    }

    /// The number `to` as the field's own, said as done if it is another.
    fn set(&mut self, to: f64, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.scale.fit(to);
        let changed = to != self.value;
        self.value = to;
        self.show(window, cx);
        cx.notify();
        if changed {
            self.tell(NumberChange::Done(to), window, cx);
        }
    }

    /// Checks what was typed, if anything was.
    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.typed(cx) {
            return;
        }
        match read(&self.input.read(cx).value()) {
            Some(number) if !self.disabled => self.set(number, window, cx),
            _ => self.show(window, cx),
        }
    }

    /// `steps` steps up (down when negative). Whether the value moved.
    fn step(&mut self, steps: f64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.disabled {
            return false;
        }
        self.commit(window, cx);
        let to = self.scale.fit(self.value + steps * self.scale.step);
        // One out of its limits is not brought back by a step the other way.
        if (steps > 0. && to <= self.value) || (steps < 0. && to >= self.value) {
            return false;
        }
        self.value = to;
        self.going = true;
        self.show(window, cx);
        cx.notify();
        self.tell(NumberChange::Changing(to), window, cx);
        true
    }

    /// What was changing is done.
    fn end(&mut self, window: &mut Window, cx: &mut App) {
        self.repeat = None;
        self.wheel = None;
        if std::mem::take(&mut self.going) {
            self.tell(NumberChange::Done(self.value), window, cx);
        }
    }

    /// A button goes down: a step, and more while it is held.
    fn hold(&mut self, steps: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.end(window, cx);
        if !self.step(steps, window, cx) {
            return;
        }
        self.repeat = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(HELD).await;
            while this
                .update_in(cx, |state, window, cx| state.step(steps, window, cx))
                .unwrap_or(false)
            {
                cx.background_executor().timer(REPEAT).await;
            }
        }));
    }

    /// The wheel over the field. Whether it was the field's.
    fn wheel(&mut self, delta: ScrollDelta, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.disabled {
            return false;
        }
        let now = cx.background_executor().now();
        let focused = self.input.focus_handle(cx).contains_focused(window, cx);
        let rested = self
            .over
            .is_some_and(|since| now.saturating_duration_since(since) >= TOOLTIP);
        if !focused && !rested {
            // Passing through: it has to rest again.
            self.over = Some(now);
            return false;
        }
        let steps = match delta {
            ScrollDelta::Lines(lines) if lines.y != 0. => lines.y.signum(),
            ScrollDelta::Pixels(pixels) if pixels.y != px(0.) => {
                self.pixels += f32::from(pixels.y);
                let steps = (self.pixels / WHEEL_STEP).trunc();
                self.pixels -= steps * WHEEL_STEP;
                steps
            }
            _ => return false,
        };
        if steps != 0. {
            self.step(f64::from(steps), window, cx);
        }
        self.wheel = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(WHEEL_DONE).await;
            this.update_in(cx, |state, window, cx| state.end(window, cx))
                .ok();
        }));
        true
    }
}

/// One of the two buttons. It is no stop of the Tab key (the arrows do its work) and a press
/// leaves the focus where it was.
fn button(
    id: ElementId,
    name: SharedString,
    steps: f64,
    inert: bool,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let p = palette(cx);
    let glyph = if steps < 0. { Icon::Minus } else { Icon::Plus };
    let side = look().sizes.icon_button;
    let gone = fade(part(&id, "inert"), inert, HOVER, window, cx);
    let (down, up, out, asked) = (state.clone(), state.clone(), state.clone(), state.clone());
    let mut button = div()
        .id(id)
        .named(Role::Button, name)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(side)
        .opacity(1.0 - 0.65 * gone)
        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
            up.update(cx, |state, cx| state.end(window, cx));
        })
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            out.update(cx, |state, cx| state.end(window, cx));
        });
    if inert {
        button = button.idle(true);
    } else {
        button = button
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                down.update(cx, |state, cx| state.hold(steps, window, cx));
            })
            .asked(window, AccessibleAction::Click, move |window, cx| {
                asked.update(cx, |state, cx| {
                    state.step(steps, window, cx);
                    state.end(window, cx);
                });
            });
    }
    pressable(button, move |d, hover, pressed| {
        let lit = if inert { 0.0 } else { hover.max(pressed) };
        d.surface(Surface::new(Round::Small.or(px(6.))).fill(p.hover.opacity(lit)))
            .child(
                icon(glyph)
                    .size(px(13.))
                    .text_color(mix(p.mute, p.text, lit)),
            )
    })
}

impl RenderOnce for NumberField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let step = if self.step.is_finite() && self.step > 0. {
            self.step
        } else {
            1.
        };
        let scale = Scale {
            min: self.min,
            max: self.max,
            step,
            decimals: self.decimals.unwrap_or_else(|| decimals_of(step)),
        };
        let value = self.value;
        let state = window.use_keyed_state(part(&self.id, "number"), cx, |window, cx| {
            State::new(scale, value, window, cx)
        });
        let disabled = self.disabled;
        let on_change = self.on_change;
        state.update(cx, |state, cx| {
            state.scale = scale;
            state.on_change = on_change;
            state.disabled = disabled;
            // The application's value, and the text of it unless one is being typed over it.
            let moved = state.value != value;
            state.value = value;
            if moved || !state.typed(cx) {
                state.show(window, cx);
            }
        });
        let input = state.read(cx).input.clone();
        if input.read(cx).presentation().is_disabled() != disabled {
            input.update(cx, |input, cx| input.set_disabled(disabled, cx));
        }
        let focused = input.focus_handle(cx).contains_focused(window, cx);
        let ring = fade(part(&self.id, "focus"), focused, HOVER, window, cx);
        let faded = fade(part(&self.id, "disabled"), disabled, HOVER, window, cx);
        let buttons = [
            ("decrease", "Decrease", -1., value <= scale.min),
            ("increase", "Increase", 1., value >= scale.max),
        ]
        .map(|(name, words, steps, ended)| {
            button(
                part(&self.id, name),
                format!("{words} {}", self.label).into(),
                steps,
                disabled || ended,
                &state,
                window,
                cx,
            )
            .into_any_element()
        });
        let [decrease, increase] = buttons;
        let text = text_input(
            div()
                .id(part(&self.id, "text"))
                .test_support()
                .flex_1()
                .min_w_0(),
            &input,
            self.label.clone(),
            window,
            cx,
        )
        .child(Input::new(&input));
        let unit = self.unit.clone().map(|unit| {
            div()
                .id(part(&self.id, "unit"))
                .says(unit.clone())
                .flex_none()
                .pl(px(4.))
                .pr(px(4.))
                .text_color(p.faint)
                .child(unit)
                .test_support()
        });
        // The wheel is taken on the way down, before what is behind hears of it.
        let wheel = {
            let state = state.clone();
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let (scrolled, over) = (state.clone(), state);
                    let under = hitbox.clone();
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        if !under.should_handle_scroll(window) {
                            scrolled.update(cx, |state, _| state.over = None);
                            return;
                        }
                        let delta = event.delta;
                        if scrolled.update(cx, |state, cx| state.wheel(delta, window, cx)) {
                            cx.stop_propagation();
                        }
                    });
                    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let now = cx.background_executor().now();
                        let on = hitbox.is_hovered(window);
                        over.update(cx, |state, _| {
                            state.over = on.then(|| state.over.unwrap_or(now));
                        });
                    });
                },
            )
            .absolute()
            .size_full()
        };
        let spoken: SharedString = match &self.unit {
            Some(unit) => format!("{} ({unit})", self.label).into(),
            None => self.label.clone(),
        };
        let (min, max) = (scale.min, scale.max);
        let (up, down, ten_up, ten_down) =
            (state.clone(), state.clone(), state.clone(), state.clone());
        let (released, escaped) = (state.clone(), state.clone());
        let sizes = look().sizes;
        let mut frame = div()
            .id(self.id.clone())
            .named(Role::SpinButton, spoken)
            .aria_numeric_value(value)
            .aria_numeric_value_step(step)
            .relative()
            .w_full()
            .h(sizes.field)
            .px(px(3.))
            .flex()
            .items_center()
            .text_in(FontRole::Ui, 13.)
            .text_color(p.text)
            .opacity(1.0 - 0.65 * faded)
            .capture_action(move |_: &MoveUp, window, cx| {
                cx.stop_propagation();
                up.update(cx, |state, cx| state.step(1., window, cx));
            })
            .capture_action(move |_: &MoveDown, window, cx| {
                cx.stop_propagation();
                down.update(cx, |state, cx| state.step(-1., window, cx));
            })
            .capture_action(move |_: &SelectUp, window, cx| {
                cx.stop_propagation();
                ten_up.update(cx, |state, cx| state.step(10., window, cx));
            })
            .capture_action(move |_: &SelectDown, window, cx| {
                cx.stop_propagation();
                ten_down.update(cx, |state, cx| state.step(-10., window, cx));
            })
            .capture_action(move |_: &Escape, window, cx| {
                // With nothing typed, Escape is the dialog's around the field.
                if escaped.read(cx).typed(cx) {
                    cx.stop_propagation();
                    escaped.update(cx, |state, cx| state.show(window, cx));
                }
            })
            .on_key_up(move |event, window, cx| {
                if matches!(event.keystroke.key.as_str(), "up" | "down") {
                    released.update(cx, |state, cx| state.end(window, cx));
                }
            });
        if min.is_finite() {
            frame = frame.aria_min_numeric_value(min);
        }
        if max.is_finite() {
            frame = frame.aria_max_numeric_value(max);
        }
        if !disabled {
            for (action, steps) in [
                (AccessibleAction::Increment, 1.),
                (AccessibleAction::Decrement, -1.),
            ] {
                let state = state.clone();
                frame = frame.asked(window, action, move |window, cx| {
                    state.update(cx, |state, cx| {
                        state.step(steps, window, cx);
                        state.end(window, cx);
                    });
                });
            }
            let state = state.clone();
            frame = asked_where_placed(
                frame,
                window,
                AccessibleAction::SetValue,
                move |data, window, cx| {
                    let number = match data {
                        Some(ActionData::NumericValue(number)) => Some(*number),
                        Some(ActionData::Value(text)) => read(text),
                        _ => None,
                    };
                    if let Some(number) = number {
                        state.update(cx, |state, cx| state.set(number, window, cx));
                    }
                },
            );
        } else {
            frame = frame.noting(|node| node.set_disabled());
        }
        // The parts go in after the surface, whose border the hover paints.
        let content: Vec<AnyElement> =
            [wheel.into_any_element(), decrease, text.into_any_element()]
                .into_iter()
                .chain(unit.map(IntoElement::into_any_element))
                .chain([increase])
                .collect();
        let ring_id = part(&self.id, "ring");
        hoverable(frame, move |d, hover| {
            let on = if disabled { 0.0 } else { hover.max(ring) };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_with_a_point_or_a_comma_and_nothing_else_is() {
        assert_eq!(read(" 1,5 "), Some(1.5));
        assert_eq!(read("-2.25"), Some(-2.25));
        for not in ["", "-", "12 ms", "1,2,3", "inf", "NaN"] {
            assert_eq!(read(not), None, "{not}");
        }
    }

    #[test]
    fn a_number_is_rounded_to_its_decimals_and_held_within_its_limits() {
        let scale = Scale {
            min: 0.,
            max: 1.,
            step: 0.1,
            decimals: decimals_of(0.1),
        };
        assert_eq!(scale.fit(0.1 + 0.2), 0.3);
        assert_eq!(scale.fit(7.), 1.);
        assert_eq!(scale.fit(-7.), 0.);
        assert_eq!(scale.text(-0.0), "0.0");
        assert_eq!(decimals_of(5.), 0);
        assert_eq!(decimals_of(0.25), 2);
    }
}
