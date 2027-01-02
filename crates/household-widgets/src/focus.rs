// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard's focus: who has it, who wants it, who lends it, and that what has
//! it is seen.
//!
//! The toolkit keeps the focus in each control, and asks and moves it by an
//! operation that goes through the tree of widgets. So no one place has it, and
//! whoever wants to know sends an operation too. What such operations say to one
//! another, and to the widgets on their way, is here:
//!
//! - [`FocusEffect`] is asked by what follows the focus: whether an operation may
//!   move it, only asks, lends it to a menu, or gives it back;
//! - [`LeavesTheFocus`] is what every operation of the kit's is made of that only asks,
//!   so that none forgets to say so;
//! - [`FocusProbe`] asks which controls there are, and which has the focus;
//! - [`GiveFocus`] gives it to one, and says so to what asks;
//! - [`Wanted`] is asked by a control of several parts that is one stop: whom an
//!   operation is looking for.
//!
//! **What takes the focus is brought into view**, by whatever it can be scrolled out
//! of: a scroller ([`Follows`](crate::scroll::Follows)), a list, the tab strip. When
//! that is due is one rule, [`Follow`]. A widget that moves the focus itself, and by no
//! key, says so to what is round it ([`window::focus_moved`](crate::window::focus_moved),
//! [`moves`]). How far a view moves is [`nearest`], whatever
//! is moved and whoever moves it. [`RevealTarget`] does it to every scroller round a
//! control, and [`ScrollProbe`] reads and moves one.
//!
//! The module knows neither the view nor the layout, nor which widgets there are.

use cosmic::iced::advanced::Shell;
use cosmic::iced::advanced::widget::{Id, Operation, operation};
use cosmic::iced::widget::scrollable::{AbsoluteOffset, RelativeOffset};
use cosmic::iced::{Event, Rectangle, Vector, keyboard, mouse, touch, window};
use std::any::Any;
use std::cell::Cell;

/// What an operation does to the focus, as what follows the focus asks of each that it
/// is handed ([`Operation::custom`]): every scroller, a list, a tab strip.
///
/// An operation of the toolkit's or of an application's says nothing, and so may move
/// it. Those of the kit's that only ask say that ([`LeavesTheFocus`]).
///
/// An open menu or dialog has the focus for as long as it is open, and what had it has
/// it again after (`crate::window_layers`). To what is under it nothing has happened:
/// nobody went away from the control that had the focus, and nobody went to it. By the
/// focus alone that cannot be told from a person who does both, so whoever takes it and
/// gives it back says so ([`GiveFocus`]). Whether it is lent now is asked of the window
/// ([`focus_is_lent`](crate::window::focus_is_lent)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FocusEffect {
    /// It may move it, and what has the focus after has it for good
    #[default]
    MayMove,
    /// It gives it to one control for good, by itself, as the arrows of a menu do. What
    /// takes it can be shown as soon as the operation has gone through, and so before
    /// anyone asks whether that is in view
    Moves,
    /// It leaves it where it is
    Leaves,
    /// It takes it for a menu or a dialog
    Lends,
    /// It puts it where it belongs, though nobody went there: a menu or a dialog has done
    /// with it, or the control that had it is gone and another stands in. Where that is
    /// nothing, the focus stays
    GivesBack,
}

/// An operation that leaves the focus where it is: it asks something, or moves
/// scrollers. It is written as this, and [`leaves_the_focus!`] makes the toolkit's
/// [`Operation`] of it, which says so to what asks ([`FocusEffect`]).
///
/// It is told whether a control has the focus and is not handed the focus itself, so
/// that what it says is true. The other methods are the toolkit's own
pub(crate) trait LeavesTheFocus: Operation + Sized {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn container(&mut self, _: Option<&Id>, _: Rectangle) {}
    fn focusable(&mut self, _: Option<&Id>, _: Rectangle, _has_focus: bool) {}
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _bounds: Rectangle,
        _content: Rectangle,
        _translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
    }
    fn text(&mut self, _: Option<&Id>, _: Rectangle, _: &str) {}
    fn text_input(&mut self, _: Option<&Id>, _: Rectangle) {}
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, _: &mut dyn Any) {}
    fn pre_operation(&mut self, _: Option<&Id>) {}
}

