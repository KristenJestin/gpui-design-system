//! `FilterChips`: one choice among a few chips that filter a list, each with its label and how
//! many items it would show ("All 35", "Allowed 1"). A click on the chosen chip goes back to the
//! first one, which is the unfiltered list. The chosen chip's fill and ink move over [`PANEL`]; a
//! chip fades its hover over [`HOVER`]. A chip whose count is 0 stays shown, dimmed: the filter
//! is still there to say there is nothing.
//!
//! `ToggleChips`: several words, each turned on or off alone (the days of a week). They look like the
//! chips of a filter, wrap onto as many lines as they need, and each is a stop of the Tab key.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::button::FOCUS_GAP;
use crate::color::mix;
use crate::interact::{fade, focus_ring, selectable};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::HOVER;
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// How much of its ink a chip with nothing to show keeps.
const EMPTY: f32 = 0.5;

/// One chip: its key (its element is `<id>-<key>`), its label and its count.
#[derive(Clone, Debug)]
pub struct FilterChip {
    key: SharedString,
    label: SharedString,
    count: usize,
}

impl FilterChip {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>, count: usize) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            count,
        }
    }
}

#[derive(IntoElement)]
pub struct FilterChips {
    id: ElementId,
    label: SharedString,
    chips: Vec<FilterChip>,
    chosen: usize,
    on_choose: Option<OnChoose>,
}

impl FilterChips {
    /// The row `id`, labelled `label` for assistive technology (nothing is drawn for it). Each
    /// chip is labelled "<label> <count>". `chosen` is an index of `chips`; the first one is the
    /// unfiltered list.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        chips: impl IntoIterator<Item = FilterChip>,
        chosen: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            chips: chips.into_iter().collect(),
            chosen,
            on_choose: None,
        }
    }

    /// Called with the index the filter becomes: the chip clicked, or 0 when the chosen one is
    /// clicked again. Not called when the first chip is clicked while it is chosen.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }
}

fn part(id: &ElementId, name: &str) -> ElementId {
    match id {
        ElementId::Name(text) => ElementId::Name(format!("{text}-{name}").into()),
        other => ElementId::NamedChild(Arc::new(other.clone()), name.to_owned().into()),
    }
}

impl RenderOnce for FilterChips {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let sizes = look().sizes;
        let chips = self
            .chips
            .iter()
            .enumerate()
            .map(|(index, chip)| {
                let id = part(&self.id, &chip.key);
                let is_chosen = index == self.chosen;
                let text = format!("{} {}", chip.label, chip.count);
                let on_choose = self.on_choose.clone();
                // A chip with nothing to show is dimmed over HOVER as its count reaches 0.
                let empty = fade(part(&id, "empty"), chip.count == 0, HOVER, window, cx);
                let chosen = self.chosen;
                let element = div()
                    .id(id.clone())
                    .named(Role::RadioButton, text.clone())
                    .aria_selected(is_chosen)
                    .toggled(is_chosen)
                    .flex_none()
                    .h(sizes.chip)
                    .px(sizes.chip_padding)
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .control_face()
                    .text_in(FontRole::Control, 11.5)
                    .cursor_pointer()
                    .clicked(window, move |_, window, cx| {
                        let to = if is_chosen { 0 } else { index };
                        if to != chosen
                            && let Some(on_choose) = &on_choose
                        {
                            on_choose(to, window, cx);
                        }
                    });
                // The words go in after the surface, which the hover and the choice paint.
                selectable(element, is_chosen, move |d, hover, on| {
                    crate::seen::note(&id, on);
                    let ink = mix(mix(p.mute, p.text, hover), p.on_acc, on);
                    d.surface(
                        Surface::full()
                            .fill(mix(p.hover.opacity(hover), p.acc, on))
                            .line(mix(p.line2, p.acc, on)),
                    )
                    .text_color(ink)
                    .opacity(1.0 - (1.0 - EMPTY) * empty)
                    .child(text)
                })
            })
            .collect::<Vec<_>>();
        div()
            .id(self.id)
            .named(Role::RadioGroup, self.label)
            .flex()
            .flex_wrap()
            .gap(px(5.))
            .children(chips)
            .test_support()
    }
}

type OnTurn = Rc<dyn Fn(usize, bool, &mut Window, &mut App) + 'static>;

/// One word of a [`ToggleChips`].
struct Word {
    key: SharedString,
    label: SharedString,
    on: bool,
}

/// Several words, each turned on or off alone: any number of them may be on, none too. A word fades
/// its hover over [`HOVER`], and its fill and ink move over [`PANEL`](crate::motion::PANEL) as it
/// is turned. A word is as wide as it needs, and one too long for the line wraps inside its chip.
///
/// Each is a stop of the Tab key, which Space and Enter turn; a press leaves the focus where it was.
#[derive(IntoElement)]
pub struct ToggleChips {
    id: ElementId,
    label: SharedString,
    words: Vec<Word>,
    on_turn: Option<OnTurn>,
}

impl ToggleChips {
    /// The words `id`, named `label` to a screen reader (nothing is drawn for it).
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            words: Vec::new(),
            on_turn: None,
        }
    }

    /// The word `<id>-<key>`, `on` or off.
    pub fn word(
        mut self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on: bool,
    ) -> Self {
        self.words.push(Word {
            key: key.into(),
            label: label.into(),
            on,
        });
        self
    }

    /// Called with the index of the word that is turned and what it becomes.
    pub fn on_turn(mut self, f: impl Fn(usize, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_turn = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ToggleChips {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let sizes = look().sizes;
        let words: Vec<_> = self
            .words
            .into_iter()
            .enumerate()
            .map(|(index, Word { key, label, on })| {
                let id = part(&self.id, &key);
                let focus = window
                    .use_keyed_state(part(&id, "focus"), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
                    .tab_stop(true);
                let (ring, ink) = focus_ring(&id, &focus, window, cx);
                let stop = crate::follow::stop(focus.is_focused(window));
                let on_turn = self.on_turn.clone();
                let chip = div()
                    .id(id.clone())
                    .named(Role::Button, label.clone())
                    .toggled(on)
                    .relative()
                    .max_w_full()
                    .min_h(sizes.chip)
                    .px(sizes.chip_padding)
                    .py(px(2.))
                    .flex()
                    .items_center()
                    .control_face()
                    .text_lines(FontRole::Control, 11.5, 16.)
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .clicked(window, move |_, window, cx| {
                        if let Some(on_turn) = &on_turn {
                            on_turn(index, !on, window, cx);
                        }
                    });
                selectable(chip, on, move |d, hover, t| {
                    crate::seen::note(&id, t);
                    d.surface(
                        Surface::full()
                            .fill(mix(p.hover.opacity(hover), p.sel, t))
                            .line(mix(p.line2, p.sel, t)),
                    )
                    .text_color(mix(mix(p.mute, p.text, hover), p.text, t))
                    .child(div().min_w_0().child(label))
                    .children((ring > 0.).then(|| {
                        div()
                            .absolute()
                            .inset(px(-FOCUS_GAP))
                            .surface(Surface::full().ring(ink.opacity(ring)))
                    }))
                    .children(stop)
                })
                .track_focus(Some(focus))
            })
            .collect();
        div()
            .id(self.id)
            .named(Role::Group, self.label)
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(words)
            .test_support()
    }
}
