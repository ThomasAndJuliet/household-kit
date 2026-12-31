// SPDX-License-Identifier: GPL-3.0-only

//! Parts of one holder that were given the same name.
//!
//! A named part keeps its state by its name (`kept`), and a menu is known by it. Two parts
//! with one name could not be told apart by it: what is typed into the one would go into
//! the other as soon as the first of them went. So the name is neither's. Each is known by
//! where it stands instead: in which stage, at which place, and as which of how many. While
//! nothing of that changes a person can type into any of them; and where anything does, each
//! begins afresh, and takes nothing that another left.
//!
//! It is a mistake in the view. A development build stops at it, and
//! [`View::problems`](crate::view::View::problems) reports it
//! ([`Mistake::NamePathUsedTwice`](crate::problem::Mistake::NamePathUsedTwice)).
//!
//! The holder is the nearest named part round them, or the view: the names between a part and
//! it are none, so that two parts in two rows with no name can have one name path too. The
//! names in a holder are read once, as it is rendered (`Alike::in_holder`), and each part of
//! the view is in one holder: so a view is walked once.

use super::*;

/// A name that several parts of one holder have.
pub(super) struct Alike<'n> {
    name: &'n str,
    /// How many have it.
    parts: usize,
    /// How many of them were rendered already.
    rendered: Cell<usize>,
}

impl<'n> Alike<'n> {
    /// The names that several parts have in the view whose stage is `root`, with no named part
    /// round them.
    pub(super) fn in_view<'a, Message>(
        root: &'n Part<'a, Message>,
        level: Level,
        plan: &GeometryPlan,
        view: &str,
    ) -> Vec<Self> {
        match &root.note().name {
            Some(_) => Vec::new(),
            None => Self::in_holder(root, level, plan, view),
        }
    }

    /// The names that more than one part has of those that `holder` shows in `plan`, which it
    /// made at `level`. `known` is what the holder is known by.
    pub(super) fn in_holder<'a, Message>(
        holder: &'n Part<'a, Message>,
        level: Level,
        plan: &GeometryPlan,
        known: &str,
    ) -> Vec<Self> {
        let mut names = Vec::new();
        names_in(holder, level, plan, &mut names);
        names.sort_unstable();
        let alike: Vec<Self> = names
            .chunk_by(|one, next| one == next)
            .filter_map(|same| match same {
                [name, _, ..] => Some(Self {
                    name,
                    parts: same.len(),
                    rendered: Cell::new(0),
                }),
                _ => None,
            })
            .collect();
        debug_assert!(
            alike.is_empty() || is_speculative() || is_expected(),
            "{} parts are named {:?} in one holder, {:?}: name them differently, or what holds them",
            alike.first().map_or(0, |alike| alike.parts),
            alike.first().map_or("", |alike| alike.name),
            // Without the view's own key
            known.split_once('/').map_or("the view", |(_, path)| path),
        );
        alike
    }

    /// What the next part with this name is known by, which stands `at` that place of the
    /// view's stage numbered `stage`: nothing that a name alone would be.
    pub(super) fn next(&self, round: &str, stage: usize, at: &Path) -> String {
        let which = self.rendered.get();
        self.rendered.set(which + 1);
        let (name, parts, at) = (self.name, self.parts, at.steps());
        format!("{round}/{name}:{which} of {parts} at {stage} {at:?}")
    }

    /// Whether this is the name `name`.
    pub(super) fn is(&self, name: &str) -> bool {
        self.name == name
    }
}

/// Add to `names` those of the parts that `holder` shows in `plan`, but for what is in a
/// named one. An item of a list is known by its key and not by its name (`Keys::of`).
fn names_in<'n, 'a, Message>(
    holder: &'n Part<'a, Message>,
    level: Level,
    plan: &GeometryPlan,
    names: &mut Vec<&'n str>,
) {
    let mut holder = holder;
    while let Structure::Forms(forms) = holder.structure() {
        holder = forms.select(level);
    }
    // A part that is hidden has no place in it
    for placed in &plan.children {
        let (part, level) = match holder.structure() {
            Structure::OwnRoot(own) => match own.stage(placed.index) {
                Some(stage) => (stage.part(), stage.level(level)),
                None => continue,
            },
            _ => match holder.part_at(level, &[placed.index]) {
                Some(part) => (part, level),
                None => continue,
            },
        };
        let note = part.note();
        match &note.name {
            _ if matches!(note.in_list, Some(InList::Item(..))) => {}
            Some(name) => names.push(name.as_str()),
            None => names_in(part, level, &placed.geometry, names),
        }
    }
}

/// Whether a test shows two parts of one name on purpose, to see what a release build does.
#[cfg(not(test))]
fn is_expected() -> bool {
    false
}

#[cfg(test)]
pub(crate) use expected::{expect, is_expected};

#[cfg(test)]
mod expected {
    use std::cell::Cell;

    thread_local! {
        static EXPECTED: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) fn is_expected() -> bool {
        EXPECTED.get()
    }

    /// From here to the end of the test, a rendering goes on as in a release build.
    pub(crate) fn expect() {
        EXPECTED.set(true);
    }
}
