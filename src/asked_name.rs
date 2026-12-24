//! A name asked in the place of the button that needs it ([`AskedName`]): a press on the button
//! opens a field over the room it is in, with the button that does it at its end. Nothing pops up
//! and nothing around moves: what was there stays where it is, unseen, and takes no click. Enter
//! does it, Escape and the cross give up, and so does leaving the field when nothing was typed in
//! it; a name that was typed stays until one of them. What the application cannot do is said under
//! the field, which stays. The field rises and fades in over [`PANEL`] while what it covers fades
//! out, and back.
//!
//! [`Rename`](crate::Rename) changes a name that is there; this one asks for one that is not.
//!
//! Put it around the whole place the field may take (a bar, a row, without its padding), the
//! button among what it holds. Whether the name is asked is the application's: its button sets it,
//! and `on_done` takes it back. While the field has the focus it holds the keys
//! ([`keys_held`](crate::keys_held)), and Escape and Enter give the focus back to what had it.
//! Under 220 px there is no cross, the field needing its room.
//!
//! ```ignore
//! AskedName::new("keep-view", self.asking, on_done, says, on_name)
//!     .proposed("Morning")
//!     .child(row_with_its_keep_button)
//! ```
//!
//! Its parts, for a test: the field `<id>-field`, its button `<id>-do`, the cross `<id>-cancel`,
//! the refusal `<id>-refused`, and how far the field is in, `<id>-shown` in
//! [`seen`](crate::seen).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, RenderOnce, SharedString,
    Styled, Subscription, TestSupportExt, Window, canvas, div, px,
};

use crate::a11y::text_input;
use crate::button::Button;
use crate::color::mix;
use crate::icons::Icon;
use crate::ids::part;
use crate::in_place;
use crate::interact::{fade, open_holding_overlay};
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{HOVER, PANEL, RISE};
use crate::reveal::changing;
use crate::theme::{palette, radius};
use crate::typography::{FontRole, Type as _};

/// Narrower than this, the field has no cross: Escape and leaving it empty still give up.
const NARROW: Pixels = px(220.);
/// The least a field is, to be typed in.
const FIELD: Pixels = px(80.);

type OnDone = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type Says = Rc<dyn Fn(&str, &App) -> (SharedString, Option<SharedString>) + 'static>;
type OnName = Rc<dyn Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static>;

#[derive(Clone)]
struct Asked {
    proposed: SharedString,
    on_done: OnDone,
    says: Says,
    on_name: OnName,
}

/// A place whose button needs a name: what it holds, and the field over it while the name is
/// asked. Build it on every frame.
#[derive(IntoElement)]
pub struct AskedName {
    id: ElementId,
    asking: bool,
    asked: Asked,
    children: Vec<AnyElement>,
}

impl AskedName {
    /// `asking` says whether the name is asked now, and `on_done` is told once the field is done
    /// with, the name given or not. `says` is told what is typed, trimmed, and answers what the
    /// button says for it (`Keep`, `Replace`) and why it cannot be done, if it cannot; with
    /// nothing typed the button does nothing and no reason is said. `on_name` does it: `Err` is a
    /// sentence saying why it could not, and the field stays.
    pub fn new(
        id: impl Into<ElementId>,
        asking: bool,
        on_done: impl Fn(&mut Window, &mut App) + 'static,
        says: impl Fn(&str, &App) -> (SharedString, Option<SharedString>) + 'static,
        on_name: impl Fn(SharedString, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            asking,
            asked: Asked {
                proposed: SharedString::default(),
                on_done: Rc::new(on_done),
                says: Rc::new(says),
                on_name: Rc::new(on_name),
            },
            children: Vec::new(),
        }
    }

    /// The name the field opens with, all selected.
    pub fn proposed(mut self, name: impl Into<SharedString>) -> Self {
        self.asked.proposed = name.into();
        self
    }
}

