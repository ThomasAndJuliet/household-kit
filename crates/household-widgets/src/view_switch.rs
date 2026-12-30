// SPDX-License-Identifier: GPL-3.0-only

//! The switch as a part of a view: the kit's own switch (`crate::switch`)
//! with no label of its own. One leaf to the engine.

use super::{Leaf, On, Value};
use crate::layout::Level;
use cosmic::Element;
use std::rc::Rc;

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
/// writes the opposite of what is. A switch made with [`Switch::disabled`] sends
/// nothing: it shows its value, faded, and nothing acts on it.
///
/// Its value is whether it is on and whether it sends anything. It has
/// one form.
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
}

impl<Message> Switch<Message> {
    /// A switch that shows `on`. A press sends what `message` makes of the
    /// value it is to have.
    pub fn new(on: bool, message: impl Fn(bool) -> Message) -> Self {
        Self {
            on,
            press: On::message(message(!on)),
        }
    }

    /// A switch that shows `on` and cannot be turned.
    pub fn disabled(on: bool) -> Self {
        Self {
            on,
            press: On::nothing(),
        }
    }
}

impl<Message: Clone + 'static> Switch<Message> {
    /// The kit's switch that this is, `called` something or nothing
    fn switch<'a>(&self, called: Option<Rc<str>>) -> Element<'a, Message> {
        // The kit's switch publishes the message for the value it is to
        // have; a view's switch was given that one message already.
        let press = self
            .press
            .get()
            .map(|message| move |_: bool| message.clone());
        crate::switch::toggler(self.on)
            .on_toggle_maybe(press)
            .called(called)
            .into()
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Switch<Message> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        self.switch(None)
    }

    fn view_called(&self, _: Level, name: Rc<str>) -> Element<'a, Message> {
        self.switch(Some(name))
    }
}
