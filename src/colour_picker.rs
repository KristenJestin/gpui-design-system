//! `ColourPicker`: any colour, picked on a square of saturation and brightness with a knob, a hue
//! slider under it, and a hex field (`#rrggbb`) beside a preview of the colour. Put it in a
//! [`Field`](crate::Field), which draws its label above it, or open it from a
//! [`Swatches`](crate::Swatches)' custom swatch.
//!
//! A drag on the square or on the hue says the colour on every move, through `on_pick`; the
//! pointer is followed out of the part it started on. The arrows move the knob of the part that
//! has the focus (with Shift, in bigger steps); they stop at the square's edges and at the hue's
//! ends, red on both, without going round. Tab goes from the square to the hue to the hex field,
//! Shift+Tab back, and out of the picker from the square. The hex field is checked as it is typed: a colour once it is whole, and a value that
//! cannot become one is said under the field and not applied.
//!
//! A knob follows the pointer as it is dragged; moved by the keys it glides over
//! [`HOVER`], and to a colour typed or given by the owner over [`PANEL`]. With reduced motion it
//! jumps. A part with the focus has a ring that fades in over [`HOVER`].

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, DispatchPhase, ElementId, Entity, FocusHandle,
    Focusable as _, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, Rgba, Role,
    SharedString, StatefulInteractiveElement, Styled, Subscription, TestSupportExt, Window, canvas,
    div, hsla, linear_color_stop, linear_gradient, px,
};

use crate::a11y::{Says as _, text_input};
use crate::color::mix;
use crate::field::{Field, follow_theme};
use crate::ids::part;
use crate::interact::{fade, hoverable};
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PANEL};
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

pub(crate) type OnPick = Rc<dyn Fn(Hsla, &mut Window, &mut App) + 'static>;

/// The width of the square and of the hue slider.
const WIDTH: f32 = 224.;
const SQUARE_HEIGHT: f32 = 150.;
const HUE_HEIGHT: f32 = 12.;
const KNOB: f32 = 14.;
/// How far an arrow moves a knob, and with Shift.
const STEP: f32 = 0.02;
const BIG_STEP: f32 = 0.1;
/// What the hex field says of a value that is not a colour.
const NOT_A_COLOUR: &str = "A colour is # and six hex digits";

/// A colour as the square and the slider hold it: hue, saturation and value, each 0 to 1. The
/// hue is kept apart from the colour, so that a grey or a black keeps the hue it was picked on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    /// `colour` as the square shows it, `hue` kept where the colour has none.
    fn of(colour: Hsla, hue: f32) -> Self {
        let v = colour.l + colour.s * colour.l.min(1. - colour.l);
        let s = if v <= 0. {
            0.
        } else {
            2. * (1. - colour.l / v)
        };
        let h = if s <= 0. || v <= 0. { hue } else { colour.h };
        Self {
            h,
            s: s.clamp(0., 1.),
            v: v.clamp(0., 1.),
        }
    }

    fn colour(self) -> Hsla {
        let l = self.v * (1. - self.s / 2.);
        let s = if l <= 0. || l >= 1. {
            0.
        } else {
            (self.v - l) / l.min(1. - l)
        };
        hsla(self.h.rem_euclid(1.), s, l, 1.)
    }
}

/// Whether two colours look the same: each channel within half a step of 255.
fn same(a: Hsla, b: Hsla) -> bool {
    let (a, b): (Rgba, Rgba) = (a.to_rgb(), b.to_rgb());
    let near = |x: f32, y: f32| (x - y).abs() < 0.5 / 255.;
    near(a.r, b.r) && near(a.g, b.g) && near(a.b, b.b)
}

fn hex_of(colour: Hsla) -> SharedString {
    let c = colour.to_rgb();
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b)).into()
}

/// What the hex field holds: a colour, the start of one, or neither.
enum Typed {
    Colour(Hsla),
    Partial,
    Wrong,
}

