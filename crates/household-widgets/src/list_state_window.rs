// SPDX-License-Identifier: GPL-3.0-only

//! Which items of a long list are built, and which are left out.
//!
//! Of the rows of a group ([`Group::rows`](crate::view::Group::rows)) a list makes the
//! parts of those near what the reader sees and of no others.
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

use super::blocks::Items;
use super::keyboard::{
    Keyboard, KeyboardEffects, KeyboardInput, RowFocus, StepCandidate, StepDirection, WayFact,
    transition,
};
use super::place::{Jump, Place, Reader, Reveal, RoomOf};
use crate::list_navigation::{Direction, ListStep};
use crate::said::Name;
use cosmic::iced::advanced::widget::operation::{self, Operation, Outcome, focusable};
use cosmic::iced::runtime::{Action, task};
use cosmic::iced::{Rectangle, Task, Vector, window};
use cosmic::widget::Id;
use std::ops::Range;

/// How high a list is taken to be before it was ever laid out, in pixels. More
/// than it is costs a few items built for nothing; less, a second view.
const LIKELY_PAGE: f32 = 1000.0;

/// Which items of a list are built: runs of their numbers, in order, no two of which
/// touch.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Built(Vec<Range<usize>>);

impl Built {
    /// The items in any of these runs.
    pub(crate) fn of(mut runs: Vec<Range<usize>>) -> Self {
        runs.retain(|run| !run.is_empty());
        runs.sort_by_key(|run| run.start);
        let mut built: Vec<Range<usize>> = Vec::new();
        for run in runs {
            match built.last_mut() {
                Some(last) if run.start <= last.end => last.end = last.end.max(run.end),
                _ => built.push(run),
            }
        }
        Self(built)
    }

    /// `items` cut where what is built begins and ends: each part, and whether it is
    /// built.
    pub(crate) fn cut(&self, items: Range<usize>) -> Vec<(Range<usize>, bool)> {
        let mut parts = Vec::new();
        let mut at = items.start;
        for run in &self.0 {
            let run = run.start.max(at)..run.end.min(items.end);
            if run.is_empty() {
                continue;
            }
            parts.push((at..run.start, false));
            at = run.end;
            parts.push((run, true));
        }
        parts.push((at..items.end, false));
        parts.retain(|(part, _)| !part.is_empty());
        parts
    }
}

/// Tab looking for the next control among items that are left out. What it has
/// found out is kept no longer than the search: an item with no control may have
/// one the next time.
#[derive(Debug)]
pub(super) struct Search {
    /// The item to look in next.
    item: Name,
    forward: bool,
    /// The furthest item that was looked in, and all between it and where Tab began:
    /// none of them has a control that Tab could go to.
    past: Option<Name>,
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

/// Operations needed by [`Reader::settle_on_its_way`] to try focusing a built
/// row or ask whether a built row has a focusable stop.
pub(crate) trait SettleTarget {
    fn focus_row(&mut self, key: &Name, target: &RowFocus) -> Option<bool>;
    fn built_has_stop(&mut self, key: &Name) -> bool;
}

impl Reader {
    /// Which of `items`, a list's as its view is built now, are built. Those in
    /// `always` are, wherever the reader is.
    pub(crate) fn choose(&self, items: &Items, mut always: Vec<Range<usize>>) -> Built {
        always.extend(self.wanted(items));
        Built::of(always)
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
            let (end, short) = Self::down(items, view.at, view.below + margin);
            // Near the end of the list the view begins further up than where it
            // was to begin, by what there is too little of below.
            let start = Self::up(items, view.at, view.above + margin + short);
            wanted.push(start..end);
        }
        let at = |key: &Name| items.number(key);
        let focused = self.focused.as_ref().and_then(Control::item);
        if let Some(at) = focused.and_then(at) {
            wanted.push(at..at + 1);
        }
        if let Some(at) = self.one_stop.in_hand.as_ref().and_then(at) {
            wanted.push(at..at + 1);
        }
        if let Some(search) = &self.search
            && let Some(at) = at(&search.item)
        {
            wanted.push(if search.forward {
                at..Self::down(items, at, margin).0
            } else {
                Self::up(items, at + 1, margin)..at + 1
            });
        }
        wanted
    }

