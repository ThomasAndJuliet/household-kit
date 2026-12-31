// SPDX-License-Identifier: GPL-3.0-only

//! What a press of a control is: said once, for every control that is pressed
//! (the [`switch`](crate::switch), and [`Pressable`](crate::pressable), which
//! is every button). A slider is not pressed but held, by the same mouse or
//! finger ([`Pointer`]).
//!
//! A person presses a control with the mouse, with a finger, with a key while
//! the control has the keyboard's focus, or through assistive technology.
//! [`Press`] takes the window's events one by one ([`hear`](Press::hear)) and
//! says of each whether the control *acts* now. What acting means, and what
//! the control looks like meanwhile, is the control's own.
//!
//! The control tells it what there is to do there ([`Can`]). Most controls
//! can be pressed, and act as the pointer comes up. One that acts at once (a
//! tab, which is gone to as the mouse goes down and can be dragged from
//! there) does by the mouse's going down what it does by a key and by a
//! click of assistive technology. A finger acts on it as it is lifted, as on
//! any other control. One that is only taken hold of (a handle) has
//! done all it does when the press begins. One that can do nothing is disabled.
//!
//! # What it does
//!
//! | What happens | It can act | It acts at once | It can only be taken hold of | Disabled |
//! |---|---|---|---|---|
//! | the left button or a finger goes down on it | an earlier press by the same pointer is over and a new one has begun, taken; the keyboard's focus is dropped | the same, and by the mouse it acts | as where it can act | the focus is dropped |
//! | the same, anywhere else | an earlier press by the same pointer is over; the keyboard's focus is dropped | the same | the same | the focus is dropped |
//! | the same, on it or elsewhere, while another pointer's press stands | that press is left as it is and none begins; the keyboard's focus is dropped | the same, and it does not act | the same | |
//! | what began the press comes up: the button, or that finger | if the pointer is still over it: it acts, and the event is taken. The press is over either way | the same, but by the mouse it does not act, which it did as it went down | the same, but it does not act | nothing |
//! | the finger that began the press is lost | the press is over, and it does not act | the same | the same | nothing |
//! | the mouse leaves the window | a press of the mouse is over, and it does not act; a finger's stands | the same | the same | nothing |
//! | Space or Enter, with the focus and no modifier | it acts, and the key is taken; a repeat is taken and does nothing | the same | the key is passed on, and so is a repeat | the key is taken, and it does not act |
//! | Tab and the other focus operations | a stop | a stop | a stop | a stop only while it has the focus, or where it is said to be one ([`operate`](Press::operate)) |
//! | an accessibility Click for its own `Id` | it acts, and the event is taken | the same | it is passed on | nothing |
//! | the window itself loses the keyboard, or has it back | the outline goes, or is back ([`TargetState`]) | the same | the same | the same |
//! | any of these, already taken by another widget | it does not act, and no press begins; an earlier press still ends, and the focus is still dropped | the same | the same | the focus is still dropped |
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
//!   control, and the first one's lift still counts. So it does where the
//!   mouse leaves the window meanwhile.
//! - *A new press by the same pointer ends the earlier one.* A release can be
//!   kept from the control altogether, by a widget that lies over it and
//!   takes it. But a pointer that goes down again has come up.
//! - *A repeat is taken.* A key held down is this control's key until it is
//!   let go. If the repeats were passed on, the application would hear a
//!   Space nobody meant for it.
//! - *At once is for the mouse.* A finger that goes down on a tab may be about
//!   to scroll what the tab stands in, and going to the tab would be a mistake
//!   then. So it acts as it is lifted over the control, and a finger that was
//!   lost to a scroll does nothing.
//! - *What acts at once, or is only taken hold of, takes the release too.* The
//!   press was its own from beginning to end. So a double click on a tab is two
//!   presses of the tab, and not a double click on the strip it stands in.
//!   A key and a Click have nothing to do on what is only taken hold of, and
//!   the application may have a use for them.
//! - *A control that is disabled while it has the focus keeps it*, and is a
//!   stop until the focus leaves. Its own act is the usual reason that it is
//!   disabled (a Reset with nothing more to reset), and a person who works
//!   by the keyboard is not to lose their place for it: Tab goes on from
//!   there. The key that pressed it may still be held down, so Space and
//!   Enter are its own as long as it has the focus.
//! - *A disabled control without the focus is handed to no focus operation*,
//!   so one that looks for it by its `Id` does not find it either. The
//!   exception is a control that a person comes to by the arrows, among others
//!   of its kind, and that says there why it cannot be had: a menu's row, a
//!   choice. It is a stop always, and with the focus it takes Space and Enter
//!   and does nothing, as any disabled control does.
//! - *A control that is disabled forgets its press* ([`let_go`](Press::let_go)),
//!   which would count when it is enabled again.
//!
//! It asks for no frame: each control does, when what it shows is no longer
//! what it showed.

