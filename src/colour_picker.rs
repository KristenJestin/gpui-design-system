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
//!
//! [`on_change`](ColourPicker::on_change), in place of `on_pick`, tells a change that goes on from
//! one that is done, as a [`Slider`](crate::Slider) does: a drag, a key held or a colour typed is
//! one [`ColourChange::Done`]. Escape during a drag then gives back the colour of its start.
//!
//! [`mixed`](ColourPicker::mixed) is for several things that do not agree: there are no knobs and
//! no colour in the preview, a word says it, and any pick gives one colour, even the one given.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, DispatchPhase, Div, ElementId, Entity, FocusHandle,
    Focusable as _, Hsla, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, RenderOnce, Rgba, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, TestSupportExt,
    Window, canvas, div, hsla, linear_color_stop, linear_gradient, px, relative,
};

use crate::a11y::{Says as _, text_input};
use crate::color::mix;
use crate::field::{Field, follow_theme};
use crate::ids::part;
use crate::interact::{fade, hoverable};
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PANEL};
use crate::theme::{Palette, palette};
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _};

pub(crate) type OnPick = Rc<dyn Fn(Hsla, &mut Window, &mut App) + 'static>;
type OnChange = Rc<dyn Fn(ColourChange, &mut Window, &mut App) + 'static>;

/// A change of the colour, with the colour it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColourChange {
    /// Something that goes on: a knob dragged, an arrow held, a colour being typed.
    Changing(Hsla),
    /// Where it ended: what to keep, to save or to undo to.
    Done(Hsla),
    /// Escape gave the drag up: what is changed is again as it was at its start, and there is
    /// nothing to undo. The colour is the one of the start; after [`ColourPicker::mixed`], each
    /// thing takes back its own, which only the application knows.
    Cancelled(Hsla),
}

impl ColourChange {
    pub fn value(self) -> Hsla {
        match self {
            Self::Changing(colour) | Self::Done(colour) | Self::Cancelled(colour) => colour,
        }
    }
}

/// Who hears of the colours picked.
#[derive(Clone)]
enum Told {
    Colours(OnPick),
    Changes(OnChange),
}

/// The width of the square and of the hue slider, unless they take the one they are given.
const WIDTH: f32 = 224.;
const SQUARE_HEIGHT: f32 = 150.;
const HUE_HEIGHT: f32 = 12.;
const KNOB: f32 = 14.;
/// How far an arrow moves a knob, and with Shift.
const STEP: f32 = 0.02;
const BIG_STEP: f32 = 0.1;
/// What the hex field says of a value that is not a colour.
const NOT_A_COLOUR: &str = "A colour is # and six hex digits";
/// How a colour is written, in the hex field left empty.
const WRITTEN: &str = "#rrggbb";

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

pub(crate) fn hex_of(colour: Hsla) -> SharedString {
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

/// A knob in the hand.
struct Drag {
    part: Part,
    /// What there was at its start, which Escape gives back.
    hsv: Hsv,
    colour: Hsla,
    mixed: Option<SharedString>,
    /// What it asked for since, if anything.
    asked: Option<Hsla>,
}

/// What asks for a colour.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Pointer,
    Key,
    Typing,
}

