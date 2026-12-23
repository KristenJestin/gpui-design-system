//! `KeyList`: a column of rows whose chosen one the keys move. The list is one stop of the Tab
//! key: the up and down arrows choose the row before or after, Page Up and Page Down the one a
//! view away, Home and End the first and the last. While the keyboard is on the list a ring says
//! where the keys go: around the chosen row, or around the list while none is chosen. A focus the
//! pointer gave shows none. The ring fades over [`HOVER`].
//!
//! The rows are the application's (a [`ListRow`](crate::ListRow), `.selected(..)` for the chosen
//! one), which keeps the choice: the list is told it and says the one asked for. Past its height
//! it scrolls as a [`ScrollArea`] does, and the chosen row is brought into sight over [`PANEL`]
//! when it changes; a scroll of the user's stops it.
//!
//! Its parts, for a test: the list `<id>`, its [`ScrollArea`] `<id>-area`, the ring around the chosen
//! row `<id>-ring-<n>` and around the list `<id>-ring`, each drawn only while it shows.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, Styled, TestSupportExt, Window, div,
    point, px,
};

use crate::a11y::Says as _;
use crate::ids::part;
use crate::interact::{fade, focus_ring};
use crate::listing::{Item, Placement};
use crate::look::{Shaped as _, Surface};
use crate::motion::{HOVER, Motion, PANEL};
use crate::scroll_area::ScrollArea;
use crate::seen;
use crate::theme::radius;

type OnChoose = Box<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// A list whose chosen row the keys move. Build it on every frame.
#[derive(IntoElement)]
pub struct KeyList {
    id: ElementId,
    label: SharedString,
    scroll: ScrollHandle,
    max_height: Pixels,
    chosen: Option<usize>,
    rows: Vec<(Option<(ElementId, Placement)>, AnyElement)>,
    on_choose: Option<OnChoose>,
}

impl KeyList {
    /// The list `id`, named `label` to a screen reader, at most `max_height` tall and scrolled by
    /// `scroll`, which the screen keeps.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        scroll: &ScrollHandle,
        max_height: Pixels,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scroll: scroll.clone(),
            max_height,
            chosen: None,
            rows: Vec::new(),
            on_choose: None,
        }
    }

    /// The chosen row, counted from 0 among those that are not leaving.
    pub fn chosen(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }

    /// Called with the row a key asks for, when it is not the chosen one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Box::new(f));
        self
    }

    /// A row of a [`Listing`](crate::Listing): it unfolds when it arrives, folds away when it
    /// leaves and slides when it moves. `id` is its [`Item`]'s. One that leaves is not counted.
    pub fn item(
        mut self,
        id: impl Into<ElementId>,
        placement: Placement,
        row: impl IntoElement,
    ) -> Self {
        self.rows
            .push((Some((id.into(), placement)), row.into_any_element()));
        self
    }
}

impl ParentElement for KeyList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows
            .extend(elements.into_iter().map(|row| (None, row)));
    }
}

/// What the list remembers between frames: where its chosen row is being brought into sight.
struct Kept {
    focus: FocusHandle,
    /// The chosen row last brought into sight, or on its way.
    chosen: Option<usize>,
    running: bool,
    motion: Motion,
    from: Pixels,
    /// Where it last put the column: anywhere else, the user scrolled.
    at: Pixels,
    to: Option<Pixels>,
    /// The frames drawn: the first ones follow a layout from before the row.
    frames: usize,
}

/// The offset that shows the child `slot`, the closest to the one now.
fn in_sight(scroll: &ScrollHandle, slot: usize) -> Option<Pixels> {
    let (row, view) = (scroll.bounds_for_item(slot)?, scroll.bounds());
    if view.size.height <= px(0.) {
        return None;
    }
    let first = view.top() - row.top();
    let last = view.bottom() - row.bottom();
    // One taller than the view shows its start.
    let to = scroll.offset().y.min(last).max(first);
    Some(to.clamp(-scroll.max_offset().y.max(px(0.)), px(0.)))
}

/// The row a page before (`back`) or after `from`: the farthest still within one view of it, and
/// one at least. `slots` are the children of the rows that stay.
fn page(scroll: &ScrollHandle, slots: &[usize], from: usize, back: bool) -> usize {
    let view = scroll.bounds().size.height;
    let at = |row: usize| scroll.bounds_for_item(slots[row]);
    let Some(here) = at(from) else {
        return from;
    };
    let mut to = from;
    loop {
        let next = match back {
            true if to > 0 => to - 1,
            false if to + 1 < slots.len() => to + 1,
            _ => return to,
        };
        let Some(there) = at(next) else {
            return to;
        };
        let far = match back {
            true => here.bottom() - there.top(),
            false => there.bottom() - here.top(),
        };
        if far > view && to != from {
            return to;
        }
        to = next;
    }
}

