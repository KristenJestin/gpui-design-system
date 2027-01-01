//! Rows: [`TreeRow`] for a tree of folding levels and [`ListRow`] for an item of a card or a
//! result of a search.
//!
//! A row's status mark is a view handed in by the screen, so a change of the mark or a tick of
//! its animation redraws that mark and not the row.

use std::f32::consts::{FRAC_PI_2, PI};

use gpui_kit::prelude::FluentBuilder as _;
use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FontWeight, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, KeyboardClickEvent, ParentElement, Pixels, RenderOnce, Role,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, StyledText,
    TestSupportExt, Transformation, Window, div, px, radians,
};

use crate::a11y::Says as _;
use crate::branches;
use crate::color::{mix, over};
use crate::cut::{CutText, tipped_when_cut};
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{choose, fade, feel, wire, wire_with};
use crate::listing::{Item, Placement};
use crate::look::{Radius, Shaped as _, Side, Surface, Which, look};
use crate::menu::Menu;
use crate::motion::{HOVER, Motion, PANEL};
use crate::rename::{Rename, Renaming, renaming};
use crate::reveal::{Shown, changed, drive};
use crate::tag::Tag;
use crate::theme::{palette, radius};
use crate::tokens::{Round, card_line, hover_over, plain_headings, tokens};
use crate::typography::{FontRole, Type, room};

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type Decorate = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div> + 'static>;
type OnEnter = Box<dyn Fn(&mut App) + 'static>;

/// A row of a tree. The tree has no fixed depth: a row is placed under another with
/// [`tree_children`], which indents it, and what a level is (a folder, a branch) is said by the
/// row's [`leading`](Self::leading) mark.
///
/// In a [`KeyList::tree`](crate::KeyList::tree) it is told its place by the list: its level,
/// whether it is unfolded and what folds it need not be said. It is then indented itself, its
/// fill as wide as the list, with a guide line for each level above it, and its chevron stands before
/// its title, whose place a row that holds nothing keeps.
#[derive(IntoElement)]
pub struct TreeRow {
    id: ElementId,
    top: bool,
    level: Option<usize>,
    title: SharedString,
    cut_middle: bool,
    expanded: Option<bool>,
    /// A chevron on a row that is no first-level row's, which turns up as what it holds unfolds above it.
    upward: bool,
    selected: bool,
    trailing: Option<AnyElement>,
    actions: Option<(AnyElement, bool)>,
    menu: Option<Entity<Menu>>,
    /// A faint line under the title: the row is two lines high.
    second: Option<AnyElement>,
    /// A mark before the title, where a folder or a branch has its icon.
    leading: Option<Box<dyn FnOnce(Hsla) -> AnyElement>>,
    foldable: bool,
    faint: bool,
    rename: Option<Rename>,
    on_click: Option<OnClick>,
    on_toggle: Option<OnClick>,
}

/// The height of a tree row that holds a second line. The row is taller when a pixel grid makes
/// its lines too tall for it ([`Typeset::grid`](crate::Typeset::grid)).
pub const TWO_LINES: f32 = 40.;
/// The title's line in such a row.
const TITLE_LINE: f32 = 18.;
/// Where the guide line of a level is, under the chevron of the row it is of.
const GUIDE: f32 = 14.;
/// How far a level is from the one above: as [`tree_children`] indents it, its line included.
const INDENT: f32 = GUIDE + 7.;

/// The element id of a row's chevron, which folds and unfolds the level below.
pub fn toggle_id(row: impl Into<ElementId>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(row.into()), "toggle".into())
}

