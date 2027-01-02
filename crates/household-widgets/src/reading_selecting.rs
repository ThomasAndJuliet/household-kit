// SPDX-License-Identifier: GPL-3.0-only

//! What is selected to be read: one selection in a window, in one text or through
//! several that are read together.
//!
//! # Whose it is
//!
//! The window's, as its open menu is ([`Selecting`], kept with the window's other state).
//! It is no message, no field of an application's, and nothing in the texts: they are
//! asked. The root of the window hears the pointer and the keys for it
//! (`crate::window_layers`), before the view does and after it ([`Selecting::hears`],
//! [`Selecting::heard`]), and hands over the one way to ask ([`Texts`]): an operation
//! that goes through everything that is shown. First it looks which texts there are and
//! where ([`Look`]); then it puts questions to some of them by their keys ([`Ask`]).
//! While nothing is pressed nothing is asked.
//!
//! # What can be selected
//!
//! Every text that is read, and nobody says so of one. What is round a text says what it
//! is for the texts in it ([`Around`]): something that is pressed or dragged has the
//! name of a control in it, which is not read; in a row that can be chosen Ctrl and Shift
//! choose rows; and texts that are read together are one **region**, in which a drag goes
//! from one to the next. Else each text is a region by itself.
//!
//! A drag past the edge of the scroller that it began in scrolls that, for as long as the
//! pointer is there.
//!
//! # A press on letters is held
//!
//! A press on the letters of a text that is read does not go on to the view: it may begin
//! a selection, and then it is the window's alone. So whatever has the keyboard keeps it,
//! a text box of the kit's and one of anybody else's, and what is round the text (the
//! header that a window is dragged by) does not begin a drag of its own.
//!
//! Where the button is let go with nothing selected it was a click and no more
//! ([`Selecting::lets_go`]), and the view is given the press and the release then, at that
//! place, as if no letters were there. A row takes it, or an application's own area for
//! the pointer, and the keys go where a press beside the letters sends them.
//!
//! # Copying
//!
//! Ctrl+C copies it where nobody in the view takes that key: a text box does that has
//! something selected itself, and so does a terminal. A menu that a right press on a text
//! that is read opens has *Copy*, whoever's menu it is; where nobody has one there, the
//! window's own opens with that alone ([`source`]).
//!
//! # When it goes
//!
//! With a press on any text that is read; with Escape, where nothing else takes it; and
//! when a text in it changes before the end of what is selected there, or is not there
//! any more. That is looked at once after each layout ([`Selecting::looks_again`]), among
//! what nothing covers: a dialog that opens ends what was selected under it. A text that
//! only grows at its end keeps it. An item of a list that is scrolled out of sight is not
//! built, and is in it still, with its words: what was selected is copied whole.
//!
//! # What a drag costs
//!
//! The texts are looked at once, and again after a layout or where something scrolled. So
//! a pointer that moves takes one operation through the view, which asks the text under it
//! for its passage and its words, and those that it passed for theirs.

use super::passage::{Passage, Place};
use super::{Key, Unit};
use crate::answering::{DOUBLE_CLICK_DISTANCE, DOUBLE_CLICK_TIME};
use crate::focus::{LeavesTheFocus, RevealTarget, leaves_the_focus};
use crate::forward::InChild;
use crate::frames;
use crate::list_state::ItemsOf;
use crate::said::Name;
use crate::scroll::SCROLLBAR_WIDTH;
use cosmic::iced::advanced::widget::operation::{self, scrollable::AbsoluteOffset};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Shell, Widget, clipboard, layout, mouse, overlay, renderer,
};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard, window};
use cosmic::{Element, Renderer, Theme};
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::Instant;

/// Takes an operation through everything that is shown
pub(crate) type Texts<'t> = &'t mut dyn FnMut(&mut dyn Operation);

// --- What the texts and what is round them say ----------------------------------

/// What something is for the texts in it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Around {
    /// It is pressed or dragged: they are its name
    Pressed,
    /// It is a row that Ctrl and Shift with a click choose
    Chosen,
    /// They are read together ([`together`])
    Together,
    /// It lies over others, which are not seen where it is: a heading that stays in view
    Over,
    /// An application is told what is selected in it ([`super::passage`])
    Told,
}

/// What is said to an operation before the texts in such a thing, and after them
pub(super) enum Edge {
    Begins(Around),
    Ends,
}

/// Has `operation` go through what is in something at `bounds`, as `inside` does, and
/// tells it what that is for its texts
pub(crate) fn within(
    around: Option<Around>,
    bounds: Rectangle,
    operation: &mut dyn Operation,
    inside: impl FnOnce(&mut dyn Operation),
) {
    let Some(around) = around else {
        return inside(operation);
    };
    operation.custom(None, bounds, &mut Edge::Begins(around));
    inside(operation);
    operation.custom(None, bounds, &mut Edge::Ends);
}

/// `content`, whose texts are read together
struct Together<'a, Message> {
    content: Element<'a, Message>,
}

/// `content` as one region: a selection in it goes from one text to the next
/// (`crate::view::IntoPart::read_together`)
pub(crate) fn together<'a, Message: 'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    Element::new(Together { content })
}

