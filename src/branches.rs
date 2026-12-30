//! The tree of a [`KeyList`](crate::KeyList): what each row is in it ([`TreeNode`]), and what its
//! branches hold while they unfold and fold.
//!
//! The application gives the rows that are unfolded, and nothing of those that are not. From one
//! frame to the next the list compares the two by their keys: a branch whose rows all came unfolds,
//! one whose rows all went folds away. Those that went are drawn by what the application gave the
//! frame before. Only what is in sight moves: the rest of a branch is there, or gone, at once,
//! so that a branch of thousands of rows is no longer to unfold than one of ten.

use std::cell::RefCell;
use std::collections::HashMap;
use std::iter::Peekable;
use std::ops::Range;
use std::rc::Rc;
use std::slice::Iter;
use std::time::{Duration, Instant};

use gpui_kit::{AnyElement, App, ElementId, IntoElement, Pixels, Window, px};

use crate::key_list::Uniform;
use crate::motion::{Motion, PANEL};
use crate::through::Through;

/// What a row of a tree is: how deep, and whether it is a branch, unfolded or not. See
/// [`KeyList::tree`](crate::KeyList::tree).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub(crate) level: usize,
    /// `None` for a row that holds nothing.
    pub(crate) unfolded: Option<bool>,
}

impl TreeNode {
    /// A row that holds nothing, `level` deep, from 1.
    pub fn leaf(level: usize) -> Self {
        Self {
            level,
            unfolded: None,
        }
    }

    /// A row that holds others, `level` deep, from 1. The rows after it that are deeper are those
    /// it holds: there are none while it is folded.
    pub fn branch(level: usize, unfolded: bool) -> Self {
        Self {
            level,
            unfolded: Some(unfolded),
        }
    }
}

pub(crate) type Node = dyn Fn(usize) -> TreeNode;
type Turn = dyn Fn(&mut Window, &mut App);

/// What a row takes from the tree it is drawn in, whatever it is wrapped in.
pub(crate) struct InTree {
    pub node: TreeNode,
    /// Its place among those of the same branch, from 0, and how many they are: known only while a
    /// client reads them.
    pub set: Option<(usize, usize)>,
    /// Asks to unfold it, or to fold it.
    pub turn: Rc<Turn>,
}

thread_local! {
    static PLACE: RefCell<Option<InTree>> = const { RefCell::new(None) };
}

/// `row`, whose [`TreeRow`](crate::TreeRow) is told its place.
pub(crate) fn placed(row: AnyElement, place: InTree) -> AnyElement {
    Through::new(row)
        .layout(move |row, window, cx| {
            let around = PLACE.replace(Some(place));
            let layout = row.request_layout(window, cx);
            PLACE.set(around);
            layout
        })
        .into_any_element()
}

/// The place told to what is built now. The first row to ask has it: another one inside it is of
/// another tree.
pub(crate) fn place() -> Option<InTree> {
    PLACE.take()
}

/// The rows an application gave, and what they are in the tree.
#[derive(Clone)]
pub(crate) struct Rows {
    pub uniform: Rc<Uniform>,
    pub node: Rc<Node>,
}

impl Rows {
    pub fn count(&self) -> usize {
        self.uniform.count
    }

    pub fn key(&self, n: usize) -> ElementId {
        (self.uniform.key)(n)
    }

    fn level(&self, n: usize) -> usize {
        (self.node)(n).level
    }

    /// How many rows are under row `n`: those after it that are deeper.
    pub fn under(&self, n: usize) -> usize {
        let level = self.level(n);
        (n + 1..self.count())
            .take_while(|next| self.level(*next) > level)
            .count()
    }

    /// The row that holds row `n`.
    pub fn parent(&self, n: usize) -> Option<usize> {
        let level = self.level(n);
        (0..n).rev().find(|before| self.level(*before) < level)
    }

    /// The first row that row `n` holds.
    pub fn first_child(&self, n: usize) -> Option<usize> {
        Some(n + 1).filter(|next| *next < self.count() && self.level(*next) > self.level(n))
    }

    /// The place of each row among those of the same branch, and how many they are.
    pub fn sets(&self) -> Vec<(usize, usize)> {
        let mut sizes: Vec<usize> = Vec::new();
        // The branches a row is in, each with its level and its set.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let places: Vec<(usize, usize)> = (0..self.count())
            .map(|n| {
                let level = self.level(n);
                while open.last().is_some_and(|(deep, _)| *deep > level) {
                    open.pop();
                }
                let set = match open.last() {
                    Some((same, set)) if *same == level => *set,
                    _ => {
                        sizes.push(0);
                        open.push((level, sizes.len() - 1));
                        sizes.len() - 1
                    }
                };
                sizes[set] += 1;
                (sizes[set] - 1, set)
            })
            .collect();
        places
            .into_iter()
            .map(|(place, set)| (place, sizes[set]))
            .collect()
    }
}

