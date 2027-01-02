//! `Menu`: a "⋯" button and the small list of entries it opens, which fades in while rising and
//! fades out on closing. A row's menu ([`Menu::context`]) has no button: it opens at the pointer
//! on a right click, or below its row from the keyboard.
//!
//! The list is the dropdowns' (drawn after everything else, inside the window). Escape closes it,
//! so does a click anywhere outside it, and so does picking an entry, which runs after the menu
//! has started to close.
//!
//! It is as wide as its longest label: no entry wraps, and one too long for the window is cut.
//! Every entry has its own icon (a menu refuses two entries with the same one), the destructive
//! entry's is the bin, and an entry without one keeps the icon's room, so that the labels line up.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AccessibleAction, App, Context, ElementId, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, Keystroke, MouseButton, ParentElement, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::{Says as _, asked_where_placed};
use crate::button::Button;
use crate::dropdown::{
    Align, Handler, ListAnchor, MenuItem, Width, list_overlay, list_overlay_at, list_overlay_under,
    stacked,
};
use crate::icons::Icon;
use crate::interact::fade as fading;
use crate::look::look;
use crate::motion::{ENTER, HOVER, Motion};
use crate::picture::Picture;
use crate::popover::{Shape, Toggle};
use crate::split_button::SplitButton;
use crate::tokens::apart;

/// Draws the button a split menu's arrow is beside.
type First = Rc<dyn Fn(&mut Window, &mut App) -> Button>;

struct Entry {
    id: ElementId,
    label: SharedString,
    leading: Option<Icon>,
    picture: Option<Picture>,
    detail: Option<SharedString>,
    /// Why it cannot be picked now: set, it is inert and says so in its second line.
    disabled: Option<SharedString>,
    /// A switch's state: the entry ends with its track, and a click turns it.
    switch: Option<bool>,
    danger: bool,
    pick: Handler,
}

pub struct Menu {
    id: ElementId,
    tooltip: SharedString,
    glyph: Icon,
    align: Align,
    width: Pixels,
    entries: Vec<Entry>,
    open: bool,
    fade: Motion,
    focus: FocusHandle,
    /// A row's menu: no button of its own.
    context: bool,
    /// The button the arrow that opens it is beside, the arrow's focus and their shape.
    split: Option<First>,
    arrow: FocusHandle,
    shape: Shape,
    /// Where it was last opened: a point of the window, or below where it is placed.
    at: Option<Point<Pixels>>,
    /// A row's menu open: what held the focus before it took it (`None`: nothing did).
    held: Option<Option<FocusHandle>>,
    /// A row's menu closed: the focus to give back once it is drawn closed.
    give_back: Option<Option<FocusHandle>>,
    /// The element it opens under in place of its button.
    under: Option<ListAnchor>,
}

/// What a row with a menu says of it to a screen reader, since nothing on the row shows it.
pub const MENU_HINT: &str = "More actions: right click or Shift+F10";

/// Whether `keystroke` opens the menu of the focused row: the Menu key, or Shift+F10.
pub(crate) fn opens_menu(keystroke: &Keystroke) -> bool {
    let m = &keystroke.modifiers;
    match keystroke.key.as_str() {
        "menu" => !m.control && !m.alt && !m.platform,
        "f10" => m.shift && !m.control && !m.alt && !m.platform,
        _ => false,
    }
}

/// Gives `row` its menu, a [`Menu::context`]: a right click on the row opens it at the pointer,
/// the Menu key or Shift+F10 on the focused row opens it below the row. The row becomes a tab
/// stop and says it has a menu ([`MENU_HINT`]); nothing is drawn for the menu until it opens.
///
/// A row observed by the tests is given here once `.test_support()` is on it, so that a test
/// reads whether it holds the focus.
///
/// Also returns how far the row is lit for the focus (0 to 1, over [`HOVER`]), which it stays
/// while its menu is open: the row adds it to its hover fill.
pub fn with_menu<E>(row: E, menu: &Entity<Menu>, window: &mut Window, cx: &mut App) -> (E, f32)
where
    E: StatefulInteractiveElement + ParentElement + Styled,
{
    let lit = lit(menu, window, cx);
    (wire_menu(row, menu, window, cx), lit)
}

