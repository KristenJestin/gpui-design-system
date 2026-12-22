//! `Swatches`: a few colours to choose among, each a round button of its own colour. The chosen
//! one has a ring in the ink colour that moves in over [`PANEL`](crate::motion::PANEL) as the
//! choice changes; the others' ring fades in over [`HOVER`](crate::motion::HOVER) under the
//! pointer. Each swatch says its name as its label and in a tooltip. Put it in a
//! [`Field`](crate::Field), which draws the label above it.
//!
//! A custom swatch ([`Swatches::custom`]) comes after the fixed ones: a ring with a "+" until a
//! colour is picked, that colour once it is, and then the chosen one. Its click opens a
//! [`ColourPicker`] in a [`Popover`] anchored to it, which says each colour picked, live; Escape
//! or a click outside closes it and the colour stays.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext as _, ElementId, Entity, FocusHandle, Hsla, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::tipped;
use crate::color::mix;
use crate::colour_picker::{ColourPicker, OnPick};
use crate::dropdown::Align;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::selectable;
use crate::look::{Radius, Shaped as _, Surface};
use crate::popover::Popover;
use crate::theme::palette;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// One colour to choose: its key (the id's end), its name and its colour.
pub struct Swatch {
    key: SharedString,
    title: SharedString,
    colour: Hsla,
}

impl Swatch {
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>, colour: Hsla) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            colour,
        }
    }
}

#[derive(IntoElement)]
pub struct Swatches {
    id: ElementId,
    label: SharedString,
    swatches: Vec<Swatch>,
    chosen: usize,
    on_choose: Option<OnChoose>,
    custom: Option<(Option<Hsla>, OnPick)>,
}

impl Swatches {
    /// `label` says what is chosen (its accessible name; a form's [`Field`](crate::Field) draws
    /// it). Each swatch is `<id>-<key>`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            swatches: Vec::new(),
            chosen: 0,
            on_choose: None,
            custom: None,
        }
    }

    pub fn swatch(mut self, swatch: Swatch) -> Self {
        self.swatches.push(swatch);
        self
    }

    pub fn chosen(mut self, index: usize) -> Self {
        self.chosen = index;
        self
    }

    /// Called with the index of the swatch clicked, when it is not the chosen one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// A last swatch, `<id>-custom`, labelled "Custom colour", for any colour: `colour` is the
    /// one picked, `None` until there is one. It is the swatch at the index after the fixed
    /// ones: `.chosen(n)`, `n` the number of fixed swatches, makes it the chosen one. It keeps
    /// showing its colour while a fixed one is chosen, and a click on it chooses it again (through
    /// `on_choose`) as it opens its picker, `<id>-picker` in the popover `<id>-custom-pop`.
    /// `on_pick` is called with each colour picked there, and `on_choose` with its index too
    /// while it is not the chosen one.
    pub fn custom(
        mut self,
        colour: Option<Hsla>,
        on_pick: impl Fn(Hsla, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.custom = Some((colour, Rc::new(on_pick)));
        self
    }
}

impl RenderOnce for Swatches {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id.clone();
        let swatches = self.swatches.iter().enumerate().map(|(index, swatch)| {
            let chosen = index == self.chosen;
            let colour = swatch.colour;
            let named = |part: &str| match &id {
                ElementId::Name(id) => ElementId::Name(format!("{id}-{}{part}", swatch.key).into()),
                other => ElementId::NamedChild(
                    Arc::new(other.clone()),
                    format!("{}{part}", swatch.key).into(),
                ),
            };
            let mut button = div()
                .id(named(""))
                .named(Role::RadioButton, swatch.title.clone())
                .aria_selected(chosen)
                .toggled(chosen)
                .flex_none()
                .size(px(28.))
                .p(px(4.));
            if !chosen && let Some(on_choose) = self.on_choose.clone() {
                button = button
                    .cursor_pointer()
                    .clicked(window, move |_, window, cx| on_choose(index, window, cx));
            } else {
                button = button.idle(false);
            }
            let button = selectable(button, chosen, move |button, hover, chosen| {
                // The ring is the ink's, half way under the pointer, whole once chosen.
                let ring = mix(Hsla::transparent_black(), p.text, chosen.max(hover * 0.5));
                button
                    .surface(Surface::full().line(ring))
                    .child(div().size_full().corners(Radius::Full).bg(colour))
            });
            tipped_swatch(named("-tip"), button, swatch.title.clone(), window, cx)
                .into_any_element()
        });
        let mut swatches = swatches.collect::<Vec<_>>();
        if let Some((colour, on_pick)) = self.custom {
            let index = self.swatches.len();
            let now = Now {
                colour,
                on_pick,
                chosen: self.chosen == index && colour.is_some(),
                index,
                on_choose: self.on_choose.clone(),
            };
            swatches.push(custom(&self.id, now, window, cx));
        }
        div()
            .id(self.id)
            .named(Role::RadioGroup, self.label)
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(swatches)
            .test_support()
    }
}