impl TreeRow {
    /// A row of the tree, 28 px high.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            top: false,
            level: None,
            title: title.into(),
            cut_middle: false,
            expanded: None,
            upward: false,
            selected: false,
            trailing: None,
            actions: None,
            menu: None,
            second: None,
            leading: None,
            foldable: true,
            faint: false,
            rename: None,
            on_click: None,
            on_toggle: None,
        }
    }

    /// A row of the first level: 32 px, weight 500, a chevron before its title.
    pub fn top(mut self) -> Self {
        self.top = true;
        self
    }

    /// How deep the row is in its tree, from 1, for a screen reader: 1 for a row of the first level
    /// and 2 for any other unless said.
    pub fn level(mut self, level: usize) -> Self {
        self.level = Some(level);
        self
    }

    /// A title that has no room is cut in its middle, which keeps its two ends (see
    /// [`CutText`]), and not at its end.
    pub fn cut_middle(mut self) -> Self {
        self.cut_middle = true;
        self
    }

    /// A mark before the title: what kind of row it is, said in its own tooltip.
    pub fn leading(self, element: impl IntoElement) -> Self {
        let element = element.into_any_element();
        self.leading_with(move |_| element)
    }

    /// [`leading`](Self::leading) for a mark that sits on the row's fill: `build` is handed the
    /// colour the row is drawn in now (the hover and chosen fade laid over the tree's own
    /// colour, opaque), so that a mark can cut itself out in it, like a machine mark's `.on(fill)`.
    pub fn leading_with<E: IntoElement>(mut self, build: impl FnOnce(Hsla) -> E + 'static) -> Self {
        self.leading = Some(Box::new(move |fill| build(fill).into_any_element()));
        self
    }

    /// Whether the row has a level to fold (true unless said). A row with nothing to fold keeps
    /// its chevron's place: the chevron fades out where it stands over [`PANEL`] and in again
    /// when something comes, the title never moving, and a click on its place is the row's.
    pub fn foldable(mut self, foldable: bool) -> Self {
        self.foldable = foldable;
        self
    }

    /// Whether the title is drawn in the palette's faint ink (false unless said), for a row that
    /// has nothing to say. Hover and choice bring it up to the text ink, as they do any row's;
    /// when it changes the ink fades over [`HOVER`].
    pub fn faint(mut self, faint: bool) -> Self {
        self.faint = faint;
        self
    }

    /// A faint line under the title (the place an item works in): the row takes two lines, and
    /// its trailing mark and actions stay on the title's.
    pub fn second(mut self, element: impl IntoElement) -> Self {
        self.second = Some(element.into_any_element());
        self
    }

    /// Whether the level below is open; a first-level row turns its chevron with it.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// A row whose group unfolds above it: its chevron turns from right to up.
    pub fn unfolds_upward(mut self) -> Self {
        self.upward = true;
        self
    }

    /// The open row.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// On the right: a state mark when running or waiting, otherwise a time (see [`meta`]). A click
    /// on it is a click on the row too: a button there stops it (`cx.stop_propagation()`).
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// Its title is changed in place: see [`Rename`].
    pub fn rename(mut self, rename: Rename) -> Self {
        self.rename = Some(rename);
        self
    }

    /// What the row offers under the pointer (a "⋯" menu, a "+"): it opens beside the trailing
    /// mark over [`HOVER`](crate::motion::HOVER) as the pointer comes and closes as it leaves,
    /// and stays while `keep` (its menu is open).
    pub fn actions(mut self, element: impl IntoElement, keep: bool) -> Self {
        self.actions = Some((element.into_any_element(), keep));
        self
    }

    /// Its menu, a [`Menu::context`]: a right click on the row opens it at the pointer, the Menu
    /// key or Shift+F10 on the focused row below the row (see [`with_menu`](crate::with_menu)).
    /// Nothing is drawn for it on hover: the row's own fill is all the pointer brings.
    pub fn menu(mut self, menu: Entity<Menu>) -> Self {
        self.menu = Some(menu);
        self
    }

    /// A click on the chevron alone, which then does not reach the row's own click.
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
}

impl RenderOnce for TreeRow {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let tree = branches::place();
        let (in_tree, set) = (tree.is_some(), tree.as_ref().and_then(|tree| tree.set));
        if let Some(tree) = tree {
            self.level = Some(tree.node.level);
            self.expanded = tree.node.unfolded;
            self.foldable = tree.node.unfolded.is_some();
            self.on_toggle
                .get_or_insert_with(|| Box::new(move |_, window, cx| (tree.turn)(window, cx)));
        }
        let (state, now) = feel(&self.id, window, cx);
        let top = self.top;
        let chosen = choose(&state, self.selected, window, cx);
        // A row with a menu is lit while it holds the focus, as under the pointer.
        let menu = self.menu.clone();
        let mut now = now;
        if let Some(menu) = &menu {
            now.hover = now.hover.max(crate::menu::lit(menu, window, cx));
        }
        let ink = if top {
            p.text
        } else {
            mix(mix(p.mute, p.text, now.hover), p.text, chosen)
        };
        // The title's own ink: the level's, or the faint one, which hover and choice still lift.
        let quiet = fade(part(&self.id, "faint"), self.faint, HOVER, window, cx);
        let title_ink = mix(
            mix(
                mix(if top { p.text } else { p.mute }, p.faint, quiet),
                p.text,
                now.hover,
            ),
            p.text,
            chosen,
        );
        let background = mix(p.hover.opacity(now.hover), p.sel, chosen);
        // What a mark in the leading slot sits on: the fill over the tree's own colour.
        let fill = over(background, background.a, p.side);
        let chevron_turn = self
            .expanded
            .or(in_tree.then_some(false))
            .map(|open| turning(self.id.clone(), open, window, cx));