impl<Message> Widget<Message, Theme, Renderer> for Together<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        within(
            Some(Around::Together),
            layout.bounds(),
            operation,
            |operation| {
                let content = self.content.as_widget_mut();
                content.operate_in(&mut tree.children, layout, renderer, operation);
            },
        );
    }
}

/// What a text is asked
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wants {
    /// The passage of this unit round the place nearest to a point
    Place(Point, Unit),
    /// What it says in a passage, which may reach past its end
    Words(Range<usize>),
    /// What it says from this passage to the one of this unit nearest to a point, both of
    /// them whole
    AsFarAs(Point, Unit, Range<usize>),
    /// The boxes of the letters of a passage, which may reach past its end
    Lines(Range<usize>),
}

/// What a text answers
#[derive(Clone, Debug)]
pub(crate) enum Says {
    Place {
        passage: Range<usize>,
        /// The point is on its letters, and not beside them in its box
        on_letters: bool,
    },
    Words {
        passage: Range<usize>,
        words: String,
        /// Its source as far as the end of the passage
        until: String,
    },
    /// A box for each line, where the text is laid out
    Lines(Vec<Rectangle>),
}

/// A text hands this to every operation ([`Operation::custom`]), with its box, and one
/// that has a question for it puts it in
pub(crate) struct Asked {
    pub(crate) key: Key,
    pub(crate) wants: Option<Wants>,
}

/// The answer, which the text hands over next
pub(crate) struct Answer(pub(crate) Option<Says>);

// --- Looking and asking ---------------------------------------------------------

/// Where something is that [`Look`] finds
#[derive(Clone, Debug)]
struct Placed {
    /// Its box as it is laid out
    laid: Rectangle,
    /// How far the scrollers round it have moved it from there
    moved: Vector,
    /// What of the window the scrollers round it leave it, where there are any
    clip: Option<Rectangle>,
    /// The scroller that it is in, the innermost, where that has a name, and where it is
    /// in the window
    scroller: Option<(Id, Rectangle)>,
}

impl Placed {
    fn laid(bounds: Rectangle) -> Self {
        Self {
            laid: bounds,
            moved: Vector::ZERO,
            clip: None,
            scroller: None,
        }
    }

    fn bounds(&self) -> Rectangle {
        self.laid - self.moved
    }

    fn is_at(&self, point: Point) -> bool {
        self.bounds().contains(point) && self.clip.is_none_or(|clip| clip.contains(point))
    }

    /// How far a point is from what is seen of it: first how far above or below
    fn away(&self, from: Point) -> Option<(f32, f32)> {
        let at = match self.clip {
            Some(clip) => self.bounds().intersection(&clip)?,
            None => self.bounds(),
        };
        let beyond = |low: f32, high: f32, it: f32| (low - it).max(it - high).max(0.0);
        Some((
            beyond(at.y, at.y + at.height, from.y),
            beyond(at.x, at.x + at.width, from.x),
        ))
    }

    /// The point of what the scrollers round it leave it that is nearest to `point`: what
    /// is scrolled out of sight is not pointed at
    fn seen_from(&self, point: Point) -> Point {
        let Some(clip) = self.clip else {
            return point;
        };
        let inside = |low: f32, size: f32, it: f32| it.min(low + size - 1.0).max(low);
        Point::new(
            inside(clip.x, clip.width, point.x),
            inside(clip.y, clip.height, point.y),
        )
    }
}

/// A text that is shown
#[derive(Clone, Debug)]
struct Seen {
    key: Key,
    /// The number of its region in this look
    region: usize,
    around: Option<Around>,
    at: Placed,
}

/// Something that can lie over a text. A press there is for it, and for none but the
/// texts in it
struct Over {
    at: Placed,
    /// The numbers of the texts in it
    holds: Range<usize>,
}

/// Finds the texts, in the order of reading
#[derive(Default)]
struct Look {
    seen: Vec<Seen>,
    over: Vec<Over>,
    /// What the texts that come now are in, and its number in `over` where it is there
    round: Vec<(Around, Option<usize>)>,
    /// How many texts and how many things over them there were before each scroller that
    /// is being gone through
    inside: Vec<(usize, usize)>,
    regions: usize,
    /// How far each scroller has moved what is in it
    scrolled: Vec<Vector>,
}

impl Look {
    /// What comes next is read with nothing before it, unless all of it is read together
    fn begins_a_region(&mut self) {
        if !self.is_in(Around::Together) {
            self.regions += 1;
        }
    }

    fn is_in(&self, what: Around) -> bool {
        self.round.iter().any(|(around, _)| *around == what)
    }

    /// The text that is seen at `point`, with what is round it
    fn at(&self, point: Point) -> Option<&Seen> {
        let over = self.over.iter().filter(|over| over.at.is_at(point));
        let over: Vec<_> = over.collect();
        // What is drawn last is uppermost
        let mut texts = self.seen.iter().enumerate().rev();
        let found = texts.find(|(number, text)| {
            text.at.is_at(point) && over.iter().all(|over| over.holds.contains(number))
        });
        found.map(|(_, text)| text)
    }
}

