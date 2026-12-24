//! Where the items of a long list are, without walking through them: lines of as many as there are
//! columns, one under the other, each group's under its heading. A list is one of one column, and
//! one that is not in groups is one group with no heading.

use std::ops::Range;

use gpui_kit::{Bounds, Pixels, point, px, size};

/// Tiles: the least width of one, and the gap around it.
#[derive(Clone, Copy)]
pub(crate) struct Tiles {
    pub least: Pixels,
    pub gap: Pixels,
}

pub(crate) struct Plan {
    pub count: usize,
    pub columns: usize,
    pub lines: usize,
    pub height: Pixels,
    /// How tall a heading is, nothing for a list that is not in groups.
    pub heading: Pixels,
    /// From the top of the first line, or heading, to the bottom of the last.
    pub length: Pixels,
    width: Pixels,
    gap: Pixels,
    groups: Vec<Start>,
}

/// Where a group starts: its first item, its first line and its top.
struct Start {
    item: usize,
    line: usize,
    top: Pixels,
}

impl Plan {
    /// `count` items, each `height` tall, in a list `width` wide.
    pub fn new(
        count: usize,
        height: Pixels,
        width: Pixels,
        tiles: Option<Tiles>,
        groups: Option<(Pixels, &[usize])>,
    ) -> Self {
        let (columns, gap) = match tiles {
            Some(Tiles { least, gap }) => {
                let fit = ((width + gap) / (least + gap)) as usize;
                (fit.max(1), gap)
            }
            None => (1, px(0.)),
        };
        // Whole pixels: every tile is as wide as the others.
        let tile = ((width - gap * (columns - 1)) / columns as f32).floor();
        let mut plan = Self {
            count,
            columns,
            lines: 0,
            height,
            heading: groups.map_or(px(0.), |(heading, _)| heading),
            length: px(0.),
            width: tile.max(px(0.)),
            gap,
            groups: Vec::new(),
        };
        let mut item = 0;
        for size in groups.map_or(&[count][..], |(_, sizes)| sizes) {
            plan.groups.push(Start {
                item,
                line: plan.lines,
                top: plan.length,
            });
            let lines = size.div_ceil(columns);
            item += size;
            plan.lines += lines;
            plan.length += plan.heading + height * lines + gap * lines.saturating_sub(1);
        }
        debug_assert_eq!(item, count, "the groups hold every item, and no other");
        plan
    }

    fn of_item(&self, item: usize) -> &Start {
        &self.groups[self.groups.partition_point(|group| group.item <= item) - 1]
    }

    /// The last of the groups that start there is the one that has lines.
    fn of_line(&self, line: usize) -> usize {
        self.groups.partition_point(|group| group.line <= line) - 1
    }

    pub fn line(&self, item: usize) -> usize {
        let group = self.of_item(item);
        group.line + (item - group.item) / self.columns
    }

    pub fn column(&self, item: usize) -> usize {
        (item - self.of_item(item).item) % self.columns
    }

    /// The item of `line` in `column`, the last of a line too short for it.
    pub fn item(&self, line: usize, column: usize) -> usize {
        let at = self.of_line(line);
        let group = &self.groups[at];
        let end = self.groups.get(at + 1).map_or(self.count, |next| next.item);
        (group.item + (line - group.line) * self.columns + column).min(end - 1)
    }

    pub fn top(&self, line: usize) -> Pixels {
        let group = &self.groups[self.of_line(line)];
        group.top + self.heading + (self.height + self.gap) * (line - group.line)
    }

    /// Where `item` is, from the top left of the first.
    pub fn place(&self, item: usize) -> Bounds<Pixels> {
        let left = (self.width + self.gap) * self.column(item);
        Bounds::new(
            point(left, self.top(self.line(item))),
            size(self.width, self.height),
        )
    }

    /// The line at `y`, or the first one under it: as many as there are lines past the last.
    pub fn line_at(&self, y: Pixels) -> usize {
        let after = self.groups.partition_point(|group| group.top <= y);
        let Some(group) = after.checked_sub(1).map(|at| &self.groups[at]) else {
            return 0;
        };
        let end = self.groups.get(after).map_or(self.lines, |next| next.line);
        let down = (y - group.top - self.heading).max(px(0.));
        (group.line + (down / (self.height + self.gap)) as usize).min(end)
    }

    /// The lines between `top` and `bottom`.
    pub fn lines_in(&self, top: Pixels, bottom: Pixels) -> Range<usize> {
        let end = self.line_at(bottom);
        let cut = end < self.lines && self.top(end) < bottom;
        self.line_at(top)..end + usize::from(cut)
    }

    /// The items of `lines`.
    pub fn items_of(&self, lines: Range<usize>) -> Range<usize> {
        let first = |line: usize| match line < self.lines {
            true => self.item(line, 0),
            false => self.count,
        };
        first(lines.start)..first(lines.end)
    }

    /// The groups whose heading is between `top` and `bottom`, and where it is: the first stays at
    /// `top` while its items pass under it, until the end of its group pushes it away.
    pub fn headings_in(&self, top: Pixels, bottom: Pixels) -> Vec<(usize, Pixels)> {
        let first = self.groups.partition_point(|group| group.top <= top);
        let end = self.groups.partition_point(|group| group.top < bottom);
        (first.saturating_sub(1)..end)
            .map(|at| {
                let next = self.groups.get(at + 1).map_or(self.length, |next| next.top);
                let own = self.groups[at].top;
                (at, own.max(top.min(next - self.heading)))
            })
            .collect()
    }
}
