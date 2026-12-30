//! `Slider`: a value in a range, moved by a step, on a line with the value written beside it.
//!
//! A press anywhere on the line, over the whole height of its row, takes the value there and goes
//! on as a drag, which is followed everywhere, outside of the window too. The wheel changes
//! nothing: it scrolls what is around. The line is one stop of the Tab key: the arrows move by a
//! step (Shift: ten), Page Up and Page Down by ten, Home and End go to the ends, and Enter opens
//! the value to be typed, as a click on it does. There Enter or leaving the field takes what was
//! typed (a comma is read as a point, the number is held within the range and rounded to the
//! decimals of the step) and Escape leaves it; what is no number changes nothing.
//!
//! The value is the application's, told of each change by [`on_change`](Slider::on_change):
//! [`NumberChange::Changing`] while the line is dragged or a key is held, then one
//! [`NumberChange::Done`] with where it ended: the release of the pointer, or of the key (so a key
//! that repeats is one change, and a key pressed twice is two). A number typed is only ever
//! `Done`.
//!
//! [`mark`](Slider::mark) puts a notch at a value, on which a drag stops while the pointer is a few
//! pixels from it; keys and typing go past it. [`mixed`](Slider::mixed) is for several things that
//! do not agree: there is no knob, a word says it, and any change gives one value, even the one
//! the slider was given.
//!
//! A value the hand did not drag (a key, typing, the application's own change) is reached over
//! [`PANEL`], or at once with reduced motion; a drag is followed at once, and so is a value that
//! goes by itself, which is [`driven`](Slider::driven). Put it in a [`Field`](crate::Field) for a
//! label that is read on screen.

use std::cell::Cell;
use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui_kit::accesskit::ActionData;
use gpui_kit::base::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::{
    AccessibleAction, AnyElement, App, AppContext as _, Bounds, Context, DispatchPhase, ElementId,
    Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Orientation, ParentElement, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Subscription, TestSupportExt,
    TextAlign, TextRun, Window, canvas, deferred, div, px, relative,
};

use crate::a11y::{Says as _, asked_where_placed, text_input};
use crate::color::{mix, readable};
use crate::field::follow_theme;
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::layer;
use crate::look::{Radius, Shaped as _, Surface};
use crate::motion::{HOVER, Motion, PANEL};
use crate::number_field::{NumberChange, Scale, decimals_of, read};
use crate::theme::{Palette, palette};
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _, drawn, mono_font, room};

/// The row, which takes the press, and the value beside the line.
const ROW: f32 = 26.;
const VALUE: f32 = 24.;
const VALUE_TEXT: f32 = 11.5;
/// The least width of the value: the line keeps its length while the digits change.
const VALUE_WIDTH: f32 = 52.;
const VALUE_PADDING: f32 = 5.;
const LINE: f32 = 4.;
const KNOB: f32 = 12.;
/// How much larger the knob is under the pointer or in the hand.
const GROWN: f32 = 0.2;
const NOTCH: f32 = 2.;
/// How near the mark, in pixels, a drag stops on it.
const PULL: f32 = 4.;
/// What Shift, Page Up and Page Down move by, in steps.
const LARGE: f64 = 10.;
/// The least the line without its fill stands out from a card.
const LINE_CONTRAST: f32 = 1.5;

type OnChange = Rc<dyn Fn(NumberChange, &mut Window, &mut App) + 'static>;
type Format = Rc<dyn Fn(f64) -> SharedString>;
type Read = Rc<dyn Fn(&str) -> Option<f64>>;

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: f64,
    range: RangeInclusive<f64>,
    step: f64,
    mark: Option<f64>,
    written: Option<(Format, Read)>,
    mixed: Option<SharedString>,
    disabled: bool,
    driven: bool,
    on_change: Option<OnChange>,
}

