// SPDX-License-Identifier: GPL-3.0-only

//! The search box as a part of a view: the kit's short text box in its
//! search form (`crate::short_text_box::search`). One leaf to the engine.

use super::{IntoPart, Leaf, Part, Unmeasured, Value, Width, item, leaf, measures};
use crate::ShortTextBox;
use crate::layout::Level;
use crate::short_text_box::{self, Action};
use cosmic::Element;
use cosmic::widget::Id;
use std::borrow::Cow;
use std::rc::Rc;

/// A search box: a short text box with a magnifier before its words and,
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
/// **It is a control high, and takes the width it is given**: it grows, and
/// is squeezed no further than [`measures::SEARCH`].
///
/// **It keeps its caret and its selection by its name**, as an item of a card
/// does, whatever comes and goes round it and whatever stage its view is in.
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
pub struct SearchBox<'a, Message, P = ()> {
    field: Field<'a, Message, P>,
}

impl<'a, Message, P> SearchBox<'a, Message, P> {
    /// The box that shows `typed`, or `placeholder` while it is empty, and
    /// sends `on_action` of what is done to it.
    pub fn new(
        typed: &'a ShortTextBox<P>,
        placeholder: impl Into<Cow<'a, str>>,
        on_action: impl Fn(Action) -> Message + 'a,
    ) -> Self {
        Self {
            field: Field {
                typed,
                placeholder: placeholder.into(),
                on_action: Unmeasured(Rc::new(on_action)),
                id: Unmeasured(None),
            },
        }
    }

    /// Known to the toolkit's operations by `id`, so that an application can
    /// put the focus in it (`cosmic::widget::text_input::focus`).
    pub fn id(mut self, id: Id) -> Self {
        self.field.id = Unmeasured(Some(id));
        self
    }
}

impl<'a, Message: Clone + 'static, P: Clone> From<SearchBox<'a, Message, P>> for Part<'a, Message> {
    fn from(search: SearchBox<'a, Message, P>) -> Self {
        item(leaf(search.field), "search")
    }
}

impl<'a, Message: Clone + 'static, P: Clone> IntoPart<'a, Message> for SearchBox<'a, Message, P> {
    fn into_part(self) -> Part<'a, Message> {
        self.into()
    }
}

/// The box as a leaf: what is typed in it, and where it sends what is done.
#[derive(Value)]
struct Field<'a, Message, P> {
    typed: &'a ShortTextBox<P>,
    placeholder: Cow<'a, str>,
    on_action: Unmeasured<OnAction<'a, Message>>,
    id: Unmeasured<Option<Id>>,
}

/// What makes the message for an action.
type OnAction<'a, Message> = Rc<dyn Fn(Action) -> Message + 'a>;

impl<'a, Message: Clone + 'static, P: Clone> Leaf<'a, Message> for Field<'a, Message, P> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let send = self.on_action.0.clone();
        let field = short_text_box::search(self.typed, self.placeholder.clone(), move |action| {
            send(action)
        })
        .own_width(measures::SEARCH.pixels());
        let field = match &self.id.0 {
            Some(id) => field.id(id.clone()),
            None => field,
        };
        // Nothing to clear, no button for it
        if self.typed.is_empty() {
            field.into()
        } else {
            let clear = (self.on_action.0)(self.typed.emptied());
            field.on_clear(clear.clone()).on_escape(clear).into()
        }
    }

    fn width(&self) -> Width {
        Width::shrinks_to(measures::SEARCH).and_grows()
    }
}
