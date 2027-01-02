//! `Dropdown`: a picker's button and the list it opens, and `MenuItem`, one entry of that list.
//!
//! The list is drawn after everything else (`deferred`), on the opaque card colour with a border
//! and a shadow, so that nothing of the page shows through it or takes its clicks. It stays inside
//! the window (`anchored`): it opens upward when there is no room below. While it is open, a
//! click anywhere outside it closes it and goes no further. Opened from a dialog, it is drawn
//! above the dialog ([`layer`](crate::layer)).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, PathBuilder, Pixels, PlatformInput, Point, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, anchored, canvas,
    deferred, div, point, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::icons::{Icon, icon};
use crate::inert::inert;
use crate::interact::{dismiss_on_navigate, fade, hoverable, open_holding_overlay};
use crate::layer;
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{ENTER, HOVER, Motion, PANEL, RISE};
use crate::picture::{PICTURE, Picture, place, side_in};
use crate::reveal::changed;
use crate::theme::palette;
use crate::tokens::{Afloat, Round, apart, hover_over, icon_side, paint, tokens};
use crate::typography::{FontRole, Type, room};
use crate::uncovered::uncovered;

/// The height of a picker's button, on the look's grid: the list opens this far below its top.
const TRIGGER: f32 = 28.;
/// The space on each side of a picker's words, on the look's grid.
const PAD: f32 = 9.;
/// The space between the button and its list, on either side.
const GAP: f32 = 4.;

/// Which edge of the button the list lines up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
}

pub(crate) type Handler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Another element for a list to open under than its own trigger: a button of a bar that holds
/// what had no room ("More"). The screen keeps one, draws that element through
/// [`around`](Self::around), and gives it to a [`Select`](crate::Select), a
/// [`PointedList`](crate::PointedList) or a [`Menu`](crate::Menu) (`under(Some(&anchor))`), which
/// then draws no trigger of its own and opens its list under that element, lined up with its
/// `align` edge. Given to none, nothing changes.
#[derive(Clone)]
pub struct ListAnchor {
    at: Rc<Cell<Bounds<Pixels>>>,
    /// A list hangs from it in this frame: one that moves is drawn again at its new place.
    followed: Rc<Cell<bool>>,
    align: Align,
}

impl ListAnchor {
    pub fn new(align: Align) -> Self {
        Self {
            at: Rc::default(),
            followed: Rc::default(),
            align,
        }
    }

    /// `element`, drawn as it is, measured for the lists that open under it.
    pub fn around(&self, element: impl IntoElement) -> impl IntoElement {
        let (at, followed) = (self.at.clone(), self.followed.clone());
        let measure = canvas(
            move |bounds, window, _| {
                if at.replace(bounds) != bounds && followed.get() {
                    window.request_animation_frame();
                }
                followed.set(false);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div().relative().flex_none().child(element).child(measure)
    }

    /// Where the element was drawn last; a list drawn from it is drawn again once it moves.
    pub(crate) fn follow(&self) -> Bounds<Pixels> {
        self.followed.set(true);
        self.at.get()
    }
}

impl PartialEq for ListAnchor {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.at, &other.at)
    }
}

/// How wide a list is: a picker's list has the width its owner gave it, a menu's is as wide as
/// its longest row, at least `Fit.0` and at most [`MENU_MAX`] (less in a narrow window), so that
/// a label never wraps and is cut only when it could not fit the window.
#[derive(Clone, Copy)]
pub(crate) enum Width {
    Fixed(Pixels),
    Fit(Pixels),
    /// As wide as its content, which may change while it is open, but placed (anchored) as if
    /// it were this wide: it does not jump to the other side of its button when it grows.
    Room(Pixels),
}

/// The widest a menu grows: a longer label is cut with an ellipsis.
const MENU_MAX: f32 = 420.;

#[derive(IntoElement)]
pub struct Dropdown {
    id: ElementId,
    label: SharedString,
    leading: Option<Icon>,
    tint: Option<Hsla>,
    picture: Option<Picture>,
    strong: bool,
    mono: bool,
    open: bool,
    align: Align,
    width: Pixels,
    room: bool,
    items: Vec<AnyElement>,
    on_toggle: Option<Handler>,
}