impl Slider {
    /// The slider `id` at `value` within `range`: its line `<id>-track` with `<id>-knob` and
    /// `<id>-notch` on it, and its value `<id>-value`, typed in `<id>-text`. `label` is what an
    /// accessibility client calls it. It takes the width it is given.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f64,
        range: RangeInclusive<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            range,
            step: 1.,
            mark: None,
            written: None,
            mixed: None,
            disabled: false,
            driven: false,
            on_change: None,
        }
    }

    /// What an arrow adds or takes away, and what a drag moves by from the least (1 unless told).
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// A notch at `mark` (the value it started from), on which a drag stops lightly.
    pub fn mark(mut self, mark: f64) -> Self {
        self.mark = Some(mark);
        self
    }

    /// How the value is written (`36 %` for 0.36) and how what is typed is read back, its commas
    /// already points; `None` from `read` refuses it. Unless told, the number with the decimals of
    /// the step.
    pub fn written<S: Into<SharedString>>(
        mut self,
        format: impl Fn(f64) -> S + 'static,
        read: impl Fn(&str) -> Option<f64> + 'static,
    ) -> Self {
        self.written = Some((
            Rc::new(move |value| -> SharedString { format(value).into() }),
            Rc::new(read),
        ));
        self
    }

    /// Several things that do not agree, said by `word`. The value is then where the keys start.
    pub fn mixed(mut self, word: impl Into<SharedString>) -> Self {
        self.mixed = Some(word.into());
        self
    }

    /// Faded, and nothing changes it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The value goes by itself, given anew at each frame, as the time of what is played: the knob
    /// is where the value is, and glides to none of them.
    pub fn driven(mut self, driven: bool) -> Self {
        self.driven = driven;
        self
    }

    pub fn on_change(mut self, f: impl Fn(NumberChange, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// How far along the range `value` is, from 0 to 1.
fn share(scale: &Scale, value: f64) -> f32 {
    let span = scale.max - scale.min;
    if span > 0. {
        ((value - scale.min) / span).clamp(0., 1.) as f32
    } else {
        0.
    }
}

/// The line without its fill and the notch, in the palette `p`.
fn inks(p: &Palette) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (readable(p.line2, p.card, LINE_CONTRAST), p.faint)
}

/// What the slider remembers between frames.
struct State {
    focus: FocusHandle,
    input: Entity<InputState>,
    /// The value the application gave last, or the one asked since.
    value: f64,
    mixed: bool,
    disabled: bool,
    scale: Scale,
    mark: Option<f64>,
    format: Format,
    read: Read,
    on_change: Option<OnChange>,
    /// Where the knob is drawn, along the line, on its way to where the value is.
    at: Motion,
    /// The pointer holds the line; what it asked for since, if anything.
    drag: Option<Option<f64>>,
    /// What a key held asked for, its `Done` still to come.
    going: Option<f64>,
    editing: bool,
    /// The text put in the field: unchanged, nothing was typed.
    shown: SharedString,
    /// Where the line is in the window.
    frame: Rc<Cell<Bounds<Pixels>>>,
    _input: Subscription,
}

/// How the field of the value is left.
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Enter,
    Blur,
    Escape,
}

