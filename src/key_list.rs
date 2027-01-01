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
//! those in sight, and a few around, are built. They may be in [`groups`](KeyList::groups), each
//! under a heading that stays at the top while its rows pass under it, and be
//! [`tiles`](KeyList::tiles) instead of rows. From rows to tiles, and when the number of columns
//! changes, what is in sight stays in sight and glides to its new place over [`PANEL`], and what
//! comes fades in.
//!
//! Or they are a [`tree`](KeyList::tree), whose branches the right and left arrows unfold and fold:
//! what a branch holds unfolds and folds away over [`PANEL`], and what is under it slides. A tree
//! in tiles is one level: what a tile holds is in a band under its line, as smaller tiles, which
//! Space unfolds and folds.
//!
//! A field over the list moves it too, the keyboard staying in the field: the screen keeps a
//! [`ListKeys`], which the list takes ([`moved_by`](KeyList::moved_by)) and the field too
//! ([`SearchField::moves`](crate::SearchField::moves)). Up, Down, Page Up and Page Down then do in
//! the field what they do on the list, and the chosen row has its ring while the field has the
//! caret: the list's own handling of them, not a second one.
//!
//! Its parts, for a test: the list `<id>`, its [`ScrollArea`] `<id>-area`, the ring around the chosen
//! row `<id>-ring-<n>` and around the list `<id>-ring`, each drawn only while it shows, the heading
//! of a group `<id>-heading-<n>`, the band of the tile `<n>` of a tree in tiles `<id>-band-<n>` and
//! its notch `<id>-notch-<n>`; how far a row of a long list has faded in is `<id>-in-<n>`, for
//! [`seen`](crate::seen).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Div, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement,
    Modifiers, ParentElement, PathBuilder, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    Stateful, StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, div, point, px,
    size,
};

use crate::a11y::Says as _;
use crate::bands::{Grid, NOTCH, Opened, PAD, Sizes};
use crate::branches::{Branches, InTree, Node, Rows, Strips, TreeNode, What, placed};
use crate::cut::tipped_when_cut;
use crate::ids::part;
use crate::interact::{fade, focus_ring};
use crate::listing::{Item, Placement};
use crate::look::{Shaped as _, Surface};
use crate::motion::{HOVER, Motion, PANEL};
use crate::plan::{Plan, Tiles};
use crate::scroll_area::ScrollArea;
use crate::seen;
use crate::space;
use crate::theme::{palette, radius};
use crate::through::Through;
use crate::tokens::{Round, apart};
use crate::typography::{FontRole, Type as _, room};

type OnChoose = Rc<dyn Fn(usize, Modifiers, &mut Window, &mut App) + 'static>;
/// Told a branch, and whether it is to unfold.
type OnFold = Rc<dyn Fn(usize, bool, &mut Window, &mut App) + 'static>;
/// What a key, with those held, does to the choice of a list.
type Step = dyn Fn(&str, Modifiers, &mut Window, &mut App);
type OnRename = Box<dyn Fn(usize, &mut Window, &mut App) + 'static>;
type BuildRow = Box<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;
type BuildHeading = Box<dyn Fn(usize, &mut Window, &mut App) -> GroupHeading>;

/// How tall the heading of a group is.
const HEADING: Pixels = px(32.);
/// How tall the heading of a band is.
const BAND_HEADING: Pixels = px(22.);
/// How wide and how tall the notch of a band is.
const NOTCH_WIDE: Pixels = px(14.);
const NOTCH_TALL: Pixels = px(7.);

/// How many lines out of sight are built on each side of a long list's view: the one a key moves to
/// is there already, and its ring fades in.
const AROUND: usize = 2;

/// What a field over a [`KeyList`] moves it with, the keyboard staying in the field. The screen
/// keeps one, as it keeps the list's scroll, and gives it to both on every frame:
/// [`KeyList::moved_by`] and [`SearchField::moves`](crate::SearchField::moves).
#[derive(Clone, Default)]
pub struct ListKeys(Rc<RefCell<Joined>>);

type OnOpen = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Default)]
struct Joined {
    /// The keys of the list last drawn, which are gone with it.
    list: Option<Weak<Step>>,
    field: Option<FocusHandle>,
}

impl ListKeys {
    pub fn new() -> Self {
        Self::default()
    }

    /// The field drawn with it, which `focus` is on.
    pub(crate) fn field(&self, focus: FocusHandle) {
        self.0.borrow_mut().field = Some(focus);
    }

    /// Whether the caret is in that field.
    fn typing(&self, window: &Window) -> bool {
        let joined = self.0.borrow();
        joined
            .field
            .as_ref()
            .is_some_and(|field| field.is_focused(window))
    }

    /// `key`, pressed in the field: the list does with it what it does with its own, and keeps it.
    /// With no list to move, it goes on to what the field does with it.
    pub(crate) fn press(&self, key: &str, window: &mut Window, cx: &mut App) {
        let step = self.0.borrow().list.as_ref().and_then(Weak::upgrade);
        if let Some(step) = step {
            step(key, Modifiers::none(), window, cx);
        }
    }
}

/// A list whose chosen row the keys move. Build it on every frame.
#[derive(IntoElement)]
pub struct KeyList {
    id: ElementId,
    label: SharedString,
    scroll: ScrollHandle,
    max_height: Option<Pixels>,
    focus: Option<FocusHandle>,
    keys: Option<ListKeys>,
    chosen: Option<usize>,
    rows: Vec<(Child, AnyElement)>,
    uniform: Option<Uniform>,
    tiles: Option<Tiles>,
    groups: Option<Groups>,
    tree: Option<Tree>,
    /// The least width and the height of the tiles of a band.
    band: Option<(Pixels, Pixels)>,
    band_heading: Option<BuildRow>,
    on_choose: Option<OnChoose>,
    on_open: Option<OnOpen>,
    on_rename: Option<OnRename>,
    /// Whether the application is told of the keys pressed with Shift or Ctrl.
    modified: bool,
}

/// The rows of a long list.
pub(crate) struct Uniform {
    pub(crate) count: usize,
    pub(crate) height: Pixels,
    pub(crate) key: Box<dyn Fn(usize) -> ElementId>,
    row: BuildRow,
}

/// What makes a tree of the rows of a long list.
struct Tree {
    node: Rc<Node>,
    on_fold: OnFold,
}

/// The groups of a long list.
struct Groups {
    surface: Hsla,
    sizes: Vec<usize>,
    heading: BuildHeading,
}

