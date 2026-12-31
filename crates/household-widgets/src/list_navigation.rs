// SPDX-License-Identifier: GPL-3.0-only
//! Stable-identity navigation shared by lists, menus and control groups.
//!
//! Entries are navigation destinations, including disabled controls. Structural
//! separators are omitted. Selection is deliberately application-owned: moving
//! the current target never selects or activates it. Native children must get
//! editing keys before a host applies these navigation commands. After a move,
//! the host focuses the returned ID and scrolls its native bounds into view.

use cosmic::iced::{Event, keyboard};

/// The arrow-key axis of one navigation group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// Where the key of `event` goes in a group along this axis: the two
    /// arrows along it to the entry before and the one after, Home and End to
    /// the ends. None for the arrows across it, for a key with a modifier,
    /// which is another key, and for every other event. A key that is held
    /// goes on
    pub(crate) fn direction(self, event: &Event) -> Option<Direction> {
        use keyboard::key::Named;
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key),
            modifiers,
            ..
        }) = event
        else {
            return None;
        };
        if !modifiers.is_empty() {
            return None;
        }
        match (self, key) {
            (Self::Horizontal, Named::ArrowLeft) | (Self::Vertical, Named::ArrowUp) => {
                Some(Direction::Previous)
            }
            (Self::Horizontal, Named::ArrowRight) | (Self::Vertical, Named::ArrowDown) => {
                Some(Direction::Next)
            }
            (_, Named::Home) => Some(Direction::First),
            (_, Named::End) => Some(Direction::Last),
            _ => None,
        }
    }

    /// Where the key of `event` steps in a scrollable list along this axis:
    /// the arrows and Home/End of [`Axis::direction`], plus Page Up and Page
    /// Down along a vertical list. None with any modifier or for other events.
    pub(crate) fn list_step(self, event: &Event) -> Option<ListStep> {
        if let Some(direction) = self.direction(event) {
            return Some(ListStep::Direction(direction));
        }
        use keyboard::key::Named;
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key),
            modifiers,
            ..
        }) = event
        else {
            return None;
        };
        if !modifiers.is_empty() || self != Self::Vertical {
            return None;
        }
        match key {
            Named::PageUp => Some(ListStep::PageUp),
            Named::PageDown => Some(ListStep::PageDown),
            _ => None,
        }
    }
}

/// One keyboard step in a scrollable list: [`Direction`], or a page up/down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListStep {
    Direction(Direction),
    PageUp,
    PageDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Previous,
    Next,
    First,
    Last,
}