/// What the picker keeps between frames.
struct Picked {
    hsv: Hsv,
    /// The colour last said to the owner or given by it: one given that is not this
    /// is the owner's own change.
    said: Hsla,
    /// The word for several colours, until one is picked.
    mixed: Option<SharedString>,
    /// Where the knobs are drawn: the saturation, the darkness (1 - value) and the hue.
    x: Motion,
    y: Motion,
    hue: Motion,
    drag: Option<Drag>,
    /// What a key held or the typing asked for, its `Done` still to come.
    going: Option<(By, Hsla)>,
    square: Rc<Cell<Bounds<Pixels>>>,
    slider: Rc<Cell<Bounds<Pixels>>>,
    square_focus: FocusHandle,
    hue_focus: FocusHandle,
    /// Holds the hex field, to say whether the focus is in it.
    hex_focus: FocusHandle,
    input: Entity<InputState>,
    error: Option<SharedString>,
    told: Option<Told>,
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
            input.set_placeholder(WRITTEN, window, cx);
            input.set_value(hex_of(colour), window, cx);
            input
        });
        let typed = cx.subscribe_in(&input, window, Self::typed);
        // The state goes with the picker: one no longer drawn ends what was going on.
        cx.on_release_in(window, |picked, window, cx| {
            picked.end(window, cx);
            picked.release(window, cx);
        })
        .detach();
        Self {
            hsv,
            said: colour,
            mixed: None,
            x: Motion::settled(hsv.s),
            y: Motion::settled(1. - hsv.v),
            hue: Motion::settled(hsv.h),
            drag: None,
            going: None,
            square: Rc::default(),
            slider: Rc::default(),
            square_focus: square_focus
                .unwrap_or_else(|| cx.focus_handle())
                .tab_stop(true),
            hue_focus: cx.focus_handle().tab_stop(true),
            hex_focus: cx.focus_handle(),
            input,
            error: None,
            told: None,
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

    /// What the empty hex field says: how a colour is written, or that there are several.
    fn hint(&self, window: &mut Window, cx: &mut Context<Self>) {
        let hint = self.mixed.clone().unwrap_or_else(|| WRITTEN.into());
        self.input
            .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
    }

    /// Writes the colour there is in the hex field, or nothing for several.
    fn write(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = match self.mixed {
            Some(_) => SharedString::default(),
            None => hex_of(self.said),
        };
        if self.input.read(cx).value() != text {
            self.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    fn tell(&self, change: ColourChange, window: &mut Window, cx: &mut App) {
        match self.told.clone() {
            Some(Told::Changes(on_change)) => on_change(change, window, cx),
            Some(Told::Colours(on_pick)) => {
                if let ColourChange::Changing(colour) = change {
                    on_pick(colour, window, cx);
                }
            }
            None => {}
        }
    }

    /// Takes `hsv` as the colour picked, writes it in the hex field unless it came from there,
    /// and says it.
    fn pick(
        &mut self,
        hsv: Hsv,
        duration: Option<std::time::Duration>,
        by: By,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The knobs of several colours were nowhere: there is nowhere to glide from.
        let several = self.mixed.take().is_some();
        self.aim(hsv, duration.filter(|_| !several), cx);
        let colour = hsv.colour();
        self.said = colour;
        if several {
            self.hint(window, cx);
        }
        if by != By::Typing {
            self.error = None;
            self.write(window, cx);
        }
        if by != By::Pointer {
            self.going = Some((by, colour));
        } else if let Some(drag) = &mut self.drag {
            drag.asked = Some(colour);
        }
        cx.notify();
        self.tell(ColourChange::Changing(colour), window, cx);
    }

    /// The keys are let go, or the typing is over.
    fn end(&mut self, window: &mut Window, cx: &mut App) {
        if let Some((_, colour)) = self.going.take() {
            self.tell(ColourChange::Done(colour), window, cx);
        }
    }

    /// The knob is let go.
    fn release(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(colour) = self.drag.take().and_then(|drag| drag.asked) {
            self.tell(ColourChange::Done(colour), window, cx);
        }
    }

    /// Escape during a drag: what there was at its start. Whether Escape was for that.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // An owner told of colours alone could not know this one from another pick.
        if !matches!(self.told, Some(Told::Changes(_))) {
            return false;
        }
        let Some(drag) = self.drag.take() else {
            return false;
        };
        if drag.asked.is_some() {
            self.said = drag.colour;
            self.mixed = drag.mixed;
            let glides = self.mixed.is_none();
            self.aim(drag.hsv, glides.then_some(PANEL), cx);
            self.hint(window, cx);
            self.write(window, cx);
            cx.notify();
            self.tell(ColourChange::Cancelled(drag.colour), window, cx);
        }
        true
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
                if self.mixed.is_some() || !same(colour, self.said) {
                    let hsv = Hsv::of(colour, self.hsv.h);
                    self.pick(hsv, Some(PANEL), By::Typing, window, cx);
                    // A client sets the text without the focus, which then never leaves.
                    if !input.focus_handle(cx).is_focused(window) {
                        self.end(window, cx);
                    }
                }
                None
            }
            (InputEvent::Change, Typed::Partial) => None,
            // Several colours, and nothing typed over them.
            (InputEvent::Blur, Typed::Partial) if self.mixed.is_some() && text.is_empty() => None,
            (InputEvent::Change | InputEvent::Blur, Typed::Wrong) => Some(NOT_A_COLOUR.into()),
            (InputEvent::Blur, Typed::Partial) => Some(NOT_A_COLOUR.into()),
            _ => self.error.clone(),
        };
        if error != self.error {
            self.error = error;
            cx.notify();
        }
        if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
            self.end(window, cx);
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
        if keystroke.key == "escape" {
            if self.cancel(window, cx) {
                cx.stop_propagation();
            }
            return;
        }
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
        // The knob in the hand is the hand's.
        if self.drag.is_none() && (hsv != self.hsv || self.mixed.is_some()) {
            self.pick(hsv, Some(HOVER), By::Key, window, cx);
        }
    }
}

