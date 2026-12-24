//! `ScrollArea`: a column of rows that grows with them up to a maximum height, then scrolls
//! inside it, a thin bar on its right side saying how far it is scrolled and how much it shows.
//! Under the maximum it is as tall as its rows, with no bar and no empty space; its height follows
//! the rows as they unfold and fold away (their own `Item`s). The bar fades in when the rows
//! outgrow the area and out when they fit again, over [`HOVER`]. The bar follows what the
//! previous layout measured: an area that opens already overflowing has no bar on its first frame
//! and fades it in on the next ones, as one whose rows grow past the maximum does.
//!
//! With [`ScrollArea::fading`], the rows fade into the surface at an edge that hides some of them,
//! the more so the more it hides, up to [`EDGE`]: nothing fades at an end the rows are scrolled to.
//!
//! It scrolls while something is held near its top or its bottom (see [`carry`](crate::carry)).
//!
//! The screen keeps the [`ScrollHandle`], so that the place is kept across renders. Its parts, for
//! a test: the area `<id>`, the scrolling column `<id>-scroll`, the bar `<id>-scrollbar` (how far
//! it is shown, 0 to 1, for [`seen`](crate::seen)), drawn only while it shows, the edges
//! `<id>-edge-top` and `<id>-edge-bottom` (how far each fades, 0 to 1), drawn only while they do.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, ScrollHandle, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    div, linear_color_stop, linear_gradient, px,
};

use crate::carry;
use crate::ids::part;
use crate::interact::fade;
use crate::look::{Shaped as _, Surface};
use crate::motion::HOVER;
use crate::seen;
use crate::theme::palette;

/// The bar's width.
pub(crate) const BAR: Pixels = px(4.);
/// The shortest the bar gets, however long the rows.
pub(crate) const BAR_MIN: Pixels = px(16.);
/// How tall the fade of an edge is, and how much it hides once it is whole.
const EDGE: Pixels = px(16.);

#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    scroll: ScrollHandle,
    max_height: Option<Pixels>,
    rows: Vec<AnyElement>,
    role: Option<Role>,
    fading: Option<Hsla>,
}

impl ScrollArea {
    /// The area `id`, at most `max_height` tall, scrolled by `scroll`. With `None` it is as tall as
    /// what it is in, which has a height of its own.
    pub fn new(
        id: impl Into<ElementId>,
        scroll: &ScrollHandle,
        max_height: impl Into<Option<Pixels>>,
    ) -> Self {
        Self {
            id: id.into(),
            scroll: scroll.clone(),
            max_height: max_height.into(),
            rows: Vec::new(),
            role: None,
            fading: None,
        }
    }

    /// The rows fade into `surface`, the opaque colour the area is drawn on, at an edge that hides
    /// some of them.
    pub fn fading(mut self, surface: Hsla) -> Self {
        self.fading = Some(surface);
        self
    }

    /// What the area is to a screen reader (a list, a list of options); nothing unless said.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let bar_id = part(&self.id, "scrollbar");
        // The handle says what the last layout measured: when it changed, one more frame draws
        // the bar for it, and nothing is drawn again once it holds still.
        let height = self.scroll.bounds().size.height;
        let max = self.scroll.max_offset().y.max(px(0.));
        let measured = window.use_keyed_state(part(&self.id, "measured"), cx, |_, _| None);
        if *measured.read(cx) != Some((height, max)) {
            measured.update(cx, |last, _| *last = Some((height, max)));
            window.request_animation_frame();
        }
        // Something held near an edge scrolls it, from what this frame draws on.
        let carried = carry::list(&self.id, measured.entity_id(), &self.scroll, window, cx);
        let shown = fade(bar_id.clone(), max > px(0.), HOVER, window, cx);
        seen::note(&bar_id, shown);
        let scrolled = (-self.scroll.offset().y).clamp(px(0.), max);
        let edges: Vec<_> = self
            .fading
            .into_iter()
            .flat_map(|surface| {
                [
                    ("edge-top", scrolled, 180.),
                    ("edge-bottom", max - scrolled, 0.),
                ]
                .map(|(name, hidden, angle)| (surface, name, hidden, angle))
            })
            .filter_map(|(surface, name, hidden, angle)| {
                let id = part(&self.id, name);
                let t = (hidden / EDGE).min(1.);
                seen::note(&id, t);
                (t > 0.).then(|| {
                    div()
                        .id(id)
                        .absolute()
                        .left_0()
                        .right_0()
                        .map(|d| match name {
                            "edge-top" => d.top_0(),
                            _ => d.bottom_0(),
                        })
                        .h(EDGE)
                        .bg(linear_gradient(
                            angle,
                            linear_color_stop(surface.opacity(t), 0.),
                            linear_color_stop(surface.opacity(0.), 1.),
                        ))
                        .test_support()
                })
            })
            .collect();
        let bar = (shown > 0.0 && height > px(0.)).then(|| {
            let whole = height + max;
            let length = (height * (height / whole)).max(BAR_MIN).min(height);
            let top = if max > px(0.) {
                (height - length) * (scrolled / max)
            } else {
                px(0.)
            };
            div()
                .id(bar_id)
                .absolute()
                .top(top)
                .right_0()
                .w(BAR)
                .h(length)
                .surface(Surface::full().fill(p.faint.opacity(0.5 * shown)))
                .test_support()
        });
        div()
            .id(self.id.clone())
            .when_some(self.role, |d, role| d.role(role))
            .relative()
            .w_full()
            .when(self.max_height.is_none(), |d| d.h_full())
            .child(
                div()
                    .id(part(&self.id, "scroll"))
                    .flex()
                    .flex_col()
                    .map(|d| match self.max_height {
                        Some(most) => d.max_h(most),
                        None => d.h_full(),
                    })
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(self.rows)
                    .test_support(),
            )
            .children(edges)
            .children(bar)
            .children(carried)
            .test_support()
    }
}
