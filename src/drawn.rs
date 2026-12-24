//! `DrawnBlock`: a block an application draws from a text (a figure from its source, a chart from
//! its data), in a card. Its header holds a title, a mono meta, a [`Segmented`] between its two
//! faces (the drawing and another, its source or a table), copy and, when the drawing can be
//! looked at larger, open; a click on the drawing opens it too.
//!
//! Its text may still be arriving: it then shows the source as it grows, with a turning ring and
//! a line saying it is drawn when complete, the controls faded and inactive. Once drawn, the
//! source cross-fades into the drawing while the body's height moves over [`PANEL`], and the
//! controls fade in; switching faces does the same. A text that cannot be drawn stays its source,
//! and the line saying why unfolds under it.
//!
//! Ids, from the block's `id`: `<id>-title`, `<id>-meta`, `<id>-faces` (its segments
//! `<id>-faces-<key>`), `<id>-copy`, `<id>-open`, `<id>-body` (the frame whose height moves),
//! `<id>-drawing` (the drawing's clickable frame), `<id>-source`, `<id>-arriving` and
//! `<id>-reason`.

use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::SelectableText;
use gpui_kit::{
    AnyElement, App, Bounds, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, Styled, TestSupportExt, Window, canvas,
    div, point, px,
};

use crate::a11y::Says as _;
use crate::button::Button;
use crate::icons::{Icon, icon};
use crate::interact::{fade, hoverable, text_region};
use crate::look::{Shaped as _, Side, Surface};
use crate::motion::{Motion, PANEL};
use crate::reveal::{growing, presence_of};
use crate::segmented::Segmented;
use crate::theme::{Palette, palette, radius};
use crate::typography::{BODY, FontRole, Type, lowered, room};

type Callback = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// How much of their opacity the controls keep while they wait for the drawing.
const WAITING: f32 = 0.45;
/// One turn of the ring while the text arrives.
const TURN: Duration = Duration::from_millis(900);

/// Where the block's text is.
enum Stage {
    /// Still arriving: the source shows, with this line.
    Arriving(SharedString),
    /// Drawn: its two faces.
    Drawn(AnyElement, AnyElement),
    /// It cannot be drawn: the source shows, with why.
    Failed(SharedString),
}

#[derive(IntoElement)]
pub struct DrawnBlock {
    id: ElementId,
    title: SharedString,
    meta: Option<SharedString>,
    source: SharedString,
    faces: [(&'static str, &'static str); 2],
    stage: Stage,
    copies: SharedString,
    on_copy: Option<Callback>,
    on_open: Option<Callback>,
}

/// Which face the user chose, which one shows and the cross-fade from the one before.
struct Shown {
    chosen: usize,
    /// The face shown: 0 or 1 once drawn, [`SOURCE`] before.
    shown: usize,
    from: usize,
    motion: Motion,
}

/// The source, shown while the text arrives or when it cannot be drawn.
const SOURCE: usize = 2;

