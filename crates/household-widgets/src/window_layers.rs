// SPDX-License-Identifier: GPL-3.0-only

//! The layers of a window: its view and what opens over it, who has the keyboard's
//! focus among them, and whose a key is that is held.
//!
//! [`Host`] is the root of a window ([`crate::window`]). From the bottom:
//!
//! | Layer | Takes the focus | Laid out as | Presses beside it |
//! |---|---|---|---|
//! | the view | | a child of the root | |
//! | the toasts ([`crate::toasts`]) | no | a child of the root | go on to the view |
//! | a pop-up at a passage ([`PopUp`](crate::view::PopUp)) | where it holds something, and not where it offers something | a child of the root, which finds its own place | go on to the view |
//! | a dialog ([`Dialog`](crate::view::Dialog)) | yes | a child of the root | are taken, and do nothing |
//! | the chain of menus ([`crate::popup`]) | yes | an overlay | close it |
//! | the information card (`crate::hover_card`) | no | an overlay | |
//!
//! A layer that is a child of the root can say something to assistive technology,
//! which an overlay cannot.
//!
//! **The toasts and a pop-up cover nothing.** The view under them goes on as ever: it hears
//! what they leave, and has the pointer where none of them is under it. Tab comes to their
//! buttons after the view's. Where a toast goes that has the focus, or a pop-up that only
//! offers something, what had it in the view has it again ([`Aside`]).
//!
//! **A pop-up stands at a passage of the view**, which is scrolled without a new layout. So
//! its place is looked for in each overlay pass ([`stand`]), and it keeps that itself. A
//! press on it is for it alone. Escape is for one that offers something before it is for
//! the view, and for one that holds something only while that has the focus: who has gone on
//! in the view has left it already. Out of sight, Tab does not come to it.
//!
//! **To take the focus and to cover what is below are two things** ([`Is::takes`],
//! [`Is::covers`]). A dialog does both. A pop-up that holds something takes the focus as it
//! opens, and Tab goes round in it; but a person who presses in the view has the focus there
//! from then on, and the pop-up stays until the application shows none. It is the same where
//! the application gives the focus to something of the view by its name, as a shortcut for
//! a search box does ([`operate_around`]).
//!
//! **A dialog covers what is under it**, the view and the toasts: that gets no
//! pointer and no key, shows nothing over itself, and is not in the tree for
//! assistive technology. Nor does a key that nobody took go on to the application, but
//! Tab ([`is_kept_by_what_covers`]). What is covered still hears of the frames, and of the
//! end of what began in it ([`heard_when_covered`]). An operation goes through it as ever
//! and finds nothing there that can have the focus ([`Covered`]), which stays in the
//! dialog: a list is put back to its place and a conversation followed to its end while a
//! dialog is open, and Tab goes round in the dialog.
//!
//! What is open is not the root's to say. It is given the layers of each view, and
//! compares them with those of the last. From that alone it keeps two rules, which are
//! the same for every layer that takes the focus ([`Taking`]):
//!
//! 1. **Each layer keeps its own place to return to** ([`Places`]). It has the focus on
//!    loan, and when it closes gives it back to that place. The layers over it close
//!    first. Where one closes and another opens in the same view, what the first gives
//!    back to becomes the place of the second. So a dialog opened from a row of a menu
//!    returns to what opened the menu, and a dropdown in a dialog returns to the
//!    dropdown and leaves the dialog's own place as it is. If the place has gone, nothing
//!    has the focus.
//! 2. **A key that was down when a layer opened or closed is the window's until it is
//!    released** ([`Keys`]), and so is one that was down when a toast went and gave the
//!    focus back. Its repeats reach no one. So Escape held closes a menu, and
//!    not the dialog under it too; and Enter held on a row of a menu does not answer the
//!    dialog that the row opened.

use crate::focus::{
    FocusEffect, FocusProbe, LeavesTheFocus, NotifyFocusChanged, TrackFocusMutated,
    UnfocusOutsideRows, Wanted, give_focus, leaves_the_focus,
};
use crate::popup::{
    Anchors, ChainState, Open, OpenChain, Panel, PanelState, is_escape, is_leaving_key,
    is_navigation_event, is_opening_event,
};
use crate::reading::passage::Passage;
use crate::reading::selecting::{self, Selecting};
use crate::view::pop_up::{Stands, Stood};
use crate::view::toasts::{are_under, takes_room};
use crate::window::Lent;
use cosmic::iced::advanced::clipboard::DndDestinationRectangles;
use cosmic::iced::advanced::renderer::Renderer as _;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Shell, Widget, input_method, layout, mouse, overlay, renderer,
};
use cosmic::iced::clipboard::dnd::{DndEvent, OfferEvent, SourceEvent};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard, touch, window};
use cosmic::{Element, Renderer, Theme};
use std::cell::Cell;
use std::collections::VecDeque;

// --- The first rule: a place to return to --------------------------------------

/// The layers that take the focus, from the bottom. A window has one of each at the
/// most
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    PopUp,
    Dialog,
    Menus,
}

/// A layer of a view that has the focus for as long as it is open
#[derive(Clone)]
struct Taking {
    kind: Kind,
    /// What it is and about which thing, where another can take its place: that one
    /// starts afresh, and keeps the first one's place to return to. One menu that opens
    /// in place of another is the same layer, whose panels know themselves what is new
    /// in them ([`Panel::key`])
    name: Option<Id>,
    /// What has the focus as it opens. In a pop-up, of which none is named, it is what is
    /// written in, or its first control. The menus see to that themselves, once their
    /// panels are laid out
    begins_at: Option<Id>,
    /// What asked for it, where a key goes back to that
    asked: Asked,
    /// Those under it are not to be used while it is open
    covers: bool,
}

impl Taking {
    fn is(&self, other: &Self) -> bool {
        self.kind == other.kind && self.name == other.name
    }
    /// What has the focus as it opens, of what is `shown`
    fn begins(&self, shown: &Shown) -> Option<Id> {
        let is_it = |(kind, _): &&(Option<Kind>, FocusProbe)| *kind == Some(Kind::PopUp);
        let pop_up = shown
            .0
            .iter()
            .find(is_it)
            .filter(|_| self.kind == Kind::PopUp);
        let first = pop_up.and_then(|(_, probe)| {
            let written_in = probe.written_in.as_ref();
            written_in.or(probe.ids.first()).cloned()
        });
        self.begins_at.clone().or(first)
    }
}

/// What asked for a menu: the source that it hangs from, and the control in that, where
/// one did
#[derive(Clone, Default)]
pub(crate) struct Asked {
    pub(crate) source: Option<Id>,
    pub(crate) control: Option<Id>,
}

impl Asked {
    /// The control, as the window has it now: its widget may have been made anew since
    pub(crate) fn control_now(&self, anchors: &Anchors) -> Option<Id> {
        let asked = self.control.as_ref()?;
        let source = self.source.as_ref();
        let now = source.and_then(|source| anchors.control_of(source, asked));
        Some(now.map_or_else(|| asked.clone(), |control| control.id))
    }
    /// What of it can have the focus: the control or the source, where the source is
    /// in view and that is among what is shown
    fn opener(&self, shown: &Shown, anchors: &Anchors) -> Option<Id> {
        let source = self.source.as_ref();
        let source = source.filter(|source| anchors.visible(source).is_some())?;
        let control = self.control.as_ref();
        control
            .and_then(|asked| anchors.control_of(source, asked)?.focus)
            .or_else(|| Some(source.clone()))
            .filter(|id| shown.has(id))
    }
}

/// A key that the chain of menus itself sent a message for. One that it sent nothing
/// for is none, whether it kept the key (Down) or passed it on: where the
/// application closes the menu for such a key, the application has closed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// It chose a row or closed a menu
    Key,
    /// Tab or F6 left the chain. The focus moves on from what opened it, or
    /// from what the application has given it to since, and
    /// is not given to it once more when the chain has closed.
    Left,
}

/// Who can have the focus and who has it, in each layer that is a child of the root and
/// in what it shows over itself
struct Shown(Vec<(Option<Kind>, FocusProbe)>);

impl Shown {
    fn has(&self, id: &Id) -> bool {
        self.0.iter().any(|(_, probe)| probe.ids.contains(id))
    }
    /// What has the focus in the layers that `are` true of
    fn focused(&self, are: impl Fn(Option<Kind>) -> bool) -> Option<Id> {
        let mut layers = self.0.iter().filter(|(kind, _)| are(*kind));
        layers.find_map(|(_, probe)| probe.focused.clone())
    }
}

/// A layer that has taken the focus
struct Held {
    layer: Taking,
    /// What had the focus as it opened
    place: Option<Id>,
}

impl Held {
    /// What has the focus once the layer has closed. After a key of the menus' own that
    /// is what opened the menu, so that the keyboard goes on from there. After anything
    /// else (a press, the wheel, the application, the window's losing the keyboard, a
    /// source that has gone) it is what had it as the layer opened. A press on a button
    /// drops the focus, so after a menu worked with the pointer alone that is nothing;
    /// and a text box whose menu a right press opened has it again. Where one menu took
    /// the place of another, it is what had the focus as the first opened.
    fn gives_back_to(&self, act: Option<Act>, shown: &Shown, anchors: &Anchors) -> Option<Id> {
        let by_key = act == Some(Act::Key);
        let opener = by_key.then(|| self.layer.asked.opener(shown, anchors));
        opener.flatten().or_else(|| self.place.clone())
    }
}