        let text = if top { 13.5 } else { 13. };
        // A line of the row holds the title, or a word in the mono face (`meta`).
        let holds = |height: f32| room(room(px(height), FontRole::Ui, text), FontRole::Mono, 11.);
        let title_line = holds(TITLE_LINE);
        let least = tokens().height().row.unwrap_or_default();
        // The levels above it, for a row that is not inside them.
        let above = match in_tree {
            true => self.level.unwrap_or(1).saturating_sub(1),
            false => 0,
        };
        let mut row = div()
            .id(self.id.clone())
            .named(Role::TreeItem, self.title.clone())
            .aria_level(self.level.unwrap_or(if top { 1 } else { 2 }))
            .aria_selected(self.selected)
            .when_some(set, |d, (place, of)| {
                d.aria_position_in_set(place).aria_size_of_set(of)
            })
            .w_full()
            .flex()
            .items_center()
            .gap(px(if top { 8. } else { 7. }))
            .h(match (top, self.second.is_some()) {
                (true, _) => holds(32.).max(least),
                (false, false) => holds(28.).max(least),
                (false, true) => title_line + holds(TWO_LINES - TITLE_LINE),
            })
            .px(px(8.))
            .when(above > 0, |d| {
                d.relative().pl(px(8. + INDENT * above as f32))
            })
            .surface(Surface::new(Round::Control.or(radius::ROW)).fill(background))
            .children((0..above).map(|level| {
                let line = div().absolute().top_0().bottom_0();
                line.left(px(GUIDE + INDENT * level as f32))
                    .edge(Side::Left, p.line)
            }))
            .text_color(ink)
            .ui_text()
            .text_in(FontRole::Ui, text)
            .when(top, |d| d.medium())
            .when(self.expanded.is_some(), |d| {
                d.aria_expanded(self.expanded == Some(true))
            });
        // A row turns a chevron when it folds a level of its own (`on_toggle`). It sits
        // after the title, so that every row of a level starts its title at the same x, with
        // or without children under it.
        let folds = self.on_toggle.is_some();
        let open = self.expanded == Some(true);
        // A client folds the row itself, or its chevron, as a click on the chevron does.
        let on_toggle = self.on_toggle.map(Rc::new);
        if self.foldable
            && self.expanded.is_some()
            && let Some(turn) = on_toggle.clone()
        {
            row = row.folds(window, open, move |window, cx| {
                turn(
                    &ClickEvent::Keyboard(KeyboardClickEvent::default()),
                    window,
                    cx,
                )
            });
        }
        let mut fold = None;
        if let Some(turn) = chevron_turn.filter(|_| top || self.upward || folds) {
            let angle = match self.upward {
                false => -FRAC_PI_2 * turn,
                // Folded (1) points right as a first-level row's does; open (0) points up.
                true => -PI + FRAC_PI_2 * turn,
            };
            // A row with nothing to fold keeps the chevron's place and fades it, so that the
            // title never moves and nothing pops.
            let shown = fade(part(&self.id, "foldable"), self.foldable, PANEL, window, cx);
            crate::seen::note(&part(&self.id, "chevron"), shown);
            let chevron = icon(Icon::Chevron)
                .size(px(12.))
                .text_color(p.faint_over(chosen))
                .with_transformation(Transformation::rotate(radians(angle)));
            let chevron = match on_toggle {
                Some(on_toggle) => div()
                    .id(toggle_id(self.id.clone()))
                    .flex_none()
                    .p(px(4.))
                    .m(px(-4.))
                    .opacity(shown)
                    // The row's own click is the page; this one only folds, and only when there
                    // is something to fold: otherwise the click is the row's.
                    .when(self.foldable, |d| {
                        let does = if open { "Fold" } else { "Unfold" };
                        d.named(Role::Button, format!("{does} {}", self.title))
                            .aria_expanded(open)
                            .cursor_pointer()
                            .clicked(window, move |event, window, cx| {
                                cx.stop_propagation();
                                on_toggle(event, window, cx);
                            })
                    })
                    .child(chevron)
                    .test_support()
                    .into_any_element(),
                None => chevron.opacity(shown).into_any_element(),
            };
            match top || self.upward || in_tree {
                true => row = row.child(chevron),
                false => fold = Some(chevron),
            }
        }
        if let Some(leading) = self.leading {
            row = row.child(leading(fill));
        }
        // A title that changes (one the user or a program named) fades to the new one.
        let title_id = ElementId::Name(format!("{}-title", self.id).into());
        let opacity = changed(&title_id, &self.title, window, cx);
        crate::seen::note_colour(&title_id, title_ink);
        let Renaming { field, ring } = match &self.rename {
            Some(rename) => renaming(rename, &self.id, &self.title, window, cx),
            None => Renaming {
                field: None,
                ring: None,
            },
        };
        let title = match field {
            Some(field) => div()
                .flex_1()
                .min_w_0()
                .text_color(p.text)
                .child(field)
                .into_any_element(),
            None => {
                let title = if self.cut_middle {
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(title_ink)
                        .opacity(opacity)
                        .child(CutText::new(title_id, self.title.clone()).said())
                        .into_any_element()
                } else {
                    tipped_when_cut(
                        div()
                            .id(title_id)
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(title_ink)
                            .opacity(opacity)
                            .child(self.title.clone()),
                        self.title.clone(),
                        window,
                        cx,
                    )
                };
                match ring {
                    // The ring of a field just left fades out around the title.
                    Some(ring) => div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .child(ring)
                        .child(title)
                        .into_any_element(),
                    None => title,
                }
            }
        };
        let trailing = self
            .trailing
            .map(|trailing| div().flex_none().flex().items_center().child(trailing));
        let actions = self.actions.and_then(|(actions, keep)| {
            let t = if keep { 1.0 } else { now.hover };
            // Drawn only under the pointer, which a client has not: it is told them all the
            // same, in no room and out of the pointer's way until then.
            (t > 0.0 || window.is_a11y_active()).then(|| {
                div()
                    .id(ElementId::NamedChild(
                        std::sync::Arc::new(self.id.clone()),
                        "actions".into(),
                    ))
                    .flex_none()
                    .flex()
                    .items_center()
                    .w(px(24. * t))
                    .opacity(t)
                    .when(t == 0.0, |d| {
                        d.absolute().top_0().right_0().overflow_hidden()
                    })
                    // What the row offers is not a click on the row.
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(actions)
            })
        });
        row = match self.second {
            None => row
                .child(title)
                .children(trailing)
                .children(actions)
                .children(fold),
            Some(second) => row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .h(title_line)
                            .child(title)
                            .children(trailing)
                            .children(actions)
                            .children(fold),
                    )
                    .child(second),
            ),
        };
        row = renamed(row, self.rename, self.on_click, false, window);
        let row = wire(row, state, false).test_support();
        match &menu {
            Some(menu) => crate::menu::wire_menu(row, menu, window, cx),
            None => row,
        }
    }
}

