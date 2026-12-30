// SPDX-License-Identifier: GPL-3.0-only

//! The header of a page inside a window: the way back, and the page's title.

use super::{IconButton, IntoPart, Kind, Part, Text, TextStyle, row};
use cosmic::widget::icon;
use std::borrow::Cow;

/// The header of a page inside a window (Settings, Keyboard shortcuts,
/// About): a button that goes back, and the page's title in the
/// [`PageTitle`](TextStyle::PageTitle) style.
///
/// It is a row of the [`Header`](Kind::Header) kind, as wide as the page, and
/// as high with a way back as without. A page with nothing to go back to is
/// not told [`back`](Self::back), and has its title alone, at the header's
/// side. A title longer than the room wraps.
///
/// Its parts are `back` and the title's text, `words`, under the name the page
/// gives it.
///
/// ```
/// use household_widgets::view::{PageHeader, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     CloseSettings,
/// }
///
/// fn header<'a>() -> Part<'a, Message> {
///     PageHeader::new("Settings").back(Message::CloseSettings, "Back").into()
/// }
/// ```
pub struct PageHeader<'a, Message> {
    title: Cow<'a, str>,
    back: Option<IconButton<Message>>,
}

impl<'a, Message> PageHeader<'a, Message> {
    /// The header of the page called `title`.
    pub fn new(title: impl Into<Cow<'a, str>>) -> Self {
        Self {
            title: title.into(),
            back: None,
        }
    }

    /// With an [`IconButton`] before the title that sends `message`, to go
    /// back. Its `name` says what it does ("Back").
    pub fn back(mut self, message: Message, name: impl Into<String>) -> Self {
        let arrow = icon::from_name("go-previous-symbolic");
        self.back = Some(IconButton::new(arrow, name, message));
        self
    }
}

impl<'a, Message: Clone + 'a> From<PageHeader<'a, Message>> for Part<'a, Message> {
    fn from(header: PageHeader<'a, Message>) -> Self {
        let back = header.back.map(|back| back.named("back"));
        let title = Text::new(TextStyle::PageTitle, header.title).named("words");
        row(Kind::Header, back.into_iter().chain([title])).grows()
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for PageHeader<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        self.into()
    }
}