/// The place that each open layer returns to: the first rule of the module.
///
/// A view says which layers are open before it is laid out ([`Self::meet`]). Who has
/// the focus can be asked only after ([`Self::settle`]).
#[derive(Default)]
pub(crate) struct Places {
    /// The layers open in the last view, from the bottom
    open: Vec<Taking>,
    /// Those of them that have taken the focus, and those that have closed and not given
    /// it back yet
    held: Vec<Held>,
    /// What the menus sent their last message for as the layers changed
    act: Option<Act>,
}

impl Places {
    /// The layers of a new view, from the bottom. Whether another is open than in the
    /// last
    fn meet(&mut self, open: Vec<Taking>, act: Option<Act>) -> bool {
        for held in &mut self.held {
            if let Some(now) = open.iter().find(|now| now.is(&held.layer)) {
                held.layer = now.clone();
            }
        }
        let pairs = self.open.iter().zip(&open);
        let is_other =
            self.open.len() != open.len() || pairs.into_iter().any(|(last, now)| !last.is(now));
        if is_other {
            self.act = act;
        }
        self.open = open;
        is_other
    }
    /// A layer has opened or closed since the focus was last seen to
    fn are_due(&self) -> bool {
        let held = self.held.iter().map(|held| &held.layer);
        self.open.len() != self.held.len() || held.zip(&self.open).any(|(held, now)| !held.is(now))
    }
    /// What asked for the layers that have the focus still, the closed ones too
    fn asked(&self) -> impl Iterator<Item = &Asked> {
        self.held.iter().map(|held| &held.layer.asked)
    }
    /// Who is to have the focus, now that `shown` has it, and what that is to those who
    /// follow the focus. It goes through what closed, from the top, and then through what
    /// opened, from the bottom, as if each had been alone in doing it
    fn settle(&mut self, shown: &Shown, anchors: &Anchors) -> (FocusEffect, Option<Id>) {
        let act = self.act.take();
        let is_held = |kind| self.held.iter().any(|held| held.layer.kind == kind);
        let was_there = |kind: Option<Kind>| kind.is_none_or(is_held);
        // A layer took the focus from everything, so what has it now was given it since
        // by the application (a box to write a new name in, which a row of the menu asked
        // for). It keeps it, and a list shows it as it shows anything that is given the
        // focus. After Tab the focus has gone on already
        let given = shown.focused(was_there);
        let stays = given.is_some() || act == Some(Act::Left);
        let (mut effect, mut now) = (FocusEffect::MayMove, given);
        let mut left: Vec<Held> = Vec::new();
        for held in std::mem::take(&mut self.held).into_iter().rev() {
            if self.open.iter().any(|open| open.kind == held.layer.kind) {
                left.push(held);
                continue;
            }
            let back = held.gives_back_to(act, shown, anchors);
            match left.last_mut() {
                // It was under one that is open still, which returns now to where this
                // one would have. Where that one returns to the view, it does so still:
                // a menu of the view's can be open over a pop-up
                Some(over) if over.place.as_ref().is_some_and(|it| shown.has(it)) => {}
                Some(over) => over.place = back,
                None if stays => {}
                None => (effect, now) = (FocusEffect::GivesBack, back),
            }
        }
        let mut left = left.into_iter().rev().peekable();
        for layer in &self.open {
            let held = left.next_if(|held| held.layer.kind == layer.kind);
            let place = match held {
                Some(held) if held.layer.is(layer) => held.place,
                other => {
                    let in_it = shown.focused(|kind| kind == Some(layer.kind));
                    let begins_at = layer.begins(shown);
                    // What has the focus in one that is new was given it by the
                    // application. In another's place it may have been the other's
                    let begins_at = match &other {
                        Some(_) => begins_at.or(in_it),
                        None => in_it.or(begins_at),
                    };
                    let under = match left.peek_mut() {
                        // It has opened under one that is open still
                        Some(over) => std::mem::replace(&mut over.place, begins_at),
                        None => {
                            effect = FocusEffect::Lends;
                            std::mem::replace(&mut now, begins_at)
                        }
                    };
                    other.map_or(under, |other| other.place)
                }
            };
            let layer = layer.clone();
            self.held.push(Held { layer, place });
        }
        match effect {
            // Whether or not something in the layer has it, nothing under it has
            FocusEffect::Lends => (effect, Some(now.unwrap_or_else(Id::unique))),
            FocusEffect::GivesBack => (effect, now),
            FocusEffect::MayMove | FocusEffect::Moves | FocusEffect::Leaves => (effect, None),
        }
    }
    /// Tab leaves the menus: what opened them has the focus first, and the move starts
    /// there. What the application has given the focus to since keeps it, and the move
    /// starts there
    fn leave(&self, shown: &Shown, anchors: &Anchors) -> (FocusEffect, Option<Id>) {
        if shown.focused(|_| true).is_some() {
            return (FocusEffect::MayMove, None);
        }
        let menus = self.held.last();
        let opener = menus.and_then(|it| it.gives_back_to(Some(Act::Key), shown, anchors));
        (FocusEffect::GivesBack, opener)
    }
}

// --- The second rule: a key that is held ---------------------------------------

/// Who hears an event, for the keys that are the window's ([`Keys`])
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Heard {
    /// Whoever hears events of its kind
    #[default]
    ByAll,
    /// These alone, whichever is uppermost: a key of the window's is released, and they
    /// were given it as it went down
    By(Vec<Hearer>),
    /// No one: a key of the window's is held
    ByNoOne,
}

impl Heard {
    /// Whether the menus hear it, or another pop-up that is over the layers
    pub(crate) fn is_for_menus(&self) -> bool {
        self.is_for(Some(Kind::Menus))
    }
    /// Whether what is uppermost of its `kind` hears it
    fn is_for(&self, kind: Option<Kind>) -> bool {
        match self {
            Self::ByAll => true,
            Self::By(those) => those.iter().any(|it| it.kind == kind),
            Self::ByNoOne => false,
        }
    }
}

/// A layer as the keys know it: the view, which has no kind, or one that takes the focus
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hearer {
    kind: Option<Kind>,
    name: Option<Id>,
}

/// A key that is down
struct Down {
    key: keyboard::key::Physical,
    is_the_windows: bool,
    /// Who was given it as it went down
    heard_by: Vec<Hearer>,
}

/// The keys that are down, and which of them are the window's: the second rule of the
/// module.
///
/// A key is known by where it is on the keyboard, as what it gives can change while it is
/// held: "A" is "a" once Shift is released.
///
/// **An event is noted once.** The toolkit gives a whole batch of events to what is over
/// the window, and then all of them that nobody took there to the root. So what is
/// uppermost notes each as it comes, and leaves the answer for those under it, which are
/// given the same event next ([`Self::over`]), and for the root, which is given it later
/// ([`Self::root`]).
#[derive(Default)]
pub(crate) struct Keys {
    down: Vec<Down>,
    /// The layers that are open, from the bottom, the view first
    open: Vec<Hearer>,
    /// The answer for the event that is going through what is over the window
    now: Option<Heard>,
    /// The answers for those that went through it and are to come to the root
    passed: VecDeque<Heard>,
}

impl Keys {
    /// A new view, over which `open` are: nothing is on its way any more. Where another
    /// layer is open than before (`has_changed`), each key that is down is the window's
    fn meet<'t>(&mut self, open: impl Iterator<Item = &'t Taking>, has_changed: bool) {
        let view = Hearer {
            kind: None,
            name: None,
        };
        let open = open.map(|it| Hearer {
            kind: Some(it.kind),
            name: it.name.clone(),
        });
        self.open = std::iter::once(view).chain(open).collect();
        self.now = None;
        self.passed.clear();
        if has_changed {
            self.keep();
        }
    }
    /// The focus goes elsewhere, and not by a key that means to move it: each key that is
    /// down is the window's until it is released
    fn keep(&mut self) {
        for down in &mut self.down {
            down.is_the_windows = true;
        }
    }
    /// Who is to hear `event`, which comes to an overlay of the window's. The uppermost
    /// is given it first. While `!window_has_keyboard`, `KeyPressed` is held back here
    /// before overlays and root so `passed` stays in step.
    #[must_use]
    pub(crate) fn over(
        &mut self,
        event: &Event,
        is_uppermost: bool,
        window_has_keyboard: bool,
    ) -> Heard {
        match &self.now {
            Some(now) if !is_uppermost => now.clone(),
            _ => {
                let now = self.note(event, window_has_keyboard);
                self.now.insert(now).clone()
            }
        }
    }
    /// An overlay has done with `event`. Where it did not take it, that comes to the one
    /// under it next, or to the root if this `is_lowest`
    pub(crate) fn has_been_over(&mut self, event: &Event, is_taken: bool, is_lowest: bool) {
        if is_taken {
            self.now = None;
        } else if is_lowest {
            let now = self.now.take();
            if is_noted(event) {
                self.passed.push_back(now.unwrap_or_default());
            }
        }
    }
    /// Who is to hear `event`, which comes to the root
    #[must_use]
    fn root(&mut self, event: &Event, window_has_keyboard: bool) -> Heard {
        let passed = is_noted(event).then(|| self.passed.pop_front());
        let heard = passed
            .flatten()
            .unwrap_or_else(|| self.note(event, window_has_keyboard));
        if let Event::Keyboard(keyboard::Event::KeyPressed { physical_key, .. }) = event
            && heard == Heard::ByAll
        {
            // The menus left it, and so the layer under them is given it too
            let mut layers = self.open.iter();
            let top = layers.rfind(|it| it.kind != Some(Kind::Menus));
            let down = self.down.iter_mut().find(|down| down.key == *physical_key);
            if let (Some(top), Some(down)) = (top, down)
                && !down.heard_by.contains(top)
            {
                down.heard_by.push(top.clone());
            }
        }
        heard
    }
    fn note(&mut self, event: &Event, window_has_keyboard: bool) -> Heard {
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) if !window_has_keyboard => {
                Heard::ByNoOne
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                physical_key,
                repeat,
                ..
            }) => {
                let known = self.down.iter().position(|down| down.key == *physical_key);
                let known = known.map(|at| self.down.swap_remove(at));
                let (down, heard) = match known {
                    Some(down) if *repeat && down.is_the_windows => (down, Heard::ByNoOne),
                    Some(down) if *repeat => (down, Heard::ByAll),
                    _ => {
                        let down = Down {
                            key: *physical_key,
                            is_the_windows: false,
                            heard_by: self.open.last().cloned().into_iter().collect(),
                        };
                        (down, Heard::ByAll)
                    }
                };
                self.down.push(down);
                heard
            }
            Event::Keyboard(keyboard::Event::KeyReleased { physical_key, .. }) => {
                let at = self.down.iter().position(|down| down.key == *physical_key);
                match at.map(|at| self.down.swap_remove(at)) {
                    Some(mut down) if down.is_the_windows => {
                        down.heard_by.retain(|it| self.open.contains(it));
                        Heard::By(down.heard_by)
                    }
                    _ => Heard::ByAll,
                }
            }
            // It is not told of what is released from now on
            Event::Window(window::Event::Unfocused) => {
                self.down.clear();
                Heard::ByAll
            }
            _ => Heard::ByAll,
        }
    }
}

