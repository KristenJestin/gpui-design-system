//! The tree of a [`KeyList`](crate::KeyList) laid out as tiles: one level. The rows of the first
//! level are the tiles of the grid; what one of them holds is in a band as wide as the grid, under
//! the line of that tile, as smaller tiles. Several bands under one line follow each other in the
//! order of their tiles.
//!
//! The application gives the rows as for the lines, those that are unfolded. From one frame to the
//! next the list compares the branches that hold rows by their keys: a band comes for one that
//! starts holding some, folds away for one that stops, drawn by what the application gave the frame
//! before. Only a band in sight moves: one out of it is there, or gone, at once.

use std::collections::HashMap;
use std::ops::Range;
use std::time::Instant;

use gpui_kit::{Bounds, ElementId, Pixels, point, px, size};

use crate::branches::{Rows, What};
use crate::motion::{Motion, PANEL};
use crate::plan::Tiles;
use crate::space;

/// The room over a band, where its notch is.
pub(crate) const NOTCH: Pixels = px(7.);
/// Between the edge of a band and what is in it.
pub(crate) const PAD: Pixels = space::SM;

/// How the tiles and the bands are measured, for a list `width` wide.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Sizes {
    pub width: Pixels,
    pub columns: usize,
    pub tile: Pixels,
    pub height: Pixels,
    pub gap: Pixels,
    pub small_columns: usize,
    pub small: Pixels,
    pub small_height: Pixels,
    /// The heading of a band, nothing without one.
    pub heading: Pixels,
}

/// As many columns as fit in `width`, each `least` wide or more, and how wide each is: in whole
/// pixels, every one as wide as the others.
fn fit(width: Pixels, least: Pixels, gap: Pixels) -> (usize, Pixels) {
    let columns = (((width + gap) / (least + gap)) as usize).max(1);
    let each = ((width - gap * (columns - 1)) / columns as f32).floor();
    (columns, each.max(px(0.)))
}

impl Sizes {
    /// Tiles `height` tall; those of a band `small` (least width and height), or as the others.
    pub fn new(
        width: Pixels,
        tiles: Tiles,
        height: Pixels,
        small: Option<(Pixels, Pixels)>,
        heading: Pixels,
    ) -> Self {
        let (columns, tile) = fit(width, tiles.least, tiles.gap);
        let (least, small_height) = small.unwrap_or((tiles.least, height));
        let (small_columns, small) = fit(width - PAD * 2, least, tiles.gap);
        Self {
            width,
            columns,
            tile,
            height,
            gap: tiles.gap,
            small_columns,
            small,
            small_height,
            heading,
        }
    }

    fn lines(&self, held: usize) -> usize {
        held.div_ceil(self.small_columns)
    }

    /// How tall the frame of a band of `held` tiles is.
    pub fn frame(&self, held: usize) -> Pixels {
        let lines = self.lines(held);
        PAD * 2. + self.heading + self.small_height * lines + self.gap * lines.saturating_sub(1)
    }

    /// How much a band of `held` tiles takes down the column, its notch and the gap after it
    /// included.
    fn band(&self, held: usize) -> Pixels {
        NOTCH + self.frame(held) + self.gap
    }
}

/// A line of tiles, of the grid or of a band.
struct Line {
    top: Pixels,
    small: bool,
    /// Its rows: of the order of the grid, or of the rows of a band that folds away.
    items: Range<usize>,
    gone: Option<usize>,
    /// Where the band it is in is cut, while it moves.
    bottom: Pixels,
    shown: f32,
}

/// A band where it is drawn.
pub(crate) struct Band {
    /// The row of its tile.
    pub row: usize,
    /// Its top, over its notch.
    pub top: Pixels,
    /// How much of it is seen down the column, its notch included.
    pub height: Pixels,
    /// How tall its frame is once whole.
    pub frame: Pixels,
    pub shown: f32,
}

/// A tile where it is drawn, its bottom hidden when it is not whole.
pub(crate) struct Placed {
    pub what: What,
    pub place: Bounds<Pixels>,
    pub height: Pixels,
    pub shown: f32,
}

/// Where the tiles and the bands are.
pub(crate) struct Grid {
    pub sizes: Sizes,
    pub count: usize,
    pub length: Pixels,
    /// The rows given, in the order they are seen.
    order: Vec<usize>,
    lines: Vec<Line>,
    /// The lines of the rows given, which the keys go through.
    keyed: Vec<usize>,
    /// For each row given, its line among those and its place in it.
    at: Vec<(usize, usize)>,
    pub bands: Vec<Band>,
    /// The rows of the bands that fold away.
    gone: Vec<Rows>,
}