leaves_the_focus!(Look);
impl LeavesTheFocus for Look {
    fn custom(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(edge) = state.downcast_ref::<Edge>() {
            match edge {
                Edge::Begins(around) => {
                    self.begins_a_region();
                    let is_over = matches!(around, Around::Pressed | Around::Over);
                    self.round
                        .push((*around, is_over.then_some(self.over.len())));
                    if is_over {
                        self.over.push(Over {
                            at: Placed::laid(bounds),
                            holds: self.seen.len()..usize::MAX,
                        });
                    }
                }
                Edge::Ends => {
                    let over = self.round.pop().and_then(|(_, over)| over);
                    if let Some(over) = over.and_then(|over| self.over.get_mut(over)) {
                        over.holds.end = self.seen.len();
                    }
                    self.begins_a_region();
                }
            }
        } else if let Some(asked) = state.downcast_ref::<Asked>() {
            self.begins_a_region();
            let round = [Around::Pressed, Around::Chosen];
            self.seen.push(Seen {
                key: asked.key.clone(),
                region: self.regions,
                around: round.into_iter().find(|it| self.is_in(*it)),
                at: Placed::laid(bounds),
            });
        }
    }

    fn pre_operation(&mut self, _: Option<&Id>) {
        self.inside.push((self.seen.len(), self.over.len()));
    }

    // A scroller says where it is once what is in it was gone through, the innermost
    // first.
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.scrolled.push(translation);
        let all = (self.seen.len(), self.over.len());
        let (texts, over) = self.inside.pop().unwrap_or(all);
        let texts = self.seen.iter_mut().skip(texts).map(|text| &mut text.at);
        let over = self.over.iter_mut().skip(over).map(|over| &mut over.at);
        for it in texts.chain(over) {
            it.moved += translation;
            let clip = it.clip.map_or(Some(bounds), |clip| {
                (clip - translation).intersection(&bounds)
            });
            it.clip = Some(clip.unwrap_or_default());
            it.scroller = match it.scroller.take() {
                Some((inner, at)) => Some((inner, at - translation)),
                None => id.map(|id| (id.clone(), bounds)),
            };
        }
        // Its bar can lie over what is in it
        if content.height > bounds.height {
            self.over.push(Over {
                at: Placed::laid(Rectangle {
                    x: bounds.x + bounds.width - SCROLLBAR_WIDTH,
                    width: SCROLLBAR_WIDTH,
                    ..bounds
                }),
                holds: 0..0,
            });
        }
    }
}

fn look(texts: Texts<'_>) -> Look {
    let mut look = Look::default();
    texts(&mut look);
    look
}

/// Puts questions to texts
#[derive(Default)]
struct Ask {
    wants: HashMap<Key, Wants>,
    /// The text that was asked last
    asked: Option<Key>,
    says: HashMap<Key, Says>,
    /// As in a [`Look`]: where it differs from what that found, the texts are not where
    /// they were
    scrolled: Vec<Vector>,
}

leaves_the_focus!(Ask);
impl LeavesTheFocus for Ask {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(asked) = state.downcast_mut::<Asked>() {
            asked.wants = self.wants.remove(&asked.key);
            self.asked = Some(asked.key.clone());
        } else if let Some(answer) = state.downcast_mut::<Answer>() {
            self.says.extend(self.asked.take().zip(answer.0.take()));
        }
    }

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.scrolled.push(translation);
    }
}

fn ask(wants: impl IntoIterator<Item = (Key, Wants)>, texts: Texts<'_>) -> Ask {
    let mut ask = Ask {
        wants: wants.into_iter().collect(),
        ..Ask::default()
    };
    texts(&mut ask);
    ask
}

/// Texts that did not answer. Each list takes out those of the items that it shows and
/// has not built ([`ItemsOf`])
struct Missing(Vec<Key>);

leaves_the_focus!(Missing);
impl LeavesTheFocus for Missing {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(items) = state.downcast_ref::<ItemsOf>() {
            self.0.retain(|key| !items.show(key.as_str()));
        }
    }
}

/// The passage of this `unit` in `text` that is nearest to `point` in the window, and
/// whether its letters are there
fn place(text: &Seen, point: Point, unit: Unit, texts: Texts<'_>) -> Option<(Range<usize>, bool)> {
    let point = text.at.seen_from(point) + text.at.moved;
    let wants = Wants::Place(point, unit);
    let mut said = ask([(text.key.clone(), wants)], texts);
    match said.says.remove(&text.key)? {
        Says::Place {
            passage,
            on_letters,
        } => Some((passage, on_letters)),
        Says::Words { .. } | Says::Lines(_) => None,
    }
}

// --- Where a passage is -----------------------------------------------------------

/// Where a passage is in the window ([`find`])
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Found {
    /// What is seen of it: from the left edge of its first line, as wide as that, and from
    /// the top of the first to the bottom of the last
    InSight(Rectangle),
    /// It is scrolled away, and may not be built
    OutOfSight,
    /// It is in no text of the window
    Gone,
}

/// What the texts of a passage are known by, as they were seen last: one of them can be in
/// an item of a list that is not built any more
#[derive(Default)]
pub(crate) struct LastSeen(Vec<Key>);

impl LastSeen {
    /// The texts at the two ends of `passage`, where they are among those `seen`
    fn take(&mut self, passage: &Passage, seen: &[Seen]) {
        let ends = [passage.begins(), passage.ends()].map(Place::name);
        self.0
            .retain(|key| ends.iter().any(|end| key.name() == Some(end)));
        for end in ends {
            let of_it = |key: &Key| key.name() == Some(end);
            if let Some(text) = seen.iter().find(|text| of_it(&text.key)) {
                self.0.retain(|key| !of_it(key));
                self.0.push(text.key.clone());
            }
        }
    }
}

