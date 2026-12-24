//! `Curtain`: two versions of a picture, one over the other, and a line carried across them: the
//! first one on its left, the second on its right. Nothing is resized nor moved: each side keeps
//! the bounds of the whole and is only clipped at the line, so a side that is costly to draw is
//! asked no more than to be drawn. Where a [`Split`](crate::Split) gives each side its own room,
//! this one gives both the same.
//!
//! The place of the line is the application's, a share of the width from 0 to 1, given at each
//! frame and told of what is asked by [`on_move`](Curtain::on_move):
//! [`CurtainChange::Changing`] while the line is dragged or an arrow is held, then one
//! [`CurtainChange::Done`], which is what to keep.
//!
//! Only the line and a narrow band around it take the pointer: a press anywhere else goes to the
//! side that shows there. The line is dragged as a `Split`'s is: the pointer is followed
//! everywhere, a release outside of the window ends the drag and Escape gives back the place from
//! before. It is one stop of the Tab key: the arrows move it by a hundredth (Shift: ten), Home and
//! End go to the edges, and two clicks give the middle back.
//!
//! The line is white between two dark edges, whatever the theme: what it has to be seen on is the
//! picture. The names of the sides, when given, sit in the bottom corners and fade while the line
//! is over them.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, CursorStyle, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, InteractiveElement, IntoElement, LayoutId,
    Orientation, ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, TestSupportExt, Window, canvas, div, point, px, relative, size,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::line::{Given, Limits, Line, OnAsk, followed, sheet, wired};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::HOVER;
use crate::split::SplitPane;
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

/// The knob, in the middle of the line's height; the band that takes the pointer is as wide.
const KNOB: f32 = 28.;
/// The two bars drawn in the knob.
const BAR: (f32, f32, f32) = (2., 10., 4.);
/// What an arrow moves the line by, as a share of the width.
const STEP: f32 = 0.01;
/// The room around a name, to the edges and to the line.
const NAME_ASIDE: f32 = 12.;
const NAME_NEAR: f32 = 8.;

/// A change of the place of the line asked for, as a share of the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurtainChange {
    /// The line is still moving: dragged, or an arrow held.
    Changing(f32),
    /// Where it ended: what to keep.
    Done(f32),
}

impl CurtainChange {
    pub fn share(self) -> f32 {
        match self {
            Self::Changing(share) | Self::Done(share) => share,
        }
    }
}

type OnMove = Rc<dyn Fn(CurtainChange, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Curtain {
    id: ElementId,
    label: SharedString,
    share: f32,
    before: Option<AnyElement>,
    after: Option<AnyElement>,
    names: Option<(SharedString, SharedString)>,
    on_move: Option<OnMove>,
}

impl Curtain {
    /// The curtain `id` with its line at `share` of the width: the line `<id>-line`, what takes
    /// the pointer `<id>-handle`, its sides `<id>-before` and `<id>-after`. `label` is what an
    /// accessibility client calls the line. Give it a size: it fills what holds it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, share: f32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            share,
            before: None,
            after: None,
            names: None,
            on_move: None,
        }
    }

    /// The first version, which shows on the left of the line.
    pub fn before(mut self, before: impl IntoElement) -> Self {
        self.before = Some(before.into_any_element());
        self
    }

    /// The second one, which shows on its right.
    pub fn after(mut self, after: impl IntoElement) -> Self {
        self.after = Some(after.into_any_element());
        self
    }

    /// What the two are called, written in the bottom left and bottom right corners
    /// (`<id>-before-name`, `<id>-after-name`).
    pub fn names(
        mut self,
        before: impl Into<SharedString>,
        after: impl Into<SharedString>,
    ) -> Self {
        self.names = Some((before.into(), after.into()));
        self
    }

    pub fn on_move(mut self, f: impl Fn(CurtainChange, &mut Window, &mut App) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }
}

/// Where the two names were laid out.
#[derive(Default)]
struct Names([Bounds<Pixels>; 2]);

impl RenderOnce for Curtain {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let limits = Limits { min: 0., max: 1. };
        let on_ask = self.on_move.map(|on_move| {
            Rc::new(
                move |share: f32, done: bool, window: &mut Window, cx: &mut App| {
                    let change = if done {
                        CurtainChange::Done(share)
                    } else {
                        CurtainChange::Changing(share)
                    };
                    on_move(change, window, cx);
                },
            ) as OnAsk
        });
        let share = if self.share.is_finite() {
            self.share
        } else {
            0.5
        };
        let held_line = Line::keep(
            part(&self.id, "curtain"),
            Given {
                value: share,
                limits,
                step: STEP,
                usual: Some(0.5),
                axis: SplitPane::Left,
                share: true,
                on_ask,
            },
            window,
            cx,
        );
        let (at, dragging) = (held_line.at, held_line.dragging);
        let focus = held_line.focus.clone();
        let cursor = CursorStyle::ResizeLeftRight;

        let side = |name: &str, content: Option<AnyElement>| {
            div()
                .id(part(&self.id, name))
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .children(content)
                .test_support()
        };
        // Each is clipped to its own side of the line, so that it takes the pointer there alone.
        let first = Uncovered::new(side("before", self.before), 0., at);
        let second = Uncovered::new(side("after", self.after), at, 1.);

