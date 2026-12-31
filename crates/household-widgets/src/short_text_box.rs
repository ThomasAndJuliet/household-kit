// SPDX-License-Identifier: GPL-3.0-only

//! What is in a one-line box, as an application keeps it: a [`ShortTextBox`], and for a
//! secret a [`PasswordBox`]. What draws them, and is typed into, is
//! [`view::TextEntry`](crate::view::TextEntry), and
//! [`view::SearchBox`](crate::view::SearchBox).
//!
//! **Shared with the text box** (one copy, in [`crate::history`] and
//! [`crate::text_box`]): the history and its bounds, the rules that make
//! steps (a run of typing ended by moving the caret, by a space after a
//! word, by changing between typing and deleting; a paste, a cut, a word
//! deleted and every change the app makes a step each), the app's own part
//! of a step ([`Undoable::replace_with`], [`Turn`], household rule 19b),
//! everything [`Undoable`] offers, the keys
//! ([`standard_keys`](crate::text_box::standard_keys): Ctrl+Z,
//! Ctrl+Shift+Z and Ctrl+Y, the box's only while it is focused), and a
//! selection kept while unfocused, drawn dimmed
//! ([`kept_selection_colours`](crate::text_box::kept_selection_colours)).
//!
//! **Different**, as one-line boxes are:
//!
//! - The value derefs to its `str`. The caret is the widget's, which says
//!   with each edit where it was ([`Edit`]). Where a change of the box's own
//!   puts it (an Undo restores the caret and the selection), the widget has
//!   it when it is next built, so the app needs no task. Where the app puts
//!   the caret is a [`Caret`] of this module, in graphemes.
//! - **An edit says what changed, and not what the value is then.** A person
//!   is faster than an application: when Undo and a letter come together, the
//!   letter is typed before the widget can know what Undo left. The box does
//!   the edit to what it holds by then. Its changes are counted, and an edit
//!   says which it was made on ([`Place`], [`Since`]).
//! - A password is a [`PasswordBox`], which keeps no history, as in GTK
//!   (nothing typed into it is kept for Undo, Ctrl+Z does nothing), and
//!   nothing of it is written out by `Debug`.
//!
//! ```ignore
//! // the app's state: name: ShortTextBox, and Message::Name(Action)
//! TextEntry::new(&self.name, Message::Name).called("Name")
//! // in update: Message::Name(action) => { self.name.perform(action); .. }
//! ```
//!
//! A value the app sets is one step Ctrl+Z takes back
//! ([`Undoable::replace`]; the same value again is nothing); a value that is
//! where the box starts (a page number shown as the pages move) is a new
//! box, [`ShortTextBox::starting_with`], with nothing to undo.

use std::ops::{Deref, Range};
use std::sync::atomic::{AtomicU64, Ordering};

use zeroize::{Zeroize, Zeroizing};

use crate::characters::{Characters, count_of};
use crate::history::{History, Run, Turn, Undoable};

/// Where the app puts a field's caret when it sets the value, in graphemes
/// of the value (what a reader takes for one character, as the toolkit's
/// field counts)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caret {
    /// At the start
    Start,
    /// At the end, to go on typing
    End,
    /// Here, with the selection from `anchor` (kept inside the value)
    At { anchor: usize, caret: usize },
}

/// Where the caret is, and the other end of the selection (the caret
/// itself without one), in graphemes of the value
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) anchor: usize,
    pub(crate) caret: usize,
}

impl Span {
    pub(crate) fn at(caret: usize) -> Self {
        Self {
            anchor: caret,
            caret,
        }
    }

    pub(crate) fn selects(self) -> bool {
        self.anchor != self.caret
    }