/// What a click and F2 do on a row: its own click, and, when its name can be changed, two clicks
/// or F2 ask for it. A row with neither stays idle unless it is `held` for something else.
fn renamed(
    row: Stateful<Div>,
    rename: Option<Rename>,
    on_click: Option<OnClick>,
    held: bool,
    window: &mut Window,
) -> Stateful<Div> {
    let Some(rename) = rename else {
        return match on_click {
            Some(on_click) => row.cursor_pointer().clicked(window, on_click),
            None if held => row,
            None => row.idle(false),
        };
    };
    let key = rename.clone();
    let row = row.on_key_down(move |event, window, cx| {
        if event.keystroke.key == "f2" && !event.keystroke.modifiers.modified() {
            cx.stop_propagation();
            key.ask(window, cx);
        }
    });
    let row = match on_click {
        Some(_) => row.cursor_pointer(),
        None => row,
    };
    row.clicked(window, move |event, window, cx| {
        if event.click_count() == 2 {
            rename.ask(window, cx);
        } else if let Some(on_click) = &on_click {
            on_click(event, window, cx);
        }
    })
}

/// How far a chevron has turned from open (0) to folded (1), turning over [`PANEL`] when `open`
/// changes. `id` is the chevron's, which keeps the state.
pub fn turning(id: impl Into<ElementId>, open: bool, window: &mut Window, cx: &mut App) -> f32 {
    let angle = window.use_keyed_state(
        ElementId::NamedChild(std::sync::Arc::new(id.into()), "chevron".into()),
        cx,
        |_, _| Motion::settled(if open { 0.0 } else { 1.0 }),
    );
    let t = cx.background_executor().now();
    let reduce = cx.reduce_motion();
    let target = if open { 0.0 } else { 1.0 };
    if angle.read(cx).target() != target {
        angle.update(cx, |m, _| m.animate(target, PANEL, t, reduce));
    }
    let m = *angle.read(cx);
    if m.is_running(t) {
        window.request_animation_frame();
    }
    m.value(t)
}

/// The level below a tree row, indented on a 1 px guide line.
pub fn tree_children(children: impl IntoIterator<Item = AnyElement>, cx: &App) -> impl IntoElement {
    let p = palette(cx);
    div()
        .ml(px(14.))
        .pl(px(6.))
        .my(px(2.))
        .edge(Side::Left, p.line)
        .flex()
        .flex_col()
        .children(children)
}

/// Where a row sits among the rows its lead leads, so that a connector can tie it
/// to the row above: one entry of `through` for each ancestor under the first row of the tree,
/// true while that ancestor has a sibling below it (its line goes on past this row), and whether
/// this row is the last of its lead's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tie {
    pub through: Vec<bool>,
    pub last: bool,
}

impl Tie {
    /// How many levels the row is under the first row of the tree.
    pub fn depth(&self) -> usize {
        self.through.len() + 1
    }
}

/// How far each level of led rows is indented: `space::XL`, the step the window draws it with.
const TIE_INDENT: f32 = 24.;
/// Where the connector's first line runs: under the first letters of a row of the first level.
const TIE_ROOT: f32 = 14.;
/// How round the connector turns.
const TIE_TURN: f32 = 6.;
/// How far past the indent the connector runs into its row.
const TIE_INTO: f32 = 4.;

/// Where a connector runs, from the rows of the application: they may put their mark elsewhere
/// than the kit's own rows, and the connector then ties mark to mark. Every length is in pixels,
/// from the left of the block the connector is drawn in (where the first level starts), or from
/// the row's top. The default is the kit's own rows'.
#[derive(Clone, Debug, PartialEq)]
pub struct TieAt {
    /// The step of a level.
    pub indent: f32,
    /// Where a level's line runs, from the level's start: under the mark of the lead of its rows
    /// (the line's left side, so that a line of one pixel centred on a mark is `mark - 0.5`).
    pub line: f32,
    /// How far past the row's own level the turn runs: to the left side of the row's mark.
    pub into: f32,
    /// How far above the row's top the turn starts: from the bottom of the lead's mark, a row up,
    /// for a lead's first row; 0 for the others, whose line comes from the row above.
    pub from: f32,
    /// The ink of the lines, the palette's `line` when `None`.
    pub ink: Option<Hsla>,
}

impl Default for TieAt {
    fn default() -> Self {
        Self {
            indent: TIE_INDENT,
            line: TIE_ROOT,
            into: TIE_INTO,
            from: 0.,
            ink: None,
        }
    }
}

impl TieAt {
    /// Where the line of `level` runs (0 for the rows of the first level).
    fn x(&self, level: usize) -> f32 {
        self.line + self.indent * level as f32
    }

    fn ink(&self, cx: &App) -> Hsla {
        self.ink.unwrap_or(palette(cx).line)
    }
}

/// The element id of a row's connector, whose label says whether the row is the last one.
pub fn tie_id(row: impl Into<ElementId>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(row.into()), "tie".into())
}

/// The element id of the turn of a row's connector.
pub fn tie_turn_id(row: impl Into<ElementId>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(tie_id(row)), "turn".into())
}

