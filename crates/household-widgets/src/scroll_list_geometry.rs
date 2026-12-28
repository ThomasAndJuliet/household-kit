// SPDX-License-Identifier: GPL-3.0-only

//! A list's items: their order, extents and positions along its axis.
//!
//! A list has a main axis, along which its items follow one another and
//! its extent grows with their content, and a cross axis, whose size its
//! parent gives it. Each item has a stable key, a revision changed when
//! what it shows changes, and an extent along the main axis: exact once the
//! list has laid it out at the current cross size, estimated until then
//! ([`super::Estimate`]). Positions come from a [`Positions`] tree of
//! running sums, so one item's extent changes in O(log n), and the item at
//! an offset and the offset of an item are found in O(log n).
//!
//! The reader's place is an item and how far into it the view's start is
//! ([`Place`]). The list keeps it where it was across layouts: when an item
//! before the view turns out larger or smaller than estimated, or the text
//! rewraps, or items arrive before it, the scroll offset moves by the
//! difference, so what is in view stays put. A place is the same along
//! either axis, so it also survives the list turning.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;

use super::Reveal;
use super::estimate::{Estimate, EstimateClass, TextMetrics};

/// What the list is told of each item when it is brought up to date
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemSpec<K> {
    /// Unique within the list and stable while the item exists. Of items
    /// given one key, it means the first
    /// ([`ListState::keys_given_twice`](super::ListState::keys_given_twice))
    pub key: K,
    /// Changes whenever what the item shows changes; the item's estimate
    /// is asked for again only then
    pub revision: u64,
    pub class: EstimateClass,
    /// The room before it when another child is before it
    pub gap: f32,
    /// Whether it is shown: a hidden item takes no room and is never built
    pub shown: bool,
    /// Whether the keyboard can make it the list's target, as a row can
    /// and a heading cannot
    pub navigable: bool,
}

/// An item the application told otherwise than the list has it, at one sync
#[derive(Debug)]
struct Told<K> {
    /// Where it is among the items now
    index: usize,
    which: Which<K>,
    spec: ItemSpec<K>,
    estimate: Rc<Estimate>,
}

/// Which item one is, inside the list: its key, and how many items before it
/// have the same key. That is none, unless the application gave a key
/// twice; each item is then still one of its own, with its own extent and
/// widget state
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Which<K> {
    pub key: K,
    nth: usize,
}

impl<K> Which<K> {
    /// The item an application means by `key`
    pub fn first(key: K) -> Self {
        Self { key, nth: 0 }
    }
}

/// The reader's place: what stands at the view's start.
///
/// It says what was seen, and [`Geometry::offset_of_place`] decides by it
/// where the view stands when the item has another extent
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place<K> {
    which: Which<K>,
    /// From the item's start, past its gap, to the view's, in pixels:
    /// negative while the view starts in the room before the item
    pub into: f32,
    /// The item's extent then, its gap aside
    extent: f32,
    /// What that extent was laid out under; `None` if it was an estimate
    under: Option<Under>,
}

impl<K: Copy> Place<K> {
    /// The item's key
    pub fn key(&self) -> K {
        self.which.key
    }
}

/// What an item is laid out under: everything its extent depends on but the
/// item itself. An extent measured under one says nothing of the extent
/// under another
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Under {
    /// The size across the list; 0 before any layout
    cross: f32,
    metrics: TextMetrics,
    /// All the rest as one number: the fonts, the interface size, the
    /// renderer's own font and text size, the theme's spacing
    /// (`layout::surroundings`, the number a component's kept sizes are kept
    /// under)
    surroundings: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Item<K> {
    pub which: Which<K>,
    /// Its extent, the gap before it included: 0 while hidden
    pub extent: f32,
    /// What `extent` was laid out under, which is what holds now
    /// ([`Geometry::set_cross`]); `None` while it is an estimate
    under: Option<Under>,
    pub navigable: bool,
    /// The room before it, which its extent includes
    pub gap: f32,
    pub shown: bool,
    class: EstimateClass,
    /// The extent it was last laid out at before what holds now, and under
    /// what: going back to that (a drag back and forth, a panel opened and
    /// closed) needs no estimate
    previous: Option<(Under, f32)>,
    revision: u64,
    estimate: Rc<Estimate>,
    /// Its content's extent, as laid out elsewhere at the current cross size, if
    /// told: an estimate then needs only the room around it
    content: Option<f32>,
}

impl<K> Item<K> {
    /// Whether its extent was laid out, rather than estimated
    pub fn is_laid_out(&self) -> bool {
        self.under.is_some()
    }

    /// Whether all that `spec` tells is as it was
    fn is_as(&self, spec: &ItemSpec<K>) -> bool
    where
        K: PartialEq,
    {
        self.which.key == spec.key
            && self.shows_what(spec)
            && self.shown == spec.shown
            && self.navigable == spec.navigable
            && self.gap == spec.gap
    }

    /// Whether its content is what `spec` tells, so that its estimate and
    /// its extents hold
    fn shows_what(&self, spec: &ItemSpec<K>) -> bool {
        self.revision == spec.revision && self.class == spec.class
    }

    /// The room before it is `gap` now: its extents, which include it, are
    /// longer or shorter by as much
    fn set_gap(&mut self, gap: f32) {
        let by = gap - self.gap;
        self.gap = gap;
        if self.shown {
            self.extent += by;
        }
        if let Some((_, extent)) = &mut self.previous {
            *extent += by;
        }
    }

    /// Its extent without the gap before it
    fn content_extent(&self) -> f32 {
        (self.extent - self.gap).max(0.0)
    }
}

/// Running sums of the items' extents (a Fenwick tree): one changed,
/// a prefix summed and the item at an offset found, each in O(log n)
#[derive(Clone, Debug, Default)]
pub(crate) struct Positions {
    /// 1-based partial sums
    tree: Vec<f64>,
    values: Vec<f32>,
}

impl Positions {
    pub fn new(values: Vec<f32>) -> Self {
        let mut tree = vec![0.0; values.len() + 1];
        for (i, value) in values.iter().enumerate() {
            let i = i + 1;
            tree[i] += f64::from(*value);
            let parent = i + (i & i.wrapping_neg());
            if parent < tree.len() {
                tree[parent] += tree[i];
            }
        }
        Self { tree, values }
    }

    pub fn set(&mut self, index: usize, value: f32) {
        let delta = f64::from(value) - f64::from(self.values[index]);
        self.values[index] = value;
        if delta == 0.0 {
            return;
        }
        let mut i = index + 1;
        while i < self.tree.len() {
            self.tree[i] += delta;
            i += i & i.wrapping_neg();
        }
    }

    /// The sum of the first `count` values
    pub fn prefix(&self, count: usize) -> f32 {
        let mut i = count.min(self.values.len());
        let mut sum = 0.0;
        while i > 0 {
            sum += self.tree[i];
            i -= i & i.wrapping_neg();
        }
        sum as f32
    }

    pub fn total(&self) -> f32 {
        self.prefix(self.values.len())
    }

    /// The item `offset` falls in: the one whose span holds it, past any
    /// of no extent; the last at or past the end
    pub fn find(&self, offset: f32) -> usize {
        let n = self.values.len();
        if n == 0 {
            return 0;
        }
        let mut position = 0usize;
        let mut remaining = f64::from(offset.max(0.0));
        let mut step = 1usize << (usize::BITS - 1 - n.leading_zeros());
        while step > 0 {
            let next = position + step;
            if next <= n && self.tree[next] <= remaining {
                position = next;
                remaining -= self.tree[next];
            }
            step >>= 1;
        }
        position.min(n - 1)
    }
}

/// What was last laid out: the scrollable's and its content's sizes, to
/// tell later where its offset stands, and where the view's start was and
/// the place there, or where the reader has scrolled it since
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Last<K> {
    pub offset: f32,
    pub place: Option<Place<K>>,
    pub bounds: (f32, f32),
    pub content: (f32, f32),
}

/// What tells one state of the list's items from the next: what the
/// application gave when the items were last brought up to date. The values
/// are kept as they are and not mixed into one number, which two different
/// states could share: the list would then keep items that are gone and ask
/// the application for them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Synced {
    revision: u64,
    len: usize,
    /// Whether anything leads the items, so that the first has a gap
    leading: bool,
}

