// SPDX-License-Identifier: GPL-3.0-only

//! The segmented control as a part of a view: the kit's own
//! (`crate::segmented_control`), as it is.

use super::{Beside, Leaf, Mistake, TipText, Unmeasured, Value, unnamed};
use crate::layout::Level;
use crate::segmented_control::{self, Choice};
use cosmic::Element;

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
    /// Why nothing can be chosen now, where nothing can. It changes no size
    reason: Unmeasured<Option<String>>,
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
            reason: Unmeasured(None),
        }
    }

    /// Nothing can be chosen now, for `reason`, which the tip of the whole says,
    /// after what the view says of it. The reason is as an
    /// [`ActionButton`](super::ActionButton)'s
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)).
    pub fn disabled(mut self, reason: impl Into<TipText>) -> Self {
        self.reason = Unmeasured(reason.into().words().map(str::to_owned));
        self
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Segments<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        let reason = self.reason.0.as_deref();
        let choices = (self.labels.iter().zip(&self.messages.0)).map(|(label, message)| Choice {
            label: label.clone(),
            icon: None,
            message: reason.is_none().then(|| message.clone()),
            tip: None,
        });
        segmented_control::view_beside(
            choices.collect(),
            self.selected.0,
            None,
            false,
            beside.name(),
            beside.unsaid(reason),
        )
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        let said = said.as_ref().and_then(TipText::words);
        Some(TipText::lines([said, self.reason.0.as_deref()]))
    }

    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        unnamed(beside.name().as_deref())
    }
}

#[cfg(test)]
#[path = "view_segments_tests.rs"]
mod tests;
