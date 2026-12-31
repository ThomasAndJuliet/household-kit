// SPDX-License-Identifier: GPL-3.0-only

//! What a key asks of the box that has the focus (`text_entry.rs`, "Keys"). Nothing is done
//! here.

use super::{State, TextEntry, characters};
use crate::short_text_box::Action;
use crate::text_box::{self, history_key};
use cosmic::iced::keyboard::{self, Key, key::Named};
use zeroize::Zeroizing;

/// What a key asks of the box
pub(super) enum Asked {
    /// Nothing: it goes on
    Nothing,
    /// Nothing, and it goes no further
    Taken,
    Publish(Action),
    Submit,
    /// The search is emptied
    Empty,
    /// The focus is let go, and the key goes on
    Leave,
    /// The caret or the selection moves, which the field does
    Move,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Delete {
        forward: bool,
        by_words: bool,
    },
    Type(Zeroizing<String>),
}

impl<M> TextEntry<'_, M> {
    /// What `event`, a key that goes down while the box has the focus, asks of it
    pub(super) fn asked(&self, own: &State, event: &keyboard::Event) -> Asked {
        let keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            modifiers,
            text,
            repeat,
            ..
        } = event
        else {
            return Asked::Nothing;
        };
        let changes = |asked| match self.is_enabled {
            true => asked,
            false => Asked::Taken,
        };
        if let Some(action) = history_key(key, *physical_key, *modifiers) {
            return match action {
                _ if self.secrecy.is_secret() => Asked::Taken,
                text_box::Action::Undo => changes(Asked::Publish(Action::Undo)),
                _ => changes(Asked::Publish(Action::Redo)),
            };
        }
        let (ctrl, shift) = (modifiers.control(), modifiers.shift());
        let elsewhere = modifiers.alt() || modifiers.logo();
        if ctrl && !elsewhere {
            match key.to_latin(*physical_key) {
                Some('a') => return Asked::SelectAll,
                Some('c') => return Asked::Copy,
                Some('x') => return changes(Asked::Cut),
                Some('v') => return changes(Asked::Paste),
                _ => {}
            }
        }
        if let Key::Named(key) = modified_key {
            match key {
                Named::Enter | Named::Escape if ctrl || elsewhere => return Asked::Nothing,
                Named::Escape if shift => return Asked::Nothing,
                // The word that an input method has is not in the value yet
                Named::Enter if own.is_composing => return Asked::Taken,
                // Before what comes of the first press: the box may be disabled by now
                Named::Enter if *repeat && (own.has_submitted || self.on_submit.is_some()) => {
                    return Asked::Taken;
                }
                Named::Enter if self.on_submit.is_none() || !self.is_enabled => {
                    return Asked::Nothing;
                }
                Named::Enter => return Asked::Submit,
                Named::Escape if self.is_emptied && self.is_enabled && self.count() > 0 => {
                    return Asked::Empty;
                }
                Named::Escape => return Asked::Leave,
                _ if elsewhere => return Asked::Nothing,
                Named::Insert if ctrl => return Asked::Copy,
                Named::Insert if shift => return changes(Asked::Paste),
                Named::Delete if shift => return changes(Asked::Cut),
                Named::Backspace | Named::Delete => {
                    return changes(Asked::Delete {
                        forward: *key == Named::Delete,
                        by_words: ctrl,
                    });
                }
                Named::ArrowLeft | Named::ArrowRight | Named::Home | Named::End => {
                    return Asked::Move;
                }
                _ => {}
            }
        }
        if ctrl || elsewhere {
            return Asked::Nothing;
        }
        let typed = characters(text.as_deref().unwrap_or_default());
        match typed.is_empty() {
            true => Asked::Nothing,
            false if self.takes(&typed) => changes(Asked::Type(typed)),
            false => Asked::Taken,
        }
    }

    pub(super) fn takes(&self, typed: &str) -> bool {
        self.accepts
            .is_none_or(|accepts| typed.chars().all(accepts))
    }
}
