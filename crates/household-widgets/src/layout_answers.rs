// SPDX-License-Identifier: GPL-3.0-only

//! One answer per question per pass: within one layout pass of a root list
//! of stages, each different question about a leaf's size is put to its
//! native view once.
//!
//! **Why.** The engine asks a leaf its size through the host's one question
//! (`household_layout::Host::size`), and answering it means building the
//! leaf's native view and laying it out with fresh state
//! (`measure_element_in`). The engine asks freely: a part is measured by
//! the root, again by the row or column that holds it, again for each stage
//! that is tried, and an own root measures its first and last stage and
//! then plans the stages it tries. Most of those are the same question.
//! Answered once each, a leaf costs its different questions and the one
//! build that shows it, whatever the stages and lists round it.
//!
//! **A question** is: which leaf, at which level, within which offer
//! (`household_layout::Offer`: the kind of offer, and its width and height
//! compared bit for bit). Two questions that differ in any of these are
//! put separately.
//!
//! **Which leaf** is the leaf's own number, given when the child is made
//! (`child`, `scroll_child`) and shared by its clones, as the view factory
//! is. A number is never given twice, so it means the same leaf wherever it
//! is asked: in two stages of the root list that hold clones of one child,
//! in the first and last stage of an own root and again when its stages
//! are planned, or several times within one stage. Two children made by two
//! calls are two leaves, even when their views would be alike: nothing here
//! compares views. (The address of the view factory would not do: a child
//! made and dropped while another leaf is measured can leave its address to
//! the next one made.)
//!
//! **A pass** is one call of `layout` on the outermost list of stages
//! (`ResponsiveLevels`), and it is the scope of an answer. The answers are
//! made during the pass and dropped when it ends; nothing is kept for the
//! next. A list of stages laid out inside a leaf's view while that pass is
//! under way is part of it, and asks within it.
//!
//! **Why an answer is good, and until when.** A question is answered by
//! building the view anew and laying it out with fresh state. Within a pass
//! the renderer is one and no message is handled, so the same factory at
//! the same level builds the same view, and the same view within the same
//! offer has the same size: as long as nothing the view reads has changed.
//! Measuring changes nothing that a view's size is read from, by its
//! contract (`is_speculative`: the layout of a disposable measurement
//! records no geometry). It is not true that nothing at all is written
//! inside a measurement: building a `scroll_list` brings its geometry up to
//! the revision it is given, which every build does and which does nothing
//! the second time at the same revision; and diffing a declared menu
//! source while its menu is open stores the declaration for that menu,
//! which no view's layout reads. Neither changes an answer. The one thing
//! in a pass that may change what a view reads is a *live* layout: a stage
//! laid out in the tree that is kept, where a view that keeps geometry
//! between layouts (a virtualised list's item extents) records what it
//! found.
//!
//! For the list that owns the pass, a live layout ends the matter one way
//! or the other. When its stage is accepted the pass is over. When it is
//! refused, the pass goes on to the next stage with that state changed, so
//! the answers given before it are dropped there (`forget`) and the next
//! stage asks again. A list that joined the pass and refuses a stage of
//! its own in the kept tree drops them likewise. So an answer is never
//! used after a stage was *refused by a list* that had laid it out in the
//! kept tree, and a pass with no refusal builds exactly what it did. (A
//! component shown at a fixed level, `Child::view`, can also find its live
//! layout disagreeing with its plan; it is no list, has no next stage and
//! drops nothing, and what follows is as for an accepted layout, below.)
//!
//! An answer can be used after a live layout that was *accepted*, by a list
//! that joined the pass: where the owner's stage holds two nested lists
//! showing the same view, the first can be accepted live and record a new
//! extent, and the pass goes on to the second, which is given the answer
//! from before. Nothing is decided on it unchecked: the owner's stage was
//! planned from that same answer, and every view is checked against its
//! plan when it is shown, so a view that no longer agrees refuses its
//! stage there, and the next pass asks afresh.
//!
//! A list that refuses a stage while it is itself being measured drops
//! nothing: its tree is disposable, nothing was recorded in it, and the
//! answers still hold.
//!
//! A view factory must not change what it builds during a layout, which
//! was already required of it: a measurement is disposable, and the view
//! that is shown must lay out as the one that was measured did.
//!
//! Outside a pass nothing is shared: a part asked directly (`Child::query`,
//! `Child::query_at`), a pop-up or a hover card choosing its stage
//! (`choose_attached`, `choose_hover`), and a child shown through
//! `Child::view` put every question to the view, as before.
//!
//! **What is not shared.** The build that shows a leaf is not a question:
//! a committed stage builds each of its leaves once more, to be laid out in
//! the live tree and verified against its plan. So the least a leaf costs in
//! a pass is its different questions and one, and a scroller that grows on
//! both axes, which is asked nothing (`household_layout::Child::boundary`),
//! costs one.
//!
//! **An example.** A row of a label and a button is in both stages of a
//! root list, as clones: beside a side panel, and alone. In a room too
//! narrow for the first stage, the label is asked its size in unbounded
//! room when the first stage is measured, when the second stage is, and
//! when its row in the second stage is: one question, answered once. In the
//! second stage it is then asked the height it needs at the width it is
//! allocated: a second question. Then it is built to be shown. Three
//! builds, where there were five.

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// One question about a leaf's size, as the module's documentation
/// defines it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Question {
    /// The leaf's own number.
    pub(super) leaf: u64,
    pub(super) level: Level,
    /// Whether the offer is of the height the leaf needs
    /// (`Offer::NeededHeight`) or of a height to be laid out in.
    pub(super) needed_height: bool,
    /// The offer's width and height, bit for bit.
    pub(super) room: [u32; 2],
}