/// A branch with a band, on its way or not.
pub(crate) struct Fold {
    share: Motion,
    /// How much of it is seen, at most, while it moves.
    reach: Pixels,
    /// It folds away: the rows it held, of those given then.
    gone: Option<(Rows, Range<usize>)>,
}

/// The rows of the first level, each with how many it holds.
fn tops(rows: &Rows) -> Vec<(usize, usize)> {
    let mut tops = Vec::new();
    let mut n = 0;
    while n < rows.count() {
        let under = rows.under(n);
        tops.push((n, under));
        n += 1 + under;
    }
    tops
}

/// The rows `rows` in tiles measured by `sizes`, the bands being where `open` has them at `now`.
fn lay(rows: &Rows, sizes: &Sizes, open: &HashMap<ElementId, Fold>, now: Instant) -> Grid {
    let tops = tops(rows);
    let folding = open.values().any(|fold| fold.gone.is_some());
    let mut grid = Grid {
        sizes: *sizes,
        count: rows.count(),
        length: px(0.),
        order: Vec::with_capacity(rows.count()),
        lines: Vec::new(),
        keyed: Vec::new(),
        at: vec![(0, 0); rows.count()],
        bands: Vec::new(),
        gone: Vec::new(),
    };
    let mut y = px(0.);
    for line in tops.chunks(sizes.columns) {
        let start = grid.order.len();
        for (column, (row, _)) in line.iter().enumerate() {
            grid.at[*row] = (grid.keyed.len(), column);
            grid.order.push(*row);
        }
        grid.keyed.push(grid.lines.len());
        grid.lines.push(Line {
            top: y,
            small: false,
            items: start..grid.order.len(),
            gone: None,
            bottom: Pixels::MAX,
            shown: 1.,
        });
        y += sizes.height + sizes.gap;
        for &(row, under) in line {
            if under == 0 && !folding {
                continue;
            }
            let fold = open.get(&rows.key(row));
            let gone = fold
                .and_then(|fold| fold.gone.as_ref())
                .filter(|_| under == 0);
            let held = match gone {
                Some((_, held)) => held.len(),
                None => under,
            };
            if held == 0 {
                continue;
            }
            let whole = sizes.band(held);
            let (height, shown) = match fold {
                Some(fold) if fold.share.is_running(now) => {
                    let share = fold.share.value(now);
                    (whole.min(fold.reach) * share, share)
                }
                Some(fold) => (whole * fold.share.value(now), fold.share.value(now)),
                None => (whole, 1.),
            };
            let bottom = y + height;
            let first = y + NOTCH + PAD + sizes.heading;
            let gone_at = gone.map(|(rows, _)| {
                grid.gone.push(rows.clone());
                grid.gone.len() - 1
            });
            for line in 0..sizes.lines(held) {
                let from = line * sizes.small_columns;
                let to = (from + sizes.small_columns).min(held);
                let items = match gone {
                    Some((_, held)) => held.start + from..held.start + to,
                    None => {
                        let start = grid.order.len();
                        for (place, n) in (row + 1 + from..row + 1 + to).enumerate() {
                            grid.at[n] = (grid.keyed.len(), place);
                            grid.order.push(n);
                        }
                        grid.keyed.push(grid.lines.len());
                        start..grid.order.len()
                    }
                };
                grid.lines.push(Line {
                    top: first + (sizes.small_height + sizes.gap) * line,
                    small: true,
                    items,
                    gone: gone_at,
                    bottom,
                    shown,
                });
            }
            grid.bands.push(Band {
                row,
                top: y,
                height,
                frame: sizes.frame(held),
                shown,
            });
            y = bottom;
        }
    }
    grid.length = (y - sizes.gap).max(px(0.));
    grid
}

impl Grid {
    fn line_of(&self, line: usize) -> &Line {
        &self.lines[self.keyed[line]]
    }

    /// How many lines the keys go through.
    pub fn lines(&self) -> usize {
        self.keyed.len()
    }

    /// The line of `row` and its place in it.
    pub fn of(&self, row: usize) -> (usize, usize) {
        self.at[row]
    }

    /// The row at `place` in `line`, the last of a line too short for it.
    pub fn row(&self, line: usize, place: usize) -> usize {
        let items = &self.line_of(line).items;
        self.order[(items.start + place).min(items.end - 1)]
    }

    fn left(&self, small: bool) -> Pixels {
        if small { PAD } else { px(0.) }
    }

