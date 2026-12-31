//! Buttons, the badge an icon button can carry, and the tooltip.
//!
//! Four kinds of text button and one size: every text button is 30 px high, 13 px medium, with
//! 12 px on each side; a kind changes the fill, the border and the ink, never the size. An icon
//! button is a 28 px square with a tooltip. There is no way to ask for another size: the look
//! gives them all ([`Sizes`](crate::look::Sizes)).
//!
//! The buttons of a dialog are stops of the Tab key ([`Modal`](crate::Modal)); one elsewhere is
//! given a focus to be one ([`Button::track_focus`]).
//!
//! A button is clicked, or held ([`Button::on_hold`]): what it does lasts as long as it is down.
//!
//! Pressed, a button shrinks a little over [`PRESS`](crate::motion::PRESS); in a look with a hard
//! shadow, it moves onto its shadow instead.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AccessibleAction, Anchor, AnyView, App, AppContext as _, ClickEvent, Context, Div, ElementId,
    Entity, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Render, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Task,
    TestSupportExt, Transformation, Window, anchored, deferred, div, point, px, radians,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::dot::DotKind;
use crate::hold::{By, Hold, OnHold, hold, let_go, take_hold, turn};
use crate::icons::{Icon, icon};
use crate::interact::{choose, fade, feel, focus_ring, wire_with};
use crate::layer;
use crate::look::{Radius, Shaped as _, Surface, look};
use crate::motion::{HOVER, Motion, PRESSED, TOOLTIP};
use crate::ring::ProgressRing;
use crate::space::SM;
use crate::theme::{Palette, palette, radius};
use crate::through::Through;
use crate::tokens::{Afloat, Round, hover_over, icon_side, paint, rounded};
use crate::typography::{FontRole, Type, drawn_line, lowered};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// Filled with the accent: the one main action of a view or a dialog (Save, Create, Send,
    /// Allow).
    Primary,
    /// Transparent with a stronger border: a page's or a section's actions.
    Secondary,
    /// No border, a hover background: Cancel, Deny, lesser actions.
    Quiet,
    /// Filled with the failure colour: only the action of a confirmation of something
    /// destructive ([`Confirm`](crate::Confirm)). In a [`Question`](crate::Question), where it
    /// stands beside a main action, its words and its border alone have that colour.
    Danger,
    /// A 28 px square holding one icon.
    Icon,
    /// A 30 px round primary holding one icon: the composer's send.
    Round,
    /// A 32 px round on the card's colour, bordered, holding one icon: a button that floats over
    /// a page (back to the end of a conversation).
    Float,
}

/// How far outside the button its focus ring stands: a ring on the edge of a filled button would
/// be lost in its fill.
pub(crate) const FOCUS_GAP: f32 = 3.;

thread_local! {
    static IN_DIALOG: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is built now is a dialog's own buttons.
fn in_dialog() -> bool {
    IN_DIALOG.get()
}

/// Cancel and the actions of a dialog: each button in it, whatever it is wrapped in, is a stop of
/// the Tab key.
pub(crate) fn dialog_buttons(buttons: impl IntoElement) -> impl IntoElement {
    Through::new(buttons).layout(|buttons, window, cx| {
        let around = IN_DIALOG.replace(true);
        let layout = buttons.request_layout(window, cx);
        IN_DIALOG.set(around);
        layout
    })
}

/// Which part of a [`SplitButton`](crate::SplitButton) a button is: it is square where it meets
/// the other.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Joined {
    First,
    /// The arrow, `narrow` after an icon button.
    Last {
        narrow: bool,
    },
}

/// The arrow of a split button after its line, after a text button and after an icon button.
const ARROW: f32 = 27.;
const ARROW_NARROW: f32 = 19.;

/// How far past its own edges a joined part is clipped: its shadow's room.
const SPILL: f32 = 4.;