/// Whether `event` changes what is known of the keys
fn is_noted(event: &Event) -> bool {
    use keyboard::Event::{KeyPressed, KeyReleased};
    matches!(
        event,
        Event::Keyboard(KeyPressed { .. } | KeyReleased { .. })
            | Event::Window(window::Event::Unfocused)
    )
}

// --- The layers that are children of the root ----------------------------------

/// A layer that is laid out in the window itself: the view, or what stands over it
pub(crate) struct Layer<'a, Message> {
    content: Element<'a, Message>,
    is: Is<Message>,
}

/// Which layer of the window one is. There is one of each at the most
enum Is<Message> {
    TheView,
    TheToasts,
    /// It stands at a passage of the view
    APopUp {
        at: Passage,
        /// Sent when the person leaves it, or the passage has gone of one that goes with it
        left: Message,
        /// It holds something, and has the focus for that
        takes: Option<Taking>,
    },
    /// It takes the focus, and covers those under it
    ADialog(Taking),
}

impl<Message> Is<Message> {
    /// Its place, from the bottom, which is that of its kind alone
    fn place(&self) -> u8 {
        match self {
            Self::TheView => 0,
            Self::TheToasts => 1,
            Self::APopUp { .. } => 2,
            Self::ADialog(_) => 3,
        }
    }
    /// It has the focus on loan while it is open
    fn takes(&self) -> Option<&Taking> {
        match self {
            Self::TheView | Self::TheToasts => None,
            Self::APopUp { takes, .. } => takes.as_ref(),
            Self::ADialog(takes) => Some(takes),
        }
    }
    /// Those under it are not to be used
    fn covers(&self) -> bool {
        self.takes().is_some_and(|takes| takes.covers)
    }
    /// It stands over a part of the view and takes the focus from nobody, but has a
    /// control that Tab can come to
    fn is_aside(&self) -> bool {
        matches!(self, Self::TheToasts | Self::APopUp { takes: None, .. })
    }
    /// The pointer is on it, where it lies over a part of those under it alone. `tree` and
    /// `layout` are the layer's
    fn is_under(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor) -> bool {
        match self {
            Self::TheToasts => are_under(layout, cursor),
            Self::APopUp { .. } => Stood::kept_in(tree).is_some_and(|it| it.is_under(cursor)),
            Self::TheView | Self::ADialog(_) => false,
        }
    }
    fn map<B>(self, to: impl Fn(Message) -> B) -> Is<B> {
        match self {
            Self::TheView => Is::TheView,
            Self::TheToasts => Is::TheToasts,
            Self::APopUp { at, left, takes } => Is::APopUp {
                at,
                left: to(left),
                takes,
            },
            Self::ADialog(takes) => Is::ADialog(takes),
        }
    }
}

/// How many of `layers` are covered: those under a dialog
fn covered<Message>(layers: &[Layer<'_, Message>]) -> usize {
    let covering = layers.iter().rposition(|layer| layer.is.covers());
    covering.unwrap_or(0)
}

impl<'a, Message: 'a> Layer<'a, Message> {
    /// A dialog, which `name` tells from another that takes its place. `begins_at` has
    /// the focus as it opens
    pub(crate) fn dialog(name: Id, content: Element<'a, Message>, begins_at: Id) -> Self {
        let takes = Taking {
            kind: Kind::Dialog,
            name: Some(name),
            begins_at: Some(begins_at),
            asked: Asked::default(),
            covers: true,
        };
        Self {
            content,
            is: Is::ADialog(takes),
        }
    }
    /// The window's toasts, which are laid out in the room of its content
    pub(crate) fn toasts(content: Element<'a, Message>) -> Self {
        Self {
            content,
            is: Is::TheToasts,
        }
    }
    /// A pop-up at a passage of the view, which sends `left` when the person leaves it. One
    /// that `holds` something has the focus while it is open, and is told from another that
    /// takes its place by that name
    pub(crate) fn pop_up(
        content: Element<'a, Message>,
        at: Passage,
        left: Message,
        holds: Option<Id>,
    ) -> Self {
        let takes = holds.map(|name| Taking {
            kind: Kind::PopUp,
            name: Some(name),
            begins_at: None,
            asked: Asked::default(),
            covers: false,
        });
        Self {
            content,
            is: Is::APopUp { at, left, takes },
        }
    }
    pub(crate) fn map<B: 'a>(self, to: impl Fn(Message) -> B + 'a) -> Layer<'a, B> {
        Layer {
            is: self.is.map(&to),
            content: self.content.map(to),
        }
    }
}

/// A [`Layer`] that is laid out, with the tree of its widgets
struct Laid<'s, 'a, Message> {
    is: &'s Is<Message>,
    content: &'s mut Element<'a, Message>,
    tree: &'s mut Tree,
    layout: Layout<'s>,
}

/// The layers from the bottom, each with what is its own of `trees` and `layout`. One
/// that has none there is left out: the tree was not made for this root
fn laid<'s, 'a, Message>(
    layers: &'s mut [Layer<'a, Message>],
    trees: &'s mut [Tree],
    layout: Layout<'s>,
) -> Vec<Laid<'s, 'a, Message>> {
    let layers = layers.iter_mut().zip(trees).zip(layout.children());
    let laid = layers.map(|((layer, tree), layout)| Laid {
        is: &layer.is,
        content: &mut layer.content,
        tree,
        layout,
    });
    laid.collect()
}

impl<Message> Laid<'_, '_, Message> {
    fn kind(&self) -> Option<Kind> {
        self.is.takes().map(|takes| takes.kind)
    }

    fn is_under(&self, cursor: mouse::Cursor) -> bool {
        self.is.is_under(self.tree, self.layout, cursor)
    }

    fn operate(&mut self, renderer: &Renderer, operation: &mut dyn Operation) {
        let content = self.content.as_widget_mut();
        content.operate(self.tree, self.layout, renderer, operation);
    }

    fn probe(&mut self, renderer: &Renderer) -> FocusProbe {
        let mut probe = FocusProbe::default();
        self.operate(renderer, &mut probe);
        probe
    }

    /// It is a pop-up that took the focus and has it still
    fn is_a_pop_up_with_the_focus(&mut self, renderer: &Renderer) -> bool {
        self.kind() == Some(Kind::PopUp) && self.probe(renderer).focused_bounds().is_some()
    }

    /// As [`Self::operate`], where the focus is not to leave the layer. An application
    /// that gives it to a control of the view takes it from every other, and the one
    /// here has it back
    fn operate_and_keep_the_focus(&mut self, renderer: &Renderer, operation: &mut dyn Operation) {
        if !may_move_the_focus(operation, self.layout.bounds()) {
            return self.operate(renderer, operation);
        }
        let before = self.probe(renderer).focused;
        self.operate(renderer, operation);
        self.give_back(renderer, before);
    }

    /// What had the focus in here `before` has it again, where nothing here has it now
    fn give_back(&mut self, renderer: &Renderer, before: Option<Id>) {
        // One without a name can have it now
        if before.is_some() && self.probe(renderer).focused_bounds().is_none() {
            self.operate(renderer, &mut give_focus(before, FocusEffect::GivesBack));
        }
    }

    /// It is a pop-up whose passage is out of sight
    fn is_out_of_sight(&self) -> bool {
        matches!(self.is, Is::APopUp { .. })
            && Stood::kept_in(self.tree).is_some_and(|stood| !stood.is_seen())
    }
}

