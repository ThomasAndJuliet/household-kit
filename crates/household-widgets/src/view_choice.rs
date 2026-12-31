// SPDX-License-Identifier: GPL-3.0-only

//! The choices of a control that has one value of several: a
//! [`Dropdown`](super::Dropdown), [`Segments`](super::Segments). An application
//! says each with the value it stands for ([`Choice`]), and says which is chosen
//! by its value too. No place in a list is counted, so none can be wrong after
//! the list has changed.

use super::{Mistake, Reason};
use cosmic::widget::icon;
use std::fmt;
use std::rc::Rc;

/// One of the values that a control can have, and the words a person reads for
/// it.
///
/// ```
/// use household_widgets::view::{Choice, Dropdown, IntoPart, Part};
///
/// #[derive(Clone, PartialEq)]
/// enum Paper {
///     Plain,
///     Lined,
///     Squared,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Paper(Paper),
/// }
///
/// fn paper<'a>(chosen: &Paper, squared_is_left: bool) -> Part<'a, Message> {
///     let none_is_left = (!squared_is_left).then_some("None is left");
///     let papers = [
///         Choice::new(Paper::Plain, "Plain"),
///         Choice::new(Paper::Lined, "Lined"),
///         Choice::new(Paper::Squared, "Squared").disabled(none_is_left),
///     ];
///     Dropdown::new(papers, chosen, Message::Paper).called("Paper")
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Choice<T> {
    value: T,
    words: String,
    description: Option<String>,
    icon: Option<icon::Handle>,
    reason: Reason,
}

impl<T> Choice<T> {
    /// The choice of `value`, which reads `words`.
    pub fn new(value: T, words: impl Into<String>) -> Self {
        Self {
            value,
            words: words.into(),
            description: None,
            icon: None,
            reason: Reason::default(),
        }
    }

    /// With `description` under its words, where the control shows one
    /// ([`Radio`](super::Radio)). An empty description is none.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        let description = description.into();
        self.description = (!description.is_empty()).then_some(description);
        self
    }

    /// With `icon` before its words, where the control shows one
    /// ([`Dropdown`](super::Dropdown) and [`Segments`](super::Segments);
    /// [`Radio`](super::Radio) shows no icon).
    pub fn icon(mut self, icon: impl Into<icon::Handle>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// It cannot be chosen now, for `reason`, which it says to a person who comes
    /// to it. The reason is as an [`ActionButton`](super::ActionButton)'s
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }
}

/// A choice as its control holds it: with the message for its value in place of
/// the value.
#[derive(Clone, Debug)]
pub(crate) struct Offer<Message> {
    pub(crate) words: String,
    pub(crate) description: Option<String>,
    pub(crate) icon: Option<icon::Handle>,
    /// Why it cannot be chosen, where it cannot
    pub(crate) reason: Reason,
    pub(crate) message: Message,
}

/// The choices of a control, which of them is chosen, and what is wrong with
/// them.
#[derive(Clone, Debug)]
pub(crate) struct Offers<'a, Message> {
    pub(crate) all: Vec<Offer<Message>>,
    /// Where the chosen one is: the first of its value. None is where the
    /// application says so, and where no choice has the value it gives.
    pub(crate) chosen: Option<usize>,
    pub(crate) wrong: Wrong<'a>,
}

impl<'a, Message> Offers<'a, Message> {
    /// `choices`, of which the one of the value `chosen` is chosen, and `message`
    /// makes the message for a value.
    pub(crate) fn new<T: Clone + PartialEq + 'a>(
        choices: impl IntoIterator<Item = Choice<T>>,
        chosen: Option<&T>,
        message: impl Fn(T) -> Message,
    ) -> Self {
        let (values, all): (Vec<T>, Vec<_>) = choices
            .into_iter()
            .map(|choice| {
                let message = message(choice.value.clone());
                let offer = Offer {
                    words: choice.words,
                    description: choice.description,
                    icon: choice.icon,
                    reason: choice.reason,
                    message,
                };
                (choice.value, offer)
            })
            .unzip();
        let at = chosen.and_then(|chosen| values.iter().position(|value| value == chosen));
        let is_missing = chosen.is_some() && at.is_none();
        let of_each: Vec<Mistake> = (all.iter().enumerate())
            .flat_map(|(at, offer)| {
                let has_words = !offer.words.trim().is_empty();
                let wordless = (!has_words).then_some(Mistake::ChoiceWithNoWords { at });
                wordless.into_iter().chain(offer.reason.mistake())
            })
            .collect();
        Self {
            all,
            chosen: at,
            wrong: Wrong(Rc::new(move || {
                let mut mistakes = mistakes(&values, is_missing);
                mistakes.extend(&of_each);
                mistakes
            })),
        }
    }
}

/// What finds the mistakes in the choices. Each is compared with each, which is
/// more than a view does for a long list, so it is asked by the check of a view
/// alone ([`Leaf::mistakes`](super::Leaf::mistakes)).
#[derive(Clone)]
pub(crate) struct Wrong<'a>(Rc<dyn Fn() -> Vec<Mistake> + 'a>);

impl Wrong<'_> {
    pub(crate) fn mistakes(&self) -> Vec<Mistake> {
        (self.0)()
    }
}

impl fmt::Debug for Wrong<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Wrong").finish_non_exhaustive()
    }
}

/// The mistakes in choices of these `values`, where the chosen value is missing
/// among them or is not.
fn mistakes<T: PartialEq>(values: &[T], is_missing: bool) -> Vec<Mistake> {
    let twice = values.iter().enumerate().filter_map(|(second, value)| {
        let first = values.iter().position(|earlier| earlier == value)?;
        (first < second).then_some(Mistake::TwoChoicesOfOneValue { first, second })
    });
    let missing = is_missing.then_some(Mistake::ChosenIsNoChoice);
    missing.into_iter().chain(twice).collect()
}

/// A choice for each of `labels`, whose value is its number: for the tests of a
/// control, to which a value is nothing but a value.
#[cfg(test)]
pub(crate) fn numbered(
    labels: impl IntoIterator<Item = impl Into<String>>,
) -> impl Iterator<Item = Choice<usize>> {
    (labels.into_iter().enumerate()).map(|(at, words)| Choice::new(at, words))
}

#[cfg(test)]
#[path = "view_choice_tests.rs"]
mod tests;
