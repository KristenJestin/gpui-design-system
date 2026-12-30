//! `Split`: two panes and the line between them, which is dragged to change the size of one of
//! them: its width side by side, its height one above the other. The other pane takes what is
//! left.
//!
//! The size is the application's, given at each frame with a least and a most, and told of what
//! is asked by [`on_resize`](Split::on_resize): [`SplitChange::Changing`] while the line is
//! dragged or an arrow is held, then one [`SplitChange::Done`], which is what to keep. What is
//! asked never leaves the limits. A size given outside them (a window that became smaller) is
//! drawn within them and nothing is said, so that the application's own size is there again once
//! there is room. Should the most be under the least (no room for the least of both panes), the
//! least wins: the sized pane keeps it and the other one gives way.
//!
//! The line is as wide as the look's border, and what takes the pointer is wider, over both panes
//! and without moving them: the cursor says it. While it is dragged the pointer is followed
//! everywhere, nothing else of the window takes it, and a release outside of the window ends the
//! drag. Escape gives back the size from before.
//!
//! The line is one stop of the Tab key: the arrows move it by a step (Shift: ten), Home and End go
//! to the least and the most, and two clicks give the usual size back when there is one. A size
//! the hand did not drag (a key, two clicks, the application's own change) is reached over
//! [`PANEL`](crate::motion::PANEL), or at once with reduced motion; a drag, and limits that change, are followed at once.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, InteractiveElement, IntoElement, Orientation,
    ParentElement, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::line::{Given, Limits, Line, OnAsk, followed, sheet, wired};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::HOVER;
use crate::theme::palette;
use crate::tokens::Round;

/// How wide what takes the pointer is, around the line.
const GRAB: f32 = 9.;
/// What an arrow moves the line by, unless told; with Shift, ten times that.
const STEP: f32 = 10.;

/// A change of the size asked for, with the size it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitChange {
    /// The line is still moving: dragged, or an arrow held.
    Changing(Pixels),
    /// Where it ended: what to keep.
    Done(Pixels),
}

impl SplitChange {
    pub fn size(self) -> Pixels {
        match self {
            Self::Changing(size) | Self::Done(size) => size,
        }
    }
}

/// Which pane the size is that of, and so how the two are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitPane {
    /// The one on the left, the two side by side.
    #[default]
    Left,
    /// The one on the right, the two side by side.
    Right,
    /// The one above, the two one above the other.
    Above,
    /// The one below, the two one above the other.
    Below,
}

impl SplitPane {
    fn stacked(self) -> bool {
        matches!(self, Self::Above | Self::Below)
    }

    /// Whether it comes after the line, which then grows it by going back.
    pub(crate) fn after(self) -> bool {
        matches!(self, Self::Right | Self::Below)
    }

    pub(crate) fn along(self, at: Point<Pixels>) -> f32 {
        f32::from(if self.stacked() { at.y } else { at.x })
    }

    /// What `key` does to the size, in steps.
    pub(crate) fn steps(self, key: &str) -> Option<f32> {
        let forth = match (self.stacked(), key) {
            (false, "right") | (true, "down") => 1.,
            (false, "left") | (true, "up") => -1.,
            _ => return None,
        };
        Some(if self.after() { -forth } else { forth })
    }
}

type OnResize = Rc<dyn Fn(SplitChange, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    label: SharedString,
    size: Pixels,
    min: Pixels,
    max: Option<Pixels>,
    usual: Option<Pixels>,
    step: Pixels,
    sized: SplitPane,
    pane: Option<AnyElement>,
    rest: Option<AnyElement>,
    on_resize: Option<OnResize>,
}

