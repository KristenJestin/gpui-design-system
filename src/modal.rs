//! `Modal`: a dialog over the page for every form that adds or changes something: a title, one
//! sentence under it, the fields, then Cancel and the main action on the right. Escape, Cancel
//! and a click outside it close it. It is 520 px wide, 640 for a wide form, with 24 px on each
//! side. In a window too small for it, the fields scroll between the title and the buttons,
//! which stay in sight.
//!
//! It is drawn after everything else, above the page's dropdowns, over a scrim that takes the
//! clicks meant for the page. The list of a select or a menu opened inside it is drawn above it
//! ([`layer`](crate::layer)).
//!
//! The keys are its own while it is open: Tab and Shift+Tab go round its stops, never to the page
//! behind. Cancel and the actions are stops, after the fields. The owner gives the focus to its
//! first field when it opens it, the dialog takes it otherwise, never a button of its own, and once
//! it closes the focus goes back where it was. The body scrolls to the stop that has the focus
//! ([`FollowFocus`]).
//!
//! The owner draws it all the time and says whether it is [`open`](Modal::open): the scrim fades
//! and the dialog fades and rises when it opens, and the other way when it closes. Once the close
//! animation has ended nothing is drawn.
//!
//! A [`large`](Modal::large) one is for looking at something at length (a command's output): nearly
//! the whole window, a margin around it; the title and its sentence on the left of the header, the
//! actions and a close button on its right, no Cancel and no footer, and the body takes all the
//! height left, for its owner to scroll.
//!
//! A [`fitting`](Modal::fitting) one is the large one wrapped around its body, for looking at
//! something whose size is known (a picture): the dialog is as big as what it holds, at least wide
//! enough for its header and at most the window less its margin, and its owner sizes the body.
//!
//! A [`crossed`](Modal::crossed) one is closed by a cross in its header, with no Cancel: for a
//! form that keeps what was typed, or one that saves as it goes.
//!
//! A [`search`](Modal::search) is the same dialog for finding something (the window's quick
//! switcher): near the top of the window, where the eye already is, its height following its
//! results; its field above the results, which scroll; no title drawn and no Cancel.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, anchored, deferred, div, point, px,
};

use crate::a11y::Says as _;
use crate::button::{Button, dialog_buttons};
use crate::follow::FollowFocus;
use crate::icons::Icon;
use crate::inert::inert;
use crate::interact::{dismiss_on_navigate, open_holding_overlay};
use crate::layer;
use crate::look::{Shaped as _, Side, Surface, look};
use crate::motion::{MODAL, Motion, RISE};
use crate::space;
use crate::theme::palette;
use crate::tokens::{Afloat, Round, dialogs, icon_side, paint, tokens};
use crate::typography::{FontRole, Type, drawn_line};

/// What a modal remembers between two frames: whether it was open, and its entrance.
struct Shown {
    open: bool,
    motion: Motion,
    focus: FocusHandle,
    /// What had the focus when it was last drawn closed.
    before: Option<FocusHandle>,
    /// Alive for as long as the dialog is drawn: what is behind an open one is out of reach.
    drawn: Rc<()>,
    /// Where the body is scrolled, when the owner does not keep it.
    scroll: ScrollHandle,
}

type Handler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type KeyHandler = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Modal {
    id: ElementId,
    title: SharedString,
    sentence: Option<SharedString>,
    under_title: Option<AnyElement>,
    wide: bool,
    body: Vec<AnyElement>,
    kept: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    aside: Vec<AnyElement>,
    on_close: Option<Handler>,
    open: bool,
    cancel: SharedString,
    takes_focus: bool,
    alert: bool,
    search: bool,
    large: bool,
    crossed: bool,
    fit: bool,
    above: Vec<AnyElement>,
    scroll: Option<ScrollHandle>,
    on_key: Option<KeyHandler>,
}