/// `operation`, which may move the focus, goes through `layers`, of which the pop-up `at`
/// that place has it. Out of that the focus goes only where the application gives it to
/// something else by its name, and the pop-up is left then, as by a press beside it.
///
/// Tab and a name to give the focus to both come as an operation through the window, and do
/// not say which they are. But they differ in what they do with the controls that they
/// meet, and so the pop-up's are the first ([`Did`]):
///
/// - Tab asks each whether it has the focus. In a second pass it takes it from one and
///   gives it to the next, or does nothing where there is only one.
/// - What looks for a name may ask nothing of any, and only note that it is there. Then, or
///   at once, it takes the focus from all but the one that it means.
fn operate_around<Message>(
    layers: &mut [Laid<'_, '_, Message>],
    at: usize,
    renderer: &Renderer,
    operation: &mut dyn Operation,
    lend: &dyn Fn(Lent),
) {
    let Some(pop_up) = layers.get_mut(at) else {
        return;
    };
    let before = pop_up.probe(renderer).focused;
    let mut did = Did::default();
    lend(Lent::No);
    pop_up.operate(
        renderer,
        &mut Watched {
            operation,
            did: &mut did,
        },
    );
    let is_for_another = did.takes && !did.gives;
    if !is_for_another {
        lend(Lent::ToAPopUp);
    }
    let mut is_elsewhere = false;
    for (other, layer) in layers.iter_mut().enumerate() {
        if other == at {
            continue;
        }
        if is_for_another {
            layer.operate(renderer, operation);
            is_elsewhere |= layer.probe(renderer).focused_bounds().is_some();
        } else if did == Did::default() {
            // It sees the names, and the focus stays. Tab can be it too, which goes on from
            // the only control there is
            layer.operate(renderer, &mut Covered::shows_names(operation));
        } else {
            layer.operate(renderer, &mut Covered::shows_nothing(operation));
        }
    }
    lend(Lent::No);
    if let Some(pop_up) = layers.get_mut(at) {
        match Stood::kept_in_mut(pop_up.tree).filter(|_| is_elsewhere) {
            Some(stood) => stood.leave(),
            None => pop_up.give_back(renderer, before),
        }
    }
    if did.takes || did.gives {
        for (other, layer) in layers.iter_mut().enumerate() {
            if other == at || is_elsewhere {
                layer.operate(renderer, &mut NotifyFocusChanged);
            }
        }
    }
}

/// What an operation did with the controls that it met
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Did {
    asks: bool,
    takes: bool,
    gives: bool,
}

/// An operation that is watched in what it does with the controls that it meets
struct Watched<'o> {
    operation: &'o mut dyn Operation,
    did: &'o mut Did,
}

/// A control, as an operation has it that is [`Watched`]
struct WatchedControl<'c> {
    control: &'c mut dyn operation::Focusable,
    did: &'c mut Did,
    asks: Cell<bool>,
}

impl operation::Focusable for WatchedControl<'_> {
    fn is_focused(&self) -> bool {
        self.asks.set(true);
        self.control.is_focused()
    }
    fn focus(&mut self) {
        self.did.gives = true;
        self.control.focus();
    }
    fn unfocus(&mut self) {
        self.did.takes = true;
        self.control.unfocus();
    }
}

impl Operation for Watched<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let did = &mut *self.did;
        (self.operation).traverse(&mut |operation| {
            operate(&mut Watched {
                operation,
                did: &mut *did,
            });
        });
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        control: &mut dyn operation::Focusable,
    ) {
        let mut watched = WatchedControl {
            control,
            did: &mut *self.did,
            asks: Cell::default(),
        };
        self.operation.focusable(id, bounds, &mut watched);
        let asks = watched.asks.get();
        self.did.asks |= asks;
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.operation.container(id, bounds);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        (self.operation).scrollable(id, bounds, content, translation, state);
    }
    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::TextInput,
    ) {
        self.operation.text_input(id, bounds, state);
    }
    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.operation.text(id, bounds, text);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        self.operation.custom(id, bounds, state);
    }
    fn set_window_id(&mut self, id: window::Id) {
        self.operation.set_window_id(id);
    }
    fn pre_operation(&mut self, id: Option<&Id>) {
        self.operation.pre_operation(id);
    }
}

/// Looks for the passage that the pop-up stands at, where there is one among `layers`, in
/// the view as it is scrolled now, and has the pop-up stand there
fn stand<Message>(layers: &mut [Laid<'_, '_, Message>], renderer: &Renderer, window: Rectangle) {
    let Some((view, over)) = layers.split_first_mut() else {
        return;
    };
    for layer in over {
        if let Is::APopUp { at, .. } = layer.is
            && let Some(stood) = Stood::kept_in_mut(layer.tree)
        {
            let texts = &mut |operation: &mut dyn Operation| view.operate(renderer, operation);
            let at = selecting::find(at, &mut stood.texts, window, texts);
            layer.operate(renderer, &mut Stands { at, window });
        }
    }
}

/// Brings the passage into view of a pop-up that is typed in, where that is out of sight.
/// Whether it did something for it, and the next frame is to look at it again
fn bring<Message>(layers: &mut [Laid<'_, '_, Message>], renderer: &Renderer) -> bool {
    let Some((view, over)) = layers.split_first_mut() else {
        return false;
    };
    let mut has_moved = false;
    for layer in over {
        if let Is::APopUp { at, .. } = layer.is
            && let Some(stood) = Stood::kept_in_mut(layer.tree)
            && stood.is_to_be_brought()
        {
            let texts = &mut |operation: &mut dyn Operation| view.operate(renderer, operation);
            selecting::bring_into_view(at, &stood.texts, texts);
            has_moved = true;
        }
    }
    has_moved
}

/// Whether `operation` is one that a person or the application moves the focus by
pub(crate) fn may_move_the_focus(operation: &mut dyn Operation, bounds: Rectangle) -> bool {
    let mut effect = FocusEffect::default();
    operation.custom(None, bounds, &mut effect);
    effect == FocusEffect::MayMove
}

/// A button of a toast has the focus, or one of a pop-up that only offers it
struct Aside {
    control: Id,
    /// What had it in the view before
    place: Option<Id>,
}

/// The pointer, as those have it that stand under a layer which it `is_on`: it is on
/// nothing of theirs. What `is_pressed` in the view keeps it wherever it goes, as a slider
/// that is held does, or a text that is being selected
fn beneath(is_on: bool, cursor: mouse::Cursor, is_pressed: bool) -> mouse::Cursor {
    match !is_pressed && is_on {
        true => mouse::Cursor::Unavailable,
        false => cursor,
    }
}

/// Where the content of a window is: under its header, where the view has the toolkit's
#[derive(Default)]
struct Content(Option<Rectangle>);
leaves_the_focus!(Content);
impl LeavesTheFocus for Content {
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if self.0.is_none() && id == Some(&Id::new("COSMIC_content_container")) {
            self.0 = Some(bounds);
        }
    }
}

/// An operation, as it goes through a layer that is covered: all of it but what asks for
/// the focus or moves it. What can have the focus there is not shown to it, or by its name
/// alone, and what follows the focus is told that it stays where it is
pub(crate) struct Covered<'o>(&'o mut dyn Operation, Shows);

/// What an operation sees of the controls of a layer that is [`Covered`]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Nothing,
    /// That one of this name is there. It seems not to have the focus, and takes none
    Names,
}

impl<'o> Covered<'o> {
    pub(crate) fn shows_nothing(operation: &'o mut dyn Operation) -> Self {
        Self(operation, Shows::Nothing)
    }
    fn shows_names(operation: &'o mut dyn Operation) -> Self {
        Self(operation, Shows::Names)
    }
}

/// A control of which only the name is shown
struct NameAlone;

impl operation::Focusable for NameAlone {
    fn is_focused(&self) -> bool {
        false
    }
    fn focus(&mut self) {}
    fn unfocus(&mut self) {}
}

impl Operation for Covered<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let shows = self.1;
        (self.0).traverse(&mut |operation| operate(&mut Covered(operation, shows)));
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn operation::Focusable) {
        if self.1 == Shows::Names && id.is_some() {
            self.0.focusable(id, bounds, &mut NameAlone);
        }
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.0.container(id, bounds);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        self.0.scrollable(id, bounds, content, translation, state);
    }
    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::TextInput,
    ) {
        self.0.text_input(id, bounds, state);
    }
    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.text(id, bounds, text);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(effect) = state.downcast_mut::<FocusEffect>() {
            *effect = FocusEffect::Leaves;
        } else if !state.is::<Wanted>() {
            self.0.custom(id, bounds, state);
        }
    }
    fn set_window_id(&mut self, id: cosmic::iced::window::Id) {
        self.0.set_window_id(id);
    }
    fn pre_operation(&mut self, id: Option<&Id>) {
        self.0.pre_operation(id);
    }
}

/// What a layer that is covered hears of `event`: the frames and all that is about the
/// window itself, but no file that is brought over it; which modifiers are held, so that
/// none is held for it for ever; and the end of what began in it. That is a press, which
/// does nothing, as it has no pointer to be over anything with (`crate::press`); a key
/// that it was given as it went down ([`Heard::By`]); a drag, and what was dropped on
/// it, which comes after the drop; and a word half written
fn heard_when_covered(event: &Event, is_heard: bool) -> Option<Event> {
    match event {
        _ if !is_heard => None,
        Event::Window(window::Event::FileHovered(_) | window::Event::FileDropped(_)) => None,
        Event::Window(_)
        | Event::InputMethod(input_method::Event::Closed)
        | Event::Dnd(
            DndEvent::Source(SourceEvent::Finished | SourceEvent::Cancelled)
            | DndEvent::Offer(
                _,
                OfferEvent::Leave | OfferEvent::LeaveDestination | OfferEvent::Data { .. },
            ),
        )
        | Event::PlatformSpecific(_)
        | Event::Keyboard(
            keyboard::Event::ModifiersChanged(_) | keyboard::Event::KeyReleased { .. },
        )
        | Event::Mouse(mouse::Event::ButtonReleased(_) | mouse::Event::CursorLeft)
        | Event::Touch(touch::Event::FingerLost { .. }) => Some(event.clone()),
        Event::Touch(touch::Event::FingerLifted { id, position }) => {
            let (id, position) = (*id, *position);
            Some(Event::Touch(touch::Event::FingerLost { id, position }))
        }
        _ => None,
    }
}