/// What there is of `passage` in the text of this `key`
fn part_of(passage: &Passage, key: &Key) -> Range<usize> {
    let of = |place: &Place, otherwise| match key.name() == Some(place.name()) {
        true => place.at(),
        false => otherwise,
    };
    of(passage.begins(), 0)..of(passage.ends(), usize::MAX)
}

/// Finds `passage` among the texts, as they are scrolled now, in what `window` shows
pub(crate) fn find(
    passage: &Passage,
    last: &mut LastSeen,
    window: Rectangle,
    texts: Texts<'_>,
) -> Found {
    let look = look(texts);
    last.take(passage, &look.seen);
    let [begins, ends] = [passage.begins(), passage.ends()];
    let number = |place: &Place| {
        let mut seen = look.seen.iter();
        seen.position(|text| text.key.name() == Some(place.name()))
    };
    // One that is not there can be in an item that is not built
    let (from, to, one) = match (number(begins), number(ends)) {
        (Some(from), Some(to)) => (from, to.max(from), from),
        (Some(from), None) => (from, look.seen.len(), from),
        (None, Some(to)) => (0, to, to),
        (None, None) => {
            let mut listed = Listed::new(passage, last, false);
            texts(&mut listed);
            return match listed.are_there {
                true => Found::OutOfSight,
                false => Found::Gone,
            };
        }
    };
    let region = look.seen.get(one).map(|text| text.region);
    let passages = look.seen.iter().enumerate().skip(from);
    let passages = passages.take_while(|(number, _)| *number <= to);
    let passages = passages.filter(|(_, text)| Some(text.region) == region);
    let passages: Vec<_> = passages.map(|(_, text)| text).collect();
    let wants = passages.iter().map(|text| {
        let wants = Wants::Lines(part_of(passage, &text.key));
        (text.key.clone(), wants)
    });
    let mut said = ask(wants, texts).says;
    let mut has_letters = false;
    let mut seen: Option<Rectangle> = None;
    for text in passages {
        let Some(Says::Lines(lines)) = said.remove(&text.key) else {
            continue;
        };
        for line in lines {
            has_letters = true;
            let line = line - text.at.moved;
            let clip = text.at.clip.unwrap_or(window).intersection(&window);
            let Some(line) = clip.and_then(|clip| line.intersection(&clip)) else {
                continue;
            };
            let first = seen.unwrap_or(line);
            let top = first.y.min(line.y);
            let bottom = (first.y + first.height).max(line.y + line.height);
            seen = Some(Rectangle {
                y: top,
                height: bottom - top,
                ..first
            });
        }
    }
    match seen {
        Some(seen) => Found::InSight(seen),
        None if has_letters => Found::OutOfSight,
        None => Found::Gone,
    }
}

/// Scrolls what `passage` is in so far that it is seen. Where it is in an item of a list
/// that is not built, the list goes to that in its next layout, and this is asked again
/// after it
pub(crate) fn bring_into_view(passage: &Passage, last: &LastSeen, texts: Texts<'_>) {
    let look = look(texts);
    let of = |place: &Place| {
        let mut seen = look.seen.iter();
        seen.find(|text| text.key.name() == Some(place.name()))
    };
    let Some(text) = of(passage.begins()).or_else(|| of(passage.ends())) else {
        return texts(&mut Listed::new(passage, last, true));
    };
    let key = text.key.clone();
    let wants = Wants::Lines(part_of(passage, &key));
    let mut said = ask([(key.clone(), wants)], texts).says;
    let Some(Says::Lines(lines)) = said.remove(&key) else {
        return;
    };
    let all = lines.into_iter().reduce(|all, line| all.union(&line));
    let is_it = move |handed: &dyn Any| {
        let asked = handed.downcast_ref::<Asked>()?;
        all.filter(|_| asked.key == key)
    };
    texts(&mut RevealTarget::known(is_it));
}

/// Asks the lists whether an item that they show, built or not, is one that `passage` is
/// in: its text has the name of the item, or was seen in it. That item is revealed where
/// this `reveals`
struct Listed<'n> {
    names: [&'n Name; 2],
    last: &'n LastSeen,
    reveals: bool,
    are_there: bool,
}

impl<'n> Listed<'n> {
    fn new(passage: &'n Passage, last: &'n LastSeen, reveals: bool) -> Self {
        Self {
            names: [passage.begins(), passage.ends()].map(Place::name),
            last,
            reveals,
            are_there: false,
        }
    }
}

leaves_the_focus!(Listed<'_>);
impl LeavesTheFocus for Listed<'_> {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        let Some(items) = state.downcast_ref::<ItemsOf>() else {
            return;
        };
        let mut seen = self.last.0.iter();
        let item = seen.find_map(|key| items.item_round(key.as_str()));
        let item = item.or_else(|| self.names.iter().find_map(|name| items.item(name)));
        let Some(item) = item.filter(|_| !self.are_there) else {
            return;
        };
        self.are_there = true;
        if self.reveals {
            items.reveal(item);
        }
    }
}

/// Moves one scroller, as far as it goes
struct ScrollBy {
    id: Id,
    by: f32,
    has_moved: bool,
}