impl ParentElement for AskedName {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// The field, from its opening until it has faded out.
struct Field {
    input: Entity<InputState>,
    /// What had the focus when it opened.
    had: Option<FocusHandle>,
    /// Why `on_name` could not do it.
    refused: Option<SharedString>,
    _events: Subscription,
}

struct State {
    asked: Asked,
    /// `asking` of the last frame: a field opens when the question is asked, not while it is.
    asking: bool,
    /// Whether the field is neither done with nor taken back.
    open: bool,
    field: Option<Field>,
    /// The width of the place, as last drawn.
    width: Rc<Cell<Pixels>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Leave {
    /// Enter, or the button.
    Do,
    Blur,
    /// Escape, or the cross.
    GiveUp,
}

/// Gives the focus back to what had it, if the field still has it.
fn give_back(
    input: &Entity<InputState>,
    had: Option<FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) {
    if !input.focus_handle(cx).is_focused(window) {
        return;
    }
    match had {
        Some(had) => window.focus(&had, cx),
        None => window.blur(cx),
    }
}

fn leave(state: &Entity<State>, how: Leave, window: &mut Window, cx: &mut App) {
    let s = state.read(cx);
    let Some(field) = s.field.as_ref().filter(|_| s.open) else {
        return;
    };
    let (input, had, asked) = (field.input.clone(), field.had.clone(), s.asked.clone());
    let typed: SharedString = input.read(cx).value().trim().to_owned().into();
    match how {
        // A window that is left takes the focus too: the field was not.
        Leave::Blur if !window.is_window_active() => return,
        // What was typed is not lost in silence: it stays.
        Leave::Blur if !typed.is_empty() && typed != asked.proposed.trim() => return,
        Leave::Do => {
            if typed.is_empty() || (asked.says)(&typed, cx).1.is_some() {
                return;
            }
            if let Err(why) = (asked.on_name)(typed, window, cx) {
                state.update(cx, |s, cx| {
                    if let Some(field) = &mut s.field {
                        field.refused = Some(why);
                        cx.notify();
                    }
                });
                return;
            }
        }
        _ => {}
    }
    state.update(cx, |s, cx| {
        s.open = false;
        cx.notify();
    });
    // A focus that left went where it was wanted.
    if how != Leave::Blur {
        give_back(&input, had, window, cx);
    }
    (asked.on_done)(window, cx);
}

fn start(proposed: &SharedString, window: &mut Window, cx: &mut Context<State>) -> Field {
    let input = in_place::input(proposed, 0..proposed.len(), window, cx);
    input.update(cx, |input, cx| input.set_placeholder("Name", window, cx));
    let events = cx.subscribe_in(
        &input,
        window,
        |state, _, event: &InputEvent, window, cx| {
            let how = match event {
                InputEvent::PressEnter { .. } => Leave::Do,
                InputEvent::Blur => Leave::Blur,
                // Another text: what the button says follows, the last failure goes.
                InputEvent::Change => {
                    if let Some(field) = &mut state.field {
                        field.refused = None;
                    }
                    cx.notify();
                    return;
                }
                _ => return,
            };
            let state = cx.entity();
            window.defer(cx, move |window, cx| leave(&state, how, window, cx));
        },
    );
    let had = in_place::take_focus(&input, window, cx);
    Field {
        input,
        had,
        refused: None,
        _events: events,
    }
}

impl RenderOnce for AskedName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id;
        let (asking, asked) = (self.asking, self.asked);
        let state = window.use_keyed_state(part(&id, "state"), cx, |_, _| State {
            asked: asked.clone(),
            asking: false,
            open: false,
            field: None,
            width: Rc::default(),
        });
        let (open, width) = state.update(cx, |s, cx| {
            s.asked = asked.clone();
            if asking && !s.asking {
                s.field = Some(start(&asked.proposed, window, cx));
                s.open = true;
            } else if !asking && s.open {
                s.open = false;
                if let Some(field) = &s.field {
                    let (input, had) = (field.input.clone(), field.had.clone());
                    window.defer(cx, move |window, cx| give_back(&input, had, window, cx));
                }
            }
            s.asking = asking;
            (s.open, s.width.clone())
        });
        let shown = fade(part(&id, "swap"), open, PANEL, window, cx);
        crate::seen::note(&part(&id, "shown"), shown);
        let field = state.update(cx, |s, _| {
            if !s.open && shown == 0.0 {
                s.field = None;
            }
            let field = s.field.as_ref();
            field.map(|field| (field.input.clone(), field.refused.clone()))
        });
        let measured = width.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, _, _| measured.set(bounds.size.width),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        // What it holds keeps its room and its place, unseen under the field.
        let held = div()
            .flex()
            .flex_col()
            .when(shown > 0.0, |d| d.opacity(1.0 - shown))
            .children(self.children);
        let place = div().relative().w_full().child(measure).child(held);
        let Some((input, failed)) = field else {
            return place;
        };