/// Whether `event` begins something that is not to go on to the application while a layer
/// covers the view: a press or the wheel, wherever it is, and a key. The keys that move
/// the focus on do go on, as the toolkit moves it by what nobody took
fn is_kept_by_what_covers(event: &Event) -> bool {
    use keyboard::{Event::KeyPressed, Key, key::Named};
    match event {
        Event::Keyboard(KeyPressed {
            key: Key::Named(Named::Tab),
            modifiers,
            ..
        }) => modifiers.control(),
        Event::Keyboard(KeyPressed { .. })
        | Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
        | Event::Touch(touch::Event::FingerPressed { .. }) => true,
        _ => false,
    }
}

/// Give the focus to what `target` says, of all that the layers show: what is in them
/// and the pop-ups over that, whatever they are and at any depth.
/// `target` is told what can have the focus and what has it, and says whether
/// this lends the focus or gives it back, and to what. Where that is nothing the
/// focus stays, and what remembers who has it is told of the [`FocusEffect`] all the
/// same. The pop-ups are laid out and traversed for it, once, before it is asked,
/// so that what they hold is in the registry then. This is done only as a layer
/// opens and closes.
///
/// To the layer that takes the focus from those under it, this is not a loan: a control of
/// its own is gone to, and is brought into view.
fn move_focus<Message>(
    layers: &mut [Laid<'_, '_, Message>],
    renderer: &Renderer,
    viewport: &Rectangle,
    translation: Vector,
    target: impl FnOnce(&Shown) -> (FocusEffect, Option<Id>),
) {
    let mut shown = Shown(Vec::with_capacity(layers.len()));
    let mut overs = Vec::with_capacity(layers.len());
    for layer in layers.iter_mut() {
        let kind = layer.kind();
        let mut probe = FocusProbe::default();
        layer.operate(renderer, &mut probe);
        let content = layer.content.as_widget_mut();
        let over = content.overlay(layer.tree, layer.layout, renderer, viewport, translation);
        if let Some(over) = over {
            let mut over = overlay::Nested::new(over);
            let node = over.layout(renderer, viewport.size());
            over.operate(Layout::new(&node), renderer, &mut probe);
            overs.push((over, node));
        }
        shown.0.push((kind, probe));
    }
    let (effect, given) = target(&shown);
    let mut focus = give_focus(given.clone(), effect);
    for (over, node) in &mut overs {
        over.operate(Layout::new(node), renderer, &mut focus);
    }
    drop(overs);
    for (layer, (_, probe)) in layers.iter_mut().zip(&shown.0) {
        let takes = |target: &Id| effect == FocusEffect::Lends && probe.ids.contains(target);
        match given.as_ref().filter(|target| takes(target)) {
            Some(_) => layer.operate(renderer, &mut give_focus(given.clone(), FocusEffect::Moves)),
            None => layer.operate(renderer, &mut focus),
        }
    }
}

/// Finishes a `.one_stop()` list's focus claim across `layers`: unfocuses
/// every control outside that list's rows (headings, page controls, outside
/// controls, other lists) and notifies every other list (including empty or
/// waiting ones) that focus moved outside it.
fn finish_claimed_list_focus<Message>(
    layers: &mut [Laid<'_, '_, Message>],
    renderer: &Renderer,
    keep: u64,
) {
    for layer in layers.iter_mut() {
        layer.operate(renderer, &mut UnfocusOutsideRows { keep });
    }
    for layer in layers {
        layer.operate(renderer, &mut NotifyFocusChanged);
    }
}

/// Tells what is gone through next to whom it has lent the focus: a layer that is
/// covered to the dialog, one under a pop-up that has it to that, and those that have lent
/// it to neither to the menus, where the window `has_menus` open. It is each layer's to be
/// told and not the window's, as a dialog has the focus itself
fn lending<'w, Message: 'w>(
    window: Option<&'w crate::window::Binding<'_, Message>>,
    has_menus: bool,
) -> impl Fn(Lent) + 'w {
    move |lent| {
        if let Some(window) = window {
            window.lend(match lent {
                Lent::No if has_menus => Lent::ToAMenu,
                lent => lent,
            });
        }
    }
}

// --- The root ------------------------------------------------------------------

/// What a root keeps between views
#[derive(Default)]
pub(crate) struct State {
    /// The place of each layer that there is a tree of, in their order ([`Is::place`])
    layers: Vec<u8>,
    places: Places,
    /// The panels of the open chain of menus by depth, the root first: as many as it
    /// has, from [`Self::hold`]
    pub(crate) panels: Vec<PanelState>,
    pub(crate) chain: ChainState,
    aside: Option<Aside>,
    /// Something is pressed in the view
    is_pressed: bool,
}

impl State {
    /// Keep one record for each of `count` panels: a panel that has closed
    /// loses its own, and one that opens starts with a new one.
    pub(crate) fn hold(&mut self, count: usize) {
        self.panels.resize_with(count, PanelState::default);
    }
}

pub(crate) fn host<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Host<'a, Message> {
    let view = Layer {
        content: content.into(),
        is: Is::TheView,
    };
    Host {
        layers: vec![view],
        open: Open::None,
        dismiss: None,
        close: None,
        no_fit: None,
        anchors: Anchors::default(),
        open_sources: Vec::new(),
        window: None,
        protected_keys: false,
    }
}

/// The root of a window
pub(crate) struct Host<'a, Message> {
    /// The view and what stands over it, from the bottom. Those under a dialog hear what
    /// [`heard_when_covered`] lets through
    layers: Vec<Layer<'a, Message>>,
    /// Exactly one chain of menus, or none, over all the layers
    pub(crate) open: Open<'a, Message>,
    dismiss: Option<Message>,
    close: Option<Box<dyn Fn(usize) -> Message + 'a>>,
    no_fit: Option<Box<dyn Fn(usize) -> Message + 'a>>,
    anchors: Anchors,
    open_sources: Vec<Id>,
    window: Option<crate::window::Binding<'a, Message>>,
    protected_keys: bool,
}