    fn size(&self, small: bool) -> (Pixels, Pixels) {
        match small {
            true => (self.sizes.small, self.sizes.small_height),
            false => (self.sizes.tile, self.sizes.height),
        }
    }

    fn bounds(&self, line: &Line, place: usize) -> Bounds<Pixels> {
        let (width, height) = self.size(line.small);
        let left = self.left(line.small) + (width + self.sizes.gap) * place;
        Bounds::new(point(left, line.top), size(width, height))
    }

    /// Where `row` is, from the top left of the column.
    pub fn place(&self, row: usize) -> Bounds<Pixels> {
        let (line, place) = self.at[row];
        self.bounds(self.line_of(line), place)
    }

    /// The top and the bottom of `line`.
    pub fn span(&self, line: usize) -> (Pixels, Pixels) {
        let line = self.line_of(line);
        (line.top, line.top + self.size(line.small).1)
    }

    /// The row of `line` nearest to `x`.
    pub fn near(&self, line: usize, x: Pixels) -> usize {
        let small = self.line_of(line).small;
        let (width, _) = self.size(small);
        let step = width + self.sizes.gap;
        let place = ((x - self.left(small) - width / 2.) / step).round().max(0.);
        self.row(line, place as usize)
    }

    /// The middle of `row`, across.
    pub fn across(&self, row: usize) -> Pixels {
        self.place(row).center().x
    }

    /// The row seen before (`back`) or after `row`, or itself at an end.
    pub fn next(&self, row: usize, back: bool) -> usize {
        let (line, place) = self.at[row];
        let at = self.line_of(line).items.start + place;
        let to = match back {
            true => at.saturating_sub(1),
            false => (at + 1).min(self.order.len() - 1),
        };
        self.order[to]
    }

    /// The row seen last.
    pub fn last(&self) -> usize {
        self.order.last().copied().unwrap_or(0)
    }

    /// The tiles between `top` and `bottom`, those of a band that folds away included.
    pub fn drawn(&self, top: Pixels, bottom: Pixels) -> Vec<Placed> {
        let mut drawn = Vec::new();
        for line in &self.lines {
            let (_, height) = self.size(line.small);
            let end = (line.top + height).min(line.bottom);
            if line.top >= bottom || end <= top || end <= line.top {
                continue;
            }
            for (place, n) in line.items.clone().enumerate() {
                let what = match line.gone {
                    Some(gone) => What::Gone(self.gone[gone].clone(), n),
                    None => What::Row(self.order[n]),
                };
                drawn.push(Placed {
                    what,
                    place: self.bounds(line, place),
                    height: end - line.top,
                    shown: line.shown,
                });
            }
        }
        drawn
    }

    /// The bands between `top` and `bottom`.
    pub fn bands_in(&self, top: Pixels, bottom: Pixels) -> impl Iterator<Item = &Band> {
        self.bands
            .iter()
            .filter(move |band| band.top < bottom && band.top + band.height > top)
    }

    /// The row of `key`, among those given.
    fn find(&self, rows: &Rows, key: &ElementId) -> Option<usize> {
        self.order.iter().copied().find(|n| rows.key(*n) == *key)
    }
}

/// What the bands that came and went ask of the list.
#[derive(Default)]
pub(crate) struct Moved {
    /// How far down the column what is looked at went.
    pub by: Pixels,
    /// The branch whose band held the chosen row and folded.
    pub over_chosen: Option<usize>,
    /// Whether the columns changed: what is in sight glides to its new place.
    pub turned: bool,
}

/// What the bands of a list remember between frames.
#[derive(Default)]
pub(crate) struct Opened {
    rows: Option<Rows>,
    sizes: Option<Sizes>,
    /// By the key of their branch.
    open: HashMap<ElementId, Fold>,
    /// The branches that held rows, by their key: their row and how many.
    held: HashMap<ElementId, (usize, usize)>,
    chosen: Option<usize>,
}

impl Opened {
    /// Whether a band is on its way.
    pub fn is_moving(&self, now: Instant) -> bool {
        self.open.values().any(|fold| fold.share.is_running(now))
    }

    /// Where the tiles are at `now`.
    pub fn grid(&self, now: Instant) -> Option<Grid> {
        let (rows, sizes) = self.rows.as_ref().zip(self.sizes.as_ref())?;
        Some(lay(rows, sizes, &self.open, now))
    }

    /// Remembers the chosen row.
    pub fn drew(&mut self, chosen: Option<usize>) {
        self.chosen = chosen;
    }