/// The heading of a group of a [`KeyList`]: its name, how many it holds, which the list says, and
/// what stands at its end.
pub struct GroupHeading {
    name: SharedString,
    trailing: Option<AnyElement>,
}

impl GroupHeading {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            trailing: None,
        }
    }

    /// What stands at its end: a button, a total.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    /// Drawn on `surface`, which hides the rows that pass under it.
    fn draw(
        self,
        id: ElementId,
        count: usize,
        surface: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let name = div()
            .id(part(&id, "name"))
            .named(Role::Heading, self.name.clone())
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .ui_text()
            .text_in(FontRole::Ui, 12.5)
            .semibold()
            .child(self.name.clone());
        let name = tipped_when_cut(name, self.name, window, cx);
        let p = palette(cx);
        let count = SharedString::from(count.to_string());
        div()
            .id(id.clone())
            // A row under it takes neither its hover nor its click.
            .block_mouse_except_scroll()
            .px(space::step(space::SM))
            .bg(surface)
            .text_color(p.text)
            .flex()
            .items_center()
            .gap(space::step(space::SM))
            .child(name)
            .child(
                div()
                    .id(part(&id, "count"))
                    .says(count.clone())
                    .flex_none()
                    .mono(11.)
                    .text_color(p.faint)
                    .child(count)
                    .test_support(),
            )
            .child(div().flex_1())
            .children(self.trailing.map(|end| div().flex_none().child(end)))
    }
}

impl KeyList {
    /// The list `id`, named `label` to a screen reader, at most `max_height` tall and scrolled by
    /// `scroll`, which the screen keeps. With `None` it is as tall as what it is in, which has a
    /// height of its own.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        scroll: &ScrollHandle,
        max_height: impl Into<Option<Pixels>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            scroll: scroll.clone(),
            max_height: max_height.into(),
            focus: None,
            keys: None,
            chosen: None,
            rows: Vec::new(),
            uniform: None,
            tiles: None,
            groups: None,
            tree: None,
            band: None,
            band_heading: None,
            on_choose: None,
            on_open: None,
            on_rename: None,
            modified: false,
        }
    }

    /// The list is what `focus` is on: the screen puts the keyboard on it with it.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// The list is also moved from the field that takes `keys`
    /// ([`SearchField::moves`](crate::SearchField::moves)): Up, Down, Page Up and Page Down there
    /// ask for a row as they do here, while Left, Right, Home and End stay the text's.
    pub fn moved_by(mut self, keys: &ListKeys) -> Self {
        self.keys = Some(keys.clone());
        self
    }

    /// The chosen row, counted from 0 among those that are not leaving.
    pub fn chosen(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }

    /// Called with the row a key asks for, when it is not the chosen one.
    pub fn on_choose(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(move |n, _, window, cx| f(n, window, cx)));
        self.modified = false;
        self
    }

    /// [`on_choose`](Self::on_choose) for a list where several rows may be chosen: it is also told
    /// of the keys pressed with Shift or Ctrl (Cmd on a Mac), with those that are held, and of a
    /// key that stays on the row it is on. The application says which rows are chosen, each drawn
    /// so by itself; [`chosen`](Self::chosen) is the one the keys are on, which has the ring. A
    /// click is the row's own, whose event says the same keys.
    pub fn on_choose_with(
        mut self,
        f: impl Fn(usize, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Rc::new(f));
        self.modified = true;
        self
    }

    /// Called with the chosen row when Enter is pressed on the list, or in the field that moves it
    /// ([`moved_by`](Self::moved_by)): the arrows go through a list of results, Enter goes to one. It
    /// needs an [`on_choose`](Self::on_choose).
    pub fn on_open(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Called with the chosen row when F2 asks to rename it: give that row a
    /// [`Rename`](crate::Rename) that is editing.
    pub fn on_rename(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_rename = Some(Box::new(f));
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
            .push((Child::Item(id.into(), placement), row.into_any_element()));
        self
    }

    /// A heading among the rows given one by one: it scrolls with them, and is none of them. The keys
    /// go over it and nothing counts it.
    pub fn heading(mut self, heading: impl IntoElement) -> Self {
        self.rows.push((Child::Heading, heading.into_any_element()));
        self
    }

    /// The rows of a long list, in place of children: `count` of them, each `height` tall, `row`
    /// building the one at an index. It is called for those in sight and a few around, never for
    /// the others.
    ///
    /// `key` says which row is at an index: the same key for the same row wherever it goes. By it
    /// the list keeps its place when rows come or go above: what is in sight stays where it is, the
    /// chosen row first, and a chosen row that only changed index is not brought into sight again.
    /// When the row that holds the place leaves, the nearest one that was in sight takes over:
    /// one after it comes where it was, one before it stays where it was.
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

    /// The rows of a long list as tiles: as many columns as fit, each `least` wide or more and all
    /// as wide, `gap` between them and between the lines, the height being
    /// [`uniform_rows`](Self::uniform_rows)'s. The left and right arrows move by one, up and down
    /// keep the column.
    ///
    /// Give it or not from one frame to the next to go from tiles to rows, with the same keys: the
    /// chosen row, or the first in sight, stays in sight at about the same height. The width is
    /// the one the last layout measured.
    pub fn tiles(mut self, least: Pixels, gap: Pixels) -> Self {
        self.tiles = Some(Tiles { least, gap });
        self
    }

    /// The rows of a long list in groups, one after the other: `sizes` says how many rows each
    /// holds, all of them together the rows there are, and `heading` what the one at an index is
    /// called, for those in sight. The heading of the group at the top stays there until the next
    /// one pushes it away; `surface` is the opaque colour the list is drawn on, which hides what
    /// passes under it. The keys go from row to row, over the headings.
    pub fn groups(
        mut self,
        surface: Hsla,
        sizes: impl IntoIterator<Item = usize>,
        heading: impl Fn(usize, &mut Window, &mut App) -> GroupHeading + 'static,
    ) -> Self {
        self.groups = Some(Groups {
            surface,
            sizes: sizes.into_iter().collect(),
            heading: Box::new(heading),
        });
        self
    }

    /// The rows of a long list as a tree: `node` says what the one at an index is. The rows are
    /// those that are unfolded, in order, each branch followed by what it holds. The application
    /// keeps what is folded; `on_fold` is told the row to unfold (`true`) or to fold, by a key, the
    /// chevron of a [`TreeRow`](crate::TreeRow) or a screen reader.
    ///
    /// Right unfolds a folded row, then goes to its first child; Left folds an unfolded one, then
    /// goes to its parent. What a branch holds unfolds and folds over [`PANEL`], also when the
    /// application does it by itself, and what is under it slides. When the chosen row went with a
    /// branch that was folded, [`chosen`](Self::chosen) is `None` and the list asks for that branch,
    /// as a key would: the keys are never on a row that is not there.
    ///
    /// The rows that fold away are drawn by the closures given before they went: `row`, `key` and
    /// `node` hold what they show (a shared list) and never look it up elsewhere by its index.
    ///
    /// A [`TreeRow`](crate::TreeRow) in it is told its level, whether it is unfolded, its place
    /// among its siblings and what its chevron does. It needs [`uniform_rows`](Self::uniform_rows);
    /// [`groups`](Self::groups) are then left out.
    ///
    /// With [`tiles`](Self::tiles), it is one level, from the same rows: those of the first level
    /// are the tiles, and what one holds, deeper rows included, is in a band as wide as the list,
    /// under the line of that tile, with a notch at it: smaller tiles ([`band`](Self::band)), on
    /// as many lines as they need, under a heading if [`band_heading`](Self::band_heading) gives
    /// one. Several bands under one line follow each other in the order of their tiles. The arrows
    /// go from tile to tile as they are seen, into a band and out of it; Space unfolds and folds a
    /// tile, and folds the band a small tile is in. A band unfolds and folds over [`PANEL`], what
    /// is under it slides, and what is looked at stays in place. The application draws each tile
    /// in a [`TreeTile`](crate::TreeTile), which a screen reader is told of as of a row.
    pub fn tree(
        mut self,
        node: impl Fn(usize) -> TreeNode + 'static,
        on_fold: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.tree = Some(Tree {
            node: Rc::new(node),
            on_fold: Rc::new(on_fold),
        });
        self
    }

    /// The tiles of a band of a [`tree`](Self::tree) in tiles: as many columns as fit, each `least`
    /// wide or more, `height` tall. Without it, they are as the other tiles.
    pub fn band(mut self, least: Pixels, height: Pixels) -> Self {
        self.band = Some((least, height));
        self
    }

    /// What stands at the top of the band of a tile, built from its row: a name, a count.
    pub fn band_heading<E: IntoElement>(
        mut self,
        heading: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.band_heading = Some(Box::new(move |n, window, cx| {
            heading(n, window, cx).into_any_element()
        }));
        self
    }
}

