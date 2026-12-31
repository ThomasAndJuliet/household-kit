// SPDX-License-Identifier: GPL-3.0-only

//! A window's toasts: a few words about what was done, with an Undo where it can be
//! undone, and the end of what the person asked for ([`Toasts`]).
//!
//! This module knows which there are, which are shown and what each of them can still do.
//! It names nothing of the toolkit and reads no clock. How they look, and how long each
//! has been seen, is the window's to see to
//! ([`Mount::toasts`](crate::window::Mount::toasts)).

use household_tones::Meaning;
use std::collections::{BTreeMap, btree_map::Entry};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How many are shown at the most
const MOST: usize = 5;
/// How long what was done is shown, and how long where it can be undone
const LASTS: Duration = Duration::from_secs(5);
const LASTS_WITH_UNDO: Duration = Duration::from_secs(10);

/// The toasts of one window. `Undo` is the application's own: what puts back what was
/// done.
///
/// A window has one, and a toast goes to the window in which the act was done.
///
/// ```
/// use household_widgets::toasts::{ToastEvent, Toasts};
/// use household_widgets::view::Meaning;
///
/// enum Undo {
///     Tree(String),
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Fell(usize),
///     Toast(ToastEvent),
/// }
///
/// struct Harbour {
///     trees: Vec<String>,
///     toasts: Toasts<Undo>,
/// }
///
/// impl Harbour {
///     fn update(&mut self, message: Message) {
///         match message {
///             Message::Fell(at) => {
///                 let tree = self.trees.remove(at);
///                 let words = format!("Felled the {tree}");
///                 self.toasts.done(words, Some(Undo::Tree(tree)));
///             }
///             Message::Toast(event) => {
///                 if let Some(Undo::Tree(tree)) = self.toasts.update(event) {
///                     self.trees.push(tree);
///                 }
///             }
///         }
///     }
///
///     fn count_failed(&mut self, report: String) {
///         let words = "The trees could not be counted";
///         self.toasts.ended("count", Meaning::Failure, words).details(report);
///     }
/// }
/// ```
///
/// **The act is done before the toast says so.** The toast owns the `Undo`, and when the
/// toast goes that goes too: it is had once at the most, and costs nothing to drop.
///
/// **A toast is never the only place that says what a person must act on**: it can be
/// closed, and others can push it out of sight. What must be answered is a
/// [`Dialog`](crate::view::Dialog), and what is wrong is shown where it is wrong.
#[derive(Debug)]
pub struct Toasts<Undo> {
    /// The oldest first, as the numbers go up
    toasts: BTreeMap<Number, Toast<Undo>>,
}

/// What a person, or the time, has done with a toast. It goes to [`Toasts::update`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastEvent(pub(crate) Did);

/// Which toast. No two of a process have one number, so that an event of one window's
/// toasts does nothing to another's
pub(crate) type Number = u64;

