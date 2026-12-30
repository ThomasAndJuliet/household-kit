// SPDX-License-Identifier: GPL-3.0-only

//! Which items of a long list are built, and which are left out.
//!
//! A list that is windowed ([`NewList::windowed`](super::NewList::windowed))
//! makes the parts of the items near what the reader sees and of no others.
//! Each run of items that are left out is one empty part, as long as they are
//! taken to be. So the list is laid out as every list is: one that is whole has
//! no empty parts, and there is no other difference.
//!
//! **When it is chosen.** As the view is built ([`Reader::choose`]), before
//! anything of it is laid out, so from what is known by then: the reader's
//! place, or where a jump that waits is to go; how high the view was; and how
//! long each item was when it was laid out last. The choice says what is built
//! and nothing else. Where anything stands is read from the plan
//! ([`Reader::laid_out`]).
//!
//! **What is built.** The items in the view and a view's height above it and
//! below it; the item that has the focus, wherever it is, or it would lose what
//! is being typed in it; and, while Tab looks for the next control among items
//! that are left out, the next view's height of those.
//!
//! **Lengths that are not known** are taken to be what the other items of the
//! group have been, or else those of the whole list. An item that was laid out
//! and is left out again keeps its length, which may be out of date: it has
//! something else in it now, or the list another width. All of these are
//! estimates, and a wrong one does no harm: the item at the top of the view is
//! built, and it stands where it stood whatever is above it. What a wrong one
//! can do is leave the view with too little built in it.
//!
//! **When the view is built again.** After each layout and each scroll the list
//! asks whether an item within half a view's height of the view is left out
//! ([`Reader::is_short`]), and if so it asks the application for a view. It is
//! asked of the boxes, and the choice is reckoned with a whole height, from lengths
//! that are too short rather than too long. So a scroll of less than half a height builds nothing. A
//! new view has everything that was missing, and the lengths of what it built
//! are known after it: each time it is asked for, more is known, and it is not
//! asked for without end.

use super::super::Name;
use super::place::{Jump, Place, Reader, Reveal, RoomOf};
use cosmic::iced::advanced::widget::operation::{self, Operation, Outcome, focusable};
use cosmic::iced::runtime::{Action, task};
use cosmic::iced::{Rectangle, Task, Vector, window};
use cosmic::widget::Id;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// How high a list is taken to be before it was ever laid out, in pixels. More
/// than it is costs a few items built for nothing; less, a second view.
const LIKELY_PAGE: f32 = 1000.0;

/// How long an item is taken to be while none was ever laid out, in pixels: a
/// line of text and the room round it. An item is mostly longer, and then more
/// of them are built the first time than are needed.
const LIKELY_LENGTH: f32 = 40.0;

/// An item of a list as one view of the list has it, hidden or not.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub(crate) key: Name,
    /// The id of the group it is in.
    pub(super) group: Name,
    /// Whether it is shown, or hidden by the application. A hidden one takes no
    /// room and has no part.
    pub(crate) shown: bool,
    /// Whether its part is made, if it is shown.
    pub(crate) built: bool,
    /// How long it is taken to be while it is left out, in pixels.
    pub(crate) length: f32,
}

impl Item {
    /// An item that is built, as each of a list that is whole is.
    pub(super) fn built(key: Name, group: Name, shown: bool) -> Self {
        Self {
            key,
            group,
            shown,
            built: true,
            length: 0.0,
        }
    }

    /// Whether it is shown and is in one of the empty parts.
    pub(super) fn is_left_out(&self) -> bool {
        self.shown && !self.built
    }
}

/// Every item of a list as one view of it has them, in their order, by number.
#[derive(Clone, Debug, Default)]
pub(crate) struct Items(Vec<Item>);

/// What a run of items comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Length {
    /// How many of them are shown.
    pub(crate) shown: usize,
    /// How long those are together, with the gaps between them.
    pub(crate) length: f32,
}

impl From<Vec<Item>> for Items {
    fn from(items: Vec<Item>) -> Self {
        Self(items)
    }
}

impl Items {
    /// How many there are, hidden or not.
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// These of them, or none where there are not so many.
    pub(super) fn get(&self, numbers: Range<usize>) -> &[Item] {
        self.0.get(numbers).unwrap_or_default()
    }