/// A move to an item, asked for and not made yet.
///
/// It is made in a layout and nowhere else, since only a layout knows how
/// long the view and the items in it are ([`Geometry::make_jump`]). It waits
/// for the next build and that build's layout, which decide it: where the
/// build lacks the item, the jump is over
#[derive(Clone, Copy, Debug)]
pub(crate) struct Jump<K> {
    to: Which<K>,
    reveal: Reveal,
    /// Whether the items that head this one are to be shown with it
    with_heading: bool,
    /// Whether a build has decided this jump: it has the item, so the layout
    /// after it makes the jump for good. One to an item whose child is built
    /// already is decided from the start.
    ///
    /// A layout comes before that build when an arrow key goes to an item
    /// not built: the key asks for a layout at once, which goes where the
    /// item is estimated to be, and the jump waits on.
    ///
    /// It does not say that the item's extent is known. A hidden item has no
    /// child, and one shown by a stand-in keeps its estimate
    /// ([`ListChild::provisional`](super::ListChild::provisional)): the jump
    /// is then made by the estimate, and is over all the same
    decided: bool,
    /// Whether the item's child is to take the keyboard's focus: at the
    /// first event after the layout of the build that has it, since a layout
    /// gives no focus. The jump lasts until then, and whatever ends it
    /// before ends this with it
    pub focus: bool,
}

/// Counts of what the list did, for tests and benchmarks
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Items given widgets
    pub built: u64,
    /// Items laid out and measured
    pub measured: u64,
    /// Extents estimated
    pub estimated: u64,
    /// Scroll offsets moved to keep the reader's place
    pub kept: u64,
    /// Full passes over the items: syncs that changed something, and new
    /// cross sizes
    pub passes: u64,
}

/// What the classes of item have learned from the items laid out, in two
/// kinds that are kept apart because they are forgotten apart
/// ([`Geometry::set_cross`]).
#[derive(Debug, Default)]
struct Learned {
    /// For a class with a content estimate: the ratio of the room its
    /// items took to the room their content was estimated to take. A
    /// ratio carries no size, so it is as good a start under another
    /// font, text size or spacing as under the one it was learned under,
    /// and it is never forgotten.
    shares: HashMap<EstimateClass, f32>,
    /// What was learned as a length in pixels, which is right only under
    /// the metrics and the surroundings it was laid out under.
    in_pixels: InPixels,
}

/// The lengths in pixels the classes have learned. They are forgotten
/// together, by putting an empty one in their place.
#[derive(Debug, Default)]
struct InPixels {
    /// For a class with a fixed estimate: the extent its items had, their
    /// gap aside.
    extents: HashMap<EstimateClass, f32>,
    /// The room each class of item takes around its content, from those
    /// laid out whose content extent was told.
    around: HashMap<EstimateClass, f32>,
}

/// A list's items, and where the view and the keyboard are among them.
///
/// A layout of the list changes it in steps, taken by the two widgets a list
/// is made of, in this order:
///
/// 1. [`Self::begin_layout`], by the widget round the scrollable, with where
///    that stands: the place to keep is set aside;
/// 2. [`Self::set_cross`], then [`Self::measured`] for each item laid out,
///    then `lead` and `trail`, by the column inside the scrollable;
/// 3. [`Self::kept_offset`], then [`Self::make_jump`], then
///    [`Self::end_layout`] with where the view starts after both, by the
///    first widget again.
///
/// `pending` and `jumped` are what one step leaves for a later one of the
/// same layout. A layout that only measures (`layout::is_speculative`) takes
/// none of the steps
#[derive(Debug)]
pub(crate) struct Geometry<K> {
    items: Vec<Item<K>>,
    /// Each item's index
    indices: HashMap<Which<K>, usize>,
    /// The keys more than one item has, in the items' order
    pub given_twice: Vec<K>,
    positions: Positions,
    /// What the items were last synced from
    synced: Option<Synced>,
    /// What items are laid out under now
    under: Under,
    /// Where the first item starts in the content: after the padding and
    /// the leading children, as last laid out
    pub lead: f32,
    /// From the last item's end to the content's, as last laid out
    pub trail: f32,
    /// What the classes have learned from the items laid out
    learned: Learned,
    pub last: Option<Last<K>>,
    /// The place to keep through the layout under way; none while the
    /// list follows its end
    pending: Option<Place<K>>,
    /// How much extents before the place last shown changed since it was
    /// laid out, outside a layout: a scroll since moves from where that
    /// place is now
    moved: f32,
    pub counts: Counts,
    /// The keyboard's target: the item arrow keys move from, which keeps
    /// its child built while it is out of view
    pub keyboard_target: Option<Which<K>>,
    /// The item that has the keyboard's focus somewhere inside it, target or
    /// not, as the list last heard: its child stays built too
    pub focused: Option<Which<K>>,
    /// The place a jump went to in the layout under way
    jumped: Option<Place<K>>,
    /// The jump waiting to be made; any other move asked for since, or made
    /// by the reader, takes its place
    pub jump: Option<Jump<K>>,
    /// Whether the list follows its end as items arrive: until a move away
    /// from it, by the reader, by the application, or by a jump when it is
    /// made
    pub follow: bool,
    /// Where the view's start stands, as last laid out or scrolled, or as
    /// asked of the scrollable since; none before any of these
    pub start: Option<f32>,
    /// The wheel moved the view toward its start since the list last
    /// heard where it stands: until then a layout does not pin it to its
    /// end, though the view it was built from still followed it
    pub scrolling_up: bool,
}

impl<K> Default for Geometry<K> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            indices: HashMap::new(),
            given_twice: Vec::new(),
            positions: Positions::default(),
            synced: None,
            under: Under::default(),
            lead: 0.0,
            trail: 0.0,
            learned: Learned::default(),
            last: None,
            pending: None,
            moved: 0.0,
            counts: Counts::default(),
            keyboard_target: None,
            focused: None,
            jumped: None,
            jump: None,
            follow: false,
            start: None,
            scrolling_up: false,
        }
    }
}

/// A fast mixing of what a revision is made of: `hash`, what was mixed
/// before, or the first part, with `value`, the next. Both count, and so does
/// their order: `mix(2, 61)`, `mix(3, 60)` and `mix(61, 2)` all differ.
///
/// It is a number of 64 bits and not the parts themselves, so two revisions
/// made of different parts could still be equal; that is as unlikely as
/// for any hash of that size, for parts nobody chose to make it so. It is
/// for telling a change within one run of a program: another version may
/// mix otherwise, so what it answers is not to be stored
pub fn mix(hash: u64, value: u64) -> u64 {
    // `hash` is spread over every bit before `value` is brought to it, so
    // that a small difference in one cannot undo one in the other
    let hash = spread(hash.wrapping_add(0x9e37_79b9_7f4a_7c15));
    spread(hash ^ value)
}

/// Each bit of `bits` brought to bear on every bit of the answer, two
/// numbers never becoming one (the last step of splitmix64)
fn spread(bits: u64) -> u64 {
    let bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    bits ^ (bits >> 31)
}

/// The cross size estimates are made for before any layout
const LIKELY_CROSS: f32 = 700.0;

impl<K: Copy + Eq + Hash> Geometry<K> {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn item(&self, index: usize) -> Option<&Item<K>> {
        self.items.get(index)
    }

    /// The index of the item an application means by `key`
    pub fn index_of(&self, key: K) -> Option<usize> {
        self.index(Which::first(key))
    }