/// Where the rows of before are now, by their keys.
struct Moves {
    /// How many are the same at the start.
    start: usize,
    /// Where those that are the same at the end start, before and now.
    ends: (usize, usize),
    /// For each between the two, where it is now.
    to: Vec<Option<usize>>,
    /// For each now between the two, where it was.
    from: Vec<Option<usize>>,
}

impl Moves {
    fn between(old: &Rows, new: &Rows) -> Self {
        let (was, is) = (old.count(), new.count());
        let least = was.min(is);
        let start = (0..least)
            .take_while(|n| old.key(*n) == new.key(*n))
            .count();
        let same = (0..least - start)
            .take_while(|n| old.key(was - 1 - n) == new.key(is - 1 - n))
            .count();
        let ends = (was - same, is - same);
        let mut to = vec![None; ends.0 - start];
        let mut from = vec![None; ends.1 - start];
        if !to.is_empty() && !from.is_empty() {
            let there: HashMap<ElementId, usize> =
                (start..ends.1).map(|n| (new.key(n), n)).collect();
            for (at, to) in to.iter_mut().enumerate() {
                *to = there.get(&old.key(start + at)).copied();
                if let Some(n) = to {
                    from[*n - start] = Some(start + at);
                }
            }
        }
        Self {
            start,
            ends,
            to,
            from,
        }
    }

    /// Where row `n` of before is now.
    fn now(&self, n: usize) -> Option<usize> {
        match n {
            n if n < self.start => Some(n),
            n if n >= self.ends.0 => Some(n - self.ends.0 + self.ends.1),
            n => self.to[n - self.start],
        }
    }

    /// Where row `n` of now was.
    fn was(&self, n: usize) -> Option<usize> {
        match n {
            n if n < self.start => Some(n),
            n if n >= self.ends.1 => Some(n - self.ends.1 + self.ends.0),
            n => self.from[n - self.start],
        }
    }

    /// The rows that stay and right after which others came or went, before and now.
    fn turned(&self) -> Vec<(usize, usize)> {
        let went = (self.start.max(1)..self.ends.0)
            .filter(|n| self.now(*n).is_none())
            .filter_map(|n| Some((n - 1, self.now(n - 1)?)));
        let came = (self.start.max(1)..self.ends.1)
            .filter(|n| self.was(*n).is_none())
            .filter_map(|n| Some((self.was(n - 1)?, n - 1)));
        went.chain(came).collect()
    }
}

/// A branch on its way.
struct Fold {
    /// Its own row, under which its rows are.
    branch: usize,
    held: Held,
    /// How much of its rows is seen, at most, once they are all there.
    reach: Pixels,
    share: Motion,
}

enum Held {
    /// It unfolds: how many rows of the list are under it.
    Comes(usize),
    /// It folds: the rows that were in sight under it, which the list no longer has.
    Goes(Vec<Piece>),
}

/// A row that went, as it was last drawn, from the top of what folds.
#[derive(Clone)]
struct Piece {
    rows: Rows,
    n: usize,
    top: Pixels,
    height: Pixels,
    shown: f32,
}

/// A row where it is drawn, down the column, its bottom hidden when it is not whole.
pub(crate) struct Drawn {
    pub what: What,
    pub top: Pixels,
    pub height: Pixels,
    /// How far it has faded in.
    pub shown: f32,
}

pub(crate) enum What {
    Row(usize),
    /// A row that went, of those the application gave then.
    Gone(Rows, usize),
}

/// Rows that follow each other, cut at `bottom`.
struct Strip {
    rows: Range<usize>,
    /// Those that went, in place of rows of the list.
    gone: Vec<Piece>,
    top: Pixels,
    bottom: Pixels,
    shown: f32,
}

/// Where the rows of a tree are, those on their way included.
pub(crate) struct Strips {
    strips: Vec<Strip>,
    pub count: usize,
    pub height: Pixels,
    pub length: Pixels,
}

impl Strips {
    /// The top of row `n`.
    pub fn top(&self, n: usize) -> Pixels {
        let strip = self.strips.iter().find(|strip| strip.rows.contains(&n));
        strip.map_or(self.length, |strip| {
            strip.top + self.height * (n - strip.rows.start)
        })
    }

    /// The top of a row that went, while it folds away.
    fn top_gone(&self, key: &ElementId) -> Option<Pixels> {
        self.strips.iter().find_map(|strip| {
            let piece = strip
                .gone
                .iter()
                .find(|piece| piece.rows.key(piece.n) == *key)?;
            Some(strip.top + piece.top)
        })
    }