leaves_the_focus!(ScrollBy);
impl LeavesTheFocus for ScrollBy {
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        let most = (content.height - bounds.height).max(0.0);
        let to = (translation.y + self.by).clamp(0.0, most);
        if id == Some(&self.id) && to != translation.y {
            let by = AbsoluteOffset {
                x: 0.0,
                y: to - translation.y,
            };
            state.scroll_by(by, bounds, content);
            self.has_moved = true;
        }
    }
}

/// What the window's own menu for what is read opens from: the window
pub(crate) fn source() -> Id {
    Id::new("household-widgets-what-is-read")
}

// --- The selection --------------------------------------------------------------

/// What is selected in one text
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    key: Key,
    /// What it was asked for this. None after a layout, when it might answer otherwise
    wanted: Option<Wants>,
    passage: Range<usize>,
    words: String,
    /// The text's source as far as the end of the passage: where that changes, the
    /// selection goes
    until: String,
    /// It stands beside the text before it, and not under that
    beside: bool,
}

/// What is selected, in the order of reading, and where in that each text is
#[derive(Clone, Debug, Default)]
struct Pieces {
    in_order: Vec<Piece>,
    numbers: HashMap<Key, usize>,
}

impl From<Vec<Piece>> for Pieces {
    fn from(in_order: Vec<Piece>) -> Self {
        let keys = in_order.iter().map(|piece| piece.key.clone());
        let numbers = keys.enumerate().map(|(number, key)| (key, number));
        Self {
            numbers: numbers.collect(),
            in_order,
        }
    }
}

impl Pieces {
    fn of(&self, key: &Key) -> Option<&Piece> {
        self.in_order.get(*self.numbers.get(key)?)
    }
}

/// The texts that a selection can go through, as they were looked at last
#[derive(Clone, Debug)]
struct Region {
    texts: Vec<Seen>,
    scrolled: Vec<Vector>,
}

/// A press, which the toolkit's `mouse::Click` cannot be: that reads the clock itself, and
/// so a test on a slow machine would count its presses otherwise
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    at: Point,
    when: Instant,
    /// What it selects by: a press soon after another at its place goes on to the next
    unit: Unit,
}

impl Press {
    fn after(before: Option<Press>, at: Point, when: Instant) -> Self {
        let soon = before.filter(|before| {
            before.at.distance(at) < DOUBLE_CLICK_DISTANCE
                && when.saturating_duration_since(before.when) <= DOUBLE_CLICK_TIME
        });
        let unit = match soon.map(|before| before.unit) {
            None => Unit::Letter,
            Some(Unit::Letter | Unit::Whole) => Unit::Word,
            Some(Unit::Word) => Unit::Whole,
        };
        Self { at, when, unit }
    }
}

/// What says the time of a press: the computer's clock, except in a test
#[derive(Clone, Copy)]
pub(crate) struct Clock(pub(crate) fn() -> Instant);

impl Default for Clock {
    fn default() -> Self {
        Self(Instant::now)
    }
}

/// The press that a selection began or went on with, and what came of it
#[derive(Clone, Copy, Debug)]
enum Hand {
    /// The button is down since, and the pointer was here last
    Down(Press, Point),
    /// It was let go, and nothing was done since: one more press makes it a double click,
    /// and Ctrl+A takes the whole text
    Up(Press),
    /// Something else was done since
    Away,
}

/// A selection: where it began, and what is in it. That is nothing yet where a press has
/// not moved, which is then where Shift and a click select from
#[derive(Clone, Debug)]
struct Selection {
    from: Key,
    at: Range<usize>,
    unit: Unit,
    pieces: Pieces,
    hand: Hand,
    /// None after a layout
    region: Option<Region>,
}

/// The window's one selection of what is read, and the hand that makes it (the module's
/// documentation)
#[derive(Default)]
pub(crate) struct Selecting {
    selection: Option<Selection>,
    /// There was a layout since the texts were looked at
    is_laid_out_anew: bool,
    /// What the menu that this press opens copies: it was the right button's, on a text
    /// that is read
    offered: Option<String>,
    pub(crate) clock: Clock,
    /// How often it has come to rest ([`Self::rests`])
    rests: u64,
}

/// How far a scroller is moved in a frame, for each pixel that the pointer is past its
/// edge, and at the most
const PULL: f32 = 0.2;
const FASTEST: f32 = 24.0;

impl Selecting {
    /// What of the text `key` is selected
    pub(crate) fn in_text(&self, key: &Key) -> Option<Range<usize>> {
        let piece = self.selection.as_ref()?.pieces.of(key)?;
        Some(piece.passage.clone())
    }

    /// A number that is another once the button was let go after a press that selects, once
    /// a key selected, and once what was selected is so no more. It is the same while the
    /// pointer is down
    pub(crate) fn rests(&self) -> u64 {
        self.rests
    }

    /// The first and the last text in which something is selected, and what
    pub(super) fn ends(&self) -> Option<[(Key, Range<usize>); 2]> {
        let pieces = &self.selection.as_ref()?.pieces.in_order;
        let end = |piece: &Piece| (piece.key.clone(), piece.passage.clone());
        Some([end(pieces.first()?), end(pieces.last()?)])
    }

    fn drop_it(&mut self) {
        self.selection = None;
        self.rests += 1;
    }