fn next_number() -> Number {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Which toast, as it was when it said one thing. What has ended can say another later,
/// and what a person did about the first is not meant for that
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Which {
    pub(crate) number: Number,
    /// How often it has been changed
    revision: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    /// It was shown for as long as it lasts, or was pushed out and nothing holds it
    RanOut(Number),
    Undone(Number),
    /// There is room for it in the window from now on, or there is none
    HasRoom(Number, bool),
    Closed(Which),
    /// Its details are shown from now on, or hidden
    Opened(Which, bool),
    /// Its details are on the clipboard
    Copied(Which),
}

#[derive(Debug)]
pub(crate) struct Toast<Undo> {
    pub(crate) number: Number,
    pub(crate) words: String,
    pub(crate) says: Says<Undo>,
    /// Of what has ended: nothing else is given any
    pub(crate) details: Details,
    revision: u32,
    /// The window has room for it, as far as it has said
    pub(crate) has_room: bool,
}

/// What a toast is about
#[derive(Debug)]
pub(crate) enum Says<Undo> {
    Done {
        undo: Option<Undo>,
        /// Newer ones have its place: it is not shown again. It is kept until the window
        /// says that it has gone from there, as its Undo can be pressed just now
        is_pushed_out: bool,
    },
    Ended {
        key: String,
        meaning: Meaning,
    },
}

/// What more there is to read of what has ended, where there is more
#[derive(Debug, Default)]
pub(crate) struct Details {
    pub(crate) text: Option<String>,
    /// The person has asked for them. They stay so where the text becomes another
    pub(crate) are_open: bool,
    /// What was put on the clipboard last
    copied: Option<String>,
}

impl Details {
    /// Whether what there is to read is what was copied
    pub(crate) fn are_copied(&self) -> bool {
        self.text.is_some() && self.text == self.copied
    }
}

impl<Undo> Toast<Undo> {
    fn new(number: Number, words: String, says: Says<Undo>) -> Self {
        Self {
            number,
            words,
            says,
            details: Details::default(),
            revision: 0,
            has_room: true,
        }
    }

    /// This one, saying what it says now
    pub(crate) fn which(&self) -> Which {
        Which {
            number: self.number,
            revision: self.revision,
        }
    }

    /// How long it is shown, where it goes by itself
    pub(crate) fn lasts(&self) -> Option<Duration> {
        match &self.says {
            Says::Done { undo: None, .. } => Some(LASTS),
            Says::Done { undo: Some(_), .. } => Some(LASTS_WITH_UNDO),
            Says::Ended { .. } => None,
        }
    }

    pub(crate) fn is_pushed_out(&self) -> bool {
        matches!(
            self.says,
            Says::Done {
                is_pushed_out: true,
                ..
            }
        )
    }
}

impl<Undo> Default for Toasts<Undo> {
    fn default() -> Self {
        Self {
            toasts: BTreeMap::new(),
        }
    }
}

impl<Undo> Toasts<Undo> {
    /// None yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Something was done, as `words` say ("Felled the elm"), and `undo` puts it back,
    /// where that can be. It goes by itself after 5 seconds, or 10 with an Undo.
    pub fn done(&mut self, words: impl Into<String>, undo: Option<Undo>) {
        self.make_room();
        let is_pushed_out = false;
        let says = Says::Done {
            undo,
            is_pushed_out,
        };
        let number = next_number();
        let toast = Toast::new(number, words.into(), says);
        self.toasts.insert(number, toast);
    }

    /// Something that the person asked for has ended, or has failed, as `words` say. It
    /// stays until the person closes it.
    ///
    /// `key` says what has ended. Where one with that key is shown, it is changed in its
    /// place and none is added: "Cannot reach the harbour" becomes "Reached the harbour".
    /// One that is out of sight, behind newer ones or for want of room, comes back as the
    /// newest.
    pub fn ended(
        &mut self,
        key: impl Into<String>,
        meaning: Meaning,
        words: impl Into<String>,
    ) -> Ended<'_> {
        let (key, words) = (key.into(), words.into());
        let is_it = |toast: &Toast<Undo>| matches!(&toast.says, Says::Ended { key: its, .. } if *its == key);
        let in_sight = self.shown().find(|toast| toast.has_room && is_it(toast));
        let in_sight = in_sight.map(|toast| toast.number);
        let number = in_sight.unwrap_or_else(|| {
            // One that waits gives way to this
            self.toasts.retain(|_, toast| !is_it(toast));
            self.make_room();
            next_number()
        });
        let says = Says::Ended { key, meaning };
        let toast = match self.toasts.entry(number) {
            Entry::Vacant(place) => place.insert(Toast::new(number, words, says)),
            Entry::Occupied(place) => {
                let toast = place.into_mut();
                toast.revision = toast.revision.wrapping_add(1);
                toast.details.text = None;
                (toast.words, toast.says) = (words, says);
                toast
            }
        };
        Ended(&mut toast.details)
    }

    /// What the window sent. The `Undo` of a toast is given back where the person asked
    /// for it, once and never after: what was done is to be put back.
    #[must_use = "the act that a person took back is to be put back"]
    pub fn update(&mut self, event: ToastEvent) -> Option<Undo> {
        match event.0 {
            Did::RanOut(number) => {
                self.toasts.remove(&number);
            }
            Did::Undone(number) => {
                if let Says::Done { undo, .. } = self.toasts.remove(&number)?.says {
                    return undo;
                }
            }
            Did::HasRoom(number, has_room) => self.toasts.get_mut(&number)?.has_room = has_room,
            Did::Closed(which) => {
                let number = self.as_it_was(which)?.number;
                self.toasts.remove(&number);
            }
            Did::Opened(which, opens) => self.as_it_was(which)?.details.are_open = opens,
            Did::Copied(which) => {
                let details = &mut self.as_it_was(which)?.details;
                details.copied.clone_from(&details.text);
            }
        }
        None
    }

    /// The toast, where it says still what it said then
    fn as_it_was(&mut self, which: Which) -> Option<&mut Toast<Undo>> {
        let toast = self.toasts.get_mut(&which.number);
        toast.filter(|toast| toast.which() == which)
    }

    /// Another is about to come. Of those that are then behind the newest five, what would
    /// have run out is not shown again, and what lasts waits there
    fn make_room(&mut self) {
        let toasts = self.toasts.values_mut().rev();
        let shown = toasts.filter(|toast| !toast.is_pushed_out());
        for behind in shown.skip(MOST - 1) {
            if let Says::Done { is_pushed_out, .. } = &mut behind.says {
                *is_pushed_out = true;
            }
        }
    }

    /// All that there are, the newest first, and whether each is behind the newest five:
    /// one that waits there, or was pushed out and has not been let go by the window
    pub(crate) fn all(&self) -> impl Iterator<Item = (&Toast<Undo>, bool)> {
        let mut shown = 0;
        self.toasts.values().rev().map(move |toast| {
            let is_behind = toast.is_pushed_out() || shown == MOST;
            shown += usize::from(!is_behind);
            (toast, is_behind)
        })
    }

    /// Those that are shown where there is room, the newest first
    pub(crate) fn shown(&self) -> impl Iterator<Item = &Toast<Undo>> {
        let shown = self.all().filter(|(_, is_behind)| !is_behind);
        shown.map(|(toast, _)| toast)
    }
}

/// What has just ended, for what more there is to say of it ([`Toasts::ended`]).
///
/// It has no time, as a failure never goes by itself, and nothing to undo:
///
/// ```compile_fail,E0599
/// use household_widgets::{toasts::Toasts, view::Meaning};
///
/// let mut toasts = Toasts::<()>::new();
/// toasts.ended("count", Meaning::Failure, "Not counted").undo(());
/// ```
pub struct Ended<'a>(&'a mut Details);

impl Ended<'_> {
    /// With `details` to read and to copy: a report, the output of a command. They are
    /// hidden until the person asks for them. Empty details are none.
    pub fn details(self, details: impl Into<String>) {
        let details = details.into();
        self.0.text = (!details.trim().is_empty()).then_some(details);
    }
}

#[cfg(test)]
#[path = "toasts_tests.rs"]
mod tests;
