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
//! **A setting that belongs to another** ([`SettingsSection::inner`]) is there
//! while that one is open. While something is asked for it is there if it is
//! found, open or not; and the one a link went to is there.
//!
//! **Where one is there, the setting it belongs to is there over it**, found or
//! not, since "Captions" says nothing without "Size of the text". It is no result
//! then: nothing in it is marked.
//!
//! **A setting is changed** if it is not at its default, or if it has a value
//! that the household's applications share and does not take it: that is a thing
//! somebody did in this application, whatever the value is.
//!
//! **It is shown as changed** if it is so now, or was when only changed settings
//! were asked for: one that is put back meanwhile stays.
//!
//! **What is marked is what was found**: the words that find an item are the
//! ones marked in the heading and in the rows.

use super::{Belongs, Holds, Item, SettingsSection};
use crate::view::{Name, SearchWords};
use std::sync::Arc;

/// Which items of a page are shown. The default is every item.
#[derive(Clone, Debug, Default)]
pub(super) struct Filter {
    /// The words an item is found by, which are marked where they stand.
    pub(super) words: SearchWords,
    /// While only changed settings are shown, those that were changed when that
    /// was asked for.
    pub(super) changed_only: Option<Arc<[Name]>>,
    /// The item a link went to, which is shown whatever it belongs to.
    pub(super) linked: Option<Name>,
}

impl Filter {
    /// Whether it can hide anything.
    pub(super) fn is_taken_up(&self) -> bool {
        self.changed_only.is_some() || !self.words.is_empty()
    }

    /// Whether it shows `item`, of a section headed `heading`.
    fn shows<Message>(&self, heading: &str, item: &Item<'_, Message>) -> bool {
        let says = match &item.holds {
            Holds::Row(row) => vec![&*row.title, &*row.description],
            Holds::Other { found_by, .. } => found_by.iter().map(|words| &**words).collect(),
        };
        let was_changed = |then: &Arc<[Name]>| item.is_changed() || then.contains(&item.id);
        let is_asked_for = self.is_taken_up() || self.linked.as_ref() == Some(&item.id);
        (is_asked_for || item.belongs.is_shown())
            && self.changed_only.as_ref().is_none_or(was_changed)
            && self.words.find(std::iter::once(heading).chain(says))
    }
}

impl<Message> Item<'_, Message> {
    /// Whether it is a setting that is changed now (the module's
    /// documentation).
    fn is_changed(&self) -> bool {
        match &self.holds {
            Holds::Row(row) => {
                row.reset.as_ref().is_some_and(|reset| reset.changed)
                    || row.shared.as_ref().is_some_and(|shared| !shared.follows)
            }
            Holds::Other { .. } => false,
        }
    }
}

impl<'a, Message: 'static> SettingsSection<'a, Message> {
    /// The section as `filter` leaves it: with the items it does not show
    /// hidden, and its words marked in the heading and the rows it found. A
    /// hidden item is in the section still, so the page's list knows where it
    /// stands.
    pub(super) fn filtered(mut self, filter: &Filter) -> Self {
        // From the last, as what belongs to a setting comes after it
        let mut has_one_shown = false;
        for item in self.items.iter_mut().rev() {
            let is_shown = filter.shows(&self.heading, item);
            item.is_hidden = match item.belongs {
                Belongs::Setting { .. } => {
                    has_one_shown |= is_shown;
                    !is_shown
                }
                Belongs::Section => !(std::mem::take(&mut has_one_shown) || is_shown),
            };
            if let Holds::Row(row) = &mut item.holds
                && is_shown
            {
                row.words = filter.words.clone();
            }
        }
        self.marking(&filter.words)
    }

    /// The ids of its settings that are changed now.
    pub(super) fn changed(&self) -> impl Iterator<Item = Name> {
        let changed = self.items.iter().filter(|item| item.is_changed());
        changed.map(|item| item.id.clone())
    }

    /// Whether any of its items is shown.
    pub(super) fn shows_something(&self) -> bool {
        self.items.iter().any(|item| !item.is_hidden)
    }
}
