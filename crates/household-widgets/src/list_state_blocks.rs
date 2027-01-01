// SPDX-License-Identifier: GPL-3.0-only

//! What a list knows of all its items, and how little of it a view has to look at.
//!
//! An application gives a long group its vector ([`Rows`]), a persistent one
//! (`imbl::Vector`). Such a vector keeps its items in leaves of up to 64, and one
//! that is changed shares every leaf that was not touched with the one before. The
//! list keeps the vector that it was given in the view before and looks which leaves
//! the new one shares with it ([`Rows::compare`]). Of a leaf that is shared nothing
//! has to be asked again.
//!
//! **Why that is safe.** The list holds the old vector. So its leaves are there, no
//! other can have their addresses, and none can be changed in place, as each has two
//! owners. A leaf of the new vector that has the address and the length of an old one
//! is that leaf. A very small vector has no leaves of its own: its items are in the
//! vector itself, so the one kept and the one given never share them, and they count
//! as changed. No address is kept: both vectors are asked for theirs, side by side.
//!
//! **What is kept of a leaf** is a [`Block`]: the keys of its items, which of them are
//! shown, and how long each was when it was laid out last. A leaf that changed gets a
//! new one, and an item's length goes along with its key. Where a leaf changed and its
//! keys did not, as when the text of an item grows, the block stays.
//!
//! **What can be wrong.** What an item looks like is never kept, so nothing old can be
//! seen of it. A key and whether an item is shown are worked out from the item and one
//! value beside it, by functions that can capture nothing, and that value is compared.
//!
//! A group's items that are given whole ([`Group::items`](crate::view::Group::items)) make
//! one block. So everything below is one thing for both ([`Items`]).

use crate::said::Name;
use imbl::Vector;
use std::any::Any;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// How long an item is taken to be while none was ever laid out, in pixels: a
/// line of text and the room round it. An item is mostly longer, and then more
/// of them are built the first time than are needed.
const LIKELY_LENGTH: f32 = 40.0;

/// The rows of a long group ([`Group::rows`](crate::view::Group::rows)): the
/// application's vector, how a row's key is made, and which rows are shown.
///
/// It borrows the vector for as long as the view lives. So the vector is one that the
/// application keeps, and changes where its data changes: one that is made in the
/// view does not compile, and would have the list look at every row each time.
///
/// ```compile_fail
/// # use household_widgets::view::{Group, Kind, Label, Rows};
/// fn trees<'a>(names: &[String]) -> Group<'a, ()> {
///     let made_here: imbl::Vector<String> = names.iter().cloned().collect();
///     Group::new(Kind::RowList, "trees")
///         .rows(Rows::of(&made_here, |name| name.clone()), |name| Label::new(name.as_str()))
/// }
/// ```
pub struct Rows<'a, T, K, W = ()> {
    of: &'a Vector<T>,
    by: &'a W,
    how: How<T, K, W>,
}

/// How a row's key is made and whether it is shown.
struct How<T, K, W> {
    key: fn(&T) -> K,
    shown: fn(&W, &T) -> bool,
}

impl<T, K, W> Clone for How<T, K, W> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, K, W> Copy for How<T, K, W> {}

impl<'a, T, K> Rows<'a, T, K> {
    /// The rows of this vector, each known by its `key`, which is made from the thing
    /// and not from its place. All are shown.
    ///
    /// **What the application promises.** The list asks `key` again only of rows that
    /// were put into the vector since the last view. `key` captures nothing, and two
    /// things that would still make its answer another are for the application to
    /// leave alone:
    ///
    /// - A row is not changed inside itself, through a `RefCell`, a lock or an atomic
    ///   in it, also behind an `Arc`. One that changes is put into the vector again.
    /// - `key` reads no clock and no static.
    ///
    /// Where a promise is broken the row keeps its old key: [`ListState::reveal`]
    /// with the new one finds nothing. What a row that is built looks like, and what it
    /// sends, is right all the same, as its part is made in every view.
    ///
    /// [`ListState::reveal`]: super::ListState::reveal
    pub fn of(vector: &'a Vector<T>, key: fn(&T) -> K) -> Self {
        Self {
            of: vector,
            by: &(),
            how: How {
                key,
                shown: |(), _| true,
            },
        }
    }