    /// What is selected, from its first character
    pub(crate) fn range(self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
}

/// What made an edit, as far as steps need: typing (a key, or an input
/// method's text), a character deleted, or anything else (a paste, a cut,
/// a word deleted)
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum By {
    /// Typing; whether it ended with a space
    Typed {
        space: bool,
    },
    Deleted,
    Other,
}

/// An edit the widget made, as it reports it: the characters that went, what
/// is there now, what it was made on, and the key that made it. What
/// it brings is wiped when it is let go of, also where nobody did it.
///
/// Where keys outrun the application's answer to an Undo, an Enter or an edit that it
/// refused, the widget knows nothing of what is there now. An arrow, a click or a
/// selection is then one in what was there and is lost with the next view, a word deleted
/// takes as many characters as the old word had, and Backspace in a box that seems empty
/// takes nothing
#[derive(Clone, PartialEq)]
pub struct Edit {
    /// In characters of the value that it was made on
    pub(crate) replaced: Range<usize>,
    pub(crate) with: Zeroizing<String>,
    pub(crate) by: By,
    /// What it was made on: it is the last of these
    pub(crate) since: Since,
    /// A password's or a sensitive box's: nothing of it is written out
    pub(crate) hidden: bool,
}

impl Edit {
    /// What an edit replaces that leaves nothing of what was there
    pub(crate) const ALL: Range<usize> = 0..usize::MAX;
}

impl std::fmt::Debug for Edit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut edit = f.debug_struct("Edit");
        // Where the caret is in a password is mostly how long it is
        if self.hidden {
            return edit.field("with", &"(hidden)").finish_non_exhaustive();
        }
        edit.field("replaced", &self.replaced)
            .field("with", &self.with.as_str())
            .field("since", &self.since)
            .field("by", &self.by)
            .finish_non_exhaustive()
    }
}

/// The edits that a widget made since it was last given a value, which the application has
/// not answered: where the caret was before each. Both sides read them. The box finds in
/// them where an edit belongs that comes after one that was refused, and the widget where
/// the caret goes back to
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Since {
    /// The change of the box that the widget was given ([`Place::made`])
    pub(crate) made: u64,
    pub(crate) before: Vec<Span>,
}

impl Since {
    /// The number of the box's change once it has done them all
    pub(crate) fn done(&self) -> u64 {
        self.made + self.before.len() as u64
    }

    /// Where the caret was before the first that is not done in a box at `place`. Nothing
    /// where all are, and where the box changed in another way
    pub(crate) fn refused_at(&self, place: Place) -> Option<Span> {
        let done = usize::try_from(place.made.checked_sub(self.made)?).ok()?;
        self.before.get(done).copied()
    }
}

/// Where a box stands: at which of its changes, and with the caret where. The
/// widget is given it with the value, and says it of each edit
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    /// The number of its last change. An edit made on the change before it
    /// counts one up. A change that the widget did not make has a number that
    /// follows from no other, and so has a new box
    pub(crate) made: u64,
    /// Where the caret was after that change
    pub(crate) span: Span,
    /// Nothing was done to the box yet: where the caret is in it is not its
    /// to say
    pub(crate) is_new: bool,
}

/// A number that follows from no other: this many edits can be counted
/// between two of them
fn unlike_any() -> u64 {
    const EDITS: u64 = 1 << 32;
    static LAST: AtomicU64 = AtomicU64::new(EDITS);
    LAST.fetch_add(EDITS, Ordering::Relaxed)
}

/// What an edit makes of a value
struct Edited {
    value: Zeroizing<String>,
    before: Span,
    /// Where the box stands with it
    place: Place,
}

impl Place {
    /// Of a new box, with the caret at `span`
    fn new(span: Span) -> Self {
        Self {
            made: unlike_any(),
            span,
            is_new: true,
        }
    }

    /// After a change of the box's own, which puts the caret at `span`
    fn changed(span: Span) -> Self {
        Self {
            is_new: false,
            ..Self::new(span)
        }
    }

