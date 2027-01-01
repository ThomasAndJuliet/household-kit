// SPDX-License-Identifier: GPL-3.0-only

//! How much width the rows of a group need that choose their arrangement
//! together (`crate::view::Group::alike`).
//!
//! Each arrangement is one column, and one of its rows is measured for them
//! all ([`Child::measured_by_rows`]). So the group's choice costs the same
//! however long it is. What is kept of a row's width, and what may differ
//! between two rows, is said here ([`RowWidths`]). Nothing here knows of the
//! list's scroller.

use super::*;
use crate::said::Name;
use std::cell::RefCell;

#[cfg(test)]
thread_local! {
    /// How many rows were measured for their column on this thread.
    static PROBES: Cell<usize> = const { Cell::new(0) };
}

/// Widths that should agree between rows. A named slot ends the descent:
/// the text or controls inside it can differ without changing its width.
#[derive(Default)]
pub(super) struct RowWidths {
    slots: Vec<(Option<crate::said::Width>, f32)>,
    pub(super) least: f32,
}

impl RowWidths {
    // Measured text need not end on a whole pixel. Use the same
    // tolerance as the planner after adding the deficits to the floors.
    pub(super) fn agrees_with(&self, other: &Self) -> bool {
        (self.least - other.least).abs() <= FIT_EPSILON
            && self.slots.len() == other.slots.len()
            && self
                .slots
                .iter()
                .zip(&other.slots)
                .all(|((a, x), (b, y))| a == b && (x - y).abs() <= FIT_EPSILON)
    }

    pub(super) fn of<Message>(part: &Part<'_, Message>, level: Level, renderer: &Renderer) -> Self {
        let mut widths = Self::default();
        widths.least = widths.measure(part, level, renderer, Sides::NONE);
        widths
    }

    // Only the amount by which short words fall short of their named floor
    // needs adding. Keep the engine's own measurement for gaps, insets,
    // overhangs, fixed parts and caps.
    fn measure<Message>(
        &mut self,
        part: &Part<'_, Message>,
        level: Level,
        renderer: &Renderer,
        room: Sides,
    ) -> f32 {
        use crate::said::Width;
        if part.is_hidden(level) {
            return 0.0;
        }
        let words = part.note().words;
        let size = part.measured_in(level, renderer, room);
        let fixed = part.sharing().weight == 0.0;
        let natural = if fixed {
            size.preferred.width
        } else {
            size.minimum.width
        };
        if fixed || words.wide.is_some() {
            self.slots.push((words.width, natural));
            return natural;
        }
        let mut least = natural;
        match part.structure() {
            Structure::Composition(c) => {
                let row = c.arrangement() == Arrangement::Row;
                for (i, child) in c.children().iter().enumerate() {
                    let beside = part.room_inside(level, i, room);
                    let width = self.measure(child, level, renderer, beside);
                    if row {
                        let given = child.measured_in(level, renderer, beside);
                        let before = if child.sharing().weight == 0.0 {
                            given.preferred.width
                        } else {
                            given.minimum.width
                        };
                        least += (width - before).max(0.0);
                    } else {
                        least = least.max(width);
                    }
                }
            }
            Structure::Frame(frame) => {
                let inside = self.measure(
                    frame.content(),
                    level,
                    renderer,
                    part.room_inside(level, 0, room),
                );
                least = least.max(inside + frame.padding().x());
            }
            Structure::Forms(forms) => {
                least = least.max(self.measure(forms.select(level), level, renderer, room));
            }
            Structure::Leaf(_) | Structure::OwnRoot(_) | Structure::Scroller(_) => {
                if !matches!(words.width, Some(Width::Shrinks { .. })) {
                    self.slots.push((words.width, natural));
                }
            }
        }
        if let Some(Width::Shrinks { floor, .. }) = words.width {
            let floor = floor.pixels().min(part.sharing().cap);
            self.slots.push((words.width, floor));
            least = least.max(floor);
        }
        least
    }
}

impl<'a, Message: 'a> Child<'a, Message> {
    /// This column of the rows of `group`, as wide as the first of `rows` needs, with
    /// `inset` beside it. That does not depend on the width offered. It is kept for the
    /// layout pass and no longer: fonts and the scale can change between two.
    ///
    /// Which row is the first changes as the list is scrolled. So rows that differ would
    /// change their arrangement at one width, under the reader's eyes. That is a
    /// mistake in the view: a development build is given the other rows too, and
    /// stops at the first group that has such a row, as it does at two parts of one
    /// name (`alike`).
    pub(crate) fn measured_by_rows(self, group: Name, rows: Vec<Self>, inset: f32) -> Self {
        let kept = RefCell::new(Vec::new());
        let is_row = |row: &Self| matches!(row.part.note().in_list, Some(InList::Item(..)));
        let mut rows = rows.into_iter().filter(is_row);
        let Some(row) = rows.next() else {
            return self;
        };
        let others: Vec<_> = rows.collect();
        self.in_list(InList::Together)
            .with_measurement(move |level, renderer| {
                let pass = answers::pass();
                if pass.is_some()
                    && let Some((_, _, size)) = kept
                        .borrow()
                        .iter()
                        .find(|(p, l, _)| *p == pass && *l == level)
                {
                    return *size;
                }
                #[cfg(test)]
                PROBES.set(PROBES.get() + 1);
                let widths = RowWidths::of(&row.part, level, renderer);
                debug_assert!(
                    is_speculative()
                        || others.iter().all(|other| {
                            widths.agrees_with(&RowWidths::of(&other.part, level, renderer))
                        }),
                    "the rows of the group {group:?} keep different widths in one arrangement: \
                     give what differs a named width (`wide`), or let it shrink (`shrinks_to`)",
                );
                let width = widths.least + inset;
                // A growing column in a vertical scroller takes the width offered
                // and its actual planned height. No row height is a shared floor.
                let size = Size::new(width, 0.0);
                let answer = MeasuredSize {
                    minimum: size,
                    preferred: size,
                };
                if pass.is_some() {
                    let mut kept = kept.borrow_mut();
                    kept.retain(|(p, _, _)| *p == pass);
                    kept.push((pass, level, answer));
                }
                answer
            })
    }
}

#[cfg(test)]
#[path = "layout_row_widths_tests.rs"]
mod tests;