    /// Of these, those that `shown` says are shown, and the others hidden, as a filter
    /// does: a hidden row keeps its place among the others.
    ///
    /// All that decides besides the row is in `by`. The list keeps a copy of it and
    /// asks every row again when it is another. `shown` captures nothing, so what it
    /// needs has to be given there.
    ///
    /// The promises of [`Rows::of`] hold for `shown` and for `by` too: neither is
    /// `by` changed inside itself, nor does `shown` read a clock or a static. Where
    /// one is broken a row stays hidden, or shown, as it was, and is counted so for a
    /// screen reader.
    ///
    /// **What `by` costs.** It is compared in every view, and copied in each in which
    /// the vector or `by` is another. The words of a search cost nothing to speak of. A
    /// set of thousands of ids would cost its whole size each time, so it goes in an
    /// `Arc` that is replaced when the set changes: two that are the same `Arc` are
    /// compared by their address, if what is in it is [`Eq`].
    ///
    /// ```compile_fail
    /// # use household_widgets::view::Rows;
    /// fn found<'a>(names: &'a imbl::Vector<String>, words: &'a String) {
    ///     let rows = Rows::of(names, |name| name.clone());
    ///     rows.shown_by(&(), |(), name| name.contains(words.as_str()));
    /// }
    /// ```
    pub fn shown_by<W>(self, by: &'a W, shown: fn(&W, &T) -> bool) -> Rows<'a, T, K, W> {
        Rows {
            of: self.of,
            by,
            how: How {
                key: self.how.key,
                shown,
            },
        }
    }
}

/// What a list keeps of a group's rows from one view to the next.
struct Kept<T, K, W> {
    of: Vector<T>,
    by: W,
    how: How<T, K, W>,
    /// One for each leaf of the vector, in their order.
    blocks: Vec<Block>,
}

/// What a list keeps of what one group was given, whatever its type is.
pub(crate) type KeptOf = Box<dyn Any>;

impl<'a, T, K, W> Rows<'a, T, K, W>
where
    T: Clone + 'static,
    K: Into<Name> + 'static,
    W: Clone + PartialEq + 'static,
{
    /// How many there are, hidden or not.
    pub(crate) fn len(&self) -> usize {
        self.of.len()
    }

    /// The row of this number.
    pub(crate) fn get(&self, number: usize) -> Option<&'a T> {
        self.of.get(number)
    }

    /// The blocks of these rows, where `before` is what was kept of them in the view
    /// before, and what to keep now. What was kept of rows of other types is no help,
    /// and all are asked.
    pub(crate) fn compare(&self, before: Option<KeptOf>) -> (Vec<Block>, KeptOf) {
        let before = before.and_then(|before| before.downcast::<Kept<T, K, W>>().ok());
        let same_key = |kept: &Kept<T, K, W>| std::ptr::fn_addr_eq(kept.how.key, self.how.key);
        let before = before.filter(|kept| same_key(kept));
        let same_filter = before.as_ref().is_some_and(|kept| {
            std::ptr::fn_addr_eq(kept.how.shown, self.how.shown) && kept.by == *self.by
        });
        let before = match before {
            Some(kept) if same_filter && kept.of.ptr_eq(self.of) => {
                return (kept.blocks.clone(), kept);
            }
            before => before,
        };
        let old = before.as_ref().map(|kept| {
            let leaves = kept.of.leaves().map(<[T]>::as_ptr_range);
            leaves.zip(&kept.blocks).collect::<HashMap<_, _>>()
        });
        let old_blocks = before.as_ref().map(|kept| kept.blocks.as_slice());
        let leaves = self.of.leaves().enumerate().map(|(at, leaf)| {
            let shown = || leaf.iter().map(|row| (self.how.shown)(self.by, row));
            let shared = old.as_ref().and_then(|old| old.get(&leaf.as_ptr_range()));
            match shared {
                Some(block) if same_filter => (*block).clone(),
                Some(block) => block.with_shown(shown()),
                None => {
                    let keys = leaf.iter().map(|row| (self.how.key)(row).into());
                    // One that was changed in place stands where it stood.
                    let there = old_blocks.and_then(|blocks| blocks.get(at));
                    Block::new(keys.collect(), shown(), there)
                }
            }
        });
        let blocks: Vec<_> = leaves.collect();
        let kept = Kept {
            of: self.of.clone(),
            by: self.by.clone(),
            how: self.how,
            blocks: blocks.clone(),
        };
        (blocks, Box::new(kept))
    }
}

