// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard's focus: who has it, who wants it, who lends it, and that what has
//! it is seen.
//!
//! The toolkit keeps the focus in each control, and asks and moves it by an
//! operation that goes through the tree of widgets. So no one place has it, and
//! whoever wants to know sends an operation too. What such operations say to one
//! another, and to the widgets on their way, is here:
//!
//! - [`FocusProbe`] asks which controls there are, and which has the focus;
//! - [`GiveFocus`] gives it to one, and says so to what asks;
//! - [`Wanted`] is asked by a control of several parts that is one stop: whom an
//!   operation is looking for;
//! - [`Loan`] is asked by what remembers who has the focus: whether an operation
//!   only lends it to a menu, or gives it back.
//!
//! **What takes the focus is brought into view**, by whatever it can be scrolled out
//! of: a scroller ([`Follows`](crate::scroll::Follows)), a list, the tab strip. When
//! that is due is one rule, [`Follow`]. How far a view moves is [`nearest`], whatever
//! is moved and whoever moves it. [`RevealTarget`] does it to every scroller round a
//! control, and [`ScrollProbe`] reads and moves one.
//!
//! The module knows neither the view nor the layout, nor which widgets there are.

use cosmic::iced::advanced::widget::{Id, Operation, operation};
use cosmic::iced::widget::scrollable::{AbsoluteOffset, RelativeOffset};
use cosmic::iced::{Event, Rectangle, Vector, keyboard, mouse, touch, window};

/// Which controls can have the focus, and which has it
#[derive(Default)]
pub(crate) struct FocusProbe {
    /// The one that has it, where it has an id
    pub(crate) focused: Option<Id>,
    pub(crate) ids: Vec<Id>,
    /// How many controls were met, with an id or without
    met: usize,
    /// The number of the one that has the focus among those, and its bounds
    focused_at: Option<(usize, Rectangle)>,
}
impl FocusProbe {
    /// The bounds of the control that has the focus, with an id or without, in its
    /// layout's coordinates
    pub(crate) fn focused_bounds(&self) -> Option<Rectangle> {
        self.focused_at.map(|(_, bounds)| bounds)
    }
    /// Which control has the focus, to be known again in a later view
    pub(crate) fn held(&self) -> Option<Held> {
        let (number, _) = self.focused_at?;
        Some(Held {
            id: self.focused.clone(),
            number,
        })
    }
}
impl Operation for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if let Some(id) = id {
            self.ids.push(id.clone());
        }
        if state.is_focused() {
            self.focused = id.cloned();
            self.focused_at = Some((self.met, bounds));
        }
        self.met += 1;
    }
}

/// A control that had the focus, as it is known again in a later view: by its id,
/// which the toolkit keeps from view to view, or where one of the two has none, by its
/// place among the controls
#[derive(Debug)]
pub(crate) struct Held {
    id: Option<Id>,
    number: usize,
}
impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        match (&self.id, &other.id) {
            (Some(one), Some(other)) => one == other,
            _ => self.number == other.number,
        }
    }
}

/// Who is to have the focus, as a control of several parts that is one stop
/// asks it of the operation it is handed ([`Operation::custom`]): a bar of
/// choices, a set of radio buttons, a list.
///
/// Such a control shows an operation the one part that Tab comes to, and so an
/// operation that gives the focus to another of its parts by name would not
/// find it. The focus can well have been there: the arrows took it there, a
/// menu opened and took it, and gives it back as it closes. The control does
/// not remember that. It hands this to every operation first, and shows all of
/// its parts to one that says it wants one of them. Every operation leaves it
/// empty but the one that gives the focus back ([`GiveFocus`]).
#[derive(Default)]
pub(crate) struct Wanted(pub(crate) Option<Id>);

/// Whether an operation lends the focus, as what remembers who has it asks of
/// the operation it is handed ([`Operation::custom`]): a list, a tab strip or a bar
/// of tabs, which brings into view what takes the focus. Whether a menu has it now is
/// asked of the window ([`has_open_menu`](crate::window::has_open_menu)).
///
/// An open menu has the focus for as long as it is open, and what had it has it
/// again after. To what is under the menu nothing has happened: nobody went away
/// from the control that had the focus, and nobody went to it. By the focus alone
/// that cannot be told from a person who does both. Every operation leaves this
/// as it is but the one by which a menu takes the focus and gives it back
/// ([`GiveFocus`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Loan {
    /// It does not: what has the focus after it has it for good
    #[default]
    None,
    /// It takes the focus for a menu
    Taken,
    /// The menu has done with the focus. It goes to what is to have it after the
    /// menu, or stays where it is if that is nothing
    GivenBack,
}