thread_local! {
    /// The last number given to a leaf on this thread.
    static MADE: Cell<u64> = const { Cell::new(0) };
    /// The last number given to a pass on this thread.
    static OPENED: Cell<u64> = const { Cell::new(0) };
    /// The pass under way on this thread, or none outside one.
    static PASS: RefCell<Option<Answers>> = const { RefCell::new(None) };
}

/// What is known of a pass while it is under way.
struct Answers {
    /// Its number, which no other pass on this thread has ([`pass`]).
    number: u64,
    given: HashMap<Question, Size>,
}

impl Answers {
    fn new() -> Self {
        let number = OPENED.get().wrapping_add(1);
        OPENED.set(number);
        Self {
            number,
            given: HashMap::new(),
        }
    }
}

/// The widgets' leaf: its view factory, the number it is known by, and,
/// for a leaf that is a value (`crate::view::Leaf`), what its answers are
/// kept under between passes.
pub(super) struct LeafView<'a, Message> {
    view: ViewFactory<'a, Message>,
    number: u64,
    value: Option<Value>,
}

/// What stands for a leaf that is a value, in the answers kept between
/// passes: its type and its value, hashed together to 128 bits
/// (`crate::view::leaf`), and the levels at which its form changes
/// (`crate::view::Leaf::forms`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Value {
    pub(crate) hash: u128,
    pub(crate) forms: &'static [Level],
}

impl Value {
    /// The form drawn at `level`: the last level of `forms` that is not
    /// above it, and `Preferred` when there is none. A leaf with one form
    /// has the same form at every level, so it is asked once for all of
    /// them.
    pub(crate) fn form(self, level: Level) -> Level {
        self.forms
            .iter()
            .copied()
            .filter(|form| *form <= level)
            .max()
            .unwrap_or(Level::Preferred)
    }
}

// Written by hand: a derived `Clone` would ask for `Message: Clone`. A
// clone is the same leaf, with the same number.
impl<Message> Clone for LeafView<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            view: self.view.clone(),
            number: self.number,
            value: self.value,
        }
    }
}

impl<'a, Message> LeafView<'a, Message> {
    /// A new leaf, with a number no other leaf on this thread has had.
    pub(super) fn new(view: ViewFactory<'a, Message>) -> Self {
        let number = MADE.with(|made| {
            let number = made.get().wrapping_add(1);
            made.set(number);
            number
        });
        Self {
            view,
            number,
            value: None,
        }
    }