/// The element id of the line that goes on below a row's turn, to the next row of its lead's.
pub fn tie_below_id(row: impl Into<ElementId>) -> ElementId {
    ElementId::NamedChild(std::sync::Arc::new(tie_id(row)), "below".into())
}

/// The element id of the line that goes on past a row for its ancestor of this level.
pub fn tie_through_id(row: impl Into<ElementId>, level: usize) -> ElementId {
    ElementId::NamedChild(
        std::sync::Arc::new(tie_id(row)),
        format!("through-{level}").into(),
    )
}

/// The connector of a led row to its lead's: a thin line that comes down from the row
/// above and turns right into the row, at the middle of its first line (`first_line`, from the
/// row's top), going on below it while the row has a sibling after it, and the lines of the
/// ancestors that go on past it. Draw it over the row, in a block that starts where the row's
/// indent starts; `shown` fades it with the row. The line ends where it turns into the row.
pub fn tree_tie(
    row: impl Into<ElementId>,
    tie: &Tie,
    first_line: f32,
    shown: f32,
    cx: &App,
) -> impl IntoElement {
    tree_tie_at(row, tie, first_line, shown, &TieAt::default(), cx)
}

/// [`tree_tie`] for rows whose mark is where `at` says: the line comes down under the lead's mark
/// and the turn ends against the row's own.
pub fn tree_tie_at(
    row: impl Into<ElementId>,
    tie: &Tie,
    first_line: f32,
    shown: f32,
    at: &TieAt,
    cx: &App,
) -> AnyElement {
    let ink = at.ink(cx);
    let row = row.into();
    crate::seen::note_colour(&tie_id(row.clone()), ink);
    let own = at.x(tie.depth() - 1);
    div()
        .id(tie_id(row.clone()))
        .says_again(if tie.last { "Last branch" } else { "Branch" })
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .w_full()
        .opacity(shown)
        .children(through_lines(&row, &tie.through, at, ink))
        .child(
            div()
                .id(tie_turn_id(row.clone()))
                .absolute()
                .left(px(own))
                .top(px(-at.from))
                .w(px(at.indent * tie.depth() as f32 + at.into - own))
                .h(px(first_line + at.from))
                .edge(Side::Left, ink)
                .edge(Side::Bottom, ink)
                .corners_at(Radius::Px(px(TIE_TURN)), Which::BottomLeft)
                .test_support(),
        )
        .when(!tie.last, |d| {
            d.child(
                tie_line(own, ink)
                    .top(px(first_line))
                    .id(tie_below_id(row.clone()))
                    .test_support(),
            )
        })
        .test_support()
        .into_any_element()
}

/// The lines that go on past a block between the rows of a tree, one that is no row of it (what
/// a row holds under it): `through` as a [`Tie`]'s, one entry for each level, true while its line
/// goes on. Draw it over the block, in a block that starts where the first level starts.
pub fn tree_through(
    block: impl Into<ElementId>,
    through: &[bool],
    at: &TieAt,
    cx: &App,
) -> AnyElement {
    let ink = at.ink(cx);
    let block = block.into();
    crate::seen::note_colour(&tie_id(block.clone()), ink);
    div()
        .id(tie_id(block.clone()))
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .w_full()
        .children(through_lines(&block, through, at, ink))
        .test_support()
        .into_any_element()
}

/// A line of the connector at `x`, from the top of its block to its bottom.
fn tie_line(x: f32, ink: Hsla) -> Div {
    div()
        .absolute()
        .left(px(x))
        .top_0()
        .bottom_0()
        .w(look().border)
        .bg(ink)
}

/// The lines of the levels of `through` that go on past `row`.
fn through_lines(row: &ElementId, through: &[bool], at: &TieAt, ink: Hsla) -> Vec<AnyElement> {
    through
        .iter()
        .enumerate()
        .filter(|(_, on)| **on)
        .map(|(level, _)| {
            tie_line(at.x(level), ink)
                .id(tie_through_id(row.clone(), level))
                .test_support()
                .into_any_element()
        })
        .collect()
}

/// Mono, faint metadata: a time ago, a model, a count.
pub fn meta(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let p = palette(cx);
    div()
        .mono(11.)
        .text_color(p.faint)
        .whitespace_nowrap()
        .child(text.into())
}

/// A section label: mono 11 px, uppercase, faint (`PLACES`, `RECENT`), or in plain words when the
/// application wants its headings so ([`Tokens::plain_headings`](crate::Tokens::plain_headings)).
pub fn section_label(text: &str, cx: &App) -> impl IntoElement {
    let p = palette(cx);
    div()
        .px(px(8.))
        .pt(px(10.))
        .pb(px(6.))
        .map(|d| match plain_headings() {
            true => d
                .text_in(FontRole::Ui, 12.5)
                .medium()
                .child(text.to_owned()),
            false => d.mono(11.).medium().child(text.to_uppercase()),
        })
        .text_color(p.faint)
}

/// What a list row remembers of its tags: how many slots it has drawn.
struct Slots {
    count: usize,
}

