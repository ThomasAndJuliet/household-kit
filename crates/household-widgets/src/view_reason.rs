// SPDX-License-Identifier: GPL-3.0-only

//! Why something cannot be used now, or that nothing is in the way: the one
//! statement of it, for every control, for a [`Choice`](super::Choice) and for a
//! row of a menu.

use super::Mistake;
use std::borrow::Cow;
use std::rc::Rc;

/// What `.disabled(reason)` is given: why a control cannot be used now, or that
/// nothing is in the way.
///
/// It is made from a text (`&str`, `String`, `Cow<str>`) or from an `Option` of
/// one. **`None` is the only word for "nothing is in the way".** Any text
/// disables the control, also one with nothing in it, as an answer from a server
/// or a missing translation may be: what the application refused is never sent
/// because a text was empty. Such a control says nothing of why, which is a
/// mistake that a test of the view sees ([`Mistake::DisabledWithNoReason`]).
///
/// ```
/// use household_widgets::view::Reason;
///
/// assert!(!Reason::from(None::<&str>).disables());
/// assert!(Reason::from("Nothing is selected").disables());
/// assert!(Reason::from("").disables());
/// assert_eq!(Reason::from(" ").words(), None);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Reason(Option<Rc<str>>);

impl Reason {
    /// Whether the control cannot be used.
    pub fn disables(&self) -> bool {
        self.0.is_some()
    }

    /// Why, in words to show. There are none where nothing is in the way, and
    /// none where a text was given that has nothing in it.
    pub fn words(&self) -> Option<&str> {
        self.0.as_deref().filter(|words| !words.trim().is_empty())
    }

    /// What is wrong with it: that it disables, and does not say why.
    pub(crate) fn mistake(&self) -> Option<Mistake> {
        let says_nothing = self.disables() && self.words().is_none();
        says_nothing.then_some(Mistake::DisabledWithNoReason)
    }
}

impl From<&str> for Reason {
    fn from(words: &str) -> Self {
        Self(Some(Rc::from(words)))
    }
}

impl From<String> for Reason {
    fn from(words: String) -> Self {
        Self(Some(Rc::from(words)))
    }
}

impl From<Cow<'_, str>> for Reason {
    fn from(words: Cow<'_, str>) -> Self {
        Self(Some(Rc::from(words)))
    }
}

impl<T: Into<Reason>> From<Option<T>> for Reason {
    fn from(words: Option<T>) -> Self {
        words.map_or(Self(None), Into::into)
    }
}

impl From<Reason> for Option<String> {
    /// As a row of a menu keeps it: a text wherever it disables.
    fn from(reason: Reason) -> Self {
        reason.0.map(|words| str::to_owned(&words))
    }
}

#[cfg(test)]
#[path = "view_reason_tests.rs"]
mod tests;
