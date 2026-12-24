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
//! Given as children, every row is built on every frame, which suits some dozens of them. A long
//! list gives [`uniform_rows`](KeyList::uniform_rows) instead: rows of one height, of which only
//! those in sight, and a few around, are built.
//!
//! Its parts, for a test: the list `<id>`, its [`ScrollArea`] `<id>-area`, the ring around the chosen
//! row `<id>-ring-<n>` and around the list `<id>-ring`, each drawn only while it shows.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, Window, div, point, px,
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
type BuildRow = Box<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// How many rows out of sight are built on each side of a long list's view: the one a key moves to
/// is there already, and its ring fades in.
const AROUND: usize = 2;

/// A list whose chosen row the keys move. Build it on every frame.
#[derive(IntoElement)]
pub struct KeyList {
    id: ElementId,
    label: SharedString,
    scroll: ScrollHandle,
    max_height: Pixels,
    chosen: Option<usize>,
    rows: Vec<(Option<(ElementId, Placement)>, AnyElement)>,
    uniform: Option<Uniform>,
    on_choose: Option<OnChoose>,
}

/// The rows of a long list.
struct Uniform {
    count: usize,
    height: Pixels,
    key: Box<dyn Fn(usize) -> ElementId>,
    row: BuildRow,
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
            uniform: None,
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

    /// The rows of a long list, in place of children: `count` of them, each `height` tall, `row`
    /// building the one at an index. It is called for those in sight and a few around, never for
    /// the others.
    ///
    /// `key` says which row is at an index: the same key for the same row wherever it goes. By it
    /// the list keeps its place when rows come or go above: what is in sight stays where it is, the
    /// chosen row first, and a chosen row that only changed index is not brought into sight again.
    /// The application says the new index with [`chosen`](Self::chosen), nothing else. A list at
    /// its very top whose chosen row is not in sight stays at its top. When the rows changed, `key`
    /// may be called for all of them: it is a number or a shared text, not something computed.
    ///
    /// The rows that come and go are not animated one by one.
    pub fn uniform_rows<R: IntoElement>(
        mut self,
        count: usize,
        height: Pixels,
        key: impl Fn(usize) -> ElementId + 'static,
        row: impl Fn(usize, &mut Window, &mut App) -> R + 'static,
    ) -> Self {
        self.uniform = Some(Uniform {
            count,
            height,
            key: Box::new(key),
            row: Box::new(move |n, window, cx| row(n, window, cx).into_any_element()),
        });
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
    /// The key of the chosen row last brought into sight, or on its way.
    chosen: Option<ElementId>,
    /// The row of a long list that stays where it is when others come or go above it, and the index
    /// it had.
    anchor: Option<(ElementId, usize)>,
    running: bool,
    motion: Motion,
    from: Pixels,
    /// Where it last put the column: anywhere else, the user scrolled.
    at: Pixels,
    to: Option<Pixels>,
    /// The frames drawn: the first ones follow a layout from before the row.
    frames: usize,
}

/// Where the rows that stay are down the column.
enum Places {
    /// As the last layout measured them: the children of the column they are.
    Measured(Vec<usize>),
    /// One under the other, all as tall.
    Uniform { count: usize, height: Pixels },
}

impl Places {
    fn count(&self) -> usize {
        match self {
            Self::Measured(slots) => slots.len(),
            Self::Uniform { count, .. } => *count,
        }
    }

    /// The top and the bottom of `row`, from the top of the column.
    fn span(&self, scroll: &ScrollHandle, row: usize) -> Option<(Pixels, Pixels)> {
        match self {
            Self::Measured(slots) => {
                let row = scroll.bounds_for_item(slots[row])?;
                let top = scroll.bounds().top();
                Some((row.top() - top, row.bottom() - top))
            }
            Self::Uniform { height, .. } => {
                Some((*height * row as f32, *height * (row + 1) as f32))
            }
        }
    }