    /// The number after the last of the items from `at` on that together are
    /// `length` long, and how much they are too short where the list ends first.
    fn down(items: &Items, at: usize, mut length: f32) -> (usize, f32) {
        let mut end = at;
        while length > 0.0
            && let Some(next) = items.first_shown(end..items.len())
        {
            length -= items.length(next);
            end = next + 1;
        }
        (end, length.max(0.0))
    }

    /// The number of the first of the items before `at` that together are
    /// `length` long, or of the list's first.
    fn up(items: &Items, at: usize, mut length: f32) -> usize {
        let mut start = at;
        while length > 0.0
            && let Some(before) = items.last_shown(0..start)
        {
            length -= items.length(before);
            start = before;
        }
        start
    }

    /// What the next layout of `items` is to show: where a jump that waits goes,
    /// and otherwise where the place is. None where no item is shown.
    fn view_among(&self, items: &Items) -> Option<View> {
        let page = self.page();
        let from_the_top_of = |at| View {
            at,
            above: 0.0,
            below: page,
        };
        let first = || items.first_shown(0..items.len()).map(from_the_top_of);
        let last = || items.last_shown(0..items.len()).map(from_the_top_of);
        let of_group = |id: &Name| items.first_shown(items.of_group(id)?);
        let of_key = |key: &Name| items.number(key).filter(|at| items.is_shown(*at));
        let jump = match &self.jump {
            None => None,
            Some(Jump::Top | Jump::Start) => first(),
            Some(Jump::Group(id)) => of_group(id).map(from_the_top_of),
            Some(Jump::Item(key, reveal)) => of_key(key).map(|at| View {
                // The nearest way can bring it to the bottom of the view.
                above: match reveal {
                    Reveal::Start => 0.0,
                    Reveal::Nearest => page,
                },
                ..from_the_top_of(at)
            }),
            Some(Jump::Control(room, control)) => match room {
                RoomOf::Item(key) => of_key(key).map(|at| View {
                    at,
                    above: page,
                    below: control.end.max(0.0) + page,
                }),
                RoomOf::Heading(id) => of_group(id).map(|at| View {
                    above: page,
                    ..from_the_top_of(at)
                }),
                RoomOf::Head => first(),
                RoomOf::Foot => last(),
            },
        };
        jump.or_else(|| match self.place_among(items) {
            Place::Head(_) => first(),
            Place::Heading(id, _) => {
                let at = items.of_group(&id)?.start;
                items
                    .first_shown(at..items.len())
                    .map(from_the_top_of)
                    .or_else(last)
            }
            Place::End => last(),
            Place::At { item: key, into } => {
                let at = items.number(&key)?;
                match items.first_shown(at..items.len()) {
                    Some(shown) if shown == at => Some(View {
                        at,
                        above: (-into).max(0.0),
                        below: into.clamp(0.0, items.length(at)) + page,
                    }),
                    // It is hidden: the next one shown stands for it, or the
                    // last.
                    Some(next) => Some(from_the_top_of(next)),
                    None => last(),
                }
            }
        })
    }

    /// `controls` were found in the list as it was laid out last: note which has
    /// the focus, and say whether it is another than when this was asked last. Tab
    /// that is still looking for the next control began at the one noted before. Where
    /// another has the focus now, or none, somebody moved it meanwhile, and the search
    /// is let go of: it would take the focus away again.
    ///
    /// Where the focus is lent (`is_lent`) and no control has it, a menu or a dialog has it
    /// on loan. The control that had it is still the one that the list builds and
    /// remembers.
    pub(crate) fn focus_moved(&mut self, controls: &Controls, is_lent: bool) -> bool {
        let focused = controls.focused.and_then(|at| {
            let room = self.boxes.room_at(controls.boxes.get(at)?.center());
            let before = controls.boxes.iter().take(at);
            Some(Control {
                number: before.filter(|other| room.has(other.center())).count(),
                room: room.of,
            })
        });
        if focused.is_none() || focused != self.focused {
            self.search = None;
        }
        if focused.is_none() && is_lent {
            return false;
        }
        let has_moved = focused.is_some() && focused != self.focused;
        self.focused = focused;
        has_moved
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
        let room = self.boxes.room_at(control.center());
        let reserve = self.boxes.visible_room(&room.of, self.page());
        if start >= top + reserve - 0.5 && end <= top + self.page() + reserve.min(0.0) + 0.5 {
            return false;
        }
        let from = room.reach.start;
        self.jump = Some(Jump::Control(room.of, start - from..end - from));
        true
    }