    /// The view is laid out: a text can have gone, or say something else
    pub(crate) fn laid_out(&mut self) {
        self.is_laid_out_anew = true;
    }

    /// After a layout: the selection goes where a text in it is not there any more, or
    /// says something else before the end of what is selected in it
    pub(crate) fn looks_again(&mut self, texts: Texts<'_>) {
        if !std::mem::take(&mut self.is_laid_out_anew) {
            return;
        }
        let Some(selection) = &mut self.selection else {
            return;
        };
        selection.region = None;
        let pieces = &mut selection.pieces.in_order;
        if pieces.is_empty() {
            return;
        }
        let wants = pieces.iter_mut().map(|piece| {
            piece.wanted = None;
            (piece.key.clone(), Wants::Words(piece.passage.clone()))
        });
        let said = ask(wants, texts).says;
        let (mut missing, mut is_changed) = (Vec::new(), false);
        for piece in pieces.iter() {
            match said.get(&piece.key) {
                Some(Says::Words { until, .. }) => is_changed |= *until != piece.until,
                _ => missing.push(piece.key.clone()),
            }
        }
        let mut missing = Missing(missing);
        if !is_changed && !missing.0.is_empty() {
            texts(&mut missing);
        }
        if is_changed || !missing.0.is_empty() {
            self.drop_it();
        }
    }

    /// The words that are selected, as they are copied: what stands under something else
    /// on a line of its own, and what stands beside it after a tab, as cells do
    pub(crate) fn words(&self) -> Option<String> {
        let pieces = &self.selection.as_ref()?.pieces.in_order;
        let mut words = String::new();
        for (number, piece) in pieces.iter().enumerate() {
            match (number, piece.beside) {
                (0, _) => {}
                (_, true) => words.push('\t'),
                (_, false) => words.push('\n'),
            }
            words.push_str(&piece.words);
        }
        (!pieces.is_empty()).then_some(words)
    }

    /// The menu that this press opens copies what is selected
    pub(crate) fn offers(&self) -> bool {
        self.offered.is_some()
    }

    pub(crate) fn take_offered(&mut self) -> Option<String> {
        self.offered.take()
    }

    /// The text whose letters are at `point`, where a press there is for reading
    fn under(
        look: &Look,
        point: Point,
        held: keyboard::Modifiers,
        unit: Unit,
        texts: Texts<'_>,
    ) -> Option<(Seen, Range<usize>)> {
        let text = look.at(point)?;
        match text.around {
            Some(Around::Pressed) => return None,
            Some(Around::Chosen) if held.shift() || held.control() => return None,
            _ => {}
        }
        let (passage, on_letters) = place(text, point, unit, texts)?;
        on_letters.then(|| (text.clone(), passage))
    }

    /// The button is let go. Where nothing came of a press that was held, one click, the
    /// view is to have it after all: the answer is where it was
    pub(crate) fn lets_go(&mut self) -> Option<Point> {
        let selection = self.selection.as_mut()?;
        let Hand::Down(press, _) = selection.hand else {
            return None;
        };
        selection.hand = Hand::Up(press);
        self.rests += 1;
        let is_a_click = press.unit == Unit::Letter;
        let is_empty = selection.pieces.in_order.is_empty();
        (is_a_click && is_empty).then_some(press.at)
    }

