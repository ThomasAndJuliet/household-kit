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
//! **The lengths that are kept** ([`Place`]) were taken among the boxes of an
//! earlier layout: how far into its item the view began, or how far down the
//! page above the list. Among the boxes of this one each counts only as far as
//! what it is measured in reaches now, an item that became shorter or a page
//! with less above its list. It is kept as it was taken, so where there is room
//! for it again the view begins there again.
//!
//! Every box of an item that is built is read from the plan that the list is
//! shown by. An item that is left out (`super::window`) has the part it is taken
//! to have of the empty one that stands for it, which is read from the plan too.
//! So what is said here holds of the one as of the other, and a scroll into an
//! empty part, or a jump to an item in it, needs no rule of its own: the place
//! is that item, the next view has it built, and the layout of that view puts it
//! where the place says. All lengths are down from the top of what the scroller scrolls.

use super::super::Name;
use super::window::{Control, Item, Known, Search};
use crate::scroll_list;
use cosmic::iced::Point;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// Where a revealed item is brought to
/// ([`ListState::reveal`](super::ListState::reveal)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    /// To the top of the view, as a link does.
    Start,
    /// Just into view, moving no more than is needed, and not at all where it
    /// is in view already.
    Nearest,
}

impl From<Reveal> for scroll_list::Reveal {
    fn from(reveal: Reveal) -> Self {
        match reveal {
            Reveal::Start => Self::Start { margin: 0.0 },
            Reveal::Nearest => Self::Nearest,
        }
    }
}

/// The boxes of a list's items and groups in one layout: those that are
/// shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Boxes {
    /// The items shown, in the list's order: the first column's and then the
    /// second's.
    items: Vec<ItemBox>,
    /// The numbers among them of those that are built. In a list that leaves items
    /// out these are few, and what is asked of the built is asked of them alone.
    built: Vec<usize>,
    /// The number of the item of each key among them, and of two of one key the
    /// first's.
    numbers: HashMap<Name, usize>,
    /// The groups shown, in the same order.
    groups: Vec<GroupBox>,
    /// From where to where each column goes across.
    columns: Vec<Range<f32>>,
}

/// The box of one item.
#[derive(Clone, Debug, PartialEq)]
struct ItemBox {
    key: Name,
    reach: Range<f32>,
    /// The number of its group among the groups shown.
    group: usize,
    /// Whether it is in the plan, or left out and estimated.
    built: bool,
}

/// The box of one group, its heading included.
#[derive(Clone, Debug, PartialEq)]
struct GroupBox {
    id: Name,
    reach: Range<f32>,
    /// The number of its column.
    column: usize,
    /// The number of its first item among the items shown.
    first: usize,
}

impl Boxes {
    /// A column begins, which goes `across`. The groups told after it stand in it.
    pub(crate) fn column(&mut self, across: Range<f32>) {
        self.columns.push(across);
    }

    /// A group is shown at `reach`. The items told after it are its own.
    pub(crate) fn group(&mut self, id: Name, reach: Range<f32>) {
        self.groups.push(GroupBox {
            id,
            reach,
            column: self.columns.len().saturating_sub(1),
            first: self.items.len(),
        });
    }

    /// An item is shown at `reach`.
    pub(crate) fn item(&mut self, key: Name, reach: Range<f32>) {
        self.push(key, reach, true);
    }

    /// An item is left out, and is taken to be at `reach`.
    pub(crate) fn left_out(&mut self, key: Name, reach: Range<f32>) {
        self.push(key, reach, false);
    }

    fn push(&mut self, key: Name, reach: Range<f32>, built: bool) {
        let group = self.groups.len().saturating_sub(1);
        let number = self.items.len();
        self.numbers.entry(key.clone()).or_insert(number);
        if built {
            self.built.push(number);
        }
        self.items.push(ItemBox {
            key,
            reach,
            group,
            built,
        });
    }

    fn of(&self, key: &Name) -> Option<&ItemBox> {
        self.items.get(*self.numbers.get(key)?)
    }

    /// Where the item of this key is.
    pub(super) fn reach(&self, key: &Name) -> Option<&Range<f32>> {
        self.of(key).map(|item| &item.reach)
    }

    /// The items that are built, in the list's order.
    pub(super) fn built(&self) -> impl Iterator<Item = (&Name, &Range<f32>)> {
        let built = self.built.iter().filter_map(|at| self.items.get(*at));
        built.map(|item| (&item.key, &item.reach))
    }

