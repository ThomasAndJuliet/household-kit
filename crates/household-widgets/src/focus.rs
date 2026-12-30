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
//! What brings a thing into view is here too. How far a view moves for it is
//! [`nearest`], whatever is moved and whoever moves it; [`RevealTarget`] does it to
//! every scroller round a control, and [`ScrollProbe`] reads and moves one.
//!
//! The module knows neither the view nor the layout, nor which widgets there are.

use cosmic::iced::advanced::widget::{Id, Operation, operation};
use cosmic::iced::widget::scrollable::{AbsoluteOffset, RelativeOffset};
use cosmic::iced::{Rectangle, Vector};

/// Which controls can have the focus, and which has it
#[derive(Default)]
pub(crate) struct FocusProbe {
    /// The one that has it, where it has an id
    pub(crate) focused: Option<Id>,
    pub(crate) ids: Vec<Id>,
    focused_bounds: Option<Rectangle>,
}
impl FocusProbe {
    /// The bounds of the control that has the focus, with an id or without, in its
    /// layout's coordinates
    pub(crate) fn focused_bounds(&self) -> Option<Rectangle> {
        self.focused_bounds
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
            self.focused_bounds = Some(bounds);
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
    /// What is at this place of the one scroller that is asked
    At(Rectangle),
}
impl RevealTarget {
    pub(crate) fn new(target: Id) -> Self {
        Self::of(Target::Named(target))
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
            Target::Named(_) => operate(self),
            Target::At(place) => self.found = Some(place),
        }
        self.subtree = self.found;
        self.found = self.found.or(previous);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn operation::Focusable) {
        if matches!(&self.target, Target::Named(name) if id == Some(name)) {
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
    use super::nearest;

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
