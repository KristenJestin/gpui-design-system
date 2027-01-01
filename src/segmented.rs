//! `Segmented`: two to four short words that switch a mode, a view or a level at once (the
//! composer's Ask | Auto), one of them chosen. Sized to its words, never stretched, never in a
//! form (a scan of the window's dialogs refuses it there: a form's choice of a kind is
//! [`RadioChoices`] or a [`Select`]). The chosen one is a filled highlight that slides to the one
//! clicked over [`PANEL`], the inks fade along it, and each segment fades its hover. A choice that
//! must never be taken by mistake (Full) is an alarm: the highlight fades to the alarm colour as it
//! slides onto it.
//!
//! [`Segmented::optional`] is the wider one: any number of words, and none may be chosen (a set of
//! named views, none of which is the one once the view is turned by hand). The highlight fades
//! away when there is none and comes back where the next one is, without sliding from the old.
//! Without the room for its words it keeps to one line and scrolls sideways inside its frame, the
//! chosen one brought into sight.
//!
//! A choice with something not kept behind it ([`Segmented::unkept`]) has a dot in its corner, in the
//! ink of its words, which fades in and out over [`PANEL`]. The control keeps its width.
//!
//! One of the choices may be a number ([`Segmented::number`]): it stands between a "-" and a "+" of its
//! own, each off at its limit, and keeps the width of its widest writing.
//!
//! It is one stop of the Tab key: the arrows choose the one before or after (round the ends),
//! Home and End the first and the last. On a number that is chosen, the up and down arrows step it
//! instead. A press of the pointer leaves the focus where it was.
//!
//! [`RadioChoices`]: crate::RadioChoices
//! [`Select`]: crate::Select

use std::ops::RangeInclusive;
use std::sync::Arc;

use gpui_kit::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, TextRun, Window, canvas, div, px,
};

use crate::a11y::Says as _;
use crate::button::FOCUS_GAP;
use crate::color::mix;
use crate::icons::Icon;
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PANEL};
use crate::picture::{Picture, side_in};
use crate::reveal::changed;
use crate::scroll_strip::keeps_wheel;
use crate::stepper::{StepFace, step_button, stepped, widest};
use crate::theme::{Palette, palette};
use crate::tokens::{Round, hover_over, paint};
use crate::typography::{FontRole, Type as _, control_font, drawn};

type OnChoose = Box<dyn Fn(usize, &mut Window, &mut App) + 'static>;
type OnNumber = Arc<dyn Fn(i64, &mut Window, &mut App) + 'static>;

/// The choice that is a number.
struct Number {
    index: usize,
    value: i64,
    limits: RangeInclusive<i64>,
    /// How wide its widest writing is.
    widest: [SharedString; 2],
    on_step: OnNumber,
}

/// The most choices [`Segmented::new`] takes: more is a select's, or [`Segmented::optional`]'s.
pub const MAX_CHOICES: usize = 4;
const INSET: f32 = 2.;
pub(crate) const TEXT: f32 = 12.;
/// How much of its opacity a segment that cannot be taken loses.
const UNAVAILABLE: f32 = 0.6;
/// The dot of a choice, and how far it is from the top and the right of its segment.
const DOT: f32 = 5.;
const DOT_INSET: f32 = 3.;
/// Between the picture of a choice and its words.
const BESIDE: f32 = 6.;

#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    label: SharedString,
    options: Vec<(SharedString, SharedString)>,
    chosen: Option<usize>,
    /// Gives way to what is beside it, scrolling, instead of keeping its width.
    shrinks: bool,
    stretched: Option<Pixels>,
    disabled: bool,
    unavailable: Option<usize>,
    alarm: Option<usize>,
    unkept: Vec<(usize, SharedString)>,
    number: Option<Number>,
    pictures: Vec<(usize, Picture)>,
    on_choose: Option<OnChoose>,
}

/// The highlight's fill and ink with the slide `at` (the index it is on, fractional while it
/// moves): the accent's, or those the application gives ([`Paints::segment`]), fading to the alarm
/// colour's as it nears the `alarm` choice.
///
/// [`Paints::segment`]: crate::Paints::segment
pub fn highlight(p: &Palette, alarm: Option<usize>, at: f32) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let on_alarm = alarm.map_or(0.0, |alarm| {
        (1.0 - (at - alarm as f32).abs()).clamp(0.0, 1.0)
    });
    let (fill, ink) = match paint(p, |paints| paints.segment) {
        Some(fill) => (fill, p.text),
        None => (p.acc, p.on_acc),
    };
    (mix(fill, p.fail, on_alarm), mix(ink, p.on_fail, on_alarm))
}