    /// `edit` done to `text`, which the box holds here.
    ///
    /// Mostly the edit was made on this. If it was not (the box undid a step
    /// since, or was emptied, or did not do the edit before), its numbers are
    /// of another text, and a letter put where they say would be in a wrong
    /// place. Then the edit is done where the caret was before the edit that
    /// was refused, or else where the box has it, which is where the person
    /// sees it with the next view
    fn edited(self, edit: &Edit, text: &str) -> Edited {
        let characters = Characters::of(text);
        let count = characters.count();
        let was = edit.since.before.last().copied().unwrap_or(self.span);
        let follows = edit.since.done() == self.made + 1;
        let here = edit.since.refused_at(self).unwrap_or(self.span);
        let (replaced, before) = if follows || self.is_new {
            (edit.replaced.clone(), was)
        } else if edit.replaced == Edit::ALL {
            // All was selected, of whatever there was
            let all = Span {
                anchor: 0,
                caret: count,
            };
            (Edit::ALL, if was.selects() { all } else { was })
        } else if here.selects() {
            (here.range(), here)
        } else {
            // As many characters before the caret, or after it, as the edit took
            let (was, at) = (was.range(), here.caret);
            let before = was.start.saturating_sub(edit.replaced.start);
            let after = edit.replaced.end.saturating_sub(was.end);
            (at.saturating_sub(before)..at + after, here)
        };
        let end = characters.byte_at(replaced.end);
        let start = characters.byte_at(replaced.start).min(end);
        let head = text.get(..start).unwrap_or_default();
        let tail = text.get(end..).unwrap_or_default();
        let value = joined([head, &edit.with, tail]);
        let after = Span::at(Characters::of(&value).up_to(start + edit.with.len()));
        Edited {
            value,
            before: Span {
                anchor: before.anchor.min(count),
                caret: before.caret.min(count),
            },
            place: Self {
                made: if follows { self.made + 1 } else { unlike_any() },
                span: after,
                is_new: false,
            },
        }
    }
}

/// `parts` as one text, in one piece from the start: a text that grows leaves
/// copies behind
pub(crate) fn joined(parts: [&str; 3]) -> Zeroizing<String> {
    let length = parts.iter().map(|part| part.len()).sum();
    let mut all = Zeroizing::new(String::with_capacity(length));
    for part in parts {
        all.push_str(part);
    }
    all
}

/// What a [`ShortTextBox`] is asked to do, by the widget or its menu
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// The widget changed the value
    Edit(Edit),
    /// Back one step (Ctrl+Z)
    Undo,
    /// Forward one step (Ctrl+Shift+Z, Ctrl+Y)
    Redo,
}

/// A field's whole state, to go back to
#[doc(hidden)]
pub struct Line {
    text: String,
    span: Span,
}

impl Line {
    /// Its text zeroized: a sensitive box's history lets go of it
    fn wipe(&mut self) {
        self.text.zeroize();
    }
}

/// A short text box's value and undo history, which the app keeps; see the
/// module's description. It derefs to the value. Changes go through
/// [`perform`](Self::perform), [`Undoable::replace`] and
/// [`Undoable::replace_with`], or a new box
/// ([`starting_with`](Self::starting_with)). `P` is the app's own part of
/// a step, as [`crate::TextBox`]'s.
///
/// A sensitive box ([`sensitive`](Self::sensitive)) is a box for values
/// that are not secrets but must not linger (a card's name and expiry): its
/// Undo and Redo are as ever, but nothing of it stays in memory it lets go
/// of. The value it replaces, and the copy an edit brought once taken in,
/// are zeroized; its history zeroizes each step it lets go of and all it
/// holds when dropped; dropping it zeroizes its value; `Debug` writes none
/// of it, nor do its field's edits
pub struct ShortTextBox<P = ()> {
    value: String,
    pub(crate) place: Place,
    history: History<Line, P>,
}

impl<P> Default for ShortTextBox<P> {
    fn default() -> Self {
        Self::with_history(String::new(), Span::default(), History::default())
    }
}

/// A test's view lives for ever, and so do the boxes in it: each is given the application's
/// one as it is then, without its history
#[cfg(test)]
impl<P> ShortTextBox<P> {
    pub(crate) fn as_it_is(&self) -> Self {
        Self {
            value: self.value.clone(),
            place: self.place,
            history: History::default(),
        }
    }
}

impl<P> Drop for ShortTextBox<P> {
    fn drop(&mut self) {
        if self.history.is_sensitive() {
            self.value.zeroize();
        }
    }
}

impl<P> Deref for ShortTextBox<P> {
    type Target = str;

    fn deref(&self) -> &str {
        &self.value
    }
}

impl<P> std::fmt::Debug for ShortTextBox<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value: &dyn std::fmt::Debug = match self.history.is_sensitive() {
            true => &"(hidden)",
            false => &self.value,
        };
        f.debug_struct("ShortTextBox")
            .field("value", value)
            .field("history", &self.history.len())
            .finish()
    }
}