    pub fn index(&self, which: Which<K>) -> Option<usize> {
        self.indices.get(&which).copied()
    }

    /// The items' total extent
    pub fn total(&self) -> f32 {
        self.positions.total()
    }

    /// Where item `index` starts, with its gap, from the first's start
    pub fn offset_of(&self, index: usize) -> f32 {
        self.positions.prefix(index)
    }

    /// The content's extent, as last laid out, with the items' extents now
    pub fn content_extent(&self) -> f32 {
        self.lead + self.total() + self.trail
    }

    /// Forget the items and everything known by them, keeping the counts and
    /// how the view stands: its start, and whether it follows its end
    pub fn clear(&mut self) {
        *self = Self {
            counts: self.counts,
            follow: self.follow,
            start: self.start,
            ..Self::default()
        };
    }

    /// Bring the items of `geometry` up to date, unless `revision`, `len`
    /// and `leading` are all what they were last time. `spec` describes item `i`;
    /// `estimate` is asked only for items whose revision changed. Without
    /// `leading` children before them, the first shown item has no gap.
    ///
    /// Both are the application's code, which may read the list's state:
    /// they are asked first, with nothing borrowed, and the items are
    /// changed once every answer is in. Only the answers that change
    /// something are kept until then: most often, in a long list, one
    pub fn sync(
        geometry: &RefCell<Self>,
        revision: u64,
        len: usize,
        leading: bool,
        spec: impl Fn(usize) -> ItemSpec<K>,
        estimate: impl Fn(usize) -> Estimate,
    ) {
        let synced = Synced {
            revision,
            len,
            leading,
        };
        if geometry.borrow().synced == Some(synced) {
            return;
        }
        let mut told = Vec::new();
        let mut first = !leading;
        let mut before = None;
        for i in 0..len {
            let mut spec = spec(i);
            if spec.shown && std::mem::take(&mut first) {
                spec.gap = 0.0;
            }
            let (which, kept) = {
                let geometry = geometry.borrow();
                let here = geometry.items.get(i).filter(|_| before.is_none());
                if here.is_some_and(|item| item.is_as(&spec)) {
                    continue;
                }
                let which = geometry.which(i, spec.key, &mut before);
                (which, geometry.estimate_for(which, &spec))
            };
            told.push(Told {
                index: i,
                which,
                spec,
                estimate: kept.unwrap_or_else(|| Rc::new(estimate(i))),
            });
        }
        geometry.borrow_mut().update(synced, told);
    }

    /// Which item the `i`th of the items told now is, whose key is `key`:
    /// the one place where that is decided. The items are asked for in
    /// their order.
    ///
    /// As long as each has had the key of the item that is there already,
    /// it is that item, and `before` is none. From the first that has not,
    /// `before` counts how many items had each key before this one
    fn which(&self, i: usize, key: K, before: &mut Option<HashMap<K, usize>>) -> Which<K> {
        if before.is_none()
            && let Some(item) = self.item(i)
            && item.which.key == key
        {
            return item.which;
        }
        let before = before.get_or_insert_with(|| {
            let mut before = HashMap::new();
            for item in self.items.iter().take(i) {
                *before.entry(item.which.key).or_insert(0) += 1;
            }
            before
        });
        let count = before.entry(key).or_insert(0);
        let nth = *count;
        *count += 1;
        Which { key, nth }
    }

    /// The estimate of item `which`, now told as `spec`, if it is one of the
    /// items already and its content is the same
    fn estimate_for(&self, which: Which<K>, spec: &ItemSpec<K>) -> Option<Rc<Estimate>> {
        let item = self.item(self.index(which)?)?;
        item.shows_what(spec).then(|| item.estimate.clone())
    }

    /// The items are now what they were, but for those `told`: in place as
    /// long as each is the item that is there already, and rebuilt from the
    /// first that is not, from which on every item is told
    fn update(&mut self, synced: Synced, mut told: Vec<Told<K>>) {
        self.synced = Some(synced);
        let target_was = self.keyboard_target.and_then(|target| self.index(target));
        let in_place = told
            .iter()
            .take_while(|told| {
                let here = self.items.get(told.index);
                here.is_some_and(|item| item.which == told.which)
            })
            .count();
        let moved = told.split_off(in_place);
        let from = moved.first().map_or(synced.len, |told| told.index);
        let rebuilt = from < self.items.len() || !moved.is_empty();
        if rebuilt || !told.is_empty() {
            self.counts.passes += 1;
        }
        for told in told {
            self.update_item(told);
        }
        if rebuilt {
            self.rebuild(from, moved);
        }
        self.repair_target(target_was);
    }

    /// The items from index `from` on are now those `told`, every one of
    /// them: each that was among them already keeps what is known of it
    fn rebuild(&mut self, from: usize, told: Vec<Told<K>>) {
        let from = from.min(self.items.len());
        let mut old: HashMap<Which<K>, Item<K>> = self
            .items
            .drain(from..)
            .map(|item| (item.which, item))
            .collect();
        for which in old.keys() {
            self.indices.remove(which);
        }
        for told in told {
            let Told {
                index: _,
                which,
                spec: s,
                estimate,
            } = told;
            self.indices.insert(which, self.items.len());
            let item = match old.remove(&which) {
                Some(mut item) if item.shows_what(&s) => {
                    item.navigable = s.navigable;
                    item.set_gap(s.gap);
                    if item.shown != s.shown {
                        item.shown = s.shown;
                        item.under = None;
                        item.previous = None;
                        item.extent = if s.shown {
                            self.counts.estimated += 1;
                            self.estimate_of(&item)
                        } else {
                            0.0
                        };
                    }
                    item
                }
                _ => {
                    let mut item = Item {
                        which,
                        extent: 0.0,
                        under: None,
                        gap: s.gap,
                        shown: s.shown,
                        navigable: s.navigable,
                        class: s.class,
                        previous: None,
                        revision: s.revision,
                        estimate,
                        content: None,
                    };
                    if item.shown {
                        self.counts.estimated += 1;
                        item.extent = self.estimate_of(&item);
                    }
                    item
                }
            };
            self.items.push(item);
        }
        let second = self.items.iter().filter(|item| item.which.nth == 1);
        self.given_twice = second.map(|item| item.which.key).collect();
        self.positions = Positions::new(self.items.iter().map(|item| item.extent).collect());
    }

    /// Whether item `index` can be the keyboard's target
    pub fn navigable(&self, index: usize) -> bool {
        self.items
            .get(index)
            .is_some_and(|item| item.shown && item.navigable)
    }

    /// When the target is no longer in the list, or no longer a target (a
    /// row archived, deleted or filtered out), the next item takes its
    /// place: the one now where it was, or after it, else the one before
    fn repair_target(&mut self, was: Option<usize>) {
        let Some(target) = self.keyboard_target else {
            return;
        };
        if self
            .index(target)
            .is_some_and(|index| self.navigable(index))
        {
            return;
        }
        let from = was.unwrap_or(0).min(self.items.len());
        let next = (from..self.items.len())
            .find(|&i| self.navigable(i))
            .or_else(|| (0..from).rev().find(|&i| self.navigable(i)));
        self.keyboard_target = next.map(|i| self.items[i].which);
    }

    /// The items built out of view: the one that has the focus, so that it
    /// and what is being typed into it outlive a scroll away, and the
    /// keyboard's target, which the arrow keys go on from
    pub fn kept_built(&self) -> impl Iterator<Item = usize> {
        let focused = self.focused.and_then(|focused| self.index(focused));
        let target = self.keyboard_target.and_then(|target| self.index(target));
        let target = target.filter(|_| target != focused);
        focused.into_iter().chain(target)
    }