    /// The list was laid out: if Tab is looking for a control in it, note how far it
    /// has come. What was built for it is one run from the item it looks in next.
    pub(crate) fn looked(&mut self) {
        let Some(search) = &mut self.search else {
            return;
        };
        if let Some(past) = self.boxes.built_from(&search.item, search.forward) {
            search.past = Some(past.clone());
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
        let past = self.search.as_ref().and_then(|search| search.past.as_ref());
        let left_out = self.boxes.left_out_in(between, forward, past);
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
            past: same_way.and_then(|search| search.past),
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

    /// The key of the row in hand in a `.one_stop()` list, if any.
    pub(crate) fn in_hand(&self) -> Option<&Name> {
        self.one_stop.in_hand.as_ref()
    }

    /// Who holds the keyboard in a `.one_stop()` list.
    pub(crate) fn keyboard(&self) -> &Keyboard {
        &self.one_stop.keyboard
    }

    /// How many real layouts have completed so far.
    pub(crate) fn layout_gen(&self) -> u64 {
        self.layout_gen
    }

    /// Whether the item of `key` is currently present and shown in the last layout.
    pub(crate) fn is_shown(&self, key: &Name) -> bool {
        self.boxes
            .items
            .number(key)
            .is_some_and(|at| self.boxes.items.is_shown(at))
    }

    /// Run one transition of the `.one_stop()` keyboard state machine, queueing
    /// `Jump::Item(in_hand, Reveal::Nearest)` whenever `reveal_in_hand` is requested.
    pub(crate) fn apply_keyboard(&mut self, input: KeyboardInput) -> KeyboardEffects {
        let effects = transition(&mut self.one_stop, input);
        if effects.reveal_in_hand
            && let Some(key) = self.one_stop.in_hand.clone()
        {
            self.go_to(Jump::Item(key, Reveal::Nearest));
        }
        effects
    }

    /// Run a pre-widget transition (from `ListState`, `NewList::groups`, or a
    /// fresh widget mount), carrying out `reveal_in_hand` immediately and
    /// storing any widget-side effects in `self.deferred` for `Listed` to execute.
    fn apply_keyboard_deferred(&mut self, input: KeyboardInput) {
        let effects = self.apply_keyboard(input);
        self.deferred.merge(KeyboardEffects {
            reveal_in_hand: false,
            ..effects
        });
    }

    /// Take deferred effects produced before the widget's next traversal.
    pub(crate) fn take_deferred(&mut self) -> KeyboardEffects {
        std::mem::take(&mut self.deferred)
    }

    /// A list widget with no earlier layout was mounted: start `Elsewhere`
    /// unless the application asked by `focus_in_hand`.
    pub(crate) fn mounted(&mut self) {
        self.apply_keyboard_deferred(KeyboardInput::Mounted);
    }

    /// Application request: put `key` in hand, bring it into view, and give the
    /// keyboard to `target` once built and laid out (or once an open loan ends).
    pub(crate) fn focus_in_hand(&mut self, key: Name, target: RowFocus) {
        self.apply_keyboard_deferred(KeyboardInput::AppFocus { key, target });
    }

    /// Drive `Keyboard::OnItsWay` through `transition` until it lands, needs a
    /// new view, or stops waiting. Shared by `Listed` and the property test so
    /// both run the same settling loop.
    pub(crate) fn settle_on_its_way(
        &mut self,
        leaves_out: bool,
        mut laid_out_anew: bool,
        target: &mut impl SettleTarget,
    ) -> KeyboardEffects {
        let mut accumulated = KeyboardEffects::default();
        // Bounded loop: a hop to a built stop or back to `origin` settles in at
        // most two iterations.
        for _ in 0..4 {
            let pending = match &self.one_stop.keyboard {
                Keyboard::OnItsWay(pending) => pending.clone(),
                _ => break,
            };
            let way = match self.one_stop.in_hand.clone() {
                None => WayFact::Empty,
                Some(_) if !self.in_hand_is_built() => WayFact::NotBuilt {
                    leaves_out,
                    laid_out_anew,
                },
                Some(key) => {
                    if let Some(is_text_input) = target.focus_row(&key, &pending.target) {
                        WayFact::Landed { is_text_input }
                    } else {
                        let dir = pending
                            .step
                            .as_ref()
                            .map_or(StepDirection::Forward, |s| s.direction);
                        let next =
                            self.next_candidate_from(&key, dir, |k| target.built_has_stop(k));
                        let origin_shown = pending
                            .step
                            .as_ref()
                            .and_then(|s| s.origin.as_ref())
                            .is_some_and(|o| self.is_shown(o));
                        WayFact::NoStop {
                            next,
                            origin_shown,
                            laid_out_anew,
                        }
                    }
                }
            };
            let effects = self.apply_keyboard(KeyboardInput::Settle(way));
            let again = effects.focus_in_hand;
            accumulated.merge(KeyboardEffects {
                focus_in_hand: false,
                ..effects
            });
            laid_out_anew = false;
            if !again {
                break;
            }
        }
        accumulated
    }

    /// Whether a [`Jump::Item`] is still waiting for its target to be built.
    pub(crate) fn has_pending_jump(&self) -> bool {
        self.jump.is_some()
    }

    /// Whether the row in hand is built in the last laid-out boxes.
    pub(crate) fn in_hand_is_built(&self) -> bool {
        self.one_stop
            .in_hand
            .as_ref()
            .is_some_and(|key| self.boxes.is_built(key))
    }

    /// Whether the row in hand is built and completely inside a viewport
    /// starting at `top`.
    pub(crate) fn in_hand_in_view(&self, top: f32) -> bool {
        let Some(key) = &self.one_stop.in_hand else {
            return false;
        };
        if !self.boxes.is_built(key) {
            return false;
        }
        let Some(reach) = self.boxes.reach(key) else {
            return false;
        };
        reach.start >= top + self.boxes.reserve(key, self.page()) - 0.5
            && reach.end <= top + self.page() + 0.5
    }

    /// Reconcile the row in hand from `old` items to `new` items (`.one_stop()`).
    ///
    /// - If the row in hand is still present and shown, it keeps it.
    /// - If it disappeared or was hidden, the next shown row in `old`'s order
    ///   takes its turn, or the previous shown row at the end.
    /// - If no row is shown (filtered to nothing), it becomes `None`; when rows
    ///   return, the first shown row takes it.
    ///
    /// Returns whether the row in hand changed.
    pub(crate) fn reconcile_in_hand(&mut self, old: &Items, new: &Items) -> bool {
        let is_shown =
            |items: &Items, key: &Name| items.number(key).is_some_and(|at| items.is_shown(at));
        let old_was_known = self
            .one_stop
            .in_hand
            .as_ref()
            .is_some_and(|key| old.number(key).is_some());
        let next = match &self.one_stop.in_hand {
            Some(key) if is_shown(new, key) => Some(key.clone()),
            Some(key) => {
                let survivor = old.number(key).and_then(|at| {
                    let after = (at + 1..old.len())
                        .find_map(|number| old.key(number).filter(|k| is_shown(new, k)));
                    after.or_else(|| {
                        (0..at)
                            .rev()
                            .find_map(|number| old.key(number).filter(|k| is_shown(new, k)))
                    })
                });
                survivor.cloned().or_else(|| {
                    new.first_shown(0..new.len())
                        .and_then(|n| new.key(n).cloned())
                })
            }
            None => new
                .first_shown(0..new.len())
                .and_then(|n| new.key(n).cloned()),
        };
        let changed = next != self.one_stop.in_hand;
        self.apply_keyboard_deferred(KeyboardInput::Reconciled {
            next_in_hand: next,
            old_was_known,
        });
        changed
    }

    /// Scan `range` in `direction` over shown items, passing over any built row
    /// for which `built_has_stop` is false.
    fn scan_candidate(
        &self,
        range: Range<usize>,
        direction: StepDirection,
        built_has_stop: &mut impl FnMut(&Name) -> bool,
    ) -> StepCandidate {
        let items = &self.boxes.items;
        let mut range = range;
        while let Some(number) = match direction {
            StepDirection::Forward => items.first_shown(range.clone()),
            StepDirection::Backward => items.last_shown(range.clone()),
        } {
            if let Some(key) = items.key(number) {
                if !self.boxes.is_built(key) {
                    return StepCandidate::Unbuilt {
                        key: key.clone(),
                        direction,
                    };
                }
                if built_has_stop(key) {
                    return StepCandidate::BuiltWithStop(key.clone());
                }
            }
            match direction {
                StepDirection::Forward => range.start = number + 1,
                StepDirection::Backward => range.end = number,
            }
        }
        StepCandidate::NoneInDirection
    }

    /// The next candidate strictly in `direction` from `from`, passing over
    /// built rows with no stop. Used when an unbuilt step target turns out to
    /// have no stop.
    pub(crate) fn next_candidate_from(
        &self,
        from: &Name,
        direction: StepDirection,
        mut built_has_stop: impl FnMut(&Name) -> bool,
    ) -> StepCandidate {
        let items = &self.boxes.items;
        let Some(at) = items.number(from) else {
            return StepCandidate::NoneInDirection;
        };
        let range = match direction {
            StepDirection::Forward => at + 1..items.len(),
            StepDirection::Backward => 0..at,
        };
        self.scan_candidate(range, direction, &mut built_has_stop)
    }

    /// Compute the [`StepCandidate`] for `step` from the current row in hand
    /// across shown items (passing over group headings, hidden items, and built
    /// rows with no stop).
    pub(crate) fn step_candidate(
        &self,
        step: ListStep,
        mut built_has_stop: impl FnMut(&Name) -> bool,
    ) -> StepCandidate {
        let items = &self.boxes.items;
        let Some(current) = self
            .one_stop
            .in_hand
            .as_ref()
            .and_then(|key| items.number(key))
            .filter(|number| items.is_shown(*number))
            .or_else(|| items.first_shown(0..items.len()))
        else {
            return StepCandidate::NoneInDirection;
        };
        let page = self.page();
        let page = page
            - items
                .key(current)
                .map_or(0.0, |key| self.boxes.reserve(key, page));
        match step {
            ListStep::Direction(Direction::Previous) => {
                self.scan_candidate(0..current, StepDirection::Backward, &mut built_has_stop)
            }
            ListStep::Direction(Direction::Next) => self.scan_candidate(
                current + 1..items.len(),
                StepDirection::Forward,
                &mut built_has_stop,
            ),
            ListStep::Direction(Direction::First) => {
                self.scan_candidate(0..current, StepDirection::Forward, &mut built_has_stop)
            }
            ListStep::Direction(Direction::Last) => self.scan_candidate(
                current + 1..items.len(),
                StepDirection::Backward,
                &mut built_has_stop,
            ),
            ListStep::PageDown => {
                let mut at = current;
                let mut moved = 0.0;
                while let Some(next) = items.first_shown(at + 1..items.len()) {
                    let step_height = items.length(at);
                    if at != current && moved + step_height > page {
                        break;
                    }
                    moved += step_height;
                    at = next;
                }
                if at == current {
                    return StepCandidate::NoneInDirection;
                }
                match self.scan_candidate(
                    at..items.len(),
                    StepDirection::Forward,
                    &mut built_has_stop,
                ) {
                    StepCandidate::NoneInDirection => self.scan_candidate(
                        current + 1..at,
                        StepDirection::Backward,
                        &mut built_has_stop,
                    ),
                    found => found,
                }
            }
            ListStep::PageUp => {
                let mut at = current;
                let mut moved = 0.0;
                while let Some(prev) = items.last_shown(0..at) {
                    let step_height = items.length(prev);
                    if at != current && moved + step_height > page {
                        break;
                    }
                    moved += step_height;
                    at = prev;
                }
                if at == current {
                    return StepCandidate::NoneInDirection;
                }
                match self.scan_candidate(0..at + 1, StepDirection::Backward, &mut built_has_stop) {
                    StepCandidate::NoneInDirection => self.scan_candidate(
                        at + 1..current,
                        StepDirection::Forward,
                        &mut built_has_stop,
                    ),
                    found => found,
                }
            }
        }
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
#[path = "list_state_window_tests.rs"]
mod tests;