impl ParentElement for KeyList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows
            .extend(elements.into_iter().map(|row| (Child::Row, row)));
    }
}

/// What the list remembers between frames: where its chosen row is being brought into sight.
struct Kept {
    focus: FocusHandle,
    /// The key of the chosen row last brought into sight, or on its way.
    chosen: Option<ElementId>,
    /// The row of a long list that stays where it is when others come or go above it.
    anchor: Option<Anchor>,
    running: bool,
    motion: Motion,
    from: Pixels,
    /// Where it last put the column: anywhere else, the user scrolled.
    at: Pixels,
    to: Option<Pixels>,
    /// The frames drawn: the first ones follow a layout from before the row.
    frames: usize,
    /// The columns of a long list and the height of its rows: with others, the rows glide.
    shape: Option<(usize, Pixels)>,
    glide: Motion,
    /// Where what glides comes from, down the column.
    old: Places,
    /// Where the rows and the headings were last drawn, from the top of the view.
    drawn: Places,
    /// The column up and down keep, past a line too short for it, and the row they left the
    /// choice on.
    column: Option<(usize, usize)>,
    /// What [`ListKeys`] reaches, kept as long as the list is drawn.
    step: Option<Rc<Step>>,
    /// The branches of a tree, on their way or not.
    branches: Option<Branches>,
    /// The bands of a tree in tiles, on their way or not.
    opened: Option<Opened>,
    /// Where across up and down keep to in a tree in tiles, and the row they left the choice on.
    across: Option<(usize, Pixels)>,
}

type Places = HashMap<ElementId, Bounds<Pixels>>;

struct Anchor {
    key: ElementId,
    /// The index and the top it had.
    row: usize,
    top: Pixels,
    /// The other rows that were in sight, the first to take over when it leaves first, each with
    /// the top it then holds the place from.
    others: Vec<(ElementId, Pixels)>,
}

impl Anchor {
    /// The index now of the row that holds the place and the top it holds it from: the anchor's
    /// own, or, when it is gone, the first of the others still there. `None` when all are gone.
    fn now(&self, rows: &Uniform) -> Option<(usize, Pixels)> {
        if self.row < rows.count && (rows.key)(self.row) == self.key {
            return Some((self.row, self.top));
        }
        let ranks: HashMap<&ElementId, usize> = self
            .others
            .iter()
            .enumerate()
            .map(|(rank, (key, _))| (key, rank))
            .collect();
        let mut best: Option<(usize, usize)> = None;
        for n in 0..rows.count {
            let key = (rows.key)(n);
            if key == self.key {
                return Some((n, self.top));
            }
            if let Some(&rank) = ranks.get(&key)
                && best.is_none_or(|(least, _)| rank < least)
            {
                best = Some((rank, n));
            }
        }
        best.map(|(rank, n)| (n, self.others[rank].1))
    }
}

impl Kept {
    /// Moves the scroll with the row that holds the place of a long list, when rows came or went
    /// above it or when they are in other lines, and starts the glide to those.
    fn hold(
        &mut self,
        rows: &Uniform,
        lines: &Lines,
        scroll: &ScrollHandle,
        now: Instant,
        reduce: bool,
    ) {
        let Lines::Planned(plan) = lines else {
            return;
        };
        let shape = (plan.columns, plan.height);
        let turned = self.shape.replace(shape).is_some_and(|was| was != shape);
        let was = scroll.offset();
        let mut to = was.y;
        self.anchor = self.anchor.take().and_then(|anchor| {
            let (row, from) = anchor.now(rows)?;
            let line = plan.line(row);
            let by = plan.top(line) - from;
            if by != px(0.) {
                to = (to - by).min(px(0.));
            }
            if turned {
                to = in_sight(scroll, lines, line, to).unwrap_or(to);
            }
            Some(Anchor { row, ..anchor })
        });
        let by = to - was.y;
        if by != px(0.) {
            scroll.set_offset(point(was.x, to));
            self.from = (self.from + by).min(px(0.));
            self.at = (self.at + by).min(px(0.));
        }
        if turned {
            self.column = None;
            self.glide.play(0., 1., Duration::ZERO, PANEL, now, reduce);
            self.old = std::mem::take(&mut self.drawn);
        }
        // What is drawn is said from the top of the view, what glides down the column.
        let by = if turned { to } else { by };
        for place in self.old.values_mut() {
            place.origin.y -= by;
        }
    }