fn read_hex(text: &str) -> Typed {
    let text = text.trim();
    if text.is_empty() {
        return Typed::Partial;
    }
    let Some(digits) = text.strip_prefix('#') else {
        return Typed::Wrong;
    };
    if digits.len() > 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Typed::Wrong;
    }
    match u32::from_str_radix(digits, 16) {
        Ok(value) if digits.len() == 6 => Typed::Colour(gpui_kit::rgb(value).into()),
        _ => Typed::Partial,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Square,
    Hue,
}

/// What the picker keeps between frames.
struct Picked {
    hsv: Hsv,
    /// The colour last said through `on_pick` or given by the owner: one given that is not this
    /// is the owner's own change.
    said: Hsla,
    /// Where the knobs are drawn: the saturation, the darkness (1 - value) and the hue.
    x: Motion,
    y: Motion,
    hue: Motion,
    dragging: Option<Part>,
    square: Rc<Cell<Bounds<Pixels>>>,
    slider: Rc<Cell<Bounds<Pixels>>>,
    square_focus: FocusHandle,
    hue_focus: FocusHandle,
    /// Holds the hex field, to say whether the focus is in it.
    hex_focus: FocusHandle,
    input: Entity<InputState>,
    error: Option<SharedString>,
    on_pick: Option<OnPick>,
    _typed: Subscription,
}

impl Picked {
    fn new(
        colour: Hsla,
        square_focus: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hsv = Hsv::of(colour, 0.);
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            follow_theme(&mut input, cx);
            input.set_placeholder("#rrggbb", window, cx);
            input.set_value(hex_of(colour), window, cx);
            input
        });
        let typed = cx.subscribe_in(&input, window, Self::typed);
        Self {
            hsv,
            said: colour,
            x: Motion::settled(hsv.s),
            y: Motion::settled(1. - hsv.v),
            hue: Motion::settled(hsv.h),
            dragging: None,
            square: Rc::default(),
            slider: Rc::default(),
            square_focus: square_focus
                .unwrap_or_else(|| cx.focus_handle())
                .tab_stop(true),
            hue_focus: cx.focus_handle().tab_stop(true),
            hex_focus: cx.focus_handle(),
            input,
            error: None,
            on_pick: None,
            _typed: typed,
        }
    }

    /// Moves the knobs to `hsv` over `duration` (none: at once, as the pointer drags them).
    fn aim(&mut self, hsv: Hsv, duration: Option<std::time::Duration>, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        for (motion, target) in [
            (&mut self.x, hsv.s),
            (&mut self.y, 1. - hsv.v),
            (&mut self.hue, hsv.h),
        ] {
            match duration {
                Some(duration) => motion.animate(target, duration, now, reduce),
                None => *motion = Motion::settled(target),
            }
        }
        self.hsv = hsv;
    }

    /// Takes `hsv` as the colour picked, writes it in the hex field unless it came from there,
    /// and says it.
    fn pick(
        &mut self,
        hsv: Hsv,
        duration: Option<std::time::Duration>,
        from_field: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.aim(hsv, duration, cx);
        let colour = hsv.colour();
        self.said = colour;
        if !from_field {
            self.error = None;
            let text = hex_of(colour);
            self.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        cx.notify();
        if let Some(on_pick) = self.on_pick.clone() {
            on_pick(colour, window, cx);
        }
    }

    fn typed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = input.read(cx).value();
        let error = match (event, read_hex(&text)) {
            (InputEvent::Change, Typed::Colour(colour)) => {
                if !same(colour, self.said) {
                    let hsv = Hsv::of(colour, self.hsv.h);
                    self.pick(hsv, Some(PANEL), true, window, cx);
                }
                None
            }
            (InputEvent::Change, Typed::Partial) => None,
            (InputEvent::Change | InputEvent::Blur, Typed::Wrong) => Some(NOT_A_COLOUR.into()),
            (InputEvent::Blur, Typed::Partial) => Some(NOT_A_COLOUR.into()),
            _ => self.error.clone(),
        };
        if error != self.error {
            self.error = error;
            cx.notify();
        }
    }

    /// The colour at `at` on `part`, the pointer kept inside it.
    fn at(&self, part: Part, at: Point<Pixels>) -> Hsv {
        let bounds = match part {
            Part::Square => self.square.get(),
            Part::Hue => self.slider.get(),
        };
        let fraction = |offset: Pixels, length: Pixels| {
            if length <= px(0.) {
                0.
            } else {
                (offset / length).clamp(0., 1.)
            }
        };
        let x = fraction(at.x - bounds.left(), bounds.size.width);
        match part {
            Part::Square => Hsv {
                s: x,
                v: 1. - fraction(at.y - bounds.top(), bounds.size.height),
                ..self.hsv
            },
            Part::Hue => Hsv { h: x, ..self.hsv },
        }
    }

    fn key(
        &mut self,
        part: Part,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let step = if keystroke.modifiers.shift {
            BIG_STEP
        } else {
            STEP
        };
        let mut hsv = self.hsv;
        match (part, keystroke.key.as_str()) {
            (_, "tab") => {
                match (part, keystroke.modifiers.shift) {
                    (Part::Square, false) => window.focus(&self.hue_focus, cx),
                    (Part::Hue, false) => {
                        let focus = self.input.focus_handle(cx);
                        window.focus(&focus, cx);
                    }
                    (Part::Hue, true) => window.focus(&self.square_focus, cx),
                    // Back from the square leaves the picker: the window's own order goes on.
                    (Part::Square, true) => return,
                }
                cx.stop_propagation();
                cx.notify();
                return;
            }
            (Part::Square, "left") => hsv.s -= step,
            (Part::Square, "right") => hsv.s += step,
            (Part::Square, "up") => hsv.v += step,
            (Part::Square, "down") => hsv.v -= step,
            (Part::Hue, "left" | "down") => hsv.h -= step,
            (Part::Hue, "right" | "up") => hsv.h += step,
            _ => return,
        }
        cx.stop_propagation();
        hsv.s = hsv.s.clamp(0., 1.);
        hsv.v = hsv.v.clamp(0., 1.);
        hsv.h = hsv.h.clamp(0., 1.);
        if hsv != self.hsv {
            self.pick(hsv, Some(HOVER), false, window, cx);
        }
    }
}