/// The tags of a list row, each in its own slot: a tag that comes unfolds sideways with the gap
/// before it and fades in, one that leaves folds away from its place showing what it said (over
/// [`PANEL`]), and the others stay put. A slot is its own state, kept while a tag leaves, so the
/// row's last tags are drawn again while they fold. At rest it is the tag and nothing else.
fn tag_slots(
    id: &ElementId,
    tags: &[SharedString],
    tags_shown: f32,
    gap: f32,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let fresh = Rc::new(Cell::new(false));
    let seen_first = fresh.clone();
    let slots = window.use_keyed_state(part(id, "tags"), cx, move |_, _| {
        seen_first.set(true);
        Slots { count: 0 }
    });
    let count = tags.len().max(slots.read(cx).count);
    let mut drawn = Vec::new();
    let mut live = 0;
    for index in 0..count {
        let tag = tags.get(index).cloned();
        let present = tag.is_some();
        // A tag that is new to a row that already runs unfolds; one the row came with is there.
        let rest = present && fresh.get();
        let state =
            window.use_keyed_state(part(id, &format!("tag-{index}-slot")), cx, move |_, _| {
                Shown::new(crate::motion::Motion::settled(if rest { 1.0 } else { 0.0 }))
            });
        let text = state.update(cx, |shown, _| {
            if let Some(tag) = tag {
                shown.last = tag;
            }
            shown.last.clone()
        });
        let at = drive(&state, present, window, cx);
        if !present && !at.running {
            continue;
        }
        live = index + 1;
        let tag = Tag::new(ElementId::Name(format!("{id}-tag-{index}").into()), text)
            .shown(tags_shown)
            .measured(at.width.clone());
        // At rest it is the tag and nothing around it, which the row lays out as it always did.
        if present && !at.running {
            drawn.push(tag.before(gap).into_any_element());
            continue;
        }
        // Moving, it keeps its own size inside the room it has, which grows or shrinks with the
        // gap before it.
        drawn.push(
            div()
                .id(part(id, &format!("tag-{index}-slot")))
                .flex()
                .flex_none()
                .w(at.width.get() * at.t)
                .ml(px(gap * at.t))
                .overflow_hidden()
                .opacity(at.t)
                .child(div().flex_none().child(tag))
                .test_support()
                .into_any_element(),
        );
    }
    slots.update(cx, |slots, _| slots.count = live);
    drawn
}

#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    leading: Option<AnyElement>,
    title: SharedString,
    mono: bool,
    tags: Vec<SharedString>,
    detail: Option<SharedString>,
    line: Option<SharedString>,
    meta: Option<SharedString>,
    trailing: Option<AnyElement>,
    more: Option<Entity<Menu>>,
    below: Option<AnyElement>,
    mono_line: bool,
    leading_wide: bool,
    decorate: Option<Decorate>,
    in_card: bool,
    /// Rounded at the top, at the bottom: the first and the last row of a card.
    corners: (bool, bool),
    selected: bool,
    marked: bool,
    tags_shown: f32,
    pieces: Option<Vec<(String, bool)>>,
    rename: Option<Rename>,
    on_enter: Option<OnEnter>,
    on_click: Option<OnClick>,
}