/// Some items of a group that follow one another: those of one leaf of its vector, or
/// all of them where they are given whole.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    keys: Rc<Keys>,
    shown: Rc<Shown>,
}

/// The keys of a block's items, and what is known of each. It is shared by all the
/// views in which the items are the same.
#[derive(Debug)]
struct Keys {
    names: Box<[Name]>,
    /// How long each was when it was laid out last. None of one that never was.
    lengths: Box<[Cell<Option<f32>>]>,
    /// Counts the changes of the lengths.
    changes: Cell<u64>,
}

impl Keys {
    fn length(&self, at: usize) -> Option<f32> {
        self.lengths.get(at)?.get()
    }

    fn set_length(&self, at: usize, length: f32) {
        if let Some(known) = self.lengths.get(at)
            && known.get() != Some(length)
        {
            known.set(Some(length));
            self.changes.set(self.changes.get().wrapping_add(1));
        }
    }
}

/// Which items of a block are shown, and what the lengths of the block come to.
#[derive(Debug)]
struct Shown {
    each: Box<[bool]>,
    count: usize,
    /// The sums, and how many changes of the lengths there had been when they were
    /// made.
    sums: Cell<Option<(u64, Sums)>>,
}

/// What the lengths of some items come to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sums {
    /// Those that are known, of hidden items too, and how many those are.
    known: f64,
    known_count: usize,
    /// Those of the items that are shown, and how many of these are not known.
    shown: f64,
    shown_unknown: usize,
}

impl Sums {
    fn add(&mut self, length: Option<f32>, is_shown: bool) {
        if let Some(length) = length.map(f64::from) {
            self.known += length;
            self.known_count += 1;
            self.shown += if is_shown { length } else { 0.0 };
        } else if is_shown {
            self.shown_unknown += 1;
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            known: self.known + other.known,
            known_count: self.known_count + other.known_count,
            shown: self.shown + other.shown,
            shown_unknown: self.shown_unknown + other.shown_unknown,
        }
    }

    /// The mean of those that are known, or none where none is.
    fn mean(self) -> Option<f32> {
        (self.known_count > 0).then(|| to_f32(self.known / to_f64(self.known_count)))
    }

    /// How long the items shown are, one that is not known taken to be `likely` long.
    fn length(self, likely: f32) -> f64 {
        self.shown + to_f64(self.shown_unknown) * f64::from(likely)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a length on the screen, which the toolkit has as f32"
)]
fn to_f32(length: f64) -> f32 {
    length as f32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a number of items, of which there are less than 2^52"
)]
fn to_f64(count: usize) -> f64 {
    count as f64
}

impl Block {
    /// The items of these `keys`, each `shown` or not. Where the block `there` says the
    /// same it is that one.
    pub(crate) fn new(
        keys: Vec<Name>,
        shown: impl Iterator<Item = bool>,
        there: Option<&Self>,
    ) -> Self {
        if let Some(there) = there
            && *there.keys.names == *keys
        {
            return there.with_shown(shown);
        }
        let keys = Keys {
            lengths: keys.iter().map(|_| Cell::default()).collect(),
            names: keys.into(),
            changes: Cell::default(),
        };
        Self {
            keys: Rc::new(keys),
            shown: Rc::new(Shown::of(shown)),
        }
    }

    /// The same items, each `shown` or not.
    fn with_shown(&self, shown: impl Iterator<Item = bool>) -> Self {
        let shown = Shown::of(shown);
        Self {
            keys: self.keys.clone(),
            shown: if shown.each == self.shown.each {
                self.shown.clone()
            } else {
                Rc::new(shown)
            },
        }
    }

    fn len(&self) -> usize {
        self.keys.names.len()
    }

    fn is_shown(&self, at: usize) -> bool {
        self.shown.each.get(at).copied().unwrap_or_default()
    }

    /// What the lengths of all its items come to.
    fn sums(&self) -> Sums {
        let changes = self.keys.changes.get();
        match self.shown.sums.get() {
            Some((then, sums)) if then == changes => sums,
            _ => {
                let sums = self.sums_of(0..self.len());
                self.shown.sums.set(Some((changes, sums)));
                sums
            }
        }
    }

    /// What the lengths of these of its items come to.
    fn sums_of(&self, items: Range<usize>) -> Sums {
        let mut sums = Sums::default();
        for at in items {
            sums.add(self.keys.length(at), self.is_shown(at));
        }
        sums
    }

