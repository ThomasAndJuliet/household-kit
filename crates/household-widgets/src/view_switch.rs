// SPDX-License-Identifier: GPL-3.0-only

//! The switch as a part of a view: the kit's own switch (`crate::switch`)
//! with no label of its own. One leaf to the engine.

use super::{Beside, Leaf, Mistake, On, Reason, TipText, Value, unnamed};
use crate::layout::Level;
use cosmic::Element;

/// A switch: something is on or off, and a press asks for the other. It
/// is the kit's own switch (`crate::switch`), which says how it looks and
/// what it does, written as a part of a view.
///
/// **It is its track and nothing else**: a toggle high and twice as wide
/// (52 by 26 at an interface size of 14), fixed, so it is never squeezed
/// and never widened. It has no label of its own. What names it stands
/// beside it in the view: in a setting's row, the row's label, which the row
/// tells assistive technology too. Elsewhere the view says it
/// ([`IntoPart::called`](super::IntoPart::called)).
///
/// **It does not turn itself.** A press sends the message it was given,
/// the application takes it, and the next view says `on` with the other
/// value. The message is given the value the switch is to have, so nobody
/// writes the opposite of what is.
///
/// **One that cannot be turned says why** ([`disabled`](Self::disabled)): it
/// shows its value, faded, and nothing acts on it.
///
/// It has one form.
///
/// ```
/// use household_widgets::view::{Part, Switch};
///
/// #[derive(Clone)]
/// enum Message {
///     ThickenText(bool),
/// }
///
/// fn thicken<'a>(on: bool) -> Part<'a, Message> {
///     Switch::new(on, Message::ThickenText).into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Switch<Message> {
    on: bool,
    press: On<Message>,
    /// Why it cannot be turned now, where it cannot
    reason: Reason,
}

impl<Message> Switch<Message> {
    /// A switch that shows `on`. A press sends what `message` makes of the
    /// value it is to have.
    pub fn new(on: bool, message: impl Fn(bool) -> Message) -> Self {
        Self {
            on,
            press: On::message(message(!on)),
            reason: Reason::default(),
        }
    }

    /// It cannot be turned now, for `reason`, which its tip says, after what the
    /// view says of it. The reason is as an
    /// [`ActionButton`](super::ActionButton)'s
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Switch<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        // The kit's switch publishes the message for the value it is to
        // have; a view's switch was given that one message already.
        let press = self.press.get().filter(|_| !self.reason.disables());
        crate::switch::toggler(self.on)
            .on_toggle_maybe(press.map(|message| move |_: bool| message.clone()))
            .called(beside.name())
            .described(beside.description(self.reason.words()))
            .into()
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        let said = said.as_ref().and_then(TipText::words);
        Some(TipText::lines([said, self.reason.words()]))
    }

    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(beside.name().as_deref());
        mistakes.extend(self.reason.mistake());
        mistakes
    }
}