    /// A new leaf that is a value: its answers are kept under `value`
    /// between passes, and `view` is given the form for the level
    /// (`Value::form`), never the level itself.
    pub(super) fn of_value(view: ViewFactory<'a, Message>, value: Value) -> Self {
        Self {
            value: Some(value),
            ..Self::new(view)
        }
    }

    /// The leaf's own number, which tests name a leaf's questions by.
    #[cfg(test)]
    pub(super) fn number(&self) -> u64 {
        self.number
    }

    /// The leaf's native view at `level`, built anew, told what stands `beside`
    /// the control in it. To be measured it is told nothing: no size follows
    /// from that.
    pub(super) fn build(&self, level: Level, beside: &Beside) -> Element<'a, Message> {
        let form = self.value.map_or(level, |value| value.form(level));
        (self.view)(form, beside)
    }

    /// The leaf's size at `level` within `offer`: the answer already given
    /// to this question in the pass under way, or else measured by building
    /// the view and laying it out with fresh state, and kept for the rest
    /// of the pass.
    pub(super) fn size(&self, level: Level, renderer: &Renderer, offer: Offer) -> Size {
        let (room, needed_height) = match offer {
            Offer::NeededHeight(room) => (room, true),
            Offer::OfferedHeight(room) => (room, false),
        };
        let question = Question {
            leaf: self.number,
            level,
            needed_height,
            room: [room.width.to_bits(), room.height.to_bits()],
        };
        // A leaf that is a value: the answer kept under its value, its
        // form and the offer, from this pass or an earlier one. Only within
        // a pass, which is where the surroundings were looked at.
        let kept = self.value.filter(|_| in_pass()).map(|value| KeptQuestion {
            value: value.hash,
            form: value.form(level),
            needed_height,
            room: question.room,
        });
        let answer = match &kept {
            Some(kept) => kept_answer(kept),
            None => answered(&question),
        };
        if let Some(size) = answer {
            return size;
        }
        #[cfg(test)]
        MEASURED.with(|measured| measured.borrow_mut().push(question));
        // No borrow of the pass is held here: measuring this view may ask
        // the leaves inside it.
        let size = measure_element_in(
            || self.build(level, &Beside::default()),
            renderer,
            toolkit_size(room),
            needed_height,
        );
        match kept {
            Some(kept) => keep_between_passes(kept, size),
            None => keep(question, size),
        }
        size
    }
}

/// The number of the pass under way on this thread, or none outside one. What
/// is measured of a part is good for as long as this is the same.
pub(super) fn pass() -> Option<u64> {
    PASS.try_with(|pass| Some(pass.try_borrow().ok()?.as_ref()?.number))
        .ok()
        .flatten()
}

/// Whether a pass is under way on this thread.
fn in_pass() -> bool {
    pass().is_some()
}

// Answers kept between passes, for leaves that are values.
//
// The answers above are known by the leaf's number, which is new each time
// the view is built, so they end with the pass. A leaf that is a value
// (`crate::view::Leaf`) is known by its value instead, and its size is a
// function of that value, its form, the offer and its surroundings and of
// nothing else (`crate::view::check` tests a leaf for it). So its answers
// are kept here from one pass to the next, under exactly those:
//
// - the value and the form and the offer are the entry's key;
// - the surroundings (`surroundings`) are the whole store's: when a pass
//   opens under other surroundings than the last one, the store is emptied.
//
// Nothing an app writes is in the key: no name, no revision, no position.
// Two leaves with the same value share an entry. A changed value is another
// entry, so an answer cannot be stale; the old one is not asked for again
// and goes by the rule below.
//
// **Only sizes are kept.** What is shown is built fresh on every pass.
//
// **The store is bounded.** Each entry remembers the last pass that used
// it. Every `SWEEP` passes, the entries that no pass has used for `IDLE`
// passes are dropped. So the store holds at most what the last
// `IDLE + SWEEP` passes used. Passes, not time: a window has one pass per
// list of stages at its root each time it is laid out, so `IDLE` is many
// frames' worth for any page, and an app that is not laying out keeps what
// it has.
//
// **A refused stage drops nothing here** (`forget` is for the answers of
// the pass). A kept answer does not depend on what a live layout recorded,
// because a view that records geometry is not a function of its value and
// is not a leaf of this kind.