#[derive(IntoElement)]
pub struct ColourPicker {
    id: ElementId,
    colour: Hsla,
    on_pick: Option<OnPick>,
    square_focus: Option<FocusHandle>,
}

impl ColourPicker {
    /// The picker `id`, at `colour`: its square `<id>-square` and knob `<id>-knob`, its hue
    /// `<id>-hue` and knob `<id>-hue-knob`, its hex field `<id>-hex-input` (its complaint
    /// `<id>-hex-error`) and its preview `<id>-preview`.
    pub fn new(id: impl Into<ElementId>, colour: Hsla) -> Self {
        Self {
            id: id.into(),
            colour,
            on_pick: None,
            square_focus: None,
        }
    }

    /// Called with each colour picked, live as a knob is dragged.
    pub fn on_pick(mut self, f: impl Fn(Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    pub(crate) fn on_pick_rc(mut self, on_pick: OnPick) -> Self {
        self.on_pick = Some(on_pick);
        self
    }

    /// The focus of the square, given by the owner that hands it the focus as it opens.
    pub(crate) fn square_focus(mut self, focus: FocusHandle) -> Self {
        self.square_focus = Some(focus);
        self
    }
}

/// A knob: a ring in white around the colour it is on, with a shadow line to stand on a light one.
fn knob(id: ElementId, at: Point<Pixels>, colour: Hsla, shadow: Hsla) -> impl IntoElement {
    div()
        .id(id)
        .absolute()
        .left(at.x - px(KNOB / 2.))
        .top(at.y - px(KNOB / 2.))
        .size(px(KNOB))
        .p(px(1.))
        .corners(Radius::Full)
        .bg(shadow)
        .child(
            div()
                .size_full()
                .p(px(2.))
                .corners(Radius::Full)
                .bg(Hsla::white())
                .child(div().size_full().corners(Radius::Full).bg(colour)),
        )
        .test_support()
}

impl RenderOnce for ColourPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let given = self.colour;
        let square_focus = self.square_focus;
        let state = window.use_keyed_state(part(&id, "state"), cx, move |window, cx| {
            Picked::new(given, square_focus, window, cx)
        });
        let now = cx.background_executor().now();
        let on_pick = self.on_pick;
        // A colour the owner changed: the knobs go to it, and the field says it.
        let (x, y, hue, target, error, square_focus, hue_focus, hex_focus, input) =
            state.update(cx, |s, cx| {
                s.on_pick = on_pick;
                if !same(given, s.said) {
                    s.said = given;
                    let hsv = Hsv::of(given, s.hsv.h);
                    s.aim(hsv, Some(PANEL), cx);
                    s.error = None;
                    let text = hex_of(given);
                    if s.input.read(cx).value() != text {
                        s.input
                            .update(cx, |input, cx| input.set_value(text, window, cx));
                    }
                }
                for motion in [&mut s.x, &mut s.y, &mut s.hue] {
                    motion.settle(now);
                }
                (
                    s.x,
                    s.y,
                    s.hue,
                    s.hsv,
                    s.error.clone(),
                    s.square_focus.clone(),
                    s.hue_focus.clone(),
                    s.hex_focus.clone(),
                    s.input.clone(),
                )
            });
        if [x, y, hue].iter().any(|motion| motion.is_running(now)) {
            {
                eprintln!("raf {}:{}", file!(), line!());
                window.request_animation_frame();
            }
        }
        let (x, y, hue) = (x.value(now), y.value(now), hue.value(now));
        let colour = target.colour();
        let ring = |focus: &FocusHandle, name: &str, window: &mut Window, cx: &mut App| {
            let on = fade(part(&id, name), focus.is_focused(window), HOVER, window, cx);
            mix(p.field_line, p.focus_line, on)
        };
        let square_ring = ring(&square_focus, "square-ring", window, cx);
        let hue_ring = ring(&hue_focus, "hue-ring", window, cx);
        let hex_on = fade(
            part(&id, "hex-ring"),
            hex_focus.contains_focused(window, cx),
            HOVER,
            window,
            cx,
        );

        // The pointer is followed at the window's level while a knob is dragged.
        let follow = {
            let state = state.clone();
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let moving = state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        moving.update(cx, |s, cx| {
                            let Some(part) = s.dragging else { return };
                            if event.pressed_button != Some(MouseButton::Left) {
                                s.dragging = None;
                                return;
                            }
                            let hsv = s.at(part, event.position);
                            if hsv != s.hsv {
                                s.pick(hsv, None, false, window, cx);
                            }
                        });
                    });
                    let upping = state.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            upping.update(cx, |s, _| s.dragging = None);
                        }
                    });
                },
            )
            .absolute()
            .size_full()
        };

        let press = |part: Part, state: Entity<Picked>| {
            move |event: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
                state.update(cx, |s, cx| {
                    let focus = match part {
                        Part::Square => s.square_focus.clone(),
                        Part::Hue => s.hue_focus.clone(),
                    };
                    window.focus(&focus, cx);
                    window.prevent_default();
                    s.dragging = Some(part);
                    let hsv = s.at(part, event.position);
                    if hsv != s.hsv {
                        s.pick(hsv, None, false, window, cx);
                    } else {
                        cx.notify();
                    }
                });
            }
        };
        let keys = |part: Part, state: Entity<Picked>| {
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                state.update(cx, |s, cx| s.key(part, event, window, cx));
            }
        };
        let measure = |cell: Rc<Cell<Bounds<Pixels>>>| {
            canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {})
                .absolute()
                .size_full()
        };
        let (square_cell, slider_cell) = {
            let s = state.read(cx);
            (s.square.clone(), s.slider.clone())
        };

        // The square: the hue whole at the top right, white to the left, black at the bottom.
        let pure = hsla(hue.rem_euclid(1.), 1., 0.5, 1.);
        let width = px(WIDTH);
        let square = div()
            .id(part(&id, "square"))
            .named(Role::Slider, "Saturation and brightness")
            .aria_value(format!(
                "Saturation {:.0}%, brightness {:.0}%",
                target.s * 100.,
                target.v * 100.
            ))
            .relative()
            .flex_none()
            .w(width)
            .h(px(SQUARE_HEIGHT))
            .corners(px(6.))
            .bg(pure)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .corners(px(6.))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(Hsla::white(), 0.),
                        linear_color_stop(Hsla::white().opacity(0.), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .corners(px(6.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(Hsla::transparent_black(), 0.),
                        linear_color_stop(Hsla::black(), 1.),
                    )),
            )
            // The ring is laid over the colours, so that it moves none of them.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .surface(Surface::new(px(6.)).line(square_ring)),
            )
            .child(measure(square_cell))
            .child(knob(
                part(&id, "knob"),
                Point::new(width * x, px(SQUARE_HEIGHT) * y),
                colour,
                p.shadow,
            ))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, press(Part::Square, state.clone()))
            .on_key_down(keys(Part::Square, state.clone()))
            .test_support()
            .track_focus(&square_focus);

        // The hue: six steps of the wheel, red to red.
        let steps = (0..6).map(|step| {
            let at = |n: usize| hsla((n as f32 / 6.).rem_euclid(1.), 1., 0.5, 1.);
            div().h_full().flex_1().bg(linear_gradient(
                90.,
                linear_color_stop(at(step), 0.),
                linear_color_stop(at(step + 1), 1.),
            ))
        });
        let slider = div()
            .id(part(&id, "hue"))
            .named(Role::Slider, "Hue")
            .aria_value(format!("{:.0}°", target.h * 360.))
            .relative()
            .flex_none()
            .w(width)
            .h(px(HUE_HEIGHT))
            .child(
                div()
                    .size_full()
                    .flex()
                    .overflow_hidden()
                    .surface(Surface::full().line(hue_ring))
                    .children(steps),
            )
            .child(measure(slider_cell))
            .child(knob(
                part(&id, "hue-knob"),
                Point::new(width * hue, px(HUE_HEIGHT / 2.)),
                pure,
                p.shadow,
            ))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, press(Part::Hue, state.clone()))
            .on_key_down(keys(Part::Hue, state.clone()))
            .test_support()
            .track_focus(&hue_focus);

        // The hex field, as a text field of the kit, and the colour beside it.
        let sizes = look().sizes;
        let into = input.clone();
        let hex_text = text_input(
            div()
                .id(part(&id, "hex-text"))
                .test_support()
                .flex_1()
                .min_w_0(),
            &input,
            "Hex",
            window,
            cx,
        )
        .child(Input::new(&input));
        let hex_box = hoverable(
            div()
                .id(part(&id, "hex-box"))
                .h(sizes.field)
                .px(sizes.field_padding)
                .flex()
                .items_center()
                .text_in(FontRole::Ui, 13.)
                .text_color(p.text),
            move |d, hover| {
                d.surface(Surface::new(px(8.)).fill(p.field).line(mix(
                    p.field_line,
                    p.focus_line,
                    hover.max(hex_on),
                )))
                .child(hex_text)
            },
        );
        let hex = div()
            .id(part(&id, "hex-input"))
            .named(Role::Group, "Hex")
            .flex_1()
            .min_w_0()
            // A press beside the text still lands in it.
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let focus = into.focus_handle(cx);
                window.focus(&focus, cx);
                window.prevent_default();
            })
            .child(hex_box)
            .test_support()
            .track_focus(&hex_focus);
        let preview = div()
            .id(part(&id, "preview"))
            .named(Role::ColorWell, hex_of(colour))
            .flex_none()
            .size(sizes.field)
            .surface(Surface::new(px(8.)).fill(colour).line(p.field_line))
            .test_support();
        crate::seen::note_colour(&part(&id, "preview"), colour);
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(hex)
            .child(preview);

        div()
            .id(id.clone())
            .relative()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(width)
            .child(square)
            .child(slider)
            .child(Field::new(part(&id, "hex"), "Hex", row).error(error))
            .child(follow)
    }
}