/// The most a pill is high: a button of a toast.
const PILL: Pixels = px(30.);

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Button {
    pub(crate) id: ElementId,
    pub(crate) kind: ButtonKind,
    label: Option<SharedString>,
    icon: Option<Icon>,
    tooltip: Option<SharedString>,
    tooltip_hidden: bool,
    badge: Option<Badge>,
    ring: Option<ProgressRing>,
    pub(crate) focus: Option<FocusHandle>,
    pub(crate) full_width: bool,
    pub(crate) disabled: bool,
    pub(crate) chosen: Option<bool>,
    expanded: Option<bool>,
    pub(crate) ghost: bool,
    pub(crate) joined: Option<Joined>,
    /// How far the icon is turned, in radians.
    pub(crate) turned: Option<f32>,
    pub(crate) outlined: bool,
    dashed: bool,
    icon_only: bool,
    pill: bool,
    no_stop: bool,
    own_stop: bool,
    on_click: Option<OnClick>,
    on_hold: Option<OnHold>,
}

impl Button {
    fn new(id: impl Into<ElementId>, kind: ButtonKind) -> Self {
        Self {
            id: id.into(),
            kind,
            label: None,
            icon: None,
            tooltip: None,
            tooltip_hidden: false,
            badge: None,
            ring: None,
            focus: None,
            full_width: false,
            disabled: false,
            chosen: None,
            expanded: None,
            ghost: false,
            joined: None,
            turned: None,
            outlined: false,
            dashed: false,
            icon_only: false,
            pill: false,
            no_stop: false,
            own_stop: false,
            on_click: None,
            on_hold: None,
        }
    }

    pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, ButtonKind::Primary).label(label)
    }

    pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, ButtonKind::Secondary).label(label)
    }

    pub fn quiet(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, ButtonKind::Quiet).label(label)
    }

    /// The action of a confirmation of something destructive, and nothing else: a page or a row
    /// offers it as a "Remove…" item of its "⋯" menu, which opens the confirmation.
    pub fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, ButtonKind::Danger).label(label)
    }

    /// An icon button; `tooltip` says what it does (it is also its accessible name).
    pub fn icon(id: impl Into<ElementId>, glyph: Icon, tooltip: impl Into<SharedString>) -> Self {
        let mut button = Self::new(id, ButtonKind::Icon);
        button.icon = Some(glyph);
        button.tooltip = Some(tooltip.into());
        button
    }

    /// A round primary holding one icon; `tooltip` says what it does.
    pub fn round(id: impl Into<ElementId>, glyph: Icon, tooltip: impl Into<SharedString>) -> Self {
        let mut button = Self::new(id, ButtonKind::Round);
        button.icon = Some(glyph);
        button.tooltip = Some(tooltip.into());
        button
    }

    /// A round button floating over a page, on the card's colour, holding one icon; `tooltip`
    /// says what it does.
    pub fn float(id: impl Into<ElementId>, glyph: Icon, tooltip: impl Into<SharedString>) -> Self {
        let mut button = Self::new(id, ButtonKind::Float);
        button.icon = Some(glyph);
        button.tooltip = Some(tooltip.into());
        button
    }

    /// A quiet button that is one of several choices: it fills with the accent when it is the
    /// chosen one, and the fill moves over [`PANEL`](crate::motion::PANEL) when the choice does.
    pub fn choice(id: impl Into<ElementId>, label: impl Into<SharedString>, chosen: bool) -> Self {
        let mut button = Self::new(id, ButtonKind::Quiet).label(label);
        button.chosen = Some(chosen);
        button
    }

    /// A choice that stays quiet when it is the chosen one: the ground of a hover and the text's
    /// own ink move in over [`PANEL`](crate::motion::PANEL), never the accent fill (only Send is
    /// filled in the composer).
    pub fn ghost(mut self) -> Self {
        self.ghost = true;
        self
    }

    /// A danger that is not filled: the main action beside it is.
    pub(crate) fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }

    /// A [`secondary`](Self::secondary) in a dashed outline: what adds to the list it ends, its
    /// [`leading`](Self::leading) icon a "+". It is a stop of the Tab key by itself, and a press
    /// leaves the focus where it was.
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self.own_stop()
    }

    /// Draws only the icon (`.leading(..)`): a row that is short gives its optional chips up
    /// their words. The label stays the button's accessible name.
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// Whether what the button opens (a menu, a panel) is open: said to a screen reader.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Faded, and a click does nothing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// On or off: filled with the accent when on, the fill moving over
    /// [`PANEL`](crate::motion::PANEL).
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// An icon before the label.
    pub fn leading(mut self, glyph: Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Keeps the tooltip from showing (it stays the button's accessible name): a button whose
    /// menu is open would have it drawn over the menu.
    pub fn tooltip_hidden(mut self, hidden: bool) -> Self {
        self.tooltip_hidden = hidden;
        self
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// A ring around the button that fills with a share.
    pub fn ring(mut self, ring: ProgressRing) -> Self {
        self.ring = Some(ring);
        self
    }

    /// The button is what `focus` is on: it takes the focus by a click or the Tab key, and Enter
    /// and Space press it. While the keyboard is on it, a ring stands around it, fading over
    /// [`HOVER`](crate::motion::HOVER).
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// Not a stop of the Tab key of its own, even in a dialog: it is a part of a control that is
    /// one stop.
    pub(crate) fn no_stop(mut self) -> Self {
        self.no_stop = true;
        self
    }

    /// Round at both ends, and a little lower than the others: in a toast.
    pub(crate) fn pill(mut self) -> Self {
        self.pill = true;
        self
    }

    /// A stop of the Tab key with a focus of its own, as a button of a dialog is, wherever it is.
    pub(crate) fn own_stop(mut self) -> Self {
        self.own_stop = true;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// What lasts while the button is held: `f` is told `true` when it starts to be and `false`
    /// when it ends, by the left button of the pointer or by Space or Enter on its focus
    /// ([`track_focus`](Self::track_focus)). Meanwhile it is drawn pressed and on. A button that
    /// is held is not clicked: [`on_click`](Self::on_click) is not told.
    ///
    /// Each `true` is followed by one `false`: at the release, over the button or not; when the
    /// focus it has leaves it; when the window is no longer active; when it is disabled; when it
    /// is no longer drawn. A window that closes takes its button with it and says nothing: there
    /// is no window to say it in.
    ///
    /// An accessibility client can only click: a click holds, the next one lets go, and the
    /// button's toggled state says which it is.
    ///
    /// The button is known by its id from a frame to the next, which is then what must not change
    /// while it is held.
    pub fn on_hold(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hold = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let look = look();
        let sizes = look.sizes;
        let (state, now) = feel(&self.id, window, cx);
        let stop = (in_dialog() || self.own_stop) && !self.no_stop;
        let part = |name: &str| ElementId::Name(format!("{}-{name}", self.id).into());
        let focus = match self.focus {
            None if stop => {
                let kept = window.use_keyed_state(part("focus"), cx, |_, cx| cx.focus_handle());
                Some(kept.read(cx).clone())
            }
            focus => focus,
        };
        let held = self.on_hold.map(|tell| {
            let focus = focus.as_ref();
            hold(&self.id, &state, tell, self.disabled, focus, window, cx)
        });
        // Held, it is on; one that can be held is a choice from its first frame, so that the
        // fill moves.
        let chosen = match &held {
            Some((_, held)) => Some(*held || self.chosen == Some(true)),
            None => self.chosen,
        };
        let height = f32::from(match self.kind {
            ButtonKind::Icon => sizes.icon_button,
            ButtonKind::Float => sizes.float_button,
            _ if self.pill => sizes.button.min(PILL),
            _ => sizes.button,
        });
        // A dashed one is its outline.
        let secondary = paint(&p, |paints| paints.secondary)
            .filter(|_| self.kind == ButtonKind::Secondary && !self.dashed);
        let (fill, ink, hover_ink) = match self.kind {
            ButtonKind::Primary | ButtonKind::Round => (Some(p.acc), p.on_acc, p.on_acc),
            ButtonKind::Danger if self.outlined => (None, p.fail, p.fail),
            ButtonKind::Danger => (Some(p.fail), p.on_fail, p.on_fail),
            ButtonKind::Secondary => (secondary, p.text, p.text),
            ButtonKind::Quiet | ButtonKind::Icon => (None, p.mute, p.text),
            ButtonKind::Float => (Some(p.card), p.mute, p.text),
        };
        let border = match self.kind {
            ButtonKind::Secondary if secondary.is_some() => None,
            ButtonKind::Secondary | ButtonKind::Float => Some((p.line2, p.focus_line)),
            ButtonKind::Danger if self.outlined => Some((p.fail.opacity(0.45), p.fail)),
            _ => None,
        };
        let mut border = border.map(|(rest, hovered)| mix(rest, hovered, now.hover));
        let hover_bg = match self.kind {
            ButtonKind::Primary | ButtonKind::Round => mix(p.acc, p.on_acc, 0.08),
            ButtonKind::Danger if self.outlined => p.fail_bg,
            ButtonKind::Danger => mix(p.fail, p.text, 0.15),
            _ => match secondary {
                Some(fill) => mix(fill, p.text, 0.15),
                None => hover_over(&p),
            },
        };
        let mut background = match fill {
            Some(fill) => mix(fill, hover_bg, now.hover),
            None => hover_bg.opacity(now.hover),
        };
        let mut ink_now = mix(ink, hover_ink, now.hover);
        if let Some(chosen) = chosen {
            let t = choose(&state, chosen, window, cx);
            if self.ghost {
                background = mix(background, hover_over(&p), t);
                ink_now = mix(ink_now, p.text, t);
            } else {
                background = mix(background, p.acc, t);
                ink_now = mix(ink_now, p.on_acc, t);
                // Chosen by its owner, its border goes with the fill.
                if self.chosen.is_some() {
                    border = border.map(|line| mix(line, p.acc, t));
                }
            }
        }
        crate::seen::note_colour(&part("fill"), background);
        // GPUI cannot scale an element: pressing shrinks the background layer instead, or, with
        // a hard shadow, moves the button onto it.
        let pressed = (1.0 - now.scale) / (1.0 - PRESSED);
        let shadow = look
            .shadow
            .filter(|_| fill.is_some() || border.is_some() || chosen == Some(true));
        let inset = match shadow {
            Some(_) => px(0.),
            None => px(height * (1.0 - now.scale) / 2.0),
        };
        let (dx, dy) = shadow.map_or((px(0.), px(0.)), |shadow| {
            (shadow.x * pressed, shadow.y * pressed)
        });
        let label = self.label.clone();
        let tooltip = self.tooltip.clone();
        let accessible = label
            .clone()
            .or_else(|| tooltip.clone())
            .unwrap_or_default();

        let round = self.pill || matches!(self.kind, ButtonKind::Round | ButtonKind::Float);
        let shape = if round {
            Surface::full()
        } else {
            Surface::new(Round::Control.or(radius::BUTTON))
        };
        let outline = shape.fill(background).line_some(border);
        let outline = match self.dashed {
            true => outline.dashed(),
            false => outline,
        };
        // A joined part's surface goes on past the seam, where it is cut off: square there, and
        // without a border.
        let joined = self.joined;
        let past = rounded(Round::Control, radius::BUTTON) + px(SPILL);
        let (before, after) = match joined {
            None => (px(0.), px(0.)),
            Some(Joined::First) => (px(0.), past),
            Some(Joined::Last { .. }) => (past, px(0.)),
        };
        let mut layers = Vec::new();
        if let Some(shadow) = shadow {
            layers.push(
                div()
                    .id(part("shadow"))
                    .absolute()
                    .top(shadow.y)
                    .bottom(-shadow.y)
                    .left(shadow.x - before)
                    .right(-shadow.x - after)
                    .surface(shape.fill(shadow.color.of(&p)))
                    .test_support()
                    .into_any_element(),
            );
        }
        layers.push(
            div()
                .id(part("surface"))
                .absolute()
                .top(inset + dy)
                .bottom(inset - dy)
                .left(inset + dx - before)
                .right(inset - dx - after)
                .when(self.kind == ButtonKind::Float, |d| d.float_shadow(&p))
                .surface(outline)
                .test_support()
                .into_any_element(),
        );
        if let Some(joined) = joined {
            let spill = px(-SPILL);
            let first = joined == Joined::First;
            layers = vec![
                div()
                    .absolute()
                    .top(spill)
                    .bottom(spill)
                    .left(if first { spill } else { px(0.) })
                    .right(if first { px(0.) } else { spill })
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top(-spill)
                            .bottom(-spill)
                            .left(if first { -spill } else { px(0.) })
                            .right(if first { px(0.) } else { -spill })
                            .children(layers),
                    )
                    .into_any_element(),
            ];
        }
        let mut button = div()
            .id(self.id.clone())
            .named(Role::Button, accessible)
            .when_some(chosen, |d, chosen| d.toggled(chosen))
            .when_some(self.expanded, |d, open| d.aria_expanded(open))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(height))
            .text_color(ink_now)
            .control_text()
            .text_in(FontRole::Control, 13.)
            .medium()
            .whitespace_nowrap()
            .children(layers);
        // Disabled while it has the focus (what it does is under way), it keeps it.
        let focus = match stop {
            true => focus.map(|focus| focus.tab_stop(!self.disabled)),
            false => focus,
        };
        if let Some(focus) = &focus {
            button = button.children(crate::follow::stop(focus.is_focused(window)));
        }
        let focused = focus.as_ref();
        let focused = focused.map(|focus| focus_ring(&self.id, focus, window, cx));
        if let Some((focused, ink)) = focused.filter(|(focused, _)| *focused > 0.0) {
            let ring = if round {
                Surface::full()
            } else {
                Surface::new(Round::Control.or(radius::BUTTON).grown(FOCUS_GAP))
            };
            button = button.child(
                div()
                    .absolute()
                    .inset(px(-FOCUS_GAP))
                    .surface(ring.ring(ink.opacity(focused))),
            );
        }
        button = match self.kind {
            _ if matches!(joined, Some(Joined::Last { .. })) => {
                let narrow = joined == Some(Joined::Last { narrow: true });
                button.w(px(if narrow { ARROW_NARROW } else { ARROW }))
            }
            ButtonKind::Icon => button.w(sizes.icon_button),
            ButtonKind::Round => button.w(sizes.button),
            ButtonKind::Float => button.w(sizes.float_button),
            _ => button.px(sizes.button_padding),
        };
        if self.full_width {
            button = button.w_full();
        }
        if let Some(ring) = self
            .ring
            .and_then(|ring| crate::ring::ring(ring, window, cx))
        {
            button = button.child(ring);
        }
        if let Some(glyph) = self.icon {
            let size = match self.kind {
                _ if self.turned.is_some() => 12.,
                ButtonKind::Icon => icon_side(15.),
                _ => icon_side(14.),
            };
            let mut drawn = icon(glyph);
            if let Some(turned) = self.turned {
                drawn = drawn.with_transformation(Transformation::rotate(radians(turned)));
            }
            button = button.child(
                drawn
                    .id(glyph.glyph_id())
                    .size(px(size * glyph.scale()))
                    .text_color(ink_now)
                    .relative()
                    .when(shadow.is_some(), |d| d.left(dx).top(dy))
                    .test_support(),
            );
        }
        if let Some(label) = label.filter(|_| !self.icon_only) {
            button = button.child(
                div()
                    .id(part("label"))
                    .relative()
                    .when(shadow.is_some(), |d| d.left(dx).top(dy))
                    .child(label)
                    .test_support(),
            );
        }
        let (badge, kind) = match self.badge {
            Some(Badge {
                face: Face::Dot(kind),
            }) => (None, Some(kind)),
            badge => (badge, None),
        };
        if let Some(badge) = badge {
            // One that a pixel grid made larger grows from its middle, not over the icon.
            let out = px(lowered(FontRole::Mono, 9.5, 14.));
            button = button.child(
                div()
                    .absolute()
                    .top(px(1.) - out + dy)
                    .right(px(0.) - out - dx)
                    .child(badge),
            );
        }
        // Always asked, with no dot too: one that is left out of a frame folds away.
        if let Some(dot) = crate::dot::dot(&self.id, kind, window, cx) {
            button = button.child(
                div()
                    .absolute()
                    .top(px(crate::dot::INSET) + dy)
                    .right(px(crate::dot::INSET) - dx)
                    .child(dot),
            );
        }
        // GPUI places its own tooltip under the pointer, in front of the element it describes:
        // this one is anchored to the element.
        let tip = tip_state(&self.id, window, cx);
        let shown = tip.update(cx, |tip, cx| tip.sample(self.tooltip_hidden, window, cx));
        if let Some(text) = tooltip.filter(|_| shown > 0.0) {
            button = button.child(tooltip_overlay(&self.id, text, height, shown, p));
        }
        let down = tip.clone();
        button = button.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            // In a dialog, a press leaves the focus in the field that has it; a stop of its own does
            // the same.
            if stop {
                window.prevent_default();
            }
            down.update(cx, |tip, cx| tip.rest(false, cx));
        });
        // Enabled or not is a state: it fades over HOVER instead of switching.
        let enabled = fade(
            ElementId::NamedChild(Arc::new(self.id.clone()), "enabled".into()),
            !self.disabled,
            HOVER,
            window,
            cx,
        );
        if enabled < 1.0 {
            button = button.opacity(0.35 + 0.65 * enabled);
        }
        match (held, self.on_click) {
            (Some((hold, _)), _) if !self.disabled => {
                button = held_by(button, hold, window);
            }
            (None, Some(on_click)) if !self.disabled => {
                button = button.cursor_pointer().clicked(window, on_click);
            }
            _ => button = button.idle(self.disabled),
        }
        let on_hover = tip.clone();
        wire_with(button, state, true, move |hovered, cx| {
            on_hover.update(cx, |tip, cx| tip.rest(hovered, cx));
        })
        .test_support()
        // After `test_support`, which tells a test only of a focus given from there on.
        .when_some(focus, |d, focus| d.track_focus(&focus))
    }
}