    /// [`hold`](Self::hold) for a tree, whose branches start on their way. Returns the one folded
    /// over the chosen row.
    fn unfold(
        &mut self,
        rows: Rows,
        scroll: &ScrollHandle,
        tall: Pixels,
        now: Instant,
        reduce: bool,
    ) -> Option<usize> {
        let was = scroll.offset();
        let branches = self.branches.get_or_insert_default();
        let turned = branches.update(rows, was.y, tall, now, reduce);
        if turned.by != px(0.) {
            let to = (was.y - turned.by).min(px(0.));
            scroll.set_offset(point(was.x, to));
            self.from = (self.from + to - was.y).min(px(0.));
            self.at = (self.at + to - was.y).min(px(0.));
        }
        turned.over_chosen
    }
}

/// What a child given to the list is.
enum Child {
    Row,
    /// A row of a [`Listing`](crate::Listing).
    Item(ElementId, Placement),
    Heading,
}

impl Child {
    /// Whether it is one of the rows the keys go to.
    fn is_row(&self) -> bool {
        match self {
            Self::Row => true,
            Self::Item(_, placement) => !placement.is_gone(),
            Self::Heading => false,
        }
    }
}

/// Where the rows that stay are down the column, line by line.
enum Lines {
    /// As the last layout measured them, one row to a line: the children of the column they are.
    Measured(Vec<usize>),
    /// Computed, those of a long list.
    Planned(Plan),
    /// Those of a tree, the branches on their way included.
    Tree(Strips),
    /// Those of a tree in tiles, its bands on their way included.
    Grid(Grid),
}

impl Lines {
    /// How many rows there are.
    fn rows(&self) -> usize {
        match self {
            Self::Measured(slots) => slots.len(),
            Self::Planned(plan) => plan.count,
            Self::Tree(strips) => strips.count,
            Self::Grid(grid) => grid.count,
        }
    }

    fn count(&self) -> usize {
        match self {
            Self::Measured(slots) => slots.len(),
            Self::Planned(plan) => plan.lines,
            Self::Tree(strips) => strips.count,
            Self::Grid(grid) => grid.lines(),
        }
    }

    /// The line and the column of `row`.
    fn of(&self, row: usize) -> (usize, usize) {
        match self {
            Self::Measured(_) | Self::Tree(_) => (row, 0),
            Self::Planned(plan) => (plan.line(row), plan.column(row)),
            Self::Grid(grid) => grid.of(row),
        }
    }

    /// The row in `column` of `line`.
    fn row(&self, line: usize, column: usize) -> usize {
        match self {
            Self::Measured(_) | Self::Tree(_) => line,
            Self::Planned(plan) => plan.item(line, column),
            Self::Grid(grid) => grid.row(line, column),
        }
    }

    /// The top and the bottom of `line`, from the top of the column.
    fn span(&self, scroll: &ScrollHandle, line: usize) -> Option<(Pixels, Pixels)> {
        match self {
            Self::Measured(slots) => {
                let row = scroll.bounds_for_item(slots[line])?;
                let top = scroll.bounds().top();
                Some((row.top() - top, row.bottom() - top))
            }
            Self::Planned(plan) => {
                let top = plan.top(line);
                Some((top, top + plan.height))
            }
            Self::Tree(strips) => {
                let top = strips.top(line);
                Some((top, top + strips.height))
            }
            Self::Grid(grid) => Some(grid.span(line)),
        }
    }

    /// What the heading that stays at the top hides of the view.
    fn heading(&self) -> Pixels {
        match self {
            Self::Measured(_) | Self::Tree(_) | Self::Grid(_) => px(0.),
            Self::Planned(plan) => plan.heading,
        }
    }

    /// How far the column scrolls.
    fn room(&self, scroll: &ScrollHandle) -> Pixels {
        let room = match self {
            Self::Measured(_) => scroll.max_offset().y,
            Self::Planned(plan) => plan.length - scroll.bounds().size.height,
            Self::Tree(strips) => strips.length - scroll.bounds().size.height,
            Self::Grid(grid) => grid.length - scroll.bounds().size.height,
        };
        room.max(px(0.))
    }
}

/// The offset that shows `line`, the closest to `from`.
fn in_sight(scroll: &ScrollHandle, lines: &Lines, line: usize, from: Pixels) -> Option<Pixels> {
    let (top, bottom) = lines.span(scroll, line)?;
    let view = scroll.bounds().size.height;
    if view <= px(0.) {
        return None;
    }
    // One taller than the view shows its start.
    let to = from.min(view - bottom).max(lines.heading() - top);
    Some(to.clamp(-lines.room(scroll), px(0.)))
}