    /// Their keys.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &Name> {
        self.0.iter().map(|item| &item.key)
    }

    /// The number of the item of this key, and of two of one key the first's.
    pub(super) fn number(&self, key: &Name) -> Option<usize> {
        self.0.iter().position(|item| item.key == *key)
    }

    pub(super) fn key(&self, number: usize) -> Option<&Name> {
        self.0.get(number).map(|item| &item.key)
    }

    pub(super) fn is_shown(&self, number: usize) -> bool {
        self.0.get(number).is_some_and(|item| item.shown)
    }

    /// The number of the first item from `number` on that is shown.
    pub(super) fn shown_from(&self, number: usize) -> Option<usize> {
        (number..self.len()).find(|number| self.is_shown(*number))
    }

    /// How long this item is taken to be while it is left out.
    pub(super) fn length(&self, number: usize) -> f32 {
        self.0.get(number).map_or(0.0, |item| item.length)
    }

    /// How long those of these items that are shown are together, with this `gap`
    /// between them.
    pub(super) fn length_of(&self, numbers: Range<usize>, gap: f32) -> Length {
        let mut of = Length {
            shown: 0,
            length: 0.0,
        };
        for item in self.get(numbers).iter().filter(|item| item.shown) {
            of.length += item.length + if of.shown > 0 { gap } else { 0.0 };
            of.shown += 1;
        }
        of
    }

    /// The number of the first item in a run of these that ends below `down`,
    /// reckoned from the run's top, or of its last. None where it shows none.
    pub(super) fn number_at(&self, numbers: Range<usize>, gap: f32, down: f32) -> Option<usize> {
        let mut end = 0.0;
        let mut last = None;
        for number in numbers.filter(|number| self.is_shown(*number)) {
            end += self.length(number) + if last.is_some() { gap } else { 0.0 };
            last = Some(number);
            if end > down {
                break;
            }
        }
        last
    }
}

/// What the layouts of a list have found out about its items, which is kept
/// while they are left out.
#[derive(Debug, Default)]
pub(super) struct Known {
    /// How long each was when it was laid out last.
    lengths: HashMap<Name, f32>,
}

/// Tab looking for the next control among items that are left out. What it has
/// found out is kept no longer than the search: an item with no control may have
/// one the next time.
#[derive(Debug)]
pub(super) struct Search {
    /// The item to look in next.
    item: Name,
    forward: bool,
    /// Those that were built for this search, or were when it began, and have no
    /// control in them.
    without: HashSet<Name>,
}

impl Known {
    /// An item was laid out this long.
    pub(super) fn laid_out(&mut self, key: &Name, length: f32) {
        match self.lengths.get_mut(key) {
            Some(known) => *known = length,
            None => {
                self.lengths.insert(key.clone(), length);
            }
        }
    }

    /// Forget the items that are not among `items`, once there are as many of
    /// them as there are items. One that comes back sooner is known again.
    pub(super) fn forget_all_but(&mut self, items: &Items) {
        if self.lengths.len() <= 2 * items.len() {
            return;
        }
        let there: HashSet<_> = items.keys().collect();
        self.lengths.retain(|key, _| there.contains(key));
    }

    /// Say of each of `items` how long it is taken to be.
    fn estimate(&self, items: &mut [Item]) {
        let known = |item: &Item| self.lengths.get(&item.key).copied();
        let all = mean(items.iter().filter_map(known)).unwrap_or(LIKELY_LENGTH);
        for group in items.chunk_by_mut(|a, b| a.group == b.group) {
            let likely = mean(group.iter().filter_map(known)).unwrap_or(all);
            for item in group {
                item.length = known(item).unwrap_or(likely);
            }
        }
    }

    /// How long `item` is as far as is known. A hidden one has no length.
    fn length(&self, item: &Item) -> f32 {
        if item.shown {
            self.lengths.get(&item.key).copied().unwrap_or(item.length)
        } else {
            0.0
        }
    }
}

/// The mean of `lengths`, or none where there are none.
fn mean(lengths: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = lengths.fold((0.0, 0.0), |(sum, count), length| {
        (sum + f64::from(length), count + 1.0)
    });
    #[expect(clippy::cast_possible_truncation, reason = "a mean of f32s is one")]
    (count > 0.0).then_some((sum / count) as f32)
}