    /// The rows between `top` and `bottom`, in order.
    pub fn drawn(&self, top: Pixels, bottom: Pixels) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        for strip in &self.strips {
            let end = bottom.min(strip.bottom);
            let place = |what: What, y: Pixels, height: Pixels, shown: f32| Drawn {
                what,
                top: y,
                height: height.min(strip.bottom - y),
                shown: strip.shown * shown,
            };
            for piece in &strip.gone {
                let y = strip.top + piece.top;
                if y < end && y + piece.height > top {
                    let what = What::Gone(piece.rows.clone(), piece.n);
                    drawn.push(place(what, y, piece.height, piece.shown));
                }
            }
            let lines = |y: Pixels| ((y - strip.top) / self.height).max(0.);
            let first = strip.rows.start + lines(top).floor() as usize;
            let last = strip.rows.start + lines(end).ceil() as usize;
            for n in first..last.min(strip.rows.end) {
                let y = strip.top + self.height * (n - strip.rows.start);
                drawn.push(place(What::Row(n), y, self.height, 1.));
            }
        }
        drawn
    }
}

/// The rows `rows`, from `y` down, with the branches among them that are on their way. Returns
/// where they end.
fn lay(
    rows: Range<usize>,
    folds: &mut Peekable<Iter<Fold>>,
    mut y: Pixels,
    height: Pixels,
    now: Instant,
    strips: &mut Vec<Strip>,
) -> Pixels {
    let strip = |rows: Range<usize>, gone: Vec<Piece>, top: Pixels| Strip {
        rows,
        gone,
        top,
        bottom: Pixels::MAX,
        shown: 1.,
    };
    let mut at = rows.start;
    while let Some(fold) = folds.next_if(|fold| fold.branch < rows.end) {
        let next = (fold.branch + 1).max(at);
        strips.push(strip(at..next, Vec::new(), y));
        y += height * (next - at);
        at = next;
        let first = strips.len();
        let whole = match &fold.held {
            Held::Comes(count) => {
                at = (at + count).min(rows.end);
                lay(next..at, folds, y, height, now, strips) - y
            }
            Held::Goes(pieces) => {
                strips.push(strip(0..0, pieces.clone(), y));
                fold.reach
            }
        };
        let share = fold.share.value(now);
        let bottom = y + whole.min(fold.reach) * share;
        for inside in &mut strips[first..] {
            inside.bottom = inside.bottom.min(bottom);
            inside.shown *= share;
        }
        y = bottom;
    }
    strips.push(strip(at..rows.end, Vec::new(), y));
    y + height * (rows.end - at)
}

/// What the rows that came and went ask of the list.
#[derive(Default)]
pub(crate) struct Turned {
    /// How far down the column what is looked at went.
    pub by: Pixels,
    /// The branch that was folded over the chosen row.
    pub over_chosen: Option<usize>,
}

/// What the tree of a list remembers between frames.
#[derive(Default)]
pub(crate) struct Branches {
    /// The rows last given.
    rows: Option<Rows>,
    /// Those of them that were built: while they are the same, nothing moves.
    built: Vec<(usize, ElementId, TreeNode)>,
    chosen: Option<usize>,
    /// In the order of the rows.
    folds: Vec<Fold>,
}

impl Branches {
    /// Whether a branch is on its way.
    pub fn is_moving(&self) -> bool {
        !self.folds.is_empty()
    }

    /// Where the rows are at `now`.
    pub fn strips(&self, now: Instant) -> Strips {
        let (count, height) = self
            .rows
            .as_ref()
            .map_or((0, px(0.)), |rows| (rows.count(), rows.uniform.height));
        let mut strips = Vec::new();
        let mut folds = self.folds.iter().peekable();
        let length = lay(0..count, &mut folds, px(0.), height, now, &mut strips);
        Strips {
            strips,
            count,
            height,
            length,
        }
    }

    /// Remembers what was drawn, and the chosen row.
    pub fn drew(&mut self, drawn: &[Drawn], chosen: Option<usize>) {
        self.chosen = chosen;
        if let Some(rows) = &self.rows {
            let built = drawn.iter().filter_map(|row| match row.what {
                What::Row(n) => Some((n, rows.key(n), (rows.node)(n))),
                What::Gone(..) => None,
            });
            self.built = built.collect();
        }
    }

