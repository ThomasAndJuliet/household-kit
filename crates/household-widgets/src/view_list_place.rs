// SPDX-License-Identifier: GPL-3.0-only

//! The reader's place in a list, and where the list's scroller must stand to
//! show it.
//!
//! A scroller of the toolkit keeps how far it is scrolled as a length, and
//! moves it by itself. A reader keeps an item: what stood at the top of the
//! view. The two are made to agree in each layout, in this order
//! (`layout::listed`):
//!
//! 1. where the scroller was moved since the layout before, the place is
//!    taken from where it stands, among the boxes of that layout
//!    ([`Reader::moved_to`]);
//! 2. the list is laid out, and the scroller is put where the place stands
//!    among the boxes of this layout ([`Reader::laid_out`]).
//!
//! So nothing that changes the boxes moves the reader: another width, one
//! column where there were two, another stage of the view, items that come and
//! go. No length is kept here that belonged to other boxes.
//!
//! Every box is read from the plan that the list is shown by, and none is
//! reckoned. All lengths are down from the top of what the scroller scrolls.

use super::super::Name;
use crate::scroll_list;
use std::ops::Range;
use std::rc::Rc;

/// Where a revealed item or group is brought to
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
    items: Vec<(Name, Range<f32>)>,
    /// The groups shown, in the column each stands in.
    columns: Vec<Vec<GroupBox>>,
}

/// The box of one group, its heading included.
#[derive(Clone, Debug, PartialEq)]
struct GroupBox {
    id: Name,
    reach: Range<f32>,
    /// The number of its first item among the items shown.
    first: usize,
}

impl Boxes {
    /// A column begins. The groups told after it stand in it.
    pub(crate) fn column(&mut self) {
        self.columns.push(Vec::new());
    }

    /// A group is shown at `reach`. The items told after it are its own.
    pub(crate) fn group(&mut self, id: Name, reach: Range<f32>) {
        let first = self.items.len();
        if let Some(column) = self.columns.last_mut() {
            column.push(GroupBox { id, reach, first });
        }
    }

    /// An item is shown at `reach`.
    pub(crate) fn item(&mut self, key: Name, reach: Range<f32>) {
        self.items.push((key, reach));
    }

    fn of(&self, key: &Name) -> Option<&Range<f32>> {
        let found = self.items.iter().find(|(item, _)| item == key);
        found.map(|(_, reach)| reach)
    }

    /// What stands at `top`, where the view begins: the first item that ends
    /// below it. With two columns that is an item of the first, unless the
    /// first has ended above. Below every item it is the last.
    fn place_at(&self, top: f32) -> Option<Place> {
        let here = self.items.iter().find(|(_, reach)| reach.end > top);
        here.or(self.items.last()).map(|(item, reach)| Place {
            item: item.clone(),
            into: top - reach.start,
        })
    }

    /// For each column that reaches below `top`, the first group in it that
    /// does.
    pub(crate) fn groups_at(&self, top: f32) -> Vec<Name> {
        let first = |column: &Vec<GroupBox>| {
            let here = column.iter().find(|group| group.reach.end > top);
            here.map(|group| group.id.clone())
        };
        self.columns.iter().filter_map(first).collect()
    }
}

/// What stands at the top of the view: an item, and how far below its own top
/// the view begins, in pixels. That is less than nothing where the view begins
/// above the item, at its group's heading or at what is above the list.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    item: Name,
    into: f32,
}

/// What a jump that waits goes to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    Item(Name),
    Group(Name),
}

/// The reader of a list: their place, and what it is read among. A list keeps
/// it from one layout to the next.
#[derive(Debug, Default)]
pub(crate) struct Reader {
    /// None at the very top. A reader who has scrolled nowhere stays there
    /// whatever comes first, a page's title or a new item.
    place: Option<Place>,
    /// A jump asked for since the last layout. The next one makes it: only a
    /// layout knows where anything stands. So it may be asked before the list
    /// was ever shown.
    jump: Option<(Target, Reveal)>,
    /// The keys of every item in the last layout, the hidden ones among them.
    keys: Rc<[Name]>,
    boxes: Boxes,
}