/// The line a page before (`back`) or after `from`: the farthest still within one view of it, and
/// one at least.
fn page(scroll: &ScrollHandle, lines: &Lines, from: usize, back: bool) -> usize {
    let view = scroll.bounds().size.height - lines.heading();
    let Some(here) = lines.span(scroll, from) else {
        return from;
    };
    let mut to = from;
    loop {
        let next = match back {
            true if to > 0 => to - 1,
            false if to + 1 < lines.count() => to + 1,
            _ => return to,
        };
        let Some(there) = lines.span(scroll, next) else {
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

/// How far `t` is on the way from one place to another.
fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let mix = |from: Pixels, to: Pixels| from + (to - from) * t;
    Bounds::new(
        point(
            mix(from.origin.x, to.origin.x),
            mix(from.origin.y, to.origin.y),
        ),
        size(
            mix(from.size.width, to.size.width),
            mix(from.size.height, to.size.height),
        ),
    )
}

impl RenderOnce for KeyList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let uniform = self.uniform.map(Rc::new);
        let tree = self.tree.filter(|_| uniform.is_some());
        let groups = self.groups.filter(|_| tree.is_none());
        let tiles = self.tiles;
        let tiled = tiles.is_some();
        // A tree in tiles: one level, what a tile holds in a band under its line.
        let banded = tree.is_some() && tiled;
        // How wide the last layout made the list: one never laid out has no columns yet, and builds
        // no tile.
        let measured = self.scroll.bounds().size;
        let width = measured.width;
        let known = !tiled || width > px(0.);
        // The view is never taller, whatever the last layout made of it.
        let fills = self.max_height.is_none();
        let most = self.max_height.unwrap_or(match measured.height {
            height if height > px(0.) => height,
            _ => Pixels::MAX,
        });
        let tall = most.min(window.viewport_size().height);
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
            shape: None,
            glide: Motion::settled(1.),
            old: Places::new(),
            drawn: Places::new(),
            column: None,
            step: None,
            branches: None,
            opened: None,
            across: None,
        });
        let scroll = self.scroll;
        // What the rows are in the tree, and where they are in it.
        let nodes = uniform
            .as_ref()
            .zip(tree.as_ref())
            .map(|(rows, tree)| Rows {
                uniform: rows.clone(),
                node: tree.node.clone(),
            });
        let band_heading = self.band_heading;
        let sizes = tiles
            .filter(|_| banded && known)
            .zip(uniform.as_ref())
            .map(|(tiles, rows)| {
                let heading = match band_heading.is_some() {
                    true => room(BAND_HEADING, FontRole::Ui, 11.5),
                    false => px(0.),
                };
                Sizes::new(width, tiles, rows.height, self.band, heading)
            });
        let (strips, grid, folded) = kept.update(cx, |kept, _| match (&nodes, sizes) {
            (Some(nodes), Some(sizes)) => {
                kept.anchor = None;
                kept.branches = None;
                // From lines to tiles, the chosen row is brought into sight again.
                if kept.opened.is_none() {
                    kept.chosen = None;
                }
                let was = scroll.offset();
                let opened = kept.opened.get_or_insert_default();
                let moved = opened.update(nodes.clone(), sizes, was.y, tall, now, reduce);
                if moved.by != px(0.) {
                    let to = (was.y - moved.by).min(px(0.));
                    scroll.set_offset(point(was.x, to));
                    kept.from = (kept.from + to - was.y).min(px(0.));
                    kept.at = (kept.at + to - was.y).min(px(0.));
                }
                if moved.turned {
                    // What is in sight glides to its new place, down the column.
                    (kept.column, kept.across) = (None, None);
                    kept.glide.play(0., 1., Duration::ZERO, PANEL, now, reduce);
                    kept.old = std::mem::take(&mut kept.drawn);
                    let to = scroll.offset().y;
                    for place in kept.old.values_mut() {
                        place.origin.y -= to;
                    }
                }
                let grid = kept.opened.as_ref().and_then(|opened| opened.grid(now));
                (None, grid, moved.over_chosen)
            }
            // Not measured yet: nothing is built.
            (Some(_), None) if banded => (None, None, None),
            (Some(nodes), None) => {
                kept.anchor = None;
                if kept.opened.take().is_some() {
                    kept.chosen = None;
                }
                let folded = kept.unfold(nodes.clone(), &scroll, tall, now, reduce);
                let strips = kept.branches.as_ref().map(|tree| tree.strips(now));
                (strips, None, folded)
            }
            (None, _) => {
                (kept.branches, kept.opened) = (None, None);
                (None, None, None)
            }
        });
        let lines = match (&uniform, strips, grid) {
            (_, Some(strips), _) => Lines::Tree(strips),
            (_, None, Some(grid)) => Lines::Grid(grid),
            (Some(rows), None, None) => {
                let heading = room(HEADING, FontRole::Ui, 12.5);
                let groups = groups
                    .as_ref()
                    .map(|groups| (heading, groups.sizes.as_slice()));
                Lines::Planned(Plan::new(rows.count, rows.height, width, tiles, groups))
            }
            (None, None, None) => Lines::Measured(
                self.rows
                    .iter()
                    .enumerate()
                    .filter(|(_, (child, _))| child.is_row())
                    .map(|(slot, _)| slot)
                    .collect(),
            ),
        };
        let plan = match &lines {
            Lines::Planned(plan) => Some(plan),
            _ => None,
        };
        let long = uniform.as_ref().zip(plan);
        let strips = match &lines {
            Lines::Tree(strips) => Some(strips),
            _ => None,
        };
        let key = |n: usize| match &uniform {
            Some(rows) => (rows.key)(n),
            None => n.into(),
        };
        let count = lines.rows();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        // The branch folded over the chosen row takes the choice, which the application is asked for.
        let folded = folded.filter(|_| chosen.is_none());
        if let Some((branch, on_choose)) = folded.zip(self.on_choose.clone()) {
            window.defer(cx, move |window, cx| {
                on_choose(branch, Modifiers::none(), window, cx)
            });
        }
        let chosen = chosen.or(folded);
        let again = kept.update(cx, |kept, _| {
            if let Some(rows) = uniform.as_ref().filter(|_| known) {
                kept.hold(rows, &lines, &scroll, now, reduce);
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
            let to = in_sight(&scroll, &lines, lines.of(chosen).0, here);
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
        if let Some(plan) = plan {
            // What the heading at the top hides is not in sight.
            let clear = plan.heading - here;
            let seen = |row: &usize| {
                let top = plan.top(plan.line(*row));
                top + here < tall && top + plan.height > clear
            };
            let first = (here < px(-1.))
                .then(|| plan.line_at(clear))
                .filter(|line| *line < plan.lines);
            kept.update(cx, |kept, _| {
                // The same one while it is in the first line: from tiles to rows and back, the
                // list comes back to where it was.
                let held = kept.anchor.take().map(|anchor| anchor.row);
                let held = held.filter(|row| *row < count && first == Some(plan.line(*row)));
                let row = chosen
                    .filter(seen)
                    .or(held)
                    .or(first.map(|line| plan.item(line, 0)));
                kept.anchor = row.filter(|_| known).map(|row| {
                    let top = plan.top(plan.line(row));
                    // Those in sight, from where the layout will have them.
                    let from = (-here).min(plan.length - tall).max(px(0.));
                    let clear = from + plan.heading;
                    let shown = plan
                        .items_of(plan.lines_in(clear, from + tall))
                        .filter(|n| plan.top(plan.line(*n)) + plan.height > clear);
                    // Those after it come where it was, those before it stay where they are.
                    let after = shown.clone().filter(|n| *n > row);
                    let before = shown.filter(|n| *n < row).rev();
                    let others = after
                        .map(|n| (key(n), top))
                        .chain(before.map(|n| (key(n), plan.top(plan.line(n)))))
                        .collect();
                    Anchor {
                        key: key(row),
                        row,
                        top,
                        others,
                    }
                });
            });
        }
        let focus = self.focus.unwrap_or_else(|| kept.read(cx).focus.clone());
        let focus = focus.tab_stop(count > 0);
        let (ring, ink) = focus_ring(&self.id, &focus, window, cx);
        let around = |id: ElementId, alpha: f32| {
            (alpha > 0.).then(|| {
                div()
                    .id(id)
                    .absolute()
                    .inset_0()
                    .surface(
                        Surface::new(Round::Control.or(radius::LIST_ROW)).ring(ink.opacity(alpha)),
                    )
                    .test_support()
            })
        };
        // Keys that come from a field move the chosen row, which is marked however the caret got
        // there, as the option a searched select is on.
        let typing =
            self.on_choose.is_some() && self.keys.as_ref().is_some_and(|keys| keys.typing(window));
        let from_field = fade(part(&self.id, "field-ring"), typing, HOVER, window, cx);
        let on_row = ring.max(from_field);
        // A row that stays, with the ring when it is the chosen one.
        let framed = |n: Option<usize>, row: AnyElement, window: &mut Window, cx: &mut App| {
            let mark = n.and_then(|n| {
                let id = part(&self.id, &format!("ring-{n}"));
                // The ring goes with the row, whose index may change.
                let state = part(&self.id, &format!("chosen-{}", key(n)));
                let on = fade(state, chosen == Some(n), HOVER, window, cx);
                seen::note(&id, on_row * on);
                around(id, on_row * on)
            });
            div()
                .relative()
                .flex_none()
                .w_full()
                .child(row)
                .children(mark)
        };
        let grid = match &lines {
            Lines::Grid(grid) => Some(grid),
            _ => None,
        };
        let rows: Vec<AnyElement> = if let Some((grid, nodes)) = grid.zip(nodes.as_ref()) {
            let (glide, old) =
                kept.update(cx, |kept, _| (kept.glide, std::mem::take(&mut kept.old)));
            let gliding = glide.is_running(now);
            // The layout brings back an offset past the end.
            let top = (-here).min(grid.length - tall).max(px(0.));
            let around = grid.sizes.height * AROUND;
            let (top, bottom) = (top - around, top + tall + around);
            let moving = kept.update(cx, |kept, _| {
                let opened = kept.opened.get_or_insert_default();
                opened.drew(chosen);
                opened.is_moving(now)
            });
            if moving || gliding {
                window.request_animation_frame();
            }
            // Only a client is told them, and all the rows are gone through for it.
            let sets = window.is_a11y_active().then(|| nodes.sets());
            let on_fold = tree.as_ref().map(|tree| tree.on_fold.clone());
            let view = (-here).min(grid.length - tall).max(px(0.));
            let mut drawn = Places::new();
            // Where the tiles of the bands are drawn, which their notches point at.
            let mut tiles_at: HashMap<usize, Bounds<Pixels>> = HashMap::new();
            let mut parts = Vec::new();
            for tile in grid.drawn(top, bottom) {
                let (rows, n, given) = match &tile.what {
                    What::Row(n) => (nodes, *n, true),
                    What::Gone(rows, n) => (rows, *n, false),
                };
                // What was in sight glides to its new place, the others fade in.
                let to = tile.place;
                let key = rows.key(n);
                let from = old.get(&key).filter(|_| gliding);
                let at = from.map_or(to, |from| between(*from, to, glide.value(now)));
                let shown = tile.shown
                    * match from {
                        None if gliding => glide.value(now),
                        _ => 1.,
                    };
                if given {
                    let mut seen = at;
                    seen.origin.y -= view;
                    drawn.insert(key, seen);
                    tiles_at.insert(n, at);
                }
                let node = (rows.node)(n);
                let on_fold = on_fold.clone().filter(|_| given);
                let place = InTree {
                    node,
                    set: sets.as_ref().filter(|_| given).map(|sets| sets[n]),
                    turn: Rc::new(move |window: &mut Window, cx: &mut App| {
                        if let Some((on_fold, unfolded)) = on_fold.as_ref().zip(node.unfolded) {
                            on_fold(n, !unfolded, window, cx);
                        }
                    }),
                };
                let row = placed((rows.uniform.row)(n, window, cx), place);
                let row = match given {
                    true => {
                        seen::note(&part(&self.id, &format!("in-{n}")), shown);
                        framed(Some(n), row, window, cx)
                    }
                    // It answers no more, under what takes the pointer.
                    false => framed(None, row, window, cx)
                        .child(div().absolute().inset_0().block_mouse_except_scroll()),
                };
                let height = tile.height.min(at.size.height);
                let cell = div()
                    .absolute()
                    .left(at.origin.x)
                    .top(at.origin.y)
                    .w(at.size.width)
                    .h(height)
                    .when(height < at.size.height || shown < 1., |cell| {
                        cell.overflow_hidden().opacity(shown)
                    })
                    .child(row.h(at.size.height));
                parts.push(cell.into_any_element());
            }
            let p = palette(cx);
            let mut frames = Vec::new();
            for band in grid.bands_in(top, bottom) {
                let tall = band.frame.min(band.height - NOTCH);
                if tall <= px(0.) {
                    continue;
                }
                let heading = band_heading.as_ref().map(|heading| {
                    div()
                        .absolute()
                        .top(PAD)
                        .left(PAD)
                        .right(PAD)
                        .h(grid.sizes.heading)
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .text_color(p.faint)
                        .text_in(FontRole::Ui, 11.5)
                        .child(heading(band.row, window, cx))
                });
                let frame = div()
                    .id(part(&self.id, &format!("band-{}", band.row)))
                    .absolute()
                    .left_0()
                    .top(band.top + NOTCH)
                    .w(grid.sizes.width)
                    .h(tall)
                    .overflow_hidden()
                    .opacity(band.shown)
                    .surface(
                        Surface::new(Round::Card.or(radius::CARD))
                            .fill(p.card)
                            .line(p.line),
                    )
                    .children(heading)
                    .test_support();
                // At the middle of its tile, wherever that is on its way.
                let x = tiles_at
                    .get(&band.row)
                    .map_or_else(|| grid.place(band.row).center().x, |at| at.center().x);
                let (fill, line) = (p.card, p.line);
                let notch = canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let at = |x: f32, y: f32| {
                            point(bounds.origin.x + px(x), bounds.origin.y + px(y))
                        };
                        let (wide, high) = (f32::from(NOTCH_WIDE), f32::from(NOTCH_TALL));
                        // Over the line of the frame, which it opens.
                        let mut inside = PathBuilder::fill();
                        inside.move_to(at(0., high));
                        inside.line_to(at(wide / 2., 0.));
                        inside.line_to(at(wide, high));
                        inside.close();
                        if let Ok(path) = inside.build() {
                            window.paint_path(path, fill);
                        }
                        let mut edge = PathBuilder::stroke(px(1.));
                        edge.move_to(at(0., high - 1.));
                        edge.line_to(at(wide / 2., 0.5));
                        edge.line_to(at(wide, high - 1.));
                        if let Ok(path) = edge.build() {
                            window.paint_path(path, line);
                        }
                    },
                )
                .size_full();
                let notch = div()
                    .id(part(&self.id, &format!("notch-{}", band.row)))
                    .absolute()
                    .left(x - NOTCH_WIDE / 2.)
                    .top(band.top + NOTCH - NOTCH_TALL + px(1.))
                    .w(NOTCH_WIDE)
                    .h(NOTCH_TALL)
                    .opacity(band.shown)
                    .child(notch)
                    .test_support();
                frames.push(frame.into_any_element());
                frames.push(notch.into_any_element());
            }
            kept.update(cx, |kept, _| {
                kept.drawn = drawn;
                if gliding {
                    kept.old = old;
                }
            });
            let column = div()
                .relative()
                .flex_none()
                .w_full()
                .h(grid.length)
                .children(frames)
                .children(parts);
            vec![column.into_any_element()]
        } else {
            match (long, nodes.as_ref().zip(strips)) {
                (_, Some((nodes, strips))) => {
                    // The layout brings back an offset past the end.
                    let top = (-here).min(strips.length - tall).max(px(0.));
                    let around = strips.height * AROUND;
                    let drawn = strips.drawn(top - around, top + tall + around);
                    let moving = kept.update(cx, |kept, _| {
                        let branches = kept.branches.get_or_insert_default();
                        branches.drew(&drawn, chosen);
                        branches.is_moving()
                    });
                    if moving {
                        window.request_animation_frame();
                    }
                    // Only a client is told them, and all the rows are gone through for it.
                    let sets = window.is_a11y_active().then(|| nodes.sets());
                    let on_fold = tree.as_ref().map(|tree| tree.on_fold.clone());
                    let parts = drawn.into_iter().map(|drawn| {
                        let (rows, n, given) = match &drawn.what {
                            What::Row(n) => (nodes, *n, true),
                            What::Gone(rows, n) => (rows, *n, false),
                        };
                        let node = (rows.node)(n);
                        let on_fold = on_fold.clone().filter(|_| given);
                        let place = InTree {
                            node,
                            set: sets.as_ref().filter(|_| given).map(|sets| sets[n]),
                            turn: Rc::new(move |window: &mut Window, cx: &mut App| {
                                if let Some((on_fold, unfolded)) =
                                    on_fold.as_ref().zip(node.unfolded)
                                {
                                    on_fold(n, !unfolded, window, cx);
                                }
                            }),
                        };
                        let row = placed((rows.uniform.row)(n, window, cx), place);
                        let row = match given {
                            true => {
                                seen::note(&part(&self.id, &format!("in-{n}")), drawn.shown);
                                framed(Some(n), row, window, cx)
                            }
                            // It answers no more, under what takes the pointer.
                            false => framed(None, row, window, cx)
                                .child(div().absolute().inset_0().block_mouse_except_scroll()),
                        };
                        let whole = drawn.shown >= 1. && drawn.height >= strips.height;
                        row.absolute()
                            .left_0()
                            .top(drawn.top)
                            .h(drawn.height)
                            .when(!whole, |row| row.overflow_hidden().opacity(drawn.shown))
                            .into_any_element()
                    });
                    let column = div()
                        .relative()
                        .flex_none()
                        .w_full()
                        .h(strips.length)
                        .children(parts.collect::<Vec<_>>());
                    vec![column.into_any_element()]
                }
                (Some((rows, plan)), None) => {
                    let (glide, old) =
                        kept.update(cx, |kept, _| (kept.glide, std::mem::take(&mut kept.old)));
                    let gliding = glide.is_running(now);
                    if gliding {
                        window.request_animation_frame();
                    }
                    // The layout brings back an offset past the end.
                    let top = (-here).min(plan.length - tall).max(px(0.));
                    let mut drawn = Places::new();
                    // Where to draw what goes to `to`, and how far it is in: what was in sight glides
                    // there, the others fade in.
                    let mut placed = |key: ElementId, to: Bounds<Pixels>| {
                        let from = old.get(&key).filter(|_| gliding);
                        let place = from.map_or(to, |from| between(*from, to, glide.value(now)));
                        let mut seen = place;
                        seen.origin.y -= top;
                        drawn.insert(key, seen);
                        let shown = match from {
                            None if gliding => glide.value(now),
                            _ => 1.,
                        };
                        (place, shown)
                    };
                    let shown = plan.lines_in(top, top + tall);
                    let built =
                        shown.start.saturating_sub(AROUND)..(shown.end + AROUND).min(plan.lines);
                    let mut parts = Vec::new();
                    for n in plan.items_of(built).filter(|_| known) {
                        let (place, shown) = placed(key(n), plan.place(n));
                        seen::note(&part(&self.id, &format!("in-{n}")), shown);
                        let row = (rows.row)(n, window, cx);
                        let row = framed(Some(n), row, window, cx)
                            .absolute()
                            .left(place.origin.x)
                            .top(place.origin.y)
                            .h(place.size.height)
                            // A row at rest is as wide as the list, whatever the last layout made it.
                            .when(tiled || gliding, |row| row.w(place.size.width))
                            .when(gliding, |row| row.overflow_hidden().opacity(shown));
                        parts.push(row.into_any_element());
                    }
                    for groups in groups.iter().filter(|_| known) {
                        for (n, y) in plan.headings_in(top, top + tall) {
                            let id = part(&self.id, &format!("heading-{n}"));
                            let to = Bounds::new(point(px(0.), y), size(width, plan.heading));
                            let (place, shown) = placed(id.clone(), to);
                            let heading = (groups.heading)(n, window, cx)
                                .draw(id, groups.sizes[n], groups.surface, window, cx)
                                .absolute()
                                .top(place.origin.y)
                                .left_0()
                                .right_0()
                                .h(place.size.height)
                                .opacity(shown)
                                .test_support();
                            parts.push(heading.into_any_element());
                        }
                    }
                    kept.update(cx, |kept, _| {
                        kept.drawn = drawn;
                        if gliding {
                            kept.old = old;
                        }
                    });
                    let column = div()
                        .relative()
                        .flex_none()
                        .w_full()
                        .h(plan.length)
                        .children(parts);
                    vec![column.into_any_element()]
                }
                (None, None) => {
                    let mut index = 0;
                    self.rows
                        .into_iter()
                        .map(|(child, row)| {
                            let mine = child.is_row().then(|| {
                                index += 1;
                                index - 1
                            });
                            let row = framed(mine, row, window, cx);
                            // The space between two rows is under each, and goes with it.
                            let row = div()
                                .flex_none()
                                .w_full()
                                .when(mine.is_some(), |d| d.pb(apart()))
                                .child(row);
                            match child {
                                Child::Item(id, placement) => {
                                    Item::new(id, placement, row).into_any_element()
                                }
                                Child::Row | Child::Heading => row.into_any_element(),
                            }
                        })
                        .collect()
                }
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
        let mut list = div()
            .id(self.id.clone())
            .named(
                if nodes.is_some() {
                    Role::Tree
                } else {
                    Role::List
                },
                self.label,
            )
            // The rows out of sight are not told. Those of a tree are of several sets.
            .when(uniform.is_some() && nodes.is_none(), |list| {
                list.aria_size_of_set(count)
            })
            .relative()
            .w_full()
            .when(fills, |list| list.h_full())
            .child(ScrollArea::new(part(&self.id, "area"), &scroll, self.max_height).children(rows))
            .children(around_list)
            .children(crate::follow::stop(focus.is_focused(window)));
        let (on_choose, on_open, on_rename) = (self.on_choose, self.on_open, self.on_rename);
        // One handling of the keys that move the choice, whether they are pressed on the list or
        // in the field over it.
        let tree = nodes.zip(tree.map(|tree| tree.on_fold));
        let step = on_choose.filter(|_| count > 0).map(|on_choose| {
            let (scroll, modified) = (scroll.clone(), self.modified);
            // Weak: the list keeps this itself.
            let kept = kept.downgrade();
            Rc::new(
                move |key: &str, held: Modifiers, window: &mut Window, cx: &mut App| {
                    if let ("enter", Some(on_open)) = (key, &on_open) {
                        cx.stop_propagation();
                        if let Some(at) = chosen {
                            on_open(at, window, cx);
                        }
                        return;
                    }
                    let grid = match &lines {
                        Lines::Grid(grid) => Some(grid),
                        _ => None,
                    };
                    // In tiles, Space unfolds and folds a tile, and folds the band of a small one.
                    if let (Some((rows, on_fold)), true, "space", Some(at)) =
                        (&tree, tiled, key, chosen)
                    {
                        cx.stop_propagation();
                        match ((rows.node)(at).unfolded, rows.parent(at)) {
                            (Some(unfolded), _) => on_fold(at, !unfolded, window, cx),
                            (None, Some(parent)) => on_fold(parent, false, window, cx),
                            (None, None) => {}
                        }
                        return;
                    }
                    if let (Some((rows, on_fold)), false, "left" | "right", Some(at)) =
                        (&tree, tiled, key, chosen)
                    {
                        cx.stop_propagation();
                        let to = match (key, (rows.node)(at).unfolded) {
                            ("right", Some(false)) => return on_fold(at, true, window, cx),
                            ("left", Some(true)) => return on_fold(at, false, window, cx),
                            ("right", _) => rows.first_child(at),
                            _ => rows.parent(at),
                        };
                        if let Some(to) = to {
                            on_choose(to, held, window, cx);
                        }
                        return;
                    }
                    let last = grid.map_or(count - 1, Grid::last);
                    let (mut kept_column, mut kept_across) = (None, None);
                    let to = match (key, chosen) {
                        ("up" | "down" | "pageup" | "pagedown", Some(at)) => {
                            let (line, own) = lines.of(at);
                            let column = kept
                                .upgrade()
                                .and_then(|kept| kept.read(cx).column)
                                .filter(|(row, _)| *row == at)
                                .map_or(own, |(_, column)| column);
                            let line = match key {
                                "up" => line.saturating_sub(1),
                                "down" => (line + 1).min(lines.count() - 1),
                                _ => page(&scroll, &lines, line, key == "pageup"),
                            };
                            match grid {
                                // Near the same place across, whatever the line.
                                Some(grid) => {
                                    let x = kept
                                        .upgrade()
                                        .and_then(|kept| kept.read(cx).across)
                                        .filter(|(row, _)| *row == at)
                                        .map_or_else(|| grid.across(at), |(_, x)| x);
                                    let to = grid.near(line, x);
                                    kept_across = Some((to, x));
                                    to
                                }
                                None => {
                                    let to = lines.row(line, column);
                                    kept_column = Some((to, column));
                                    to
                                }
                            }
                        }
                        ("left" | "right", _) if grid.is_some() => {
                            grid.map_or(0, |grid| match chosen {
                                Some(at) => grid.next(at, key == "left"),
                                None if key == "left" => last,
                                None => 0,
                            })
                        }
                        ("left", _) if tiled => chosen.map_or(last, |at| at.saturating_sub(1)),
                        ("right", _) if tiled => chosen.map_or(0, |at| (at + 1).min(last)),
                        ("up", None) | ("end", _) => last,
                        ("down" | "pageup" | "pagedown", None) | ("home", _) => 0,
                        _ => return,
                    };
                    kept.update(cx, |kept, _| {
                        (kept.column, kept.across) = (kept_column, kept_across);
                    })
                    .ok();
                    // The key is the list's, also at an end of it: the page behind stays put.
                    cx.stop_propagation();
                    if modified || chosen != Some(to) {
                        on_choose(to, held, window, cx);
                    }
                },
            ) as Rc<Step>
        });
        if let Some(keys) = &self.keys {
            keys.0.borrow_mut().list = step.as_ref().map(Rc::downgrade);
            kept.update(cx, |kept, _| kept.step = step.clone());
        }
        if (step.is_some() || on_rename.is_some()) && count > 0 {
            let modified = self.modified;
            list = list.on_key_down(move |event, window, cx| {
                let held = event.keystroke.modifiers;
                if let Some(rename) = &on_rename
                    && let Some(at) = chosen
                    && event.keystroke.key == "f2"
                    && !held.modified()
                {
                    cx.stop_propagation();
                    rename(at, window, cx);
                    return;
                }
                let Some(step) = &step else {
                    return;
                };
                let others = Modifiers {
                    shift: false,
                    ..held
                };
                let several = !others.modified() || others == Modifiers::secondary_key(cx);
                if held.modified() && !(modified && several) {
                    return;
                }
                step(&event.keystroke.key, held, window, cx);
            });
        }
        let list = list
            .test_support()
            // After `test_support`, which tells a test only of a focus given from there on.
            .track_focus(&focus);
        if !tiled && !fills {
            return list.into_any_element();
        }
        // The columns follow the width, and what is built the height, once they are measured.
        Through::new(list)
            .prepaint(move |list, window, cx| {
                list.prepaint(window, cx);
                if scroll.bounds().size != measured {
                    window.request_animation_frame();
                }
            })
            .into_any_element()
    }
}
