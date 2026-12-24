//! What a button held down remembers ([`Button::on_hold`](crate::Button::on_hold)): who holds
//! it, so that each start is ended once, whatever ends it.

use std::rc::Rc;

use gpui_kit::{App, Context, ElementId, Entity, FocusHandle, Subscription, Window};

use crate::ids::part;
use crate::interact::{Feel, press};

pub(crate) type OnHold = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(Clone, PartialEq)]
pub(crate) enum By {
    Pointer,
    /// The key that went down: only its own release lets go.
    Key(String),
    /// An accessibility client, which can only click.
    Client,
}

pub(crate) struct Hold {
    by: Option<By>,
    /// Whether the button had the focus during this hold, which losing it then ends.
    focused: bool,
    feel: Entity<Feel>,
    tell: OnHold,
    _activation: Subscription,
}

/// The state of the button `id`, and whether it is held in this frame. A button now disabled, or
/// one that lost the focus it holds with, lets go here.
pub(crate) fn hold(
    id: &ElementId,
    feel: &Entity<Feel>,
    tell: OnHold,
    disabled: bool,
    focus: Option<&FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<Hold>, bool) {
    let state = window.use_keyed_state(part(id, "hold"), cx, |window, cx: &mut Context<Hold>| {
        // The state goes with the button: one no longer drawn lets go.
        cx.on_release_in(window, |hold, window, cx| {
            if hold.by.take().is_some() {
                (hold.tell)(&false, window, cx);
            }
        })
        .detach();
        let activation = cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                let this = cx.entity();
                window.defer(cx, move |window, cx| let_go(&this, None, window, cx));
            }
        });
        Hold {
            by: None,
            focused: false,
            feel: feel.clone(),
            tell: tell.clone(),
            _activation: activation,
        }
    });
    let focused = focus.is_some_and(|focus| focus.is_focused(window));
    let (held, lost) = state.update(cx, |hold, _| {
        hold.tell = tell;
        hold.focused |= hold.by.is_some() && focused;
        let lost = match &hold.by {
            None => false,
            Some(_) if disabled => true,
            Some(By::Key(_)) => !focused,
            Some(By::Pointer) => hold.focused && !focused,
            Some(By::Client) => false,
        };
        if lost {
            hold.by = None;
        }
        (
            hold.by.is_some(),
            lost.then(|| (hold.feel.clone(), hold.tell.clone())),
        )
    });
    if let Some((feel, tell)) = lost {
        // The application is not called while the button is being drawn.
        window.defer(cx, move |window, cx| {
            press(&feel, false, cx);
            tell(&false, window, cx);
        });
    }
    (state, held)
}

/// Starts the hold, once: a button already held takes no second start.
pub(crate) fn take_hold(state: &Entity<Hold>, by: By, window: &mut Window, cx: &mut App) {
    if state.read(cx).by.is_some() {
        return;
    }
    let (feel, tell) = state.update(cx, |hold, cx| {
        hold.by = Some(by);
        hold.focused = false;
        cx.notify();
        (hold.feel.clone(), hold.tell.clone())
    });
    press(&feel, true, cx);
    tell(&true, window, cx);
}

/// Ends the hold `by` started, or whoever's with `None`.
pub(crate) fn let_go(state: &Entity<Hold>, by: Option<&By>, window: &mut Window, cx: &mut App) {
    let held = &state.read(cx).by;
    if held.is_none() || by.is_some_and(|by| held.as_ref() != Some(by)) {
        return;
    }
    let (feel, tell) = state.update(cx, |hold, cx| {
        hold.by = None;
        cx.notify();
        (hold.feel.clone(), hold.tell.clone())
    });
    press(&feel, false, cx);
    tell(&false, window, cx);
}

/// A client's click: it holds, and the next one lets go.
pub(crate) fn turn(state: &Entity<Hold>, window: &mut Window, cx: &mut App) {
    if state.read(cx).by.is_some() {
        let_go(state, None, window, cx);
    } else {
        take_hold(state, By::Client, window, cx);
    }
}