    /// How many of these of its items are shown.
    fn count_of(&self, items: Range<usize>) -> usize {
        let shown = self.shown.each.get(items).unwrap_or_default();
        shown.iter().filter(|is_shown| **is_shown).count()
    }
}

impl Shown {
    fn of(shown: impl Iterator<Item = bool>) -> Self {
        let each: Box<[bool]> = shown.collect();
        Self {
            count: each.iter().filter(|is_shown| **is_shown).count(),
            each,
            sums: Cell::default(),
        }
    }
}

/// Where the item of a key is: in which block's keys, and there at which place.
#[derive(Clone, Debug)]
struct Spot {
    keys: Rc<Keys>,
    at: usize,
}

/// Every item of a list as one view of it has them, hidden or not, in their order.
/// An item is told by its number in the whole list, or by its key.
///
/// It does not change but for the lengths, and the next view's shares with it
/// whatever is the same.
#[derive(Clone, Debug, Default)]
pub(crate) struct Items {
    groups: Vec<GroupOf>,
    /// The blocks of all the groups, each with the number of its first item.
    blocks: Vec<(usize, Block)>,
    /// From an item's key to where it is, and of two of one key the first.
    spots: imbl::HashMap<Name, Spot>,
    /// The keys that more than one item has, each once.
    twice: Rc<[Name]>,
}

/// One group of a list.
#[derive(Clone, Debug)]
struct GroupOf {
    id: Name,
    /// The numbers of its items.
    items: Range<usize>,
    /// How long one of its items is taken to be that was never laid out: what the
    /// others have been, or else those of the whole list.
    likely: f32,
}

/// What a run of items comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Length {
    /// How many of them are shown.
    pub(crate) shown: usize,
    /// How long those are together, with the gaps between them.
    pub(crate) length: f32,
}

impl Items {
    /// The items of these groups, each with its id and its blocks, where `before` are
    /// those of the view before.
    ///
    /// What is looked at is the number of blocks, and the items in those that are new
    /// or gone.
    pub(crate) fn after(before: &Self, given: Vec<(Name, Vec<Block>)>) -> Self {
        let mut items = Self::default();
        let mut end = 0;
        for (id, blocks) in given {
            let start = end;
            for block in blocks {
                let first = end;
                end += block.len();
                items.blocks.push((first, block));
            }
            items.groups.push(GroupOf {
                id,
                items: start..end,
                likely: LIKELY_LENGTH,
            });
        }
        items.find_spots(before);
        items.estimate();
        items
    }

    /// One group of these keys, each shown or not.
    #[cfg(test)]
    pub(crate) fn for_test(id: &'static str, items: Vec<(Name, bool)>) -> Self {
        let keys = items.iter().map(|(key, _)| key.clone()).collect();
        let block = Block::new(keys, items.iter().map(|(_, is_shown)| *is_shown), None);
        Self::after(&Self::default(), vec![(id.into(), vec![block])])
    }

    /// The same items in the next view.
    #[cfg(test)]
    pub(super) fn again(&self) -> Self {
        let of = |group: &GroupOf| {
            let its = self
                .blocks
                .iter()
                .filter(|(at, _)| group.items.contains(at));
            (
                group.id.clone(),
                its.map(|(_, block)| block.clone()).collect(),
            )
        };
        Self::after(self, self.groups.iter().map(of).collect())
    }

    /// Fill in where each key is, and give what is new the lengths known by their keys.
    fn find_spots(&mut self, before: &Self) {
        let address = |(_, block): &(usize, Block)| Rc::as_ptr(&block.keys);
        let old: HashSet<_> = before.blocks.iter().map(address).collect();
        let now: HashSet<_> = self.blocks.iter().map(address).collect();
        let is_new = |block: &&(usize, Block)| !old.contains(&address(block));
        let is_gone = |block: &&(usize, Block)| !now.contains(&address(block));
        let mut count = 0;
        for (_, block) in self.blocks.iter().filter(is_new) {
            count += block.len();
            for (at, name) in block.keys.names.iter().enumerate() {
                let known = before.spots.get(name);
                if let Some(length) = known.and_then(|spot| spot.keys.length(spot.at)) {
                    block.keys.set_length(at, length);
                }
            }
        }
        // One block in two places gives each of its keys twice. Where a key was given
        // twice before, the one that is found may be gone and the other not.
        let is_simple = before.twice.is_empty() && now.len() == self.blocks.len();
        // To put every key in is less work than to take most of them out first.
        if is_simple && 2 * count < self.len() {
            let mut spots = before.spots.clone();
            for (_, block) in before.blocks.iter().filter(is_gone) {
                for name in &block.keys.names {
                    spots.remove(name);
                }
            }
            let mut new = self.blocks.iter().filter(is_new);
            if new.all(|(_, block)| put_in(&mut spots, block, |_| ())) {
                self.spots = spots;
                return;
            }
        }
        let mut twice = Vec::new();
        let mut met = HashSet::new();
        for (_, block) in &self.blocks {
            put_in(&mut self.spots, block, |name| {
                if met.insert(name.clone()) {
                    twice.push(name.clone());
                }
            });
        }
        self.twice = twice.into();
    }