/// What the custom swatch's popover draws on each frame: the owner's of the last render.
#[derive(Clone)]
struct Now {
    colour: Option<Hsla>,
    on_pick: OnPick,
    /// Whether it is the chosen swatch, and its index, to choose it.
    chosen: bool,
    index: usize,
    on_choose: Option<OnChoose>,
}

impl Now {
    /// Chooses the custom swatch, unless it is the chosen one already.
    fn choose(&self) -> Option<impl Fn(&mut Window, &mut App) + 'static> {
        let on_choose = self.on_choose.clone().filter(|_| !self.chosen)?;
        let index = self.index;
        Some(move |window: &mut Window, cx: &mut App| on_choose(index, window, cx))
    }
}

/// The custom swatch's popover, and what its trigger and content read.
struct Custom {
    popover: Entity<Popover>,
    now: Rc<RefCell<Now>>,
}

fn custom(id: &ElementId, first: Now, window: &mut Window, cx: &mut App) -> AnyElement {
    let swatch_id = part(id, "custom");
    let picker_id = part(id, "picker");
    let pop_id = part(id, "custom-pop");
    let start = first.clone();
    let kept = window.use_keyed_state(part(id, "custom-state"), cx, move |_, cx| {
        let now = Rc::new(RefCell::new(start));
        // The square takes the focus as the picker opens, for the arrows to move it at once.
        let square: FocusHandle = cx.focus_handle();
        let (trigger_now, content_now) = (now.clone(), now.clone());
        let opened = square.clone();
        let popover = cx.new(|cx| {
            Popover::new(
                pop_id,
                move |open, toggle, window, cx| {
                    let (colour, chosen, choose) = {
                        let now = trigger_now.borrow();
                        (
                            now.colour,
                            now.chosen,
                            now.choose().filter(|_| now.colour.is_some()),
                        )
                    };
                    let opened = opened.clone();
                    let button = div()
                        .id(swatch_id.clone())
                        .named(Role::RadioButton, "Custom colour")
                        .aria_selected(chosen)
                        .toggled(chosen)
                        .aria_expanded(open)
                        .flex_none()
                        .size(px(28.))
                        .p(px(4.))
                        .cursor_pointer()
                        .track_focus(toggle.focus())
                        .clicked(window, move |_, window, cx| {
                            toggle.call(window, cx);
                            if !open {
                                window.focus(&opened, cx);
                                // A colour it holds is chosen again as it opens.
                                if let Some(choose) = &choose {
                                    choose(window, cx);
                                }
                            }
                        });
                    let p = palette(cx);
                    let fill_id = part(&swatch_id, "fill");
                    let button = selectable(button, chosen, move |button, hover, chosen| {
                        let ring = mix(Hsla::transparent_black(), p.text, chosen.max(hover * 0.5));
                        let inner = match colour {
                            Some(colour) => {
                                crate::seen::note_colour(&fill_id, colour);
                                div().size_full().corners(Radius::Full).bg(colour)
                            }
                            // No colour yet: a dashed ring and a "+".
                            None => div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .surface(Surface::full().line(p.line).dashed())
                                .child(icon(Icon::Plus).size(px(10.)).text_color(p.mute)),
                        };
                        button.surface(Surface::full().line(ring)).child(inner)
                    });
                    tipped_swatch(
                        part(&swatch_id, "tip"),
                        button,
                        "Custom colour".into(),
                        window,
                        cx,
                    )
                    .into_any_element()
                },
                move |_, cx| {
                    let (colour, on_pick, choose) = {
                        let now = content_now.borrow();
                        (now.colour, now.on_pick.clone(), now.choose())
                    };
                    // A colour picked makes the custom swatch the chosen one.
                    let on_pick: OnPick = match choose {
                        Some(choose) => Rc::new(move |colour, window, cx| {
                            on_pick(colour, window, cx);
                            choose(window, cx);
                        }),
                        None => on_pick,
                    };
                    // Nothing picked yet: the picker starts on the accent.
                    let start = colour.unwrap_or_else(|| palette(cx).acc);
                    div()
                        .p(px(12.))
                        .child(
                            ColourPicker::new(picker_id.clone(), start)
                                .on_pick_rc(on_pick)
                                .square_focus(square.clone()),
                        )
                        .into_any_element()
                },
                cx,
            )
            .align(Align::Start)
            .label("Custom colour")
        });
        Custom { popover, now }
    });
    let kept = kept.read(cx);
    *kept.now.borrow_mut() = first;
    kept.popover.clone().into_any_element()
}

/// A swatch with its name as a tooltip: `selectable` returns a component, which the tooltip
/// wraps in an element of the same size.
fn tipped_swatch(
    id: ElementId,
    button: impl IntoElement,
    title: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    tipped(
        div().id(id).flex_none().child(button),
        title,
        28.,
        window,
        cx,
    )
}
