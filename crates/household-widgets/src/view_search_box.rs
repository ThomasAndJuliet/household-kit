// SPDX-License-Identifier: GPL-3.0-only

//! The search box as a part of a view: the text entry's box (`super::text_entry`) with a
//! magnifier and a button that clears it. One leaf to the engine.

use super::text_entry::Entry;
use super::{IntoPart, Part, leaf};
use crate::ShortTextBox;
use crate::short_text_box::Action;
use cosmic::widget::Id;
use std::borrow::Cow;
use std::rc::Rc;

/// A search box: a [`TextEntry`](super::TextEntry)'s box with a magnifier before its words and,
/// while something is typed in it, a button that clears it.
///
/// The application keeps the [`ShortTextBox`], and is sent what is done to it
/// ([`Action`]), to do with [`ShortTextBox::perform`]. Clearing is one of
/// those: an edit, which Undo takes back. There is nothing else to listen
/// for.
///
/// **Escape does what the button does**, while something is typed, and the caret
/// stays in the box. In an empty box Escape leaves the box and goes on to the
/// application.
///
/// **It is called what its placeholder says**, unless the view calls it something else.
///
/// **It is a control high, and takes the width it is given**: it grows, and
/// is squeezed no further than [`measures::SEARCH`].
///
/// **It keeps its caret and its selection by its name**, as every part keeps what is
/// in it, whatever comes and goes round it and whatever stage its view is in.
/// Its name is `search`, and the page may give it another
/// ([`IntoPart::named`]); two search boxes of one holder are given names that
/// differ.
///
/// ```
/// use household_widgets::ShortTextBox;
/// use household_widgets::short_text_box::Action;
/// use household_widgets::view::{Part, SearchBox};
///
/// #[derive(Clone)]
/// enum Message {
///     Search(Action),
/// }
///
/// fn search(typed: &ShortTextBox) -> Part<'_, Message> {
///     SearchBox::new(typed, "Search settings", Message::Search).into()
/// }
/// ```
pub struct SearchBox<'a, Message> {
    entry: Entry<'a, Message>,
}

impl<'a, Message: Clone> SearchBox<'a, Message> {
    /// The box that shows `typed`, or `placeholder` while it is empty, and
    /// sends `on_action` of what is done to it.
    pub fn new<P: Clone>(
        typed: &'a ShortTextBox<P>,
        placeholder: impl Into<Cow<'a, str>>,
        on_action: impl Fn(Action) -> Message + 'a,
    ) -> Self {
        Self {
            entry: Entry::search(typed, placeholder.into(), Rc::new(on_action)),
        }
    }

    /// Known to the toolkit's operations by `id`, so that an application can
    /// put the focus in it (`cosmic::widget::text_input::focus`).
    pub fn id(mut self, id: Id) -> Self {
        self.entry.known_as(id);
        self
    }
}

impl<'a, Message: Clone + 'static> From<SearchBox<'a, Message>> for Part<'a, Message> {
    fn from(search: SearchBox<'a, Message>) -> Self {
        leaf(search.entry).an_entry().named("search")
    }
}

impl<'a, Message: Clone + 'static> IntoPart<'a, Message> for SearchBox<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        self.into()
    }
}