    /// Say of each group how long one of its items is taken to be.
    fn estimate(&mut self) {
        let sums = |blocks: &[(usize, Block)]| {
            let sums = blocks.iter().map(|(_, block)| block.sums());
            sums.fold(Sums::default(), Sums::and)
        };
        let all = sums(&self.blocks).mean().unwrap_or(LIKELY_LENGTH);
        for group in &mut self.groups {
            let start = self
                .blocks
                .partition_point(|(first, _)| *first < group.items.start);
            let end = self
                .blocks
                .partition_point(|(first, _)| *first < group.items.end);
            let its = self.blocks.get(start..end).unwrap_or_default();
            group.likely = sums(its).mean().unwrap_or(all);
        }
    }

    /// How many there are.
    pub(crate) fn len(&self) -> usize {
        self.groups.last().map_or(0, |group| group.items.end)
    }

    /// The keys that more than one item has, each once.
    pub(crate) fn given_twice(&self) -> &[Name] {
        &self.twice
    }

    /// The numbers of the items of the first group of this id.
    pub(super) fn of_group(&self, id: &Name) -> Option<Range<usize>> {
        let group = self.groups.iter().find(|group| group.id == *id)?;
        Some(group.items.clone())
    }

    /// The ids of the groups in their order, of those also that show nothing.
    pub(super) fn group_ids(&self) -> Vec<&Name> {
        self.groups.iter().map(|group| &group.id).collect()
    }

    /// The block that has the item of this number, and where in it.
    fn spot(&self, number: usize) -> Option<(&Block, usize)> {
        let at = self.blocks.partition_point(|(first, _)| *first <= number);
        let (first, block) = self.blocks.get(at.checked_sub(1)?)?;
        let at = number.checked_sub(*first)?;
        (at < block.len()).then_some((block, at))
    }

    /// Whether there is an item of this key.
    pub(super) fn has(&self, key: &Name) -> bool {
        self.spots.contains_key(key)
    }

    /// The number of the item of this key, and of two of one key the first's.
    pub(super) fn number(&self, key: &Name) -> Option<usize> {
        let spot = self.spots.get(key)?;
        let mut blocks = self.blocks.iter();
        let (first, _) = blocks.find(|(_, block)| Rc::ptr_eq(&block.keys, &spot.keys))?;
        Some(first + spot.at)
    }

    /// The key of the item of this number.
    pub(crate) fn key(&self, number: usize) -> Option<&Name> {
        let (block, at) = self.spot(number)?;
        block.keys.names.get(at)
    }

    pub(crate) fn is_shown(&self, number: usize) -> bool {
        self.spot(number)
            .is_some_and(|(block, at)| block.is_shown(at))
    }

    /// The parts of blocks that these items are: each block, with the number of its
    /// first item and which of its items are among them.
    fn parts(
        &self,
        items: Range<usize>,
    ) -> impl DoubleEndedIterator<Item = (usize, &Block, Range<usize>)> {
        let from = self
            .blocks
            .partition_point(|(first, block)| first + block.len() <= items.start);
        let to = self.blocks.partition_point(|(first, _)| *first < items.end);
        let blocks = self.blocks.get(from..to).unwrap_or_default();
        blocks.iter().map(move |(first, block)| {
            let its = items.start.saturating_sub(*first)..(items.end - first).min(block.len());
            (*first, block, its)
        })
    }

    /// The number of the first of these items that is shown.
    pub(crate) fn first_shown(&self, items: Range<usize>) -> Option<usize> {
        let mut parts = self.parts(items);
        parts.find_map(|(first, block, mut its)| {
            let at = (block.shown.count > 0).then(|| its.find(|at| block.is_shown(*at)))??;
            Some(first + at)
        })
    }

