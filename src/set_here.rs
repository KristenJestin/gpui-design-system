//! `SetHere`: the mark of a value set at one level over the one it would inherit from another
//! (a language chosen for one screen over the one set for all): a dot and "set here" under the
//! control, and a way back to the inherited value. The mark unfolds and fades in when the value is
//! set and folds away and fades out when it is not. The words are the application's.
//!
//! With a [`Tag`] it is the line of a field's label line instead (see [`Field::trailing`]): the
//! tag, always there, and the way back beside it while the value is set.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, Styled, TestSupportExt, Window, canvas, div, px,
};

use crate::a11y::Says as _;
use crate::color::mix;
use crate::interact::hoverable;
use crate::look::{Radius, Shaped as _};
use crate::motion::Motion;
use crate::reveal::{Shown, drive, presence};
use crate::space;
use crate::tag::Tag;
use crate::theme::palette;
use crate::typography::{FontRole, Type as _};

type OnReset = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct SetHere {
    id: ElementId,
    control: AnyElement,
    set: bool,
    set_label: SharedString,
    reset_label: SharedString,
    on_reset: Option<OnReset>,
    tag: Option<Tag>,
}

impl SetHere {
    /// `control` (a field, a select, a model choice) with the mark under it. `set_label` is what
    /// the mark says (`set here`) and `reset_label` what the way back says (`Use the inherited
    /// value`). The mark is `<id>-set`, the way back `<id>-reset`.
    pub fn new(
        id: impl Into<ElementId>,
        control: impl IntoElement,
        set_label: impl Into<SharedString>,
        reset_label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            control: control.into_any_element(),
            set: false,
            set_label: set_label.into(),
            reset_label: reset_label.into(),
            on_reset: None,
            tag: None,
        }
    }

    /// Whether the value is set here: the mark is drawn while it is.
    pub fn set(mut self, set: bool) -> Self {
        self.set = set;
        self
    }

    /// Draws the mark as `tag` (a word such as `Shared`, which fades as its text changes) before
    /// the way back, on one line to put at the right end of a field's label line
    /// ([`Field::trailing`]): the tag is always there and the way back unfolds sideways beside it
    /// while the value is set, so the tag slides rather than jumps. The control, the dot and
    /// `set_label` are not drawn then: the screen draws its field itself, and the tag says what
    /// the mark would. The tag is its own element and the way back is `<id>-reset`.
    pub fn tag(mut self, tag: Tag) -> Self {
        self.tag = Some(tag);
        self
    }

    /// Called when the way back is clicked; the screen clears its value.
    pub fn on_reset(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reset = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SetHere {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id_text = match &self.id {
            ElementId::Name(name) => name.to_string(),
            other => format!("{other:?}"),
        };
        let part = |tail: &str| ElementId::Name(format!("{id_text}-{tail}").into());
        let back = div()
            .id(part("reset"))
            .named(Role::Button, self.reset_label.clone())
            .text_in(FontRole::Ui, 12.)
            .child(self.reset_label);
        let back = match self.on_reset {
            Some(on_reset) => back
                .cursor_pointer()
                .clicked(window, move |_, window, cx| on_reset(window, cx)),
            None => back.idle(false),
        };
        let back = hoverable(back, move |link, hover| {
            link.text_color(mix(p.faint, p.text, hover))
        });
        if let Some(tag) = self.tag {
            return on_the_label_line(self.id, tag, self.set, back, window, cx);
        }
        let line = div()
            .flex()
            .items_center()
            .gap(space::step(space::SM))
            .child(
                div()
                    .id(part("set"))
                    .says(self.set_label.clone())
                    .flex()
                    .items_center()
                    .gap(space::step(space::XS))
                    .text_in(FontRole::Ui, 12.)
                    .text_color(p.acc_ink())
                    .child(div().size(px(6.)).corners(Radius::Full).bg(p.acc))
                    .child(self.set_label)
                    .test_support(),
            )
            .child(back);
        div()
            .flex()
            .flex_col()
            .child(self.control)
            .child(presence(part("block"), self.set, line).space(space::step(space::SM)))
            .into_any_element()
    }
}

/// `tag` and, while `set`, `back` beside it on one line: the way back unfolds sideways to its
/// own measured width over [`PANEL`](crate::motion::PANEL) and fades in, with the room before it,
/// so the tag (at the right end of a line) slides instead of jumping.
fn on_the_label_line(
    id: ElementId,
    tag: Tag,
    set: bool,
    back: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let key = ElementId::NamedChild(Arc::new(id.clone()), "presence".into());
    let state = window.use_keyed_state(key, cx, move |_, _| {
        Shown::new(Motion::settled(if set { 1.0 } else { 0.0 }))
    });
    let at = drive(&state, set, window, cx);
    let line = div().flex().items_baseline().child(tag);
    if !set && !at.running {
        return line.into_any_element();
    }
    // The way back is measured whole, with the room before it: that is what it unfolds from.
    let measured = at.width.clone();
    let measure = canvas(
        move |bounds: Bounds<Pixels>, _, _| measured.set(bounds.size.width),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let whole = div()
        .relative()
        .flex_none()
        .whitespace_nowrap()
        .pl(space::step(space::SM))
        .child(back)
        .child(measure);
    // A flex box, so the way back keeps its own width inside the clamped one: a block would hand it
    // the clamped width, and it would measure (and unfold to) a few pixels.
    let outer = div().flex().flex_none();
    if set && !at.running {
        return line.child(outer.child(whole)).into_any_element();
    }
    line.child(
        outer
            .w(at.width.get() * at.t)
            .overflow_hidden()
            .opacity(at.t)
            .child(whole),
    )
    .into_any_element()
}