impl<'a, Message: 'a> Host<'a, Message> {
    /// The host's chain, in place of any it was given before: a host has one
    /// at the most. No panels are no chain. A test gives it so: a window makes its
    /// panels once their source is laid out ([`Self::chain_from`]).
    #[cfg(test)]
    pub fn chain(mut self, panels: Vec<Panel<'a, Message>>) -> Self {
        let Some(root) = panels.first() else {
            self.open = Open::None;
            return self;
        };
        let source = root.hangs_from().cloned();
        self.chain_from(source, None, move || panels)
    }
    /// The host's chain, opened from `source`, its panels made once `source`
    /// has been laid out: for panels made from what a source declares.
    /// `control` is the control in it that asked for them
    /// ([`Anchors::record_control`]), which has the focus once they close.
    pub(crate) fn chain_from(
        mut self,
        source: Option<Id>,
        control: Option<Id>,
        provide: impl FnOnce() -> Vec<Panel<'a, Message>> + 'a,
    ) -> Self {
        self.open = Open::Asked {
            asked: Asked { source, control },
            panels: Box::new(provide),
        };
        self
    }
    /// `layer` stands over the view, where there is one, at its own place among the others
    /// whichever is said first, and in place of one of its kind that was said before
    pub(crate) fn over(mut self, layer: Option<Layer<'a, Message>>) -> Self {
        if let Some(layer) = layer {
            self.layers.retain(|it| it.is.place() != layer.is.place());
            self.layers.push(layer);
        }
        self.layers.sort_by_key(|layer| layer.is.place());
        self
    }
    pub fn anchors(mut self, anchors: Anchors) -> Self {
        self.anchors = anchors;
        self
    }
    pub fn on_dismiss(mut self, message: Message) -> Self {
        self.dismiss = Some(message);
        self
    }
    /// Escape/Left in a submenu asks the app to keep this many parent panels.
    pub fn on_close(mut self, close: impl Fn(usize) -> Message + 'a) -> Self {
        self.close = Some(Box::new(close));
        self
    }
    /// Actual opening sources of existing native surfaces outside this chain.
    /// They use the same own-source information suppression and timer lifecycle
    /// as in-window panels, without rebuilding or disabling their controls.
    pub fn open_sources(mut self, sources: impl IntoIterator<Item = Id>) -> Self {
        self.open_sources = sources.into_iter().collect();
        self
    }
    /// Emitted once on the next event when a panel has no complete fit. No
    /// implicit clipping or scrolling is introduced; the app chooses fallback.
    pub fn on_no_fit(mut self, no_fit: impl Fn(usize) -> Message + 'a) -> Self {
        self.no_fit = Some(Box::new(no_fit));
        self
    }
    /// Make this host a window's root (see `crate::window`).
    pub(crate) fn window(mut self, binding: crate::window::Binding<'a, Message>) -> Self {
        self.window = Some(binding);
        self
    }
    /// See `crate::window::Mount::protected_keys`.
    pub(crate) fn protected_keys(mut self, protected: bool) -> Self {
        self.protected_keys = protected;
        self
    }
    /// The place of each layer, from the bottom
    fn places(&self) -> Vec<u8> {
        self.layers.iter().map(|layer| layer.is.place()).collect()
    }
    fn enter(&self) -> Option<crate::window::Scope> {
        self.window.as_ref().map(crate::window::Binding::enter)
    }
    /// A menu is open over all the layers
    fn has_menus(&self) -> bool {
        self.open.is_some() || !self.open_sources.is_empty()
    }
    /// The root's own handling of an event, inside its window's frame
    /// policy (`Widget::update`). One that `is_given_back` was held for a selection, and
    /// nothing came of it
    #[allow(clippy::too_many_arguments)]
    fn update_window(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        heard: &Heard,
        is_given_back: bool,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) where
        Message: Clone,
    {
        let Tree {
            state, children, ..
        } = tree;
        let state = state.downcast_mut::<State>();
        let lend = lending(self.window.as_ref(), self.has_menus());
        lend(Lent::No);
        let covered = covered(&self.layers);
        let mut layers = laid(&mut self.layers, children, layout);
        if let Some(window) = &self.window {
            window.begin_event();
        }
        if self.open.panels().is_empty()
            && let Some(missing) = self
                .window
                .as_ref()
                .and_then(|w| w.chain_without_panels.as_ref())
        {
            shell.publish(missing.clone());
        }
        if matches!(event, Event::Window(window::Event::Unfocused)) {
            self.anchors.deactivate();
            state.chain.keyboard_entry = None;
            if self.open.is_some()
                && let Some(message) = &self.dismiss
            {
                shell.publish(message.clone());
            }
        } else if matches!(event, Event::Window(window::Event::Focused)) {
            self.anchors.activate();
        }
        // Tab leaves a menu through the same native group route as the
        // surrounding controls: what opened the menu has the focus before
        // the base wrapper handles this event, and the move starts there.
        if state.chain.act == Some(Act::Left) && is_leaving_key(event) {
            let target = |shown: &Shown| state.places.leave(shown, &self.anchors);
            move_focus(&mut layers, renderer, viewport, Vector::ZERO, target);
        }
        let (covered, active) = layers.split_at_mut(covered);
        // Who hears the keys: the dialog, or the view with what stands over a part of it
        let Some(uppermost) = active.last() else {
            return;
        };
        let kind = uppermost.is.covers().then(|| uppermost.kind()).flatten();
        // Only keys need the focus. A protected input (an embedded page
        // that gets the keys the tree leaves) takes every key.
        let keys = matches!(event, Event::Keyboard(_)) && !self.protected_keys;
        let probe = |active: &mut [Laid<'_, 'a, Message>]| {
            let mut active = active.iter_mut().filter(|_| keys);
            active.find_map(|layer| layer.probe(renderer).focused)
        };
        let before = probe(active);
        if matches!(event, Event::Keyboard(_) | Event::Mouse(_)) {
            state.chain.keyboard_entry = None;
            if self.open.panels().is_empty()
                && is_opening_event(event)
                && before
                    .as_ref()
                    .is_some_and(|id| self.anchors.focused_trigger(id))
            {
                state.chain.keyboard_entry = Some(0);
            }
        }
        if keys && self.anchors.dismiss_keyboard_card(event, shell) {
            return;
        }
        // A press that may select what is read, and a key that is for it, are for nobody else
        // (`crate::reading`)
        let for_reading = match event {
            Event::Keyboard(_) => keys && heard.is_for(kind),
            _ => !is_given_back,
        };
        let is_press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        );
        let on_it = |layer: &Laid<'_, 'a, Message>| layer.is_under(cursor);
        let pressed = active.iter().rposition(on_it).filter(|_| is_press);
        // The pop-up is told of a press beside it before that does something else, and once
        let is_new = is_press && !is_given_back && cursor.position().is_some();
        // What had the focus in it before this key
        let (mut has_the_focus, mut had_it) = (false, None);
        for (at, layer) in active.iter_mut().enumerate() {
            let Is::APopUp { left, takes, .. } = layer.is else {
                continue;
            };
            // Since the application said that it is open its passage has gone, or the
            // application has given the focus to something else
            let is_left = Stood::kept_in_mut(layer.tree).is_some_and(Stood::is_left);
            let is_beside = takes.is_some() && is_new && pressed != Some(at);
            if is_left || is_beside {
                shell.publish(left.clone());
            }
            if takes.is_some() {
                let probe = layer.probe(renderer);
                (has_the_focus, had_it) = (probe.focused_bounds().is_some(), probe.focused);
            }
        }
        crate::window::reading(|it| {
            it.looks_again(&mut |operation| {
                for layer in active.iter_mut() {
                    layer.operate(renderer, operation);
                }
            });
        });
        let texts = &mut |operation: &mut dyn Operation| {
            let shown = active.iter_mut().enumerate();
            for (_, layer) in shown.filter(|(at, _)| pressed.is_none_or(|on| on == *at)) {
                layer.operate(renderer, operation);
            }
        };
        let held = crate::window::modifiers();
        let selects = |it: &mut Selecting| it.hears(event, cursor, held, texts, shell);
        let is_taken = for_reading && crate::window::reading(selects) == Some(true);
        if is_taken {
            shell.capture_event();
        } else if heard.is_for(kind) {
            let mut cursor = cursor;
            for (at, layer) in active.iter_mut().enumerate().rev() {
                layer.content.as_widget_mut().update(
                    layer.tree,
                    event,
                    layer.layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
                if let Is::APopUp { left, takes, .. } = layer.is {
                    let is_seen = Stood::kept_in(layer.tree).is_some_and(Stood::is_seen);
                    let hears = has_the_focus || takes.is_none() && is_seen && keys;
                    if hears && is_escape(event) && !shell.is_event_captured() {
                        shell.publish(left.clone());
                        shell.capture_event();
                        // A text box lets go of the focus with this key. Where the
                        // pop-up stays open, who writes in it goes on there
                        layer.give_back(renderer, had_it.take());
                        // Held, it is for nobody after
                        if let Some(window) = &self.window {
                            window.keys().keep();
                        }
                    }
                    let types = matches!(
                        event,
                        Event::Keyboard(keyboard::Event::KeyPressed { .. }) | Event::InputMethod(_)
                    );
                    if types
                        && has_the_focus
                        && shell.is_event_captured()
                        && let Some(stood) = Stood::kept_in_mut(layer.tree)
                    {
                        stood.is_typed_in();
                        crate::frames::redraw(shell, crate::frames::Kind::Change);
                    }
                    if layer.is_a_pop_up_with_the_focus(renderer) {
                        lend(Lent::ToAPopUp);
                    }
                }
                // What is on this one, or was for it, is not for those under it
                if pressed == Some(at) && !matches!(layer.is, Is::TheToasts)
                    || shell.is_event_captured()
                {
                    break;
                }
                cursor = beneath(layer.is_under(cursor), cursor, state.is_pressed);
            }
            lend(Lent::No);
        }
        if let Some(list) = self
            .window
            .as_ref()
            .and_then(crate::window::Binding::take_claimed_list_focus)
        {
            finish_claimed_list_focus(active, renderer, list);
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                state.is_pressed = pressed.is_none();
            }
            Event::Mouse(mouse::Event::ButtonReleased(_))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
            | Event::Window(window::Event::Unfocused) => state.is_pressed = false,
            _ => {}
        }
        // The focus has left the one that had it, by a press
        if let Some(aside) = &state.aside {
            let layers = active.iter_mut().filter(|layer| layer.is.is_aside());
            let probes = layers.map(|layer| layer.probe(renderer));
            let mut its = probes.filter(|probe| probe.ids.contains(&aside.control));
            if its.any(|probe| probe.focused_bounds().is_none()) {
                state.aside = None;
            }
        }
        let is_covering = !covered.is_empty();
        if is_covering {
            lend(Lent::ToADialog);
            let is_release = matches!(event, Event::Keyboard(keyboard::Event::KeyReleased { .. }));
            for layer in covered {
                // The end of a key it hears where it heard it begin, and only there
                let is_heard = match is_release {
                    true => *heard != Heard::ByAll && heard.is_for(layer.kind()),
                    false => true,
                };
                let Some(event) = heard_when_covered(event, is_heard) else {
                    continue;
                };
                layer.content.as_widget_mut().update(
                    layer.tree,
                    &event,
                    layer.layout,
                    mouse::Cursor::Unavailable,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            lend(Lent::No);
        }
        let after = probe(active);
        if keys && is_navigation_event(event) && before != after {
            if let Some(id) = &after {
                self.anchors.keyboard_target(id);
            } else {
                self.anchors.leave_keyboard_target();
            }
        }
        // Native children first: an editor that acted on Escape (left, or
        // captured it) keeps it, and a card the pointer owns stays until the
        // pointer leaves. Otherwise Escape dismisses it and Alt+H opens the
        // focused control's information.
        let native_escape = is_escape(event) && before != after;
        if keys && !shell.is_event_captured() && !native_escape {
            self.anchors.information_key(event, after.as_ref(), shell);
        }
        // F10 opens the window's first top menu, as on the desktop; an
        // input that takes F10 itself (a terminal) has it first
        if keys
            && !shell.is_event_captured()
            && is_first_menu_key(event)
            && self
                .window
                .as_ref()
                .is_some_and(crate::window::Binding::open_first_menu)
        {
            shell.capture_event();
        }
        if keys && heard.is_for(kind) && !native_escape && !shell.is_event_captured() {
            let hears = |it: &mut Selecting| it.heard(event, clipboard, shell);
            if crate::window::reading(hears) == Some(true) {
                shell.capture_event();
            }
        }
        // Nobody has a menu there of their own
        let is_right_press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
        if *event == is_right_press
            && !shell.is_event_captured()
            && let (Some(window), Some(at)) = (&self.window, cursor.position())
            && crate::window::reading(|it| it.offers()) == Some(true)
        {
            let corner = layout.bounds().position();
            window.open_reading_menu(Point::ORIGIN + (at - corner));
            shell.capture_event();
        }
        // After all that is the dialog's own: no key and no press goes on from here to
        // what it covers, or to what the application does for those that nobody took
        if is_covering && is_kept_by_what_covers(event) {
            shell.capture_event();
        }
        self.anchors.update_timer(event, shell);
        if let Some(window) = &self.window {
            window.flush(shell);
        }
        // What was scrolled in this frame is drawn in it
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            if bring(&mut layers, renderer) {
                shell.invalidate_layout();
                crate::frames::redraw(shell, crate::frames::Kind::Change);
            }
            stand(&mut layers, renderer, *viewport);
        }
    }
}