    /// Takes the rows as they are now, in tiles measured by `sizes`, for a view `tall` whose offset
    /// is `here`: the bands that came or went since the last frame start on their way, from where
    /// they are.
    pub fn update(
        &mut self,
        rows: Rows,
        sizes: Sizes,
        here: Pixels,
        tall: Pixels,
        now: Instant,
        reduce: bool,
    ) -> Moved {
        let held: HashMap<ElementId, (usize, usize)> = tops(&rows)
            .into_iter()
            .filter(|(_, under)| *under > 0)
            .map(|(row, under)| (rows.key(row), (row, under)))
            .collect();
        let (Some(old), Some(was)) = (self.rows.clone(), self.sizes) else {
            self.open = held
                .keys()
                .map(|key| {
                    let fold = Fold {
                        share: Motion::settled(1.),
                        reach: Pixels::MAX,
                        gone: None,
                    };
                    (key.clone(), fold)
                })
                .collect();
            (self.rows, self.sizes, self.held) = (Some(rows), Some(sizes), held);
            return Moved::default();
        };
        let came: Vec<ElementId> = held
            .keys()
            .filter(|key| self.open.get(*key).is_none_or(|fold| fold.gone.is_some()))
            .cloned()
            .collect();
        let went: Vec<ElementId> = self
            .held
            .keys()
            .filter(|key| !held.contains_key(*key))
            .cloned()
            .collect();
        let arrived = self
            .open
            .values()
            .any(|fold| fold.share.target() == 0. && !fold.share.is_running(now));
        let changed =
            !came.is_empty() || !went.is_empty() || rows.count() != old.count() || sizes != was;
        if !changed && !arrived {
            (self.rows, self.held) = (Some(rows), held);
            return Moved::default();
        }

        let before = lay(&old, &was, &self.open, now);
        let top = (-here).min(before.length - tall).max(px(0.));
        let view = top..top + tall;
        // A band out of sight is there, or gone, at once.
        let start = |fold: &mut Fold, from: Option<Pixels>, to: f32| match from {
            Some(from) if from > view.start && from < view.end => {
                fold.reach = view.end - from;
                fold.share.animate(to, PANEL, now, reduce);
            }
            _ => fold.share = Motion::settled(to),
        };
        // Where the band of the branch `key` starts, before.
        let from = |key: &ElementId| {
            let row = before.find(&old, key)?;
            Some(before.place(row).bottom() + sizes.gap)
        };
        for key in &came {
            let at = from(key);
            let fold = self.open.entry(key.clone()).or_insert(Fold {
                share: Motion::settled(0.),
                reach: Pixels::MAX,
                gone: None,
            });
            fold.gone = None;
            start(fold, at, 1.);
        }
        for key in &went {
            let (Some(fold), Some(&(row, under))) = (self.open.get_mut(key), self.held.get(key))
            else {
                continue;
            };
            fold.gone = Some((old.clone(), row + 1..row + 1 + under));
            let at = before
                .find(&old, key)
                .map(|row| before.place(row).bottom() + sizes.gap);
            start(fold, at, 0.);
        }
        let there: HashMap<ElementId, usize> =
            (0..rows.count()).map(|n| (rows.key(n), n)).collect();
        // A band whose tile went goes with it; one that folded away is gone.
        self.open.retain(|key, fold| {
            fold.share.settle(now);
            there.contains_key(key)
                && match fold.gone {
                    Some(_) => fold.share.is_running(now),
                    None => held.contains_key(key),
                }
        });
        let after = lay(&rows, &sizes, &self.open, now);

        // The chosen row stays where it is when it is in sight, else the first one in sight. A
        // list at its very top stays there.
        let seen = |n: &usize| {
            let place = before.place(*n);
            place.top() < view.end && place.bottom() > view.start
        };
        let chosen = self.chosen.filter(|n| *n < old.count());
        let first = before
            .order
            .iter()
            .copied()
            .filter(|_| here < px(-1.))
            .find(|n| seen(n) && before.place(*n).top() >= view.start);
        let by = chosen.filter(seen).into_iter().chain(first).find_map(|n| {
            let now = *there.get(&old.key(n))?;
            Some(after.place(now).top() - before.place(n).top())
        });
        let gone = chosen.filter(|n| !there.contains_key(&old.key(*n)));
        let holding = gone
            .and_then(|n| old.parent(n))
            .and_then(|parent| there.get(&old.key(parent)).copied());
        (self.rows, self.sizes, self.held) = (Some(rows.clone()), Some(sizes), held);
        Moved {
            by: by.unwrap_or_default(),
            over_chosen: holding.filter(|n| (rows.node)(*n).unfolded == Some(false)),
            turned: sizes.columns != was.columns,
        }
    }
}