    /// Takes the rows as they are now, for a view `tall` whose offset is `here`: the branches that
    /// were unfolded or folded since the last frame start on their way, from where they are.
    pub fn update(
        &mut self,
        rows: Rows,
        here: Pixels,
        tall: Pixels,
        now: Instant,
        reduce: bool,
    ) -> Turned {
        let Some(old) = self.rows.clone() else {
            self.rows = Some(rows);
            return Turned::default();
        };
        let changed = rows.count() != old.count()
            || rows.uniform.height != old.uniform.height
            || self.built.iter().any(|(n, key, node)| {
                *n >= rows.count() || rows.key(*n) != *key || (rows.node)(*n) != *node
            });
        let arrived = self.folds.iter().any(|fold| !fold.share.is_running(now));
        if !changed && !arrived {
            self.rows = Some(rows);
            return Turned::default();
        }

        let before = self.strips(now);
        let top = (-here).min(before.length - tall).max(px(0.));
        let view = top..top + tall;
        let seen = before.drawn(view.start, view.end);
        self.folds.retain(|fold| fold.share.is_running(now));
        let moves = changed.then(|| Moves::between(&old, &rows));
        if let Some(moves) = &moves {
            self.turn(&old, &rows, moves, &before, &seen, view, now, reduce);
        }
        self.rows = Some(rows.clone());
        let after = self.strips(now);

        let to = |n: usize| moves.as_ref().map_or(Some(n), |moves| moves.now(n));
        let went = |row: &Drawn| {
            let there = match &row.what {
                What::Row(n) => match to(*n) {
                    Some(n) => Some(after.top(n)),
                    None => after.top_gone(&old.key(*n)),
                },
                What::Gone(rows, n) => after.top_gone(&rows.key(*n)),
            };
            there.map(|there| there - row.top)
        };
        // The chosen row stays where it is when it is in sight, else the first one in sight. A
        // list at its very top stays there.
        let is_chosen = |row: &&Drawn| matches!(row.what, What::Row(n) if Some(n) == self.chosen);
        let first = seen.iter().filter(|_| here < px(-1.));
        let by = seen.iter().filter(is_chosen).chain(first).find_map(went);

        let gone = self.chosen.filter(|chosen| to(*chosen).is_none());
        let holding = std::iter::successors(gone, |n| old.parent(*n)).find_map(to);
        Turned {
            by: by.unwrap_or_default(),
            over_chosen: holding.filter(|n| (rows.node)(*n).unfolded == Some(false)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn turn(
        &mut self,
        old: &Rows,
        new: &Rows,
        moves: &Moves,
        before: &Strips,
        seen: &[Drawn],
        view: Range<Pixels>,
        now: Instant,
        reduce: bool,
    ) {
        // How much is still in sight of those that were folding and unfold again.
        let mut left: HashMap<usize, Pixels> = HashMap::new();
        for mut fold in std::mem::take(&mut self.folds) {
            // One whose own row went goes with what held it.
            let Some(branch) = moves.now(fold.branch) else {
                continue;
            };
            let under = new.under(branch);
            match &mut fold.held {
                Held::Comes(_) if under == 0 => continue,
                Held::Comes(count) => *count = under,
                Held::Goes(_) if under > 0 => {
                    left.insert(branch, fold.reach * fold.share.value(now));
                    continue;
                }
                Held::Goes(_) => {}
            }
            self.folds.push(Fold { branch, ..fold });
        }
        if reduce {
            self.folds.clear();
            return;
        }
        for (was, branch) in moves.turned() {
            let (held, holds) = (old.under(was), new.under(branch));
            let start = before.top(was) + before.height;
            let mut share = Motion::settled(0.);
            let (held, reach) = if held > 0 && holds == 0 {
                let next = was + held + 1;
                let end = match next < before.count {
                    true => before.top(next),
                    false => before.length,
                };
                // Half a pixel of rounding is not another row.
                let inside = |row: &&Drawn| row.top > start - px(0.5) && row.top < end - px(0.5);
                let inside: Vec<&Drawn> = seen.iter().filter(inside).collect();
                let (Some(first), Some(last)) = (inside.first(), inside.last()) else {
                    continue;
                };
                let reach = last.top + last.height - first.top;
                let pieces = inside.iter().map(|row| {
                    let (rows, n) = match &row.what {
                        What::Row(n) => (old.clone(), *n),
                        What::Gone(rows, n) => (rows.clone(), *n),
                    };
                    Piece {
                        rows,
                        n,
                        top: row.top - first.top,
                        height: row.height,
                        shown: row.shown,
                    }
                });
                share.play(1., 0., Duration::ZERO, PANEL, now, reduce);
                (Held::Goes(pieces.collect()), reach)
            } else if held == 0 && holds > 0 {
                // Under a branch that is out of sight, they are there at once.
                let reach = view.end - start;
                if reach <= px(0.) || start <= view.start {
                    continue;
                }
                let left = left.get(&branch).copied().unwrap_or_default();
                let from = left / reach.min(before.height * holds);
                share.play(from.min(1.), 1., Duration::ZERO, PANEL, now, reduce);
                (Held::Comes(holds), reach)
            } else {
                continue;
            };
            self.folds.push(Fold {
                branch,
                held,
                reach,
                share,
            });
        }
        self.folds.sort_by_key(|fold| fold.branch);
    }
}