impl Reader {
    /// Go to `target` in the next layout.
    pub(crate) fn go_to(&mut self, target: Target, reveal: Reveal) {
        self.jump = Some((target, reveal));
    }

    /// The scroller was moved to `top` since the list was laid out: that is
    /// where the reader is now.
    pub(crate) fn moved_to(&mut self, top: f32) {
        self.place = if top > 0.0 {
            self.boxes.place_at(top)
        } else {
            None
        };
    }

    /// The groups at the top of a view that begins at `top`, one for each
    /// column.
    pub(crate) fn groups_at(&self, top: f32) -> Vec<Name> {
        self.boxes.groups_at(top)
    }

    /// The list was laid out with items of these `keys`, shown at `boxes`, in
    /// a view `page` high that can begin at `most` at the furthest. The answer
    /// is where it must begin: where the place stands now, or where a jump
    /// that waited goes.
    pub(crate) fn laid_out(&mut self, keys: Rc<[Name]>, boxes: Boxes, page: f32, most: f32) -> f32 {
        self.boxes = boxes;
        self.follow_one_that_went(&keys);
        self.keys = keys;
        let stands = self.place_stands().clamp(0.0, most);
        let Some((target, reveal)) = self.jump.take() else {
            return stands;
        };
        // What is not in the list, or is hidden in it, cannot be brought into
        // view, and the jump is over.
        let Some((reach, first)) = self.reach_of(&target) else {
            return stands;
        };
        let top = scroll_list::Reveal::from(reveal).view_start(
            reach.start,
            reach.end,
            stands,
            page,
            most,
        );
        match reveal {
            // What a link went to is what is being read, also where the list
            // ends too soon for it to be at the top.
            Reveal::Start => self.place = Some(first),
            Reveal::Nearest if top == stands => {}
            Reveal::Nearest => self.moved_to(top),
        }
        top
    }

    /// Where `target` is, and the place of a view that begins at its top. None
    /// where it is not shown.
    fn reach_of(&self, target: &Target) -> Option<(Range<f32>, Place)> {
        let (reach, item) = match target {
            Target::Item(key) => (self.boxes.of(key)?.clone(), key.clone()),
            Target::Group(id) => {
                let group = self
                    .boxes
                    .columns
                    .iter()
                    .flatten()
                    .find(|group| group.id == *id)?;
                let (first, _) = self.boxes.items.get(group.first)?;
                (group.reach.clone(), first.clone())
            }
        };
        let into = reach.start - self.boxes.of(&item)?.start;
        Some((reach, Place { item, into }))
    }

    /// Where the place stands among the boxes now, within the view's ends or
    /// not. A hidden item stands where the next one shown does, and is still
    /// the place: shown again, with nothing scrolled between, it is where the
    /// reader left it.
    fn place_stands(&self) -> f32 {
        let Some(Place { item, into }) = &self.place else {
            return 0.0;
        };
        if let Some(reach) = self.boxes.of(item) {
            return reach.start + into;
        }
        let after = self.keys.iter().skip_while(|key| *key != item);
        let next = after.filter_map(|key| self.boxes.of(key)).next();
        next.or(self.boxes.items.last().map(|(_, reach)| reach))
            .map_or(0.0, |reach| reach.start + into.min(0.0))
    }

    /// Where the item being read is not among `keys`, the first that came
    /// after it and is takes its place, or else the last that came before.
    fn follow_one_that_went(&mut self, keys: &[Name]) {
        let Some(place) = &mut self.place else {
            return;
        };
        if keys.contains(&place.item) {
            return;
        }
        let at = self.keys.iter().position(|key| *key == place.item);
        let (before, after) = self.keys.split_at(at.unwrap_or(0));
        let mut near = after.iter().chain(before.iter().rev());
        self.place = near.find(|key| keys.contains(key)).map(|key| Place {
            item: key.clone(),
            into: place.into.min(0.0),
        });
    }
}

#[cfg(test)]
#[path = "view_list_place_tests.rs"]
mod tests;
