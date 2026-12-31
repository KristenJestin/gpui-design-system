//! What a toast never covers: every text field of the kit, every list that is open, and what an
//! application says of its own ([`uncovered`]). Each says where it is as it is laid out; the toasts go under it.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gpui_kit::{
    App, Bounds, ElementId, Global, IntoElement, Pixels, RenderOnce, Styled, Window, WindowId,
    canvas, px,
};

/// The part of it that is seen; none while it is scrolled out of sight.
type Place = Cell<Option<Bounds<Pixels>>>;

/// Where each is. The global itself is written once: what is read of one written in every frame is
/// drawn again in every frame.
#[derive(Default)]
struct Places(RefCell<Vec<(WindowId, Weak<Place>)>>);

impl Global for Places {}

/// Put in an element (a child like another, which takes no room), says that no toast is ever over it:
/// the buttons that answer a question, a field that is not the kit's. `id` is its own in the view
/// that draws it.
pub fn uncovered(id: impl Into<ElementId>) -> Uncovered {
    Uncovered {
        id: id.into(),
        around: px(0.),
    }
}

/// See [`uncovered`].
#[derive(IntoElement)]
pub struct Uncovered {
    id: ElementId,
    around: Pixels,
}

impl Uncovered {
    /// With what is `around` the element.
    pub(crate) fn around(mut self, around: Pixels) -> Self {
        self.around = around;
        self
    }
}

impl RenderOnce for Uncovered {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let here = window.window_handle().window_id();
        // GPUI lets go of an element's state in the first frame that does not ask for it: what is
        // no longer drawn is no longer in the way.
        let place = window
            .use_keyed_state(self.id, cx, |_, cx| {
                let place = Rc::<Place>::default();
                if !cx.has_global::<Places>() {
                    cx.set_global(Places::default());
                }
                let mut places = cx.global::<Places>().0.borrow_mut();
                places.retain(|(_, place)| place.strong_count() > 0);
                places.push((here, Rc::downgrade(&place)));
                place
            })
            .read(cx)
            .clone();
        let around = self.around;
        canvas(
            move |bounds, window, cx| {
                let seen = window
                    .content_mask()
                    .bounds
                    .intersect(&bounds.dilate(around));
                let seen = (!seen.is_empty()).then_some(seen);
                if place.replace(seen) != seen {
                    crate::toast::look_again(cx);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

/// Where what is never covered is in `window`, as last laid out.
pub(crate) fn places(window: &Window, cx: &App) -> Vec<Bounds<Pixels>> {
    let here = window.window_handle().window_id();
    cx.try_global::<Places>()
        .map(|places| {
            let places = places.0.borrow();
            let of_here = places.iter().filter(|(window, _)| *window == here);
            of_here
                .filter_map(|(_, place)| place.upgrade()?.get())
                .collect()
        })
        .unwrap_or_default()
}