use cosmic::iced::advanced::widget::operation::Focusable as _;
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::{Event, Rectangle, keyboard, mouse, touch};

use crate::keyboard_target::{self, Activation, TargetState};

/// How a modified click on a list row changes the selection: Ctrl+click
/// toggles that row, and Shift+click selects a range up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowSelect {
    /// Ctrl+click: add or remove this row from the selection.
    Toggle,
    /// Shift+click: select the range from the anchor row to this one.
    Range,
}

/// What a control remembers of being pressed, from one view to the next
#[derive(Default)]
pub(crate) struct Press {
    /// What went down on it and is not up
    pointer: Option<Pointer>,
    /// Whether the current press began with Ctrl or Shift held
    selected: Option<RowSelect>,
    /// The keyboard's focus, and whether it shows
    focus: TargetState,
}

/// What a control hands every operation ([`Operation::custom`]), with its box,
/// whether it can be used or not: that there is a control here. A press round it
/// asks, as a control that is disabled takes no event, and a press on it is all the
/// same not meant for what is round it ([`crate::pressable`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IsControl {
    Works,
    Disabled,
}

impl IsControl {
    /// A control that works, or does not
    pub(crate) fn that(works: bool) -> Self {
        match works {
            true => Self::Works,
            false => Self::Disabled,
        }
    }
}

/// What there is to do with a control
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Can {
    /// Nothing: it is disabled
    Nothing,
    /// The pointer can take hold of it, and that is all
    TakeHold,
    /// It can be pressed, and acts as the pointer comes up on it
    Act,
    /// It can be pressed, and acts as the mouse goes down on it, or as a finger
    /// is lifted over it
    ActAtOnce,
}

impl Can {
    /// Whether it acts at all: by the pointer, by a key, and by a click of
    /// assistive technology
    pub(crate) fn acts(self) -> bool {
        matches!(self, Self::Act | Self::ActAtOnce)
    }
}

/// What came of an event a control has heard
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// It is not the control's, and goes on to other widgets
    Passed,
    /// A press by a pointer has begun on the control, which takes it and does
    /// not act yet
    Began,
    /// It is the control's, which takes it and does nothing
    Taken,
    /// It is the control's, which takes it and acts
    Acted,
    /// A pointer press with Ctrl or Shift completed on the control
    Selected(RowSelect),
}

/// Which selection modifier `modifiers` asks for, if any (Shift wins over Ctrl
/// when both are held, and Alt or Logo cancels selection).
fn row_select(modifiers: keyboard::Modifiers) -> Option<RowSelect> {
    if modifiers.alt() || modifiers.logo() {
        return None;
    }
    if modifiers.shift() {
        Some(RowSelect::Range)
    } else if modifiers.control() {
        Some(RowSelect::Toggle)
    } else {
        None
    }
}

impl Press {
    /// Hears `event`, any event, for the control `id` whose box is `bounds`,
    /// where `can` says what there is to do with it.
    /// It is `free` while no other widget has taken it. What a taken event
    /// says of the pointer and the window is as true as ever, so it is to be
    /// heard too
    pub(crate) fn hear(
        &mut self,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        can: Can,
        free: bool,
        id: &Id,
    ) -> Heard {
        self.hear_with_select(event, bounds, cursor, can, false, free, id)
    }

