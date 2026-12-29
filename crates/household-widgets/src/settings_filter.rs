// SPDX-License-Identifier: GPL-3.0-only

//! What a Settings page shows of its sections: which items a search and "Show
//! changed only" leave, and which words are marked in them.
//!
//! **An item is found** by the heading of its section and by what it says of
//! itself, taken together: every word that was typed is somewhere in them. A
//! setting's row says its title and its description. Any other item says the
//! words it was given ([`SettingsSection::part`]), and is hidden while only
//! changed settings are shown, as it is no setting that could be changed.
//!
//! **What is marked is what was found**: the words that find an item are the
//! ones marked in the heading and in the rows.

use super::{Holds, SettingsSection};
use crate::view::SearchWords;

/// Which items of a page are shown. The default is every item.
#[derive(Clone, Debug, Default)]
pub(super) struct Filter {
    /// The words an item is found by, which are marked where they stand.
    pub(super) words: SearchWords,
    /// Whether only settings that are not at their default are shown.
    pub(super) changed_only: bool,
}

impl Filter {
    /// Whether it can hide anything.
    pub(super) fn is_taken_up(&self) -> bool {
        self.changed_only || !self.words.is_empty()
    }

    /// Whether it shows `item`, of a section headed `heading`.
    fn shows<Message: 'static>(&self, heading: &str, item: &Holds<'_, Message>) -> bool {
        let (says, is_changed) = match item {
            Holds::Row(row) => {
                let changed = row.reset.as_ref().is_some_and(|reset| reset.changed);
                (vec![&*row.title, &*row.description], changed)
            }
            Holds::Other { found_by, .. } => {
                (found_by.iter().map(|words| &**words).collect(), false)
            }
        };
        (is_changed || !self.changed_only) && self.words.find(std::iter::once(heading).chain(says))
    }
}

impl<'a, Message: 'static> SettingsSection<'a, Message> {
    /// The section as `filter` leaves it: with the items it does not show
    /// hidden, and its words marked in the heading and the rows. A hidden item
    /// is in the section still, so the page's list knows where it stands.
    pub(super) fn filtered(mut self, filter: &Filter) -> Self {
        for item in &mut self.items {
            item.is_hidden = !filter.shows(&self.heading, &item.holds);
            if let Holds::Row(row) = &mut item.holds {
                row.words = filter.words.clone();
            }
        }
        self.marking(&filter.words)
    }

    /// Whether any of its items is shown.
    pub(super) fn shows_something(&self) -> bool {
        self.items.iter().any(|item| !item.is_hidden)
    }
}
