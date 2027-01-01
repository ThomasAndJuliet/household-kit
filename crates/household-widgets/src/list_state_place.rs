// SPDX-License-Identifier: GPL-3.0-only

//! The reader's place in a list, and where the list's scroller must stand to
//! show it.
//!
//! A scroller of the toolkit keeps how far it is scrolled as a length, and
//! moves it by itself. A reader keeps what stood at the top of the view: an
//! item, or what is above the list in a page that scrolls whole. The two are
//! made to agree in each layout, in this order (`layout::listed`):
//!
//! 1. where the scroller was moved since the layout before, the place is
//!    taken from where it stands, among the boxes of that layout
//!    ([`Reader::moved_to`]);
//! 2. the list is laid out, and the scroller is put where the place stands
//!    among the boxes of this layout ([`Reader::laid_out`]).
//!
//! So nothing that changes the boxes moves the reader: another width, one
//! column where there were two, another stage of the view, items that come and
//! go.
//!
//! **An item that moves does not take the reader with it.** In a list that is ordered
//! by what is newest, the item at the top of the view can go to the top of the list
//! for something that the reader had no part in. So an item that has moved past the
//! one before it or after it gives the place on to one in the view that has not, where
//! that one is seen ([`Reader::passed_on`]).
//!
//! **Where the place goes when what has it is no longer shown** is one rule, for a row
//! and for a group's heading ([`Reader::place_among`], [`Reader::top_of_place`]):
//!
//! - hidden, it is still the place. What is shown next after it stands for it, or else
//!   what was last before it, until it is shown again;
//! - gone from the list, it gives the place on to the one that came next after it and is
//!   still there, or else to the last before it;
//! - a group that is folded while it is read has its heading left, and that is the place,
//!   where the heading is seen ([`Reader::at_a_fold`]).
//!
//! **The lengths that are kept** ([`Place`]) were taken among the boxes of an
//! earlier layout: how far into its item the view began, or how far down the
//! page above the list. Among the boxes of this one each counts only as far as
//! what it is measured in reaches now, an item that became shorter or a page
//! with less above its list. It is kept as it was taken, so where there is room
//! for it again the view begins there again.
//!
//! Every box of an item that is built is read from the plan that the list is
//! shown by. Items that are left out (`super::window`) have one box for each run
//! of them, which is that of the empty part that stands for the run, and an item in
//! a run stands where the lengths of those before it say.
//! So what is said here holds of the one as of the other, and a scroll into an
//! empty part, or a jump to an item in it, needs no rule of its own: the place
//! is that item, the next view has it built, and the layout of that view puts it
//! where the place says. All lengths are down from the top of what the scroller scrolls.

use super::Heading;
use super::blocks::{Items, KeptOf};
use super::keyboard::{KeyboardEffects, OneStop};
use super::window::{Control, Search};
use crate::focus::nearest;
use crate::said::Name;
use cosmic::iced::Point;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// Where a revealed item is brought to
/// ([`ListState::reveal`](crate::view::ListState::reveal)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    /// To the top of the view, as a link does.
    Start,
    /// Just into view, moving no more than is needed, and not at all where it
    /// is in view already.
    Nearest,
}

/// The boxes of a list's items and groups in one layout: those that are
/// shown.
///
/// A box is kept for each item that is built, and one for each run of items that
/// are left out. Where an item stands in a run is reckoned from the lengths of
/// those before it, when it is asked. So what a layout costs here is what is built,
/// however long the list is.
#[derive(Clone, Debug, Default)]
pub(crate) struct Boxes {
    /// Every item of the list as it was laid out, the hidden ones among them.
    pub(super) items: Rc<Items>,
    /// The boxes, in the list's order: the first column's and then the second's.
    pieces: Vec<Piece>,
    /// The groups shown, in the same order.
    groups: Vec<GroupBox>,
    pub(crate) has_sticky: bool,
    /// From where to where each column goes across.
    columns: Vec<Range<f32>>,
}

/// One box: an item that is built, or a run of items that are left out.
#[derive(Clone, Debug)]
struct Piece {
    /// The numbers of its items in the list. A hidden one among them has no room.
    items: Range<usize>,
    top: f32,
    /// How long it is, as the plan says. It is not the difference of its two ends:
    /// far down a list those are large numbers, and a small part of the length is
    /// lost in them.
    length: f32,
    /// The number of its group among the groups shown.
    group: usize,
    /// The gap between two of its items, where they are left out. None of one that
    /// is built.
    left_out: Option<f32>,
}

impl Piece {
    fn reach(&self) -> Range<f32> {
        self.top..self.top + self.length
    }
}