/// The passes an answer is kept for after the last pass that used it.
const IDLE: u64 = 256;
/// How often, in passes, unused answers are looked for.
const SWEEP: u64 = 64;

/// One question about a leaf that is a value.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct KeptQuestion {
    value: u128,
    form: Level,
    needed_height: bool,
    room: [u32; 2],
}

#[derive(Default)]
struct Kept {
    /// What the answers were given under (`surroundings`).
    surroundings: u64,
    /// The number of the pass under way, or of the last one.
    pass: u64,
    /// Each answer, and the last pass that used it.
    answers: HashMap<KeptQuestion, (Size, u64)>,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
}

/// Everything else a leaf's size can depend on, as one number: the
/// renderer's font and text size, which a text that names none is set in;
/// what the kit's own texts are set in
/// (`crate::text_style::in_force`: the toolkit's interface and monospace
/// fonts, the fonts loaded, and the interface size); and the theme's
/// spacing steps, which follow the desktop's Density setting. The scale of
/// the display is not in it: sizes here are in logical pixels.
///
/// The kit takes no space from the theme: its steps are constants
/// (`crate::spacing`). But a leaf may hold a widget of the toolkit's,
/// which takes the theme's steps inside itself, so a size kept under one
/// setting is wrong under another.
///
/// The scrolling list keeps its items' extents under the same number
/// (`scroll_list_geometry.rs`, `set_cross`): an item is a view of the
/// application's, and how high it is depends on all of this.
pub(crate) fn surroundings(renderer: &Renderer) -> u64 {
    use cosmic::iced::advanced::text::Renderer as _;
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    // The renderer's font and text size, which a text is set in where
    // neither the widget nor the toolkit names one
    // (`a_kept_answer_does_not_outlast_the_renderers_font`,
    // `a_kept_answer_does_not_outlast_the_renderers_text_size`). They are
    // set once at start.
    renderer.default_font().hash(&mut hasher);
    renderer.default_size().0.to_bits().hash(&mut hasher);
    // What a text made from a style is set in, which changes while the
    // app runs.
    crate::text_style::in_force().hash(&mut hasher);
    // What a widget of the toolkit's inside a leaf is spaced by, which the
    // desktop's settings change while the app runs
    // (`tests/toolkit_spacing.rs`).
    #[expect(
        clippy::disallowed_methods,
        reason = "the kit takes no space from the theme: it asks whether a toolkit widget's has changed"
    )]
    let toolkit = cosmic::theme::spacing();
    [
        toolkit.space_none,
        toolkit.space_xxxs,
        toolkit.space_xxs,
        toolkit.space_xs,
        toolkit.space_s,
        toolkit.space_m,
        toolkit.space_l,
        toolkit.space_xl,
        toolkit.space_xxl,
        toolkit.space_xxxl,
    ]
    .hash(&mut hasher);
    hasher.finish()
}

/// A pass opens: count it, empty the store if the surroundings changed,
/// and from time to time drop what has not been used (the rule above).
fn begin_kept_pass(surroundings: u64) {
    let _ = KEPT.try_with(|kept| {
        let Ok(mut kept) = kept.try_borrow_mut() else {
            return;
        };
        if kept.surroundings != surroundings {
            kept.surroundings = surroundings;
            kept.answers.clear();
        }
        kept.pass = kept.pass.wrapping_add(1);
        let pass = kept.pass;
        if pass % SWEEP == 0 {
            kept.answers
                .retain(|_, (_, used)| pass.wrapping_sub(*used) <= IDLE);
        }
    });
}

/// The answer kept for `question`, marked as used by the pass under way.
fn kept_answer(question: &KeptQuestion) -> Option<Size> {
    KEPT.try_with(|kept| {
        let mut kept = kept.try_borrow_mut().ok()?;
        let pass = kept.pass;
        let (size, used) = kept.answers.get_mut(question)?;
        *used = pass;
        Some(*size)
    })
    .ok()
    .flatten()
}

