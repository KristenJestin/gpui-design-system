//! `Switch`: one thing on or off, its label drawn beside it and an optional hint under the label.
//! A click on the track or on the words toggles it; one that is a stop of the Tab key
//! ([`Switch::tab_stop`]) is toggled by Space and Enter too, a ring around its track while the
//! keyboard is on it.

use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    div, px,
};

use crate::a11y::Says as _;
use crate::button::FOCUS_GAP;
use crate::color::mix;
use crate::interact::{fade, feel, focus_ring, wire};
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PANEL};
use crate::theme::palette;
use crate::tokens::tokens;
use crate::typography::{FontRole, Type as _, lowered};

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    label: SharedString,
    is_labelled: bool,
    hint: Option<SharedString>,
    disabled: bool,
    stop: bool,
    on_click: Option<OnClick>,
}

impl Switch {
    /// `label` says what it switches, drawn beside it: the switch `id`, its track `<id>-track`,
    /// its knob `<id>-knob`, its label `<id>-label` and its hint `<id>-hint`.
    pub fn new(id: impl Into<ElementId>, on: bool, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            on,
            label: label.into(),
            is_labelled: true,
            hint: None,
            disabled: false,
            stop: false,
            on_click: None,
        }
    }

    /// Its label is said and not drawn, for a row that already writes the name of what it switches.
    pub fn unlabelled(mut self) -> Self {
        self.is_labelled = false;
        self
    }

    /// One line under the label: what being on does.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Faded, and a click does nothing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A stop of the Tab key by itself, unless it is disabled. A press leaves the focus where it was.
    pub fn tab_stop(mut self) -> Self {
        self.stop = true;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

/// `id`'s part named `name`: `<id>-track`, `<id>-knob`…
fn part_of(id: &ElementId, name: &'static str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.into()),
    }
}

/// The track's height and width, and how much smaller the knob is than the track.
const HEIGHT: f32 = 18.;
const WIDTH: f32 = 30.;
const AROUND: f32 = 6.;

/// A switch's track and knob alone, for a row that is the switch's whole hit area (an entry of a
/// menu): the knob slides over [`PANEL`] to `on` and the colours fade along it, `hover` (0 to 1)
/// warming the track as the pointer does a switch's own. It stands `lower` px lower than on a
/// line of the kit's own size. The track, 18 px high unless the application says otherwise, is
/// `<id>-track`, the knob `<id>-knob`.
pub(crate) fn track(
    id: &ElementId,
    on: bool,
    hover: f32,
    lower: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + ParentElement {
    let p = palette(cx);
    // 0 is off, 1 is on: the knob slides and the colours fade along it.
    let slide = window.use_keyed_state(
        ElementId::NamedChild(Arc::new(id.clone()), "slide".into()),
        cx,
        |_, _| Motion::settled(if on { 1.0 } else { 0.0 }).small(),
    );
    let t = cx.background_executor().now();
    let target = if on { 1.0 } else { 0.0 };
    if slide.read(cx).target() != target {
        let reduce = cx.reduce_motion();
        slide.update(cx, |m, _| m.animate(target, PANEL, t, reduce));
    }
    let motion = *slide.read(cx);
    if motion.is_running(t) {
        window.request_animation_frame();
    }
    let at = motion.value(t);
    let off_track = p.card2;
    let on_track = mix(p.acc, p.on_acc, 0.08 * hover);
    let track = mix(off_track, on_track, at);
    let knob = mix(p.faint_over(1.), p.on_acc, at);
    // The border is always there so the knob's place does not depend on the state; it
    // melts into the track as the switch turns on.
    let border = mix(mix(p.line2, p.focus_line, hover), on_track, at);
    // The knob sits inside the border: its travel and its place are what the border leaves.
    let line = f32::from(look().border);
    let height = tokens().height().switch.map_or(HEIGHT, f32::from);
    let width = (WIDTH * height / HEIGHT).round();
    let size = height - AROUND;
    let travel = width - 2. * line - 2. * 2. - size;
    div()
        .id(part_of(id, "track"))
        .relative()
        .flex_none()
        .mt(px(1. - (height - HEIGHT) / 2. + lower))
        .w(px(width))
        .h(px(height))
        .surface(Surface::full().fill(track).line(border))
        .child(
            div()
                .id(part_of(id, "knob"))
                .absolute()
                .top(px((height - 2. * line - size) / 2.))
                .left(px(2. + travel * at))
                .size(px(size))
                .corners(Radius::Full)
                .bg(knob)
                .test_support(),
        )
        .test_support()
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let (state, now) = feel(&self.id, window, cx);
        let lower = lowered(FontRole::Ui, 13., 20.);
        let focus = self.stop.then(|| {
            window
                .use_keyed_state(part_of(&self.id, "focus"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
                .tab_stop(!self.disabled)
        });
        let ring = focus.as_ref().and_then(|focus| {
            let (ring, ink) = focus_ring(&self.id, focus, window, cx);
            (ring > 0.).then(|| {
                // As high as the track, wherever it is on its line.
                div()
                    .absolute()
                    .inset(px(-FOCUS_GAP))
                    .surface(Surface::full().ring(ink.opacity(ring)))
            })
        });
        let track = track(&self.id, self.on, now.hover, lower, window, cx).children(ring);
        let part = |name: &'static str| part_of(&self.id, name);
        let has_words = self.is_labelled || self.hint.is_some();
        let words = div()
            .flex()
            .flex_col()
            .min_w_0()
            .children(self.is_labelled.then(|| {
                div()
                    .id(part("label"))
                    .says_again(self.label.clone())
                    .text_lines(FontRole::Ui, 13., 20.)
                    .medium()
                    .text_color(p.text)
                    .child(self.label.clone())
                    .test_support()
            }))
            .children(self.hint.map(|hint| {
                div()
                    .id(part("hint"))
                    .says(hint.clone())
                    .text_lines(FontRole::Ui, 12., 17.)
                    .text_color(p.faint)
                    .child(hint)
                    .test_support()
            }));
        let mut switch = div()
            .id(self.id.clone())
            .named(Role::Switch, self.label.clone())
            .aria_selected(self.on)
            .toggled(self.on)
            .flex()
            .items_start()
            .gap(px(10.))
            .py(px(6.))
            .child(track)
            .children(has_words.then_some(words));
        // Enabled or not is a state: it fades over HOVER instead of switching.
        let enabled = fade(part("enabled"), !self.disabled, HOVER, window, cx);
        if enabled < 1.0 {
            switch = switch.opacity(0.35 + 0.65 * enabled);
        }
        if !self.disabled
            && let Some(on_click) = self.on_click
        {
            switch = switch.cursor_pointer().clicked(window, on_click);
        } else {
            switch = switch.idle(self.disabled);
        }
        if let Some(focus) = &focus {
            switch = switch
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .children(crate::follow::stop(focus.is_focused(window)));
        }
        wire(switch, state, false)
            .test_support()
            // After `test_support`, which tells a test only of a focus given from there on.
            .when_some(focus, |d, focus| d.track_focus(&focus))
    }
}
