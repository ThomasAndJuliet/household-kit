// SPDX-License-Identifier: GPL-3.0-only

//! The box as the toolkit's operations find it (`text_entry.rs`): a stop of Tab, and a
//! text with a caret.

use super::{FieldState, FocusHere, Span, State, leave, put};
use cosmic::iced::advanced::widget::operation;

/// The box as an operation finds it: the focus, and the caret
pub(super) struct Stop<'s> {
    pub(super) own: &'s mut State,
    pub(super) field: &'s mut FieldState,
    pub(super) span: Span,
    pub(super) count: usize,
    /// What it says is in it. Never a secret
    pub(super) text: &'s str,
}

impl operation::Focusable for Stop<'_> {
    fn is_focused(&self) -> bool {
        self.field.is_focused()
    }

    /// Where the caret was, with what was selected. It is at the end in a box in which it
    /// never was
    fn focus(&mut self) {
        if self.field.is_focused() {
            return;
        }
        let span = match self.own.is_placed {
            true => self.span,
            false => Span::at(self.count),
        };
        self.field.focus_here(span);
        self.own.is_placed = true;
        self.own.keeps = false;
    }

    fn unfocus(&mut self) {
        leave(self.own, self.field, self.span);
    }
}

impl Stop<'_> {
    fn put(&mut self, anchor: usize, caret: usize) {
        self.own.is_placed = true;
        self.span = Span {
            anchor: anchor.min(self.count),
            caret: caret.min(self.count),
        };
        put(self.field, self.span);
    }
}

impl operation::TextInput for Stop<'_> {
    fn text(&self) -> &str {
        self.text
    }
    fn move_cursor_to_front(&mut self) {
        self.put(0, 0);
    }
    fn move_cursor_to_end(&mut self) {
        self.put(self.count, self.count);
    }
    fn move_cursor_to(&mut self, position: usize) {
        self.put(position, position);
    }
    fn select_all(&mut self) {
        self.put(0, self.count);
    }
    fn select_range(&mut self, start: usize, end: usize) {
        self.put(start, end);
    }
}