/// Keep `size` as the answer to `question`, used by the pass under way.
fn keep_between_passes(question: KeptQuestion, size: Size) {
    let _ = KEPT.try_with(|kept| {
        if let Ok(mut kept) = kept.try_borrow_mut() {
            let pass = kept.pass;
            kept.answers.insert(question, (size, pass));
        }
    });
}

/// How many answers are kept on this thread, and a way to drop them all:
/// for the tests of the bound and for tests that count a first pass.
#[cfg(test)]
pub(crate) fn kept_len() -> usize {
    KEPT.with(|kept| kept.borrow().answers.len())
}

/// The most passes an answer outlasts its last use by.
#[cfg(test)]
pub(crate) const KEPT_FOR: u64 = IDLE + SWEEP;

#[cfg(test)]
pub(crate) fn drop_kept() {
    KEPT.with(|kept| kept.borrow_mut().answers.clear());
}

/// The answer given to `question` in the pass under way, if there is a pass
/// and the question was put in it.
fn answered(question: &Question) -> Option<Size> {
    PASS.try_with(|pass| {
        let pass = pass.try_borrow().ok()?;
        pass.as_ref()?.given.get(question).copied()
    })
    .ok()
    .flatten()
}

/// Keep `size` as the answer to `question` for the rest of the pass under
/// way; outside a pass, nothing is kept.
fn keep(question: Question, size: Size) {
    // A thread that is ending, or a borrow already held, keeps nothing:
    // the question is then put again, which is only slower.
    let _ = PASS.try_with(|pass| {
        if let Ok(mut pass) = pass.try_borrow_mut()
            && let Some(answers) = pass.as_mut()
        {
            answers.given.insert(question, size);
        }
    });
}

/// Drop every answer given so far in the pass under way, which stays open:
/// a stage that was laid out in the kept tree has been refused, and what
/// it recorded may have changed what a view answers (the module's
/// documentation). Not called for a refusal inside a disposable
/// measurement.
/// Outside a pass there is nothing to drop.
pub(super) fn forget() {
    let _ = PASS.try_with(|pass| {
        if let Ok(mut pass) = pass.try_borrow_mut()
            && let Some(answers) = pass.as_mut()
        {
            *answers = Answers::new();
        }
    });
}

/// A layout pass, open for as long as this lives (`Pass::open`).
pub(crate) struct Pass {
    /// Whether this opened the pass, and so ends it. A list of stages laid
    /// out while a pass is under way joins that pass and ends nothing.
    opened: bool,
}

impl Pass {
    /// Open a pass, unless one is under way on this thread: the outermost
    /// list of stages opens it, and its answers are dropped when the value
    /// returned is.
    pub(crate) fn open(renderer: &Renderer) -> Self {
        #[cfg(test)]
        if !SHARING.get() {
            return Self { opened: false };
        }
        let opened = PASS
            .try_with(|pass| match pass.try_borrow_mut() {
                Ok(mut pass) if pass.is_none() => {
                    *pass = Some(Answers::new());
                    true
                }
                Ok(_) | Err(_) => false,
            })
            .unwrap_or(false);
        if opened {
            begin_kept_pass(surroundings(renderer));
        }
        Self { opened }
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        if self.opened {
            let _ = PASS.try_with(|pass| {
                if let Ok(mut pass) = pass.try_borrow_mut() {
                    *pass = None;
                }
            });
        }
    }
}

// For the tests of this file's guarantee (`layout_answers_tests.rs`): a
// record of every question that was put to a view, and a way to lay out
// with nothing shared, to compare every box with and without.
#[cfg(test)]
thread_local! {
    /// Every question put to a native view on this thread since the record
    /// was last taken, in order: one entry for each measurement made.
    pub(super) static MEASURED: RefCell<Vec<Question>> = const { RefCell::new(Vec::new()) };
    /// Whether a list of stages opens a pass. Off, every question is put
    /// to the view, as before there were passes.
    pub(super) static SHARING: Cell<bool> = const { Cell::new(true) };
}
