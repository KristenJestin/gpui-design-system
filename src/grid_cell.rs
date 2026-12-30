//! `GridCell`: a cell of a grid that is in or not (the days of a month, the seats of a room), tied
//! to the next one when both are in: the gap between them fills, and they read as one run. Its fill
//! and its ink move over [`PANEL`] as it comes in or out, the tie with them, and its hover fades over
//! [`HOVER`](crate::motion::HOVER).
//!
//! The grid is the application's: it lays the cells out [`CELL_GAP`] apart and says which are tied,
//! the last of a line never being. Each cell is a stop of the Tab key; Enter and Space turn it.
//!
//! Its parts, for a test: the cell `<id>` and its tie `<id>-tie`, drawn only while it shows (how far
//! it is, 0 to 1, for [`seen`](crate::seen), as how far the cell is in under `<id>`).

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::ids::part;
use crate::interact::{fade, focus_ring, selectable};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::PANEL;
use crate::theme::palette;
use crate::tokens::{Round, rounded};
use crate::typography::{FontRole, Type as _};

type OnClick = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// The gap between two cells, which a tie fills.
pub const CELL_GAP: Pixels = px(4.);

const RADIUS: f32 = 7.;

#[derive(IntoElement)]
pub struct GridCell {
    id: ElementId,
    label: SharedString,
    says: Option<SharedString>,
    on: bool,
    tied: bool,
    width: Pixels,
    height: Pixels,
    on_click: Option<OnClick>,
}

impl GridCell {
    /// The cell `id` that shows `label`, in when `on`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            says: None,
            on,
            tied: false,
            width: px(36.),
            height: px(30.),
            on_click: None,
        }
    }

    /// Its name to a screen reader when the label says too little without the grid ("Monday 14").
    pub fn says(mut self, words: impl Into<SharedString>) -> Self {
        self.says = Some(words.into());
        self
    }

    /// The cell beside it, on its right, is in too: while this one is in, a tie fills the gap.
    pub fn tied(mut self, tied: bool) -> Self {
        self.tied = tied;
        self
    }

    /// Its width and its height: 36 by 30 unless told.
    pub fn size(mut self, width: Pixels, height: Pixels) -> Self {
        (self.width, self.height) = (width, height);
        self
    }

    /// Its click: the application puts it in or takes it out.
    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for GridCell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let tie_id = part(&self.id, "tie");
        let tied = fade(tie_id.clone(), self.on && self.tied, PANEL, window, cx);
        crate::seen::note(&tie_id, tied);
        let focus = window
            .use_keyed_state(part(&self.id, "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(self.on_click.is_some());
        let (ring, ink) = focus_ring(&self.id, &focus, window, cx);
        let stop = crate::follow::stop(focus.is_focused(window));
        let mut cell = div()
            .id(self.id.clone())
            .named(
                Role::CheckBox,
                self.says.unwrap_or_else(|| self.label.clone()),
            )
            .toggled(self.on)
            .relative()
            .flex_none()
            .w(self.width)
            .h(self.height)
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .control_text()
            .text_in(FontRole::Control, 12.)
            .medium();
        cell = match self.on_click {
            Some(on_click) => cell
                .cursor_pointer()
                .clicked(window, move |_, window, cx| on_click(window, cx)),
            None => cell.idle(false),
        };
        let hover_id = part(&self.id, "hover");
        let (id, label) = (self.id, self.label);
        selectable(cell, self.on, move |cell, hover, on| {
            crate::seen::note(&id, on);
            crate::seen::note(&hover_id, hover);
            let rest = mix(p.card2, p.hover, hover);
            let lit = mix(p.acc, p.on_acc, 0.08 * hover);
            // From under this one's corners to under the next one's, which is drawn over it.
            let tie = (tied > 0.0).then(|| {
                let corner = f32::from(rounded(Round::Small, px(RADIUS)));
                let past = (f32::from(CELL_GAP) + corner) * tied;
                // It is placed inside the border and as high as the cell with it.
                let border = look().border;
                div()
                    .id(tie_id)
                    .absolute()
                    .top(-border)
                    .bottom(-border)
                    .right(px(-past) - border)
                    .w(px(corner + past))
                    .bg(p.acc.opacity(tied))
                    .test_support()
            });
            let ring = (ring > 0.0).then(|| {
                div().absolute().inset(px(2.)).surface(
                    Surface::new(Round::Small.or(px(RADIUS)).grown(-2.))
                        .ring(mix(ink, p.on_acc, on).opacity(ring)),
                )
            });
            cell.surface(
                Surface::new(Round::Small.or(px(RADIUS)))
                    .fill(mix(rest, lit, on))
                    .line(mix(mix(p.line, p.focus_line, hover), p.acc, on)),
            )
            .text_color(mix(p.text, p.on_acc, on))
            .children(tie)
            .child(div().relative().child(label))
            .children(ring)
            .children(stop)
        })
        .track_focus(Some(focus))
    }
}