/// Where one item stands.
#[derive(Clone, Debug)]
pub(super) struct Stands {
    /// Its number in the list.
    number: usize,
    top: f32,
    length: f32,
    /// The number of its group among the groups shown.
    group: usize,
}

impl Stands {
    fn reach(&self) -> Range<f32> {
        self.top..self.top + self.length
    }
}

/// The box of one group, its heading included.
#[derive(Clone, Debug, PartialEq)]
struct GroupBox {
    heading: Option<(Heading, Range<f32>)>,
    id: Name,
    reach: Range<f32>,
    /// The number of its column.
    column: usize,
    /// The number of its first box among the pieces.
    first: usize,
}

impl GroupBox {
    fn reserve(&self, page: f32) -> f32 {
        if let Some((Heading::Sticky(_), reach)) = &self.heading {
            let height = reach.end - reach.start;
            if height <= page / 3.0 {
                return height;
            }
        }
        0.0
    }

    fn folded(&self) -> bool {
        matches!(self.heading, Some((Heading::Folded, _)))
    }
}

impl Boxes {
    /// Move only the heading's rendering. All distances in the plan remain
    /// valid, including the slot it leaves behind. Columns share no edge.
    pub(crate) fn position_headings(&self, top: f32, page: f32) {
        for (i, group) in self.groups.iter().enumerate() {
            if let Some((Heading::Sticky(shift), natural)) = &group.heading {
                let height = group.reserve(page);
                let limit = self
                    .groups
                    .get(i + 1)
                    .filter(|next| next.column == group.column)
                    .map_or(group.reach.end, |next| next.reach.start);
                let y = if height > 0.0 && top < limit {
                    top.min(limit - height)
                } else {
                    natural.start
                };
                shift.set((y - natural.start).max(0.0));
            }
        }
    }

    pub(super) fn reserve(&self, key: &Name, page: f32) -> f32 {
        self.of_key(key)
            .and_then(|item| self.groups.get(item.group))
            .map_or(0.0, |group| group.reserve(page))
    }

    pub(super) fn visible_room(&self, room: &RoomOf, page: f32) -> f32 {
        match room {
            RoomOf::Heading(id) => self
                .groups
                .iter()
                .find(|g| &g.id == id)
                .and_then(|g| g.heading.as_ref())
                .map_or(0.0, |(h, _)| -h.shift()),
            RoomOf::Item(key) => self.reserve(key, page),
            RoomOf::Head | RoomOf::Foot => 0.0,
        }
    }