/// What the control remembers: where its highlight is and how far it is in, which choice it last
/// brought into sight, and its scroll.
struct Mark {
    slide: Motion,
    shown: Motion,
    revealed: Option<usize>,
    scroll: ScrollHandle,
}

impl Segmented {
    /// `label` says what it chooses (its accessible name). Each option is `(key, words)`: its
    /// segment's id is `{id}-{key}`. More than [`MAX_CHOICES`] options is a defect: it panics.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = (&'static str, &'static str)>,
        chosen: usize,
    ) -> Self {
        let options: Vec<(SharedString, SharedString)> = options
            .into_iter()
            .map(|(key, words)| (key.into(), words.into()))
            .collect();
        assert!(
            options.len() <= MAX_CHOICES,
            "a segmented control takes at most four choices; more is a Select"
        );
        Self {
            id: id.into(),
            label: label.into(),
            options,
            chosen: Some(chosen),
            shrinks: false,
            stretched: None,
            disabled: false,
            unavailable: None,
            alarm: None,
            unkept: Vec::new(),
            number: None,
            pictures: Vec::new(),
            on_choose: None,
        }
    }

    /// A choice among any number of words, where none may be chosen (`None`). It is the
    /// application that unchooses: a click or a key only ever chooses. Without the room for its
    /// words it scrolls sideways. Segments and `on_choose` are [`Segmented::new`]'s.
    pub fn optional<K: Into<SharedString>, W: Into<SharedString>>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = (K, W)>,
        chosen: Option<usize>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options
                .into_iter()
                .map(|(key, words)| (key.into(), words.into()))
                .collect(),
            chosen,
            shrinks: true,
            stretched: None,
            disabled: false,
            unavailable: None,
            alarm: None,
            unkept: Vec::new(),
            number: None,
            pictures: Vec::new(),
            on_choose: None,
        }
    }

    /// The choice at `index` is a number: `written(value)` in place of its words, between a "-"
    /// (`<id>-less`) and a "+" (`<id>-more`) that keep it within `limits`. `on_step` is told the
    /// number either asks for, or the up and down arrows while it is the chosen one: the
    /// application keeps it and makes it the choice, as a step of a number that was not chosen
    /// chooses it too. A click on the number itself is `on_choose`'s. There is one at most.
    pub fn number<W: Into<SharedString>>(
        mut self,
        index: usize,
        value: i64,
        limits: RangeInclusive<i64>,
        written: impl Fn(i64) -> W,
        on_step: impl Fn(i64, &mut Window, &mut App) + 'static,
    ) -> Self {
        if let Some((_, words)) = self.options.get_mut(index) {
            *words = written(value).into();
            self.number = Some(Number {
                index,
                value,
                widest: [*limits.start(), *limits.end()].map(|end| written(end).into()),
                limits,
                on_step: Arc::new(on_step),
            });
        }
        self
    }

    /// The choice at `index` is drawn in the alarm colour when it is the chosen one.
    pub fn alarm(mut self, index: usize) -> Self {
        self.alarm = Some(index);
        self
    }

    /// As wide as `width`, its segments sharing it: in a panel, whose width it takes. Words that do
    /// not fit it scroll as they would.
    pub(crate) fn stretched(mut self, width: Pixels) -> Self {
        self.stretched = Some(width);
        self
    }

    /// Faded, and a click does nothing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The choice at `index` is shown faded (over [`HOVER`], as it becomes so and back), and a
    /// click or a hover on it does nothing: it cannot be taken here (the line beside the control
    /// says why).
    pub fn unavailable(mut self, index: usize) -> Self {
        self.unavailable = Some(index);
        self
    }

    /// The choice at `index` holds something that is not kept: a dot in its corner says it, whether
    /// it is the chosen one or not. `words` are its description to a screen reader. Several may.
    pub fn unkept(mut self, index: usize, words: impl Into<SharedString>) -> Self {
        self.unkept.push((index, words.into()));
        self
    }

    /// A picture of the application's before the words of the choice at `index`, `<id>-<key>-leading`:
    /// 22 px, or what the control has room for.
    pub fn picture(mut self, index: usize, picture: Picture) -> Self {
        self.pictures.push((index, picture));
        self
    }

    /// Called with the index of the segment clicked or reached by a key, when it is not the
    /// chosen one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let look = look();
        let height = f32::from(look.sizes.segmented);
        let pad = f32::from(look.sizes.segment_padding);
        let border = f32::from(look.border);
        let count = self.options.len();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        let mark = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "slide".into()),
            cx,
            |_, _| Mark {
                slide: Motion::settled(chosen.unwrap_or(0) as f32),
                shown: Motion::settled(if chosen.is_some() { 1.0 } else { 0.0 }),
                revealed: None,
                scroll: ScrollHandle::new(),
            },
        );
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let (slide, shown, scroll) = mark.update(cx, |mark, _| {
            let target = if chosen.is_some() { 1.0 } else { 0.0 };
            if let Some(chosen) = chosen {
                let to = chosen as f32;
                if mark.shown.value(now) == 0.0 {
                    // It was gone: it comes back where it is wanted, sliding from nowhere.
                    mark.slide = Motion::settled(to);
                } else if mark.slide.target() != to {
                    mark.slide.animate(to, PANEL, now, reduce);
                }
            }
            if mark.shown.target() != target {
                mark.shown.animate(target, PANEL, now, reduce);
            }
            (mark.slide, mark.shown, mark.scroll.clone())
        });
        if slide.is_running(now) || shown.is_running(now) {
            window.request_animation_frame();
        }
        let at = slide.value(now);
        let shown = shown.value(now);
        crate::seen::note(&part(&self.id, "mark"), shown);
        // Each segment is as wide as its words: the highlight slides from one place and width to
        // the other's.
        let face = control_font();
        let text = px(drawn(FontRole::Control, TEXT));
        // The buttons of a number are as high as its segment.
        let step_side = height - 2. * INSET - 2. * border;
        let picture_side = side_in(step_side + 2.);
        let mut widths: Vec<f32> = self
            .options
            .iter()
            .enumerate()
            .map(|(index, (_, words))| {
                let run = TextRun {
                    len: words.len(),
                    font: face.clone(),
                    color: p.text,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = window
                    .text_system()
                    .shape_line(words.clone(), text, &[run], None);
                let picture = match self.pictures.iter().any(|(at, _)| *at == index) {
                    true => f32::from(picture_side) + BESIDE,
                    false => 0.,
                };
                (f32::from(line.width) + picture + 2. * pad).ceil()
            })
            .collect();
        if let Some(number) = &self.number {
            let ends = widest(number.widest.clone(), TEXT, FontWeight::NORMAL, window);
            let words = widths[number.index].max(ends + 2. * pad);
            widths[number.index] = words + 2. * step_side;
        }
        if let Some(width) = self.stretched {
            let inner = f32::from(width) - 2. * INSET - 2. * border;
            let each = inner / count.max(1) as f32;
            let more = (inner - widths.iter().sum::<f32>()).max(0.) / count.max(1) as f32;
            // The same width each, unless one's words need more.
            let same = widths.iter().all(|width| *width <= each);
            for width in &mut widths {
                *width = if same { each } else { *width + more };
            }
        }
        let lefts: Vec<f32> = widths
            .iter()
            .scan(0., |left, width| {
                let at = *left;
                *left += width;
                Some(at)
            })
            .collect();
        let (low, high) = (at.floor() as usize, at.ceil() as usize);
        let (low, high) = (
            low.min(widths.len().saturating_sub(1)),
            high.min(widths.len().saturating_sub(1)),
        );
        let between = at - at.floor();
        let lerp = |a: f32, b: f32| a + (b - a) * between;
        let highlight_left = lerp(lefts[low], lefts[high]);
        let highlight_width = lerp(widths[low], widths[high]);
        let (fill, ink) = highlight(&p, self.alarm, at);
        crate::seen::note_colour(&part(&self.id, "mark"), fill);
        let on_choose: Option<Arc<OnChoose>> = self.on_choose.map(Arc::new);
        let disabled = self.disabled;
        let unavailable = self.unavailable;
        // What a step of the number does; nothing at its limit, nor while it cannot be taken.
        let step = |steps: i64| {
            let number = self.number.as_ref()?;
            if disabled || unavailable == Some(number.index) {
                return None;
            }
            let to = stepped(number.value, steps, 1, &number.limits)?;
            let on_step = number.on_step.clone();
            Some(move |window: &mut Window, cx: &mut App| on_step(to, window, cx))
        };
        // Kept in sight while the choice moves; the person's own scroll is left alone otherwise.
        let view = f32::from(scroll.bounds().size.width);
        let revealed = mark.read(cx).revealed;
        if chosen.is_some() && view > 0. && (slide.is_running(now) || revealed != chosen) {
            let scrolled = -f32::from(scroll.offset().x);
            let to = scrolled
                .min(highlight_left)
                .max(highlight_left + highlight_width - view);
            scroll.set_offset(gpui_kit::point(px(-to), scroll.offset().y));
            if !slide.is_running(now) {
                mark.update(cx, |mark, _| mark.revealed = chosen);
            }
        }
        let name = |key: &SharedString| match &self.id {
            ElementId::Name(name) => ElementId::Name(format!("{name}-{key}").into()),
            other => ElementId::NamedChild(Arc::new(other.clone()), key.clone()),
        };
        let segments = self
            .options
            .iter()
            .enumerate()
            .map(|(index, (key, words))| {
                // How near the highlight is to this segment: 1 on it, 0 a segment away or more.
                let near = (1.0 - (at - index as f32).abs()).clamp(0.0, 1.0) * shown;
                let on_choose = on_choose.clone();
                let counted = self.number.as_ref().is_some_and(|n| n.index == index);
                let own_width = match counted {
                    true => widths[index] - 2. * step_side,
                    false => widths[index],
                };
                let mut segment = div()
                    .id(name(key))
                    .named(Role::RadioButton, words.clone())
                    .aria_selected(chosen == Some(index))
                    .toggled(chosen == Some(index))
                    .relative()
                    .flex_none()
                    .w(px(own_width))
                    .h(px(height - 2. * INSET - 2. * border))
                    .flex()
                    .items_center()
                    .justify_center()
                    .whitespace_nowrap()
                    .corners(Round::Small.or(px(6.)))
                    .control_face()
                    .text_in(FontRole::Control, TEXT);
                if let Some((_, picture)) = self.pictures.iter().find(|(at, _)| *at == index) {
                    let id = part(&name(key), "leading");
                    segment =
                        segment
                            .gap(px(BESIDE))
                            .child(picture.seat(id, picture_side, window, cx));
                }
                segment = if counted {
                    let id = part(&name(key), "number");
                    let fading = changed(&id, words, window, cx);
                    crate::seen::note(&id, fading);
                    segment.child(div().opacity(fading).child(words.clone()))
                } else {
                    segment.child(words.clone())
                };
                let unkept = self.unkept.iter().find(|(at, _)| *at == index);
                if let Some((_, words)) = unkept {
                    segment = segment.aria_description(words.clone());
                }
                let dot = part(&name(key), "dot");
                let dotted = fade(dot.clone(), unkept.is_some(), PANEL, window, cx);
                crate::seen::note(&dot, dotted);
                if dotted > 0.0 {
                    segment = segment.child(
                        div()
                            .id(dot)
                            .absolute()
                            .top(px(DOT_INSET))
                            .right(px(DOT_INSET))
                            .size(px(DOT))
                            .opacity(dotted)
                            .surface(Surface::full().fill(mix(p.text, ink, near)))
                            .test_support(),
                    );
                }
                let taken = unavailable == Some(index);
                // Faded over HOVER as it becomes unavailable, and back: never at once.
                let gone = fade(name(key), taken, HOVER, window, cx);
                segment = segment.opacity(1.0 - UNAVAILABLE * gone);
                if !disabled
                    && !taken
                    && chosen != Some(index)
                    && let Some(on_choose) = on_choose
                {
                    segment = segment
                        .cursor_pointer()
                        .clicked(window, move |_, window, cx| on_choose(index, window, cx));
                } else {
                    segment = segment.idle(disabled || taken);
                }
                let segment = if taken {
                    // It cannot be taken, so the pointer moves nothing on it.
                    segment
                        .text_color(mix(p.mute, ink, near))
                        .test_support()
                        .into_any_element()
                } else {
                    hoverable(segment, move |d, hover| {
                        d.text_color(mix(mix(p.mute, p.text, hover), ink, near))
                    })
                    .into_any_element()
                };
                if !counted {
                    return segment;
                }
                let face = StepFace {
                    side: step_side,
                    rest: mix(p.mute, ink, near),
                    lit: mix(p.text, ink, near),
                    fill: mix(hover_over(&p), ink.opacity(0.16), near),
                };
                let mut button = |what: &str, glyph: Icon, does: &str, steps: i64| {
                    let name = format!("{does} {}", self.label).into();
                    let id = part(&self.id, what);
                    step_button(id, name, glyph, face, step(steps), window, cx)
                };
                let less = button("less", Icon::Minus, "Decrease", -1);
                let more = button("more", Icon::Plus, "Increase", 1);
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(less)
                    .child(segment)
                    .child(more)
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        let inner = widths.iter().sum::<f32>();
        // Border-box: the border takes its width on each side.
        let width = inner + 2. * INSET + 2. * border;
        let focus = window
            .use_keyed_state(
                ElementId::NamedChild(Arc::new(self.id.clone()), "focus".into()),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone()
            .tab_stop(!disabled);
        let (ring, ring_ink) = focus_ring(&self.id, &focus, window, cx);
        // The keys go round the ones that can be taken.
        let takeable: Vec<usize> = (0..count)
            .filter(|index| unavailable != Some(*index))
            .collect();
        let keys = on_choose.clone().filter(|_| !disabled);
        let on_number = self
            .number
            .as_ref()
            .is_some_and(|n| chosen == Some(n.index));
        let (up, down) = (step(1), step(-1));
        let (watch, on_wheel) = keeps_wheel(&scroll, window.line_height());
        // Without the room, a frame more brings the chosen one into sight, once it is measured.
        // With no width at all there is no sight to bring it into: no frame would end the wait.
        let measure = {
            let (mark, scroll) = (mark.clone(), scroll.clone());
            canvas(
                |_, _, _| (),
                move |bounds, (), window, cx| {
                    let cut = inner + 2. * INSET > f32::from(bounds.size.width) + 0.5;
                    let seen = scroll.bounds().size.width > px(0.);
                    if cut && seen && chosen.is_some() && mark.read(cx).revealed != chosen {
                        window.request_animation_frame();
                    }
                },
            )
            .absolute()
            .size_full()
        };
        let row = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w(px(inner))
            .h(px(height - 2. * border))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(
                div()
                    .id(part(&self.id, "mark"))
                    .absolute()
                    .top(px(INSET))
                    .left(px(highlight_left))
                    .w(px(highlight_width))
                    .h(px(height - 2. * INSET - 2. * border))
                    .surface(Surface::new(Round::Small.or(px(6.))).fill(fill.opacity(shown)))
                    .test_support(),
            )
            .children(segments);
        let mut control = div()
            .id(self.id.clone())
            .named(Role::RadioGroup, self.label.clone())
            .relative()
            .flex()
            .items_center()
            .px(px(INSET))
            .w(px(width))
            .h(px(height))
            .surface(
                Surface::new(Round::Control.or(px(8.)))
                    .fill(p.field)
                    .line(p.field_line),
            )
            .child(
                div()
                    .id(part(&self.id, "scroll"))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .on_scroll(on_wheel)
                    .child(row)
                    .test_support(),
            )
            .child(measure)
            .child(watch)
            .children(crate::follow::stop(focus.is_focused(window)));
        control = if self.shrinks {
            control.min_w_0().max_w_full()
        } else {
            control.flex_none()
        };
        if ring > 0.0 {
            control = control.child(
                div().absolute().inset(px(-FOCUS_GAP)).surface(
                    Surface::new(Round::Control.or(px(8.)).grown(FOCUS_GAP))
                        .ring(ring_ink.opacity(ring)),
                ),
            );
        }
        if on_number && !disabled {
            // Before the keys of the choices: up and down are the number's, at its limit too.
            control = control.capture_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let act = match event.keystroke.key.as_str() {
                    "up" => &up,
                    "down" => &down,
                    _ => return,
                };
                cx.stop_propagation();
                if let Some(act) = act {
                    act(window, cx);
                }
            });
        }
        if let Some(on_choose) = keys {
            control = control.on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() || takeable.is_empty() {
                    return;
                }
                let (first, last) = (takeable[0], takeable[takeable.len() - 1]);
                let to = match event.keystroke.key.as_str() {
                    "left" | "up" => takeable
                        .iter()
                        .rev()
                        .find(|index| chosen.is_some_and(|chosen| **index < chosen))
                        .copied()
                        .unwrap_or(last),
                    "right" | "down" => takeable
                        .iter()
                        .find(|index| chosen.is_none_or(|chosen| **index > chosen))
                        .copied()
                        .unwrap_or(first),
                    "home" => first,
                    "end" => last,
                    _ => return,
                };
                cx.stop_propagation();
                if chosen != Some(to) {
                    on_choose(to, window, cx);
                }
            });
        }
        if disabled {
            control = control.opacity(0.35);
        }
        control
            .test_support()
            // After `test_support`, which tells a test only of a focus given from there on.
            .track_focus(&focus)
    }
}
