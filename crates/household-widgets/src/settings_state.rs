// SPDX-License-Identifier: GPL-3.0-only

//! What a Settings page keeps between one view and the next, and what is done
//! to it.
//!
//! The state is four things: what is typed in the search box, which settings were
//! changed when only those were asked for, the item a link opened the page at,
//! and the state of the page's list. Beside them is the id its search box is
//! known by, which never changes. Where the reader is and which sections are being
//! read are the list's to know ([`ListState`]), and are not kept here again.
//!
//! The filter ([`Filter`]) is worked out from the first two each time it is
//! asked for, and is not kept beside them.
//!
//! **"Show changed only" shows what was changed when it was turned on**, and what
//! was changed since. A setting that is put back to its default keeps its row, so
//! nothing moves under the pointer that put it back, and a second press undoes
//! the first. The page knows which settings are changed while it makes its view,
//! so the message of the switch brings them.
//!
//! **Where the reader is taken.** Results are read from the first. A search whose
//! words change takes the reader to the top of the page, as the box that is typed
//! in has to be seen. "Show changed only" goes to where the cards begin, and
//! nowhere while that is in sight or below it: so where the page scrolls whole,
//! its switch stays under the pointer. A filter that is let go leaves the reader where they are. A link lets
//! go of the filter, as it may go to what the filter hides; an entry of the
//! navigation keeps it, as its section has something to show.
//!
//! **What a link highlighted** is highlighted until the reader goes elsewhere on
//! purpose: by a filter, by an entry, by another link. Scrolling is no such
//! thing.

use super::filter::Filter;
use crate::ShortTextBox;
use crate::short_text_box;
use crate::view::{ListAction, ListState, Name, Reveal, SearchWords};
use cosmic::iced::Task;
use cosmic::widget::{Id, text_input};
use std::sync::Arc;

/// The state of a Settings page. An application keeps one, gives it to
/// [`SettingsPage`](super::SettingsPage) in its view, and passes on what the
/// page sends ([`State::update`]). To open the page afresh, at its top and with
/// no filter, it is made anew.
///
/// ```
/// use cosmic::iced::Task;
/// use household_widgets::settings::{Action, State};
///
/// struct App {
///     settings: State,
/// }
///
/// enum Message {
///     Settings(Action),
///     OpenSettings,
///     /// A link, somewhere else in the application, to one setting.
///     OpenTheme,
///     /// Ctrl+F was pressed while the page is shown.
///     Find,
/// }
///
/// impl App {
///     fn update(&mut self, message: Message) -> Task<Message> {
///         match message {
///             Message::Settings(action) => return self.settings.update(action),
///             Message::OpenSettings => self.settings = State::new(),
///             Message::OpenTheme => self.settings.open_at("theme"),
///             Message::Find => return self.settings.focus_search(),
///         }
///         Task::none()
///     }
/// }
/// ```
#[derive(Debug)]
pub struct State {
    /// What the page's search box is known by.
    pub(super) search_id: Id,
    /// What is typed in the search box, with its history.
    pub(super) search: ShortTextBox,
    /// While "Show changed only" is on, the settings that were changed when it
    /// was turned on. None while it is off.
    pub(super) changed_only: Option<Arc<[Name]>>,
    /// The item a link opened the page at, which its card highlights.
    pub(super) opened_at: Option<Name>,
    pub(super) list: ListState,
}

/// What a Settings page sends its application, for [`State::update`].
#[derive(Clone, Debug, PartialEq)]
pub struct Action(pub(super) Done);

/// What was done on the page.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Done {
    /// Something in the search box.
    Search(short_text_box::Action),
    /// "Show changed only" was turned on, while these settings were changed, or
    /// off.
    ChangedOnly(Option<Arc<[Name]>>),
    /// The navigation entry of this section was pressed.
    ReadSection(Name),
    /// What the list says.
    List(ListAction),
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// A page that opens at its top, with no filter.
    pub fn new() -> Self {
        Self {
            search_id: Id::unique(),
            search: ShortTextBox::new(),
            changed_only: None,
            opened_at: None,
            list: ListState::new(),
        }
    }

    /// Put the focus in the search box, with what is typed there selected, for
    /// an application's Ctrl+F. The box is a widget of the toolkit's, which is
    /// given the focus by a task alone, so the application runs this one; the
    /// page has to be shown.
    pub fn focus_search<T: Send + 'static>(&self) -> Task<T> {
        let id = &self.search_id;
        text_input::focus(id.clone()).chain(text_input::select_all(id.clone()))
    }

    /// Take in what the page sent. The page moves in its next layout. The
    /// application runs the task, which is its list's ([`ListState::update`]).
    pub fn update<T: Send + 'static>(&mut self, action: Action) -> Task<T> {
        match action.0 {
            Done::Search(action) => {
                let before = self.filter().words;
                self.search.perform(action);
                let words = self.filter().words;
                if words != before && !words.is_empty() {
                    self.opened_at = None;
                    self.list.to_top();
                }
            }
            Done::ChangedOnly(changed) => {
                self.changed_only = changed;
                if self.changed_only.is_some() {
                    self.opened_at = None;
                    self.list.to_start();
                }
            }
            Done::ReadSection(id) => self.read_section(id),
            Done::List(action) => return self.list.update(action),
        }
        Task::none()
    }

    /// Open the page at the item of this id, for a link: with no filter, the
    /// item at the top of the view and highlighted. It may be asked before the
    /// page was ever shown.
    ///
    /// **An item that belongs to a setting**
    /// ([`SettingsSection::inner`](super::SettingsSection::inner)) is there
    /// while the application says that its setting is open. So an application
    /// that follows a link to one opens that setting in the same `update`, and
    /// the view after it has both. The page sends nothing for this. Where the
    /// application does not, the item is not there, and the page stays where it
    /// was. The item is remembered all the same: it is highlighted when the reader
    /// opens that setting later, though the page does not go to it then.
    ///
    /// ```
    /// use household_widgets::settings::State;
    ///
    /// struct App {
    ///     settings: State,
    ///     /// Whether the settings that belong to "Bells" are shown.
    ///     bells_open: bool,
    /// }
    ///
    /// impl App {
    ///     /// A link to "Ring in a fog", which belongs to "Bells".
    ///     fn open_fog(&mut self) {
    ///         self.bells_open = true;
    ///         self.settings.open_at("fog");
    ///     }
    /// }
    /// ```
    pub fn open_at(&mut self, id: impl Into<Name>) {
        let id = id.into();
        self.let_go_of_the_filter();
        self.list.reveal(id.clone(), Reveal::Start);
        self.opened_at = Some(id);
    }

    /// Open the page at the section of this id, as [`State::open_at`] does at
    /// an item: with no filter, the section's heading at the top of the view.
    /// Nothing is highlighted.
    pub fn open_section(&mut self, id: impl Into<Name>) {
        self.let_go_of_the_filter();
        self.read_section(id.into());
    }

    /// What the page shows and marks now.
    pub(super) fn filter(&self) -> Filter {
        Filter {
            words: SearchWords::typed(self.search.value()),
            changed_only: self.changed_only.clone(),
        }
    }

    /// The reader goes to the section of this id, and has done with what a link
    /// highlighted.
    fn read_section(&mut self, id: Name) {
        self.opened_at = None;
        self.list.reveal_group(id);
    }

    /// Every item is shown again. The search is emptied as its clear button
    /// empties it, so Undo in the box brings the words back.
    fn let_go_of_the_filter(&mut self) {
        self.search.perform(self.search.emptied());
        self.changed_only = None;
    }
}