impl Dropdown {
    /// A picker whose button says `label`; its list is `<id>-menu`, over `<id>-backdrop`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            leading: None,
            tint: None,
            picture: None,
            strong: false,
            mono: false,
            open: false,
            align: Align::Start,
            width: px(260.),
            room: false,
            items: Vec::new(),
            on_toggle: None,
        }
    }

    /// An icon before the label.
    pub fn leading(mut self, glyph: Icon) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// The leading icon in `tint` instead of the faint ink (a machine's colour); it fades in with
    /// the label when that changes. `<id>-leading` says its colour to the tests.
    pub fn tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }

    /// A picture of the application's before the label, in place of an icon; it fades in with the
    /// label when that changes. `<id>-leading`.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// The label in the text colour and medium weight: the picker that matters most.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// The label in the mono face: a model, an effort.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// The list is as wide as its items make it, and is placed as if it were [`width`](Self::width)
    /// wide (less in a narrow window): for items that fold sideways while it is open.
    pub fn room(mut self, width: Pixels) -> Self {
        self.width = width;
        self.room = true;
        self
    }

    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.items
            .extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Its entries: where some have a picture or an icon, the labels of the others start at the
    /// same place.
    pub fn entries(self, entries: impl IntoIterator<Item = MenuItem>) -> Self {
        let entries: Vec<MenuItem> = entries.into_iter().collect();
        let pictures = entries.iter().any(|entry| entry.picture.is_some());
        let icons = entries.iter().any(|entry| entry.leading.is_some());
        self.items(entries.into_iter().map(|entry| match (pictures, icons) {
            (true, _) => entry.picture_slot(),
            (false, true) => entry.slot(),
            (false, false) => entry,
        }))
    }

    /// Called by a click on the button, and by a click outside the open list: the owner opens
    /// or closes it.
    pub fn on_toggle(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Dropdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let toggle = self.on_toggle.clone();
        // A label that changes fades back in over HOVER; `<id>-label` says how far for the tests.
        let label_id = ElementId::Name(format!("{}-label", id_text(&self.id)).into());
        let said = changed(&label_id, &self.label, window, cx);
        crate::seen::note(&label_id, said);
        // The words go in after the fill, which the hover paints.
        let leading_id = ElementId::Name(format!("{}-leading", id_text(&self.id)).into());
        let look = look();
        let (role, text) = match self.mono {
            true => (FontRole::Mono, 12.),
            false => (FontRole::Control, 12.5),
        };
        let trigger = room(look.snap(px(TRIGGER)), role, text);
        let before = match &self.picture {
            Some(picture) => {
                let side = side_in(f32::from(trigger));
                let seat = picture.seat(leading_id, side, window, cx);
                Some(
                    div()
                        .flex_none()
                        .opacity(said)
                        .child(seat)
                        .into_any_element(),
                )
            }
            None => self.leading.map(|glyph| {
                let ink = self.tint.unwrap_or(p.faint);
                crate::seen::note_colour(&leading_id, ink);
                div()
                    .flex_none()
                    .opacity(said)
                    .child(
                        icon(glyph)
                            .size(px(icon_side(14.) * glyph.scale()))
                            .text_color(ink),
                    )
                    .into_any_element()
            }),
        };
        let content: Vec<AnyElement> = before
            .into_iter()
            .chain([
                div()
                    .opacity(said)
                    .child(self.label.clone())
                    .into_any_element(),
                icon(Icon::Choose)
                    .size(px(10.))
                    .text_color(p.faint)
                    .into_any_element(),
            ])
            .collect();
        let button = div()
            .id(self.id.clone())
            .named(Role::Button, self.label.clone())
            .aria_expanded(self.open)
            .h(trigger)
            .px(look.snap(px(PAD)))
            .flex()
            .items_center()
            .gap(px(6.))
            .control_face()
            .text_in(FontRole::Control, 12.5)
            .when(self.strong, |d| d.medium())
            .when(self.mono, |d| d.mono(12.))
            .when_some(toggle, |d, toggle| {
                d.cursor_pointer()
                    .unfolds(window, self.open, move |window, cx| toggle(window, cx))
            });
        let (open, ink) = (self.open, if self.strong { p.text } else { p.mute });
        let over = hover_over(&p);
        let button = hoverable(button, move |d, t| {
            let t = if open { 1.0 } else { t };
            d.surface(Surface::new(Round::Control.or(px(7.))).fill(over.opacity(t)))
                .text_color(mix(ink, p.text, t))
                .children(content)
        });
        // Where the button is, for a list that is placed by its widest width: it lines up with the
        // button's right edge when it would not fit from the left one.
        let at = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "at".into()),
            cx,
            |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default())),
        );
        let at = at.read(cx).clone();
        let measure = {
            let at = at.clone();
            canvas(move |bounds, _, _| at.set(bounds), |_, _, _, _| {})
                .absolute()
                .size_full()
        };
        let root = div().relative().flex_none().child(button).child(measure);
        let align = if self.room && at.get().left() + self.width > window.viewport_size().width {
            Align::End
        } else {
            self.align
        };
        // The list comes and goes like the "⋯" menu's: it stays drawn until its close ends.
        let fade = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "fade".into()),
            cx,
            |_, _| Motion::settled(0.0),
        );
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let (target, duration) = if self.open {
            (1.0, ENTER)
        } else {
            (0.0, HOVER)
        };
        let motion = fade.update(cx, |motion, _| {
            if motion.target() != target {
                motion.animate(target, duration, now, reduce);
            }
            motion.settle(now);
            *motion
        });
        if motion.is_running(now) {
            window.request_animation_frame();
        }
        let t = motion.value(now);
        if t == 0.0 && !self.open {
            return root;
        }
        // While it closes, nothing is over the window to take a click.
        let dismiss = self.open.then_some(self.on_toggle).flatten();
        root.child(list_overlay(
            &self.id,
            f32::from(trigger),
            align,
            if self.room {
                Width::Room(self.width)
            } else {
                Width::Fixed(self.width)
            },
            vec![stacked(self.items)],
            Some(Role::Menu),
            dismiss,
            self.open,
            t,
            window,
            cx,
        ))
    }
}