    /// Hears `event` before the view does, and answers whether it is for the selection
    /// alone. `held` are the modifiers that are down
    pub(crate) fn hears<M>(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        held: keyboard::Modifiers,
        texts: Texts<'_>,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let held = keyboard::Modifiers::empty();
                let on_a_text = (cursor.position())
                    .filter(|_| self.words().is_some())
                    .and_then(|at| Self::under(&look(texts), at, held, Unit::Letter, texts));
                self.offered = on_a_text.and_then(|_| self.words());
                false
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                self.offered = None;
                let pressed = cursor.position();
                let taken = pressed.is_some_and(|point| self.press(point, held, texts));
                if taken {
                    frames::redraw(shell, frames::Kind::Change);
                }
                taken
            }
            Event::Window(window::Event::Unfocused) => {
                let _ = self.lets_go();
                false
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let (Some(at), Some(point)) = (self.pointer(), cursor.position()) {
                    *at = point;
                    self.reach(point, texts);
                    frames::redraw(shell, frames::Kind::Change);
                }
                false
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                if let Some(point) = self.pointer().copied()
                    && self.pull(point, texts)
                {
                    self.reach(point, texts);
                    frames::redraw(shell, frames::Kind::Change);
                }
                false
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) if !is_modifier(key) => {
                self.offered = None;
                if letter(event) == Some('a') && self.select_all(texts) {
                    frames::redraw(shell, frames::Kind::Change);
                    return true;
                }
                if let Some(selection) = &mut self.selection
                    && let Hand::Up(_) = selection.hand
                {
                    selection.hand = Hand::Away;
                }
                false
            }
            _ => false,
        }
    }

    /// Hears an `event` that nobody in the view took, and answers whether it was for the
    /// selection
    pub(crate) fn heard<M>(
        &mut self,
        event: &Event,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let Some(words) = self.words() else {
            return false;
        };
        if letter(event) == Some('c') {
            clipboard.write(clipboard::Kind::Standard, words);
            return true;
        }
        if crate::popup::is_escape(event) {
            self.drop_it();
            frames::redraw(shell, frames::Kind::Change);
            return true;
        }
        false
    }

    /// Where the pointer was last, while the button is down since a press that selects
    fn pointer(&mut self) -> Option<&mut Point> {
        match &mut self.selection.as_mut()?.hand {
            Hand::Down(_, at) => Some(at),
            Hand::Up(_) | Hand::Away => None,
        }
    }

    fn press(&mut self, point: Point, held: keyboard::Modifiers, texts: Texts<'_>) -> bool {
        let before = match self.selection.as_ref().map(|it| it.hand) {
            Some(Hand::Up(press) | Hand::Down(press, _)) => Some(press),
            Some(Hand::Away) | None => None,
        };
        let press = Press::after(before, point, (self.clock.0)());
        let unit = press.unit;
        let look = look(texts);
        let hand = Hand::Down(press, point);
        let Some((text, at)) = Self::under(&look, point, held, unit, texts) else {
            if let Some(selection) = &mut self.selection {
                selection.hand = Hand::Away;
            }
            return false;
        };
        // With Shift it goes on from where it began, in the same region
        let goes_on = self.selection.take().filter(|selection| {
            let mut region = selection.region_in(&look).texts.into_iter();
            held.shift() && region.any(|it| it.key == text.key)
        });
        let mut selection = goes_on.unwrap_or_else(|| Selection {
            from: text.key,
            at,
            unit,
            pieces: Pieces::default(),
            hand,
            region: None,
        });
        selection.hand = hand;
        selection.region = Some(selection.region_in(&look));
        self.selection = Some(selection);
        self.reach(point, texts);
        true
    }

    /// Selects from where the selection began to the place nearest to `point`
    fn reach(&mut self, point: Point, texts: Texts<'_>) {
        let Some(selection) = &mut self.selection else {
            return;
        };
        let mut region =
            (selection.region.take()).unwrap_or_else(|| selection.region_in(&look(texts)));
        // Where something scrolled since, they are looked at again, which ends it
        for _ in 0..2 {
            let Some(wanted) = selection.wanted(&region, point) else {
                break;
            };
            let asked = selection.asked(&region, &wanted);
            let said = ask(asked, texts);
            if said.scrolled == region.scrolled {
                selection.take(&region, wanted, said.says);
                break;
            }
            region = selection.region_in(&look(texts));
        }
        selection.region = Some(region);
    }

    /// Ctrl+A after a press on a text: all of its region. It answers whether that is
    /// anything
    fn select_all(&mut self, texts: Texts<'_>) -> bool {
        let Some(selection) = &mut self.selection else {
            return false;
        };
        if let Hand::Away = selection.hand {
            return false;
        }
        let region = selection.region_in(&look(texts));
        let Some(first) = region.texts.first() else {
            return false;
        };
        (selection.from, selection.at) = (first.key.clone(), 0..0);
        selection.unit = Unit::Letter;
        let all = (0..region.texts.len()).map(|number| (number, WHOLE));
        let all: Vec<_> = all.collect();
        let said = ask(selection.asked(&region, &all), texts);
        selection.take(&region, all, said.says);
        selection.region = Some(region);
        self.rests += 1;
        !selection.pieces.in_order.is_empty()
    }

    /// Moves the scroller that the selection began in, where the pointer is past its edge,
    /// and answers whether it moved
    fn pull(&mut self, point: Point, texts: Texts<'_>) -> bool {
        let Some(selection) = &mut self.selection else {
            return false;
        };
        let region = (selection.region.take()).unwrap_or_else(|| selection.region_in(&look(texts)));
        let began = region.texts.iter().find(|it| it.key == selection.from);
        // Out of sight it can be not there, and then it is where the others are
        let text = began.or(region.texts.first());
        let scroller = text.and_then(|text| text.at.scroller.clone());
        selection.region = Some(region);
        let Some((id, at)) = scroller else {
            return false;
        };
        let past = (point.y - at.y - at.height).max(0.0) - (at.y - point.y).max(0.0);
        if past == 0.0 {
            return false;
        }
        let mut scroll = ScrollBy {
            id,
            by: (past * PULL).clamp(-FASTEST, FASTEST),
            has_moved: false,
        };
        texts(&mut scroll);
        scroll.has_moved
    }
}

/// All of a text
const WHOLE: Wants = Wants::Words(0..usize::MAX);

/// What is wanted of the texts of a region that are to be selected, by their numbers in it
type Wanted = Vec<(usize, Wants)>;

impl Selection {
    /// Whether it goes on from where it began to what is read after
    fn goes_down(&self) -> bool {
        let first = self.pieces.in_order.first();
        first.is_none_or(|piece| piece.key == self.from)
    }

    /// The texts of the region that it is in, those of them that are there
    fn region_in(&self, look: &Look) -> Region {
        let is_known = |text: &&Seen| text.key == self.from || self.pieces.of(&text.key).is_some();
        let region = look.seen.iter().find(is_known).map(|text| text.region);
        let texts = look
            .seen
            .iter()
            .filter(|text| Some(text.region) == region && text.around != Some(Around::Pressed));
        Region {
            texts: texts.cloned().collect(),
            scrolled: look.scrolled.clone(),
        }
    }