/// What Tab does next in a list ([`Reader::next_stop`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stop {
    /// It goes to the control of this number, with nothing between that could
    /// have one.
    Control(usize),
    /// This item comes before any such control. It is left out and may have a
    /// control in it, so it has to be built to know.
    LeftOut(Name),
    /// Nothing that comes next in the list has a control.
    End,
}

/// The controls in a list's scroller, as they were found in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Controls {
    /// The box of each, in what the scroller scrolls, in the order Tab goes
    /// through them.
    pub(crate) boxes: Vec<Rectangle>,
    /// The number of the one that has the focus.
    pub(crate) focused: Option<usize>,
}

/// Which control of a list one is, whatever else is built and wherever it stands:
/// the first, the second or another in its room. The id its widget has is not used:
/// not every widget has one, and one it gave itself can be new in every view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Control {
    pub(super) room: RoomOf,
    /// How many controls in that room come before it.
    number: usize,
}

impl Control {
    /// The key of the item it is in.
    fn item(&self) -> Option<&Name> {
        match &self.room {
            RoomOf::Item(key) => Some(key),
            RoomOf::Heading(_) | RoomOf::Head | RoomOf::Foot => None,
        }
    }
}

impl Reader {
    /// Say of each of `items`, a list's as its view is built now, whether it is
    /// built, and how long it is taken to be if it is not.
    pub(super) fn choose(&self, items: &mut Items) {
        self.known.estimate(&mut items.0);
        let wanted = self.wanted(items);
        for (at, item) in items.0.iter_mut().enumerate() {
            item.built = wanted.iter().any(|run| run.contains(&at));
        }
    }

    /// Whether the list as it was laid out last leaves out what the reader is
    /// about to see, in a view that begins at `top`.
    pub(crate) fn is_short(&self, top: f32) -> bool {
        let page = self.page();
        let near = top - page / 2.0..top + page + page / 2.0;
        self.boxes.leaves_out(near)
    }

    /// How high the view is, as far as is known.
    fn page(&self) -> f32 {
        self.page.unwrap_or(LIKELY_PAGE)
    }

    /// The runs of `items` that are to be built: with a view's height above the
    /// view and below it.
    ///
    /// The headings and the gaps between the items are not reckoned, so the
    /// items are taken to reach less far than they do, and a few more of them are
    /// built than the margin asks for.
    fn wanted(&self, items: &Items) -> Vec<Range<usize>> {
        let margin = self.page();
        let mut wanted = Vec::new();
        if let Some(view) = self.view_among(items) {
            let (end, short) = self.down(items, view.at, view.below + margin);
            // Near the end of the list the view begins further up than where it
            // was to begin, by what there is too little of below.
            let start = self.up(items, view.at, view.above + margin + short);
            wanted.push(start..end);
        }
        let at = |key: &Name| items.number(key);
        let focused = self.focused.as_ref().and_then(Control::item);
        if let Some(at) = focused.and_then(at) {
            wanted.push(at..at + 1);
        }
        if let Some(search) = &self.search
            && let Some(at) = at(&search.item)
        {
            wanted.push(if search.forward {
                at..self.down(items, at, margin).0
            } else {
                self.up(items, at + 1, margin)..at + 1
            });
        }
        wanted
    }

    /// The number after the last of the items from `at` on that together are
    /// `length` long, and how much they are too short where the list ends first.
    fn down(&self, items: &Items, at: usize, mut length: f32) -> (usize, f32) {
        let mut end = at;
        while length > 0.0
            && let Some(item) = items.0.get(end)
        {
            length -= self.known.length(item);
            end += 1;
        }
        (end, length.max(0.0))
    }

    /// The number of the first of the items before `at` that together are
    /// `length` long, or of the list's first.
    fn up(&self, items: &Items, at: usize, mut length: f32) -> usize {
        let mut start = at;
        while length > 0.0
            && let Some(before) = start.checked_sub(1)
            && let Some(item) = items.0.get(before)
        {
            length -= self.known.length(item);
            start = before;
        }
        start
    }