/// The entries of a menu, the space the application wants between two of them.
pub(crate) fn stacked(items: Vec<AnyElement>) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(apart())
        .children(items)
        .into_any_element()
}

/// A right click outside a list closes it and then reaches what is under the pointer (another
/// row opens its own menu): sent again once a frame was drawn without the list's backdrop.
fn pass_on(event: MouseDownEvent, window: &mut Window) {
    window.refresh();
    window.on_next_frame(move |window, _| {
        window.refresh();
        window.on_next_frame(move |window, cx| {
            window.dispatch_event(PlatformInput::MouseDown(event), cx);
        });
    });
}

/// How a list is dismissed: by a click on its backdrop, and by a navigation (the mouse's back and
/// forward buttons, the owner's own `dismiss_top_overlay`). For most lists they are one thing.
#[derive(Clone)]
pub(crate) struct Dismissal {
    pub click: Handler,
    pub navigate: Handler,
}

/// The list a button opens, drawn after everything else: below the button, or above it when the
/// window has no room below, on the opaque card colour. With a `dismiss`, a backdrop over the
/// whole window takes the click that closes it. `fade` is how far into view it is (1 at rest):
/// an entering list rises into place while it grows opaque. `role` is what the list is to a screen
/// reader, `None` when what it holds says it. `open` is whether its owner has it open: one that is
/// not is leaving, still drawn while it fades, and takes no pointer (see [`overlay`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_overlay(
    id: &ElementId,
    trigger: f32,
    align: Align,
    width: Width,
    items: Vec<AnyElement>,
    role: Option<Role>,
    dismiss: Option<Handler>,
    open: bool,
    fade: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let dismissal = dismiss.map(|dismiss| Dismissal {
        click: dismiss.clone(),
        navigate: dismiss,
    });
    list_overlay_with(
        id, trigger, align, width, items, role, dismissal, open, fade, window, cx,
    )
}

