//! The dot an icon button carries on its corner: 8 px, filled in a colour of the palette or
//! hollow (a ring of ink).
//!
//! It scales and fades in and out over [`PANEL`] as the button is given or loses it, and
//! cross-fades between kinds over the same time: the fill and the ring are two colours that move
//! (a filled dot has a clear ring, a hollow one a clear fill), so that filled and hollow fade into
//! one another as two filled kinds do. At rest nothing is redrawn.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, Hsla, InteractiveElement, IntoElement, ParentElement,
    Styled, TestSupportExt, Window, div, px,
};

use crate::ids::part;
use crate::interact::tint;
use crate::look::{Shaped as _, Surface};
use crate::motion::{Motion, PANEL, SWAP_FROM};
use crate::reveal::{Shown, drive};
use crate::theme::{Palette, palette};

/// What a dot says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotKind {
    /// Something is running: the palette's `run`.
    Run,
    /// All is well: `ok`.
    Ok,
    /// It needs the user: `wait`, the colour of what waits for them.
    Needs,
    /// A plain mark in the text colour.
    Ink,
    /// A ring of the text colour with nothing inside: something is there, and it is not urgent.
    Hollow,
}

/// The size of a dot.
const SIZE: f32 = 8.;
/// Where it sits: in from the button's top and right edges.
pub(crate) const INSET: f32 = 4.;

impl DotKind {
    /// The colour inside and the colour of the ring; the one a kind does not draw is clear.
    fn faces(self, p: &Palette) -> (Hsla, Hsla) {
        let clear = p.text.opacity(0.);
        match self {
            DotKind::Run => (p.run, clear),
            DotKind::Ok => (p.ok, clear),
            DotKind::Needs => (p.wait, clear),
            DotKind::Ink => (p.text, clear),
            DotKind::Hollow => (clear, p.text),
        }
    }
}

fn mark(fill: Hsla, ring: Hsla, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .surface(Surface::full().fill(fill).line(ring))
}

/// A dot at rest, for a badge drawn on its own.
pub(crate) fn still(kind: DotKind, p: Palette) -> Div {
    let (fill, ring) = kind.faces(&p);
    mark(fill, ring, SIZE)
}

/// The dot of the button `id` for `kind` (`None`: none now): drawn while it is there or still
/// folding away, `None` once it has gone. `<id>-dot` is the dot, `<id>-dot-fill` and
/// `<id>-dot-ring` say its two colours, and how far it is in is noted in `seen` under `<id>-dot`.
pub(crate) fn dot(
    id: &ElementId,
    kind: Option<DotKind>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let p = palette(cx);
    // A dot that leaves keeps the face it had while it folds away.
    let last: Entity<Option<DotKind>> = window.use_keyed_state(
        ElementId::NamedChild(Arc::new(id.clone()), "dot-kind".into()),
        cx,
        |_, _| None,
    );
    let face = last.update(cx, |last, _| {
        if kind.is_some() {
            *last = kind;
        }
        *last
    });
    let state = window.use_keyed_state(
        ElementId::NamedChild(Arc::new(id.clone()), "dot-shown".into()),
        cx,
        move |_, _| Shown::new(Motion::settled(if kind.is_some() { 1.0 } else { 0.0 }).small()),
    );
    let at = drive(&state, kind.is_some(), window, cx);
    let face = face.filter(|_| kind.is_some() || at.running || at.t > 0.0)?;
    let (fill, ring) = face.faces(&p);
    let dot = part(id, "dot");
    let fill = tint(part(&dot, "fill"), fill, PANEL, window, cx);
    let ring = tint(part(&dot, "ring"), ring, PANEL, window, cx);
    crate::seen::note(&dot, at.t);
    crate::seen::note_colour(&part(&dot, "fill"), fill);
    crate::seen::note_colour(&part(&dot, "ring"), ring);
    // GPUI cannot scale an element: the dot grows inside a box of its full size.
    let size = SIZE * (SWAP_FROM + (1.0 - SWAP_FROM) * at.t);
    Some(
        div()
            .size(px(SIZE))
            .flex()
            .items_center()
            .justify_center()
            .opacity(at.t.clamp(0., 1.))
            .child(mark(fill, ring, size).id(dot).test_support())
            .into_any_element(),
    )
}