#[derive(IntoElement)]
pub struct ColourPicker {
    id: ElementId,
    colour: Hsla,
    told: Option<Told>,
    mixed: Option<SharedString>,
    fills: bool,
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
            told: None,
            mixed: None,
            fills: false,
            square_focus: None,
        }
    }

    /// Called with each colour picked, live as a knob is dragged.
    pub fn on_pick(mut self, f: impl Fn(Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.told = Some(Told::Colours(Rc::new(f)));
        self
    }

    /// Told of each colour picked and of where it ends, in place of [`on_pick`](Self::on_pick):
    /// see [`ColourChange`]. A key held is done as it is let go, and a colour typed on Enter or as
    /// the field is left. Escape during a drag gives back the colour of its start, and does
    /// nothing else.
    pub fn on_change(mut self, f: impl Fn(ColourChange, &mut Window, &mut App) + 'static) -> Self {
        self.told = Some(Told::Changes(Rc::new(f)));
        self
    }

    /// Several things whose colours are not the same, said by `word`. The colour given is then
    /// where the keys start.
    pub fn mixed(mut self, word: impl Into<SharedString>) -> Self {
        self.mixed = Some(word.into());
        self
    }

    /// Takes the width it is given, for a panel (200 px is enough), instead of its own 224 px.
    pub fn full_width(mut self) -> Self {
        self.fills = true;
        self
    }

    pub(crate) fn on_pick_rc(mut self, on_pick: OnPick) -> Self {
        self.told = Some(Told::Colours(on_pick));
        self
    }

    /// The focus of the square, given by the owner that hands it the focus as it opens.
    pub(crate) fn square_focus(mut self, focus: FocusHandle) -> Self {
        self.square_focus = Some(focus);
        self
    }
}