/// It is its value, to whatever keeps something for a box that looks the
/// same (a view's leaf, `view::Value`): its history and its caret are not
/// drawn in it.
impl<P> std::hash::Hash for ShortTextBox<P> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<P> ShortTextBox<P> {
    fn with_history(value: String, span: Span, history: History<Line, P>) -> Self {
        Self {
            value,
            place: Place::new(span),
            history,
        }
    }
}

impl<P: Clone> ShortTextBox<P> {
    /// An empty box, with nothing to undo
    pub fn new() -> Self {
        Self::default()
    }

    /// A box starting with `text`, with nothing to undo: where the field
    /// starts, not a change to it
    pub fn starting_with(text: &str) -> Self {
        Self::with_history(
            text.to_string(),
            Span::at(count_of(text)),
            History::default(),
        )
    }

    /// An empty sensitive box (see the type's description), with nothing to
    /// undo
    pub fn sensitive() -> Self {
        Self::with_history(
            String::new(),
            Span::default(),
            History::sensitive(Line::wipe),
        )
    }

    /// Whether it is a sensitive box
    pub fn is_sensitive(&self) -> bool {
        self.history.is_sensitive()
    }

    /// The value
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The edit that empties the box, a step of its own that Undo takes back:
    /// what a search box's clear button does. It is the box's own change, which
    /// the widget is not told of before the next view
    pub(crate) fn emptied(&self) -> Action {
        Action::Edit(Edit {
            replaced: Edit::ALL,
            with: Zeroizing::default(),
            by: By::Other,
            since: Since::default(),
            hidden: self.is_sensitive(),
        })
    }

    /// Does `action`, keeping the history. A step undone or redone that has
    /// the app's part hands it back, for the app to do its side
    pub fn perform(&mut self, action: Action) -> Option<Turn<P>> {
        self.perform_part(action, None)
    }

    /// [`perform`](Self::perform), a step the field's edit starts carrying
    /// `part`, the app's own side of it (rule 19b): a search field's typing
    /// moves the reader off their match, which Undo brings back. An edit
    /// joining the step going on leaves that step's part as it was
    pub fn perform_with(&mut self, action: Action, part: P) -> Option<Turn<P>> {
        self.perform_part(action, Some(part))
    }

    fn perform_part(&mut self, action: Action, part: Option<P>) -> Option<Turn<P>> {
        match action {
            Action::Edit(edit) => {
                self.edit(edit, part);
                None
            }
            Action::Undo => self.turn(true),
            Action::Redo => self.turn(false),
        }
    }

    /// The widget's edit: part of the run going on, or a step of its own
    fn edit(&mut self, edit: Edit, part: Option<P>) {
        let Edited {
            mut value,
            before,
            place,
        } = self.place.edited(&edit, &self.value);
        let last = std::mem::replace(&mut self.place, place);
        if *value == self.value {
            // A key that changed nothing (Backspace at the start) is no run
            self.history.end_run();
            return;
        }
        // The caret moved since the last edit: the run going on has ended
        if before != last.span {
            self.history.end_run();
        }
        let selected = before.selects();
        let run = match edit.by {
            By::Typed { space } => Some(Run::Typing { space }),
            // Deleting a selection is a step of its own
            By::Deleted if !selected => Some(Run::Deleting),
            By::Deleted | By::Other => None,
        };
        if !self.history.joins(run, selected) {
            let text = std::mem::take(&mut self.value);
            let bytes = text.len();
            self.history
                .record(Line { text, span: before }, bytes, part);
        }
        self.take_value(std::mem::take(&mut *value));
    }

    /// `value` in place of the value: what it replaces let go of
    fn take_value(&mut self, value: String) {
        let old = std::mem::replace(&mut self.value, value);
        self.let_go(old);
    }

    /// `text` let go of: zeroized, if the box is sensitive
    fn let_go(&self, mut text: String) {
        if self.history.is_sensitive() {
            text.zeroize();
        }
    }
}

impl<P: Clone> Undoable for ShortTextBox<P> {
    type Action = Action;
    type Part = P;
    type Caret = Caret;
    type State = Line;
    const UNDO: Action = Action::Undo;
    const REDO: Action = Action::Redo;