    /// The boxes of these items, none of which was told yet.
    pub(crate) fn of(items: Rc<Items>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    /// A column begins, which goes `across`. The groups told after it stand in it.
    pub(crate) fn column(&mut self, across: Range<f32>) {
        self.columns.push(across);
    }

    /// A group is shown at `reach`. The items told after it are its own.
    pub(crate) fn group(&mut self, id: Name, reach: Range<f32>) {
        self.groups.push(GroupBox {
            heading: None,
            id,
            reach,
            column: self.columns.len().saturating_sub(1),
            first: self.pieces.len(),
        });
    }

    pub(crate) fn heading(&mut self, mode: Heading, reach: Range<f32>) {
        if let Some(group) = self.groups.last_mut() {
            self.has_sticky |= matches!(mode, Heading::Sticky(_));
            group.heading = Some((mode, reach));
        }
    }

    /// The item of this number is shown at `top` and is so long.
    pub(crate) fn item(&mut self, number: usize, top: f32, length: f32) {
        self.push(number..number + 1, top, length, None);
    }

    /// The items of these numbers are left out, with this `gap` between those of them
    /// that are shown, and have the room from `top` that is so long.
    pub(crate) fn left_out(&mut self, items: Range<usize>, gap: f32, top: f32, length: f32) {
        self.push(items, top, length, Some(gap));
    }

    fn push(&mut self, items: Range<usize>, top: f32, length: f32, left_out: Option<f32>) {
        self.pieces.push(Piece {
            items,
            top,
            length,
            group: self.groups.len().saturating_sub(1),
            left_out,
        });
    }

    /// Where the item of this number stands. None where it is not shown.
    fn stands(&self, number: usize) -> Option<Stands> {
        let at = self
            .pieces
            .partition_point(|piece| piece.items.end <= number);
        let piece = self.pieces.get(at)?;
        if !piece.items.contains(&number) || !self.items.is_shown(number) {
            return None;
        }
        let (top, length) = match piece.left_out {
            None => (piece.top, piece.length),
            Some(gap) => {
                let before = self.items.length_of(piece.items.start..number, gap);
                let gap = if before.shown > 0 { gap } else { 0.0 };
                (piece.top + before.length + gap, self.items.length(number))
            }
        };
        Some(Stands {
            number,
            top,
            length,
            group: piece.group,
        })
    }

    /// Where the item of this key stands. None where it is not shown.
    fn of_key(&self, key: &Name) -> Option<Stands> {
        self.stands(self.items.number(key)?)
    }

    /// Where the item of this key is.
    pub(super) fn reach(&self, key: &Name) -> Option<Range<f32>> {
        self.of_key(key).map(|item| item.reach())
    }

    /// Whether the item of this key is built (has its own laid-out piece rather
    /// than standing inside an estimated `LeftOut` run).
    pub(super) fn is_built(&self, key: &Name) -> bool {
        let Some(number) = self.items.number(key) else {
            return false;
        };
        let at = self
            .pieces
            .partition_point(|piece| piece.items.end <= number);
        self.pieces
            .get(at)
            .is_some_and(|piece| piece.items.contains(&number) && piece.left_out.is_none())
    }

    /// Whether an item that reaches into `seen` is left out.
    pub(super) fn leaves_out(&self, seen: Range<f32>) -> bool {
        self.pieces.iter().any(|piece| {
            let reach = piece.reach();
            piece.left_out.is_some() && reach.end > seen.start && reach.start < seen.end
        })
    }

    /// The part of the list that has what is `at` this point.
    pub(super) fn room_at(&self, at: Point) -> Room {
        let columns = self.columns.iter().enumerate();
        let column = columns
            .filter(|(_, across)| across.contains(&at.x))
            .map(|(number, across)| (number, across.clone()))
            .next();
        if let Some((column, across)) = column {
            let is_here = |group: &GroupBox| group.column == column;
            let of = |piece: &Piece| self.groups.get(piece.group);
            let mut built = self.pieces.iter().filter(|piece| piece.left_out.is_none());
            let item =
                built.find(|item| item.reach().contains(&at.y) && of(item).is_some_and(is_here));
            if let Some((item, key)) =
                item.and_then(|item| Some((item, self.items.key(item.items.start)?)))
            {
                return Room {
                    of: RoomOf::Item(key.clone()),
                    across,
                    reach: item.reach(),
                };
            }
            let mut groups = self.groups.iter();
            let group = groups.find(|group| is_here(group) && group.reach.contains(&at.y));
            if let Some(group) = group {
                let end = self
                    .of_group(&group.id)
                    .map_or(group.reach.end, |(_, first)| first.top);
                return Room {
                    of: RoomOf::Heading(group.id.clone()),
                    across,
                    reach: group.reach.start..end,
                };
            }
        }
        let start = self.start().unwrap_or(f32::INFINITY);
        let (of, reach) = if at.y < start {
            (RoomOf::Head, 0.0..start)
        } else {
            (RoomOf::Foot, self.end()..f32::INFINITY)
        };
        Room {
            of,
            across: f32::NEG_INFINITY..f32::INFINITY,
            reach,
        }
    }

    /// Where this part of the list begins. None where it is not shown.
    fn top_of(&self, room: &RoomOf) -> Option<f32> {
        match room {
            RoomOf::Item(key) => self.of_key(key).map(|item| item.top),
            RoomOf::Heading(id) => self
                .groups
                .iter()
                .find(|g| g.id == *id)
                .map(|g| g.reach.start),
            RoomOf::Head => Some(0.0),
            RoomOf::Foot => Some(self.end()),
        }
    }

    /// Where the list ends, which is where the longest of its columns does.
    fn end(&self) -> f32 {
        let ends = self.groups.iter().map(|group| group.reach.end);
        ends.fold(0.0, f32::max)
    }

    /// The key of the first item that is left out in `between`, or of the last
    /// where it is not `forward`. Those up to the item `past` are passed over.
    ///
    /// So is one whose key was given to another item before it. An item is built by
    /// its key, so that one would be built again and again, and this one never
    /// ([`Mistake::KeyGivenTwice`](crate::problem::Mistake::KeyGivenTwice)).
    pub(super) fn left_out_in(
        &self,
        between: Range<f32>,
        forward: bool,
        past: Option<&Name>,
    ) -> Option<&Name> {
        let past = past.and_then(|past| self.items.number(past));
        let first_in = |run: &Piece| {
            let mut its = run.items.clone();
            match past {
                Some(past) if forward => its.start = its.start.max(past + 1),
                Some(past) => its.end = its.end.min(past),
                None => {}
            }
            loop {
                let number = if forward {
                    self.items.first_shown(its.clone())?
                } else {
                    self.items.last_shown(its.clone())?
                };
                let key = self.items.key(number)?;
                if self.items.number(key) == Some(number) {
                    return Some(key);
                }
                if forward {
                    its.start = number + 1;
                } else {
                    its.end = number;
                }
            }
        };
        let mut runs = self.pieces.iter().filter(|piece| {
            let reach = piece.reach();
            piece.left_out.is_some() && reach.start >= between.start && reach.end <= between.end
        });
        if forward {
            runs.find_map(first_in)
        } else {
            runs.rev().find_map(first_in)
        }
    }

    /// The key of the last item that is built with none left out between it and the
    /// item `from`, going down the list or, where it is not `forward`, up. None where
    /// `from` is not built.
    pub(super) fn built_from(&self, from: &Name, forward: bool) -> Option<&Name> {
        let number = self.items.number(from)?;
        let is_built = |piece: &&Piece| piece.left_out.is_none();
        let mut built = self.pieces.iter().filter(is_built);
        built.find(|piece| piece.items.contains(&number))?;
        let last = if forward {
            let after = self
                .pieces
                .iter()
                .skip_while(|piece| piece.items.end <= number);
            after.take_while(is_built).last()
        } else {
            let before = self.pieces.iter().rev();
            let before = before.skip_while(|piece| piece.items.start > number);
            before.take_while(is_built).last()
        };
        self.items.key(last?.items.start)
    }

    /// The box of the group of this id, and that of its first item or run of items.
    fn of_group(&self, id: &Name) -> Option<(&GroupBox, &Piece)> {
        let at = self.groups.iter().position(|group| group.id == *id)?;
        let group = self.groups.get(at)?;
        let first = self.pieces.get(group.first)?;
        (first.group == at).then_some((group, first))
    }

    /// Where the list begins, which is where its first group does. None where
    /// nothing in it is shown.
    fn start(&self) -> Option<f32> {
        self.groups.first().map(|group| group.reach.start)
    }

    /// The first item in `piece` that ends below `top`, or its last.
    fn item_in(&self, piece: &Piece, top: f32) -> Option<Stands> {
        let number = match piece.left_out {
            None => piece.items.start,
            Some(gap) => self
                .items
                .number_at(piece.items.clone(), gap, top - piece.top)?,
        };
        self.stands(number)
    }

    /// The last item shown.
    fn last(&self) -> Option<Stands> {
        self.item_in(self.pieces.last()?, f32::INFINITY)
    }

    /// The place of a view that begins at `top`. In the list it is at the first
    /// item that ends below that. With two columns that is an item of the
    /// first, unless the first has ended above. Below every item it is at the
    /// last.
    fn place_at(&self, top: f32) -> Place {
        let in_head = top <= 0.0 || self.start().is_none_or(|start| top < start);
        let here = self.pieces.iter().find(|piece| piece.reach().end > top);
        let here = here.map_or_else(|| self.last(), |piece| self.item_in(piece, top));
        let key = here.and_then(|item| Some((self.items.key(item.number)?, item.top)));
        match key {
            Some((key, start)) if !in_head => Place::At {
                item: key.clone(),
                into: top - start,
            },
            _ => Place::Head(top),
        }
    }
}

/// A part of what a list's scroller scrolls, as one that a control can be in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Room {
    pub(super) of: RoomOf,
    /// From where to where it goes across, and down.
    pub(super) across: Range<f32>,
    pub(super) reach: Range<f32>,
}