    /// The navigable item after (`forward`) or before item `index`
    pub fn step(&self, index: usize, forward: bool) -> Option<usize> {
        if forward {
            (index + 1..self.items.len()).find(|&i| self.navigable(i))
        } else {
            (0..index).rev().find(|&i| self.navigable(i))
        }
    }

    /// The first (`first`) or last navigable item
    pub fn end(&self, first: bool) -> Option<usize> {
        if first {
            (0..self.items.len()).find(|&i| self.navigable(i))
        } else {
            (0..self.items.len()).rev().find(|&i| self.navigable(i))
        }
    }

    /// The navigable item at `offset` in the content, or the nearest one
    /// after (`forward`) or before it
    pub fn navigable_at(&self, offset: f32, forward: bool) -> Option<usize> {
        let at = self
            .place_at(offset)
            .and_then(|place| self.index(place.which))?;
        if self.navigable(at) {
            return Some(at);
        }
        self.step(at, forward).or_else(|| self.step(at, !forward))
    }

    /// Where item `index` starts in the content, together with the items
    /// that cannot be targets directly before it (its section's heading),
    /// so that revealing it shows what it belongs to
    pub fn start_with_heading(&self, index: usize) -> Option<f32> {
        let mut first = index;
        while first > 0 && self.items[first - 1].shown && !self.items[first - 1].navigable {
            first -= 1;
        }
        // Not the leading children: only items of the list itself
        self.start_at(first)
    }

    /// The item at `told`'s index is now as told
    fn update_item(&mut self, told: Told<K>) {
        let (i, s) = (told.index, told.spec);
        let item = &mut self.items[i];
        item.navigable = s.navigable;
        item.set_gap(s.gap);
        if !item.shows_what(&s) {
            item.estimate = told.estimate;
            item.content = None;
            item.revision = s.revision;
            item.class = s.class;
            item.under = None;
            item.previous = None;
        }
        if item.shown != s.shown {
            item.shown = s.shown;
            item.under = None;
            item.previous = None;
        }
        let item = &self.items[i];
        let extent = if !item.shown {
            0.0
        } else if item.under.is_some() {
            item.extent
        } else {
            self.counts.estimated += 1;
            self.estimate_of(item)
        };
        self.items[i].extent = extent;
        self.positions.set(i, extent);
    }

    /// The cross size estimates are made for: the last laid out, or a likely one
    fn estimate_cross(&self) -> f32 {
        if self.under.cross > 0.0 {
            self.under.cross
        } else {
            LIKELY_CROSS
        }
    }

    /// The extent `item` is estimated to take at the current cross size
    fn estimate_of(&self, item: &Item<K>) -> f32 {
        let size = self.under.metrics.size;
        let extent = match &*item.estimate {
            Estimate::Fixed { ems } => self
                .learned
                .in_pixels
                .extents
                .get(&item.class)
                .copied()
                .unwrap_or(ems * size),
            Estimate::Content { around, .. } if item.content.is_some() => {
                let around = self
                    .learned
                    .in_pixels
                    .around
                    .get(&item.class)
                    .copied()
                    .unwrap_or(around * size);
                item.content.unwrap_or_default() + around
            }
            Estimate::Content { summary, around } => {
                let content = self.under.metrics.estimate(summary, self.estimate_cross());
                content * self.learned.shares.get(&item.class).copied().unwrap_or(1.0)
                    + around * size
            }
        };
        extent.max(1.0) + item.gap
    }

    /// Lay the items out at cross size `cross`, with `metrics`, under
    /// `surroundings` (the three of [`Under`]). When any of them changed,
    /// each item takes an estimate until it is laid out again; but where
    /// they are again what they were before, it takes the extent it had.
    ///
    /// When the metrics or the surroundings changed, what the classes
    /// learned in pixels is forgotten too ([`InPixels`]). What a class
    /// learned that carries no size, its share ([`Learned::shares`]), is
    /// kept.
    ///
    /// An item out of view is then estimated afresh, at once and again
    /// whenever it is next estimated (a change of the cross size, a new
    /// revision of the item), until it is laid out:
    ///
    /// - one with a fixed estimate is the caller's estimate, in ems of the
    ///   new metrics, until an item of its class is laid out; from then on
    ///   it is estimated at what that class has learned since;
    /// - one with a content estimate is its content estimated at the new
    ///   metrics, times the share its class had learned before, which goes
    ///   on being learned.
    ///
    /// Every item that counts as laid out is so under what holds now, and
    /// this is where that is seen to: [`Item::under`] is either that or
    /// none, and what an item was laid out under before is only in
    /// [`Item::previous`].
    pub fn set_cross(&mut self, cross: f32, metrics: TextMetrics, surroundings: u64) {
        let now = Under {
            cross,
            metrics,
            surroundings,
        };
        let before = std::mem::replace(&mut self.under, now);
        if now == before {
            return;
        }
        // Learned at another cross size, they are as good
        if now != (Under { cross, ..before }) {
            self.learned.in_pixels = InPixels::default();
        }
        self.counts.passes += 1;
        for i in 0..self.items.len() {
            // Its content's extent was for the cross size before
            self.items[i].content = None;
            let item = &self.items[i];
            if !item.shown {
                continue;
            }
            let was = item.under.map(|under| (under, item.extent));
            let back = item.previous.filter(|(under, _)| *under == now);
            let (extent, under) = match back {
                Some((_, extent)) => (extent, Some(now)),
                None => {
                    self.counts.estimated += 1;
                    (self.estimate_of(item), None)
                }
            };
            let item = &mut self.items[i];
            item.previous = was;
            item.extent = extent;
            item.under = under;
        }
        self.positions = Positions::new(self.items.iter().map(|item| item.extent).collect());
    }

    /// Item `index` was laid out `extent` long, its gap included, at the
    /// current cross size
    pub fn measured(&mut self, index: usize, extent: f32) {
        let Some(item) = self.items.get(index) else {
            return;
        };
        self.counts.measured += 1;
        let size = self.under.metrics.size;
        if item.under.is_some() && (item.extent - extent).abs() < 0.01 {
            return;
        }
        // What estimates of its class are off by
        let class = item.class;
        match &*item.estimate {
            Estimate::Fixed { .. } => {
                self.learned
                    .in_pixels
                    .extents
                    .insert(class, extent - item.gap);
            }
            Estimate::Content { summary, around } => {
                let content = self.under.metrics.estimate(summary, self.estimate_cross());
                if content > 1.0 {
                    let ratio = ((extent - item.gap - around * size) / content).clamp(0.4, 2.5);
                    let old = self.learned.shares.get(&class).copied().unwrap_or(1.0);
                    self.learned.shares.insert(class, old + (ratio - old) * 0.2);
                }
            }
        }
        if let (Some(content), Estimate::Content { .. }) = (item.content, &*item.estimate) {
            let around = (extent - item.gap - content).max(0.0);
            let known = &mut self.learned.in_pixels.around;
            let old = known.get(&class).copied().unwrap_or(around);
            known.insert(class, old + (around - old) * 0.3);
        }
        let item = &mut self.items[index];
        item.extent = extent;
        item.under = Some(self.under);
        self.positions.set(index, extent);
    }

    /// Item `key`'s content is `extent` long, as laid out elsewhere at the
    /// current cross size: its estimate, while the list has not laid it out, is
    /// that and the room its class takes around it. O(log n)
    pub fn content_extent_known(&mut self, key: K, extent: f32) {
        let Some(index) = self.index_of(key) else {
            return;
        };
        let item = &mut self.items[index];
        if item.content == Some(extent) {
            return;
        }
        item.content = Some(extent);
        if !item.shown || item.under.is_some() {
            return;
        }
        let item = &self.items[index];
        let estimate = self.estimate_of(item);
        let delta = estimate - item.extent;
        self.items[index].extent = estimate;
        self.positions.set(index, estimate);
        if let Some(place) = self.last.and_then(|last| last.place)
            && self.index(place.which).is_some_and(|at| index < at)
        {
            self.moved += delta;
        }
    }