/// A layer that nothing covers, as it is looked at ([`Host::active`])
struct Active<'s, 'a, Message> {
    is: &'s Is<Message>,
    content: &'s Element<'a, Message>,
    tree: &'s Tree,
    layout: Layout<'s>,
}

impl<'a, Message> Host<'a, Message> {
    /// The layers that nothing covers, from the bottom: a dialog alone, or the view and
    /// what stands over a part of it
    fn active<'s>(
        &'s self,
        tree: &'s Tree,
        layout: Layout<'s>,
    ) -> impl DoubleEndedIterator<Item = Active<'s, 'a, Message>> {
        let layers = self.layers.iter().zip(&tree.children);
        let layers = layers.zip(layout.children()).skip(covered(&self.layers));
        let layers = layers.map(|((layer, tree), layout)| Active {
            is: &layer.is,
            content: &layer.content,
            tree,
            layout,
        });
        layers.collect::<Vec<_>>().into_iter()
    }
    /// Those with the pointer as each has it, from the top
    fn active_under<'s>(
        &'s self,
        tree: &'s Tree,
        layout: Layout<'s>,
        mut cursor: mouse::Cursor,
    ) -> impl Iterator<Item = (Active<'s, 'a, Message>, mouse::Cursor)> {
        let is_pressed = tree.state.downcast_ref::<State>().is_pressed;
        self.active(tree, layout).rev().map(move |layer| {
            let its = cursor;
            let is_on = layer.is.is_under(layer.tree, layer.layout, cursor);
            cursor = beneath(is_on, cursor, is_pressed);
            (layer, its)
        })
    }
}