impl Modal {
    /// A dialog `id`, its scrim `<id>-scrim` and its Cancel button `<id>-cancel`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            sentence: None,
            under_title: None,
            wide: false,
            body: Vec::new(),
            kept: Vec::new(),
            actions: Vec::new(),
            aside: Vec::new(),
            on_close: None,
            open: true,
            cancel: "Cancel".into(),
            takes_focus: false,
            alert: false,
            search: false,
            large: false,
            crossed: false,
            fit: false,
            above: Vec::new(),
            scroll: None,
            on_key: None,
        }
    }

    /// A search over the page rather than a form: near the top of the window, 640 px wide, its
    /// title said as its label and not drawn, no Cancel (Escape and a click outside close it),
    /// and its body (the results) drawn close together.
    pub fn search(mut self) -> Self {
        self.search = true;
        self
    }

    /// Nearly the whole window, to look at something at length: its actions are in the header
    /// beside a close button, there is no Cancel, and the body takes the height left.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// Closed by a cross in its header, `<id>-close`, in place of Cancel; its buttons are its
    /// actions alone, and with none it has no footer. Escape and a click outside close it too.
    pub fn crossed(mut self) -> Self {
        self.crossed = true;
        self
    }

    /// The large modal's header around a body of the owner's size: the dialog wraps it (at least
    /// [`space::DIALOG_FIT_MIN`] wide so that the header fits, at most the window less its
    /// margin) instead of filling the window. The owner keeps its body within what the window
    /// leaves it.
    pub fn fitting(mut self) -> Self {
        self.large = true;
        self.fit = true;
        self
    }

    /// What stays in sight above the body, whatever it has scrolled to: a search's field.
    pub fn above(mut self, element: impl IntoElement) -> Self {
        self.above.push(element.into_any_element());
        self
    }

    /// The body's scroll, which the owner moves: the result the arrows mark stays in sight.
    pub fn scroll(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }

    /// A key pressed in it, other than Escape: a search's arrows.
    pub fn on_key(mut self, f: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_key = Some(Rc::new(f));
        self
    }

    /// What goes under the title and its sentence, in the header: a run's address.
    pub fn under_title(mut self, element: Option<impl IntoElement>) -> Self {
        self.under_title = element.map(IntoElement::into_any_element);
        self
    }

    /// One sentence under the title: what the thing is, or what the action does.
    pub fn sentence(mut self, sentence: impl Into<SharedString>) -> Self {
        self.sentence = Some(sentence.into());
        self
    }

    /// 640 px instead of 520: a form with wide fields.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// Takes the focus itself when it opens, whatever its owner gave it to: a dialog with no field.
    pub fn takes_focus(mut self) -> Self {
        self.takes_focus = true;
        self
    }

    /// Said to a screen reader as an alert: a confirmation, which interrupts.
    pub(crate) fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    /// What the button that closes it says, `Cancel` unless said: a dialog that changes nothing
    /// says `Close`.
    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel = label.into();
        self
    }

    /// Whether it is open, `true` unless said.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What stays in sight under the fields, above the buttons, whatever the body has scrolled
    /// to: a refusal. It takes no room while it is empty, and folds as the owner animates it.
    pub fn kept(mut self, element: impl IntoElement) -> Self {
        self.kept.push(element.into_any_element());
        self
    }

    /// The main action, after Cancel: a primary button, or what stands for it while it runs.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// An action away from the others, at the left of the buttons: one not to be taken for them.
    pub(crate) fn aside(mut self, action: impl IntoElement) -> Self {
        self.aside.push(action.into_any_element());
        self
    }

    /// Escape, Cancel and a click outside call it.
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl ParentElement for Modal {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.into()),
    }
}

/// The width of a dialog, `wide` or not.
pub(crate) fn dialog_width(wide: bool) -> Pixels {
    match wide {
        true => space::DIALOG_WIDE,
        false => dialogs().width.unwrap_or(space::DIALOG),
    }
}

/// The space on each side of what a dialog holds.
pub(crate) fn dialog_side() -> Pixels {
    dialogs().side.unwrap_or(px(24.))
}