impl Room {
    /// Whether what is `at` this point is in it.
    pub(super) fn has(&self, at: Point) -> bool {
        self.across.contains(&at.x) && self.reach.contains(&at.y)
    }
}

/// What a [`Room`] is the room of. It is the same in every layout, wherever the
/// room is and whatever else is built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RoomOf {
    /// The item of this key.
    Item(Name),
    /// What the group of this id has above its items.
    Heading(Name),
    /// What a page has above the list ([`List::in_a_page`](crate::view::List::in_a_page)).
    Head,
    /// What it has below the list.
    Foot,
}

/// Where the reader is: what they have at the top of the view, or that they are at
/// the end.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Place {
    /// The view begins above the list, or at the very top: so many pixels down
    /// from the very top. A reader there stays there whatever becomes longer or
    /// comes first, a page's title or a new item.
    Head(f32),
    /// The view begins so many pixels below the top of the heading of this group, or
    /// above it where that is less than nothing: what a link to a group goes to, and all
    /// that there is of a folded one.
    Heading(Name, f32),
    /// The view begins so many pixels below the top of this item. That is less
    /// than nothing where it begins above the item, at its group's heading.
    At { item: Name, into: f32 },
    /// The view ends where everything ends, and something in it is left out. Only
    /// what is built has its real length, so no item can be said to be at the top
    /// yet. Once all that is seen there is built the place is the item at the top,
    /// as anywhere: a reader at the end stays with what they read when more is
    /// added after it.
    End,
}