/// [`list_overlay`] for a list that answers a click and a navigation differently.
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_overlay_with(
    id: &ElementId,
    trigger: f32,
    align: Align,
    width: Width,
    items: Vec<AnyElement>,
    role: Option<Role>,
    dismiss: Option<Dismissal>,
    open: bool,
    fade: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    overlay(
        id,
        Place::Below(trigger, align),
        width,
        items,
        role,
        dismiss,
        open,
        fade,
        window,
        cx,
    )
}

/// [`list_overlay`] for a list that hangs from a point of the window (where a right click was)
/// rather than from a button.
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_overlay_at(
    id: &ElementId,
    at: Point<Pixels>,
    width: Width,
    items: Vec<AnyElement>,
    role: Option<Role>,
    dismiss: Option<Handler>,
    open: bool,
    fade: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let dismissal = dismiss.map(|dismiss| Dismissal {
        click: dismiss.clone(),
        navigate: dismiss,
    });
    overlay(
        id,
        Place::At(at),
        width,
        items,
        role,
        dismissal,
        open,
        fade,
        window,
        cx,
    )
}

/// [`list_overlay`] for a list that opens under another element than its trigger: the one
/// `anchor` measures, lined up with its edge.
#[allow(clippy::too_many_arguments)]
pub(crate) fn list_overlay_under(
    id: &ElementId,
    anchor: &ListAnchor,
    width: Width,
    items: Vec<AnyElement>,
    role: Option<Role>,
    dismiss: Option<Handler>,
    open: bool,
    fade: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let dismissal = dismiss.map(|dismiss| Dismissal {
        click: dismiss.clone(),
        navigate: dismiss,
    });
    overlay(
        id,
        Place::Under(anchor.follow(), anchor.align),
        width,
        items,
        role,
        dismissal,
        open,
        fade,
        window,
        cx,
    )
}

/// How far a held panel is from what holds it, and how far its tail goes back to it.
const HELD_GAP: f32 = 12.;
const TAIL: f32 = 7.;
/// The room around what holds a panel that the veil leaves clear.
const CLEAR: f32 = 6.;

/// [`list_overlay_with`] for a panel held by what is at `at` in the window: a tail goes back to it,
/// and a veil lies over the rest of the window, which steps back.
#[allow(clippy::too_many_arguments)]
pub(crate) fn held_overlay(
    id: &ElementId,
    at: Bounds<Pixels>,
    align: Align,
    width: Width,
    items: Vec<AnyElement>,
    dismiss: Option<Dismissal>,
    open: bool,
    fade: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    overlay(
        id,
        Place::Held(at, align),
        width,
        items,
        None,
        dismiss,
        open,
        fade,
        window,
        cx,
    )
}

/// What dims the window around `at`, as far as `fade`: it takes no pointer.
fn veil(
    id: &ElementId,
    at: Bounds<Pixels>,
    fade: f32,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let viewport = window.viewport_size();
    let (left, top) = (at.left() - px(CLEAR), at.top() - px(CLEAR));
    let (right, bottom) = (at.right() + px(CLEAR), at.bottom() + px(CLEAR));
    let dim = palette(cx).scrim.opacity(fade);
    crate::seen::note(
        &ElementId::Name(format!("{}-veil", id_text(id)).into()),
        fade,
    );
    let piece = |x: Pixels, y: Pixels, to_x: Pixels, to_y: Pixels| {
        div()
            .absolute()
            .left(x)
            .top(y)
            .w((to_x - x).max(px(0.)))
            .h((to_y - y).max(px(0.)))
            .bg(dim)
    };
    let zero = px(0.);
    anchored().position(point(zero, zero)).child(
        div()
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .child(piece(zero, zero, viewport.width, top))
            .child(piece(zero, bottom, viewport.width, viewport.height))
            .child(piece(zero, top, left, bottom))
            .child(piece(right, top, viewport.width, bottom)),
    )
}