/// Makes the toolkit's operation of one that [`LeavesTheFocus`]
macro_rules! leaves_the_focus {
    ($operation:ty) => {
        impl cosmic::iced::advanced::widget::Operation for $operation {
            fn traverse(
                &mut self,
                operate: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation),
            ) {
                $crate::focus::LeavesTheFocus::traverse(self, operate);
            }
            fn container(
                &mut self,
                id: Option<&cosmic::iced::advanced::widget::Id>,
                bounds: cosmic::iced::Rectangle,
            ) {
                $crate::focus::LeavesTheFocus::container(self, id, bounds);
            }
            fn focusable(
                &mut self,
                id: Option<&cosmic::iced::advanced::widget::Id>,
                bounds: cosmic::iced::Rectangle,
                state: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
            ) {
                let has_focus = state.is_focused();
                $crate::focus::LeavesTheFocus::focusable(self, id, bounds, has_focus);
            }
            fn scrollable(
                &mut self,
                id: Option<&cosmic::iced::advanced::widget::Id>,
                bounds: cosmic::iced::Rectangle,
                content: cosmic::iced::Rectangle,
                translation: cosmic::iced::Vector,
                state: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
            ) {
                $crate::focus::LeavesTheFocus::scrollable(
                    self,
                    id,
                    bounds,
                    content,
                    translation,
                    state,
                );
            }
            fn text(
                &mut self,
                id: Option<&cosmic::iced::advanced::widget::Id>,
                bounds: cosmic::iced::Rectangle,
                text: &str,
            ) {
                $crate::focus::LeavesTheFocus::text(self, id, bounds, text);
            }
            fn text_input(
                &mut self,
                id: Option<&cosmic::iced::advanced::widget::Id>,
                bounds: cosmic::iced::Rectangle,
                _: &mut dyn cosmic::iced::advanced::widget::operation::TextInput,
            ) {
                $crate::focus::LeavesTheFocus::text_input(self, id, bounds);
            }
            fn custom(
                &mut self,
                id: Option<&cosmic::iced::advanced::widget::Id>,
                bounds: cosmic::iced::Rectangle,
                state: &mut dyn std::any::Any,
            ) {
                match state.downcast_mut::<$crate::focus::FocusEffect>() {
                    Some(effect) => *effect = $crate::focus::FocusEffect::Leaves,
                    None => $crate::focus::LeavesTheFocus::custom(self, id, bounds, state),
                }
            }
            fn pre_operation(&mut self, id: Option<&cosmic::iced::advanced::widget::Id>) {
                $crate::focus::LeavesTheFocus::pre_operation(self, id);
            }
        }
    };
}
pub(crate) use leaves_the_focus;