impl Split {
    /// The split `id` whose sized pane is `size` wide (high, one above the other): its line
    /// `<id>-line`, what takes the pointer `<id>-handle`, its panes `<id>-pane` (the sized one)
    /// and `<id>-rest`. `label` is what an accessibility client calls the line: what it sizes.
    /// Give it a size: it fills what holds it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, size: Pixels) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size,
            min: px(0.),
            max: None,
            usual: None,
            step: px(STEP),
            sized: SplitPane::Left,
            pane: None,
            rest: None,
            on_resize: None,
        }
    }

    /// The pane the size is that of.
    pub fn pane(mut self, pane: impl IntoElement) -> Self {
        self.pane = Some(pane.into_any_element());
        self
    }

    /// The other pane, which takes what is left.
    pub fn rest(mut self, rest: impl IntoElement) -> Self {
        self.rest = Some(rest.into_any_element());
        self
    }

    /// Where the sized pane is: on the left unless told.
    pub fn sized(mut self, sized: SplitPane) -> Self {
        self.sized = sized;
        self
    }

    /// The least the sized pane can be (0 unless told).
    pub fn min(mut self, min: Pixels) -> Self {
        self.min = min;
        self
    }

    /// The most it can be: what the window has, less the least of the other pane.
    pub fn max(mut self, max: Pixels) -> Self {
        self.max = Some(max);
        self
    }

    /// The size two clicks on the line give back.
    pub fn usual(mut self, usual: Pixels) -> Self {
        self.usual = Some(usual);
        self
    }

    /// What an arrow adds or takes away (10 px unless told).
    pub fn step(mut self, step: Pixels) -> Self {
        self.step = step;
        self
    }

    pub fn on_resize(mut self, f: impl Fn(SplitChange, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Split {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let limits = Limits {
            min: f32::from(self.min).max(0.),
            max: self.max.map_or(f32::INFINITY, f32::from),
        };
        let given = f32::from(self.size);
        let sized = self.sized;
        let step = f32::from(self.step);
        let usual = self.usual.map(f32::from);
        let on_ask = self.on_resize.map(|on_resize| {
            Rc::new(
                move |size: f32, done: bool, window: &mut Window, cx: &mut App| {
                    let change = if done {
                        SplitChange::Done(px(size))
                    } else {
                        SplitChange::Changing(px(size))
                    };
                    on_resize(change, window, cx);
                },
            ) as OnAsk
        });
        let held_line = Line::keep(
            part(&self.id, "split"),
            Given {
                value: given,
                limits,
                step,
                usual,
                axis: sized,
                share: false,
                on_ask,
            },
            window,
            cx,
        );
        let (drawn, dragging) = (held_line.at, held_line.dragging);
        let focus = held_line.focus.clone();

        let stacked = sized.stacked();
        let border = look().border;
        let cursor = if stacked {
            CursorStyle::ResizeUpDown
        } else {
            CursorStyle::ResizeLeftRight
        };
        let pane = |name: &str, content: Option<AnyElement>| {
            div()
                .id(part(&self.id, name))
                .flex()
                .flex_col()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .children(content)
        };
        let first = pane("pane", self.pane)
            .flex_none()
            .map(|d| match stacked {
                true => d.w_full().h(px(drawn)),
                false => d.h_full().w(px(drawn)),
            })
            .test_support();
        let second = pane("rest", self.rest)
            .flex_1()
            .map(|d| match stacked {
                true => d.w_full(),
                false => d.h_full(),
            })
            .test_support();
        // The room the line takes between the two; it is drawn by the handle, over them.
        let room = div().flex_none().map(|d| match stacked {
            true => d.w_full().h(border),
            false => d.h_full().w(border),
        });
        let mut parts = vec![
            first.into_any_element(),
            room.into_any_element(),
            second.into_any_element(),
        ];
        if sized.after() {
            parts.reverse();
        }

        let line_id = part(&self.id, "line");
        let held = fade(part(&self.id, "held"), dragging, HOVER, window, cx);
        let (ring, ring_ink) = focus_ring(&self.id, &focus, window, cx);
        let grab = px(GRAB).max(border);
        let aside = px(drawn) - (grab - border) / 2.;
        let mut handle = div()
            .id(part(&self.id, "handle"))
            .named(Role::Splitter, self.label.clone())
            .aria_orientation(if stacked {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            })
            .aria_numeric_value(f64::from(limits.fit(given)))
            .aria_min_numeric_value(f64::from(limits.min))
            .aria_numeric_value_step(f64::from(step))
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .map(|d| match (sized, stacked) {
                (SplitPane::Left, _) => d.top_0().bottom_0().left(aside).w(grab),
                (SplitPane::Right, _) => d.top_0().bottom_0().right(aside).w(grab),
                (SplitPane::Above, _) => d.left_0().right_0().top(aside).h(grab),
                (SplitPane::Below, _) => d.left_0().right_0().bottom(aside).h(grab),
            })
            .cursor(cursor);
        if limits.max.is_finite() {
            handle = handle.aria_max_numeric_value(f64::from(limits.fit(limits.max)));
        }
        let handle = wired(handle, &held_line.line, 1., window);
        let handle = hoverable(handle, move |d, hover| {
            let on = hover.max(held);
            let ink = mix(p.line, p.mute, on);
            crate::seen::note(&line_id, on);
            crate::seen::note_colour(&line_id, ink);
            let line = div().id(line_id).bg(ink).map(|d| match stacked {
                true => d.w_full().h(border),
                false => d.h_full().w(border),
            });
            d.surface(Surface::new(Round::Small.or(px(4.))).ring(ring_ink.opacity(ring)))
                .child(line.test_support())
        })
        .track_focus(Some(focus));

        let listening = followed(&held_line, cursor);
        let sheet = sheet(part(&self.id, "sheet"), &held_line, window);

        div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .flex()
            .when(stacked, |d| d.flex_col())
            .overflow_hidden()
            .children(parts)
            .child(listening)
            .child(handle)
            .children(sheet)
            .test_support()
    }
}