/// The tail of a panel held by what is at `at`: a triangle on the side of the panel it is on, which
/// covers the panel's border there.
fn tail(id: &ElementId, at: Bounds<Pixels>, fill: Hsla, line: Hsla) -> impl IntoElement {
    let id = ElementId::Name(format!("{}-tail", id_text(id)).into());
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let border = look().border;
            let reach = px(TAIL) + border;
            // From the inside of the border out.
            let (base, tip) = match bounds.top() >= at.bottom() {
                true => (bounds.top(), bounds.top() - reach),
                false => (bounds.bottom(), bounds.bottom() + reach),
            };
            let room = px(2. * TAIL);
            let most = (bounds.right() - room).max(bounds.left() + room);
            let x = at.center().x.clamp(bounds.left() + room, most);
            crate::seen::note(&id, f32::from(x));
            let corners = [
                point(x - reach, base),
                point(x, tip),
                point(x + reach, base),
            ];
            let mut inside = PathBuilder::fill();
            let mut edge = PathBuilder::stroke(border);
            for path in [&mut inside, &mut edge] {
                path.move_to(corners[0]);
                path.line_to(corners[1]);
                path.line_to(corners[2]);
            }
            inside.close();
            for (path, ink) in [(inside, fill), (edge, line)] {
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// Where a list hangs from: below a button `.0` high, lined up with its `.1` edge, or from a
/// point of the window.
#[derive(Clone, Copy)]
enum Place {
    Below(f32, Align),
    At(Point<Pixels>),
    /// Held by what is there in the window, lined up with its edge.
    Held(Bounds<Pixels>, Align),
    /// Below what is there in the window, lined up with its edge.
    Under(Bounds<Pixels>, Align),
}

/// A list its owner has not open any more, still drawn while it fades out, is over the window and
/// takes nothing of the pointer: a click on it or a move over it is for what is behind, and what it
/// holds is not lit, not pressed, not chosen.
#[allow(clippy::too_many_arguments)]
fn overlay(
    id: &ElementId,
    place: Place,
    width: Width,
    items: Vec<AnyElement>,
    role: Option<Role>,
    dismiss: Option<Dismissal>,
    open: bool,
    fade: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let (trigger, align) = match place {
        Place::Below(trigger, align) => (trigger, align),
        Place::At(_) => (0., Align::Start),
        Place::Held(_, align) | Place::Under(_, align) => (0., align),
    };
    let held = match place {
        Place::Held(at, _) => Some(at),
        _ => None,
    };
    let p = palette(cx);
    let viewport = window.viewport_size();
    let panel_dismiss = dismiss.clone().map(|dismiss| dismiss.navigate);
    if let Some(dismiss) = dismiss.clone() {
        open_holding_overlay(
            ElementId::Name(format!("{}-menu", id_text(id)).into()),
            move |window, cx| (dismiss.navigate)(window, cx),
            window,
            cx,
        );
    }
    let backdrop = dismiss.map(|dismiss| {
        let (dismiss, navigate) = (dismiss.click, dismiss.navigate);
        let backdrop = div()
            .id(ElementId::Name(format!("{}-backdrop", id_text(id)).into()))
            .w(viewport.width)
            .h(viewport.height)
            .occlude()
            .on_mouse_down(MouseButton::Left, {
                let dismiss = dismiss.clone();
                move |_, window, cx| dismiss(window, cx)
            })
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                dismiss(window, cx);
                pass_on(event.clone(), window)
            })
            .test_support();
        anchored()
            .position(point(px(0.), px(0.)))
            .child(dismiss_on_navigate(backdrop, move |window, cx| {
                navigate(window, cx)
            }))
    });
    let veil = held.map(|at| veil(id, at, fade, window, cx));
    let menu = ElementId::Name(format!("{}-menu", id_text(id)).into());
    let panel = div()
        .id(menu)
        .when_some(role, |d, role| d.role(role))
        .when(open, |d| d.occlude())
        .when(fade < 1.0, |d| {
            d.relative().top(px(RISE * (1.0 - fade))).opacity(fade)
        })
        .map(|d| match width {
            Width::Fixed(width) => d.w(width),
            Width::Fit(least) => d
                .min_w(least)
                .max_w(px(MENU_MAX).min(viewport.width - px(16.))),
            Width::Room(room) => d.max_w(room.min(viewport.width - px(16.))),
        })
        .p(px(4.))
        .surface(
            Surface::new(Round::Card.or(px(10.)))
                .fill(p.card)
                .line(p.line2),
        )
        .afloat(Afloat::Menu, 1., &p)
        .ui_text()
        .text_color(p.text)
        .flex()
        .flex_col()
        .children(held.map(|at| tail(id, at, p.card, p.line2)))
        .children(items)
        // What is chosen from is in no toast's way: the one that says the last choice least of all.
        .child(uncovered(ElementId::Name(
            format!("{}-uncovered", id_text(id)).into(),
        )))
        .test_support();
    let panel = match panel_dismiss {
        Some(dismiss) => dismiss_on_navigate(panel, move |window, cx| dismiss(window, cx)),
        None => panel,
    };
    let panel = match open {
        true => panel.into_any_element(),
        false => inert(panel).into_any_element(),
    };
    // The padding is the gap on either side.
    let list = anchored()
        .anchor(match align {
            Align::Start => Anchor::TopLeft,
            Align::End => Anchor::TopRight,
        })
        .when_some(
            match place {
                Place::At(at) => Some(at),
                Place::Below(..) | Place::Held(..) | Place::Under(..) => None,
            },
            |list, at| list.position(at),
        )
        .map(|list| {
            let corner = match align {
                Align::Start => Anchor::BottomLeft,
                Align::End => Anchor::BottomRight,
            };
            // On the other side when it has no room, its gap with it.
            match place {
                Place::Held(at, _) => list.attach(at, corner).offset(point(px(0.), px(HELD_GAP))),
                // The padding below is the gap, as under a trigger.
                Place::Under(at, _) => list.attach(at, corner).offset(point(px(0.), px(-GAP))),
                Place::Below(..) | Place::At(_) => list.offset(point(px(0.), px(trigger - GAP))),
            }
        })
        .child(match width {
            _ if held.is_some() => panel,
            Width::Room(room) => div()
                .w(room.min(viewport.width - px(16.)))
                .py(px(GAP))
                .flex()
                .map(|d| match align {
                    Align::Start => d.justify_start(),
                    Align::End => d.justify_end(),
                })
                .child(panel)
                .into_any_element(),
            _ => div().py(px(GAP)).child(panel).into_any_element(),
        });
    div()
        .absolute()
        .top_0()
        .map(|d| match align {
            Align::Start => d.left_0(),
            Align::End => d.right_0(),
        })
        .child(deferred(div().children(veil).children(backdrop).child(list)).priority(layer::LIST))
}