impl Default for Place {
    fn default() -> Self {
        Self::Head(0.0)
    }
}

/// Where an application asks to go ([`ListState`](crate::view::ListState)).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Jump {
    /// To the very top, what is above the list included.
    Top,
    /// To where the list begins, from anywhere below that; from above it
    /// nowhere.
    Start,
    /// To the group of this id, brought to the top of the view.
    Group(Name),
    /// To the item of this key.
    Item(Name, Reveal),
    /// To the control that reaches so far down from the top of this room, the
    /// nearest way. If it is an item's and all of the item can be seen at once,
    /// all of it is brought into view.
    Control(RoomOf, Range<f32>),
}

/// How many layouts a [`Jump::Item`] may wait for an unbuilt target to be
/// built before giving up: enough for a relayout before the next view arrives
/// and the view that builds it, with a bound so a target that is never built
/// cannot loop.
const MAX_JUMP_WAITS: u8 = 3;

/// The reader of a list: their place, and what it is read among. A list keeps
/// it from one layout to the next.
#[derive(Debug, Default)]
pub(crate) struct Reader {
    place: Place,
    /// A jump asked for since the last layout. The next one makes it: only a
    /// layout knows where anything stands. So it may be asked before the list
    /// was ever shown.
    pub(super) jump: Option<Jump>,
    /// How many layouts a pending [`Jump::Item`] has waited for its target to
    /// be built ([`MAX_JUMP_WAITS`]).
    jump_waits: u8,
    /// Those of the last layout, shared with the widget it laid out.
    pub(super) boxes: Rc<Boxes>,
    /// How high the view was in the last layout. None before there was one.
    pub(super) page: Option<f32>,
    /// The furthest down that the view could begin in the last layout.
    most: f32,
    /// The items as the last view has them, laid out yet or not. The next view's are
    /// told from these, and take from them the lengths that are known.
    pub(crate) latest: Rc<Items>,
    /// Retain the filtered blocks for closed groups across views.
    pub(crate) folded: HashMap<Name, Items>,
    /// What that view was given, by its groups' ids: for each group, what is kept of
    /// what it was given, in that order.
    pub(crate) kept: HashMap<Name, Vec<KeptOf>>,
    /// The control that had the focus when that was looked at last. The item it is
    /// in is built wherever it is.
    pub(super) focused: Option<Control>,
    /// Tab looking for a control among items that are left out, while it does.
    pub(super) search: Option<Search>,
    /// One-stop keyboard state: the row in hand (by key) and who has the
    /// keyboard (`Elsewhere`, `InHand`, `Lent`, or `OnItsWay`).
    pub(super) one_stop: OneStop,
    /// Effects produced by pre-widget transitions (`focus_in_hand`,
    /// `reconcile_in_hand`, `mounted`) that `Listed` carries out on its next
    /// traversal so no `KeyboardEffects` is ever dropped.
    pub(super) deferred: KeyboardEffects,
    /// Counts committed layouts so `OnItsWay` wait limits count layouts rather
    /// than pointer or key-release events within a single layout.
    pub(super) layout_gen: u64,
}

impl Reader {
    /// Make this jump in the next layout.
    pub(crate) fn go_to(&mut self, jump: Jump) {
        self.jump = Some(jump);
        self.jump_waits = 0;
    }

    pub(crate) fn position_headings(&self, top: f32) {
        self.boxes
            .position_headings(top, self.page.unwrap_or_default());
    }

    /// Keep a point in the text at the first uncovered line. At a push,
    /// that line belongs to the incoming heading.
    fn reading_at(&self, top: f32) -> Place {
        if !self.boxes.has_sticky && !self.boxes.groups.iter().any(GroupBox::folded) {
            return self.boxes.place_at(top);
        }
        if top <= self.boxes.start().unwrap_or_default() {
            return Place::Head(top);
        }
        let page = self.page.unwrap_or_default();
        let Some(group) = self.boxes.groups.iter().find(|g| g.reach.end > top) else {
            return self.boxes.place_at(top);
        };
        let height = group.reserve(page);
        if group.folded() || (height > 0.0 && top < group.reach.start) {
            return Place::Heading(group.id.clone(), top - group.reach.start);
        }
        let here = self.boxes.place_at(top + height);
        if height > 0.0
            && let Place::At { ref item, .. } = here
            && let Some(next) = self
                .boxes
                .of_key(item)
                .and_then(|s| self.boxes.groups.get(s.group))
            && next.id != group.id
        {
            return Place::Heading(next.id.clone(), top - next.reach.start);
        }
        here
    }