fn part(id: &ElementId, name: &str) -> ElementId {
    match id {
        ElementId::Name(id) => ElementId::Name(format!("{id}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.to_owned().into()),
    }
}

impl DrawnBlock {
    /// A block titled `title`, drawn from `source`. It is drawn when [`drawn`](Self::drawn) is
    /// given its faces; until then it shows `source`.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            meta: None,
            source: source.into(),
            faces: [("drawing", "Drawing"), ("source", "Source")],
            stage: Stage::Failed(SharedString::default()),
            copies: "Copy the source".into(),
            on_copy: None,
            on_open: None,
        }
    }

    /// Mono, faint, after the title: what the text is.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// The keys and the words of the two faces, the drawing first: `("drawing", "Figure")`,
    /// `("source", "Source")`. A segment's id is `<id>-faces-<key>`.
    pub fn faces(
        mut self,
        first: (&'static str, &'static str),
        second: (&'static str, &'static str),
    ) -> Self {
        self.faces = [first, second];
        self
    }

    /// Its text is still arriving: the source shows as it grows, with `line` under it.
    pub fn arriving(mut self, line: impl Into<SharedString>) -> Self {
        self.stage = Stage::Arriving(line.into());
        self
    }

    /// Drawn: `drawing` is the first face, `second` the other ([`source_face`](Self::source_face)
    /// when it is the source).
    pub fn drawn(mut self, drawing: impl IntoElement, second: impl IntoElement) -> Self {
        self.stage = Stage::Drawn(drawing.into_any_element(), second.into_any_element());
        self
    }

    /// It cannot be drawn: the source shows, and `reason` under it.
    pub fn failed(mut self, reason: impl Into<SharedString>) -> Self {
        self.stage = Stage::Failed(reason.into());
        self
    }

    /// What copy says it copies: "Copy the source" unless told ("Copy the table").
    pub fn copies(mut self, label: impl Into<SharedString>) -> Self {
        self.copies = label.into();
        self
    }

    /// Copy: the application puts the source on the clipboard and says it.
    pub fn on_copy(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Open larger, also a click on the drawing. Without it, neither is offered.
    pub fn on_open(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// The source as a face of its own, as the block shows it before it is drawn: `<id>-source`.
    pub fn source_face(id: impl Into<ElementId>, source: impl Into<SharedString>) -> AnyElement {
        SourceFace {
            id: part(&id.into(), "source"),
            source: source.into(),
        }
        .into_any_element()
    }
}

#[derive(IntoElement)]
struct SourceFace {
    id: ElementId,
    source: SharedString,
}

impl RenderOnce for SourceFace {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let text = part(&self.id, "text");
        // Selectable as the block of code it stands for: a part can be copied, not only all of it.
        text_region(self.id)
            .w_full()
            .px(px(14.))
            .py(px(12.))
            .bg(p.card)
            .mono(12.)
            .text_color(p.mute)
            .child(SelectableText::new(text, self.source).selection_color(p.sel))
            .test_support()
    }
}

/// A ring open on a quarter, `turn` (0 to 1) of the way round.
fn ring(p: &Palette, turn: f32) -> impl IntoElement {
    let color = p.faint;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let stroke = 1.6;
            let r = f32::from(bounds.size.width) / 2.0 - stroke / 2.0;
            let c = bounds.center();
            let at = |a: f32| point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
            let start = turn * TAU;
            let mut path = PathBuilder::stroke(px(stroke));
            path.move_to(at(start));
            path.arc_to(
                point(px(r), px(r)),
                px(0.),
                true,
                true,
                at(start + TAU * 0.75),
            );
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .flex_none()
}

impl RenderOnce for DrawnBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id.clone();
        let drawn = matches!(self.stage, Stage::Drawn(..));
        let state = window.use_keyed_state(part(&id, "shown"), cx, move |_, _| {
            let shown = if drawn { 0 } else { SOURCE };
            Shown {
                chosen: 0,
                shown,
                from: shown,
                motion: Motion::settled(1.0),
            }
        });
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let (chosen, shown, from, t, running) = state.update(cx, |s, _| {
            let target = if drawn { s.chosen } else { SOURCE };
            if target != s.shown {
                s.from = s.shown;
                s.shown = target;
                s.motion.play(0.0, 1.0, Duration::ZERO, PANEL, now, reduce);
            }
            let running = s.motion.is_running(now);
            if !running {
                s.motion.settle(now);
                s.from = s.shown;
            }
            (s.chosen, s.shown, s.from, s.motion.value(now), running)
        });
        if running {
            {
                eprintln!("raf {}:{}", file!(), line!());
                window.request_animation_frame();
            }
        }

        // The controls come to life once drawn.
        let ready = fade(part(&id, "ready"), drawn, PANEL, window, cx);
        let faces = Segmented::new(part(&id, "faces"), "View", self.faces, chosen)
            .disabled(!drawn)
            .on_choose({
                let state = state.clone();
                move |index, _, cx| {
                    state.update(cx, |s, cx| {
                        s.chosen = index;
                        cx.notify();
                    })
                }
            });
        let can_copy = !matches!(self.stage, Stage::Arriving(_));
        let copy = Button::icon(part(&id, "copy"), Icon::Copy, self.copies.clone())
            .disabled(!can_copy)
            .on_click({
                let on_copy = self.on_copy.clone();
                move |_, window, cx| {
                    if let Some(f) = &on_copy {
                        f(window, cx)
                    }
                }
            });
        let open = self.on_open.clone().map(|on_open| {
            Button::icon(part(&id, "open"), Icon::Expand, "Open larger")
                .disabled(!drawn)
                .on_click(move |_, window, cx| on_open(window, cx))
        });
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(room(room(px(40.), FontRole::Ui, 12.5), FontRole::Mono, 11.))
            .pl(px(12.))
            .pr(px(6.))
            .bg(p.card)
            .edge(Side::Bottom, p.line)
            .child(
                div()
                    .id(part(&id, "title"))
                    .named(Role::Heading, self.title.clone())
                    .flex_none()
                    .text_in(FontRole::Ui, 12.5)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .child(self.title.clone())
                    .test_support(),
            )
            .children(self.meta.clone().map(|meta| {
                div()
                    .id(part(&id, "meta"))
                    .says(meta.clone())
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .mono(11.)
                    .text_color(p.faint)
                    .child(meta)
                    .test_support()
            }))
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .opacity(WAITING + (1.0 - WAITING) * ready)
                            .child(faces),
                    )
                    .child(copy)
                    .children(open),
            );

        // The faces: the one shown, and the one it comes from fading out over it.
        let (arriving, reason, mut faces) = match self.stage {
            Stage::Arriving(line) => (Some(line), None, [None, None]),
            Stage::Failed(reason) => (None, Some(reason).filter(|r| !r.is_empty()), [None, None]),
            Stage::Drawn(drawing, second) => (None, None, [Some(drawing), Some(second)]),
        };
        let on_open = self.on_open.clone();
        let face = |index: usize,
                    faces: &mut [Option<AnyElement>; 2],
                    window: &mut Window|
         -> Option<AnyElement> {
            match index {
                0 => faces[0].take().map(|drawing| {
                    let frame = div()
                        .id(part(&id, "drawing"))
                        .named(Role::Figure, self.title.clone())
                        .w_full()
                        .p(px(16.))
                        .flex()
                        .justify_center()
                        .child(drawing);
                    match on_open.clone() {
                        Some(on_open) => hoverable(
                            frame
                                .cursor_pointer()
                                .clicked(window, move |_, window, cx| on_open(window, cx)),
                            move |d, hover| d.bg(p.hover.opacity(hover * 0.5)),
                        )
                        .into_any_element(),
                        None => frame.test_support().into_any_element(),
                    }
                }),
                1 => faces[1].take(),
                _ => Some(Self::source_face(id.clone(), self.source.clone())),
            }
        };
        let mut body = div().w_full().relative();
        if let Some(element) = face(shown, &mut faces, window) {
            body = body.child(
                div()
                    .w_full()
                    .opacity(if running { t } else { 1.0 })
                    .child(element),
            );
        }
        if running
            && from != shown
            && let Some(element) = face(from, &mut faces, window)
        {
            body = body.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .opacity(1.0 - t)
                    .child(element),
            );
        }

        let spin = window.use_keyed_state(part(&id, "since"), cx, move |_, _| now);
        let turn = if arriving.is_some() && !reduce {
            {
                eprintln!("raf {}:{}", file!(), line!());
                window.request_animation_frame();
            }
            let since = *spin.read(cx);
            (now.saturating_duration_since(since).as_secs_f32() / TURN.as_secs_f32()).fract()
        } else {
            0.0
        };
        let arriving_id = part(&id, "arriving");
        let arriving_line = presence_of(part(&id, "waiting"), arriving.clone(), move |line| {
            div()
                .id(arriving_id)
                .named(Role::Status, line.clone())
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(14.))
                .pt(px(2.))
                .pb(px(10.))
                .bg(p.card)
                .text_in(FontRole::Ui, 12.)
                .text_color(p.faint)
                .child(ring(&p, turn))
                .child(line)
                .test_support()
                .into_any_element()
        });
        let reason_id = part(&id, "reason");
        let reason_line = presence_of(part(&id, "why"), reason, move |reason| {
            div()
                .id(reason_id)
                .named(Role::Alert, reason.clone())
                .flex()
                .items_start()
                .gap(px(8.))
                .px(px(14.))
                .pt(px(8.))
                .pb(px(10.))
                .bg(p.card)
                .edge(Side::Top, p.line)
                .text_in(FontRole::Ui, 12.)
                .text_color(p.mute)
                .child(
                    icon(Icon::Warning)
                        .size(px(13.))
                        .mt(px(2. + lowered(FontRole::Ui, BODY, BODY * 1.5)))
                        .text_color(p.wait),
                )
                .child(div().min_w_0().child(reason))
                .test_support()
                .into_any_element()
        });

        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .surface(Surface::new(radius::CARD).fill(p.bg).line(p.line))
            .child(header)
            .child(growing(part(&id, "body"), body))
            .child(arriving_line)
            .child(reason_line)
    }
}
