// SPDX-License-Identifier: GPL-3.0-only

//! What a press of a control is: said once, for every control that is pressed
//! (the [`switch`](crate::switch), and [`Pressable`](crate::pressable), which
//! is every button).
//!
//! A person presses a control with the mouse, with a finger, with a key while
//! the control has the keyboard's focus, or through assistive technology.
//! [`Press`] takes the window's events one by one ([`hear`](Press::hear)) and
//! says of each whether the control *acts* now. What acting means, and what
//! the control looks like meanwhile, is the control's own.
//!
//! # What it does
//!
//! | What happens | Enabled | Disabled |
//! |---|---|---|
//! | the left button or a finger goes down on it | an earlier press by the same pointer is over and a new one has begun, taken; the keyboard's focus is dropped | the focus is dropped |
//! | the same, anywhere else | an earlier press by the same pointer is over; the keyboard's focus is dropped | the focus is dropped |
//! | the same, on it or elsewhere, while another pointer's press stands | that press is left as it is and none begins; the keyboard's focus is dropped | |
//! | what began the press comes up: the button, or that finger | if the pointer is still over it: it acts, and the event is taken. The press is over either way | nothing |
//! | that finger is lost, or the pointer leaves the window | the press is over, and it does not act | nothing |
//! | Space or Enter, with the focus and no modifier | it acts, and the key is taken; a repeat is taken and does nothing | the key is taken, and it does not act |
//! | Tab and the other focus operations | a stop | a stop only while it has the focus |
//! | an accessibility Click for its own `Id` | it acts, and the event is taken | nothing |
//! | the window itself loses the keyboard, or has it back | the outline goes, or is back ([`TargetState`]) | the same |
//! | any of these, already taken by another widget | it does not act, and no press begins; an earlier press still ends, and the focus is still dropped | the focus is still dropped |
//!
//! Why some of these are as they are:
//!
//! - *A release counts only where the press began.* Otherwise a drag that
//!   happens to end over a control would press it. A finger that comes down
//!   on a control and then scrolls the page never comes up as far as the
//!   control is told: the scrolling region says the finger is lost. If that
//!   did not end the press, the next drag to end here would press it.
//! - *A press is ended by what began it, and by nothing else's press*
//!   ([`Pointer`]). The mouse is one pointer and each finger is another. A
//!   second finger may come down and be lifted while the first holds the
//!   control, and the first one's lift still counts.
//! - *A new press by the same pointer ends the earlier one.* A release can be
//!   kept from the control altogether, by a widget that lies over it and
//!   takes it. But a pointer that goes down again has come up.
//! - *A repeat is taken.* A key held down is this control's key until it is
//!   let go. If the repeats were passed on, the application would hear a
//!   Space nobody meant for it.
//! - *A control that is disabled while it has the focus keeps it*, and is a
//!   stop until the focus leaves. Its own act is the usual reason that it is
//!   disabled (a Reset with nothing more to reset), and a person who works
//!   by the keyboard is not to lose their place for it: Tab goes on from
//!   there. The key that pressed it may still be held down, so Space and
//!   Enter are its own as long as it has the focus.
//! - *A control that is disabled forgets its press* ([`let_go`](Press::let_go)),
//!   which would count when it is enabled again.
//!
//! It asks for no frame: each control does, when what it shows is no longer
//! what it showed.

use cosmic::iced::advanced::widget::operation::Focusable as _;
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::{Event, Rectangle, mouse, touch};

use crate::keyboard_target::{self, Activation, TargetState};

/// What a control remembers of being pressed, from one view to the next
#[derive(Default)]
pub(crate) struct Press {
    /// What went down on it and is not up
    pointer: Option<Pointer>,
    /// The keyboard's focus, and whether it shows
    focus: TargetState,
}

/// What came of an event a control has heard
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// It is not the control's, and goes on to other widgets
    Passed,
    /// A press by a pointer has begun on the control, which takes it
    Began,
    /// It is the control's, which takes it and does nothing
    Taken,
    /// It is the control's, which takes it and acts
    Acted,
}