impl ListRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            leading: None,
            title: title.into(),
            mono: false,
            tags: Vec::new(),
            detail: None,
            line: None,
            meta: None,
            trailing: None,
            more: None,
            below: None,
            mono_line: false,
            leading_wide: false,
            decorate: None,
            in_card: false,
            corners: (false, false),
            selected: false,
            marked: false,
            tags_shown: 1.0,
            pieces: None,
            rename: None,
            on_enter: None,
            on_click: None,
        }
    }

    /// The title in pieces, each with whether it matched what was typed
    /// ([`Match::pieces`](crate::fuzzy::Match::pieces)): those that did are drawn in the accent.
    /// The row's label stays its whole title.
    pub fn pieces(mut self, pieces: Vec<(String, bool)>) -> Self {
        self.pieces = Some(pieces);
        self
    }

    /// The row the keys move to in a list they move in (a search's results): filled as a
    /// selected row, the fill moving over [`HOVER`] as the mark goes from row to row.
    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }

    /// Its title is changed in place: see [`Rename`].
    pub fn rename(mut self, rename: Rename) -> Self {
        self.rename = Some(rename);
        self
    }

    /// The pointer entered the row: a list the keys move in marks it.
    pub fn on_enter(mut self, f: impl Fn(&mut App) + 'static) -> Self {
        self.on_enter = Some(Box::new(f));
        self
    }

    /// The title in the mono face: a name that is an identifier (`style`, `open-prs`).
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// A small bordered mono tag after the title: a path, a kind. One that comes after the row was
    /// drawn unfolds with its gap, one that goes folds away, and one whose text changes fades.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Its "⋯" menu (Edit, the moves, "Remove…"), shown while the pointer is on the row or the
    /// menu is open: it fades in and out with the row's hover, in `<id>-actions`.
    pub fn more(mut self, menu: Entity<Menu>) -> Self {
        self.more = Some(menu);
        self
    }

    /// How much of their opacity the tags keep (1 all of it): a row that is fading takes its tag
    /// with it.
    pub(crate) fn tags_shown(mut self, shown: f32) -> Self {
        self.tags_shown = shown;
        self
    }

    /// A row of a [`ListCard`]: full width, 52 px at least, a line between rows.
    pub(crate) fn in_card(mut self) -> Self {
        self.in_card = true;
        self
    }

    /// The state icon (or another 16 px mark) on the left.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// A mark wider than 16 px on the left: a setup step's grip and number.
    pub fn leading_wide(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self.leading_wide = true;
        self
    }

    /// The line under the title in the mono face: a command line.
    pub fn mono_line(mut self) -> Self {
        self.mono_line = true;
        self
    }

    /// Under the title and its line: labelled values (a repository's base branch, remote and
    /// forge), a state with its mark.
    pub fn below(mut self, element: impl IntoElement) -> Self {
        self.below = Some(element.into_any_element());
        self
    }

    /// What the row's own element gets besides: where a dragged row is dropped (a setup step).
    pub fn decorate(mut self, f: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static) -> Self {
        self.decorate = Some(Box::new(f));
        self
    }

    /// Mono, beside the title: a model.
    pub fn detail(mut self, text: impl Into<SharedString>) -> Self {
        self.detail = Some(text.into());
        self
    }

    /// A sentence under the title: what a command or a template does. It is the element
    /// `<id>-line`.
    pub fn line(mut self, text: impl Into<SharedString>) -> Self {
        self.line = Some(text.into());
        self
    }

    /// Mono, before the trailing mark: what it is doing.
    pub fn meta(mut self, text: impl Into<SharedString>) -> Self {
        self.meta = Some(text.into());
        self
    }

    /// The pill or a time, on the right.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for ListRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let (state, now) = feel(&self.id, window, cx);
        let marked = fade(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "marked".into()),
            self.marked,
            HOVER,
            window,
            cx,
        );
        let chosen = choose(&state, self.selected, window, cx).max(marked);
        let hover = if self.in_card {
            hover_over(&p)
        } else {
            p.hover
        };
        let background = mix(hover.opacity(now.hover), p.card2, chosen);
        crate::seen::note_colour(&part(&self.id, "fill"), background);
        let menu_open = self
            .more
            .as_ref()
            .is_some_and(|menu| menu.read(cx).is_open());
        let actions = self.more.map(|menu| {
            let shown = if menu_open { 1.0 } else { now.hover };
            div()
                .id(ElementId::Name(format!("{}-actions", self.id).into()))
                .flex_none()
                .opacity(shown)
                // The menu's clicks are its own, not the row's (which edits it).
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(menu)
                .test_support()
        });
        let mut row = div()
            .id(self.id.clone())
            .named(Role::ListItem, self.title.clone())
            .aria_selected(self.selected || self.marked)
            .w_full()
            .flex()
            .items_center()
            .text_color(p.text)
            .ui_text();
        // A card's first and last rows take its corners, so that a notched card's are notched.
        let inside = Round::Card.or(radius::CARD).grown(-1.);
        let shape = match (self.in_card, self.corners) {
            (false, _) => Some(Surface::new(Round::Control.or(radius::LIST_ROW))),
            (true, (true, true)) => Some(Surface::new(inside)),
            (true, (true, false)) => Some(Surface::new(inside).at(Which::Top)),
            (true, (false, true)) => Some(Surface::new(inside).at(Which::Bottom)),
            (true, (false, false)) => None,
        };
        row = match shape {
            Some(shape) => row.surface(shape.fill(background)),
            None => row.bg(background),
        };
        row = if self.in_card {
            row.gap(px(12.))
                .min_h(tokens().height().setting.unwrap_or(px(52.)))
                .pt(px(10.))
                .pb(px(10.))
                .pl(px(14.))
                .pr(px(8.))
        } else {
            row.gap(px(10.))
                .px(px(10.))
                .py(px(8.))
                .when_some(tokens().height().row, |d, least| d.min_h(least))
        };
        let gap = if self.in_card { 8. } else { 6. };
        let tags = tag_slots(&self.id, &self.tags, self.tags_shown, gap, window, cx);
        let mono = self.mono;
        let Renaming { field, ring } = match &self.rename {
            Some(rename) => renaming(rename, &self.id, &self.title, window, cx),
            None => Renaming {
                field: None,
                ring: None,
            },
        };
        let editing = field.is_some();
        let mut row = row
            .child(
                div()
                    .when(!self.leading_wide, |d| d.w(px(16.)).justify_center())
                    .flex_none()
                    .flex()
                    .items_center()
                    .children(self.leading),
            )
            .child({
                let mut whole = self.title.clone();
                let title_id = ElementId::Name(format!("{}-title", self.id).into());
                let name = div()
                    .id(title_id.clone())
                    .medium()
                    .text_ellipsis()
                    .overflow_hidden()
                    .when(mono, |d| d.mono(13.).medium())
                    .child(match self.pieces {
                        Some(pieces) => {
                            let mut at = 0;
                            let marks: Vec<_> = pieces
                                .iter()
                                .filter_map(|(piece, hit)| {
                                    let range = at..at + piece.len();
                                    at = range.end;
                                    hit.then_some((
                                        range,
                                        HighlightStyle {
                                            color: Some(p.acc_ink()),
                                            font_weight: Some(FontWeight::SEMIBOLD),
                                            ..Default::default()
                                        },
                                    ))
                                })
                                .collect();
                            let text: String = pieces.into_iter().map(|(piece, _)| piece).collect();
                            whole = text.clone().into();
                            StyledText::new(text)
                                .with_highlights(marks)
                                .into_any_element()
                        }
                        None => self.title.clone().into_any_element(),
                    });
                // A title that is filled in or renamed after the row was drawn fades to the new one,
                // as a tree row's does.
                let fading = changed(&title_id, &whole, window, cx);
                crate::seen::note(&title_id, fading);
                let name = match field {
                    Some(field) => div()
                        .flex_1()
                        .min_w_0()
                        .medium()
                        .when(mono, |d| d.mono(13.).medium())
                        .child(field)
                        .into_any_element(),
                    None => {
                        let name = tipped_when_cut(name.opacity(fading), whole, window, cx);
                        match ring {
                            // The ring of a field just left fades out around the title.
                            Some(ring) => div()
                                .relative()
                                .min_w_0()
                                .child(ring)
                                .child(div().relative().child(name))
                                .into_any_element(),
                            None => name,
                        }
                    }
                };
                // The gap before a tag comes and goes with the tag, so each child carries its own.
                // A field has no baseline to sit on, and its ring goes past the line.
                let title = div()
                    .flex()
                    .map(|d| match editing {
                        true => d.items_center(),
                        false => d.items_baseline().overflow_hidden(),
                    })
                    .whitespace_nowrap()
                    .child(name)
                    .children(tags)
                    .when_some(self.detail, |d, detail| {
                        d.child(
                            div()
                                .id(ElementId::Name(format!("{}-detail", self.id).into()))
                                .ml(px(gap))
                                .mono(11.5)
                                .text_color(p.faint_over(chosen))
                                .says(detail.clone())
                                .child(detail)
                                .test_support(),
                        )
                    });
                let mono_line = self.mono_line;
                let line = self.line.map(|line| {
                    let said = div()
                        .id(ElementId::Name(format!("{}-line", self.id).into()))
                        .says(line.clone())
                        .text_in(FontRole::Ui, 12.5)
                        .when(mono_line, |d| d.mono(12.))
                        .text_color(p.mute)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(line.clone());
                    tipped_when_cut(said, line, window, cx)
                });
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(title)
                    .children(line)
                    .children(self.below)
            })
            .when_some(self.meta, |d, text| {
                d.child(
                    div()
                        .flex_none()
                        .mono(11.)
                        .text_color(p.faint_over(chosen))
                        .whitespace_nowrap()
                        .child(text),
                )
            })
            .when_some(self.trailing, |d, trailing| {
                d.child(div().flex_none().child(trailing))
            })
            .children(actions);
        row = renamed(
            row,
            self.rename,
            self.on_click,
            self.decorate.is_some(),
            window,
        );
        if let Some(decorate) = self.decorate {
            row = decorate(row);
        }
        match self.on_enter {
            Some(on_enter) => wire_with(row, state, false, move |hovered, cx| {
                if hovered {
                    on_enter(cx);
                }
            }),
            None => wire(row, state, false),
        }
        .test_support()
    }
}