/// Listens to what holds `button` and lets it go: the pointer, the keys on its focus, and a
/// client's click.
fn held_by(button: Stateful<Div>, hold: Entity<Hold>, window: &mut Window) -> Stateful<Div> {
    let down = hold.clone();
    let up = hold.clone();
    let out = hold.clone();
    let key_down = hold.clone();
    let key_up = hold.clone();
    button
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            take_hold(&down, By::Pointer, window, cx)
        })
        // Before anything under the pointer can keep the release to itself.
        .capture_any_mouse_up(move |event, window, cx| {
            if event.button == MouseButton::Left {
                let_go(&up, Some(&By::Pointer), window, cx);
            }
        })
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            let_go(&out, Some(&By::Pointer), window, cx)
        })
        .on_key_down(move |event, window, cx| {
            let key = &event.keystroke;
            // A repeat starts nothing: what ended while the key was down stays ended.
            if !event.is_held
                && matches!(key.key.as_str(), "enter" | "space")
                && !key.modifiers.modified()
            {
                take_hold(&key_down, By::Key(key.key.clone()), window, cx);
            }
        })
        .on_key_up(move |event, window, cx| {
            let by = By::Key(event.keystroke.key.clone());
            let_go(&key_up, Some(&by), window, cx)
        })
        .asked(window, AccessibleAction::Click, move |window, cx| {
            turn(&hold, window, cx)
        })
}