impl RenderOnce for KeyList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        // Which child of the column each row that stays is.
        let slots: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, (item, _))| item.as_ref().is_none_or(|(_, at)| !at.is_gone()))
            .map(|(slot, _)| slot)
            .collect();
        let count = slots.len();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        let kept = window.use_keyed_state(part(&self.id, "kept"), cx, |_, cx| Kept {
            focus: cx.focus_handle(),
            chosen: None,
            running: false,
            motion: Motion::settled(1.),
            from: px(0.),
            at: px(0.),
            to: None,
            frames: 0,
        });
        let scroll = self.scroll;
        let again = kept.update(cx, |kept, _| {
            let here = scroll.offset().y;
            if kept.chosen != chosen {
                kept.chosen = chosen;
                kept.motion = Motion::settled(0.);
                kept.motion.play(0., 1., Duration::ZERO, PANEL, now, reduce);
                (kept.running, kept.from, kept.at) = (chosen.is_some(), here, here);
                (kept.to, kept.frames) = (None, 0);
            } else if kept.running && (here - kept.at).abs() > px(1.) {
                kept.running = false;
            }
            let Some(chosen) = chosen.filter(|_| kept.running) else {
                return false;
            };
            kept.frames += 1;
            let to = in_sight(&scroll, slots[chosen]);
            if let Some(to) = to {
                kept.at = kept.from + (to - kept.from) * kept.motion.value(now);
                scroll.set_offset(point(scroll.offset().x, kept.at));
            }
            // It ends once a layout made since says the same place twice; a list given no room
            // is never laid out, and is not waited for long.
            kept.running = kept.motion.is_running(now)
                || kept.frames < 3
                || (kept.to != to || to.is_none()) && kept.frames < 30;
            kept.to = to;
            kept.running
        });
        if again {
            window.request_animation_frame();
        }
        let focus = kept.read(cx).focus.clone().tab_stop(count > 0);
        let (ring, ink) = focus_ring(&self.id, &focus, window, cx);
        let around = |id: ElementId, alpha: f32| {
            (alpha > 0.).then(|| {
                div()
                    .id(id)
                    .absolute()
                    .inset_0()
                    .surface(Surface::new(radius::LIST_ROW).line(ink.opacity(alpha)))
                    .test_support()
            })
        };
        let mut index = 0;
        let rows: Vec<AnyElement> = self
            .rows
            .into_iter()
            .map(|(item, row)| {
                let gone = item.as_ref().is_some_and(|(_, at)| at.is_gone());
                let mine = (!gone).then(|| {
                    index += 1;
                    index - 1
                });
                let mark = mine.and_then(|n| {
                    let id = part(&self.id, &format!("ring-{n}"));
                    let on = fade(id.clone(), chosen == Some(n), HOVER, window, cx);
                    seen::note(&id, ring * on);
                    around(id, ring * on)
                });
                let row = div()
                    .relative()
                    .flex_none()
                    .w_full()
                    .child(row)
                    .children(mark);
                match item {
                    Some((id, placement)) => Item::new(id, placement, row).into_any_element(),
                    None => row.into_any_element(),
                }
            })
            .collect();
        let none = fade(
            part(&self.id, "ring-none"),
            chosen.is_none(),
            HOVER,
            window,
            cx,
        );
        let around_list = around(part(&self.id, "ring"), ring * none);
        let keys = self.on_choose.map(Arc::new);
        let mut list = div()
            .id(self.id.clone())
            .named(Role::List, self.label)
            .relative()
            .w_full()
            .child(ScrollArea::new(part(&self.id, "area"), &scroll, self.max_height).children(rows))
            .children(around_list)
            .children(crate::follow::stop(focus.is_focused(window)));
        if let Some(on_choose) = keys.filter(|_| count > 0) {
            let scroll = scroll.clone();
            list = list.on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let last = count - 1;
                let to = match event.keystroke.key.as_str() {
                    "up" => chosen.map_or(last, |at| at.saturating_sub(1)),
                    "down" => chosen.map_or(0, |at| (at + 1).min(last)),
                    "pageup" => chosen.map_or(0, |at| page(&scroll, &slots, at, true)),
                    "pagedown" => chosen.map_or(0, |at| page(&scroll, &slots, at, false)),
                    "home" => 0,
                    "end" => last,
                    _ => return,
                };
                // The key is the list's, also at an end of it: the page behind stays put.
                cx.stop_propagation();
                if chosen != Some(to) {
                    on_choose(to, window, cx);
                }
            });
        }
        list.test_support()
            // After `test_support`, which tells a test only of a focus given from there on.
            .track_focus(&focus)
    }
}