/// Which controls can have the focus, and which has it
#[derive(Default)]
pub(crate) struct FocusProbe {
    /// The one that has it, where it has an id
    pub(crate) focused: Option<Id>,
    pub(crate) ids: Vec<Id>,
    /// The first that is written in, where it has an id
    pub(crate) written_in: Option<Id>,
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
leaves_the_focus!(FocusProbe);
impl LeavesTheFocus for FocusProbe {
    fn text_input(&mut self, id: Option<&Id>, _: Rectangle) {
        self.written_in = self.written_in.take().or_else(|| id.cloned());
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, has_focus: bool) {
        if let Some(id) = id {
            self.ids.push(id.clone());
        }
        if has_focus {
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

/// Marker asked of an operation by `Listed::operate` to learn that a window-wide
/// focus operation just mutated focus (`Host::operate`).
#[derive(Default)]
pub(crate) struct FocusChangedNotice(pub(crate) bool);

/// Sent across active layers by `Host::operate` right after a focus-mutating
/// operation finishes, so `.one_stop()` lists (even empty ones or ones waiting
/// `OnItsWay`) learn immediately that focus moved outside them.
#[derive(Default)]
pub(crate) struct NotifyFocusChanged;

leaves_the_focus!(NotifyFocusChanged);
impl LeavesTheFocus for NotifyFocusChanged {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(notice) = state.downcast_mut::<FocusChangedNotice>() {
            notice.0 = true;
        }
    }
}

/// Marker asked of an operation by `ListedItem::operate` to check whether the
/// operation is an outside-focus cleanup that must leave the rows of `list`
/// untouched (while still unfocusing headings, page controls and other lists).
pub(crate) struct SkipListRows {
    pub(crate) list: u64,
    pub(crate) skip: bool,
}

/// Unfocuses every control outside the rows of `.one_stop()` list `keep`, so a
/// list never shares keyboard focus with a heading, page control, outside
/// widget, or another list.
pub(crate) struct UnfocusOutsideRows {
    pub(crate) keep: u64,
}

impl Operation for UnfocusOutsideRows {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(skip) = state.downcast_mut::<SkipListRows>()
            && skip.list == self.keep
        {
            skip.skip = true;
        }
    }
    fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        state.unfocus();
    }
}

/// Wraps an `Operation` to detect whether it called `focus()` or `unfocus()` on
/// any widget, distinguishing real focus operations from probes or `scroll_to`.
pub(crate) struct TrackFocusMutated<'o> {
    pub(crate) inner: &'o mut dyn Operation,
    pub(crate) mutated: bool,
}

struct WatchFocusable<'f> {
    inner: &'f mut dyn operation::Focusable,
    mutated: &'f mut bool,
}

impl operation::Focusable for WatchFocusable<'_> {
    fn is_focused(&self) -> bool {
        self.inner.is_focused()
    }
    fn focus(&mut self) {
        *self.mutated = true;
        self.inner.focus();
    }
    fn unfocus(&mut self) {
        *self.mutated = true;
        self.inner.unfocus();
    }
}