fn id_text(id: &ElementId) -> String {
    match id {
        ElementId::Name(name) => name.to_string(),
        other => other.to_string(),
    }
}

/// One entry of a dropdown's list: an icon, its label, a note on the right; picked by a click,
/// or faint and inert without one.
#[derive(IntoElement)]
pub struct MenuItem {
    id: ElementId,
    label: SharedString,
    leading: Option<Icon>,
    tint: Option<Hsla>,
    picture: Option<Picture>,
    checked: Option<bool>,
    switch: Option<bool>,
    note: Option<SharedString>,
    detail: Option<SharedString>,
    slot: bool,
    picture_slot: bool,
    selected: bool,
    marked: bool,
    danger: bool,
    disabled: Option<SharedString>,
    trailing: Option<AnyElement>,
    on_click: Option<Handler>,
}

impl MenuItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            leading: None,
            tint: None,
            picture: None,
            checked: None,
            switch: None,
            note: None,
            detail: None,
            slot: false,
            picture_slot: false,
            selected: false,
            marked: false,
            danger: false,
            disabled: None,
            trailing: None,
            on_click: None,
        }
    }

    /// The entry is a switch, on or off: its track is the entry's [`trailing`](Self::trailing).
    pub(crate) fn switch(mut self, on: bool) -> Self {
        self.switch = Some(on);
        self
    }

    /// What ends the entry, after its words: the track of a switch.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    /// A second, fainter line under the label, cut to one line: what the entry acts on.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Keeps the icon's room when the entry has no icon, so that its label starts where the
    /// labels of the entries that have one start.
    pub fn slot(mut self) -> Self {
        self.slot = true;
        self
    }

    /// Keeps the room of a picture when the entry has none, an icon of its own in the middle of it,
    /// so that its label starts where those of the entries that have one start.
    pub fn picture_slot(mut self) -> Self {
        self.picture_slot = true;
        self
    }

    /// In the failure colour: the "Remove…" of a "⋯" menu, which opens a confirmation.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn leading(mut self, glyph: Icon) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// The leading icon in `tint` instead of the faint ink (a machine's colour); it fades to the
    /// faint ink with the rest of the entry when it is disabled. `<id>-leading` says its colour to
    /// the tests.
    pub fn tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }

    /// A picture of the application's before the label, in place of an icon, `<id>-leading`: it
    /// fades with the rest of the entry when that is disabled.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// A check mark after the entry, for the one that is chosen: it fades and grows in over
    /// [`PANEL`] when the entry becomes the chosen one, and out when another does. Its room is
    /// kept whether it is chosen or not, so that no entry changes its width. `<id>-check` says
    /// how far it is in to the tests.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The entry picked now.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The entry the keys are on: its fill moves in over [`HOVER`] as the pointer's does, and
    /// moves out when the mark goes to another one.
    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// Cannot be picked now, and says why in its second line: it takes no hover and no click, and
    /// its ink fades to the faint one over [`HOVER`] when it is disabled after being enabled.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self.on_click = None;
        self
    }
}