use gpui_kit::prelude::FluentBuilder as _;

/// A count or a mark on an icon button: the bell's count, the amber "!" on a button that needs a look.
/// Amber, because it only ever counts what waits for the user.
#[derive(IntoElement, Clone)]
pub struct Badge {
    face: Face,
}

#[derive(Clone)]
enum Face {
    Text(SharedString),
    Dot(DotKind),
}

impl Badge {
    pub fn count(n: usize) -> Self {
        Self {
            face: Face::Text(n.to_string().into()),
        }
    }

    pub fn alert() -> Self {
        Self {
            face: Face::Text("!".into()),
        }
    }

    /// An 8 px dot on the button's corner, of `kind`: it says a state without a word. On a
    /// button it scales and fades in, cross-fades when its kind changes, and fades out when the
    /// button is built without it.
    pub fn dot(kind: DotKind) -> Self {
        Self {
            face: Face::Dot(kind),
        }
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let text = match self.face {
            Face::Text(text) => text,
            Face::Dot(kind) => return crate::dot::still(kind, p).into_any_element(),
        };
        div()
            .min_w(px(14.))
            .h(px(drawn_line(FontRole::Mono, 9.5, 14.)))
            .px(px(3.))
            .surface(Surface::new(Radius::Px(px(7.))).fill(p.wait))
            .text_color(p.on_wait)
            .mono(9.5)
            .text_lines(FontRole::Mono, 9.5, 14.)
            .semibold()
            .flex()
            .justify_center()
            .child(text)
            .into_any_element()
    }
}