impl<'a, Message: Clone + 'a> Widget<Message, Theme, Renderer> for Host<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            layers: self.places(),
            ..State::default()
        })
    }
    fn children(&self) -> Vec<Tree> {
        // A panel's tree is kept with its record (`PanelState::tree`)
        let layers = self.layers.iter();
        layers.map(|layer| Tree::new(&layer.content)).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        let _window = self.enter();
        let state = tree.state.downcast_mut::<State>();
        // Each has the tree of its kind, whichever others there are now
        let known = std::mem::replace(&mut state.layers, self.places());
        let mut known: Vec<_> = known.into_iter().zip(tree.children.drain(..)).collect();
        let trees = self.layers.iter_mut().map(|layer| {
            let at = known.iter().position(|(is, _)| *is == layer.is.place());
            let its = at.map(|at| known.swap_remove(at).1);
            let mut tree = its.unwrap_or_else(|| Tree::new(&layer.content));
            tree.diff(layer.content.as_widget_mut());
            tree
        });
        tree.children = trees.collect();
        let menus = self.open.asked().map(|asked| Taking {
            kind: Kind::Menus,
            name: None,
            begins_at: None,
            asked: asked.clone(),
            covers: true,
        });
        let layers = self
            .layers
            .iter()
            .filter_map(|layer| layer.is.takes().cloned());
        let act = state.chain.act.take();
        let has_changed = state.places.meet(layers.chain(menus).collect(), act);
        if let Some(window) = &self.window {
            // Who uses a pop-up uses the view with it, and both hear the keys
            let open = state.places.open.iter();
            let open = open.filter(|layer| layer.covers);
            window.keys().meet(open, has_changed);
        }
        if !self.open.is_some() {
            state.hold(0);
            state.chain.keyboard_entry = None;
            state.chain.reported_no_fit = None;
        }
    }
    fn size(&self) -> Size<Length> {
        let view = self.layers.first();
        view.map_or(Size::new(Length::Shrink, Length::Shrink), |view| {
            view.content.as_widget().size()
        })
    }
    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        destinations: &mut DndDestinationRectangles,
    ) {
        let _window = self.enter();
        for layer in self.active(tree, layout) {
            let Active {
                content,
                tree,
                layout,
                ..
            } = layer;
            (content.as_widget()).drag_destinations(tree, layout, renderer, destinations);
        }
    }
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let _window = self.enter();
        let layers = self.active(tree, layout);
        let told = layers.map(|it| {
            it.content
                .as_widget()
                .a11y_nodes(it.layout, it.tree, cursor)
        });
        iced_accessibility::A11yTree::join(told)
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let _window = self.enter();
        let cursors = self.active_under(tree, layout, cursor);
        let covered = std::iter::repeat_n(mouse::Cursor::Unavailable, covered(&self.layers));
        let mut cursors: Vec<_> = cursors.map(|(_, its)| its).chain(covered).collect();
        let layers = self.layers.iter().zip(&tree.children);
        for (at, ((layer, tree), layout)) in layers.zip(layout.children()).enumerate() {
            let cursor = cursors.pop().unwrap_or_default();
            let content = layer.content.as_widget();
            let draw = |renderer: &mut Renderer| {
                content.draw(tree, renderer, theme, style, layout, cursor, viewport);
            };
            match at {
                0 => draw(renderer),
                _ => renderer.with_layer(*viewport, draw),
            }
        }
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _window = self.enter();
        let lend = lending(self.window.as_ref(), self.has_menus());
        let covered = covered(&self.layers);
        let state = tree.state.downcast_mut::<State>();
        let mut layers = laid(&mut self.layers, &mut tree.children, layout);
        let (covered, active) = layers.split_at_mut(covered);
        lend(Lent::ToADialog);
        for layer in covered.iter_mut() {
            layer.operate(renderer, &mut Covered::shows_nothing(operation));
        }
        let may_move = may_move_the_focus(operation, layout.bounds());
        // Out of this one the focus does not go
        let mut keeps = active.iter().position(|layer| layer.is.covers());
        if keeps.is_none() {
            let mut layers = active.iter_mut();
            keeps = layers.position(|layer| layer.is_a_pop_up_with_the_focus(renderer));
        }
        let has_asides = may_move && active.iter().any(|layer| layer.is.is_aside());
        let has_it = |layers: &mut [Laid<'_, 'a, Message>], is_aside: bool| {
            let mut layers = layers.iter_mut().filter(|it| it.is.is_aside() == is_aside);
            layers.find_map(|layer| layer.probe(renderer).focused)
        };
        let before = has_asides.then(|| has_it(active, false)).flatten();
        let is_a_pop_up = |at: &usize| active.get(*at).is_some_and(|it| !it.is.covers());
        let pop_up = keeps.filter(|_| may_move).filter(is_a_pop_up);
        let mut through = |operation: &mut dyn Operation| {
            for (at, layer) in active.iter_mut().enumerate() {
                lend(Lent::No);
                match keeps {
                    Some(keeps) if keeps == at => {
                        layer.operate_and_keep_the_focus(renderer, operation);
                    }
                    Some(_) => {
                        lend(Lent::ToAPopUp);
                        match may_move {
                            true => {
                                layer.operate(renderer, &mut Covered::shows_nothing(operation));
                            }
                            // What is asked is answered, and who has the focus too
                            false => layer.operate(renderer, operation),
                        }
                    }
                    None => layer.operate(renderer, operation),
                }
            }
        };
        if let Some(at) = pop_up {
            operate_around(active, at, renderer, operation, &lend);
        } else if may_move {
            let mut watch = TrackFocusMutated {
                inner: operation,
                mutated: false,
            };
            through(&mut watch);
            if watch.mutated {
                let concerned = |at: usize| keeps.is_none_or(|keeps| keeps == at);
                let layers = active.iter_mut().enumerate();
                for (_, layer) in layers.filter(|(at, _)| concerned(*at)) {
                    layer.operate(renderer, &mut NotifyFocusChanged);
                }
            }
        } else {
            through(operation);
        }
        lend(Lent::No);
        if has_asides {
            let was_on_one = state.aside.take();
            let control = has_it(active, true);
            state.aside = control.map(|control| Aside {
                control,
                // From one to the next it is what it was
                place: before.or_else(|| was_on_one?.place),
            });
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let _window = self.enter();
        let mut shape = mouse::Interaction::None;
        for (layer, cursor) in self.active_under(tree, layout, cursor) {
            let its = layer.content.as_widget().mouse_interaction(
                layer.tree,
                layer.layout,
                cursor,
                viewport,
                renderer,
            );
            shape = shape.max(its);
        }
        shape
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let _window = self.enter();
        // A window's root applies its frame policy to all the frames its
        // event asks for (`crate::frames`)
        let frames = self.window.as_ref().map(crate::window::Binding::frames);
        // The window's focus and suspension, as iced tells the window
        // itself (`crate::frames`), recorded before `Keys` checks whether the
        // window has the keyboard.
        if let Some(frames) = &frames {
            frames.observe(event);
        }
        if let Some(window) = self.window.as_ref() {
            window.observe_modifiers(event);
        }
        let heard = self.window.as_ref().map(|window| {
            let has_keyboard = window.window_has_keyboard();
            window.keys().root(event, has_keyboard)
        });
        let heard = heard.unwrap_or_default();
        if heard == Heard::ByNoOne {
            shell.capture_event();
            return;
        }
        let begun = frames.as_ref().map(|frames| frames.begin(event, shell));
        let button = mouse::Button::Left;
        let released = Event::Mouse(mouse::Event::ButtonReleased(button));
        // A press on letters is held until the button is let go. If it was a click and no
        // more, the view hears both now (`crate::reading::selecting`)
        let click = (*event == released)
            .then(|| crate::window::reading(Selecting::lets_go))
            .and_then(Option::flatten);
        if let Some(at) = click {
            let cursor = mouse::Cursor::Available(at);
            let pressed = Event::Mouse(mouse::Event::ButtonPressed(button));
            for event in [pressed, released] {
                // Each is an event by itself: who takes the one has not taken the other
                let mut sent = Vec::new();
                let mut own = Shell::new(&mut sent);
                self.update_window(
                    tree, &event, &heard, true, layout, cursor, renderer, clipboard, &mut own,
                    viewport,
                );
                shell.merge(own, |message| message);
            }
        } else {
            self.update_window(
                tree, event, &heard, false, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
        if let (Some(frames), Some(begun)) = (frames, begun) {
            frames.end(begun, shell);
        }
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _window = self.enter();
        crate::window::reading(Selecting::laid_out);
        // What stands over the view has the room that the view was given, and the toasts
        // that of its content
        let mut layers = self.layers.iter_mut().zip(&mut tree.children);
        let Some((view, view_tree)) = layers.next() else {
            return layout::Node::new(Size::ZERO);
        };
        let view = view.content.as_widget_mut();
        let under = view.layout(view_tree, renderer, limits);
        let size = under.size();
        let mut nodes = vec![under];
        for (layer, tree) in layers {
            let has_toasts = matches!(layer.is, Is::TheToasts) && takes_room(tree);
            let mut content = Content::default();
            if let Some(under) = nodes.first().filter(|_| has_toasts) {
                view.operate(view_tree, Layout::new(under), renderer, &mut content);
            }
            let content = content.0.filter(|_| has_toasts);
            let limits = match content {
                Some(room) => layout::Limits::new(Size::ZERO, room.size()),
                None => *limits,
            };
            let node = (layer.content.as_widget_mut()).layout(tree, renderer, &limits);
            nodes.push(match content {
                Some(room) => node.move_to(room.position()),
                None => node,
            });
        }
        let node = layout::Node::with_children(size, nodes);
        // What is asked of the window before its next overlay pass finds the pop-up too
        let mut layers = laid(&mut self.layers, &mut tree.children, Layout::new(&node));
        stand(&mut layers, renderer, Rectangle::with_size(limits.max()));
        node
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let _window = self.enter();
        let Tree {
            state, children, ..
        } = tree;
        let state = state.downcast_mut::<State>();
        let has_menus = self.has_menus();
        let covered = covered(&self.layers);
        let mut layers = laid(&mut self.layers, children, layout);
        stand(&mut layers, renderer, *viewport);
        let anchors = self.anchors.clone();
        // The open menus' sources, and the control that asked for the chain
        let mut opened: Vec<Id> = self.open.sources().cloned().collect();
        let control = self.open.asked();
        opened.extend(control.and_then(|asked| asked.control_now(&anchors)));
        opened.extend_from_slice(&self.open_sources);
        // One that had the focus has gone, and nobody has gone away from what had it before.
        // What opens in its place has that to return to
        let mut asides: Vec<_> = (layers.iter_mut())
            .filter(|layer| layer.is.is_aside())
            .collect();
        // Out of sight, what is offered is as good as gone, and nobody is to press it
        for layer in asides.extract_if(.., |layer| layer.is_out_of_sight()) {
            if layer.probe(renderer).focused_bounds().is_some() {
                layer.operate(renderer, &mut operation::focusable::unfocus::<()>());
            }
        }
        let mut probes = asides.into_iter().map(|layer| layer.probe(renderer));
        let mut held = state.places.held.iter();
        if held.all(|held| !held.layer.covers)
            && let Some(aside) = &state.aside
            && !probes.any(|probe| probe.ids.contains(&aside.control))
        {
            let place = state.aside.take().and_then(|aside| aside.place);
            let target = |shown: &Shown| match shown.focused(|_| true) {
                Some(_) => (FocusEffect::MayMove, None),
                None => {
                    // What pressed its button is not for what has the focus now
                    if let Some(window) = &self.window {
                        window.keys().keep();
                    }
                    (FocusEffect::GivesBack, place)
                }
            };
            move_focus(&mut layers, renderer, viewport, translation, target);
            if let Some(list) = self
                .window
                .as_ref()
                .and_then(crate::window::Binding::take_claimed_list_focus)
                && let Some(active) = layers.get_mut(covered..)
            {
                finish_claimed_list_focus(active, renderer, list);
            }
        }
        // A layer has the focus while it is open, and gives it back when it closes: to
        // something in the window's view, or in a pop-up over it
        if state.places.are_due() && !layers.is_empty() {
            // What opened a chain that has just closed still counts as open
            // here, and so can have the focus though the menu's own row has
            // disabled it
            let asked = state.places.asked().flat_map(|asked| {
                let control = asked.control_now(&anchors);
                asked.source.clone().into_iter().chain(control)
            });
            let asked: Vec<_> = asked.collect();
            anchors.begin(opened.iter().cloned().chain(asked));
            let target = |shown: &Shown| state.places.settle(shown, &anchors);
            move_focus(&mut layers, renderer, viewport, translation, target);
            if let Some(list) = self
                .window
                .as_ref()
                .and_then(crate::window::Binding::take_claimed_list_focus)
                && let Some(active) = layers.get_mut(covered..)
            {
                finish_claimed_list_focus(active, renderer, list);
            }
        }
        if let Some(window) = &self.window {
            window.begin();
        }
        lending(self.window.as_ref(), has_menus)(Lent::No);
        let mut asked = self.open.asked().into_iter();
        let reads = selecting::source();
        let is_reading_menu = asked.any(|asked| asked.source.as_ref() == Some(&reads));
        anchors.begin(opened);
        if is_reading_menu {
            anchors.record_menu(&reads, layout.bounds() + translation, viewport, false);
        }
        // A host given a tree that was not made for it has no layer to show anything
        // over: no overlay
        if layers.len() <= covered {
            return None;
        }
        let active = layers.into_iter().skip(covered);
        let shown = active.filter_map(|layer| {
            let content = layer.content.as_widget_mut();
            content.overlay(layer.tree, layer.layout, renderer, viewport, translation)
        });
        let mut shown: Vec<_> = shown.collect();
        let shown = match shown.len() {
            0 | 1 => shown.pop(),
            _ => Some(overlay::Group::with_children(shown).overlay()),
        };
        let chain = OpenChain {
            open: &mut self.open,
            state,
            dismiss: self.dismiss.as_ref(),
            close: self.close.as_deref(),
            no_fit: self.no_fit.as_deref(),
            window: self.window.as_ref(),
            viewport: *viewport,
            translation,
            anchors: &self.anchors,
            open_sources: &self.open_sources,
        };
        let overlay = chain.over(shown);
        match &self.window {
            Some(window) => overlay.map(|overlay| window.scope_overlay(overlay)),
            None => overlay,
        }
    }
}

impl<'a, Message: Clone + 'a> From<Host<'a, Message>> for Element<'a, Message> {
    fn from(host: Host<'a, Message>) -> Self {
        Element::new(host)
    }
}

/// The chain's way up through the layers
impl<'b, 'a, Message: Clone + 'a> OpenChain<'b, 'a, Message> {
    fn reborrow(&mut self) -> OpenChain<'_, 'a, Message> {
        OpenChain {
            open: self.open,
            state: self.state,
            ..*self
        }
    }
    /// What is over the layer just traversed: `shown`, the layer that it shows
    /// over itself, with the chain further up; or where it shows none, the
    /// chain.
    fn over(
        mut self,
        shown: Option<overlay::Element<'b, Message, Theme, Renderer>>,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if let Some(layer) = shown {
            return Some(overlay::Element::new(Box::new(Under {
                layer,
                under: self.anchors.layers(),
                chain: self,
            })));
        }
        self.meet();
        if self.open.is_some() {
            return Some(self.stand());
        }
        self.anchors.set_surfaces(Vec::new());
        None
    }
}

/// A layer over the window's view: itself, with the chain further up
struct Under<'b, 'a, Message> {
    layer: overlay::Element<'b, Message, Theme, Renderer>,
    /// How many layers are under it
    under: usize,
    chain: OpenChain<'b, 'a, Message>,
}

impl<'a, Message: Clone + 'a> overlay::Overlay<Message, Theme, Renderer>
    for Under<'_, 'a, Message>
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.layer.as_overlay_mut().layout(renderer, bounds)
    }
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let layer = self.layer.as_overlay();
        layer.draw(renderer, theme, style, layout, cursor);
    }
    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let layer = self.layer.as_overlay_mut();
        layer.operate(layout, renderer, operation);
    }
    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let layer = self.layer.as_overlay_mut();
        layer.update(event, layout, cursor, renderer, clipboard, shell);
    }
    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let layer = self.layer.as_overlay();
        layer.mouse_interaction(layout, cursor, renderer)
    }
    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        self.chain.anchors.begin_layer(self.under);
        let shown = self.layer.as_overlay_mut().overlay(layout, renderer);
        self.chain.reborrow().over(shown)
    }
    fn index(&self) -> f32 {
        self.layer.as_overlay().index()
    }
}

fn is_first_menu_key(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::F10),
            modifiers,
            ..
        }) if modifiers.is_empty()
    )
}

#[cfg(test)]
#[path = "window_layers_tests.rs"]
mod tests;