    /// The scroller was moved to `top` since the list was laid out: that is
    /// where the reader is now.
    pub(crate) fn moved_to(&mut self, top: f32) {
        // A scroller says how far it is scrolled in whole pixels, the nearest.
        let is_at_the_end = self.most > 0.0 && top >= self.most - 0.5;
        self.place = if is_at_the_end && !self.is_built_from(top) {
            Place::End
        } else {
            self.reading_at(top)
        };
    }

    /// Whether every item is built that is seen in a view that begins at `top`.
    fn is_built_from(&self, top: f32) -> bool {
        let page = self.page.unwrap_or_default();
        !self.boxes.leaves_out(top..top + page)
    }

    /// The groups being read in a view that begins at `top`, one for each
    /// column that has any: the group of the item being read, and in the other
    /// column the first that reaches below `top`.
    ///
    /// The place and `top` differ where the list ends too soon for the place to
    /// be at the top of the view. What was gone to is then what is being read,
    /// until the reader moves away.
    pub(crate) fn groups_read(&self, top: f32) -> Vec<Name> {
        let read = self.group_read();
        let columns = self.boxes.groups.chunk_by(|a, b| a.column == b.column);
        columns
            .filter_map(|column| {
                let here =
                    read.filter(|read| column.iter().any(|group| group.column == read.column));
                here.or_else(|| column.iter().find(|group| group.reach.end > top))
            })
            .map(|group| group.id.clone())
            .collect()
    }

    /// The group that has the place. None where the view begins above the list, or is at
    /// its end.
    fn group_read(&self) -> Option<&GroupBox> {
        match &self.place {
            Place::Head(_) | Place::End => None,
            Place::At { item, .. } => self
                .shown_for(item)
                .and_then(|item| self.boxes.groups.get(item.group)),
            Place::Heading(id, _) => self.group_for(id),
        }
    }

    /// The list was laid out with its items at `boxes`, in a view `page` high that can begin at `most` at the furthest. The answer
    /// is where it must begin: where the place stands now, or where a jump
    /// that waited goes.
    pub(crate) fn laid_out(&mut self, boxes: Rc<Boxes>, page: f32, most: f32) -> f32 {
        self.layout_gen = self.layout_gen.wrapping_add(1);
        let built = boxes.pieces.iter().filter(|piece| piece.left_out.is_none());
        for piece in built {
            boxes.items.laid_out(piece.items.start, piece.length);
        }
        self.place = self.place_among(&boxes.items);
        self.boxes = boxes;
        self.page = Some(page);
        self.most = most;
        let top = self.top_of_place().clamp(0.0, most);
        if self.place == Place::End && self.is_built_from(top) {
            self.place = self.reading_at(top);
        }
        // What is not in the list, or is hidden in it, cannot be brought into
        // view, and the jump is over. A `Jump::Item` whose target is shown but
        // still `LeftOut` (estimated) stays pending up to `MAX_JUMP_WAITS`
        // layouts so the next view builds it and snaps to its real height.
        let pending = self.jump.take();
        let keep_waiting = match &pending {
            Some(Jump::Item(key, _)) => {
                let is_shown = self
                    .boxes
                    .items
                    .number(key)
                    .is_some_and(|number| self.boxes.items.is_shown(number));
                is_shown && !self.boxes.is_built(key) && self.jump_waits < MAX_JUMP_WAITS
            }
            _ => false,
        };
        let target = pending
            .as_ref()
            .and_then(|jump| self.target_of(jump.clone(), top));
        if keep_waiting {
            self.jump = pending;
            self.jump_waits = self.jump_waits.saturating_add(1);
        } else {
            self.jump_waits = 0;
        }
        let Some((reach, place, reveal)) = target else {
            return top;
        };
        let to = match reveal {
            Reveal::Start => reach.start,
            Reveal::Nearest => nearest(reach.start, reach.end, top, page),
        };
        let to = to.clamp(0.0, most);
        match reveal {
            // What stands at the very top is gone to by going there, and there
            // the reader stays.
            Reveal::Start if reach.start <= 0.0 => self.place = Place::Head(0.0),
            // What a link went to is what is being read, also where the list
            // ends too soon for it to be at the top.
            Reveal::Start => self.place = place,
            Reveal::Nearest if to == top => {}
            Reveal::Nearest => self.moved_to(to),
        }
        to
    }