/// A short label shown on hover: it fades in over [`HOVER`](crate::motion::HOVER).
pub struct Tooltip {
    text: SharedString,
    shown: Motion,
}

impl Tooltip {
    pub fn view(text: SharedString, cx: &mut App) -> AnyView {
        let now = cx.background_executor().now();
        let mut shown = Motion::settled(0.0);
        shown.animate(1.0, HOVER, now, cx.reduce_motion());
        cx.new(|_| Self { text, shown }).into()
    }
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let now = cx.background_executor().now();
        if self.shown.is_running(now) {
            window.request_animation_frame();
        }
        bubble(self.text.clone(), p).opacity(self.shown.value(now))
    }
}

fn bubble(text: SharedString, p: Palette) -> gpui_kit::Div {
    div()
        .px(px(8.))
        .py(px(4.))
        .surface(
            Surface::new(Round::Small.or(px(6.)))
                .fill(p.card2)
                .line(p.line2),
        )
        .afloat(Afloat::Tooltip, 1., &p)
        .text_color(p.text)
        .ui_text()
        .text_in(FontRole::Ui, 12.)
        .whitespace_nowrap()
        .child(SharedString::from(broken(&text)))
}

/// The longest line of a tooltip before it is broken.
const TIP_LINE: usize = 48;