impl Operation for TrackFocusMutated<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let mutated = &mut self.mutated;
        self.inner.traverse(&mut |inner| {
            let mut watch = TrackFocusMutated {
                inner,
                mutated: false,
            };
            operate(&mut watch);
            *mutated |= watch.mutated;
        });
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.inner.container(id, bounds);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        let mut watch = WatchFocusable {
            inner: state,
            mutated: &mut self.mutated,
        };
        self.inner.focusable(id, bounds, &mut watch);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        self.inner
            .scrollable(id, bounds, content, translation, state);
    }
    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::TextInput,
    ) {
        self.inner.text_input(id, bounds, state);
    }
    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.inner.text(id, bounds, text);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        self.inner.custom(id, bounds, state);
    }
    fn set_window_id(&mut self, id: window::Id) {
        self.inner.set_window_id(id);
    }
    fn pre_operation(&mut self, id: Option<&Id>) {
        self.inner.pre_operation(id);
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

/// The toolkit's operation that gives the focus to `target`, if there is one,
/// which says so to what asks ([`Wanted`], [`FocusEffect`])
pub(crate) struct GiveFocus<O> {
    target: Option<Id>,
    focus: Option<O>,
    effect: FocusEffect,
}
/// This gives the focus to `target`, which is a move, a loan or its end, as `effect`
/// says. Where the target is nothing the focus stays, and what follows it is told all
/// the same
pub(crate) fn give_focus(target: Option<Id>, effect: FocusEffect) -> GiveFocus<impl Operation> {
    GiveFocus {
        focus: target.clone().map(operation::focusable::focus::<()>),
        target,
        effect,
    }
}
impl<O: Operation> Operation for GiveFocus<O> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(wanted) = state.downcast_mut::<Wanted>() {
            wanted.0.clone_from(&self.target);
        } else if let Some(effect) = state.downcast_mut::<FocusEffect>() {
            *effect = self.effect;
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

thread_local! {
    static MOVES: Cell<u64> = const { Cell::new(0) };
}
/// How many times a widget has said so far that it moved the focus itself. What is
/// round the widget hands it an event, and where this is another number after, the
/// focus was moved in there. No more is read from it, so all windows count together
pub(crate) fn moves() -> u64 {
    MOVES.get()
}
/// Counts one more of the [`moves`]. A widget says it by
/// [`window::focus_moved`](crate::window::focus_moved), which tells the window too
pub(crate) fn count_a_move() {
    MOVES.set(moves().wrapping_add(1));
}

thread_local! {
    static CARET_MOVES: Cell<u64> = const { Cell::new(0) };
}
/// A text that has the focus has done what a key or an input method asked of it: a letter
/// was put in, the caret was moved. What it is in then brings it into view ([`Follow`]),
/// though it had the focus before: it was cut when it was pressed, which moves nothing, or
/// a person scrolled away from it since, and nobody types what they do not see
pub(crate) fn caret_moved() {
    CARET_MOVES.set(CARET_MOVES.get().wrapping_add(1));
}

/// When what scrolls looks who has the focus, and whether it brings that into view.
/// The holder says what goes through it, and does what the answer says:
///
/// - The keyboard or the application can move the focus: a widget by a key, the window
///   or the application by an operation, and a widget in the holder by itself, which
///   says so ([`moves`]). After any of them the holder looks, and what has the focus is
///   shown if it is another than at the last look. So it is shown once, and a person
///   who scrolls away from it is left alone.
/// - What is typed is seen: where the text that has the focus says that its caret moved
///   ([`caret_moved`]) it is brought into view, whoever had the focus at the last look.
/// - After a press of the pointer the holder looks and moves nothing: what was pressed
///   is under the pointer. A press takes the focus away too, and what is gone back to
///   after is shown again.
/// - An operation says what it does ([`FocusEffect`]). After one that only asks there
///   is nothing to look at. A menu only borrows the focus: what has it back is noted,
///   and nothing moves.
///
/// An operation can ask for no frame, and one that comes after it can move the focus
/// again. So the look for it is at the next frame, but for one that says that it is all
/// there is to it ([`FocusEffect::Moves`]). Something in the holder can ask for
/// a new layout in the event, because it is to stand elsewhere: a tab strip that moves
/// its tabs. What is to be shown is then not where the layout has it, and the look is
/// at the next frame too, which is asked for. A frame with nothing before it, as each
/// is while a busy mark turns, looks at nothing
#[derive(Debug, Default)]
pub(crate) struct Follow {
    /// The focus may have been moved since the last look
    is_due: bool,
    /// How many [`moves`] there were before what the holder shows had the event
    moves: u64,
    /// The same of the caret ([`caret_moved`])
    caret_moves: u64,
    /// The caret was moved, and is not brought into view yet
    types: bool,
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
    /// Bring who has it into view, another or not: a person went to it by a key, and can
    /// have scrolled away from it since the last time
    Bring,
}
impl Follow {
    /// `operation` is about to go through the holder. The answer is for when it has
    #[must_use]
    pub(crate) fn operated(&mut self, operation: &mut dyn Operation, bounds: Rectangle) -> Look {
        let mut effect = FocusEffect::default();
        operation.custom(None, bounds, &mut effect);
        match effect {
            FocusEffect::MayMove => self.is_due = true,
            // Who cannot show it yet does so at the next frame
            FocusEffect::Moves => {
                self.is_due = true;
                return Look::Bring;
            }
            FocusEffect::Leaves | FocusEffect::Lends => {}
            FocusEffect::GivesBack => return Look::Note,
        }
        Look::No
    }
    /// The holder is about to hand an event to what it shows
    pub(crate) fn hears(&mut self) {
        self.moves = moves();
        self.caret_moves = CARET_MOVES.get();
    }
    /// What the holder shows has heard `event`, which it was handed after
    /// [`Self::hears`]
    #[must_use]
    pub(crate) fn heard<M>(&mut self, event: &Event, shell: &mut Shell<'_, M>) -> Look {
        self.is_due |= moves() != self.moves;
        self.types |= CARET_MOVES.get() != self.caret_moves;
        let look = match event {
            _ if self.types => Look::Bring,
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) => Look::Show,
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_))
            | Event::Touch(
                touch::Event::FingerPressed { .. } | touch::Event::FingerLifted { .. },
            ) => Look::Note,
            Event::Window(window::Event::RedrawRequested(_)) if self.is_due => Look::Show,
            _ => return Look::No,
        };
        let shows = matches!(look, Look::Show | Look::Bring);
        self.is_due = shows && shell.is_layout_invalid();
        if self.is_due {
            crate::frames::redraw(shell, crate::frames::Kind::Change);
            return Look::No;
        }
        self.types = false;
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
/// Whether something that is handed to an operation is what is looked for, and where it is
type IsIt = dyn Fn(&dyn Any) -> Option<Rectangle> + Send;
/// What a [`RevealTarget`] reveals
enum Target {
    /// The control that has the focus, wherever it is
    Focused,
    /// What is at this place of the one scroller that is asked
    At(Rectangle),
    /// What is no control, and is known by what it hands to every operation: where it is
    /// in the layout, if that is it
    Known(Box<IsIt>),
}
impl RevealTarget {
    pub(crate) fn focused() -> Self {
        Self::of(Target::Focused)
    }
    /// For what is no stop now, and so is not found by its name: its place in the
    /// layout that the operation is handed with, which has one scroller
    pub(crate) fn at(place: Rectangle) -> Self {
        Self::of(Target::At(place))
    }
    /// For what `is` answers for, where it is in the layout, of all that is handed to an
    /// operation ([`Operation::custom`])
    pub(crate) fn known(is: impl Fn(&dyn Any) -> Option<Rectangle> + Send + 'static) -> Self {
        Self::of(Target::Known(Box::new(is)))
    }
    fn of(target: Target) -> Self {
        Self {
            target,
            found: None,
            subtree: None,
        }
    }
}
leaves_the_focus!(RevealTarget);
impl LeavesTheFocus for RevealTarget {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = self.found.take();
        match self.target {
            Target::Focused | Target::Known(_) => operate(self),
            Target::At(place) => self.found = Some(place),
        }
        self.subtree = self.found;
        self.found = self.found.or(previous);
    }
    fn focusable(&mut self, _: Option<&Id>, bounds: Rectangle, has_focus: bool) {
        if has_focus && matches!(self.target, Target::Focused) {
            self.found = Some(bounds);
        }
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Target::Known(is) = &self.target {
            self.found = is(state).or(self.found);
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
leaves_the_focus!(ScrollProbe);
impl LeavesTheFocus for ScrollProbe {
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
        let gives = |follow: &mut Follow, effect| {
            follow.operated(&mut give_focus(None, effect), Rectangle::default())
        };
        // Nothing in the scroller moves the focus itself, or asks for a new layout
        let hears = |follow: &mut Follow, event: &Event| {
            let mut sent: Vec<()> = Vec::new();
            follow.hears();
            follow.heard(event, &mut Shell::new(&mut sent))
        };
        assert_eq!(hears(&mut follow, &frame()), Look::No);
        assert_eq!(hears(&mut follow, &key), Look::Show);
        assert_eq!(
            hears(&mut follow, &frame()),
            Look::No,
            "it is shown already"
        );
        assert_eq!(gives(&mut follow, FocusEffect::MayMove), Look::No);
        assert_eq!(hears(&mut follow, &moved), Look::No);
        assert_eq!(hears(&mut follow, &frame()), Look::Show);
        assert_eq!(hears(&mut follow, &frame()), Look::No, "once");
        assert_eq!(
            gives(&mut follow, FocusEffect::Moves),
            Look::Bring,
            "at once"
        );
        assert_eq!(hears(&mut follow, &frame()), Look::Show, "or if not then");
        assert_eq!(gives(&mut follow, FocusEffect::Lends), Look::No);
        assert_eq!(hears(&mut follow, &frame()), Look::No, "a menu has it");
        assert_eq!(gives(&mut follow, FocusEffect::GivesBack), Look::Note);
        assert_eq!(hears(&mut follow, &frame()), Look::No, "and gave it back");
        assert_eq!(gives(&mut follow, FocusEffect::MayMove), Look::No);
        assert_eq!(hears(&mut follow, &press), Look::Note);
        assert_eq!(
            hears(&mut follow, &frame()),
            Look::No,
            "it is under the pointer"
        );
        let _ = follow.operated(&mut FocusProbe::default(), Rectangle::default());
        assert_eq!(hears(&mut follow, &frame()), Look::No, "it only asked");
        // Looking for a reason of its own takes no move from what is to be shown
        assert_eq!(follow.now(), Look::Note);
        assert_eq!(gives(&mut follow, FocusEffect::MayMove), Look::No);
        assert_eq!(follow.now(), Look::Show);
        assert_eq!(
            hears(&mut follow, &frame()),
            Look::No,
            "it is shown already"
        );
    }

    /// A caret that moved is brought into view, whoever had the focus before, whatever moved
    /// it, and once. Where the text is laid out anew that is in the next frame
    #[test]
    fn a_view_follows_a_caret_that_moved() {
        use cosmic::iced::advanced::input_method;
        let frame = Event::Window(window::Event::RedrawRequested(std::time::Instant::now()));
        let given = Event::InputMethod(input_method::Event::Commit("elm".into()));
        for is_laid_out_anew in [false, true] {
            let mut follow = Follow::default();
            let mut sent: Vec<()> = Vec::new();
            let mut shell = Shell::new(&mut sent);
            follow.hears();
            caret_moved();
            if is_laid_out_anew {
                shell.invalidate_layout();
            }
            let mut looks = vec![follow.heard(&given, &mut shell)];
            for _ in 0..2 {
                follow.hears();
                looks.push(follow.heard(&frame, &mut Shell::new(&mut Vec::<()>::new())));
            }
            let expected = match is_laid_out_anew {
                true => [Look::No, Look::Bring, Look::No],
                false => [Look::Bring, Look::No, Look::No],
            };
            assert_eq!(looks, expected);
        }
    }

    /// What is in the scroller moved the focus itself, in a frame: it is shown. Where it
    /// asked for a new layout too, it is shown in the next frame, which is asked for
    #[test]
    fn a_view_follows_what_moves_the_focus_in_it_once_the_layout_is_true() {
        let frame = Event::Window(window::Event::RedrawRequested(std::time::Instant::now()));
        let key = crate::window::fixture::key_down(keyboard::key::Named::End);
        for (event, moves_it) in [(&frame, true), (&key, false)] {
            for is_laid_out_anew in [false, true] {
                let mut follow = Follow::default();
                let mut sent: Vec<()> = Vec::new();
                let mut shell = Shell::new(&mut sent);
                follow.hears();
                if moves_it {
                    count_a_move();
                }
                if is_laid_out_anew {
                    shell.invalidate_layout();
                }
                let first = follow.heard(event, &mut shell);
                follow.hears();
                let next = follow.heard(&frame, &mut Shell::new(&mut Vec::<()>::new()));
                let looks = [first, next];
                if is_laid_out_anew {
                    assert_eq!(looks, [Look::No, Look::Show]);
                    assert_eq!(shell.redraw_request(), window::RedrawRequest::NextFrame);
                } else {
                    assert_eq!(looks, [Look::Show, Look::No]);
                }
            }
        }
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
