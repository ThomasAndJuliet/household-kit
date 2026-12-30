// SPDX-License-Identifier: GPL-3.0-only

//! The segmented control as a part of a view: the kit's own
//! (`crate::segmented_control`), as it is.

use super::{Leaf, Unmeasured, Value};
use crate::layout::Level;
use crate::segmented_control::{self, Choice};
use cosmic::Element;
use std::rc::Rc;

/// A choice of a few, all of them shown: a bar a toggle high, one segment for
/// each, as wide as the widest needs. It is fixed. For more choices than fit
/// beside a label there is the [`Dropdown`](super::Dropdown).
///
/// **It does not choose by itself.** A press sends the message of its segment,
/// the application takes it, and the next view says `selected` with that one.
///
/// ```
/// use household_widgets::view::{Part, Segments};
///
/// #[derive(Clone)]
/// enum Message {
///     Side(usize),
/// }
///
/// fn side<'a>(chosen: usize) -> Part<'a, Message> {
///     Segments::new(["Left", "Right"], Some(chosen), Message::Side).into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Segments<Message> {
    labels: Vec<String>,
    /// The one that is chosen. A label has the room of both its styles, so it
    /// is no part of the size.
    selected: Unmeasured<Option<usize>>,
    /// One for each label
    messages: Unmeasured<Vec<Message>>,
}

impl<Message> Segments<Message> {
    /// A choice of `labels`, of which `selected` is chosen. `message` makes the
    /// message for the one at an index.
    pub fn new(
        labels: impl IntoIterator<Item = impl Into<String>>,
        selected: Option<usize>,
        message: impl Fn(usize) -> Message,
    ) -> Self {
        let labels: Vec<String> = labels.into_iter().map(Into::into).collect();
        let messages = (0..labels.len()).map(message).collect();
        Self {
            labels,
            selected: Unmeasured(selected),
            messages: Unmeasured(messages),
        }
    }
}

impl<Message: Clone + 'static> Segments<Message> {
    /// The kit's segmented control that this is, `called` something or nothing
    fn bar<'a>(&self, called: Option<Rc<str>>) -> Element<'a, Message> {
        let choices = (self.labels.iter().zip(&self.messages.0)).map(|(label, message)| Choice {
            label: label.clone(),
            icon: None,
            message: Some(message.clone()),
            tip: None,
        });
        segmented_control::view_called(choices.collect(), self.selected.0, None, false, called)
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Segments<Message> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        self.bar(None)
    }

    fn view_called(&self, _: Level, name: Rc<str>) -> Element<'a, Message> {
        self.bar(Some(name))
    }
}

#[cfg(test)]
#[path = "view_segments_tests.rs"]
mod tests;
