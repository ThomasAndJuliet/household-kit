// SPDX-License-Identifier: GPL-3.0-only

//! What shows and hides something of a page, and the chevron it is drawn with.

use super::{IconButton, Leaf, TipText, Value};
use crate::layout::Level;
use crate::layout::told::Told;
use cosmic::Element;
use cosmic::widget::icon;

/// The chevron of whatever shows and hides something under it: down while that
/// is `open`, and to the right, where it would go on, while it is not. It is
/// the open chevron: the filled triangle is a dropdown's, whose press opens a
/// menu. This is the one statement of it.
pub fn chevron(open: bool) -> icon::Named {
    let points = if open {
        "go-down-symbolic"
    } else {
        "go-next-symbolic"
    };
    icon::from_name(points)
}

/// What a disclosure is called, in the application's language: what a press of
/// it does.
#[derive(Clone, Debug)]
pub struct DisclosureWords {
    /// While it is closed: "Show details"
    pub show_details: String,
    /// While it is open: "Hide details"
    pub hide_details: String,
}

/// A button that shows and hides something under what it stands in: a chevron
/// in a square a control high, the same size open and closed.
///
/// In a setting's row it is the last control, and what it shows is settings of
/// their own ([`SettingsSection::inner`](crate::settings::SettingsSection::inner)).
///
/// **It does not open itself**, as a [`Switch`](super::Switch) does not turn. A
/// press sends the message it was given, the application takes it, and the next
/// view says `open` with the other value.
///
/// ```
/// use household_widgets::view::{Disclosure, DisclosureWords, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     ShowSizes(bool),
/// }
///
/// fn sizes<'a>(shown: bool, words: &DisclosureWords) -> Part<'a, Message> {
///     Disclosure::new(shown, Message::ShowSizes(!shown), words).into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Disclosure<Message> {
    button: IconButton<Message>,
    open: bool,
}

impl<Message> Disclosure<Message> {
    /// A disclosure of something that is there while it is `open`, which sends
    /// `message` when it is pressed.
    pub fn new(open: bool, message: Message, words: &DisclosureWords) -> Self {
        let does = if open {
            &words.hide_details
        } else {
            &words.show_details
        };
        Self {
            button: IconButton::new(chevron(open), does.as_str(), message),
            open,
        }
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for Disclosure<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        Element::new(Told::expanded(self.button.view(form), self.open))
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        self.button.tip(form, width, said)
    }
}

#[cfg(test)]
#[path = "view_disclosure_tests.rs"]
mod tests;