impl State {
    fn new(scale: Scale, value: f64, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input.set_text_align(TextAlign::Right, cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |state, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => state.leave(Leave::Enter, window, cx),
                InputEvent::Blur => state.leave(Leave::Blur, window, cx),
                InputEvent::Focus | InputEvent::Change => {}
            },
        );
        // The state goes with the slider: one no longer drawn ends what was going on.
        cx.on_release_in(window, |state, window, cx| {
            state.end(window, cx);
            if let Some(value) = state.drag.take().flatten() {
                state.tell(NumberChange::Done(value), window, cx);
            }
        })
        .detach();
        Self {
            focus: cx.focus_handle(),
            input,
            value,
            mixed: false,
            disabled: false,
            scale,
            mark: None,
            format: Rc::new(|_: f64| SharedString::default()),
            read: Rc::new(read),
            on_change: None,
            at: Motion::settled(share(&scale, value)),
            drag: None,
            going: None,
            editing: false,
            shown: SharedString::default(),
            frame: Rc::default(),
            _input: subscription,
        }
    }

    fn tell(&self, change: NumberChange, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = self.on_change.clone() {
            on_change(change, window, cx);
        }
    }

    /// Takes `to` as the value, the knob gliding to it. Whether it is another one (any is while
    /// mixed).
    fn take_value(&mut self, to: f64, cx: &mut Context<Self>) -> bool {
        if to == self.value && !self.mixed {
            return false;
        }
        let at = share(&self.scale, to);
        if self.mixed {
            self.at = Motion::settled(at);
        } else {
            let now = cx.background_executor().now();
            let reduce = cx.reduce_motion();
            self.at.animate(at, PANEL, now, reduce);
        }
        self.value = to;
        self.mixed = false;
        cx.notify();
        true
    }

    /// A value typed, or set by a client: done at once.
    fn set(&mut self, to: f64, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.scale.fit(to);
        if !self.disabled && self.take_value(to, cx) {
            self.tell(NumberChange::Done(to), window, cx);
        }
    }

    /// A step of a key: its `Done` comes as the key is let go.
    fn step(&mut self, to: f64, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.scale.fit(to);
        if self.take_value(to, cx) {
            self.going = Some(to);
            self.tell(NumberChange::Changing(to), window, cx);
        }
    }

    /// The keys are let go.
    fn end(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(value) = self.going.take() {
            self.tell(NumberChange::Done(value), window, cx);
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let modifiers = event.keystroke.modifiers;
        if self.drag.is_some() || modifiers.control || modifiers.alt || modifiers.platform {
            return false;
        }
        let steps = if modifiers.shift { LARGE } else { 1. };
        let by = |steps: f64| self.value + steps * self.scale.step;
        let to = match event.keystroke.key.as_str() {
            "right" | "up" => by(steps),
            "left" | "down" => by(-steps),
            "pageup" => by(LARGE),
            "pagedown" => by(-LARGE),
            "home" => self.scale.min,
            "end" => self.scale.max,
            "enter" => {
                self.edit(window, cx);
                return true;
            }
            _ => return false,
        };
        self.step(to, window, cx);
        true
    }

    /// The value under a pointer at `x`, unless the line has no length.
    fn under(&self, x: Pixels) -> Option<f64> {
        let line = self.frame.get();
        let length = f32::from(line.size.width) - KNOB;
        if length <= 0. {
            return None;
        }
        let from = f32::from(x - line.left()) - KNOB / 2.;
        if let Some(mark) = self.mark
            && (from - share(&self.scale, mark) * length).abs() <= PULL
        {
            return Some(mark);
        }
        let along = f64::from(from / length);
        let Scale { min, max, step, .. } = self.scale;
        Some(if along <= 0. {
            min
        } else if along >= 1. {
            max
        } else {
            let steps = (along * (max - min) / step).round();
            self.scale.fit(min + steps * step)
        })
    }

    /// The hand is at `x`: the knob goes with it.
    fn follow(&mut self, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(asked), Some(to)) = (self.drag, self.under(x)) else {
            return;
        };
        let last = asked.unwrap_or(self.value);
        // Until something was asked, a mixed slider takes any value, its own too.
        if to == last && (asked.is_some() || !self.mixed) {
            return;
        }
        self.drag = Some(Some(to));
        self.value = to;
        self.mixed = false;
        self.at = Motion::settled(share(&self.scale, to));
        cx.notify();
        self.tell(NumberChange::Changing(to), window, cx);
    }

    fn take(&mut self, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(Leave::Blur, window, cx);
        self.end(window, cx);
        window.focus(&self.focus, cx);
        self.drag = Some(None);
        cx.notify();
        self.follow(x, window, cx);
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.drag.take() else {
            return;
        };
        cx.notify();
        if let Some(value) = asked {
            self.tell(NumberChange::Done(value), window, cx);
        }
    }

    /// Opens the value to be typed.
    fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.editing {
            return;
        }
        self.end(window, cx);
        self.editing = true;
        self.shown = if self.mixed {
            SharedString::default()
        } else {
            (self.format)(self.value)
        };
        let text = self.shown.clone();
        self.input.update(cx, |input, cx| {
            let end = text.len();
            input.set_value(text, window, cx);
            input.set_selected_range(0..end, cx);
        });
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }

    fn leave(&mut self, how: Leave, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.editing) {
            return;
        }
        cx.notify();
        // A focus that left went where it was wanted.
        if how != Leave::Blur {
            window.focus(&self.focus, cx);
        }
        let typed = self.input.read(cx).value();
        if how == Leave::Escape || typed == self.shown {
            return;
        }
        let number = (self.read)(&typed.trim().replace(',', "."));
        if let Some(number) = number.filter(|number| number.is_finite()) {
            self.set(number, window, cx);
        }
    }
}

