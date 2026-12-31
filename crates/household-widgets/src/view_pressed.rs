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

use super::part::{announced, decorated, decorated_row_stop, decorated_sized};
use super::{Kind, Part, Reason, RowSelect, TipText, unnamed};
use crate::pressable::{Paint, Pressable, RevealOnRow, Said, Standing, State};
use cosmic::iced::Padding;
use cosmic::{Element, Theme};
use std::rc::Rc;

/// Shared, as the engine may build the part more than once
type Look<'a> = Rc<dyn Fn(State, &Theme) -> Paint + 'a>;
type Select<'a, M> = Rc<dyn Fn(RowSelect) -> M + 'a>;

/// What a press of a part does, and how the part is drawn and told of
#[derive(Clone)]
pub(crate) struct Pressed<'a, M> {
    name: String,
    message: Option<M>,
    on_select: Option<Select<'a, M>>,
    reason: Reason,
    standing: Standing,
    reveals: bool,
    row_stop: bool,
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
            message: Some(message),
            on_select: None,
            reason: Reason::default(),
            standing: Standing::Plain,
            reveals: false,
            row_stop: false,
            look: Rc::new(look),
        }
    }

    /// A passive row shell that does not activate on plain click, still takes
    /// Ctrl/Shift selection when [`selects`](Self::selects) is set, and
    /// reveals [`reveal_on_row`] children on hover or focus inside it.
    pub(crate) fn passive(
        name: impl Into<String>,
        look: impl Fn(State, &Theme) -> Paint + 'a,
    ) -> Self {
        Self {
            name: name.into(),
            message: None,
            on_select: None,
            reason: Reason::default(),
            standing: Standing::Plain,
            reveals: false,
            row_stop: false,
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

    /// Takes Ctrl+click ([`RowSelect::Toggle`]) and Shift+click
    /// ([`RowSelect::Range`]) on this box.
    pub(crate) fn selects(mut self, on_select: impl Fn(RowSelect) -> M + 'a) -> Self {
        self.on_select = Some(Rc::new(on_select));
        self
    }

    /// Reveals [`reveal_on_row`] children while hovered or while keyboard
    /// focus is on this box or any control inside it.
    pub(crate) fn reveals(mut self) -> Self {
        self.reveals = true;
        self
    }

    /// Marks this as the primary focus stop of a row inside a `.one_stop()`
    /// list, so it becomes `always_a_stop` when built inside one (including
    /// when disabled or passive) without affecting controls inside it.
    pub(crate) fn row_stop(mut self) -> Self {
        self.row_stop = true;
        self
    }
}

/// `part` in `kind`'s inset, pressed as a whole
pub(crate) fn pressed<'a, M: Clone + 'a>(
    part: impl Into<Part<'a, M>>,
    kind: Kind,
    press: Pressed<'a, M>,
) -> Part<'a, M> {
    let is_row_stop = press.row_stop;
    finish_pressed(part.into(), press, move |inner, build| {
        if is_row_stop {
            decorated_row_stop(kind, inner, build)
        } else {
            decorated(kind, inner, move |content| build(content, false))
        }
    })
}

/// `part` in `padding` and optional `least_height`, pressed as a whole (for
/// controls such as compact [`InformationButton`](super::InformationButton)).
pub(crate) fn pressed_sized<'a, M: Clone + 'a>(
    part: impl Into<Part<'a, M>>,
    padding: Padding,
    least_height: Option<f32>,
    press: Pressed<'a, M>,
) -> Part<'a, M> {
    finish_pressed(part.into(), press, move |inner, build| {
        decorated_sized(padding, least_height, inner, move |content| {
            build(content, false)
        })
    })
}

fn finish_pressed<'a, M: Clone + 'a>(
    part: Part<'a, M>,
    press: Pressed<'a, M>,
    wrap: impl FnOnce(
        Part<'a, M>,
        Box<dyn Fn(Element<'a, M>, bool) -> Element<'a, M> + 'a>,
    ) -> Part<'a, M>,
) -> Part<'a, M> {
    let reason = press.reason.clone();
    let mistake = unnamed(Some(&press.name)).pop().or(reason.mistake());
    let build: Box<dyn Fn(Element<'a, M>, bool) -> Element<'a, M> + 'a> =
        Box::new(move |content: Element<'a, M>, always_stop: bool| {
            let press = press.clone();
            let look = press.look;
            let disabled = press.reason.disables();
            let on_select = press
                .on_select
                .filter(|_| !disabled)
                .map(|f| -> Box<dyn Fn(RowSelect) -> M + 'a> { Box::new(move |s| f(s)) });
            let mut widget = Pressable::new(content, move |state, theme| look(state, theme))
                .on_select_maybe(on_select)
                .said(Said {
                    name: Some(press.name),
                    standing: press.standing,
                    reason: press.reason.words().map(str::to_owned),
                    ..Said::default()
                });
            match press.message {
                Some(message) => {
                    widget = widget.on_press_maybe((!disabled).then_some(message));
                }
                None => {
                    widget = widget.passive(disabled);
                }
            }
            if press.reveals {
                widget = widget.reveals();
            }
            if always_stop {
                widget = widget.always_a_stop();
            }
            widget.into()
        });
    wrap(part, build)
        .telling(move |said| {
            let said = said.as_ref().and_then(TipText::words);
            Some(TipText::lines([said, reason.words()]))
        })
        .mistaken(mistake)
}

/// Keeps `part`'s layout room and keyboard Tab stop, while drawing and
/// accepting input only when `always_shown` is true or the enclosing row
/// ([`Pressed::reveals`]) is hovered or holds keyboard focus.
pub(crate) fn reveal_on_row<'a, M: 'a>(
    part: impl Into<Part<'a, M>>,
    always_shown: bool,
) -> Part<'a, M> {
    announced(part.into(), move |content| {
        Element::new(RevealOnRow::new(content, always_shown))
    })
}

#[cfg(test)]
#[path = "view_pressed_tests.rs"]
mod tests;