/// [`with_menu`] for a row that knows already how far it is lit.
pub(crate) fn wire_menu<E>(row: E, menu: &Entity<Menu>, window: &mut Window, cx: &mut App) -> E
where
    E: StatefulInteractiveElement + ParentElement + Styled,
{
    let focus = row_focus(menu, window, cx);
    let (pointer, key, client) = (menu.clone(), menu.clone(), menu.clone());
    let row = asked_where_placed(
        row,
        window,
        AccessibleAction::ShowContextMenu,
        move |_, window, cx| client.update(cx, |menu, cx| menu.open_at(None, window, cx)),
    );
    row.relative()
        .children(crate::follow::stop(focus.is_focused(window)))
        .track_focus(&focus)
        .aria_description(MENU_HINT)
        // A press does not take the focus: the Tab key does, and what the click opens may.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            pointer.update(cx, |menu, cx| {
                menu.open_at(Some(event.position), window, cx)
            });
        })
        .on_key_down(move |event, window, cx| {
            if opens_menu(&event.keystroke) {
                cx.stop_propagation();
                key.update(cx, |menu, cx| menu.open_at(None, window, cx));
            }
        })
        // At the row's bottom left: the list a key opens hangs from there.
        .child(div().absolute().left_0().bottom_0().child(menu.clone()))
}

/// The focus of the row that holds `menu`.
fn row_focus(menu: &Entity<Menu>, window: &mut Window, cx: &mut App) -> FocusHandle {
    let id = ElementId::NamedChild(Arc::new(menu.read(cx).id.clone()), "row-focus".into());
    window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone()
}

/// How far the row that holds `menu` is lit for the focus, its own or its open menu's.
pub(crate) fn lit(menu: &Entity<Menu>, window: &mut Window, cx: &mut App) -> f32 {
    let focused = row_focus(menu, window, cx).contains_focused(window, cx);
    let id = ElementId::NamedChild(Arc::new(menu.read(cx).id.clone()), "row-lit".into());
    fading(id, focused, HOVER, window, cx)
}