    /// The items to build for a view that starts at `view` in the content and
    /// is `page` long: those meeting it and a screen either side
    pub fn window(&self, view: f32, page: f32) -> Range<usize> {
        if self.items.is_empty() {
            return 0..0;
        }
        let from = (view - page - self.lead).max(0.0);
        let to = view + 2.0 * page - self.lead;
        if to < 0.0 {
            return 0..self.positions.find(0.0) + 1;
        }
        let start = self.positions.find(from);
        let end = (self.positions.find(to) + 1).min(self.items.len());
        start..end.max(start)
    }

    /// The place at `y`, in the content: the first item whose content
    /// (past its gap) ends after it
    pub fn place_at(&self, y: f32) -> Option<Place<K>> {
        if self.items.is_empty() || self.total() <= 0.0 {
            return None;
        }
        let relative = y - self.lead;
        let mut index = if relative <= 0.0 {
            0
        } else {
            self.positions.find(relative)
        };
        // Past the end of the one it falls in (in its gap's place after it)
        while index < self.items.len() {
            let item = &self.items[index];
            let start = self.lead + self.positions.prefix(index) + item.gap;
            if item.shown && item.extent > 0.0 && start + item.content_extent() > y {
                return self.place_in(index, y);
            }
            index += 1;
        }
        None
    }

    /// The place of a view that starts at `offset`, in or before item
    /// `index`
    fn place_in(&self, index: usize, offset: f32) -> Option<Place<K>> {
        let item = self.item(index)?;
        Some(Place {
            which: item.which,
            into: offset - self.start_at(index)?,
            extent: item.content_extent(),
            under: item.under,
        })
    }

    /// Where a place is in the content now: where the view's start must be
    /// to show it as it was.
    ///
    /// An item that was laid out, under what holds now, keeps the reader as
    /// many pixels into it as they were, or at its end if it is shorter
    /// now: whatever grew in it is taken to have grown after what is being
    /// read, as text that arrives does. The list cannot tell when it grew
    /// before that, and the view then shows what stood that much earlier.
    ///
    /// Pixels say nothing of an item that rewrapped, or was set in another
    /// size, nor of one that was only estimated: there the reader is kept
    /// as great a part of its extent into it. The room before an item is
    /// the same however it is laid out.
    ///
    /// It is the place that is asked whether the item had been laid out, not
    /// the item whether it is now. While a stand-in shows for an item's new
    /// content the item is only as long as estimated, and the place still
    /// says how far into the content the reader was: those pixels are what
    /// to go back to, and a part of an estimate is not
    pub fn offset_of_place(&self, place: Place<K>) -> Option<f32> {
        let index = self.index(place.which)?;
        let item = self.item(index)?;
        if !item.shown {
            return None;
        }
        let extent = item.content_extent();
        let into = if place.into <= 0.0 || place.under == Some(self.under) {
            place.into
        } else {
            place.into / place.extent.max(1.0) * extent
        };
        Some(self.start_at(index)? + into.min(extent))
    }

    /// Where item `key` starts (past its gap) in the content
    pub fn start_of(&self, key: K) -> Option<f32> {
        self.start_at(self.index_of(key)?)
    }

    /// Where item `index` starts (past its gap) in the content
    pub fn start_at(&self, index: usize) -> Option<f32> {
        let gap = self.item(index)?.gap;
        Some(self.lead + self.positions.prefix(index) + gap)
    }

    /// Whether the list was ever told its items, so that it can tell which
    /// it has
    pub fn built(&self) -> bool {
        self.synced.is_some()
    }

    /// Show item `to`, once the next build has decided that
    pub fn reveal(&mut self, to: Which<K>, reveal: Reveal) {
        self.jump = Some(Jump {
            to,
            reveal,
            with_heading: false,
            decided: false,
            focus: false,
        });
    }

    /// Make item `index` the keyboard's target and bring it just into view,
    /// `with_heading` or alone. Unless it is `built`, when the caller gives
    /// it the focus at once, its child takes the focus once it is. None if
    /// there is no such item
    pub fn send_keyboard_to(
        &mut self,
        index: usize,
        with_heading: bool,
        built: bool,
    ) -> Option<()> {
        let to = self.item(index)?.which;
        self.keyboard_target = Some(to);
        self.jump = Some(Jump {
            to,
            reveal: Reveal::Nearest,
            with_heading,
            decided: built,
            focus: !built,
        });
        Some(())
    }

    /// The items are brought up to date, and are about to be built: a jump
    /// that waits is to one of them, and to a target still if it is to give
    /// that the focus, or it is over
    pub fn decide_jump(&mut self) {
        if let Some(jump) = self.jump {
            let to = self.index(jump.to);
            let to = to.filter(|&index| !jump.focus || self.navigable(index));
            self.jump = to.map(|_| Jump {
                decided: true,
                ..jump
            });
        }
    }

    /// The item whose child is to take the keyboard's focus now: it is
    /// built, and has been shown
    pub fn focus_due(&self) -> Option<usize> {
        let jump = self.jump.filter(|jump| jump.focus && jump.decided)?;
        self.index(jump.to)
    }

    /// In a layout, its items laid out and its place kept: where the view
    /// must start for the jump that waits, from a view that starts at
    /// `view`, is `page` long and can start at `most` at the furthest. None
    /// if it is to stay where it is, which the jump then changes nothing of:
    /// a list that follows its end goes on following it
    pub fn make_jump(&mut self, view: f32, page: f32, most: f32) -> Option<f32> {
        let jump = self.jump?;
        let offset = self.start_after(&jump, view, page, most)?;
        if jump.decided && !jump.focus {
            self.jump = None;
        }
        if offset == view {
            return None;
        }
        self.follow = false;
        self.jumped = self.place_in(self.index(jump.to)?, offset);
        Some(offset)
    }

    /// Where a view that starts at `view` and is `page` long starts once
    /// `jump` is made, by the extents known now: at `view` still, if
    /// [`Reveal::Nearest`] finds the item in it, and never past `most`, the
    /// furthest it can start. None if the list has not got the item
    fn start_after(&self, jump: &Jump<K>, view: f32, page: f32, most: f32) -> Option<f32> {
        let index = self.index(jump.to)?;
        let start = if jump.with_heading {
            self.start_with_heading(index)?
        } else {
            self.start_at(index)?
        };
        let end = self.end_at(index);
        let wanted = match jump.reveal {
            Reveal::Start { margin } => start - margin,
            Reveal::Nearest if start < view => start,
            Reveal::Nearest if end > view + page => end - page,
            Reveal::Nearest => view,
        };
        Some(wanted.clamp(0.0, most))
    }

    /// Where the view starts, if it is `page` long: with a jump waiting,
    /// where that is expected to bring it, so that the items there are
    /// built and what is asked meanwhile is answered for them
    pub fn view_start(&self, page: f32) -> f32 {
        let most = (self.content_extent() - page).max(0.0);
        let view = if self.follow {
            most
        } else {
            // Not scrolled yet: where it starts
            self.start.unwrap_or(0.0)
        };
        self.jump
            .as_ref()
            .and_then(|jump| self.start_after(jump, view, page, most))
            .unwrap_or(view)
    }

    /// Where item `index` ends in the content
    pub fn end_at(&self, index: usize) -> f32 {
        self.lead + self.positions.prefix(index + 1)
    }

    /// The view was scrolled to `offset`, and nothing laid out since. The
    /// place there is taken now, while the items stand as they were when
    /// the reader scrolled: by the next layout the application may have
    /// changed them, and the offset would be read among the items as they
    /// are then
    pub fn scrolled(&mut self, offset: f32) {
        // The scrollable rounds its offset
        if let Some(last) = self.last
            && (offset - last.offset).abs() >= 0.5
        {
            self.last = Some(Last {
                offset,
                // By as much from where the place shown last is now, as
                // extents before it may have changed since
                place: self.place_at(offset + self.moved),
                ..last
            });
        }
    }