        let names = self.names.map(|(before, after)| {
            let laid =
                window.use_keyed_state(part(&self.id, "names"), cx, |_, _: &mut Context<Names>| {
                    Names::default()
                });
            let frame = held_line.frame.get();
            let line_x = frame.left() + frame.size.width * at;
            [("before-name", before), ("after-name", after)]
                .into_iter()
                .enumerate()
                .map(|(side, (name, text))| {
                    let id = part(&self.id, name);
                    let bounds = laid.read(cx).0[side];
                    let over = bounds.size.width > px(0.)
                        && line_x >= bounds.left() - px(NAME_NEAR)
                        && line_x <= bounds.right() + px(NAME_NEAR);
                    let shown = 1. - fade(part(&id, "over"), over, HOVER, window, cx);
                    crate::seen::note(&id, shown);
                    let laid = laid.clone();
                    let measure = canvas(
                        move |bounds, _, cx| {
                            if laid.read(cx).0[side] != bounds {
                                laid.update(cx, |laid, cx| {
                                    laid.0[side] = bounds;
                                    cx.notify();
                                });
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full();
                    let tag = div()
                        .id(id)
                        .relative()
                        .opacity(shown)
                        .says(text.clone())
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .px(px(9.))
                        .py(px(3.))
                        .text_in(FontRole::Ui, 12.5)
                        .text_color(p.text)
                        .bg(p.card)
                        .surface(Surface::new(px(7.)).line(p.line))
                        .child(measure)
                        .child(text)
                        .test_support();
                    // Half of the width each, so that two long names never meet.
                    let corner = div()
                        .absolute()
                        .bottom_0()
                        .w(relative(0.5))
                        .p(px(NAME_ASIDE))
                        .flex()
                        .child(tag);
                    match side {
                        0 => corner.left_0(),
                        _ => corner.right_0().justify_end(),
                    }
                })
                .collect::<Vec<_>>()
        });

        let line_id = part(&self.id, "line");
        let held = fade(part(&self.id, "held"), dragging, HOVER, window, cx);
        let (ring, _) = focus_ring(&self.id, &focus, window, cx);
        let core = look().border;
        let edge = px(1.);
        let (white, black) = (Hsla::white(), Hsla::black());
        let said = f64::from((share.clamp(0., 1.) * 1000.).round()) / 10.;
        let handle = div()
            .id(part(&self.id, "handle"))
            .named(Role::Slider, self.label.clone())
            .aria_orientation(Orientation::Horizontal)
            .aria_value(format!("{said} %"))
            .aria_numeric_value(said)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .aria_numeric_value_step(f64::from(STEP) * 100.)
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(at))
            .ml(px(-KNOB / 2.))
            .w(px(KNOB))
            .flex()
            .items_center()
            .justify_center()
            .cursor(cursor);
        let handle = wired(handle, &held_line.line, 100., window);
        let handle = hoverable(handle, move |d, hover| {
            let on = hover.max(held);
            crate::seen::note(&line_id, on);
            let line = div()
                .id(line_id)
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(KNOB / 2.) - core / 2. - edge)
                .w(core + edge * 2.)
                .flex()
                .justify_center()
                .bg(black.opacity(0.5))
                .child(div().h_full().w(core).bg(white));
            let bar = || div().w(px(BAR.0)).h(px(BAR.1)).bg(mix(white, black, 0.9));
            // The ring is drawn within the knob, dark on its white: the theme's ink would not be
            // seen on every picture.
            let knob = div()
                .relative()
                .flex_none()
                .size(px(KNOB))
                .flex()
                .items_center()
                .justify_center()
                .bg(mix(white, black, 0.14 * on))
                .surface(Surface::new(px(KNOB / 2.)).line(black.opacity(0.5)))
                .child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .left(px(2.))
                        .size(px(KNOB - 6.))
                        .surface(Surface::new(px(KNOB / 2.)).line(black.opacity(ring))),
                )
                .child(div().flex().gap(px(BAR.2)).child(bar()).child(bar()));
            d.child(line.test_support()).child(knob)
        })
        .track_focus(Some(focus));

        div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .child(first)
            .child(second)
            .child(followed(&held_line, cursor))
            .children(names.into_iter().flatten())
            .child(handle)
            .children(sheet(part(&self.id, "sheet"), &held_line, window))
            .test_support()
    }
}

/// What it holds, laid out as it is and drawn, with the pointer it takes, only between `from` and
/// `to`, shares of its own width.
struct Uncovered {
    held: AnyElement,
    from: f32,
    to: f32,
}

impl Uncovered {
    fn new(held: impl IntoElement, from: f32, to: f32) -> Self {
        Self {
            held: held.into_any_element(),
            from,
            to,
        }
    }

    fn mask(&self, whole: Bounds<Pixels>) -> ContentMask<Pixels> {
        let width = whole.size.width;
        ContentMask {
            bounds: Bounds {
                origin: point(whole.left() + width * self.from, whole.top()),
                size: size(width * (self.to - self.from), whole.size.height),
            },
        }
    }
}

impl IntoElement for Uncovered {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Uncovered {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.held.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let mask = self.mask(bounds);
        window.with_content_mask(Some(mask), |window| {
            self.held.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let mask = self.mask(bounds);
        window.with_content_mask(Some(mask), |window| self.held.paint(window, cx));
    }
}