/// A tooltip is one line, which a whole path would stretch past the window: a text with no space
/// in it is broken after a `/` (else every `TIP_LINE` characters) so that it keeps to lines of
/// about `TIP_LINE`.
fn broken(text: &str) -> String {
    if text.chars().count() <= TIP_LINE || text.contains(char::is_whitespace) {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut line = 0;
    for piece in text.split_inclusive('/') {
        let mut piece = piece;
        if line > 0 && line + piece.chars().count() > TIP_LINE {
            out.push('\n');
            line = 0;
        }
        while piece.chars().count() > TIP_LINE {
            let cut = piece
                .char_indices()
                .nth(TIP_LINE)
                .map_or(piece.len(), |(at, _)| at);
            out.push_str(&piece[..cut]);
            out.push('\n');
            piece = &piece[cut..];
        }
        out.push_str(piece);
        line += piece.chars().count();
    }
    out
}

/// Whether the pointer rests on a button, and how far its tooltip is shown (0 to 1).
struct Tip {
    shown: Motion,
    /// The wait before the tooltip comes; dropping it cancels it.
    wait: Option<Task<()>>,
}

fn tip_state(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Tip> {
    let key = ElementId::NamedChild(Arc::new(id.clone()), "tooltip".into());
    window.use_keyed_state(key, cx, |_, _: &mut Context<Tip>| Tip {
        shown: Motion::settled(0.0),
        wait: None,
    })
}

impl Tip {
    /// The pointer came or went: it comes after [`TOOLTIP`] of rest, and goes at once.
    fn rest(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.wait = None;
        if hovered {
            self.wait = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TOOLTIP).await;
                this.update(cx, |tip, cx| tip.fade(1.0, cx)).ok();
            }));
        } else {
            self.fade(0.0, cx);
        }
    }

    fn fade(&mut self, target: f32, cx: &mut Context<Self>) {
        if self.shown.target() != target {
            let now = cx.background_executor().now();
            self.shown.animate(target, HOVER, now, cx.reduce_motion());
            cx.notify();
        }
    }

    /// How far it is shown now. A button that hides its tooltip (its menu is open) loses the
    /// pointer's rest, so the tooltip does not come back when the menu closes.
    fn sample(&mut self, hidden: bool, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        if hidden {
            self.wait = None;
            self.shown = Motion::settled(0.0);
            return 0.0;
        }
        let now = cx.background_executor().now();
        if self.shown.is_running(now) {
            window.request_animation_frame();
        } else {
            self.shown.settle(now);
        }
        self.shown.value(now)
    }
}