        let typed = input.read(cx).value().trim().to_owned();
        let (label, why) = (asked.says)(&typed, cx);
        let why = why.filter(|_| !typed.is_empty()).or(failed);
        let cannot = typed.is_empty() || (asked.says)(&typed, cx).1.is_some();
        if open && input.focus_handle(cx).is_focused(window) {
            let dismissed = state.clone();
            let dismiss = move |window: &mut Window, cx: &mut App| {
                leave(&dismissed, Leave::GiveUp, window, cx)
            };
            open_holding_overlay(id.clone(), dismiss, cx);
        }
        let red = fade(part(&id, "failed"), why.is_some(), HOVER, window, cx);
        let said = fade(part(&id, "said"), why.is_some(), HOVER, window, cx);
        let why = why.map(|why| in_place::said_under(part(&id, "refused"), why, px(0.), said, cx));
        let name = text_input(
            div()
                .id(part(&id, "field"))
                .relative()
                .flex_1()
                .min_w(FIELD)
                .h(look().sizes.button)
                .px(px(9.))
                .flex()
                .items_center()
                .surface(Surface::new(radius::BUTTON).fill(p.field).line(mix(
                    p.focus_line,
                    p.fail,
                    red,
                )))
                .ui_text()
                .text_in(FontRole::Ui, 13.),
            &input,
            "Name",
            window,
            cx,
        );
        let escaped = state.clone();
        let name = in_place::own_keys(name, move |window, cx| {
            leave(&escaped, Leave::GiveUp, window, cx)
        })
        .child(div().w_full().child(Input::new(&input)))
        .children(why)
        .test_support();

        let done = state.clone();
        let button = changing(part(&id, "says"), label, {
            let id = part(&id, "do");
            move |label| {
                Button::primary(id, label)
                    .disabled(cannot || !open)
                    .on_click(move |_, window, cx| leave(&done, Leave::Do, window, cx))
                    .into_any_element()
            }
        });
        let cross = (width.get() >= NARROW).then(|| {
            let crossed = state.clone();
            let button = Button::icon(part(&id, "cancel"), Icon::Close, "Cancel")
                .disabled(!open)
                .on_click(move |_, window, cx| leave(&crossed, Leave::GiveUp, window, cx));
            div().flex_none().ml(px(-2.)).child(button)
        });
        let rise = px(RISE * (1.0 - shown));
        let over = div()
            .absolute()
            .left_0()
            .right_0()
            .top(rise)
            .bottom(-rise)
            .flex()
            .items_center()
            .gap(px(6.))
            .opacity(shown)
            // While it goes, what it covered takes clicks again.
            .when(open, |d| {
                d.occlude()
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        // A press beside the field leaves the focus in it.
                        window.prevent_default();
                        cx.stop_propagation();
                    })
            })
            .child(name)
            .child(div().flex_none().child(button))
            .children(cross);
        place.child(over)
    }
}