    /// Whether an item that reaches into `seen` is left out. A list that leaves
    /// items out has one column, so its items stand in their order and the first
    /// that reaches so far is found with no look at those before it.
    pub(super) fn leaves_out(&self, seen: Range<f32>) -> bool {
        if self.built.len() == self.items.len() {
            return false;
        }
        let from = self
            .items
            .partition_point(|item| item.reach.end <= seen.start);
        let items = self.items.iter().skip(from);
        let mut seen = items.take_while(|item| item.reach.start < seen.end);
        seen.any(|item| !item.built)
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
            let of = |item: &ItemBox| self.groups.get(item.group);
            let mut items = self.built.iter().filter_map(|at| self.items.get(*at));
            let item =
                items.find(|item| item.reach.contains(&at.y) && of(item).is_some_and(is_here));
            if let Some(item) = item {
                return Room {
                    of: RoomOf::Item(item.key.clone()),
                    across,
                    reach: item.reach.clone(),
                };
            }
            let mut groups = self.groups.iter();
            let group = groups.find(|group| is_here(group) && group.reach.contains(&at.y));
            if let Some((group, first)) = group.and_then(|group| self.of_group(&group.id)) {
                return Room {
                    of: RoomOf::Heading(group.id.clone()),
                    across,
                    reach: group.reach.start..first.reach.start,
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
            RoomOf::Item(key) => self.reach(key).map(|reach| reach.start),
            RoomOf::Heading(id) => self.of_group(id).map(|(group, _)| group.reach.start),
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
    /// where it is not `forward`, those in `but` passed over.
    ///
    /// So is one whose key was given to another item before it that is built. An item
    /// is built by its key, so that one would be built again and again, and this one
    /// never ([`Mistake::KeyGivenTwice`](super::super::Mistake::KeyGivenTwice)).
    pub(super) fn left_out_in(
        &self,
        between: Range<f32>,
        forward: bool,
        but: Option<&HashSet<Name>>,
    ) -> Option<&Name> {
        let is_there = |item: &&ItemBox| {
            !item.built
                && item.reach.start >= between.start
                && item.reach.end <= between.end
                && but.is_none_or(|but| !but.contains(&item.key))
                && self.of(&item.key).is_some_and(|first| !first.built)
        };
        let mut items = self.items.iter();
        let item = if forward {
            items.find(is_there)
        } else {
            items.rfind(is_there)
        };
        item.map(|item| &item.key)
    }

    /// The box of the group of this id, and that of its first item.
    fn of_group(&self, id: &Name) -> Option<(&GroupBox, &ItemBox)> {
        let at = self.groups.iter().position(|group| group.id == *id)?;
        let group = self.groups.get(at)?;
        let first = self.items.get(group.first)?;
        (first.group == at).then_some((group, first))
    }

    /// Where the list begins, which is where its first group does. None where
    /// nothing in it is shown.
    fn start(&self) -> Option<f32> {
        self.groups.first().map(|group| group.reach.start)
    }

    /// The place of a view that begins at `top`. In the list it is at the first
    /// item that ends below that. With two columns that is an item of the
    /// first, unless the first has ended above. Below every item it is at the
    /// last.
    fn place_at(&self, top: f32) -> Place {
        let in_head = top <= 0.0 || self.start().is_none_or(|start| top < start);
        let here = self.items.iter().find(|item| item.reach.end > top);
        match here.or(self.items.last()) {
            Some(item) if !in_head => Place::At {
                item: item.key.clone(),
                into: top - item.reach.start,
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
    /// What a page has above the list ([`List::in_a_page`](super::List::in_a_page)).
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

/// Where an application asks to go ([`ListState`](super::ListState)).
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

/// The reader of a list: their place, and what it is read among. A list keeps
/// it from one layout to the next.
#[derive(Debug, Default)]
pub(crate) struct Reader {
    place: Place,
    /// A jump asked for since the last layout. The next one makes it: only a
    /// layout knows where anything stands. So it may be asked before the list
    /// was ever shown.
    pub(super) jump: Option<Jump>,
    /// Every item in the last layout, the hidden ones among them.
    pub(super) items: Rc<[Item]>,
    /// Those of the last layout, shared with the widget it laid out.
    pub(super) boxes: Rc<Boxes>,
    /// How high the view was in the last layout. None before there was one.
    pub(super) page: Option<f32>,
    /// The furthest down that the view could begin in the last layout.
    most: f32,
    /// What is known of the items, built or not.
    pub(super) known: Known,
    /// The control that had the focus when that was looked at last. The item it is
    /// in is built wherever it is.
    pub(super) focused: Option<Control>,
    /// A menu is open, which has the focus until it closes. While no control in
    /// the list has it, the one that had it is still `focused`.
    pub(super) is_borrowed: bool,
    /// Tab looking for a control among items that are left out, while it does.
    pub(super) search: Option<Search>,
}

impl Reader {
    /// Make this jump in the next layout.
    pub(crate) fn go_to(&mut self, jump: Jump) {
        self.jump = Some(jump);
    }

    /// The scroller was moved to `top` since the list was laid out: that is
    /// where the reader is now.
    pub(crate) fn moved_to(&mut self, top: f32) {
        // A scroller says how far it is scrolled in whole pixels, the nearest.
        let is_at_the_end = self.most > 0.0 && top >= self.most - 0.5;
        self.place = if is_at_the_end && !self.is_built_from(top) {
            Place::End
        } else {
            self.boxes.place_at(top)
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
        let read = match &self.place {
            Place::Head(_) | Place::End => None,
            Place::At { item, .. } => self.shown_for(item),
        };
        let read = read.and_then(|item| self.boxes.groups.get(item.group));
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

    /// The list was laid out with these `items`, shown at `boxes`, in
    /// a view `page` high that can begin at `most` at the furthest. The answer
    /// is where it must begin: where the place stands now, or where a jump
    /// that waited goes.
    pub(crate) fn laid_out(
        &mut self,
        items: Rc<[Item]>,
        boxes: Rc<Boxes>,
        page: f32,
        most: f32,
    ) -> f32 {
        for (key, reach) in boxes.built() {
            self.known.laid_out(key, reach.end - reach.start);
        }
        self.known.forget_all_but(&items);
        self.boxes = boxes;
        self.place = self.place_among(&items);
        self.items = items;
        self.page = Some(page);
        self.most = most;
        let top = self.top_of_place().clamp(0.0, most);
        if self.place == Place::End && self.is_built_from(top) {
            self.place = self.boxes.place_at(top);
        }
        // What is not in the list, or is hidden in it, cannot be brought into
        // view, and the jump is over.
        let target = (self.jump.take()).and_then(|jump| self.target_of(jump, top));
        let Some((reach, place, reveal)) = target else {
            return top;
        };
        let to =
            scroll_list::Reveal::from(reveal).view_start(reach.start, reach.end, top, page, most);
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
                let start = self.boxes.start().filter(|start| *start < top)?;
                Some((start..start, self.boxes.place_at(start), Reveal::Start))
            }
            Jump::Item(key, reveal) => {
                let reach = self.boxes.of(&key)?.reach.clone();
                let place = Place::At {
                    item: key,
                    into: 0.0,
                };
                Some((reach, place, reveal))
            }
            Jump::Control(room, control) => {
                let top = self.boxes.top_of(&room)?;
                let whole = match &room {
                    RoomOf::Item(key) => self.boxes.reach(key),
                    RoomOf::Heading(_) | RoomOf::Head | RoomOf::Foot => None,
                };
                let fits = |reach: &&Range<f32>| {
                    self.page
                        .is_some_and(|page| reach.end - reach.start <= page)
                };
                let reach = whole
                    .filter(fits)
                    .cloned()
                    .unwrap_or(top + control.start..top + control.end);
                let place = self.boxes.place_at(reach.start);
                Some((reach, place, Reveal::Nearest))
            }
            Jump::Group(id) => {
                let (group, first) = self.boxes.of_group(&id)?;
                let place = Place::At {
                    item: first.key.clone(),
                    into: group.reach.start - first.reach.start,
                };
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
            Place::At { item, into } => self.shown_for(item).map_or(0.0, |shown| {
                let reaches = if shown.key == *item {
                    shown.reach.end - shown.reach.start
                } else {
                    0.0
                };
                shown.reach.start + into.min(reaches)
            }),
        }
    }

    /// The item shown that stands for `item`: itself, or while it is hidden the
    /// next one shown, or else the last. A hidden item is still the place:
    /// shown again, with nothing scrolled between, it is where the reader left
    /// it. None where nothing is shown.
    fn shown_for(&self, item: &Name) -> Option<&ItemBox> {
        let after = || {
            let after = self.items.iter().skip_while(|told| told.key != *item);
            after.filter_map(|told| self.boxes.of(&told.key)).next()
        };
        let shown = self.boxes.of(item).or_else(after);
        shown.or(self.boxes.items.last())
    }

    /// The place in a list of these `items`: where the item being read is not
    /// among them, the first that came after it and is takes its place, or else
    /// the last that came before.
    pub(super) fn place_among(&self, items: &[Item]) -> Place {
        let Place::At { item, into } = &self.place else {
            return self.place.clone();
        };
        if items.iter().any(|told| told.key == *item) {
            return self.place.clone();
        }
        let there: HashSet<_> = items.iter().map(|told| &told.key).collect();
        let at = self.items.iter().position(|told| told.key == *item);
        let (before, after) = self.items.split_at(at.unwrap_or(0));
        let mut near = after.iter().chain(before.iter().rev());
        near.find(|told| there.contains(&told.key))
            .map_or(Place::Head(0.0), |told| Place::At {
                item: told.key.clone(),
                into: into.min(0.0),
            })
    }
}

#[cfg(test)]
#[path = "view_list_place_tests.rs"]
mod tests;