    /// What the next layout of `items` is to show: where a jump that waits goes,
    /// and otherwise where the place is. None where no item is shown.
    fn view_among(&self, items: &Items) -> Option<View> {
        let page = self.page();
        let first =
            |is: &dyn Fn(&Item) -> bool| items.0.iter().position(|item| item.shown && is(item));
        let from_the_top_of = |at| View {
            at,
            above: 0.0,
            below: page,
        };
        let jump = match &self.jump {
            None => None,
            Some(Jump::Top | Jump::Start) => first(&|_| true).map(from_the_top_of),
            Some(Jump::Group(id)) => first(&|item| item.group == *id).map(from_the_top_of),
            Some(Jump::Item(key, reveal)) => first(&|item| item.key == *key).map(|at| View {
                // The nearest way can bring it to the bottom of the view.
                above: match reveal {
                    Reveal::Start => 0.0,
                    Reveal::Nearest => page,
                },
                ..from_the_top_of(at)
            }),
            Some(Jump::Control(room, control)) => match room {
                RoomOf::Item(key) => first(&|item| item.key == *key).map(|at| View {
                    at,
                    above: page,
                    below: control.end.max(0.0) + page,
                }),
                RoomOf::Heading(id) => first(&|item| item.group == *id).map(|at| View {
                    above: page,
                    ..from_the_top_of(at)
                }),
                RoomOf::Head => first(&|_| true).map(from_the_top_of),
                RoomOf::Foot => items
                    .0
                    .iter()
                    .rposition(|item| item.shown)
                    .map(from_the_top_of),
            },
        };
        jump.or_else(|| match self.place_among(items) {
            Place::Head(_) => first(&|_| true).map(from_the_top_of),
            Place::End => items
                .0
                .iter()
                .rposition(|item| item.shown)
                .map(from_the_top_of),
            Place::At { item: key, into } => {
                let at = items.0.iter().position(|item| item.key == key)?;
                let after = items.0.get(at..)?.iter().position(|item| item.shown);
                match after {
                    // It is hidden: the next one shown stands for it, or the
                    // last.
                    Some(on) if on > 0 => Some(from_the_top_of(at + on)),
                    None => items
                        .0
                        .iter()
                        .rposition(|item| item.shown)
                        .map(from_the_top_of),
                    Some(_) => Some(View {
                        at,
                        above: (-into).max(0.0),
                        below: into.clamp(0.0, self.known.length(items.0.get(at)?)) + page,
                    }),
                }
            }
        })
    }

    /// `controls` were found in the list as it was laid out last: note which has
    /// the focus, and say whether it is another than when this was asked last.
    pub(crate) fn focus_moved(&mut self, controls: &Controls) -> bool {
        let focused = controls.focused.and_then(|at| {
            let room = self.boxes.room_at(controls.boxes.get(at)?.center());
            let before = controls.boxes.iter().take(at);
            Some(Control {
                number: before.filter(|other| room.has(other.center())).count(),
                room: room.of,
            })
        });
        if focused.is_none() {
            self.search = None;
            if self.is_borrowed {
                return false;
            }
        }
        self.is_borrowed = false;
        let has_moved = focused.is_some() && focused != self.focused;
        self.focused = focused;
        has_moved
    }

    /// A menu has opened and has the focus. The control that had it is still the
    /// one that the list builds and remembers.
    pub(crate) fn focus_is_borrowed(&mut self) {
        self.is_borrowed = true;
    }

    /// The menu is closed, and the focus is where `controls` say. Nobody moved it
    /// there: it is noted, and nothing is brought into view for it.
    pub(crate) fn focus_is_given_back(&mut self, controls: &Controls) {
        self.is_borrowed = false;
        self.focus_moved(controls);
    }

    /// Have the next layout bring the one of `controls` that has the focus into a
    /// view that begins at `top` now. The answer is whether there is need to: where
    /// all of it is seen already, nothing moves.
    pub(crate) fn show_focus(&mut self, controls: &Controls, top: f32) -> bool {
        let focused = controls.focused.and_then(|at| controls.boxes.get(at));
        let Some(control) = focused else {
            return false;
        };
        let (start, end) = (control.y, control.y + control.height);
        // A scroller says how far it is scrolled in whole pixels, the nearest.
        if start >= top - 0.5 && end <= top + self.page() + 0.5 {
            return false;
        }
        let room = self.boxes.room_at(control.center());
        let from = room.reach.start;
        self.jump = Some(Jump::Control(room.of, start - from..end - from));
        true
    }

    /// `controls` were found in the list as it was laid out last: if Tab is looking
    /// for one, note which of the items that are built have none.
    pub(crate) fn looked(&mut self, controls: &Controls) {
        let Some(search) = &mut self.search else {
            return;
        };
        for (number, reach, _) in self.boxes.built() {
            let mut controls = controls.boxes.iter();
            let has = controls.any(|control| reach.contains(&control.center_y()));
            if let Some(key) = self.boxes.key(number).filter(|_| !has) {
                search.without.insert(key.clone());
            }
        }
    }