/// The toolkit's operation that gives the focus to `target`, if there is one,
/// which says so to what asks ([`Wanted`], [`Loan`])
pub(crate) struct GiveFocus<O> {
    target: Option<Id>,
    focus: Option<O>,
    loan: Loan,
}
/// This lends the focus or gives it back, as `loan` says, and to `target`. Where that
/// is nothing the focus stays, and what remembers who has it is told all the same
pub(crate) fn give_focus(target: Option<Id>, loan: Loan) -> GiveFocus<impl Operation> {
    GiveFocus {
        focus: target.clone().map(operation::focusable::focus::<()>),
        target,
        loan,
    }
}
impl<O: Operation> Operation for GiveFocus<O> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(wanted) = state.downcast_mut::<Wanted>() {
            wanted.0.clone_from(&self.target);
        } else if let Some(loan) = state.downcast_mut::<Loan>() {
            *loan = self.loan;
        }
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if let Some(focus) = &mut self.focus {
            focus.focusable(id, bounds, state);
        }
    }
}

/// When what scrolls looks who has the focus, and whether it brings that into view.
/// The holder says what goes through it, and does what the answer says:
///
/// - The keyboard or the application can move the focus: a widget by a key, the window
///   or the application by an operation. After either the holder looks, and what has
///   the focus is shown if it is another than at the last look. So it is shown once,
///   and a person who scrolls away from it is left alone.
/// - After a press of the pointer the holder looks and moves nothing: what was pressed
///   is under the pointer. A press takes the focus away too, and what is gone back to
///   after is shown again.
/// - A menu only borrows the focus ([`Loan`]). What has it back is noted, and nothing
///   moves.
///
/// An operation can ask for no frame, and one that comes after it can move the focus
/// again. So the look for it is at the next frame. A frame with nothing before it, as
/// each is while a busy mark turns, looks at nothing
#[derive(Debug, Default)]
pub(crate) struct Follow {
    /// An operation may have moved the focus since the last look
    is_due: bool,
}
/// What there is to do now about the focus ([`Follow`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Nothing: it was not moved
    No,
    /// Note who has it, and move nothing
    Note,
    /// Note who has it, and bring that into view if it is another than before
    Show,
}
impl Follow {
    /// `operation` is about to go through the holder. The answer is for when it has
    #[must_use]
    pub(crate) fn operated(&mut self, operation: &mut dyn Operation, bounds: Rectangle) -> Look {
        let mut loan = Loan::default();
        operation.custom(None, bounds, &mut loan);
        match loan {
            Loan::None => self.is_due = true,
            Loan::Taken => {}
            Loan::GivenBack => return Look::Note,
        }
        Look::No
    }
    /// What the holder shows has heard `event`
    #[must_use]
    pub(crate) fn heard(&mut self, event: &Event) -> Look {
        let look = match event {
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) => Look::Show,
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_))
            | Event::Touch(
                touch::Event::FingerPressed { .. } | touch::Event::FingerLifted { .. },
            ) => Look::Note,
            Event::Window(window::Event::RedrawRequested(_)) if self.is_due => Look::Show,
            _ => return Look::No,
        };
        self.is_due = false;
        look
    }
    /// The holder looks now, for a reason of its own
    #[must_use]
    pub(crate) fn now(&mut self) -> Look {
        if std::mem::take(&mut self.is_due) {
            Look::Show
        } else {
            Look::Note
        }
    }
}

/// Where a view that begins at `view` and is `page` long is to begin, to show what
/// goes from `start` to `end` with the least movement: where it begins now if all of
/// that is seen already. Of what is longer than the view, its beginning is shown.
/// The caller knows how far its view can go
pub(crate) fn nearest(start: f32, end: f32, view: f32, page: f32) -> f32 {
    if start < view {
        start
    } else if end > view + page {
        (end - page).min(start)
    } else {
        view
    }
}

/// Native DFS operation: reveal only scroll ancestors containing the target.
/// Unrelated scrollables and nonfocused editors retain their offsets.
pub(crate) struct RevealTarget {
    target: Target,
    found: Option<Rectangle>,
    subtree: Option<Rectangle>,
}
/// What a [`RevealTarget`] reveals
enum Target {
    /// The control of this name, wherever it is
    Named(Id),
    /// The control that has the focus, wherever it is
    Focused,
    /// What is at this place of the one scroller that is asked
    At(Rectangle),
}
impl RevealTarget {
    pub(crate) fn new(target: Id) -> Self {
        Self::of(Target::Named(target))
    }
    pub(crate) fn focused() -> Self {
        Self::of(Target::Focused)
    }
    /// For what is no stop now, and so is not found by its name: its place in the
    /// layout that the operation is handed with, which has one scroller
    pub(crate) fn at(place: Rectangle) -> Self {
        Self::of(Target::At(place))
    }
    fn of(target: Target) -> Self {
        Self {
            target,
            found: None,
            subtree: None,
        }
    }
}
impl Operation for RevealTarget {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = self.found.take();
        match self.target {
            Target::Named(_) | Target::Focused => operate(self),
            Target::At(place) => self.found = Some(place),
        }
        self.subtree = self.found;
        self.found = self.found.or(previous);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        let is_it = match &self.target {
            Target::Named(name) => id == Some(name),
            Target::Focused => state.is_focused(),
            Target::At(_) => false,
        };
        if is_it {
            self.found = Some(bounds);
        }
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        let Some(mut target) = self.subtree else {
            return;
        };
        target.x -= translation.x;
        target.y -= translation.y;
        let by = |start: f32, extent: f32, view: f32, page: f32| {
            nearest(start, start + extent, view, page) - view
        };
        let x = by(target.x, target.width, bounds.x, bounds.width);
        let y = by(target.y, target.height, bounds.y, bounds.height);
        state.scroll_by(AbsoluteOffset { x, y }, bounds, content);
        target.x -= x;
        target.y -= y;
        self.found = Some(target);
        self.subtree = Some(target);
    }
}