/// How wide `text` is in the face of the value.
fn wide(text: &SharedString, window: &Window) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: mono_font(),
        color: gpui_kit::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = px(drawn(FontRole::Mono, VALUE_TEXT));
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    f32::from(line.width)
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let step = if self.step.is_finite() && self.step > 0. {
            self.step
        } else {
            1.
        };
        let (min, max) = (*self.range.start(), *self.range.end());
        let scale = Scale {
            min,
            max,
            step,
            decimals: decimals_of(step).max(decimals_of(min)),
        };
        let (format, reader) = self.written.unwrap_or_else(|| {
            (
                Rc::new(move |v: f64| -> SharedString { scale.text(v).into() }),
                Rc::new(read),
            )
        });
        let value = self.value;
        let mark = self.mark;
        let disabled = self.disabled;
        let driven = self.driven;
        let word = self.mixed;
        let mixed = word.is_some();
        let on_change = self.on_change;
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let state = window.use_keyed_state(part(&self.id, "slider"), cx, |window, cx| {
            State::new(scale, value, window, cx)
        });
        let (at, running, dragging, editing, focus, input, frame) = state.update(cx, |s, cx| {
            let moved = s.value != value;
            let was_mixed = s.mixed;
            s.value = value;
            s.mixed = mixed;
            s.disabled = disabled;
            s.scale = scale;
            s.mark = mark;
            s.format = format.clone();
            s.read = reader;
            s.on_change = on_change;
            if disabled {
                s.editing = false;
            }
            let to = share(&scale, value);
            if moved && s.drag.is_none() && !mixed && !was_mixed && !driven {
                s.at.animate(to, PANEL, now, reduce);
            } else if s.at.target() != to || reduce || s.drag.is_some() || driven {
                s.at = Motion::settled(to);
            }
            // A gesture that can no longer end by itself: the line was disabled under it, or the
            // focus left with a key down. Said after this frame, not while it is drawn.
            let lost = s.going.is_some() && (disabled || !s.focus.is_focused(window));
            if lost || (disabled && s.drag.is_some()) {
                let state = cx.entity();
                window.defer(cx, move |window, cx| {
                    state.update(cx, |s, cx| {
                        s.end(window, cx);
                        s.release(window, cx);
                    });
                });
            }
            (
                s.at.value(now),
                s.at.is_running(now),
                s.drag.is_some() && !disabled,
                s.editing,
                s.focus.clone().tab_stop(!disabled),
                s.input.clone(),
                s.frame.clone(),
            )
        });
        if running {
            window.request_animation_frame();
        }

        let written = format(value);
        let said = word.clone().unwrap_or_else(|| written.clone());
        let faded = fade(part(&self.id, "disabled"), disabled, HOVER, window, cx);
        let gone = fade(part(&self.id, "mixed"), mixed, HOVER, window, cx);
        let held = fade(part(&self.id, "held"), dragging, HOVER, window, cx);
        let (ring, ring_ink) = focus_ring(&self.id, &focus, window, cx);
        let (line_ink, notch_ink) = inks(&p);
        let row = f32::from(room(px(ROW), FontRole::Mono, VALUE_TEXT));
        let knob_id = part(&self.id, "knob");
        let notch_id = part(&self.id, "notch");
        crate::seen::note_colour(&part(&self.id, "line"), line_ink);
        crate::seen::note_colour(&notch_id, notch_ink);
        crate::seen::note(&knob_id, 1.0 - gone);

        // The pointer is followed at the window's level: the line is only where it was taken.
        let listening = {
            let state = state.clone();
            let seen = frame.clone();
            canvas(
                move |bounds, _, _| seen.set(bounds),
                move |_, _, window, _| {
                    // The release is heard whatever was painted: a press and its release can
                    // both come before the next paint.
                    let upping = state.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            upping.update(cx, |s, cx| {
                                s.follow(event.position.x, window, cx);
                                s.release(window, cx);
                            });
                        }
                    });
                    if !dragging {
                        return;
                    }
                    let moving = state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        moving.update(cx, |s, cx| {
                            // The button came up where nothing told of it.
                            if event.pressed_button != Some(MouseButton::Left) {
                                s.release(window, cx);
                            } else {
                                s.follow(event.position.x, window, cx);
                            }
                        });
                    });
                },
            )
            .absolute()
            .size_full()
        };
        // Over the whole window while the line is held, so that nothing else takes the pointer.
        let sheet = dragging.then(|| {
            let origin = frame.get().origin;
            let window_size = window.viewport_size();
            deferred(
                div()
                    .id(part(&self.id, "sheet"))
                    .absolute()
                    .top(-origin.y)
                    .left(-origin.x)
                    .w(window_size.width)
                    .h(window_size.height)
                    .occlude()
                    .cursor_pointer()
                    .test_support(),
            )
            .with_priority(layer::DRAG)
        });

        let mut track = div()
            .id(part(&self.id, "track"))
            .named(Role::Slider, self.label.clone())
            .aria_orientation(Orientation::Horizontal)
            .aria_value(said.clone())
            .aria_min_numeric_value(min)
            .aria_max_numeric_value(max)
            .aria_numeric_value_step(step)
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(row));
        if !mixed {
            track = track.aria_numeric_value(value);
        }
        if disabled {
            track = track.noting(|node| node.set_disabled());
        } else {
            let (pressed, keys, released) = (state.clone(), state.clone(), state.clone());
            track = track
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        pressed.update(cx, |s, cx| s.take(event.position.x, window, cx));
                    },
                )
                .on_key_down(move |event, window, cx| {
                    if keys.update(cx, |s, cx| s.key(event, window, cx)) {
                        cx.stop_propagation();
                    }
                })
                .on_key_up(move |_, window, cx| {
                    released.update(cx, |s, cx| s.end(window, cx));
                });
            for (action, steps) in [
                (AccessibleAction::Increment, 1.),
                (AccessibleAction::Decrement, -1.),
            ] {
                let state = state.clone();
                track = track.asked(window, action, move |window, cx| {
                    state.update(cx, |s, cx| {
                        s.set(s.value + steps * s.scale.step, window, cx)
                    });
                });
            }
            let state = state.clone();
            track = asked_where_placed(
                track,
                window,
                AccessibleAction::SetValue,
                move |data, window, cx| {
                    let number = match data {
                        Some(ActionData::NumericValue(number)) => Some(*number),
                        Some(ActionData::Value(text)) => read(text),
                        _ => None,
                    };
                    if let Some(number) = number.filter(|number| number.is_finite()) {
                        state.update(cx, |s, cx| s.set(number, window, cx));
                    }
                },
            );
        }
        let top = move |height: f32| px((row - height) / 2.);
        let line = move |ink| {
            div()
                .absolute()
                .top(top(LINE))
                .h(px(LINE))
                .corners(Radius::Px(px(LINE / 2.)))
                .bg(ink)
        };
        let notch = mark.map(|mark| {
            div()
                .id(notch_id)
                .absolute()
                .top(top(KNOB))
                .left(relative(share(&scale, mark)))
                .ml(px(-NOTCH / 2.))
                .w(px(NOTCH))
                .h(px(KNOB))
                .corners(Radius::Px(px(NOTCH / 2.)))
                .bg(notch_ink)
                .test_support()
        });
        let ring_line = (ring > 0.0).then(|| {
            div()
                .absolute()
                .inset_0()
                .surface(Surface::new(Round::Small.or(px(6.))).ring(ring_ink.opacity(ring)))
        });
        let track = hoverable(track, move |d, hover| {
            let grown = if disabled { 0.0 } else { hover.max(held) };
            let size = KNOB * (1.0 + GROWN * grown);
            // Where the middle of the knob goes: half a knob in from each end.
            let along = div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(KNOB / 2.))
                .right(px(KNOB / 2.))
                .child(
                    line(p.mute)
                        .left(px(-KNOB / 2.))
                        .right(relative(1.0 - at))
                        .opacity(1.0 - gone),
                )
                .children(notch)
                .children((gone < 1.0).then(|| {
                    div()
                        .id(knob_id)
                        .absolute()
                        .top(top(size))
                        .left(relative(at))
                        .ml(px(-size / 2.))
                        .size(px(size))
                        .corners(Radius::Full)
                        .bg(p.text)
                        .opacity(1.0 - gone)
                        .test_support()
                }));
            d.child(line(line_ink).left_0().right_0())
                .child(along)
                .child(listening)
                .children(ring_line)
                .children(sheet)
        })
        .track_focus((!disabled).then_some(focus));

        // As wide as the longest thing it is known to say, so that the line does not move.
        // Next to its ends it has all its decimals, which the ends may be written without.
        let finest = 10f64.powi(-(scale.decimals as i32));
        let near = [min + finest, max - finest].map(|value| format(scale.fit(value)));
        let mut texts = vec![format(min), format(max), written];
        texts.extend(near);
        if let Some(mark) = mark {
            texts.push(format(mark));
        }
        texts.extend(word.clone());
        let width = texts
            .iter()
            .map(|text| (wide(text, window) + 2. * VALUE_PADDING + 2.).ceil())
            .fold(VALUE_WIDTH, f32::max);
        let value_id = part(&self.id, "value");
        let lit = fade(part(&self.id, "editing"), editing, HOVER, window, cx);
        let mut boxed = div()
            .id(value_id)
            .flex_none()
            .w(px(width))
            .h(room(px(VALUE), FontRole::Mono, VALUE_TEXT))
            .px(px(VALUE_PADDING))
            .flex()
            .items_center()
            .justify_end()
            .whitespace_nowrap()
            .mono(VALUE_TEXT)
            .text_color(mix(p.text, p.mute, gone));
        let content: AnyElement = if editing {
            let escaped = state.clone();
            boxed = boxed.capture_action(move |_: &Escape, window, cx| {
                cx.stop_propagation();
                escaped.update(cx, |s, cx| s.leave(Leave::Escape, window, cx));
            });
            text_input(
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
            .child(Input::new(&input))
            .into_any_element()
        } else {
            boxed = boxed.named(
                Role::Button,
                SharedString::from(format!("Edit {}", self.label)),
            );
            if disabled {
                boxed = boxed.idle(true);
            } else {
                let state = state.clone();
                boxed = boxed.cursor_text().clicked(window, move |_, window, cx| {
                    state.update(cx, |s, cx| s.edit(window, cx));
                });
            }
            said.into_any_element()
        };
        let value_box = hoverable(boxed, move |d, hover| {
            let on = if disabled { 0.0 } else { hover.max(lit) };
            d.surface(
                Surface::new(Round::Small.or(px(6.)))
                    .fill(p.field.opacity(on))
                    .line(p.field_line.opacity(on)),
            )
            .child(content)
        });

        div()
            .id(self.id)
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .opacity(1.0 - 0.65 * faded)
            .child(track)
            .child(value_box)
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_placed_along_its_range_and_never_outside_the_line() {
        let scale = Scale {
            min: -1.,
            max: 1.,
            step: 0.1,
            decimals: 1,
        };
        assert_eq!(share(&scale, 0.), 0.5);
        assert_eq!(share(&scale, -3.), 0.);
        assert_eq!(share(&scale, 3.), 1.);
        assert_eq!(share(&Scale { max: -1., ..scale }, 0.), 0.);
    }
}
