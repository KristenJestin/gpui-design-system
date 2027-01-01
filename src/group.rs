//! [`Group`]: a header with a chevron, a name, a count and a sentence that folds the rows under
//! it, and that comes and goes with them; [`Grouped`]: the rows of several groups, where a row
//! that changes group leaves one and arrives in the other.
//!
//! A group is drawn while it holds a row: the one that gets its first row unfolds in, the one that
//! loses its last folds away still saying what it held. A row that moves to another group folds
//! away in the one it leaves and unfolds in the one it reaches, each over [`PANEL`](crate::motion::PANEL), so that
//! nothing jumps (a slide across headers would need the real distance between the two rows, which
//! [`Listing`] only knows for rows of one height in one list).

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    div, px,
};

use crate::a11y::Says as _;
use crate::checkbox::{CheckState, Checkbox};
use crate::color::mix;
use crate::cut::tipped_when_cut;
use crate::ids::part;
use crate::interact::hoverable;
use crate::listing::{Listing, Placement};
use crate::reveal::{presence, presence_of};
use crate::seen;
use crate::space;
use crate::theme::palette;
use crate::tokens::plain_headings;
use crate::typography::{FontRole, Type, room};
use crate::unfolding::chevron;

type OnToggle = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// A group of rows. Its heading is in mono capitals, or in plain words where the application wants
/// them so ([`Tokens::plain_headings`](crate::Tokens::plain_headings)). Its parts, for a test: the header `<id>` (it says its hover, 0 to 1), its
/// chevron `<id>-chevron`, its name `<id>-title`, its count `<id>-count` and its sentence
/// `<id>-sentence`, each labelled with its text.
///
/// `count` is how many rows it holds: at 0 the group folds away, and the header says what it held
/// until it is gone, unless it is [`kept`](Self::kept). The group is a parent of its rows, which it
/// folds when its header is clicked. A control at the end of its header is `<id>-trailing`.
#[derive(IntoElement)]
pub struct Group {
    id: ElementId,
    title: SharedString,
    count: usize,
    sentence: Option<SharedString>,
    open: bool,
    gap: f32,
    header_height: Option<Pixels>,
    kept: bool,
    trailing: Option<AnyElement>,
    on_toggle: Option<OnToggle>,
    select: Option<Select>,
    rows: Vec<AnyElement>,
}

/// The tick of a group's header: what it says of the rows and what a click on it asks for.
type OnSelect = Rc<dyn Fn(CheckState, &mut Window, &mut App) + 'static>;
type Select = (CheckState, OnSelect);

impl Group {
    /// The group `id` called `title`, holding `count` rows.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, count: usize) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            count,
            sentence: None,
            open: true,
            gap: 0.0,
            header_height: None,
            kept: false,
            trailing: None,
            on_toggle: None,
            select: None,
            rows: Vec::new(),
        }
    }

    /// The gap the parent flex puts between its children, which comes and goes with the group.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = f32::from(gap);
        self
    }

    /// The header's height, its line in the middle: a heading among others of that height (a
    /// side panel's). By default it is as tall as its line and its padding.
    /// It is taller when a pixel grid makes its words too tall for it.
    pub fn header_height(mut self, height: Pixels) -> Self {
        self.header_height = Some(height);
        self
    }

    /// It stays drawn whatever its count, which it says only while it holds rows: a section of a
    /// side panel, there whether it lists something or not.
    pub fn kept(mut self) -> Self {
        self.kept = true;
        self
    }

    /// A control at the end of the header (a menu, a button): its clicks are its own and do not
    /// fold the group.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    /// One sentence after the count, what the group is for. It is cut with its whole text at hand.
    pub fn sentence(mut self, sentence: impl Into<SharedString>) -> Self {
        self.sentence = Some(sentence.into());
        self
    }

    /// Whether its rows are shown (the default) or folded away.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with the state a click on the header asks for.
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// A tick in the header, before the name, for the rows of the group: empty, mixed when part
    /// of them is ticked, checked when all are. `<id>-pick`. `f` is called with the state a click
    /// asks for ([`CheckState::next`]); the header is not folded by that click.
    pub fn select(
        mut self,
        state: CheckState,
        f: impl Fn(CheckState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.select = Some((state, Rc::new(f)));
        self
    }
}