    /// Where Tab goes from the control of `controls` that has the focus, or
    /// Shift+Tab where it is not `forward`.
    pub(crate) fn next_stop(&self, controls: &Controls, forward: bool) -> Stop {
        let Some(here) = controls.focused else {
            return Stop::End;
        };
        let next = if forward {
            here.checked_add(1)
        } else {
            here.checked_sub(1)
        };
        let next = next.filter(|at| *at < controls.boxes.len());
        let middle = |at: usize| controls.boxes.get(at).map(Rectangle::center_y);
        let far = if forward {
            f32::INFINITY
        } else {
            f32::NEG_INFINITY
        };
        let from = middle(here).unwrap_or(far);
        let to = next.and_then(middle).unwrap_or(far);
        let between = from.min(to)..from.max(to);
        let without = self.search.as_ref().map(|search| &search.without);
        let left_out = self.boxes.left_out_in(between, forward, without);
        match (left_out, next) {
            (Some(key), _) => Stop::LeftOut(key.clone()),
            (None, Some(at)) => Stop::Control(at),
            (None, None) => Stop::End,
        }
    }

    /// Have the item of this key built, and those after it, or before it where
    /// Tab does not go `forward`, to look for a control in them.
    pub(crate) fn seek(&mut self, key: Name, forward: bool) {
        let before = self.search.take();
        let same_way = before.filter(|search| search.forward == forward);
        self.search = Some(Search {
            item: key,
            forward,
            without: same_way.map(|search| search.without).unwrap_or_default(),
        });
    }

    /// Whether Tab is looking for a control among items that were left out, and
    /// if so whether it goes forward.
    pub(crate) fn is_seeking(&self) -> Option<bool> {
        self.search.as_ref().map(|search| search.forward)
    }

    /// The search is over, whether a control was found or not.
    pub(crate) fn seek_no_more(&mut self) {
        self.search = None;
    }
}

/// Move the focus on from the list whose scrollable has the id `list`, where the
/// list looked for the next control in itself and there is none: to the control
/// after the one that has the focus, or before it where it is not `forward`.
///
/// It is what the window does with a Tab that no widget takes, the toolkit's own
/// `focus_next`, and is right for the same reason: the item that has the focus is
/// built, and between it and the list's end nothing has a control. So the focus
/// goes round from the last control to the first, and stays in a dialog, as it
/// does with any Tab.
///
/// The toolkit counts the controls of every window of the application together,
/// and each window has a focus of its own. So the operation is kept to one, as
/// the toolkit keeps its own to the window that has the keyboard. This one is the
/// list's, which is found first.
pub(super) fn go_on<T>(list: Id, forward: bool) -> Task<T> {
    struct FindWindow {
        list: Id,
        forward: bool,
        /// The window being gone through, where the runtime says which.
        visited: Option<window::Id>,
        /// Whether the list was met, and in which window.
        found: Option<Option<window::Id>>,
    }
    impl Operation for FindWindow {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn set_window_id(&mut self, id: window::Id) {
            self.visited = Some(id);
        }
        fn scrollable(
            &mut self,
            id: Option<&Id>,
            _: Rectangle,
            _: Rectangle,
            _: Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if id == Some(&self.list) {
                self.found = Some(self.visited);
            }
        }
        fn finish(&self) -> Outcome<()> {
            let Some(window) = self.found else {
                return Outcome::None;
            };
            let step: Box<dyn Operation> = if self.forward {
                Box::new(focusable::focus_next())
            } else {
                Box::new(focusable::focus_previous())
            };
            Outcome::Chain(match window {
                Some(window) => Box::new(operation::in_window(window, step)),
                None => step,
            })
        }
    }
    task::effect(Action::widget(FindWindow {
        list,
        forward,
        visited: None,
        found: None,
    }))
}

/// A view of a list, by the item it is reckoned from.
struct View {
    /// The number of that item.
    at: usize,
    /// How far above the item's top the view can begin.
    above: f32,
    /// How far below the item's top it can end.
    below: f32,
}

#[cfg(test)]
#[path = "view_list_window_tests.rs"]
mod tests;