    /// The number of the last of these items that is shown.
    pub(super) fn last_shown(&self, items: Range<usize>) -> Option<usize> {
        let mut parts = self.parts(items).rev();
        parts.find_map(|(first, block, mut its)| {
            let at = (block.shown.count > 0).then(|| its.rfind(|at| block.is_shown(*at)))??;
            Some(first + at)
        })
    }

    /// How long one of the group that has the item of this number is taken to be, if
    /// it was never laid out.
    fn likely(&self, number: usize) -> f32 {
        let at = self
            .groups
            .partition_point(|group| group.items.end <= number);
        self.groups
            .get(at)
            .map_or(LIKELY_LENGTH, |group| group.likely)
    }

    /// How long the item of this number is as far as is known. A hidden one has no
    /// length.
    pub(crate) fn length(&self, number: usize) -> f32 {
        match self.spot(number) {
            Some((block, at)) if block.is_shown(at) => {
                let known = block.keys.length(at);
                known.unwrap_or_else(|| self.likely(number))
            }
            _ => 0.0,
        }
    }

    /// The item of this number was laid out this long.
    pub(super) fn laid_out(&self, number: usize, length: f32) {
        if let Some((block, at)) = self.spot(number) {
            block.keys.set_length(at, length);
        }
    }

    /// How many items are shown before the one of this number: which one of those it
    /// is, counted from 0. For [`Self::len`], how many are shown in all.
    #[cfg(feature = "a11y")]
    pub(crate) fn shown_before(&self, number: usize) -> usize {
        let counts = self.parts(0..number).map(|(_, block, its)| {
            if its == (0..block.len()) {
                block.shown.count
            } else {
                block.count_of(its)
            }
        });
        counts.sum()
    }

    /// How long those of these items that are shown are together, with this `gap`
    /// between them. They are of one group.
    pub(crate) fn length_of(&self, items: Range<usize>, gap: f32) -> Length {
        let likely = self.likely(items.start);
        let (mut shown, mut length) = (0, 0.0);
        for (_, block, its) in self.parts(items) {
            let (count, sums) = if its == (0..block.len()) {
                (block.shown.count, block.sums())
            } else {
                (block.count_of(its.clone()), block.sums_of(its))
            };
            shown += count;
            length += sums.length(likely);
        }
        let gaps = to_f64(shown.saturating_sub(1)) * f64::from(gap);
        Length {
            shown,
            length: to_f32(length + gaps),
        }
    }

    /// The number of the first item in a run of these that ends below `down`,
    /// reckoned from the run's top, or of its last. None where it shows none.
    /// They are of one group.
    pub(super) fn number_at(&self, items: Range<usize>, gap: f32, down: f32) -> Option<usize> {
        let likely = self.likely(items.start);
        let (down, gap) = (f64::from(down), f64::from(gap));
        // Where the next item begins.
        let mut top = 0.0;
        let mut last = None;
        for (first, block, its) in self.parts(items) {
            let count = block.shown.count;
            if count == 0 {
                continue;
            }
            let after = top + block.sums().length(likely) + to_f64(count) * gap;
            let is_whole = its == (0..block.len());
            if is_whole && after - gap <= down {
                top = after;
                let mut its = its;
                last = its.rfind(|at| block.is_shown(*at)).map(|at| first + at);
                continue;
            }
            for at in its.filter(|at| block.is_shown(*at)) {
                let end = top + f64::from(block.keys.length(at).unwrap_or(likely));
                last = Some(first + at);
                if end > down {
                    return last;
                }
                top = end + gap;
            }
        }
        last
    }
}

/// Put the keys of `block` in `spots`, and say whether none was there already. One that
/// was keeps its place there, and `again` is told of it.
fn put_in(
    spots: &mut imbl::HashMap<Name, Spot>,
    block: &Block,
    mut again: impl FnMut(&Name),
) -> bool {
    let mut are_new = true;
    for (at, name) in block.keys.names.iter().enumerate() {
        let spot = Spot {
            keys: block.keys.clone(),
            at,
        };
        if let Some(there) = spots.insert(name.clone(), spot) {
            spots.insert(name.clone(), there);
            again(name);
            are_new = false;
        }
    }
    are_new
}

#[cfg(test)]
#[path = "list_state_blocks_tests.rs"]
mod tests;