impl RenderOnce for MenuItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let active = self.on_click.is_some();
        // An entry that cannot be picked now keeps the ink it has when it can, and fades to the
        // faint one as it is disabled, and back.
        let enabled = fade(
            ElementId::NamedChild(Arc::new(self.id.clone()), "enabled".into()),
            self.disabled.is_none(),
            HOVER,
            window,
            cx,
        );
        let words = paint(&p, |paints| paints.entry);
        let (ink, hover_ink, hover_bg) = match (active || self.disabled.is_some(), self.danger) {
            (false, _) => (p.faint, p.faint, p.hover.opacity(0.)),
            (true, true) => (p.fail, p.fail, p.fail_bg),
            (true, false) => (words.unwrap_or(p.mute), p.text, hover_over(&p)),
        };
        let (ink, hover_ink, hover_bg) = if self.disabled.is_some() || enabled < 1.0 {
            (
                mix(p.faint, ink, enabled),
                mix(p.faint, hover_ink, enabled),
                hover_bg.opacity(if self.disabled.is_some() { 0. } else { enabled }),
            )
        } else {
            (ink, hover_ink, hover_bg)
        };
        let selected = self.selected;
        let faint = p.faint_over(if selected { 1. } else { 0. });
        // The icon is a step quieter than the words.
        let sign = match words {
            Some(_) if self.danger => mix(p.faint, p.fail, enabled),
            Some(_) if active => mix(p.faint, p.mute, enabled),
            _ => faint,
        };
        crate::seen::note_colour(
            &ElementId::Name(format!("{}-ink", id_text(&self.id)).into()),
            ink,
        );
        let marked = fade(
            ElementId::NamedChild(Arc::new(self.id.clone()), "marked".into()),
            self.marked && active,
            HOVER,
            window,
            cx,
        );
        let label = self.label;
        let described = self.disabled.clone().or(self.detail.clone());
        let (role, on) = match (self.switch, self.checked) {
            (Some(on), _) => (Role::MenuItemCheckBox, Some(on)),
            (None, Some(on)) => (Role::MenuItemRadio, Some(on)),
            (None, None) => (Role::MenuItem, None),
        };
        let named = label.clone();
        let label_id = ElementId::Name(format!("{}-label", id_text(&self.id)).into());
        let detail_id = ElementId::Name(format!("{}-detail", id_text(&self.id)).into());
        let leading_id = ElementId::Name(format!("{}-leading", id_text(&self.id)).into());
        let check_id = ElementId::Name(format!("{}-check", id_text(&self.id)).into());
        // The entry's parts go in after the fill, which the hover paints.
        // The icon has a cell of its own, 14 px wide whatever the glyph's scale (the stop's is
        // larger), or a picture's, so that every label starts at the same x.
        let drawn = match &self.picture {
            Some(picture) => {
                let seat = picture.seat(leading_id, PICTURE, window, cx);
                let shown = 0.4 + 0.6 * enabled;
                Some(div().opacity(shown).child(seat).into_any_element())
            }
            None => self.leading.map(|glyph| {
                let ink = match self.tint {
                    Some(tint) if enabled < 1.0 => mix(p.faint, tint, enabled),
                    Some(tint) => tint,
                    None => sign,
                };
                crate::seen::note_colour(&leading_id, ink);
                icon(glyph)
                    .size(px(icon_side(14.) * glyph.scale()))
                    .text_color(ink)
                    .into_any_element()
            }),
        };
        let cell = match (self.picture.is_some() || self.picture_slot, self.slot) {
            (true, _) => Some(place(PICTURE, drawn)),
            (false, slot) => (slot || drawn.is_some()).then(|| place(px(icon_side(14.)), drawn)),
        };
        // An entry is one line: a label is cut, never wrapped, when it cannot fit.
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(label_id)
                    .says_again(label.clone())
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label)
                    .test_support(),
            )
            .when_some(self.disabled.clone().or(self.detail), |d, detail| {
                d.child(
                    div()
                        .id(detail_id)
                        .says_again(detail.clone())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_in(FontRole::Ui, 11.5)
                        .text_color(faint)
                        .child(detail)
                        .test_support(),
                )
            })
            .into_any_element();
        let note = self.note.map(|note| {
            div()
                .flex_none()
                .mono(11.)
                .text_color(faint)
                .child(note)
                .into_any_element()
        });
        let check = self.checked.map(|checked| {
            let key = ElementId::NamedChild(Arc::new(self.id.clone()), "checked".into());
            let on = fade(key, checked, PANEL, window, cx);
            crate::seen::note(&check_id, on);
            div()
                .w(px(12.))
                .h(px(12.))
                .flex_none()
                .opacity(on)
                .child(
                    icon(Icon::Check)
                        .size(px(12. * (0.6 + 0.4 * on)))
                        .text_color(p.text),
                )
                .into_any_element()
        });
        let content: Vec<AnyElement> = cell
            .into_iter()
            .chain([words])
            .chain(note)
            .chain(check)
            .chain(self.trailing)
            .collect();
        let item = div()
            .id(self.id.clone())
            .named(role, named)
            .aria_selected(self.selected || self.marked)
            .when_some(on, |d, on| d.toggled(on))
            .when_some(described, |d, text| d.aria_description(text))
            .flex_none()
            .min_h(tokens().height().row.unwrap_or(px(30.)))
            .px(px(10.))
            .py(px(5.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_in(FontRole::Ui, 13.)
            .when_some(self.on_click, |d, f| {
                d.cursor_pointer()
                    .clicked(window, move |_, window, cx| f(window, cx))
            })
            .when(!active, |d| d.idle(true));
        let fill_id = ElementId::Name(format!("{}-fill", id_text(&self.id)).into());
        hoverable(item, move |d, t| {
            let t = if selected { 1.0 } else { t.max(marked) };
            let fill = if selected { p.sel } else { hover_bg.opacity(t) };
            crate::seen::note_colour(&fill_id, fill);
            d.text_color(mix(ink, hover_ink, t))
                .surface(Surface::new(Round::Control.or(px(6.))).fill(fill))
                .children(content)
        })
    }
}