/// A knob, `at` its share of the width and of the height: a ring in white around the colour it is
/// on, with a shadow line to stand on a light one.
fn knob(id: ElementId, at: Point<f32>, colour: Hsla, shadow: Hsla, shown: f32) -> impl IntoElement {
    crate::seen::note(&id, shown);
    div()
        .id(id)
        .absolute()
        .left(relative(at.x))
        .top(relative(at.y))
        .ml(px(-KNOB / 2.))
        .mt(px(-KNOB / 2.))
        .opacity(shown)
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

/// A colour in a small box, as far as there is only `one` (1 to 0): several have the bar of a
/// mixed checkbox.
pub(crate) fn well(
    id: ElementId,
    size: Pixels,
    corner: Radius,
    colour: Hsla,
    one: f32,
    p: &Palette,
) -> Stateful<Div> {
    crate::seen::note_colour(&id, colour);
    crate::seen::note(&id, one);
    let bar = (one < 1.).then(|| {
        div()
            .w(size * 0.5)
            .h(px(2.))
            .corners(Radius::Px(px(1.)))
            .bg(p.mute.opacity(1. - one))
    });
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(size)
        .surface(
            Surface::new(corner)
                .fill(colour.opacity(one))
                .line(p.field_line),
        )
        .children(bar)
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
        let told = self.told;
        let word = self.mixed;
        let mixed = word.is_some();
        // A colour the owner changed: the knobs go to it, and the field says it.
        let (x, y, hue, target, error, square_focus, hue_focus, hex_focus, input) =
            state.update(cx, |s, cx| {
                s.told = told;
                let turned = s.mixed != word;
                if turned || !same(given, s.said) {
                    let glides = !mixed && s.mixed.is_none();
                    s.said = given;
                    s.mixed = word.clone();
                    let hsv = Hsv::of(given, s.hsv.h);
                    s.aim(hsv, glides.then_some(PANEL), cx);
                    s.error = None;
                    if turned {
                        s.hint(window, cx);
                    }
                    s.write(window, cx);
                }
                // What can no longer end by itself: the focus left with a key down, or in a
                // window that tells no blur. Said after this frame, not while it is drawn.
                let lost = match s.going {
                    Some((By::Typing, _)) => !s.input.focus_handle(cx).is_focused(window),
                    Some(_) => {
                        !s.square_focus.is_focused(window) && !s.hue_focus.is_focused(window)
                    }
                    None => false,
                };
                if lost {
                    let state = cx.entity();
                    window.defer(cx, move |window, cx| {
                        state.update(cx, |s, cx| s.end(window, cx));
                    });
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
            window.request_animation_frame();
        }
        let (x, y, hue) = (x.value(now), y.value(now), hue.value(now));
        let colour = target.colour();
        let one = 1. - fade(part(&id, "mixed"), mixed, HOVER, window, cx);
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
                            let Some(part) = s.drag.as_ref().map(|drag| drag.part) else {
                                return;
                            };
                            if event.pressed_button != Some(MouseButton::Left) {
                                s.release(window, cx);
                                return;
                            }
                            let hsv = s.at(part, event.position);
                            if hsv != s.hsv {
                                s.pick(hsv, None, By::Pointer, window, cx);
                            }
                        });
                    });
                    let upping = state.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            upping.update(cx, |s, cx| s.release(window, cx));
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
                    s.end(window, cx);
                    s.drag = Some(Drag {
                        part,
                        hsv: s.hsv,
                        colour: s.said,
                        mixed: s.mixed.clone(),
                        asked: None,
                    });
                    let hsv = s.at(part, event.position);
                    if hsv != s.hsv || s.mixed.is_some() {
                        s.pick(hsv, None, By::Pointer, window, cx);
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
        let released = |state: Entity<Picked>| {
            move |_: &KeyUpEvent, window: &mut Window, cx: &mut App| {
                state.update(cx, |s, cx| s.end(window, cx));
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
        // Of several colours, what is said is that they are.
        let said = |value: String| word.clone().unwrap_or_else(|| value.into());
        let square = div()
            .id(part(&id, "square"))
            .named(Role::Slider, "Saturation and brightness")
            .aria_value(said(format!(
                "Saturation {:.0}%, brightness {:.0}%",
                target.s * 100.,
                target.v * 100.
            )))
            .relative()
            .flex_none()
            .w_full()
            .h(px(SQUARE_HEIGHT))
            .corners(Round::Small.or(px(6.)))
            .bg(pure)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .corners(Round::Small.or(px(6.)))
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
                    .corners(Round::Small.or(px(6.)))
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
                    .surface(Surface::new(Round::Small.or(px(6.))).line(square_ring)),
            )
            .child(measure(square_cell))
            .children((one > 0.).then(|| {
                let at = Point::new(x, y);
                knob(part(&id, "knob"), at, colour, p.shadow, one)
            }))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, press(Part::Square, state.clone()))
            .on_key_down(keys(Part::Square, state.clone()))
            .on_key_up(released(state.clone()))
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
            .aria_value(said(format!("{:.0}°", target.h * 360.)))
            .relative()
            .flex_none()
            .w_full()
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
            .children((one > 0.).then(|| {
                let at = Point::new(hue, 0.5);
                knob(part(&id, "hue-knob"), at, pure, p.shadow, one)
            }))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, press(Part::Hue, state.clone()))
            .on_key_down(keys(Part::Hue, state.clone()))
            .on_key_up(released(state.clone()))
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
                d.surface(
                    Surface::new(Round::Control.or(px(8.)))
                        .fill(p.field)
                        .line(mix(p.field_line, p.focus_line, hover.max(hex_on))),
                )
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
        let preview = well(
            part(&id, "preview"),
            sizes.field,
            Round::Control.or(px(8.)),
            colour,
            one,
            &p,
        )
        .named(Role::ColorWell, said(hex_of(colour).to_string()))
        .test_support();
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(hex)
            .child(preview);

        let root = div().id(id.clone()).relative();
        let root = match self.fills {
            true => root.w_full().min_w_0(),
            false => root.w(px(WIDTH)),
        };
        root.flex()
            .flex_col()
            .gap(px(12.))
            // Escape goes on to what holds the picker, which may take it away: what was going on
            // is done first.
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    state.update(cx, |s, cx| s.end(window, cx));
                }
            })
            .child(square)
            .child(slider)
            .child(Field::new(part(&id, "hex"), "Hex", row).error(error))
            .child(follow)
    }
}
