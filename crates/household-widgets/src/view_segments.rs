// SPDX-License-Identifier: GPL-3.0-only

//! The segmented control as a part of a view: the kit's own
//! (`crate::segmented_control`), as it is.

use super::choice::{Offer, Offers};
use super::{Beside, Choice, Leaf, Mistake, Reason, TipText, Unmeasured, Value, unnamed};
use crate::layout::Level;
use crate::segmented_control;
use crate::surface::Corners;
use cosmic::Element;
use cosmic::widget::icon;

/// A choice of a few, all of them shown: a bar a toggle high, one segment for
/// each, as wide as the widest needs. It is fixed. For more choices than fit
/// beside a label there is the [`Dropdown`](super::Dropdown).
///
/// **It does not choose by itself.** A press sends the message of its segment,
/// the application takes it, and the next view says `selected` with that one.
///
/// ```
/// use household_widgets::view::{Choice, IntoPart, Part, Segments};
///
/// #[derive(Clone, PartialEq)]
/// enum Side {
///     Left,
///     Right,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Side(Side),
/// }
///
/// fn side<'a>(chosen: &Side) -> Part<'a, Message> {
///     let sides = [Choice::new(Side::Left, "Left"), Choice::new(Side::Right, "Right")];
///     Segments::new(sides, chosen, Message::Side).called("Side of the list")
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Segments<'a, Message> {
    /// The words of each choice, and its icon where it has one
    faces: Vec<(String, Option<icon::Handle>)>,
    /// What else there is of the choices. Which is chosen is no part of the size:
    /// a label has the room of both its styles.
    offers: Unmeasured<Offers<'a, Message>>,
    /// Why nothing can be chosen now, where nothing can. It changes no size
    reason: Unmeasured<Reason>,
}

impl<'a, Message> Segments<'a, Message> {
    /// A choice of `choices`, of which the one of the value `chosen` is chosen, or
    /// none with `None`. `message` makes the message for the value of the one
    /// that is pressed.
    ///
    /// A `chosen` that no choice has shows none chosen, and is a mistake
    /// ([`Mistake::ChosenIsNoChoice`]).
    pub fn new<'c, T: Clone + PartialEq + 'a + 'c>(
        choices: impl IntoIterator<Item = Choice<T>>,
        chosen: impl Into<Option<&'c T>>,
        message: impl Fn(T) -> Message,
    ) -> Self {
        let offers = Offers::new(choices, chosen.into(), message);
        let face = |offer: &Offer<Message>| (offer.words.clone(), offer.icon.clone());
        Self {
            faces: offers.all.iter().map(face).collect(),
            offers: Unmeasured(offers),
            reason: Unmeasured(Reason::default()),
        }
    }

    /// Nothing can be chosen now, for `reason`, which the tip of the whole says,
    /// after what the view says of it. The reason is as an
    /// [`ActionButton`](super::ActionButton)'s
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)). One choice
    /// alone is disabled by [`Choice::disabled`].
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = Unmeasured(reason.into());
        self
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Segments<'a, Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        // Where nothing can be chosen, the whole says why, and no choice does.
        let reason = &self.reason.0;
        let offers = &self.offers.0;
        let choices = offers.all.iter().map(|offer| {
            let can_be_had = !reason.disables() && !offer.reason.disables();
            let of_its_own = offer.reason.words().filter(|_| !reason.disables());
            segmented_control::Choice {
                label: offer.words.clone(),
                icon: offer.icon.clone().map(icon::icon),
                message: can_be_had.then(|| offer.message.clone()),
                tip: beside.unsaid(of_its_own),
            }
        });
        segmented_control::view_beside(
            choices.collect(),
            offers.chosen,
            None,
            false,
            beside.name(),
            beside.description(reason.words()),
        )
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        let said = said.as_ref().and_then(TipText::words);
        Some(TipText::lines([said, self.reason.0.words()]))
    }

    fn corners(&self) -> Option<Corners> {
        Some(segmented_control::CORNERS)
    }

    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(beside.name().as_deref());
        mistakes.extend(self.reason.0.mistake());
        mistakes.extend(self.offers.0.wrong.mistakes());
        mistakes
    }
}

#[cfg(test)]
#[path = "view_segments_tests.rs"]
mod tests;
