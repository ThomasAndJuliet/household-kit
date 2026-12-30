// SPDX-License-Identifier: GPL-3.0-only

//! The press round a whole part: a row of a list, a heading that folds, a button
//! that holds more than a label.
//!
//! [`Pressable`] takes a finished element, in which nothing can be chosen any more.
//! What is made here is pressed as any button is, and is a frame to the engine
//! ([`decorated`]): the part in it is measured in the room that the kind's inset
//! leaves, and has the stage, the squeezing and the growing that it would have in a
//! [`frame`](super::frame) of that kind.
//!
//! **A control in the part is not the press's.** It hears an event first, and a press
//! on one that is disabled does nothing. The keyboard comes to the whole, and then to
//! each control in it.

use super::part::decorated;
use super::{Kind, Part, Reason, TipText, unnamed};
use crate::pressable::{Paint, Pressable, Said, Standing, State};
use cosmic::{Element, Theme};
use std::rc::Rc;

/// Shared, as the engine may build the part more than once
type Look<'a> = Rc<dyn Fn(State, &Theme) -> Paint + 'a>;

/// What a press of a part does, and how the part is drawn and told of
#[derive(Clone)]
pub(crate) struct Pressed<'a, M> {
    name: String,
    message: M,
    reason: Reason,
    standing: Standing,
    look: Look<'a>,
}

impl<'a, M> Pressed<'a, M> {
    /// A press that sends `message`, of what is called `name` and is drawn by
    /// `look`. The words in the part are not told to assistive technology beside the
    /// name, so the name says all of them that matter
    pub(crate) fn new(
        name: impl Into<String>,
        message: M,
        look: impl Fn(State, &Theme) -> Paint + 'a,
    ) -> Self {
        Self {
            name: name.into(),
            message,
            reason: Reason::default(),
            standing: Standing::Plain,
            look: Rc::new(look),
        }
    }

    /// It cannot be pressed now, for `reason`, which its tip says, as an
    /// [`ActionButton`](super::ActionButton)'s does. The controls in it can be used
    /// all the same
    pub(crate) fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// What it is among others: chosen, current, or open with what it shows
    pub(crate) fn standing(mut self, standing: Standing) -> Self {
        self.standing = standing;
        self
    }
}

/// `part` in `kind`'s inset, pressed as a whole
pub(crate) fn pressed<'a, M: Clone + 'a>(
    part: impl Into<Part<'a, M>>,
    kind: Kind,
    press: Pressed<'a, M>,
) -> Part<'a, M> {
    let reason = press.reason.clone();
    let mistake = unnamed(Some(&press.name)).pop().or(reason.mistake());
    let decorate = move |content: Element<'a, M>| {
        let press = press.clone();
        let look = press.look;
        Pressable::new(content, move |state, theme| look(state, theme))
            .on_press_maybe((!press.reason.disables()).then_some(press.message))
            .said(Said {
                name: Some(press.name),
                standing: press.standing,
                reason: press.reason.words().map(str::to_owned),
                ..Said::default()
            })
            .into()
    };
    decorated(kind, part.into(), decorate)
        .telling(move |said| {
            let said = said.as_ref().and_then(TipText::words);
            Some(TipText::lines([said, reason.words()]))
        })
        .mistaken(mistake)
}

#[cfg(test)]
#[path = "view_pressed_tests.rs"]
mod tests;