impl RenderOnce for Modal {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(part(&self.id, "motion"), cx, |_, cx| Shown {
            open: false,
            motion: Motion::settled(0.0),
            focus: cx.focus_handle(),
            before: None,
            drawn: Rc::new(()),
            scroll: ScrollHandle::new(),
        });
        let drawn = state.read(cx).drawn.clone();
        crate::a11y::dialog(&self.id, self.open, &drawn, window, cx);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let focus = state.read(cx).focus.clone();
        let changed = state.read(cx).open != self.open;
        state.update(cx, |shown, _| {
            if changed {
                shown.open = self.open;
                let target = if self.open { 1.0 } else { 0.0 };
                shown.motion.animate(target, MODAL, now, reduce);
            }
        });
        let own_scroll = state.read(cx).scroll.clone();
        if changed && self.open {
            // Opened again, it is at its top.
            own_scroll.set_offset(point(px(0.), px(0.)));
            let (focus, before) = (focus.clone(), state.read(cx).before.clone());
            let (takes, drawn) = (self.takes_focus, drawn.clone());
            window.defer(cx, move |window, cx| {
                crate::held::opened(&focus, before, takes, &drawn, window, cx)
            });
        } else if changed {
            crate::held::closed(&focus, window, cx);
        } else if self.open {
            crate::held::drawn(&focus, window, cx);
        } else if !focus.contains_focused(window, cx) {
            let before = window.focused(cx);
            // Written on a change alone: a state written as it is drawn may be drawn again.
            if state.read(cx).before != before {
                state.update(cx, |shown, _| shown.before = before);
            }
        }
        let motion = state.read(cx).motion;
        if motion.is_running(now) {
            window.request_animation_frame();
        } else {
            state.update(cx, |shown, _| shown.motion.settle(now));
        }
        let t = motion.value(now);
        // Out of the page's flow, open or not: a modal takes no room and no gap where it is drawn.
        if !self.open && t == 0.0 {
            return div().absolute().into_any_element();
        }
        let p = palette(cx);
        let viewport = window.viewport_size();
        let close = self.on_close.clone();
        let close = move |window: &mut Window, cx: &mut App| {
            if let Some(close) = &close {
                close(window, cx);
            }
        };
        if self.open {
            open_holding_overlay(self.id.clone(), close.clone(), window, cx);
        }
        let (on_scrim, on_key, on_cancel) = (close.clone(), close.clone(), close.clone());
        let scrim = div()
            .id(part(&self.id, "scrim"))
            .absolute()
            .inset_0()
            .bg(p.scrim.opacity(t))
            // One that closes is over the window and takes no more of the pointer: a click on it
            // is for the page.
            .when(self.open, |d| {
                d.occlude()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| on_scrim(window, cx))
            })
            .test_support();
        let scrim = dismiss_on_navigate(scrim, close.clone());
        let scrim = match self.open {
            true => scrim.into_any_element(),
            false => inert(scrim).into_any_element(),
        };
        let search = self.search;
        let large = self.large;
        let fit = self.fit;
        let title = self.title.clone();
        let (header_actions, footer_actions) = if large {
            (std::mem::take(&mut self.actions), Vec::new())
        } else {
            (Vec::new(), std::mem::take(&mut self.actions))
        };
        let on_close_button = close.clone();
        let width = if fit {
            // Not fixed: the dialog takes its body's width.
            space::DIALOG_FIT_MIN
        } else if large {
            viewport.width - space::XL * 2.
        } else {
            dialog_width(self.wide || search)
        };
        let side = dialog_side();
        let frame = dialogs();
        let surface = paint(&p, |paints| paints.dialog).unwrap_or(p.card);
        crate::seen::note_colour(&part(&self.id, "fill"), surface);
        let titles = (!search).then(|| {
            div()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .id(part(&self.id, "title"))
                        .named(Role::Heading, self.title.clone())
                        .text_lines(FontRole::Title, 15., 22.)
                        .semibold()
                        .title_text()
                        .when_some(frame.title, |d, step| d.text_step(step))
                        .child(self.title)
                        .test_support(),
                )
                .children(self.sentence.map(|sentence| {
                    div()
                        .id(part(&self.id, "sentence"))
                        .says(sentence.clone())
                        .text_lines(FontRole::Ui, 13., 20.)
                        .text_color(p.mute)
                        .child(sentence)
                        .test_support()
                }))
                .children(self.under_title)
        });
        let header = titles.map(|titles| {
            let header = div().flex_none().pt(px(20.)).px(side).flex();
            let cross = || {
                dialog_buttons(
                    Button::icon(part(&self.id, "close"), Icon::Close, "Close (Esc)")
                        .on_click(move |_, window, cx| on_close_button(window, cx)),
                )
            };
            if large {
                header
                    .items_start()
                    .gap(space::step(space::MD))
                    .child(titles.flex_1().min_w_0().flex())
                    .children(header_actions.into_iter().map(dialog_buttons))
                    .child(cross())
            } else if self.crossed {
                // The cross is on the title's line, whatever its height, and its glyph, not its
                // square, is at the edge of what the dialog holds.
                let line = match frame.title {
                    Some(step) => tokens().text_style(step).line,
                    None => drawn_line(FontRole::Title, 15., 22.),
                };
                let around = (look().sizes.icon_button - px(icon_side(15.))) / 2.;
                header
                    .items_start()
                    .gap(space::step(space::MD))
                    .child(titles.flex_1().min_w_0().flex())
                    .child(
                        div()
                            .flex_none()
                            .h(px(line))
                            .mr(-around)
                            .flex()
                            .items_center()
                            .child(cross()),
                    )
            } else {
                header.flex_col().child(titles.flex())
            }
        });
        let above = (!self.above.is_empty()).then(|| {
            div()
                .flex_none()
                .p(space::step(space::MD))
                .edge(Side::Bottom, p.line)
                .children(self.above)
        });
        // It scrolls inside a column of its own, so that the rows keep their heights while it
        // is shorter than they are; the title above and the buttons below stay where they are.
        let scroll = self.scroll.unwrap_or(own_scroll);
        let body = (!self.body.is_empty()).then(|| {
            let scrolled = div()
                .id(part(&self.id, "body"))
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&scroll);
            if search {
                // The results are the scrolled element's own children, so that the owner scrolls
                // to one by its place; each keeps its height while the list is shorter.
                scrolled
                    .p(space::step(space::SM))
                    .flex()
                    .flex_col()
                    .children(
                        self.body
                            .into_iter()
                            .map(|child| div().flex_none().child(child)),
                    )
                    .into_any_element()
            } else if large {
                // The owner's body takes the height and scrolls what it holds itself.
                div()
                    .id(part(&self.id, "body"))
                    .when(fit, |d| d.flex_initial())
                    .when(!fit, |d| d.flex_1())
                    .min_h_0()
                    .px(side)
                    .pt(px(16.))
                    .pb(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .children(self.body)
                    .into_any_element()
            } else {
                let content = div()
                    .py(px(20.))
                    .px(side)
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .children(self.body);
                FollowFocus::new(part(&self.id, "body"), &scroll, scrolled.child(content))
                    .into_any_element()
            }
        });
        let kept = div()
            .flex_none()
            .when(!search, |d| d.px(side))
            .flex()
            .flex_col()
            .children(self.kept);
        let has_foot = !self.crossed || !footer_actions.is_empty() || !self.aside.is_empty();
        let footer = (!search && !large && has_foot).then(|| {
            // With no room for them all, the buttons go onto other lines, the one aside alone.
            let row = || {
                let row = div().flex().flex_wrap().justify_end().items_center();
                row.gap(px(8.))
            };
            let aside = self.aside.into_iter().map(dialog_buttons);
            row()
                .flex_none()
                .pt(px(14.))
                .pb(px(20.))
                .px(side)
                .when(frame.foot_line, |d| d.edge(Side::Top, p.line))
                .children(aside.map(|action| div().mr_auto().child(action)))
                .child(
                    row()
                        .children((!self.crossed).then(|| {
                            dialog_buttons(
                                Button::quiet(part(&self.id, "cancel"), self.cancel)
                                    .on_click(move |_, window, cx| on_cancel(window, cx)),
                            )
                        }))
                        .children(footer_actions.into_iter().map(dialog_buttons)),
                )
        });
        let on_other_key = self.on_key;
        let panel = div()
            .id(self.id.clone())
            .when(self.open, |d| d.occlude())
            .relative()
            .top(px(RISE * (1.0 - t)))
            .opacity(t)
            .when(fit, |d| d.min_w(width))
            .when(!fit, |d| d.w(width))
            .max_w(viewport.width - px(48.))
            .when(large && !fit, |d| d.h(viewport.height - space::XL * 2.))
            .max_h(if search {
                viewport.height - space::XXXL * 2.
            } else {
                viewport.height - px(48.)
            })
            .named(
                match self.alert {
                    true => Role::AlertDialog,
                    false => Role::Dialog,
                },
                title,
            )
            .noting(|node| node.set_modal())
            .surface(
                Surface::new(Round::Dialog.or(px(14.)))
                    .fill(surface)
                    .line(p.line2),
            )
            .afloat(Afloat::Dialog, 1., &p)
            .ui_text()
            .text_color(p.text)
            .flex()
            .flex_col()
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    on_key(window, cx);
                } else if let Some(on_other_key) = &on_other_key {
                    on_other_key(event, window, cx);
                }
            })
            .children(header)
            .children(above)
            .children(body)
            .child(kept)
            .children(footer);
        let held = focus.clone();
        let panel = panel.test_support().focus_trap(self.id, &focus);
        // A press on a button or between two fields leaves the focus in the field that has it.
        let panel = panel.when(!self.takes_focus, |panel| {
            panel.on_any_mouse_down(move |_, window, cx| {
                if held.contains_focused(window, cx) {
                    window.prevent_default();
                }
            })
        });
        let panel = dismiss_on_navigate(panel, close);
        let layer = deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .w(viewport.width)
                    .h(viewport.height)
                    .relative()
                    .flex()
                    .justify_center()
                    .map(|d| {
                        if search {
                            d.items_start().pt(space::step(space::XXXL))
                        } else {
                            d.items_center()
                        }
                    })
                    .child(scrim)
                    .child(match self.open {
                        true => panel.into_any_element(),
                        false => inert(panel).into_any_element(),
                    }),
            ),
        )
        .priority(layer::MODAL);
        div().absolute().child(layer).into_any_element()
    }
}