    /// As [`hear`](Self::hear), also turning a Ctrl+click or Shift+click into
    /// [`Heard::Selected`] while `can_select` is true (even when `can` is
    /// [`Can::Nothing`], as on a read-only row that still participates in
    /// multi-selection).
    #[expect(clippy::too_many_arguments, reason = "extends hear with can_select")]
    pub(crate) fn hear_with_select(
        &mut self,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        can: Can,
        can_select: bool,
        free: bool,
        id: &Id,
    ) -> Heard {
        self.focus.hear(event);
        if can == Can::Nothing && !can_select {
            self.let_go();
        }
        let over = cursor.is_over(bounds);
        if let Some(pointer) = Pointer::down(event) {
            self.focus.unfocus();
            let select = can_select
                .then(|| row_select(crate::window::modifiers()))
                .flatten();
            let allowed = select.is_some() || can != Can::Nothing;
            if allowed && self.pointer.is_none_or(|earlier| earlier == pointer) {
                self.pointer = (over && free).then_some(pointer);
                if self.is_down() {
                    self.selected = select;
                    return match (select, can, pointer) {
                        (None, Can::ActAtOnce, Pointer::Mouse) => Heard::Acted,
                        _ => Heard::Began,
                    };
                }
            }
        } else if let Some(pointer) = self.pointer
            && Pointer::up(event) == Some(pointer)
        {
            let selected = self.selected.take();
            self.pointer = None;
            if over && free {
                if let Some(select) = selected {
                    return Heard::Selected(select);
                }
                return match (can, pointer) {
                    (Can::Act, _) | (Can::ActAtOnce, Pointer::Finger(_)) => Heard::Acted,
                    (Can::ActAtOnce, Pointer::Mouse) | (Can::TakeHold | Can::Nothing, _) => {
                        Heard::Taken
                    }
                };
            }
        } else if self.pointer.is_some_and(|pointer| pointer.is_lost(event)) {
            self.let_go();
        } else if let Some(key) = keyboard_target::activation(event)
            && self.focus.is_focused()
            && free
        {
            return match (can, key) {
                (Can::Act | Can::ActAtOnce, Activation::Pressed) => Heard::Acted,
                (Can::Act | Can::ActAtOnce, Activation::Held) | (Can::Nothing, _) => Heard::Taken,
                (Can::TakeHold, _) => Heard::Passed,
            };
        } else if can.acts() && free && is_click_for(id, event) {
            return Heard::Acted;
        }
        Heard::Passed
    }

    /// Whether a press began on the control and is not over, wherever the
    /// pointer is now. A key is over as it goes down, and is never this
    pub(crate) fn is_down(&self) -> bool {
        self.pointer.is_some()
    }

    /// Whether that press is the mouse's, which can drag the control from
    /// there. A finger that moves on it scrolls what it stands in
    pub(crate) fn is_held(&self) -> bool {
        self.pointer == Some(Pointer::Mouse)
    }

    /// Tells `operation` that the control `id` is here, as `is` says, in the box
    /// `bounds`, and hands it the control's keyboard focus where the control is a
    /// `stop`: while it is enabled, or is one that is a stop always; or where it has
    /// the focus already
    pub(crate) fn operate(
        &mut self,
        mut is: IsControl,
        stop: bool,
        id: &Id,
        bounds: Rectangle,
        operation: &mut dyn Operation,
    ) {
        operation.custom(Some(id), bounds, &mut is);
        if stop || self.focus.is_focused() {
            operation.focusable(Some(id), bounds, &mut self.focus);
        }
    }

    /// Whether the control has the keyboard's focus, shown or not
    pub(crate) fn has_focus(&self) -> bool {
        self.focus.is_focused()
    }

    /// The control has the keyboard's focus from now on. What had it is to lose
    /// it: this is for what holds several controls and passes it on among them
    pub(crate) fn take_focus(&mut self) {
        self.focus.focus();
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
        self.selected = None;
    }
}

/// What presses a control by touching it: the mouse, or one finger.
///
/// A press is ended by what began it, and by nothing else's press. A new
/// press by the same pointer ends the earlier one and may begin a new one; a
/// press by another pointer, wherever it is, leaves the earlier press as it
/// is and begins none of its own while that one stands
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pointer {
    /// The mouse's left button
    Mouse,
    Finger(touch::Finger),
}

impl Pointer {
    /// The pointer that goes down in `event`, wherever it is
    pub(crate) fn down(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerPressed { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// The pointer that comes up in `event`
    pub(crate) fn up(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerLifted { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// Whether `event` says this pointer is gone without coming up
    pub(crate) fn is_lost(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => self == Self::Mouse,
            Event::Touch(touch::Event::FingerLost { id, .. }) => self == Self::Finger(*id),
            _ => false,
        }
    }

    /// Whether this pointer moves in `event`
    pub(crate) fn moves(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => self == Self::Mouse,
            Event::Touch(touch::Event::FingerMoved { id, .. }) => self == Self::Finger(*id),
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
