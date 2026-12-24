//! What the pictures of the CI (`tools/gallery-pictures.sh`) ask of an example, by variables, so
//! that what only shows itself after a gesture is drawn open without a pointer:
//!
//! - `KIT_STILL`: reduced motion, so that a picture is of what is at rest;
//! - `KIT_GESTURES`: `click:<id>` and `hover:<id>`, separated by spaces, made in turn on the
//!   elements of those ids once the window is drawn.
//!
//! The line `shot: ready` is written once the last gesture is made.

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{App, SharedString, Window};

/// Call it before the window's view is built.
pub fn prepare(window: &mut Window, cx: &mut App) {
    if std::env::var_os("KIT_STILL").is_some() {
        cx.set_reduce_motion(true);
    }
    let gestures = std::env::var("KIT_GESTURES").unwrap_or_default();
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let pause = Duration::from_millis(500);
        for gesture in gestures.split_whitespace() {
            cx.background_executor().timer(pause).await;
            let (what, id) = gesture.split_once(':').expect("<gesture>:<id>");
            let id = SharedString::from(id.to_owned());
            handle
                .update(cx, |_, window, cx| {
                    match what {
                        "click" => window.click(id, cx),
                        "hover" => window.hover(id, cx),
                        other => panic!("unknown gesture {other}"),
                    }
                    // What the gesture drew is not on the screen until a frame is asked for.
                    window.refresh();
                })
                .expect("the window is open");
        }
        cx.background_executor().timer(pause).await;
        eprintln!("shot: ready");
    })
    .detach();
}
