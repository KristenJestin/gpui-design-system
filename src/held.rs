//! The keys while a dialog is open: they are the dialog's, as its scrim keeps the pointer from the
//! page. Tab and Shift+Tab go round its stops (gpui-base's focus trap, which gpui-kit's root
//! reads); the focus is in it from its first frame, and goes back where it was once it closes.
//!
//! The dialogs open are kept in the order they opened: the last one has the keys, and one that
//! closes gives the focus back to what is under it.

use std::rc::{Rc, Weak};

use gpui_kit::{App, FocusHandle, Global, Window, WindowId};

struct Held {
    window: WindowId,
    focus: FocusHandle,
    /// What had the focus when it opened.
    before: Option<FocusHandle>,
    /// Dropped with the dialog's own state: one that is no longer drawn holds nothing.
    drawn: Weak<()>,
}

#[derive(Default)]
struct Dialogs(Vec<Held>);

impl Global for Dialogs {}

/// The focus of the topmost dialog open in `window`.
fn top(window: &Window, cx: &App) -> Option<FocusHandle> {
    let here = window.window_handle().window_id();
    let mut dialogs = cx.try_global::<Dialogs>()?.0.iter().rev();
    dialogs
        .find(|held| held.window == here && held.drawn.strong_count() > 0)
        .map(|held| held.focus.clone())
}

/// The dialog `focus` is on opened, and was drawn. The focus comes in it unless its owner gave it
/// to something inside, or anyway when the dialog `takes` it. `before` is what had it before the
/// owner did.
pub(crate) fn opened(
    focus: &FocusHandle,
    before: Option<FocusHandle>,
    takes: bool,
    drawn: &Rc<()>,
    window: &mut Window,
    cx: &mut App,
) {
    let outside = !focus.contains_focused(window, cx);
    // A menu it was chosen in gives the focus back as it closes, later than `before` was read.
    let now = window.focused(cx).filter(|_| outside);
    let dialogs = &mut cx.default_global::<Dialogs>().0;
    dialogs.retain(|held| held.drawn.strong_count() > 0);
    dialogs.push(Held {
        window: window.window_handle().window_id(),
        focus: focus.clone(),
        before: now.or(before),
        drawn: Rc::downgrade(drawn),
    });
    if outside || takes {
        window.focus(focus, cx);
    }
}

/// The dialog `focus` is on closes, its closing frame being built: what had the focus has it back
/// once that frame is drawn, unless the owner gave it to something else.
pub(crate) fn closed(focus: &FocusHandle, window: &mut Window, cx: &mut App) {
    let known = |dialogs: &Dialogs| dialogs.0.iter().position(|held| held.focus == *focus);
    let Some(at) = cx.try_global::<Dialogs>().and_then(known) else {
        return;
    };
    let dialogs = &mut cx.global_mut::<Dialogs>().0;
    let held = dialogs.remove(at);
    // One opened from it is still there: that one gives the focus back.
    let mut above = dialogs[at..].iter_mut();
    if let Some(above) =
        above.find(|above| above.window == held.window && above.drawn.strong_count() > 0)
    {
        above.before = held.before;
        return;
    }
    let had = window.focused(cx);
    if had.is_some() && !focus.contains_focused(window, cx) {
        return;
    }
    window.defer(cx, move |window, cx| {
        if window.focused(cx) == had {
            match &held.before {
                Some(before) => window.focus(before, cx),
                None => window.blur(cx),
            }
        }
    });
}

/// A key pressed while the focus is behind the open dialog (its owner moved it, what had it is no
/// longer drawn): the focus comes in the dialog first, and Space or Enter presses nothing behind.
pub(crate) fn install(cx: &mut App) {
    cx.intercept_keystrokes(|event, window, cx| {
        let Some(top) = top(window, cx) else {
            return;
        };
        if top.contains_focused(window, cx) {
            return;
        }
        window.focus(&top, cx);
        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
            cx.stop_propagation();
        }
    })
    .detach();
}
