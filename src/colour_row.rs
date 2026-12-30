//! `ColourRow`: a colour among the settings of a panel. Its line holds the name, a small swatch and
//! the value; a click on it unfolds a [`ColourPicker`] under it, in place and as wide as the panel
//! leaves (200 px is enough), and what is below slides. Another click, or Escape, folds it.
//!
//! It is controlled, as [`Unfolding`](crate::Unfolding) is: the screen says whether it is `open`
//! and is told when it is to change (`on_toggle`). The colour is the application's, told of each
//! [`ColourChange`] by [`on_change`](ColourRow::on_change): a gesture is one `Done`, and Escape
//! during a drag gives back the colour of its start and leaves the row unfolded.
//!
//! The line is one stop of the Tab key, which Space and Enter press. Unfolded, the focus goes to
//! the picker's square; folded, by whatever folds it, it comes back to the line if it was in the
//! picker.
//!
//! To say that a colour is set over another one and to give that one back, put the row in a
//! [`SetHere`](crate::SetHere).
//!
//! Its parts, for a test: the line `<id>` (it says its hover, 0 to 1), its swatch `<id>-swatch` (how
//! far it is one colour, 1 to 0), its value `<id>-value`, its chevron `<id>-chevron`, what unfolds
//! `<id>-body` and the picker `<id>-picker`.

use std::rc::Rc;

use gpui_kit::{
    App, Context, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    div, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::colour_picker::{ColourChange, ColourPicker, hex_of, well};
use crate::cut::tipped_when_cut;
use crate::ids::part;
use crate::interact::{fade, focus_ring, hoverable};
use crate::look::{Shaped as _, Surface};
use crate::motion::HOVER;
use crate::reveal::presence;
use crate::seen;
use crate::space;
use crate::theme::{palette, radius};
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _};
use crate::unfolding::chevron;

type OnToggle = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
type OnChange = Rc<dyn Fn(ColourChange, &mut Window, &mut App) + 'static>;

const SWATCH: f32 = 16.;

#[derive(IntoElement)]
pub struct ColourRow {
    id: ElementId,
    label: SharedString,
    colour: Hsla,
    open: bool,
    mixed: Option<SharedString>,
    on_toggle: Option<OnToggle>,
    on_change: Option<OnChange>,
}

impl ColourRow {
    /// The row `id` of the colour `label`, now `colour`, its picker unfolded (`open`) or not.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        colour: Hsla,
        open: bool,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            colour,
            open,
            mixed: None,
            on_toggle: None,
            on_change: None,
        }
    }

    /// Several things whose colours are not the same, said by `word` in place of the value: see
    /// [`ColourPicker::mixed`].
    pub fn mixed(mut self, word: impl Into<SharedString>) -> Self {
        self.mixed = Some(word.into());
        self
    }

    /// Called with the state a click on the line, or Escape, asks for.
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Told of each colour picked and of where it ends: see [`ColourChange`].
    pub fn on_change(mut self, f: impl Fn(ColourChange, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// Where the focus goes in a row.
#[derive(Clone)]
struct Stops {
    line: FocusHandle,
    square: FocusHandle,
    /// Holds the picker, to say whether the focus is in it.
    picker: FocusHandle,
}

impl RenderOnce for ColourRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let open = self.open;
        let stops = window
            .use_keyed_state(part(&id, "stops"), cx, |_, cx: &mut Context<Stops>| Stops {
                line: cx.focus_handle().tab_stop(true),
                square: cx.focus_handle(),
                picker: cx.focus_handle(),
            })
            .read(cx)
            .clone();
        // Whatever folded it, the focus does not go away with the picker.
        if !open && stops.picker.contains_focused(window, cx) {
            let line = stops.line.clone();
            window.defer(cx, move |window, cx| window.focus(&line, cx));
        }

        let one = 1. - fade(part(&id, "mixed"), self.mixed.is_some(), HOVER, window, cx);
        let said = self.mixed.clone().unwrap_or_else(|| hex_of(self.colour));
        let (ring, ring_ink) = focus_ring(&id, &stops.line, window, cx);
        let chevron = chevron(part(&id, "chevron"), open, window, cx);
        let name = tipped_when_cut(
            div()
                .id(part(&id, "name"))
                .says_again(self.label.clone())
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(self.label.clone()),
            self.label.clone(),
            window,
            cx,
        );
        let swatch = well(
            part(&id, "swatch"),
            px(SWATCH),
            Round::Small.or(px(4.)),
            self.colour,
            one,
            &p,
        )
        .test_support();
        let value = div()
            .id(part(&id, "value"))
            .says(said.clone())
            .flex_none()
            .whitespace_nowrap()
            .mono(11.5)
            .text_color(mix(p.mute, p.text, one))
            .child(said.clone())
            .test_support();
        let ring_line = (ring > 0.).then(|| {
            div().absolute().inset_0().surface(
                Surface::new(Round::Control.or(radius::LIST_ROW)).ring(ring_ink.opacity(ring)),
            )
        });

        let mut line = div()
            .id(id.clone())
            .named(Role::Button, self.label.clone())
            .aria_value(said)
            .aria_expanded(open)
            .relative()
            .w_full()
            .min_h(px(30.))
            .px(space::step(space::SM))
            .flex()
            .items_center()
            .gap(space::step(space::SM))
            .text_in(FontRole::Ui, 12.5)
            .children(crate::follow::stop(stops.line.is_focused(window)));
        if let Some(on_toggle) = self.on_toggle.clone() {
            let square = stops.square.clone();
            line = line
                .cursor_pointer()
                .unfolds(window, open, move |window, cx| {
                    on_toggle(!open, window, cx);
                    if !open {
                        window.focus(&square, cx);
                    }
                });
        }
        let line_id = id.clone();
        // The children go in after the surface, which the hover paints.
        let line = hoverable(line, move |d, hover| {
            seen::note(&line_id, hover);
            d.surface(
                Surface::new(Round::Control.or(radius::LIST_ROW)).fill(p.hover.opacity(hover)),
            )
            .child(div().flex_1().min_w_0().flex().child(name))
            .child(swatch)
            .child(value)
            .child(chevron.ink(mix(p.faint, p.text, hover)))
            .children(ring_line)
        })
        .track_focus(Some(stops.line));

        let mut picker = ColourPicker::new(part(&id, "picker"), self.colour)
            .full_width()
            .square_focus(stops.square);
        if let Some(word) = self.mixed {
            picker = picker.mixed(word);
        }
        if let Some(on_change) = self.on_change {
            picker = picker.on_change(move |change, window, cx| on_change(change, window, cx));
        }
        // The room around it holds the knobs at its edges, which the fold would cut.
        let body = div()
            .id(part(&id, "held"))
            .named(Role::Group, self.label)
            .p(space::step(space::SM))
            .track_focus(&stops.picker)
            .child(picker);

        let mut root = div().id(part(&id, "root")).w_full().flex().flex_col();
        if let Some(on_toggle) = self.on_toggle.filter(|_| open) {
            root = root.on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    on_toggle(false, window, cx);
                }
            });
        }
        root.child(line)
            .child(presence(part(&id, "body"), open, body))
    }
}