/// A list of configured items in one card (repositories, skills, commands, tasks, setup steps):
/// each a [`ListRow`] with its "⋯", a line between two rows. An empty list is an
/// [`EmptyLine`](crate::EmptyLine), not an empty card.
#[derive(IntoElement)]
pub struct ListCard {
    id: ElementId,
    rows: Vec<(ListRow, Option<(ElementId, Placement)>)>,
    scrolling: Option<(ScrollHandle, Pixels)>,
}

impl ListCard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            rows: Vec::new(),
            scrolling: None,
        }
    }

    /// A list longer than `max_height` scrolls inside its card, which keeps its frame; `scroll`
    /// is the screen's, so that it keeps the place across renders and can take it back to the top.
    pub fn scrolling(mut self, scroll: &ScrollHandle, max_height: Pixels) -> Self {
        self.scrolling = Some((scroll.clone(), max_height));
        self
    }

    pub fn row(mut self, row: ListRow) -> Self {
        self.rows.push((row.in_card(), None));
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = ListRow>) -> Self {
        self.rows
            .extend(rows.into_iter().map(|row| (row.in_card(), None)));
        self
    }

    /// A row of a [`Listing`](crate::Listing): it unfolds when it arrives, folds away when it
    /// leaves and slides when it moves, the line above it going with it. `id` is its [`Item`]'s.
    pub fn item(mut self, id: impl Into<ElementId>, placement: Placement, row: ListRow) -> Self {
        self.rows
            .push((row.in_card(), Some((id.into(), placement))));
        self
    }
}

impl RenderOnce for ListCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let mut children: Vec<AnyElement> = Vec::new();
        let last = self.rows.len().saturating_sub(1);
        for (index, (mut row, item)) in self.rows.into_iter().enumerate() {
            row.corners = (index == 0, index == last);
            let line = (index > 0).then(|| div().flex_none().h(look().border).bg(p.line));
            let content = div().flex().flex_col().children(line).child(row);
            children.push(match item {
                Some((id, placement)) => Item::new(id, placement, content).into_any_element(),
                None => content.into_any_element(),
            });
        }
        let edge = card_line(&p);
        crate::seen::note_colour(&part(&self.id, "line"), edge);
        let frame = div()
            .id(self.id.clone())
            .role(Role::List)
            .surface(
                Surface::new(Round::Card.or(radius::CARD))
                    .fill(p.card)
                    .line(edge),
            )
            .overflow_hidden();
        match self.scrolling {
            Some((scroll, max_height)) => frame.child(
                div()
                    .id(ElementId::NamedChild(self.id.into(), "scroll".into()))
                    .flex()
                    .flex_col()
                    .max_h(max_height)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .children(children),
            ),
            None => frame.flex().flex_col().children(children),
        }
        .test_support()
    }
}