impl Menu {
    /// A closed menu: its button is `id` (`tooltip` says what it is), its list `<id>-menu`.
    pub fn new(
        id: impl Into<ElementId>,
        tooltip: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            tooltip: tooltip.into(),
            glyph: Icon::More,
            align: Align::End,
            width: px(180.),
            entries: Vec::new(),
            open: false,
            fade: Motion::settled(0.0),
            focus: cx.focus_handle(),
            context: false,
            split: None,
            arrow: cx.focus_handle(),
            shape: Shape::default(),
            at: None,
            held: None,
            give_back: None,
            under: None,
        }
    }

    /// A row's menu: it draws no button, and opens with [`open_at`](Self::open_at), which a
    /// [`TreeRow::menu`](crate::TreeRow::menu) or a
    /// [`ReorderGroup::menu`](crate::ReorderGroup::menu) calls on a right click or from the
    /// keyboard. The list starts at its left edge.
    pub fn context(mut self) -> Self {
        self.context = true;
        self.align = Align::Start;
        self
    }

    /// An entry `id`, picked by a click. Another entry of the menu with the same icon fails the
    /// debug builds and the tests, never the user's window:
    /// two actions that look alike are told apart by their icons, or not at all.
    pub fn entry(
        mut self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        leading: Option<Icon>,
        pick: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    ) -> Self {
        if let Some(glyph) = leading {
            debug_assert!(
                self.entries.iter().all(|e| e.leading != Some(glyph)),
                "two entries of the menu `{:?}` have the same icon ({glyph:?})",
                self.id
            );
        }
        self.entries.push(Entry {
            id: id.into(),
            label: label.into(),
            leading,
            picture: None,
            detail: None,
            disabled: None,
            switch: None,
            danger: false,
            pick: Rc::new(pick),
        });
        self
    }

    /// An entry that is a switch: its label, and at its end the track of a switch, which slides
    /// as `on` changes ([`set_switch`](Self::set_switch)) and fades like any switch. A click picks
    /// it and closes the menu, as for any entry; `pick` turns the thing it stands for.
    pub fn switch(
        mut self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        leading: Option<Icon>,
        on: bool,
        pick: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    ) -> Self {
        self = self.entry(id, label, leading, pick);
        if let Some(entry) = self.entries.last_mut() {
            entry.switch = Some(on);
        }
        self
    }

    /// The switch entry `id` is on or off now: its knob slides there.
    pub fn set_switch(&mut self, id: &ElementId, on: bool, cx: &mut Context<Self>) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| &entry.id == id && entry.switch.is_some())
            && entry.switch != Some(on)
        {
            entry.switch = Some(on);
            cx.notify();
        }
    }

    /// A picture of the application's before the last entry's label, in place of an icon. The labels
    /// of the others then start at the same place.
    pub fn picture(mut self, picture: Picture) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.picture = Some(picture);
        }
        self
    }

    /// A second, fainter line under the last entry's label, cut to one line.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.detail = Some(detail.into());
        }
        self
    }

    /// The last entry cannot be picked now: its ink fades to the faint one, it takes no hover and
    /// no click, and its second line says `reason` (it replaces a detail). Built on every frame,
    /// an entry that becomes enabled again fades back.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.disabled = Some(reason.into());
        }
        self
    }

    /// The entry `id` cannot be picked now (`Some(reason)`, as [`disabled`](Self::disabled)) or can
    /// again (`None`), changed from outside while the menu lives on.
    pub fn set_disabled(
        &mut self,
        id: &ElementId,
        reason: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| &entry.id == id)
            && entry.disabled != reason
        {
            entry.disabled = reason;
            cx.notify();
        }
    }

    /// A destructive entry, "Remove…": in the failure colour, after the others and a line,
    /// whatever the order it was given in. Its `pick` opens the [`Confirm`](crate::Confirm).
    pub fn danger(
        mut self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        pick: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    ) -> Self {
        self.entries.push(Entry {
            id: id.into(),
            label: label.into(),
            leading: Some(Icon::Trash),
            picture: None,
            detail: None,
            disabled: None,
            switch: None,
            danger: true,
            pick: Rc::new(pick),
        });
        self
    }

    /// Each entry's id, label and icon, in the order given: what a test reads of a menu.
    pub fn entries(&self) -> Vec<(ElementId, SharedString, Option<Icon>)> {
        self.entries
            .iter()
            .map(|e| (e.id.clone(), e.label.clone(), e.leading))
            .collect()
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// The button's glyph, "⋯" unless the menu is an action's (Run a task: a play).
    pub fn glyph(mut self, glyph: Icon) -> Self {
        self.glyph = glyph;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// Opens from the arrow of `first` instead of a button of its own: the two are one
    /// [`SplitButton`](crate::SplitButton), the arrow named as the menu is. `first` draws the
    /// button that does the usual thing, on every frame. The list hangs from the whole shape and
    /// is as wide as it at least; closed, the focus goes back to the arrow.
    pub fn split(mut self, first: impl Fn(&mut Window, &mut App) -> Button + 'static) -> Self {
        self.split = Some(Rc::new(first));
        self
    }

    /// The list opens under `anchor`'s element, and the menu draws no button of its own (see
    /// [`ListAnchor`]); `None` gives it its button back. Closed, the keyboard goes back where it
    /// was as the menu opened.
    pub fn under(&mut self, anchor: Option<&ListAnchor>, cx: &mut Context<Self>) {
        if self.under.as_ref() != anchor {
            self.under = anchor.cloned();
            cx.notify();
        }
    }

    /// Whether it draws a button of its own: a [`context`](Self::context) one does not.
    pub(crate) fn has_button(&self) -> bool {
        !self.context
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_from(None, window, cx);
    }

    fn open_from(
        &mut self,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open {
            return;
        }
        self.at = at;
        if self.context || self.under.is_some() {
            // Given back on closing: to the row opened from the keyboard, to what held it
            // (a field, nothing) when a right click opened it, or it opened under another element.
            self.held = Some(window.focused(cx));
            self.give_back = None;
        } else if self.split.is_some() {
            self.held = Some(Some(self.arrow.clone()));
            self.give_back = None;
        }
        self.open = true;
        let now = cx.background_executor().now();
        self.fade.animate(1.0, ENTER, now, cx.reduce_motion());
        // Escape goes to the focused element: the menu takes the focus while it is open.
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Opens the menu hanging from `at`, a point of the window (where a right click was), or,
    /// with `None`, from where the menu is placed (below a row, from the keyboard).
    pub fn open_at(
        &mut self,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_from(at, window, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.give_back = self.held.take();
        let now = cx.background_executor().now();
        self.fade.animate(0.0, HOVER, now, cx.reduce_motion());
        cx.notify();
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.open {
            true => self.close(cx),
            false => self.open(window, cx),
        }
    }
}

impl Focusable for Menu {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        if self.fade.is_running(now) {
            window.request_animation_frame();
        } else {
            self.fade.settle(now);
        }
        let t = self.fade.value(now);
        let trigger = match &self.split {
            Some(first) => {
                let first = first(window, cx);
                let menu = cx.entity().downgrade();
                let toggle = Toggle::new(
                    move |window, cx| {
                        menu.update(cx, |menu, cx| menu.toggle(window, cx)).ok();
                    },
                    self.arrow.clone(),
                )
                .measuring(self.shape.clone());
                SplitButton::new(first, self.tooltip.clone(), self.open, toggle).into_any_element()
            }
            None => Button::icon(self.id.clone(), self.glyph, self.tooltip.clone())
                .tooltip_hidden(self.open)
                .expanded(self.open)
                .on_click(cx.listener(|this, _, window, cx| this.toggle(window, cx)))
                .into_any_element(),
        };
        let root = div()
            .id(ElementId::NamedChild(
                Arc::new(self.id.clone()),
                "root".into(),
            ))
            // It holds the focus while the menu is open.
            .when(self.open, |d| d.named(Role::Group, self.tooltip.clone()))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, _, cx| {
                if this.open && event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close(cx);
                }
            }))
            .relative()
            .flex_none()
            .when(!self.context && self.under.is_none(), |d| d.child(trigger));
        if let Some(back) = self.give_back.take() {
            // Once the menu is drawn closed, and only if nothing took the focus from it meanwhile
            // (an entry that opens a dialog keeps its own).
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| {
                if focus.contains_focused(window, cx) {
                    match back {
                        Some(back) => window.focus(&back, cx),
                        None => window.blur(cx),
                    }
                }
            });
        }
        if t == 0.0 && !self.open {
            return root.test_support();
        }
        let menu = cx.entity().downgrade();
        let p = crate::theme::palette(cx);
        let slot = self.entries.iter().any(|e| e.leading.is_some());
        let pictures = self.entries.iter().any(|e| e.picture.is_some());
        let item = |entry: &Entry, window: &mut Window, cx: &mut gpui_kit::App| {
            let (menu, pick) = (menu.clone(), entry.pick.clone());
            let item = MenuItem::new(entry.id.clone(), entry.label.clone());
            let item = match &entry.disabled {
                Some(reason) => item.disabled(reason.clone()),
                None => item.on_click(move |window, cx| {
                    menu.update(cx, |menu, cx| menu.close(cx)).ok();
                    pick(window, cx);
                }),
            };
            let item = match entry.leading {
                Some(glyph) => item.leading(glyph),
                None if slot => item.slot(),
                None => item,
            };
            let item = match &entry.picture {
                Some(picture) => item.picture(picture.clone()),
                None if pictures => item.picture_slot(),
                None => item,
            };
            let item = match (&entry.detail, &entry.disabled) {
                (Some(detail), None) => item.detail(detail.clone()),
                _ => item,
            };
            let item = match entry.switch {
                Some(on) => item
                    .switch(on)
                    .trailing(crate::switch::track(&entry.id, on, 0., 0., window, cx)),
                None => item,
            };
            if entry.danger { item.danger() } else { item }.into_any_element()
        };
        let mut items: Vec<_> = self
            .entries
            .iter()
            .filter(|e| !e.danger)
            .map(|e| item(e, window, cx))
            .collect();
        let dangers: Vec<_> = self
            .entries
            .iter()
            .filter(|e| e.danger)
            .map(|e| item(e, window, cx))
            .collect();
        if !items.is_empty() && !dangers.is_empty() {
            items.push(
                div()
                    .h(look().border)
                    .mx(px(2.))
                    // The space between two entries is not added to a rule's.
                    .my((px(4.) - apart()).max(px(0.)))
                    .bg(p.line)
                    .into_any_element(),
            );
        }
        items.extend(dangers);
        let items = vec![stacked(items)];
        // While it closes, nothing is over the window to take a click.
        let dismiss: Option<Handler> = self.open.then(|| {
            let menu = menu.clone();
            Rc::new(move |_: &mut Window, cx: &mut gpui_kit::App| {
                menu.update(cx, |menu, cx| menu.close(cx)).ok();
            }) as Handler
        });
        let list = match (self.context, self.at, &self.under) {
            (false, _, Some(under)) => list_overlay_under(
                &self.id,
                under,
                Width::Fit(self.width),
                items,
                Some(Role::Menu),
                dismiss,
                self.open,
                t,
                window,
                cx,
            )
            .into_any_element(),
            (true, Some(at), _) => list_overlay_at(
                &self.id,
                at,
                Width::Fit(self.width),
                items,
                Some(Role::Menu),
                dismiss,
                self.open,
                t,
                window,
                cx,
            )
            .into_any_element(),
            // The list opens below the icon button that opens it, or right where a row's menu
            // is placed.
            (context, _, _) => list_overlay(
                &self.id,
                match context {
                    true => 0.,
                    false if self.split.is_some() => f32::from(self.shape.get().height),
                    false => f32::from(look().sizes.icon_button),
                },
                self.align,
                Width::Fit(self.width.max(self.shape.get().width)),
                items,
                Some(Role::Menu),
                dismiss,
                self.open,
                t,
                window,
                cx,
            )
            .into_any_element(),
        };
        root.child(list).test_support()
    }
}