    /// A layout begins, with the view's start at `offset` as the scrollable
    /// stands, if known: the place to keep through it. That is the place
    /// the view showed when last laid out or scrolled, wherever its item has
    /// gone since. A scroll the list has not been told of is taken account
    /// of first
    pub fn begin_layout(&mut self, offset: Option<f32>) {
        self.pending = offset.and_then(|offset| {
            self.scrolled(offset);
            self.last?.place
        });
    }

    /// Where the view's start must be to keep the place, after the layout
    pub fn kept_offset(&self) -> Option<f32> {
        self.pending.and_then(|place| self.offset_of_place(place))
    }

    /// The layout is done, with the view's start at `offset`
    pub fn end_layout(&mut self, offset: f32, bounds: (f32, f32), content: (f32, f32)) {
        self.moved = 0.0;
        // A place kept in an item that is only estimated now, as while a
        // stand-in shows for its new content, goes on being kept as it was:
        // taken again, it would be a place in the estimate
        let kept = self.pending.take().filter(|place| {
            self.index(place.which)
                .and_then(|index| self.item(index))
                .is_some_and(|item| item.shown && !item.is_laid_out())
        });
        // Where a jump went is kept one layout more, while the items around
        // it that the first built are measured
        let place = self
            .jumped
            .take()
            .or(kept)
            .or_else(|| self.place_at(offset));
        self.start = Some(offset);
        self.last = Some(Last {
            offset,
            place,
            bounds,
            content,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::estimate::{ContentSummary, Segment};
    use super::*;

    /// What the items of these tests are laid out under (`set_cross`)
    const UNDER: u64 = 1;

    fn spec(i: usize) -> ItemSpec<u64> {
        ItemSpec {
            key: i as u64,
            revision: i as u64,
            class: EstimateClass(1),
            gap: 10.0,
            shown: true,
            navigable: true,
        }
    }

    fn sync(
        geometry: &mut Geometry<u64>,
        revision: u64,
        len: usize,
        leading: bool,
        spec: impl Fn(usize) -> ItemSpec<u64>,
        estimate: impl Fn(usize) -> Estimate,
    ) {
        let shared = RefCell::new(std::mem::take(geometry));
        Geometry::sync(&shared, revision, len, leading, spec, estimate);
        *geometry = shared.into_inner();
    }

    fn prose(chars: u32) -> Estimate {
        Estimate::Content {
            summary: ContentSummary {
                segments: vec![Segment::Prose { chars, scale: 1.0 }],
                indent: 0.0,
            },
            around: 0.0,
        }
    }

    #[test]
    fn running_sums_find_items_and_offsets() {
        let values: Vec<f32> = (0..1000).map(|i| (i % 7) as f32 * 3.0).collect();
        let mut positions = Positions::new(values.clone());
        let mut sum = 0.0f32;
        for (i, value) in values.iter().enumerate() {
            assert!((positions.prefix(i) - sum).abs() < 0.01, "prefix {i}");
            if *value > 0.0 {
                assert_eq!(positions.find(sum), i, "the item at its own top");
                assert_eq!(positions.find(sum + value - 0.5), i, "and inside it");
            }
            sum += value;
        }
        assert_eq!(positions.find(sum + 100.0), 999);
        positions.set(10, 100.0);
        assert!((positions.total() - (sum - values[10] + 100.0)).abs() < 0.01);
        assert_eq!(positions.find(positions.prefix(10) + 50.0), 10);
        assert_eq!(
            positions.find(positions.prefix(11) + 0.1),
            if values[11] > 0.0 { 11 } else { 12 }
        );
    }

    // Revisions counted up by one, numbers of items and flags are small
    // numbers that differ in few bits
    #[test]
    fn mixes_of_small_numbers_differ() {
        use std::collections::HashSet;
        let pairs: HashSet<u64> = (0..400)
            .flat_map(|a| (0..200).map(move |b| mix(a, b)))
            .collect();
        assert_eq!(pairs.len(), 400 * 200, "every pair, in its order");
        let triples: HashSet<u64> = (0..60)
            .flat_map(|a| (0..60).map(move |b| mix(a, b)))
            .flat_map(|ab| (0..60).map(move |c| mix(ab, c)))
            .collect();
        assert_eq!(triples.len(), 60 * 60 * 60, "and every three");
    }

    #[test]
    fn heights_change_one_item_at_a_time() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 5000, true, spec, |_| prose(400));
        let passes = geometry.counts.passes;
        assert_eq!(geometry.counts.estimated, 5000, "each new item, once");
        let before = geometry.offset_of(4000);
        let old = geometry.item(10).unwrap().extent;
        geometry.measured(10, 123.0);
        assert!(geometry.item(10).unwrap().is_laid_out());
        assert!(
            (geometry.offset_of(4000) - before - (123.0 - old)).abs() < 0.05,
            "later items shift by the delta"
        );
        assert_eq!(
            geometry.counts.passes, passes,
            "a measurement is not a pass over the items"
        );
        sync(&mut geometry, 1, 5000, true, spec, |_| prose(400));
        assert_eq!(
            geometry.counts.passes, passes,
            "nothing changed: no pass at all"
        );
    }

    #[test]
    fn the_window_covers_a_screen_either_side() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 1000, true, spec, |_| prose(200));
        for i in 0..1000 {
            geometry.measured(i, 50.0);
        }
        assert_eq!(
            geometry.window(10_000.0, 500.0),
            190..221,
            "items from 9 500 to 11 000 px"
        );
        assert_eq!(geometry.window(0.0, 500.0), 0..21);
        assert_eq!(geometry.window(1e9, 500.0).end, 1000);
    }

    #[test]
    fn a_place_survives_items_above_changing() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        geometry.lead = 24.0;
        sync(&mut geometry, 1, 100, true, spec, |_| prose(200));
        for i in 0..100 {
            geometry.measured(i, 60.0);
        }
        let place = geometry.place_at(24.0 + 60.0 * 40.0 + 10.0 + 25.0).unwrap();
        assert_eq!(place.key(), 40);
        assert!((place.into - 25.0).abs() < 0.01);
        let y = geometry.offset_of_place(place).unwrap();
        geometry.measured(3, 160.0);
        assert!(
            (geometry.offset_of_place(place).unwrap() - y - 100.0).abs() < 0.01,
            "an item before grows: the place moves down by as much"
        );
        let place = geometry.place_at(24.0 + 60.0 * 41.0 + 100.0 + 4.0).unwrap();
        assert_eq!(place.key(), 41, "in the gap above an item: the item");
        assert!((place.into + 6.0).abs() < 0.01, "and the room before it");
    }

    #[test]
    fn a_place_is_pixels_only_where_pixels_still_hold() {
        // Two items, their gap 10; the first laid out 600 long
        let laid_out = || {
            let mut geometry = Geometry::default();
            geometry.set_cross(600.0, TextMetrics::default(), UNDER);
            sync(&mut geometry, 1, 2, true, spec, |_| prose(200));
            geometry.measured(0, 10.0 + 600.0);
            geometry
        };
        let mut geometry = laid_out();
        let place = geometry.place_at(10.0 + 300.0).unwrap();
        geometry.measured(0, 10.0 + 800.0);
        assert_eq!(geometry.offset_of_place(place), Some(310.0), "it grew");
        geometry.measured(0, 10.0 + 200.0);
        assert_eq!(
            geometry.offset_of_place(place),
            Some(210.0),
            "shorter than that now: its end"
        );
        // Under another cross size, another text size and another font
        let larger = TextMetrics {
            size: 18.0,
            ..TextMetrics::default()
        };
        for (cross, metrics, under) in [
            (300.0, TextMetrics::default(), UNDER),
            (600.0, larger, UNDER),
            (600.0, TextMetrics::default(), UNDER + 1),
        ] {
            let mut geometry = laid_out();
            geometry.set_cross(cross, metrics, under);
            geometry.measured(0, 10.0 + 900.0);
            assert_eq!(
                geometry.offset_of_place(place),
                Some(10.0 + 450.0),
                "half way into it, as before"
            );
        }
        // Taken where the item was only estimated
        let mut geometry = laid_out();
        let start = geometry.start_of(1).unwrap();
        let extent = geometry.item(1).unwrap().content_extent();
        let place = geometry.place_at(start + extent / 2.0).unwrap();
        geometry.measured(1, 10.0 + 900.0);
        assert!((geometry.offset_of_place(place).unwrap() - start - 450.0).abs() < 0.01);
        // In the room before an item, which is the same under anything
        let place = geometry.place_at(start - 6.0).unwrap();
        geometry.set_cross(300.0, TextMetrics::default(), UNDER);
        let start = geometry.start_of(1).unwrap();
        assert_eq!(geometry.offset_of_place(place), Some(start - 6.0));
    }

    #[test]
    fn layouts_keep_the_place_unless_scrolled() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 100, true, spec, |_| prose(200));
        for i in 0..100 {
            geometry.measured(i, 60.0);
        }
        geometry.end_layout(1000.0, (600.0, 500.0), (600.0, 6000.0));
        geometry.begin_layout(Some(1000.0));
        geometry.measured(2, 100.0);
        assert!(
            (geometry.kept_offset().unwrap() - 1040.0).abs() < 0.01,
            "not scrolled: items before grow, the place is kept"
        );
        geometry.end_layout(1040.0, (600.0, 500.0), (600.0, 6040.0));
        geometry.begin_layout(Some(2000.0));
        geometry.measured(50, 70.0);
        assert!(
            (geometry.kept_offset().unwrap() - 2000.0).abs() < 0.01,
            "scrolled: an item below the place moves nothing"
        );
    }

    #[test]
    fn going_back_to_what_held_before_takes_its_extents_back() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 3, true, spec, |_| prose(2000));
        geometry.measured(0, 200.0);
        geometry.set_cross(300.0, TextMetrics::default(), UNDER);
        assert!(!geometry.item(0).unwrap().is_laid_out());
        geometry.measured(0, 390.0);
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        assert!(geometry.item(0).unwrap().is_laid_out());
        assert_eq!(geometry.item(0).unwrap().extent, 200.0);
        geometry.set_cross(
            600.0,
            TextMetrics {
                size: 18.0,
                ..TextMetrics::default()
            },
            UNDER,
        );
        assert!(
            !geometry.item(0).unwrap().is_laid_out(),
            "at the same cross size, in larger text, it is not what it was"
        );
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        assert!(
            geometry.item(0).unwrap().is_laid_out(),
            "the text size is back too"
        );
        assert_eq!(geometry.item(0).unwrap().extent, 200.0);
    }

    // An extent has the room before the item in it, the one kept for
    // going back too, whether the items stay in their order or move
    #[test]
    fn an_extent_kept_for_going_back_follows_the_gap() {
        for moves in [false, true] {
            let mut geometry = Geometry::default();
            geometry.set_cross(600.0, TextMetrics::default(), UNDER);
            sync(&mut geometry, 1, 3, true, spec, |_| prose(2000));
            geometry.measured(2, 210.0);
            geometry.set_cross(300.0, TextMetrics::default(), UNDER);
            geometry.measured(2, 410.0);
            // Item 2 has a gap of 30 for 10, and items 0 and 1 change places
            let changed = |i: usize| ItemSpec {
                gap: if i == 2 { 30.0 } else { 10.0 },
                ..spec(if moves && i < 2 { 1 - i } else { i })
            };
            sync(&mut geometry, 2, 3, true, changed, |_| prose(2000));
            assert_eq!(geometry.item(2).unwrap().extent, 430.0, "moves: {moves}");
            geometry.set_cross(600.0, TextMetrics::default(), UNDER);
            assert_eq!(geometry.item(2).unwrap().extent, 230.0, "moves: {moves}");
        }
    }

    #[test]
    fn extents_do_not_outlast_what_they_were_laid_out_under() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 3, true, spec, |_| prose(2000));
        geometry.measured(0, 200.0);
        geometry.set_cross(300.0, TextMetrics::default(), UNDER);
        geometry.measured(0, 390.0);
        // Another font, or another interface size: the extent at this
        // cross size is forgotten, and so is the one at the size before
        geometry.set_cross(300.0, TextMetrics::default(), UNDER + 1);
        assert!(!geometry.item(0).unwrap().is_laid_out());
        // No item keeps a height: each is estimated again (with the share
        // its class learned, which
        // `a_learned_share_outlasts_a_change_of_metrics_and_of_surroundings`
        // is about)
        for i in 0..3 {
            assert!(!geometry.item(i).unwrap().is_laid_out(), "item {i}");
            assert_ne!(geometry.item(i).unwrap().extent, 390.0, "item {i}");
        }
        geometry.set_cross(600.0, TextMetrics::default(), UNDER + 1);
        assert!(!geometry.item(0).unwrap().is_laid_out());
        // Laid out again, it is kept as before
        geometry.measured(0, 230.0);
        geometry.set_cross(300.0, TextMetrics::default(), UNDER + 1);
        geometry.set_cross(600.0, TextMetrics::default(), UNDER + 1);
        assert!(geometry.item(0).unwrap().is_laid_out());
        assert_eq!(geometry.item(0).unwrap().extent, 230.0);
    }

    // A content estimate's learned share carries no size: it is how much
    // more or less room the class's items take than their content is
    // estimated to. It is kept when the list's own metrics change (a
    // reader's text size) and when the surroundings do, so an item out of
    // view is estimated at the new metrics and the share learned before.
    #[test]
    fn a_learned_share_outlasts_a_change_of_metrics_and_of_surroundings() {
        let larger = TextMetrics {
            size: 18.0,
            ..TextMetrics::default()
        };
        // What a list never laid out estimates an item at, gap aside
        let fresh = |metrics: TextMetrics| {
            let mut never = Geometry::default();
            never.set_cross(600.0, metrics, UNDER);
            sync(&mut never, 1, 3, true, spec, |_| prose(2000));
            never.item(1).unwrap().extent - 10.0
        };
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 3, true, spec, |_| prose(2000));
        // The first item is half as high again as its estimate
        geometry.measured(0, fresh(TextMetrics::default()) * 1.5 + 10.0);
        sync(
            &mut geometry,
            2,
            3,
            true,
            |i| ItemSpec {
                revision: 7,
                ..spec(i)
            },
            |_| prose(2000),
        );
        let share = (geometry.item(1).unwrap().extent - 10.0) / fresh(TextMetrics::default());
        assert!(share > 1.05, "the class learned a share: {share}");
        for (metrics, under) in [(larger, UNDER), (larger, UNDER + 1)] {
            geometry.set_cross(600.0, metrics, under);
            assert!(!geometry.item(1).unwrap().is_laid_out());
            let kept = (geometry.item(1).unwrap().extent - 10.0) / fresh(metrics);
            assert!((kept - share).abs() < 0.001, "{kept} against {share}");
        }
    }

    // A fixed estimate's learned height is in pixels of what it was laid
    // out under, and does not outlast it: an item out of view is the
    // caller's estimate again.
    #[test]
    fn a_learned_height_does_not_outlast_what_it_was_laid_out_under() {
        let closed = |i: usize| ItemSpec {
            class: EstimateClass(2),
            ..spec(i)
        };
        let larger = TextMetrics {
            size: 18.0,
            ..TextMetrics::default()
        };
        for (metrics, under, estimate) in [
            (TextMetrics::default(), UNDER + 1, 30.0),
            (larger, UNDER, 36.0),
        ] {
            let mut geometry = Geometry::default();
            geometry.set_cross(600.0, TextMetrics::default(), UNDER);
            sync(&mut geometry, 1, 3, true, closed, |_| Estimate::Fixed {
                ems: 2.0,
            });
            geometry.measured(0, 10.0 + 44.0);
            geometry.set_cross(600.0, metrics, under);
            for i in 0..3 {
                assert!(!geometry.item(i).unwrap().is_laid_out());
                assert_eq!(
                    geometry.item(i).unwrap().extent,
                    estimate + 10.0,
                    "item {i}"
                );
            }
        }
    }

    #[test]
    fn hidden_items_take_no_room_and_are_never_the_place() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        let hidden = |i: usize| ItemSpec {
            shown: i.is_multiple_of(2),
            ..spec(i)
        };
        sync(&mut geometry, 1, 10, true, hidden, |_| prose(100));
        for i in (0..10).step_by(2) {
            geometry.measured(i, 40.0);
        }
        assert_eq!(geometry.total(), 200.0);
        assert_eq!(geometry.place_at(45.0).unwrap().key(), 2);
        assert_eq!(geometry.window(0.0, 100.0), 0..10);
    }

    // However the items change from one sync to the next, in place, at the
    // end, in their order or under keys given twice, the list has them as
    // one told them all at once has
    #[test]
    fn items_changed_step_by_step_are_as_items_told_at_once() {
        let mut seed = 0;
        let mut below = |n: u64| {
            seed = mix(seed, n);
            seed % n
        };
        let mut geometry = Geometry::default();
        let mut specs: Vec<ItemSpec<u64>> = Vec::new();
        for revision in 1..3000 {
            for _ in 0..below(3) {
                let new = ItemSpec {
                    key: below(9),
                    revision: below(3),
                    gap: below(2) as f32 * 10.0,
                    shown: below(4) > 0,
                    navigable: below(2) > 0,
                    class: EstimateClass(below(2) as u8),
                };
                let at = below(specs.len() as u64 + 1) as usize;
                match below(4) {
                    0 if at < specs.len() => drop(specs.remove(at)),
                    1 if at < specs.len() => specs[at] = new,
                    2 => specs.truncate(10),
                    _ => specs.insert(at, new),
                }
            }
            let estimate = |i: usize| Estimate::Fixed {
                ems: (1 + specs[i].key * 7 + specs[i].revision) as f32,
            };
            let mut fresh = Geometry::default();
            for geometry in [&mut geometry, &mut fresh] {
                sync(
                    geometry,
                    revision,
                    specs.len(),
                    true,
                    |i| specs[i],
                    estimate,
                );
            }
            let known = |geometry: &Geometry<u64>| {
                let items = geometry.items.iter().enumerate();
                let items = items.map(|(i, item)| {
                    assert!(item.is_as(&specs[i]), "item {i} at {revision}");
                    assert_eq!(geometry.index(item.which), Some(i), "at {revision}");
                    (item.which, item.extent, geometry.offset_of(i))
                });
                (items.collect::<Vec<_>>(), geometry.given_twice.clone())
            };
            assert_eq!(known(&geometry), known(&fresh), "at {revision}");
            assert_eq!(geometry.indices.len(), specs.len(), "at {revision}");
        }
    }

    #[test]
    fn fixed_estimates_learn_their_class_height() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        let closed = |i: usize| ItemSpec {
            class: EstimateClass(2),
            ..spec(i)
        };
        sync(&mut geometry, 1, 3, true, closed, |_| Estimate::Fixed {
            ems: 2.0,
        });
        assert_eq!(
            geometry.item(1).unwrap().extent,
            30.0 + 10.0,
            "two ems of 15 px and the gap"
        );
        geometry.measured(0, 10.0 + 44.0);
        sync(
            &mut geometry,
            2,
            3,
            true,
            |i| ItemSpec {
                revision: 7,
                ..closed(i)
            },
            |_| Estimate::Fixed { ems: 2.0 },
        );
        assert_eq!(
            geometry.item(1).unwrap().extent,
            44.0 + 10.0,
            "the class's learned extent"
        );
    }

    #[test]
    fn a_known_content_height_estimates_with_the_room_around_it() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 3, true, spec, |_| Estimate::Content {
            summary: ContentSummary::default(),
            around: 2.0,
        });
        geometry.content_extent_known(1, 100.0);
        assert_eq!(
            geometry.item(1).unwrap().extent,
            100.0 + 30.0 + 10.0,
            "content, two ems around it, the gap"
        );
    }

    /// The room a class takes around its content is learned in pixels,
    /// from an item laid out whose content's extent was told; like every
    /// length in pixels it is forgotten when the surroundings change, and
    /// the next estimate is the caller's room again
    #[test]
    fn the_learned_room_around_content_does_not_outlast_its_surroundings() {
        let content = |_| Estimate::Content {
            summary: ContentSummary::default(),
            around: 2.0,
        };
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(&mut geometry, 1, 3, true, spec, content);
        // Item 0 is laid out 50 round its content of 100 (and its gap)
        geometry.content_extent_known(0, 100.0);
        geometry.measured(0, 100.0 + 50.0 + 10.0);
        geometry.content_extent_known(1, 100.0);
        assert_eq!(
            geometry.item(1).unwrap().extent,
            100.0 + 50.0 + 10.0,
            "learned"
        );
        // Other surroundings: 50 was a length under the old ones
        geometry.set_cross(600.0, TextMetrics::default(), UNDER + 1);
        geometry.content_extent_known(2, 100.0);
        assert_eq!(
            geometry.item(2).unwrap().extent,
            100.0 + 30.0 + 10.0,
            "the caller's two ems again"
        );
    }

    #[test]
    fn a_dropped_target_moves_to_the_next_item() {
        let mut geometry = Geometry::default();
        sync(&mut geometry, 1, 5, true, spec, |_| prose(10));
        geometry.keyboard_target = Some(Which::first(2));
        // Item 2 goes: the one now where it was, item 3, takes its place
        let without = |gone: &'static [usize]| {
            move |i: usize| {
                let keys: Vec<usize> = (0..5).filter(|k| !gone.contains(k)).collect();
                spec(keys[i])
            }
        };
        sync(&mut geometry, 2, 4, true, without(&[2]), |_| prose(10));
        assert_eq!(geometry.keyboard_target, Some(Which::first(3)));
        // The last goes: the one before it
        geometry.keyboard_target = Some(Which::first(4));
        sync(&mut geometry, 3, 3, true, without(&[2, 4]), |_| prose(10));
        assert_eq!(geometry.keyboard_target, Some(Which::first(3)));
        // No longer a target (a row turned into a heading): the next
        geometry.keyboard_target = Some(Which::first(1));
        sync(
            &mut geometry,
            4,
            3,
            true,
            |i| ItemSpec {
                navigable: i != 1,
                ..without(&[2, 4])(i)
            },
            |_| prose(10),
        );
        assert_eq!(geometry.keyboard_target, Some(Which::first(3)));
    }

    #[test]
    fn a_row_is_revealed_with_its_heading() {
        let mut geometry = Geometry::default();
        geometry.set_cross(600.0, TextMetrics::default(), UNDER);
        sync(
            &mut geometry,
            1,
            4,
            true,
            |i| ItemSpec {
                navigable: i != 2,
                ..spec(i)
            },
            |_| prose(10),
        );
        for i in 0..4 {
            geometry.measured(i, 50.0);
        }
        assert_eq!(
            geometry.start_with_heading(3),
            geometry.start_at(2),
            "item 2 heads item 3"
        );
        assert_eq!(geometry.start_with_heading(1), geometry.start_at(1));
        assert_eq!(
            geometry.step(1, true),
            Some(3),
            "a heading is never a target"
        );
    }
}