    /// How far the column scrolls.
    fn room(&self, scroll: &ScrollHandle) -> Pixels {
        let room = match self {
            Self::Measured(_) => scroll.max_offset().y,
            Self::Uniform { count, height } => {
                *height * *count as f32 - scroll.bounds().size.height
            }
        };
        room.max(px(0.))
    }
}

/// The offset that shows `row`, the closest to the one now.
fn in_sight(scroll: &ScrollHandle, places: &Places, row: usize) -> Option<Pixels> {
    let (top, bottom) = places.span(scroll, row)?;
    let view = scroll.bounds().size.height;
    if view <= px(0.) {
        return None;
    }
    // One taller than the view shows its start.
    let to = scroll.offset().y.min(view - bottom).max(-top);
    Some(to.clamp(-places.room(scroll), px(0.)))
}

/// The row a page before (`back`) or after `from`: the farthest still within one view of it, and
/// one at least.
fn page(scroll: &ScrollHandle, places: &Places, from: usize, back: bool) -> usize {
    let view = scroll.bounds().size.height;
    let Some(here) = places.span(scroll, from) else {
        return from;
    };
    let mut to = from;
    loop {
        let next = match back {
            true if to > 0 => to - 1,
            false if to + 1 < places.count() => to + 1,
            _ => return to,
        };
        let Some(there) = places.span(scroll, next) else {
            return to;
        };
        let far = match back {
            true => here.1 - there.0,
            false => there.1 - here.0,
        };
        if far > view && to != from {
            return to;
        }
        to = next;
    }
}

/// The rows of a long list to build at the offset `here`, in a view at most `tall`.
fn built(rows: &Uniform, here: Pixels, tall: Pixels) -> Range<usize> {
    // The layout brings back an offset past the end.
    let top = (-here)
        .min(rows.height * rows.count as f32 - tall)
        .max(px(0.));
    let first = (top / rows.height) as usize;
    let end = ((top + tall) / rows.height).ceil() as usize;
    first.saturating_sub(AROUND)..(end + AROUND).min(rows.count)
}

/// How far the row that holds the place of a long list went down since the last frame, `None` when
/// it is where it was or is gone.
fn moved(rows: &Uniform, anchor: &(ElementId, usize)) -> Option<Pixels> {
    let (key, was) = anchor;
    if *was < rows.count && (rows.key)(*was) == *key {
        return None;
    }
    let is = (0..rows.count).find(|n| (rows.key)(*n) == *key)?;
    Some(rows.height * (is as f32 - *was as f32))
}

impl RenderOnce for KeyList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let uniform = self.uniform;
        let places = match &uniform {
            Some(rows) => Places::Uniform {
                count: rows.count,
                height: rows.height,
            },
            None => Places::Measured(
                self.rows
                    .iter()
                    .enumerate()
                    .filter(|(_, (item, _))| item.as_ref().is_none_or(|(_, at)| !at.is_gone()))
                    .map(|(slot, _)| slot)
                    .collect(),
            ),
        };
        let key = |n: usize| match &uniform {
            Some(rows) => (rows.key)(n),
            None => n.into(),
        };
        let count = places.count();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        // The view is never taller, whatever the last layout made of it.
        let tall = self.max_height.min(window.viewport_size().height);
        let kept = window.use_keyed_state(part(&self.id, "kept"), cx, |_, cx| Kept {
            focus: cx.focus_handle(),
            chosen: None,
            anchor: None,
            running: false,
            motion: Motion::settled(1.),
            from: px(0.),
            at: px(0.),
            to: None,
            frames: 0,
        });
        let scroll = self.scroll;
        let again = kept.update(cx, |kept, _| {
            let by = uniform
                .as_ref()
                .zip(kept.anchor.as_ref())
                .and_then(|(rows, anchor)| moved(rows, anchor));
            if let Some(by) = by {
                let shifted = |offset: Pixels| (offset - by).min(px(0.));
                let offset = scroll.offset();
                scroll.set_offset(point(offset.x, shifted(offset.y)));
                (kept.from, kept.at) = (shifted(kept.from), shifted(kept.at));
            }
            let here = scroll.offset().y;
            let said = chosen.map(&key);
            if kept.chosen != said {
                kept.chosen = said;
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
            let to = in_sight(&scroll, &places, chosen);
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
        let here = scroll.offset().y;
        if let Some(rows) = &uniform {
            let seen = |row: &usize| {
                let top = rows.height * *row as f32 + here;
                top < tall && top + rows.height > px(0.)
            };
            let first = (here < px(-1.)).then(|| (-here / rows.height) as usize);
            let anchor = chosen.filter(seen).or(first).filter(|row| *row < count);
            kept.update(cx, |kept, _| {
                kept.anchor = anchor.map(|row| (key(row), row));
            });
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
        // A row that stays, with the ring when it is the chosen one.
        let framed = |n: Option<usize>, row: AnyElement, window: &mut Window, cx: &mut App| {
            let mark = n.and_then(|n| {
                let id = part(&self.id, &format!("ring-{n}"));
                // The ring goes with the row, whose index may change.
                let state = part(&self.id, &format!("chosen-{}", key(n)));
                let on = fade(state, chosen == Some(n), HOVER, window, cx);
                seen::note(&id, ring * on);
                around(id, ring * on)
            });
            div()
                .relative()
                .flex_none()
                .w_full()
                .child(row)
                .children(mark)
        };
        let rows: Vec<AnyElement> = match &uniform {
            Some(rows) => {
                let built = built(rows, here, tall);
                let top = rows.height * built.start as f32;
                let drawn: Vec<_> = built
                    .map(|n| {
                        let row = (rows.row)(n, window, cx);
                        framed(Some(n), row, window, cx).h(rows.height)
                    })
                    .collect();
                let column = div()
                    .relative()
                    .flex_none()
                    .w_full()
                    .h(rows.height * count as f32)
                    .child(div().absolute().top(top).left_0().right_0().children(drawn));
                vec![column.into_any_element()]
            }
            None => {
                let mut index = 0;
                self.rows
                    .into_iter()
                    .map(|(item, row)| {
                        let gone = item.as_ref().is_some_and(|(_, at)| at.is_gone());
                        let mine = (!gone).then(|| {
                            index += 1;
                            index - 1
                        });
                        let row = framed(mine, row, window, cx);
                        match item {
                            Some((id, placement)) => {
                                Item::new(id, placement, row).into_any_element()
                            }
                            None => row.into_any_element(),
                        }
                    })
                    .collect()
            }
        };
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
            // The rows out of sight are not told.
            .when(uniform.is_some(), |list| list.aria_size_of_set(count))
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
                    "pageup" => chosen.map_or(0, |at| page(&scroll, &places, at, true)),
                    "pagedown" => chosen.map_or(0, |at| page(&scroll, &places, at, false)),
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