impl ParentElement for Group {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for Group {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let line = match self.count {
            0 if self.kept => Some(SharedString::default()),
            0 => None,
            count => Some(SharedString::from(count.to_string())),
        };
        let Group {
            id,
            title,
            sentence,
            open,
            gap,
            header_height,
            trailing,
            on_toggle,
            select,
            rows,
            ..
        } = self;
        let shown = Shown {
            id: id.clone(),
            title,
            sentence,
            open,
            header_height,
            trailing,
            on_toggle,
            select,
            rows,
            count: SharedString::default(),
        };
        presence_of(part(&id, "group"), line, move |count| {
            Shown { count, ..shown }.into_any_element()
        })
        .gap(px(gap))
    }
}

/// The group as it is drawn while it is there, with the count it says.
#[derive(IntoElement)]
struct Shown {
    id: ElementId,
    title: SharedString,
    sentence: Option<SharedString>,
    open: bool,
    header_height: Option<Pixels>,
    trailing: Option<AnyElement>,
    on_toggle: Option<OnToggle>,
    select: Option<Select>,
    rows: Vec<AnyElement>,
    count: SharedString,
}

impl RenderOnce for Shown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let open = self.open;
        let chevron = chevron(part(&self.id, "chevron"), open, window, cx);
        let mut header = div()
            .id(self.id.clone())
            .named(
                match self.on_toggle {
                    Some(_) => Role::Button,
                    None => Role::Heading,
                },
                self.title.clone(),
            )
            .aria_expanded(open)
            .w_full()
            .px(space::step(space::SM))
            .map(|header| match self.header_height {
                Some(height) => {
                    header.h(room(room(height, FontRole::Mono, 11.), FontRole::Ui, 12.))
                }
                None => header.pt(space::step(space::SM)).pb(space::step(space::XS)),
            })
            .flex()
            .items_center()
            .gap(match plain_headings() {
                true => px(6.),
                false => space::step(space::SM),
            });
        // The children go in after the chevron, which the hover inks.
        let mut content: Vec<AnyElement> = Vec::new();
        content.extend(self.select.map(|(state, on_select)| {
            let pick = part(&self.id, "pick");
            // The header's own click folds the group; the tick is not that click.
            div()
                .id(part(&self.id, "pick-slot"))
                .flex_none()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    Checkbox::new(pick, state, format!("Select every row of {}", self.title))
                        .on_change(move |state, window, cx| on_select(state, window, cx)),
                )
                .into_any_element()
        }));
        let plain = plain_headings();
        let words = move |d: Div| match plain {
            true => d.text_in(FontRole::Ui, 12.5),
            false => d.mono(11.),
        };
        let said = match plain {
            true => self.title.clone(),
            false => self.title.to_uppercase().into(),
        };
        content.push(
            words(div())
                .id(part(&self.id, "title"))
                .says_again(self.title.clone())
                .flex_none()
                .medium()
                .whitespace_nowrap()
                .child(said)
                .test_support()
                .into_any_element(),
        );
        content.push(
            words(div())
                .id(part(&self.id, "count"))
                .says(self.count.clone())
                .flex_none()
                // With none to say, the chevron is beside the name.
                .when(plain && self.count.is_empty(), |d| d.ml(px(-6.)))
                .child(self.count)
                .test_support()
                .into_any_element(),
        );
        // In plain words the chevron is after the name and its count, before them otherwise.
        let mut after = match plain {
            true => Vec::new(),
            false => std::mem::take(&mut content),
        };
        if let Some(sentence) = self.sentence {
            let said = div()
                .id(part(&self.id, "sentence"))
                .says(sentence.clone())
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_in(FontRole::Ui, 12.)
                .child(sentence.clone());
            after.push(tipped_when_cut(said, sentence, window, cx).into_any_element());
        }
        if let Some(trailing) = self.trailing {
            after.push(div().flex_1().into_any_element());
            after.push(
                div()
                    .id(part(&self.id, "trailing"))
                    .flex_none()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(trailing)
                    .into_any_element(),
            );
        }
        if let Some(on_toggle) = self.on_toggle {
            header = header
                .cursor_pointer()
                .unfolds(window, open, move |window, cx| on_toggle(!open, window, cx));
        }
        let header_id = self.id.clone();
        let header = hoverable(header, move |d, t| {
            seen::note(&header_id, t);
            let ink = mix(p.faint, p.text, t);
            d.text_color(ink)
                .children(content)
                .child(chevron.ink(ink))
                .children(after)
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(header)
            .child(presence(
                part(&self.id, "body"),
                open,
                div().flex().flex_col().children(self.rows),
            ))
    }
}