    /// Where that to which `jump` goes stands, the place of a view that begins
    /// at its top, and how it is brought into view, for a reader whose view
    /// begins at `top`. None where it is not shown, or there is nowhere to go.
    fn target_of(&self, jump: Jump, top: f32) -> Option<(Range<f32>, Place, Reveal)> {
        match jump {
            Jump::Top => Some((0.0..0.0, Place::Head(0.0), Reveal::Start)),
            Jump::Start => {
                let first = self.boxes.groups.first()?;
                let start = Some(first.reach.start).filter(|start| *start < top)?;
                let place = Place::Heading(first.id.clone(), 0.0);
                Some((start..start, place, Reveal::Start))
            }
            Jump::Item(key, reveal) => {
                let mut reach = self.boxes.reach(&key)?;
                reach.start -= self.boxes.reserve(&key, self.page?);
                let place = Place::At {
                    item: key,
                    into: 0.0,
                };
                Some((reach, place, reveal))
            }
            Jump::Control(room, control) => {
                let top = self.boxes.top_of(&room)?;
                let reserve = self.boxes.visible_room(&room, self.page?).max(0.0);
                let whole = match &room {
                    RoomOf::Item(key) => self.boxes.reach(key),
                    RoomOf::Heading(_) | RoomOf::Head | RoomOf::Foot => None,
                };
                let fits = |reach: &Range<f32>| {
                    self.page
                        .is_some_and(|page| reach.end - reach.start <= page - reserve)
                };
                let mut reach = whole
                    .filter(fits)
                    .unwrap_or(top + control.start..top + control.end);
                reach.start -= reserve;
                let place = self.reading_at(reach.start);
                Some((reach, place, Reveal::Nearest))
            }
            Jump::Group(id) => {
                let group = self.boxes.groups.iter().find(|g| g.id == id)?;
                let place = Place::Heading(id, 0.0);
                Some((group.reach.clone(), place, Reveal::Start))
            }
        }
    }

    /// Where the place stands among the boxes now, within the view's ends or
    /// not.
    fn top_of_place(&self) -> f32 {
        match &self.place {
            Place::Head(down) => self.boxes.start().map_or(*down, |start| down.min(start)),
            Place::End => self.most,
            Place::Heading(id, into) => self.group_for(id).map_or(0.0, |shown| {
                let reaches = match &shown.heading {
                    Some((_, reach)) if shown.id == *id => reach.end - reach.start,
                    _ => 0.0,
                };
                shown.reach.start + into.min(reaches)
            }),
            Place::At { item, into } => self.shown_for(item).map_or(0.0, |shown| {
                let is_it = self.boxes.items.key(shown.number) == Some(item);
                let reaches = if is_it { shown.length } else { 0.0 };
                let reserve = self
                    .boxes
                    .groups
                    .get(shown.group)
                    .map_or(0.0, |g| g.reserve(self.page.unwrap_or_default()));
                shown.top + into.min(reaches) - reserve
            }),
        }
    }

    /// The item shown that stands for `item`: itself, or while it is hidden the
    /// next one shown, or else the last. A hidden item is still the place:
    /// shown again, with nothing scrolled between, it is where the reader left
    /// it. None where nothing is shown.
    fn shown_for(&self, item: &Name) -> Option<Stands> {
        let items = &self.boxes.items;
        let shown = items
            .number(item)
            .and_then(|at| items.first_shown(at..items.len()));
        let shown = shown.and_then(|number| self.boxes.stands(number));
        shown.or_else(|| self.boxes.last())
    }

    /// The group shown that stands for the one of this id, as [`Self::shown_for`] says
    /// of an item.
    fn group_for(&self, id: &Name) -> Option<&GroupBox> {
        let shown = |id: &Name| self.boxes.groups.iter().find(|group| group.id == *id);
        shown(id).or_else(|| {
            let all = self.boxes.items.group_ids();
            let at = all.iter().position(|one| *one == id)?;
            nearest_to(at, all.len(), |number| shown(all.get(number)?))
        })
    }