/// Gives an element that is no button the tooltip of one: after [`TOOLTIP`] of rest it fades in
/// anchored to it (`<id>-tooltip`), `height` being the element's own. The element needs an id.
pub fn tipped(
    mut element: Stateful<Div>,
    text: impl Into<SharedString>,
    height: f32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id = element
        .interactivity()
        .element_id
        .clone()
        .expect("an element with a tooltip has an id");
    let tip = tip_state(&id, window, cx);
    let shown = tip.update(cx, |tip, cx| tip.sample(false, window, cx));
    let mut element = element.relative();
    if shown > 0.0 {
        let p = palette(cx);
        element = element.child(tooltip_overlay(&id, text.into(), height, shown, p));
    }
    let down = tip.clone();
    element
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            down.update(cx, |tip, cx| tip.rest(false, cx));
        })
        .on_hover(move |hovered, _, cx| tip.update(cx, |tip, cx| tip.rest(*hovered, cx)))
        .test_support()
}

/// The tooltip of the button `id`, drawn after everything else: centred below it with a gap, above
/// it when the window has no room below, kept inside the window sideways. It takes no pointer, so
/// the button keeps its hover.
fn tooltip_overlay(
    id: &ElementId,
    text: SharedString,
    height: f32,
    shown: f32,
    p: Palette,
) -> impl IntoElement {
    let name = ElementId::Name(format!("{id}-tooltip").into());
    let tip = anchored()
        .anchor(Anchor::TopCenter)
        .offset(point(px(0.), px(height)))
        .child(
            // The padding is the gap on either side of the button, whichever it opens on.
            div().py(SM).child(
                bubble(text.clone(), p)
                    .id(name)
                    .named(Role::Tooltip, text)
                    .opacity(shown)
                    .test_support(),
            ),
        );
    div()
        .absolute()
        .top_0()
        .left_1_2()
        .child(deferred(tip).priority(layer::TOOLTIP))
}