    /// What is selected once it reaches to the place nearest to `point`
    fn wanted(&self, region: &Region, point: Point) -> Option<Wanted> {
        let seen = region.texts.iter().enumerate();
        let seen = seen.filter_map(|(number, text)| Some((number, text, text.at.away(point)?)));
        let (to, text, _) = seen.min_by(|(.., (high, wide)), (.., (its_high, its_wide))| {
            high.total_cmp(its_high).then(wide.total_cmp(its_wide))
        })?;
        let point = text.at.seen_from(point) + text.at.moved;
        let as_far_as = |from| (to, Wants::AsFarAs(point, self.unit, from));
        let (to_its_start, to_its_end) = (0..0, usize::MAX..usize::MAX);
        let whole = |texts: Range<usize>| texts.map(|number| (number, WHOLE));
        let from = region.texts.iter().position(|it| it.key == self.from);
        let Range { start, end } = self.at.clone();
        let mut wanted = Wanted::new();
        match from {
            Some(from) if from == to => wanted.push(as_far_as(start..end)),
            Some(from) if from < to => {
                wanted.push((from, Wants::Words(start..usize::MAX)));
                wanted.extend(whole(from + 1..to));
                wanted.push(as_far_as(to_its_start));
            }
            Some(from) => {
                wanted.push(as_far_as(to_its_end));
                wanted.extend(whole(to + 1..from));
                wanted.push((from, Wants::Words(0..end)));
            }
            // The text where it began is out of sight, and not there
            None if self.goes_down() => {
                wanted.extend(whole(0..to));
                wanted.push(as_far_as(to_its_start));
            }
            None => {
                wanted.push(as_far_as(to_its_end));
                wanted.extend(whole(to + 1..region.texts.len()));
            }
        }
        Some(wanted)
    }

    /// The questions that this takes: a text whose passage is as it was is not asked
    fn asked(&self, region: &Region, wanted: &Wanted) -> Vec<(Key, Wants)> {
        let asked = wanted.iter().filter_map(|(number, wants)| {
            let key = &region.texts.get(*number)?.key;
            let before = self.pieces.of(key).and_then(|piece| piece.wanted.as_ref());
            (before != Some(wants)).then(|| (key.clone(), wants.clone()))
        });
        asked.collect()
    }

    /// What was `wanted` is selected, once the texts that were asked have said it
    fn take(&mut self, region: &Region, wanted: Wanted, mut said: HashMap<Key, Says>) {
        let goes_down = self.goes_down();
        let Pieces { in_order, numbers } = std::mem::take(&mut self.pieces);
        let mut before: Vec<_> = in_order.into_iter().map(Some).collect();
        let mut above: Option<Rectangle> = None;
        let mut pieces = Vec::new();
        for (number, wants) in wanted {
            let Some(text) = region.texts.get(number) else {
                continue;
            };
            let its = numbers.get(&text.key).and_then(|at| before.get_mut(*at));
            let its = its.and_then(Option::take);
            let piece = match said.remove(&text.key) {
                Some(Says::Words {
                    passage,
                    words,
                    until,
                }) => Some(Piece {
                    key: text.key.clone(),
                    wanted: Some(wants),
                    passage,
                    words,
                    until,
                    beside: false,
                }),
                Some(Says::Place { .. } | Says::Lines(_)) | None => {
                    its.filter(|piece| piece.wanted.as_ref() == Some(&wants))
                }
            };
            let Some(piece) = piece.filter(|piece| !piece.passage.is_empty()) else {
                continue;
            };
            let bounds = text.at.bounds();
            let beside = above
                .is_some_and(|it| bounds.y < it.y + it.height && it.y < bounds.y + bounds.height);
            above = Some(bounds);
            pieces.push(Piece { beside, ..piece });
        }
        let keys: HashSet<&Key> = region.texts.iter().map(|text| &text.key).collect();
        if !keys.contains(&self.from) {
            // What is out of sight is in it still
            let gone = before.into_iter().flatten();
            let mut gone: Vec<_> = gone.filter(|piece| !keys.contains(&piece.key)).collect();
            if goes_down {
                gone.append(&mut pieces);
                pieces = gone;
            } else {
                pieces.append(&mut gone);
            }
        }
        self.pieces = pieces.into();
    }
}

fn is_modifier(key: &keyboard::Key) -> bool {
    use keyboard::key::Named;
    let keyboard::Key::Named(named) = key else {
        return false;
    };
    matches!(
        named,
        Named::Alt | Named::AltGraph | Named::Control | Named::Meta | Named::Shift | Named::Super
    )
}

/// The letter that `event` is with Ctrl alone, wherever the keyboard has it
fn letter(event: &Event) -> Option<char> {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    (*modifiers == keyboard::Modifiers::COMMAND)
        .then(|| key.to_latin(*physical_key))
        .flatten()
}

/// The boxes of the texts that can be asked and of what is pressed, for a test of what is
/// drawn
#[cfg(test)]
pub(crate) fn boxes_for_tests(texts: Texts<'_>) -> Vec<Rectangle> {
    let look = look(texts);
    let over = look.over.iter().map(|over| over.at.bounds());
    let texts = look.seen.iter().map(|text| text.at.bounds());
    texts.chain(over).collect()
}

#[cfg(test)]
#[path = "reading_selecting_tests.rs"]
mod tests;