    /// The place in a list of these `items`: where the row or the group that has it is
    /// not among them, the first that came after it and is takes its place, or else
    /// the last that came before. An item that has moved among them passes it on, and a
    /// group that was folded has its heading ([`Self::at_a_fold`]).
    pub(super) fn place_among(&self, items: &Items) -> Place {
        if let Some(heading) = self.at_a_fold() {
            return heading;
        }
        let old = &self.boxes.items;
        let next = match &self.place {
            Place::Head(_) | Place::End => return self.place.clone(),
            Place::Heading(id, into) => {
                let all = old.group_ids();
                let at = all.iter().position(|one| *one == id);
                let Some(at) = at.filter(|_| items.of_group(id).is_none()) else {
                    return self.place.clone();
                };
                let is_there = |id: &&&Name| items.of_group(id).is_some();
                nearest_to(at, all.len(), |number| all.get(number).filter(is_there))
                    .map(|id| Place::Heading((*id).clone(), into.min(0.0)))
            }
            Place::At { item, .. } if items.has(item) => self
                .passed_on(item, items)
                .or_else(|| Some(self.place.clone())),
            Place::At { item, into } => {
                let at = old.number(item).unwrap_or(0);
                let is_there = |key: &&Name| items.has(key);
                nearest_to(at, old.len(), |number| old.key(number).filter(is_there)).map(|key| {
                    Place::At {
                        item: key.clone(),
                        into: into.min(0.0),
                    }
                })
            }
        };
        next.unwrap_or_default()
    }

    /// The heading of a group that the last view folded while it was read, in any column,
    /// as the place: as far from the top of the view as it was seen, which for one that
    /// stayed in view is at the top. So the heading that was pressed stays under the
    /// pointer. Where the heading of the group that has the place was scrolled away, it
    /// comes to the top.
    fn at_a_fold(&self) -> Option<Place> {
        if self.folded.is_empty() || matches!(self.place, Place::Head(_)) {
            return None;
        }
        let top = self.top_of_place().clamp(0.0, self.most);
        let read = self.group_read().map(|group| &group.id);
        self.groups_read(top).into_iter().find_map(|id| {
            let group = self.boxes.groups.iter().find(|group| group.id == id)?;
            let (heading, reach) = group.heading.as_ref()?;
            if group.folded() || !self.folded.contains_key(&id) {
                return None;
            }
            let into = top - (reach.start + heading.shift());
            if into < reach.end - reach.start {
                Some(Place::Heading(id, into))
            } else {
                (read == Some(&id)).then_some(Place::Heading(id, 0.0))
            }
        })
    }

    /// The place given on by `item`, which has it and has moved among `items`: to the
    /// next item in the view that has not, at the height where that one is seen. None
    /// where it has not moved, and where all in the view after it have, as when the
    /// whole order is another: then it keeps the place.
    ///
    /// Which of two neighbours moved past the other cannot be told from the two alone.
    /// Where it was the other, the place goes on all the same, and nothing is seen
    /// of it: the item that takes it stays where it is.
    fn passed_on(&self, item: &Name, items: &Items) -> Option<Place> {
        let old = &self.boxes.items;
        let at = old.number(item)?;
        if !self.has_moved(at, items) {
            return None;
        }
        // Where the view begins, which is not where the place says if the list ends
        // too soon for that.
        let top = self.top_of_place().clamp(0.0, self.most);
        let foot = top + self.page?;
        let mut after = at + 1;
        while let Some(number) = old.first_shown(after..old.len()) {
            let stands = self.boxes.stands(number)?;
            if stands.top >= foot {
                break;
            }
            let key = old.key(number)?;
            let is_shown = items.number(key).is_some_and(|now| items.is_shown(now));
            if is_shown && !self.has_moved(number, items) {
                return Some(Place::At {
                    item: key.clone(),
                    into: top + self.boxes.reserve(key, self.page?) - stands.top,
                });
            }
            after = number + 1;
        }
        None
    }

    /// Whether the item that had this number in the last layout has moved among
    /// `items`: of those that are still there, the one that came just before it comes
    /// after it now, or the one just after it before. So one that is put in beside it,
    /// or taken out, is no move.
    fn has_moved(&self, number: usize, items: &Items) -> bool {
        let old = &self.boxes.items;
        let now = |number: usize| items.number(old.key(number)?);
        let Some(here) = now(number) else {
            return false;
        };
        let before = (0..number).rev().find_map(now);
        let after = (number + 1..old.len()).find_map(now);
        before.is_some_and(|before| before > here) || after.is_some_and(|after| after < here)
    }
}

/// What `find` has for the number nearest to `at` of so many, those after it before
/// those that come before it.
fn nearest_to<T>(at: usize, count: usize, find: impl Fn(usize) -> Option<T>) -> Option<T> {
    (at..count).chain((0..at).rev()).find_map(find)
}

#[cfg(test)]
#[path = "list_state_place_tests.rs"]
mod tests;