impl Direction {
    /// Where this goes from the entry `at` of a row of `count`: at an end it
    /// goes no further
    pub(crate) fn step(self, at: usize, count: usize) -> usize {
        let last = count.saturating_sub(1);
        match self {
            Self::Previous => at.saturating_sub(1),
            Self::Next => (at + 1).min(last),
            Self::First => 0,
            Self::Last => last,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EndPolicy {
    #[default]
    Clamp,
    Wrap,
}

/// Navigation target and ordering, independent from application selection.
#[derive(Debug, Clone)]
pub struct Navigation<Id> {
    axis: Axis,
    entries: Vec<Id>,
    current: Option<Id>,
    end_policy: EndPolicy,
}

impl<Id: Clone + PartialEq> Navigation<Id> {
    pub fn new(axis: Axis) -> Self {
        Self {
            axis,
            entries: Vec::new(),
            current: None,
            end_policy: EndPolicy::Clamp,
        }
    }

    pub fn end_policy(mut self, policy: EndPolicy) -> Self {
        self.end_policy = policy;
        self
    }

    pub fn axis(&self) -> Axis {
        self.axis
    }

    pub fn current(&self) -> Option<&Id> {
        self.current.as_ref()
    }

    /// Keep the same target across insertion and reordering. If it disappears,
    /// retain its former position (or the final remaining entry). A fresh list
    /// stays untargeted until its host explicitly enters it.
    pub fn reconcile(&mut self, entries: &[Id]) {
        let previous = self
            .current
            .as_ref()
            .and_then(|id| self.entries.iter().position(|entry| entry == id));
        let retained = self
            .current
            .as_ref()
            .and_then(|id| entries.iter().find(|entry| *entry == id))
            .cloned();
        self.current = retained.or_else(|| {
            previous
                .and_then(|at| entries.get(at.min(entries.len().saturating_sub(1))))
                .cloned()
        });
        self.entries = entries.to_vec();
    }

    pub fn set_current(&mut self, id: &Id) -> bool {
        if self.entries.contains(id) {
            self.current = Some(id.clone());
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.current = None;
    }

    /// Disabled entries remain destinations, with explicit end behavior.
    pub fn navigate(&mut self, direction: Direction) -> Option<&Id> {
        let current = self
            .current
            .as_ref()
            .and_then(|id| self.entries.iter().position(|entry| entry == id));
        let Some(last) = self.entries.len().checked_sub(1) else {
            self.current = None;
            return None;
        };
        let next = match (direction, current, self.end_policy) {
            (Direction::Next, None, _) => 0,
            (Direction::Previous, None, _) => last,
            (Direction::Next, Some(at), EndPolicy::Wrap) if at == last => 0,
            (Direction::Previous, Some(0), EndPolicy::Wrap) => last,
            (_, at, _) => direction.step(at.unwrap_or(0), self.entries.len()),
        };
        self.current = self.entries.get(next).cloned();
        self.current()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_arrows_go_round_a_list_that_wraps() {
        let mut list = Navigation::new(Axis::Vertical).end_policy(EndPolicy::Wrap);
        list.reconcile(&["oak", "elm"]);
        assert_eq!(list.navigate(Direction::First), Some(&"oak"));
        assert_eq!(list.navigate(Direction::Next), Some(&"elm"));
        assert_eq!(list.navigate(Direction::Next), Some(&"oak"));
        assert_eq!(list.navigate(Direction::Last), Some(&"elm"));
    }

    /// Along its axis an arrow goes one on, and across it nowhere; Home and End
    /// go to the ends; with a modifier each is another key
    #[test]
    fn the_keys_of_a_group_go_along_its_axis() {
        use keyboard::key::Named;
        let pressed = |key, modifiers| {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(key),
                modified_key: keyboard::Key::Named(key),
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            })
        };
        let (before, after) = (Some(Direction::Previous), Some(Direction::Next));
        for (key, horizontal, vertical) in [
            (Named::ArrowLeft, before, None),
            (Named::ArrowRight, after, None),
            (Named::ArrowUp, None, before),
            (Named::ArrowDown, None, after),
            (Named::Home, Some(Direction::First), Some(Direction::First)),
            (Named::End, Some(Direction::Last), Some(Direction::Last)),
            (Named::Tab, None, None),
        ] {
            let alone = pressed(key, keyboard::Modifiers::empty());
            assert_eq!(Axis::Horizontal.direction(&alone), horizontal, "{key:?}");
            assert_eq!(Axis::Vertical.direction(&alone), vertical, "{key:?}");
            for modifier in [keyboard::Modifiers::SHIFT, keyboard::Modifiers::CTRL] {
                let other = pressed(key, modifier);
                assert_eq!(Axis::Horizontal.direction(&other), None, "{key:?}");
            }
        }
        for (key, vertical) in [
            (Named::PageUp, Some(ListStep::PageUp)),
            (Named::PageDown, Some(ListStep::PageDown)),
            (
                Named::ArrowUp,
                Some(ListStep::Direction(Direction::Previous)),
            ),
            (Named::Home, Some(ListStep::Direction(Direction::First))),
            (Named::Tab, None),
        ] {
            let alone = pressed(key, keyboard::Modifiers::empty());
            assert_eq!(Axis::Vertical.list_step(&alone), vertical, "{key:?}");
            if matches!(key, Named::PageUp | Named::PageDown) {
                assert_eq!(Axis::Horizontal.list_step(&alone), None, "{key:?}");
            }
            let shifted = pressed(key, keyboard::Modifiers::SHIFT);
            assert_eq!(Axis::Vertical.list_step(&shifted), None, "{key:?}");
        }
    }
    #[test]
    fn remapping_retains_identity_then_the_nearest_surviving_position() {
        let mut list = Navigation::new(Axis::Horizontal);
        list.reconcile(&[1, 2, 3]);
        assert_eq!(list.current(), None);
        assert!(list.set_current(&2));
        list.reconcile(&[3, 1, 2]);
        assert_eq!(list.current(), Some(&2));
        list.reconcile(&[3, 1]);
        assert_eq!(list.current(), Some(&1));
        assert!(!list.set_current(&99));
        assert_eq!(list.current(), Some(&1));
        list.reconcile(&[]);
        assert_eq!(list.current(), None);
    }
}