impl Press {
    /// Hears `event`, any event, for the control `id` whose box is `bounds`.
    /// It is `free` while no other widget has taken it. What a taken event
    /// says of the pointer and the window is as true as ever, so it is to be
    /// heard too
    pub(crate) fn hear(
        &mut self,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        enabled: bool,
        free: bool,
        id: &Id,
    ) -> Heard {
        self.focus.hear(event);
        if !enabled {
            self.let_go();
        }
        let over = cursor.is_over(bounds);
        if let Some(pointer) = Pointer::down(event) {
            self.focus.unfocus();
            if enabled && self.pointer.is_none_or(|earlier| earlier == pointer) {
                self.pointer = (over && free).then_some(pointer);
                if self.is_down() {
                    return Heard::Began;
                }
            }
        } else if let Some(pointer) = self.pointer
            && Pointer::up(event) == Some(pointer)
        {
            self.pointer = None;
            if over && free {
                return Heard::Acted;
            }
        } else if self.pointer.is_some_and(|pointer| pointer.is_lost(event)) {
            self.pointer = None;
        } else if let Some(key) = keyboard_target::activation(event)
            && self.focus.is_focused()
            && free
        {
            return match key {
                Activation::Pressed if enabled => Heard::Acted,
                Activation::Pressed | Activation::Held => Heard::Taken,
            };
        } else if enabled && free && is_click_for(id, event) {
            return Heard::Acted;
        }
        Heard::Passed
    }

    /// Whether a press began on the control and is not over, wherever the
    /// pointer is now. A key is over as it goes down, and is never this
    pub(crate) fn is_down(&self) -> bool {
        self.pointer.is_some()
    }

    /// Hands `operation` the keyboard's focus of the control `id`, whose box
    /// is `bounds`, where the control is a `stop`: while it is enabled, or
    /// has the focus already
    pub(crate) fn operate(
        &mut self,
        stop: bool,
        id: &Id,
        bounds: Rectangle,
        operation: &mut dyn Operation,
    ) {
        if stop || self.focus.is_focused() {
            operation.focusable(Some(id), bounds, &mut self.focus);
        }
    }

    /// Whether the keyboard's outline is drawn
    pub(crate) fn outlined(&self) -> bool {
        self.focus.shows()
    }

    /// Whether a frame is owed for the outline, which came or went since this
    /// was last asked
    pub(crate) fn outline_changed(&mut self) -> bool {
        self.focus.take_redraw()
    }

    /// The control is disabled: no press stands on it, now or when it is
    /// enabled again. For its `diff` too, since it can be disabled and
    /// enabled again with no event between
    pub(crate) fn let_go(&mut self) {
        self.pointer = None;
    }
}

/// What presses a control by touching it: the mouse, or one finger.
///
/// A press is ended by what began it, and by nothing else's press. A new
/// press by the same pointer ends the earlier one and may begin a new one; a
/// press by another pointer, wherever it is, leaves the earlier press as it
/// is and begins none of its own while that one stands
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pointer {
    /// The mouse's left button
    Mouse,
    Finger(touch::Finger),
}

impl Pointer {
    /// The pointer that goes down in `event`, wherever it is
    fn down(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerPressed { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// The pointer that comes up in `event`
    fn up(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerLifted { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// Whether `event` says this pointer is gone without coming up
    fn is_lost(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => true,
            Event::Touch(touch::Event::FingerLost { id, .. }) => self == Self::Finger(*id),
            _ => false,
        }
    }
}

/// Whether `event` is assistive technology's click on the control `id`.
/// Every widget of the window hears it, and the one it names answers
#[cfg(feature = "a11y")]
fn is_click_for(id: &Id, event: &Event) -> bool {
    matches!(event, Event::A11y(named, request) if named == id
        && request.action == iced_accessibility::accesskit::Action::Click)
}

/// Without the feature the toolkit sends no such event
#[cfg(not(feature = "a11y"))]
fn is_click_for(_: &Id, _: &Event) -> bool {
    false
}