/// The rows of several groups, each group a [`Listing`]: a row that changes group is a row that
/// left one list and arrived in the other, so it folds away in the first and unfolds in the
/// second. Draw each of the [`groups`](Self::groups) as a [`Group`] and each of its rows in an
/// [`Item`](crate::Item) with the row's [`id`](GroupedRow::id): a row has one place at a time,
/// but two while it moves, and each has its own id (and so its own state) in its own group.
pub struct Grouped<G, T> {
    name: SharedString,
    lists: Vec<(G, Listing<T>)>,
    started: bool,
    at_rest: bool,
}

impl<G: Clone + PartialEq, T> Grouped<G, T> {
    /// The rows of the groups called `name`, which keeps the ids of two lists of a screen apart.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            lists: Vec::new(),
            started: false,
            at_rest: false,
        }
    }

    /// Rows that open on data the screen already has: the rows of the first
    /// [`sync`](Self::sync) are drawn at rest, as [`Listing::at_rest`] says; the rows that come,
    /// go or move to another group afterwards unfold and fold away as ever.
    pub fn at_rest(mut self) -> Self {
        self.at_rest = true;
        self
    }

    /// The groups in the order they are shown, each with its rows.
    pub fn groups(&self) -> impl Iterator<Item = GroupRows<'_, G, T>> {
        self.lists
            .iter()
            .enumerate()
            .map(|(index, (group, list))| GroupRows {
                name: &self.name,
                index,
                group,
                list,
            })
    }

    /// Takes the rows as they are now, each with its key and its group, as [`Listing::sync`] takes
    /// a list. `groups` is every group there can be, in the order they are shown (which stays the
    /// same from one call to the next), also the empty ones; a row of another group is not shown.
    pub fn sync(
        &mut self,
        groups: impl IntoIterator<Item = G>,
        items: impl IntoIterator<Item = (String, G, T)>,
        now: std::time::Instant,
        reduce: bool,
    ) {
        let first = !self.started;
        self.started = true;
        let at_rest = first && self.at_rest;
        let mut old = std::mem::take(&mut self.lists);
        let mut lists: Vec<(G, Listing<T>)> = groups
            .into_iter()
            .map(|group| {
                let at = old.iter().position(|(known, _)| *known == group);
                // A group that shows up later is a row's new place, not the screen opening.
                let list = at.map(|at| old.remove(at).1).unwrap_or_else(|| {
                    let list = Listing::default();
                    if at_rest { list.at_rest() } else { list }
                });
                (group, list)
            })
            .collect();
        let mut rows: Vec<Vec<(String, T)>> = lists.iter().map(|_| Vec::new()).collect();
        for (key, group, value) in items {
            if let Some(at) = lists.iter().position(|(known, _)| *known == group) {
                rows[at].push((key, value));
            }
        }
        for ((_, list), rows) in lists.iter_mut().zip(rows) {
            list.sync(rows, now, reduce);
        }
        self.lists = lists;
    }
}

/// One group of a [`Grouped`]: the group and its rows.
pub struct GroupRows<'a, G, T> {
    name: &'a SharedString,
    index: usize,
    pub group: &'a G,
    list: &'a Listing<T>,
}

impl<'a, G, T> GroupRows<'a, G, T> {
    /// How many rows it holds, the ones that are folding away not counted: the count of its
    /// [`Group`].
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Its rows, in order, those that left included while they fold away.
    pub fn rows(&self) -> impl Iterator<Item = GroupedRow<'a, T>> {
        let (name, index) = (self.name, self.index);
        self.list.rows().map(move |row| GroupedRow {
            key: row.key,
            value: row.value,
            placement: row.placement,
            id: ElementId::Name(format!("{name}-{index}-{}", row.key).into()),
        })
    }
}

/// A row of a [`Grouped`], as [`Listing`] hands it out, with the id it has in its group.
pub struct GroupedRow<'a, T> {
    pub key: &'a str,
    pub value: &'a T,
    pub placement: Placement,
    id: ElementId,
}

impl<T> GroupedRow<'_, T> {
    /// The id of the row in its group: for its [`Item`](crate::Item).
    pub fn id(&self) -> ElementId {
        self.id.clone()
    }

    /// An id for something the row holds (its own unfolding, its controls): it is in the row's
    /// group too, so that the two copies of a row that moves never share one.
    pub fn part(&self, name: &str) -> ElementId {
        part(&self.id, name)
    }
}