/// How the scroller of this id stands, and where it is put, if it is to be moved.
/// Nothing in it is visited
pub(crate) struct ScrollProbe {
    id: Id,
    to: Option<ScrollTo>,
    /// Its bounds, those of what it scrolls, and how far that is moved
    pub(crate) found: Option<(Rectangle, Rectangle, Vector)>,
}
/// Where a [`ScrollProbe`] puts a scroller
#[derive(Clone, Copy)]
pub(crate) enum ScrollTo {
    /// So far from the beginning, in pixels
    At(AbsoluteOffset<Option<f32>>),
    /// So far as a share of all that it can go. It stays there as its content grows
    Share(RelativeOffset<Option<f32>>),
}
impl ScrollProbe {
    pub(crate) fn new(id: Id, to: Option<ScrollTo>) -> Self {
        Self {
            id,
            to,
            found: None,
        }
    }
}
impl Operation for ScrollProbe {
    fn traverse(&mut self, _: &mut dyn FnMut(&mut dyn Operation)) {}
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if id != Some(&self.id) {
            return;
        }
        self.found = Some((bounds, content, translation));
        match self.to {
            Some(ScrollTo::At(offset)) => state.scroll_to(offset),
            Some(ScrollTo::Share(share)) => state.snap_to(share),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What goes through a scroller, and what it does then: what the keyboard or the
    /// application gave the focus to is shown, once, and nothing else is
    #[test]
    fn a_view_follows_the_keyboard_and_the_application_alone() {
        let frame = || Event::Window(window::Event::RedrawRequested(std::time::Instant::now()));
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let moved = Event::Mouse(mouse::Event::CursorLeft);
        let key = crate::window::fixture::key_down(keyboard::key::Named::ArrowDown);
        let mut follow = Follow::default();
        let gives = |follow: &mut Follow, loan| {
            follow.operated(&mut give_focus(None, loan), Rectangle::default())
        };
        assert_eq!(follow.heard(&frame()), Look::No);
        assert_eq!(follow.heard(&key), Look::Show);
        assert_eq!(follow.heard(&frame()), Look::No, "it is shown already");
        assert_eq!(gives(&mut follow, Loan::None), Look::No);
        assert_eq!(follow.heard(&moved), Look::No);
        assert_eq!(follow.heard(&frame()), Look::Show);
        assert_eq!(follow.heard(&frame()), Look::No, "once");
        assert_eq!(gives(&mut follow, Loan::Taken), Look::No);
        assert_eq!(follow.heard(&frame()), Look::No, "a menu has it");
        assert_eq!(gives(&mut follow, Loan::GivenBack), Look::Note);
        assert_eq!(follow.heard(&frame()), Look::No, "and gave it back");
        assert_eq!(gives(&mut follow, Loan::None), Look::No);
        assert_eq!(follow.heard(&press), Look::Note);
        assert_eq!(follow.heard(&frame()), Look::No, "it is under the pointer");
        // Looking for a reason of its own takes no move from what is to be shown
        assert_eq!(follow.now(), Look::Note);
        assert_eq!(gives(&mut follow, Loan::None), Look::No);
        assert_eq!(follow.now(), Look::Show);
        assert_eq!(follow.heard(&frame()), Look::No, "it is shown already");
    }

    /// A control is known again by its id where both have one, however many come
    /// before it, and by its place otherwise
    #[test]
    fn a_control_is_known_again_in_a_later_view() {
        let held = |id: Option<&'static str>, number| Held {
            id: id.map(Id::new),
            number,
        };
        assert_eq!(held(Some("oak"), 1), held(Some("oak"), 5));
        assert_ne!(held(Some("oak"), 1), held(Some("elm"), 1));
        assert_eq!(held(None, 1), held(Some("elm"), 1));
        assert_ne!(held(None, 1), held(None, 2));
    }

    /// A view of 100 that begins at 50 moves for what is not all in it, by no more
    /// than that needs, and shows the beginning of what it has no room for
    #[test]
    fn a_view_moves_no_more_than_it_must() {
        for (start, end, to) in [
            (60.0, 150.0, 50.0),
            (50.0, 150.0, 50.0),
            (40.0, 60.0, 40.0),
            (140.0, 160.0, 60.0),
            (400.0, 420.0, 320.0),
            // Longer than the view: below it, across it, and where it begins there
            (140.0, 300.0, 140.0),
            (20.0, 300.0, 20.0),
            (50.0, 300.0, 50.0),
        ] {
            assert_eq!(nearest(start, end, 50.0, 100.0), to, "{start} to {end}");
        }
    }
}