    fn history(&self) -> &History<Line, P> {
        &self.history
    }

    fn history_mut(&mut self) -> &mut History<Line, P> {
        &mut self.history
    }

    fn state(&self) -> (Line, usize) {
        let line = Line {
            text: self.value.clone(),
            span: self.place.span,
        };
        (line, self.value.len())
    }

    fn restore(&mut self, mut line: Line) {
        self.take_value(std::mem::take(&mut line.text));
        self.place = Place::changed(line.span);
    }

    fn set(&mut self, text: &str, caret: Caret) {
        self.take_value(text.to_string());
        self.place = Place::changed(span_for(text, caret));
        self.history.end_run();
    }

    fn holds(&self, text: &str) -> bool {
        self.value == text
    }

    fn unchanged(&mut self, _: Caret) {}
}

/// Where `caret` is in `text`, kept inside it
fn span_for(text: &str, caret: Caret) -> Span {
    let length = count_of(text);
    match caret {
        Caret::Start => Span::at(0),
        Caret::End => Span::at(length),
        Caret::At { anchor, caret } => Span {
            anchor: anchor.min(length),
            caret: caret.min(length),
        },
    }
}

/// A password's value, which the app keeps, with no history: nothing typed
/// into it is kept for Undo, as in GTK, and nothing of it is written out by
/// `Debug`. Only [`TextEntry::secret`](crate::view::TextEntry::secret) shows it,
/// and that shows nothing else, so a password cannot be shown in a plain box, nor
/// a plain box keep a password's history.
///
/// Nothing of a password stays behind in memory the box lets go of: each
/// change zeroizes the value it replaces, in its own buffer, and the copy
/// the change brought once it is taken in; dropping the box zeroizes its
/// value; [`take`](Self::take) hands the value over and leaves the box
/// empty
pub struct PasswordBox {
    value: String,
    pub(crate) place: Place,
}

impl Default for PasswordBox {
    fn default() -> Self {
        Self {
            value: String::new(),
            place: Place::new(Span::default()),
        }
    }
}

impl PasswordBox {
    /// An empty password box
    pub fn new() -> Self {
        Self::default()
    }

    /// The value
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Does `action`: the widget's edit; Undo and Redo do nothing, there
    /// being no history
    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Edit(edit) => {
                let edited = self.place.edited(&edit, &self.value);
                replace_zeroized(&mut self.value, &edited.value);
                self.place = edited.place;
            }
            Action::Undo | Action::Redo => {}
        }
    }

    /// The value set by the app (a password cleared once used), the caret
    /// at `caret`
    pub fn set(&mut self, text: &str, caret: Caret) {
        self.value.zeroize();
        self.value.push_str(text);
        self.place = Place::changed(span_for(text, caret));
    }

    /// The value, handed over (to what checks it): the box is empty again,
    /// keeping nothing of it, and the field's caret goes to its start
    pub fn take(&mut self) -> String {
        self.place = Place::changed(Span::at(0));
        std::mem::take(&mut self.value)
    }

    /// The whole of the value's buffer, its spare capacity too, for the
    /// tests of what a change leaves in it; only once a change has
    /// zeroized the buffer is all of it written
    #[cfg(test)]
    pub(crate) fn buffer(&self) -> &[u8] {
        // SAFETY: the pointer and capacity are the String's own allocation;
        // the tests call this only after a change zeroized the whole
        // capacity (`replace_zeroized`, `set`), so every byte of it is written
        unsafe { std::slice::from_raw_parts(self.value.as_ptr(), self.value.capacity()) }
    }
}

impl Drop for PasswordBox {
    fn drop(&mut self) {
        self.value.zeroize();
    }
}

/// `slot` holds `new` in place of what it held: what it held is zeroized
/// first, the whole of its buffer, so that growing it leaves zeros behind;
/// then `new` is copied in, which is wiped where it is let go of
fn replace_zeroized(slot: &mut String, new: &Zeroizing<String>) {
    slot.zeroize();
    slot.push_str(new);
}

impl Deref for PasswordBox {
    type Target = str;

    fn deref(&self) -> &str {
        &self.value
    }
}

impl std::fmt::Debug for PasswordBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasswordBox")
            .field("value", &"(hidden)")
            .finish()
    }
}
