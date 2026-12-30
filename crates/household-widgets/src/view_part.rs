// SPDX-License-Identifier: GPL-3.0-only

//! Parts: what a view is made of, and the words a view says about them.
//!
//! # A view is a tree of parts
//!
//! A [`Part`] is a component (a leaf value), or a container of parts. The
//! containers take a [`Kind`] and parts:
//!
//! - [`row`], [`column`] and [`wrap`] put parts beside or under one another.
//!   **The kind decides the space**: the inset round the parts and the gap
//!   between them, in the steps of the kit's scale (`spacing`). A view
//!   writes no number, and a container in a view is one frame of the
//!   drawn page, with that frame's padding and gap.
//! - [`frame`] is the container of one part: the kind's inset round it.
//! - [`scroller`] lets a part scroll down in less height than it needs, and
//!   [`sideways`] across in less width.
//!
//! A component goes into a container's list by `.into()`, or by saying one
//! of the words below, which also makes it a part.
//!
//! ```
//! use household_widgets::view::{IntoPart, Kind, Label, Part, column, frame, measure, row};
//!
//! fn card<'a, Message: 'a>(title: &'a str, note: &'a str) -> Part<'a, Message> {
//!     let heading = Label::new(title).one_line().named("heading");
//!     let body = Label::new(note).shrinks_to(measure::LABEL).grows();
//!     frame(Kind::Card, column(Kind::Card, [heading, row(Kind::ListRow, [body])])).named("card")
//! }
//! ```
//!
//! # The sharing words
//!
//! How a part takes width beside its neighbours is said in the model's
//! words, as methods on any part or component ([`IntoPart`]):
//!
//! | Word | Meaning |
//! |---|---|
//! | `.fixed()` | never squeezed and never widened: its own width |
//! | `.shrinks_to(floor)` | squeezed where there is too little room, no further than the floor, and never further than its own width |
//! | `.grows()` | takes its share of the room that is left |
//! | `.caps_at(measure)` | no wider than the measure, wherever the part is: a component is made that narrow, and growing gives it no more |
//! | `.centred()` | in the middle of the width left over round it, where its holder has any: in a column by itself, in a row with the other centred parts |
//!
//! A component has its own answer ([`Leaf::width`](super::Leaf::width)): a
//! label shrinks to the label floor and grows, a button is fixed. **The
//! view's word overrides the component's.** `.fixed()` and `.shrinks_to(..)`
//! say whether and how far the part is squeezed, and each replaces the
//! other; `.grows()` adds growing to either, and `.fixed()` takes it away.
//! So `.shrinks_to(floor).grows()` and `.grows().shrinks_to(floor)` are the
//! same, and a label made `.fixed()` neither shrinks nor grows.
//!
//! A container that is told nothing is squeezed down to what its own parts
//! allow, and **grows where a part in it grows**: a part grows into the
//! room its container has, so a container that kept to its own width would
//! leave it none. That goes all the way up, through frames, own roots and
//! scrollers; `.fixed()` on a container stops it there.
//!
//! A floor is a named measure or a length in text units, never a number
//! ([`Extent`], `measure`); a cap is a named measure. **The cap wins**: a
//! component that is fixed or wider than its cap is as wide as the cap, and
//! a floor above the cap is the cap. Two parts are wider than a cap below
//! what they need, and [`View::problems`] reports each: a container whose
//! parts cannot be that narrow, and a strip that scrolls sideways, whose
//! least width is its own floor and nothing else
//! ([`Scroller::ranges_from`]). A component is never wider than its cap:
//! one whose view cannot be that narrow is refused, the stage it is in is
//! never shown, and [`View::problems`] reports it by the same mistake
//! ([`Mistake::CapBelowTheLeastWidth`]).
//!
//! This is iced's own rule for its `Row` and `Column`, which take a
//! child's `Fill` into their own size when the child is pushed. It is said
//! here in the model's words because a view writes no `Length`.
//!
//! In height a part needs what it measures at its width, unless it ranges:
//! a [`scroller`] takes any height from its floor up
//! ([`Scroller::ranges_from`]), and scrolls. A container that holds a part
//! that ranges takes the height it is given, all the way up to the view,
//! so that the part has room to range in: a view says nothing for that.
//! A strip that scrolls sideways is such a container, of one part.
//!
//! A scroller that is told how high it may get ([`Scroller::up_to`]) does
//! not take the height it is given. It is as high as its content, no lower
//! than its floor and no higher than that, and scrolls beyond it: a text
//! box that "ranges from 2 to 12 lines".
//!
//! # Names
//!
//! `.named("label")` gives a part a name. Names nest as paths, as FigCraft
//! names frames: a part named `label` inside a part named `setting-row` is
//! `setting-row/label`, and a part with no name adds nothing to the path of
//! what it holds. A name may itself be a path (`setting-row/label`), for a
//! component that names its parts and has no part of its own round them.
//!
//! **What a name does.** Four things, and nothing else:
//!
//! - *It is how a part's box is found.* The boxes are read from what a
//!   view showed ([`View::shown`]), each under its name path, which is
//!   what the test against the specification reads.
//! - *A named scroller keeps its reading position by it.* A view's stages
//!   are different trees, and a scroller that is in two of them is one
//!   scroller to whoever is reading: its position is kept under the view
//!   ([`View::instance`]) and its name path, wherever a stage builds it.
//! - *An item keeps its state by it.* A component that holds a list of
//!   parts that come and go makes each of them an item under its name, as
//!   a section of settings does for every item of its card. An item is
//!   matched by its name among its neighbours and keeps everything in
//!   it, where the toolkit alone would give it what stood at its place.
//!   (An item of a [`list`](super::list()) keeps its state by its key, in
//!   whichever column and stage it stands.)
//! - *A menu is known by it* ("Menus", below).
//!
//! So a name path is one part's in a stage, and [`View::problems`] reports
//! one that two parts have ([`Mistake::NamePathUsedTwice`]). A name on any
//! other part keeps nothing: a named row, column, frame or own root that
//! is no item is matched by its place, as an unnamed one is.
//!
//! Measuring and planning read nothing of a name, and a name that keeps
//! nothing costs a pass that does not ask for boxes nothing: a name
//! written in the code (`&'static str`) is stored as it is, with no copy.
//!
//! # Tips
//!
//! `.tooltip("Changed from its default")` gives a part a tip: plain words
//! about it, which the window shows on its one information card while the
//! pointer rests on the part ([`IntoPart::tooltip`]). The card is the
//! window's, and so are its delay, the keys that open and close it and
//! where it sits: below the part, or above it where below does not fit,
//! flush with the part and centred on it. A view says none of that.
//!
//! - *A part's size never depends on its tip.* A tip is kept beside the
//!   part's name, not among the words below, and nothing that measures or
//!   plans reads it. The words are made ready for the card each time the
//!   view is built; the card is laid out and drawn only while it is
//!   shown.
//! - *A tip that is sometimes there is told as "nothing now".* The word
//!   takes an `Option` too ([`TipText`]), and a part told `None` is built
//!   exactly as one told words: so what is inside it (the text being
//!   typed, a list's reading position) keeps its state as the tip comes
//!   and goes, which it would not if the word were said on some passes
//!   and left out on others.
//! - *A tip acts on nothing*, so it needs no name: it is known by its
//!   place and its words, and the same part saying other words is another
//!   tip, with its own delay.
//! - *A tip is shown by a window's owner.* An application mounts each of
//!   its windows through its [`WindowUi`](crate::window::WindowUi), and a
//!   tip in a view shown there is the window's. In a view shown where no
//!   owner is (a pop-up of the toolkit's own, the file chooser) a tip
//!   shows nothing; the part is otherwise as it is anywhere.
//!
//! *A component may have words of its own to say*: a button's name where it
//! is an icon alone, why it cannot be pressed, a [`Label`](super::Label)'s
//! whole text while it is cut. They and what the view says are one tip, and
//! which of them it says, on which line, is the component's
//! ([`Leaf::tip`](super::Leaf::tip)). So a view says its word at any place
//! among the others and hides nothing by it.
//!
//! # Menus
//!
//! A part has a menu because of what it shows: a row's menu acts on the
//! thing the row is. The view says the menu where it says the part, whole and
//! as it is now, and that is all it does: the window opens it, draws it,
//! moves it with its part and closes it when the part goes.
//!
//! | Written | A right press on the part | The press of a control in it |
//! |---|---|---|
//! | `.menu(m)`: the part's own menu ([`IntoPart::menu`]) | opens it, at the pointer | opens it, under that control |
//! | `.opens(m)`: what this control opens ([`IntoPart::opens`]) | goes on to what is round the part | opens it, under the part |
//!
//! **A press asks, and the nearest part that answers opens its menu.** The
//! control that asks is a [`MenuButton`](super::MenuButton) or a
//! [`Dropdown`](super::Dropdown), and it does not say which menu it wants. So:
//!
//! - *A row with a menu and a ⋮* says `.menu` on the row, and puts a
//!   `MenuButton::more` in it. The ⋮ opens the row's menu; there is one
//!   declaration, and the two cannot differ.
//! - *A button with a menu of its own* (Sort ▾) says `.opens` on the button.
//! - *A dropdown* has its list with it, and nothing is said. A right press on
//!   it opens the menu of the row it is in.
//!
//! The control's second press closes what it opened, and it has the focus
//! when the menu has closed. The Menu key and Shift+F10 are a right press at
//! the control that has the focus.
//!
//! ```
//! use household_widgets::view::{
//!     Choice, Dropdown, IntoPart, Kind, Label, Menu, MenuButton, MenuItem, Part, View, column,
//!     row, stages,
//! };
//!
//! #[derive(Clone)]
//! enum Message {
//!     Rename(u32),
//!     Remove(u32),
//!     Paper(u32, Paper),
//! }
//!
//! #[derive(Clone, PartialEq)]
//! enum Paper {
//!     Plain,
//!     Lined,
//! }
//!
//! struct Sheet {
//!     key: u32,
//!     title: String,
//!     paper: Paper,
//! }
//!
//! fn line<'a>(sheet: &Sheet) -> Part<'a, Message> {
//!     let key = sheet.key;
//!     let menu = Menu::new()
//!         .item(MenuItem::new("Rename", Message::Rename(key)))
//!         .item(MenuItem::new("Remove", Message::Remove(key)));
//!     let papers = [
//!         Choice::new(Paper::Plain, "Plain"),
//!         Choice::new(Paper::Lined, "Lined"),
//!     ];
//!     let paper = Dropdown::new(papers, &sheet.paper, move |paper| Message::Paper(key, paper));
//!     let more = MenuButton::more(format!("More about {}", sheet.title));
//!     row(
//!         Kind::ListRow,
//!         [
//!             Label::new(sheet.title.clone()).named("title"),
//!             paper.called("Paper").named("paper"),
//!             more.named("more"),
//!         ],
//!     )
//!     .named(format!("sheet-{key}"))
//!     .menu(menu)
//! }
//!
//! fn sheets<'a>(sheets: &[Sheet]) -> View<'a, Message> {
//!     let lines = column(Kind::GroupSeparate, sheets.iter().map(line)).named("sheets");
//!     stages([] as [Part<'_, Message>; 0], lines)
//! }
//! ```
//!
//! - *A menu is known by its part's name path*, under the view's key, as a
//!   named scroller's position is. It stays open, on the same thing, while
//!   the view changes round it, in any stage that has the part at that path.
//!   So a part with a menu has a name, made from the thing (its key) and not
//!   from its place: when the third row goes, the menu of `row-3` would pass
//!   to the row after it. A dropdown needs a name too, as any other part.
//!   What a named scroller or own root shows is known by that name, if it has
//!   none of its own; then only one of the two can have a menu.
//! - *Two views at two places of a window* have two keys, by their places, so
//!   they may say the same names.
//! - *Views that replace one another at one place* have one key, that of the
//!   place: nothing else tells a page from the page that was there before it.
//!   Where such pages have parts of one name, each says which it is
//!   ([`View::instance`]). Otherwise a menu that is open as the page changes
//!   passes to the part of the same name on the new page, and acts on that.
//! - *Two views that are shown at once* are each given their own instance, if
//!   they are given any: two of one value whose parts have the same names
//!   declare their menus under one identity, which the window reports
//!   ([`WindowUi::menu_mistakes`](crate::window::WindowUi::menu_mistakes)).
//! - *A menu that is sometimes there is told as the empty menu*
//!   (`Menu::new()`), and never by leaving the word out: the part is built the
//!   same either way, so what is inside it keeps its state. An empty menu is
//!   passed over, by a right press and by a control's, and what is round the
//!   part is asked.
//! - *A part's size never depends on its menu*, as on its tip.
//! - *A window's owner opens it*
//!   ([`WindowUi::mount`](crate::window::WindowUi::mount)). A view with a menu
//!   is shown in a window that has one, in the message type the owner was
//!   told, and not under an `Element::map`.
//!
//! [`View::problems`] reports the mistakes a view can make: a part with a menu
//! and no name to know it by ([`Mistake::MenuWithNoName`]), or with the name of
//! a holder that has a menu too ([`Mistake::MenuOfItsHoldersName`]); a control
//! that opens a menu where nothing has one ([`Mistake::OpensNothing`]), and one
//! that was told what it opens and has that already
//! ([`Mistake::OpensAlready`]).
//!
//! # The words are one value
//!
//! What a view says about a part is kept as one value, [`Words`]: what the
//! part was made as (a row of a kind, a scroller with its range), what was
//! said about its width, its cap, and whether it is centred. One function
//! declares it to the layout, and what a view showed gives the same value
//! for every named part ([`Shown::parts`]), beside the part's box. The box
//! says what the part was given in one room; the words say what it is
//! given in every other.
//!
//! # Choices
//!
//! - [`stages`]`(earlier, last)` is the stage list at the root of a view or
//!   a pane, and gives the [`View`] an app hands to iced.
//! - [`own_root`]`(earlier, last)` is a part that chooses by the room it is
//!   given, alone.
//! - [`levels`]`(part)` is the own root "this arrangement at each level in
//!   turn".
//!
//! The last stage is its own argument: a list always has one, and it is
//! the one that must fit the smallest room the part can be given.
//!
//! **A stage is one arrangement at one level**, and the level is not an
//! argument of the arrangement. A part in a stage list is a stage at the
//! level the list is given (for a view, `Preferred`); `part.at(level)` is
//! a stage at that level ([`Stage`]).
//!
//! ```
//! use household_widgets::view::{IntoPart, Kind, Label, Level, Part, column, own_root, row};
//!
//! /// A label and its value: beside one another, or one under the other.
//! fn reading<'a, Message: 'a>(label: &'a str, value: &'a str) -> Part<'a, Message> {
//!     let label = Label::new(label).named("label");
//!     let value = Label::new(value).one_line().named("value");
//!     own_root(
//!         [row(Kind::ListRow, [label.clone(), value.clone()])],
//!         column(Kind::ListRow, [label, value]).at(Level::Mild),
//!     )
//!     .named("reading")
//! }
//! ```

use super::list::{InList, ScrolledList};
use super::{Beside, Extent, High, Kind, Leaf, Level, Measure, Wide, Width, leaf};
use crate::layout::faults::Differs;
use crate::layout::shown::Shown;
use crate::layout::{self, Child, OwnStage};
use crate::menu::Menu;
use crate::window::{AnswersTo, declare};
use cosmic::iced::Size;
use cosmic::{Element, Renderer};
use household_layout::{AllocationError, Dimension, Way};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

/// A part's name ([`IntoPart::named`]). Made from a string written in the
/// code, which is stored as it is, or from a `String`, for a name that is
/// worked out (`column-1`).
///
/// A name is its text: two of one text are equal, however each was made. It
/// can be in a message, which an application may send from another thread.
#[derive(Clone, Debug)]
pub struct Name(Text);

#[derive(Clone, Debug)]
enum Text {
    Written(&'static str),
    Made(Arc<str>),
}

impl Name {
    /// The name.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Text::Written(name) => name,
            Text::Made(name) => name,
        }
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Name {}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl From<&'static str> for Name {
    fn from(name: &'static str) -> Self {
        Self(Text::Written(name))
    }
}

impl From<String> for Name {
    fn from(name: String) -> Self {
        Self(Text::Made(name.into()))
    }
}

/// What a view says about one part, as one value: what the part was made
/// as, and the words said on it.
///
/// It is kept in the part's note, where a word said later changes it, and
/// it is the one thing the lowering reads (`Part::into_child`): what the
/// engine is told about a part is worked out from this value and from
/// nothing else. What a view showed gives it for every named part
/// ([`Shown::parts`]), so that a test can compare it with a specification.
///
/// **What was written, and what the part does.** The fields are what was
/// written: [`Words::width`] is `None` for a container the view told
/// nothing. Such a container follows its parts, of which [`Words::inside`]
/// says what matters, and the methods say what the part does:
/// [`Words::grows`] and [`Words::takes_height`]. So a row that grows
/// because a label in it does has `width: None` and `grows()` true, and the
/// same row told `.grows()` has `width: Some(Width::Grows)`.
///
/// ```ignore
/// let row = row(Kind::ListRow, [Label::new("Name").into()]).named("row");
/// let shown = stages(Vec::<Part<()>>::new(), row).shown(&renderer, room);
/// let words = shown.parts()[0].words;
/// assert_eq!(words.made.kind(), Some(Kind::ListRow));
/// assert_eq!((words.width, words.grows()), (None, true));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Words {
    /// What the part was made as, and with it the kind of its space, or
    /// the range it scrolls in.
    pub made: Made,
    /// What was said about its width: a component's own answer
    /// ([`Leaf::width`]), or the view's word in its place. None where
    /// nothing was said: a container, which follows its parts.
    pub width: Option<Width>,
    /// The cap, where one was said ([`IntoPart::caps_at`]).
    pub cap: Option<Measure>,
    /// Whether it stands in the middle of width left over round it
    /// ([`IntoPart::centred`]).
    pub centred: bool,
    /// Whether it prefers to be as wide as its cap, whatever is in it: a
    /// column of a list is ([`ColumnWidth`](super::ColumnWidth)). Any other part prefers
    /// what is in it, no wider than its cap.
    pub prefers_its_cap: bool,
    /// How wide it is whatever is in it, where that was said
    /// ([`IntoPart::wide`]).
    pub wide: Option<Measure>,
    /// What the parts in it do that it follows.
    pub inside: Inside,
}

impl Words {
    /// Whether the part grows in width: it was told to, or it was told
    /// nothing and holds a part that does.
    pub fn grows(&self) -> bool {
        match self.width {
            Some(Width::Grows | Width::FixedAndGrows | Width::Shrinks { grows: true, .. }) => true,
            Some(Width::Fixed | Width::Shrinks { grows: false, .. }) => false,
            None => self.inside.grows,
        }
    }

    /// Whether the part takes the height it is given, and not the height
    /// it needs at its width.
    ///
    /// A scroller that was told no upper end does: that is what ranging
    /// is. One that was told an upper end is as high as its content
    /// between its two ends. A row, a column, a frame, an own root and a
    /// strip that scrolls sideways do where a part in them does, so that
    /// the part has room to range in: each is given the height by its own
    /// holder only if it says so itself, whatever is in it. A wrap does
    /// not: it gives each line the height its parts need and no more, so
    /// it has no height to pass on.
    pub fn takes_height(&self) -> bool {
        match self.made {
            Made::Scroller { up_to, .. } => up_to.is_none(),
            Made::Container {
                arranged: Arranged::Row | Arranged::RowTopAligned | Arranged::Column,
                ..
            }
            | Made::Frame(_)
            | Made::OwnRoot
            | Made::Sideways { .. } => self.inside.ranges,
            Made::Container {
                arranged: Arranged::Wrap,
                ..
            }
            | Made::Component
            | Made::Unconverted => false,
        }
    }
}

/// What a part was made as: the word of this module that made it, with the
/// kind or the range that word was given ([`Words::made`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Made {
    /// By no word of this module: a part written with the layout module's
    /// constructors, as the kit's own widgets are until they are
    /// converted. A view says no kind and no range of it, and it shares
    /// room as it was declared where it was made, which its words do not
    /// say: they say only what the view said on it since.
    #[default]
    Unconverted,
    /// One component ([`Leaf`]).
    Component,
    /// A container of parts ([`row`], [`row_top_aligned`], [`column`],
    /// [`wrap`]).
    Container {
        /// How it puts its parts.
        arranged: Arranged,
        /// The kind whose space it has: its inset round the parts and its
        /// gap between them. (One line inside a component's container of
        /// the kind has the gap alone: the container has the inset.)
        kind: Kind,
    },
    /// [`frame`], with this kind's inset.
    Frame(Kind),
    /// [`scroller`]: it scrolls down, and ranges in height.
    Scroller {
        /// The least height it takes ([`Scroller::ranges_from`]; one line
        /// where the view said none).
        from: Extent<High>,
        /// The most height it takes, where it was told one
        /// ([`Scroller::up_to`]).
        up_to: Option<Extent<High>>,
    },
    /// [`sideways`]: it scrolls across.
    Sideways {
        /// The least width it takes ([`Scroller::ranges_from`]; two ems
        /// where the view said none).
        from: Extent<Wide>,
    },
    /// [`own_root`] or [`levels`].
    OwnRoot,
}

/// How a container puts its parts ([`Made::Container`]): the word that
/// made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arranged {
    /// [`row`].
    Row,
    /// [`row_top_aligned`].
    RowTopAligned,
    /// [`column`].
    Column,
    /// [`wrap`].
    Wrap,
}

impl Made {
    /// The kind whose space the part has: of a row, a column, a wrap or a
    /// frame. None for a part that is none of these.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Container { kind, .. } | Self::Frame(kind) => Some(kind),
            Self::Unconverted
            | Self::Component
            | Self::Scroller { .. }
            | Self::Sideways { .. }
            | Self::OwnRoot => None,
        }
    }

    /// Which way the part scrolls, where it is a scroller: the layout's
    /// own word for it.
    pub fn scrolls(self) -> Option<Way> {
        match self {
            Self::Scroller { .. } => Some(Way::Down),
            Self::Sideways { .. } => Some(Way::Sideways),
            Self::Unconverted
            | Self::Component
            | Self::Container { .. }
            | Self::Frame(_)
            | Self::OwnRoot => None,
        }
    }
}

/// What a container follows of the parts it holds ([`Words::inside`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inside {
    /// One of them takes the height it is given ([`Words::takes_height`]).
    pub ranges: bool,
    /// One of them grows in width ([`Words::grows`]).
    pub grows: bool,
}

/// One part of a view: a component, or a container of parts. See the
/// module's documentation.
pub struct Part<'a, Message> {
    /// The layout module's part. What the view says about it is in its
    /// note ([`Words`]), and is declared on it by `into_child` and not
    /// before.
    child: Child<'a, Message>,
}

// Written by hand: a derived `Clone` would ask for `Message: Clone`.
impl<Message> Clone for Part<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            child: self.child.clone(),
        }
    }
}

impl<'a, Message: 'a> Part<'a, Message> {
    /// The part that `child` is, with `words` for what the view says of it
    /// so far.
    fn new(mut child: Child<'a, Message>, words: Words) -> Self {
        *child.words_mut() = words;
        Self { child }
    }

    /// A leaf's part, with the component's own answer about its width.
    pub(super) fn of_leaf(child: Child<'a, Message>, width: Width) -> Self {
        Self::new(
            child,
            Words {
                made: Made::Component,
                width: Some(width),
                ..Words::default()
            },
        )
    }

    /// This part, a component of several, whose tip is what `tells` makes of
    /// what the view says of it ([`Leaf::tip`](super::Leaf::tip) for one that
    /// is no leaf).
    pub(super) fn telling(
        mut self,
        tells: impl Fn(Option<TipText>) -> Option<TipText> + 'a,
    ) -> Self {
        self.child = self.child.telling(move |_, _, said| tells(said));
        self
    }

    /// This part, beside whose control `words` are read on the screen: the
    /// control says them no more, by its tip or to assistive technology, where
    /// they are the reason it cannot be used.
    pub(crate) fn beside(mut self, words: impl Into<Rc<str>>) -> Self {
        self.child = self.child.beside(words.into());
        self
    }

    /// This part, a component that was given what it cannot be: `mistake`, or
    /// none ([`View::problems`]).
    pub(super) fn mistaken(mut self, mistake: Option<Mistake>) -> Self {
        self.child = self.child.mistaken(mistake);
        self
    }

    /// A part made as `made` that holds parts, of which `inside` says what
    /// it follows. It was told nothing about its width.
    fn holding(child: Child<'a, Message>, made: Made, inside: Inside) -> Self {
        Self::new(
            child,
            Words {
                made,
                inside,
                ..Words::default()
            },
        )
    }

    /// What the view says of this part so far.
    fn words(&self) -> Words {
        self.child.words()
    }

    /// This part with `word` said on it.
    fn said(mut self, word: impl FnOnce(&mut Words)) -> Self {
        word(self.child.words_mut());
        self
    }

    /// What the holder of this part follows of it.
    fn inside(&self) -> Inside {
        let words = self.words();
        Inside {
            ranges: words.takes_height(),
            grows: words.grows(),
        }
    }

    /// The layout module's part, with what the view said declared on it.
    ///
    /// This is the one place where the words become the engine's
    /// declarations. It reads them from the part's note ([`Words`]) and
    /// leaves them there, so what a reader of the note is told is what was
    /// declared. Each word is declared here and not when it is said, so
    /// that a later word replaces an earlier one.
    fn into_child(self) -> Child<'a, Message> {
        let words = self.words();
        // In height: a part that takes the height it is given shares what
        // its holder has left.
        let child = if words.takes_height() {
            self.child.grow_height(1.0)
        } else {
            self.child
        };
        // In width: whether and how far it is squeezed. A floor is the
        // engine's (`household_layout::Child::shrinks_to`), which has the
        // one rule for how a floor and a cap meet and for what a part
        // made of parts keeps whatever is said on it.
        let child = match words.width {
            None | Some(Width::Grows) => child,
            Some(Width::Fixed | Width::FixedAndGrows) => child.weight(0.0),
            Some(Width::Shrinks { floor, .. }) => {
                child.weight(1.0).shrinks_to(move |_, _| floor.pixels())
            }
        };
        // Whether it grows.
        let child = if words.grows() {
            child.grow(1.0)
        } else {
            child
        };
        // Its cap, and whether that is what it prefers.
        let child = match words.cap {
            None => child,
            Some(cap) if words.prefers_its_cap => {
                child.preferred_width(cap.pixels()).cap_width(cap.pixels())
            }
            Some(cap) => child.cap_width(cap.pixels()),
        };
        // The width it was said to have. To the engine it grows, no further
        // than that: so its box is that wide, and not as wide as what is in it
        // comes out.
        let child = match words.wide {
            None => child,
            Some(wide) => {
                let wide = wide.pixels();
                child.grow(1.0).preferred_width(wide).cap_width(wide)
            }
        };
        // Where it stands in width that is left over.
        if words.centred {
            child.centre_width()
        } else {
            child
        }
    }

    /// This part, preferring the width it is capped at whatever is in it
    /// ([`Words::prefers_its_cap`]).
    pub(super) fn prefers_its_cap(self) -> Self {
        self.said(|words| words.prefers_its_cap = true)
    }

    /// This part as what declares `menu`, and answers with it what `answers`
    /// says: its own menu, or what the control in it opens.
    pub(crate) fn declaring(mut self, menu: Menu<Message>, answers: AnswersTo) -> Self
    where
        Message: 'static,
    {
        let menu = Rc::new(menu);
        let rows = menu.clone();
        let wrong = move |_: &Beside| rows.mistakes();
        let source = Rc::new(move |id, content| declare(id, menu.clone(), answers, content));
        self.child = match answers {
            AnswersTo::EveryPress => self.child.menu(source).mistaking(wrong),
            AnswersTo::ItsControl => self.child.opens(source).mistaking(wrong),
            // Its rows are its choices, which the dropdown itself reports
            AnswersTo::ItsDropdown { .. } => self.child.opens(source),
        };
        self
    }

    /// This part, a container whose kind paints a surface with its parts one
    /// under another, laying the surface's wash over the part in it called
    /// `name`, or over none (`surface`, "The highlighted part").
    pub(crate) fn highlighting(mut self, name: Option<Name>) -> Self {
        self.child = self.child.highlighting(name);
        self
    }

    /// A stage at `level`, where a stage list is written
    /// ([`stages`], [`own_root`]): this arrangement, with every component in
    /// it in its form for that level.
    pub fn at(self, level: Level) -> Stage<'a, Message> {
        Stage {
            part: self,
            level: Some(level),
        }
    }
}

impl<'a, Message: 'a> From<Part<'a, Message>> for Child<'a, Message> {
    /// A part in a view that is still written with the layout module's
    /// constructors (`row_child`, `Stage::new`).
    fn from(part: Part<'a, Message>) -> Self {
        part.into_child()
    }
}

impl<'a, Message: 'a, L: Leaf<'a, Message> + 'a> From<L> for Part<'a, Message> {
    fn from(component: L) -> Self {
        leaf(component)
    }
}

/// A part of a view that is not converted yet: one made with the layout
/// module's constructors (`child(|level| ..)`, `scroll_child`). It shares
/// width as it was declared there, unless the view says a word here.
///
/// Its name says what it is for. A closure leaf is asked its size again on
/// every pass and at every level; a component is not ([`Leaf`]).
///
/// It is for the kit's own widgets while they are converted, and not for an
/// application: a closure leaf can read the level and write any number.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn unconverted<'a, Message: 'a>(child: Child<'a, Message>) -> Part<'a, Message> {
    // A view has said nothing of it yet, whatever was declared on it
    // where it was made.
    Part::new(child, Words::default())
}

/// `part` as an item of its holder, named `name`: one of a list of parts
/// that come and go, such as the items of a card. An item keeps its state
/// by its name. When an item before it goes, or one comes in front of it,
/// it is given back what was in it (the text being typed, an open
/// dropdown, how far a list was scrolled), where the toolkit by itself
/// would give it what stood at its place. What the item is made of has no
/// say: a row that chooses its arrangement, a frame round a part, a
/// component by itself are kept alike, whole.
///
/// It is the kit's own word, for a component that holds a list of parts
/// (`settings::SettingsSection` makes each item of its card with it). The
/// names of one holder's items must differ, as every name path of a view
/// must ([`Mistake::NamePathUsedTwice`]).
pub(crate) fn item<'a, Message: 'a>(
    part: Part<'a, Message>,
    name: impl Into<Name>,
) -> Part<'a, Message> {
    let mut part = part;
    part.child = part.child.item(name.into());
    part
}

/// `part` as what it is in a list (`view::list`). An item is one as [`item`]
/// makes it, named by its key unless it has a name, and is kept by its key and
/// not by its name.
pub(super) fn in_list<'a, Message: 'a>(
    mut part: Part<'a, Message>,
    is: InList,
) -> Part<'a, Message> {
    part.child = part.child.in_list(is);
    part
}

/// What a part's tip says now ([`IntoPart::tooltip`]): words, or nothing.
///
/// It is made from a text (`&str`, `String`, `Cow<str>`) or from an
/// `Option` of one, and `None` is "nothing now", as a text with nothing in it
/// is. Nothing now is a tip all the same: the part was told a tip and is
/// rendered as a part with one, whatever the tip says at the moment, so the
/// tree of widgets has one shape whether the words are there or not, and what
/// is inside the part keeps its state as they come and go. A part that was told
/// no tip has no value of this type at all.
///
/// The words are plain text: the card shows them wrapped, in the
/// interface's style, and nothing in them is read as markup.
#[derive(Clone, Debug, PartialEq)]
pub struct TipText(Option<Rc<str>>);

impl TipText {
    /// These words, or nothing now where there are none in the text.
    fn of(words: &str) -> Self {
        Self((!words.is_empty()).then(|| Rc::from(words)))
    }

    /// These words, each on a line of its own, without those that are not there:
    /// nothing now where none is. It is for a component that has something to
    /// say beside what the view says ([`Leaf::tip`](super::Leaf::tip)).
    pub fn lines<'w>(words: impl IntoIterator<Item = Option<&'w str>>) -> Self {
        let there = words.into_iter().flatten().filter(|line| !line.is_empty());
        let lines: Vec<&str> = there.collect();
        Self::of(&lines.join("\n"))
    }

    /// These words without what `beside` says, where they end in it: a reason is
    /// said last. What is read beside a control is not said once more by its
    /// tip.
    pub(crate) fn without(self, beside: &str) -> Self {
        let Some(words) = self.words() else {
            return self;
        };
        if words == beside {
            return Self(None);
        }
        let before = words.strip_suffix(beside);
        match before.and_then(|before| before.strip_suffix('\n')) {
            Some(before) => Self::of(before),
            None => self,
        }
    }

    /// The words it says now.
    pub fn words(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl From<&str> for TipText {
    fn from(words: &str) -> Self {
        Self::of(words)
    }
}

impl From<String> for TipText {
    fn from(words: String) -> Self {
        Self::of(&words)
    }
}

impl From<std::borrow::Cow<'_, str>> for TipText {
    fn from(words: std::borrow::Cow<'_, str>) -> Self {
        Self::of(&words)
    }
}

impl<T: Into<TipText>> From<Option<T>> for TipText {
    fn from(words: Option<T>) -> Self {
        words.map_or(Self(None), Into::into)
    }
}

/// The words a view says about a part, on any part and on any component.
/// A component becomes a part by the first word said, or by `.into()`. See
/// the module's documentation for what each word means and how they
/// combine.
pub trait IntoPart<'a, Message: 'a>: Sized {
    /// The part.
    fn into_part(self) -> Part<'a, Message>;

    /// This part with a name. Names nest as paths.
    fn named(self, name: impl Into<Name>) -> Part<'a, Message> {
        let mut part = self.into_part();
        part.child = part.child.named(name.into());
        part
    }

    /// This part with a tip: plain words about it, shown on the window's
    /// one information card while the pointer rests on the part, or when
    /// Alt+H is pressed while a control in the part has the keyboard's
    /// focus. (A part with no such control, a label, has its tip from the
    /// pointer alone.) Where a part inside it has a tip too, the innermost
    /// one under the pointer is shown. The words are a text, or an `Option` of one:
    /// `None` is nothing now, and the part is built the same either way,
    /// so a tip that comes and goes is told as an `Option` and never by
    /// leaving the word out ([`TipText`]). See "Tips" in the module's
    /// documentation.
    ///
    /// ```
    /// use household_widgets::view::{IntoPart, Label, Part};
    ///
    /// fn title<'a, Message: 'a>(title: &'a str, changed: bool) -> Part<'a, Message> {
    ///     Label::new(title).tooltip(changed.then_some("Changed from its default"))
    /// }
    ///
    /// fn about<'a, Message: 'a>() -> Part<'a, Message> {
    ///     Label::new("About").tooltip("What this application is")
    /// }
    /// ```
    fn tooltip(self, words: impl Into<TipText>) -> Part<'a, Message> {
        let mut part = self.into_part();
        part.child = part.child.tooltip(words.into());
        part
    }

    /// This part, whose control is called `words` to assistive technology. It is
    /// for a control with no words of its own, a [`Switch`](super::Switch), a
    /// [`Dropdown`](super::Dropdown), a slider or [`Segments`](super::Segments)
    /// as a whole, which what stands beside it names on the screen
    /// ([`Leaf::view_beside`](super::Leaf::view_beside)). Every such control in
    /// the part has this name, but for one that was called something nearer to
    /// it, on itself or on a part of this one: a name that a control has is never
    /// taken from it. Nothing is shown of it.
    ///
    /// The control of a setting's row is called by the setting's title
    /// already ([`SettingRow`](crate::settings::SettingRow)).
    ///
    /// ```
    /// use household_widgets::view::{IntoPart, Kind, Label, Part, Switch, row};
    ///
    /// fn bell<'a>(rings: bool) -> Part<'a, bool> {
    ///     let words = "Ring the bell at high tide";
    ///     let switch = Switch::new(rings, |rings| rings).called(words);
    ///     row(Kind::GroupRelated, [Label::new(words).into(), switch])
    /// }
    /// ```
    fn called(self, words: impl Into<Rc<str>>) -> Part<'a, Message> {
        let mut part = self.into_part();
        part.child = part.child.called(words.into());
        part
    }

    /// This part with a menu of its own: the menu of the thing it shows. A
    /// right press on the part opens it at the pointer, the Menu key and
    /// Shift+F10 at the control in the part that has the focus, and the press
    /// of a [`MenuButton`](super::MenuButton) in the part under that button.
    /// The part must have a name. An empty menu is no menu now, and what is
    /// round the part is asked. See "Menus" in the module's documentation.
    fn menu(self, menu: Menu<Message>) -> Part<'a, Message>
    where
        Message: 'static,
    {
        self.into_part().declaring(menu, AnswersTo::EveryPress)
    }

    /// This part with the menu that the control in it opens, below the part,
    /// and nothing else does: a right press goes on to what is round the
    /// part. It is said of a [`MenuButton`](super::MenuButton) whose menu is
    /// not that of the thing it stands in, and never of a
    /// [`Dropdown`](super::Dropdown), which opens its list
    /// ([`Mistake::OpensAlready`]). The part must have a name. An
    /// empty menu is no menu now, and what is round the part is asked. See
    /// "Menus" in the module's documentation.
    fn opens(self, menu: Menu<Message>) -> Part<'a, Message>
    where
        Message: 'static,
    {
        self.into_part().declaring(menu, AnswersTo::ItsControl)
    }

    /// This part, which keeps its room, and while `unseen` is nothing else:
    /// it is laid out as ever, and is not drawn and not reached by the
    /// pointer, the keyboard or assistive technology. Its tip and its menu are
    /// unseen with it, and what is inside it keeps its state. A control that
    /// had the keyboard's focus as it went keeps the place until the focus
    /// leaves it, so that Tab goes on from there, and hears no key.
    ///
    /// It is for what comes and goes with the state of what is beside it, so
    /// that nothing there moves. Like a tip that is sometimes there it is told
    /// always, and never by leaving the word out: the part is built the same
    /// either way.
    ///
    /// ```
    /// use household_widgets::view::{IntoPart, Kind, Label, Part, row};
    ///
    /// fn title<'a, Message: 'a>(title: &'a str, is_draft: bool) -> Part<'a, Message> {
    ///     let draft = Label::new("Draft").unseen(!is_draft);
    ///     row(Kind::GroupRelated, [Label::new(title).into(), draft])
    /// }
    /// ```
    fn unseen(self, unseen: bool) -> Part<'a, Message> {
        let mut part = self.into_part();
        part.child = part.child.unseen(unseen);
        part
    }

    /// Never squeezed and never widened: its own width. It is a word
    /// about width, like every sharing word: a part that ranges in height
    /// (a scroller) goes on ranging.
    fn fixed(self) -> Part<'a, Message> {
        self.into_part()
            .said(|words| words.width = Some(Width::Fixed))
    }

    /// Squeezed where there is too little room, no further than `floor`
    /// and never further than its own width. Whether it grows is as it
    /// was.
    ///
    /// On a component the floor is `floor`: the word is how a view says
    /// the component may be narrower than it asks (a label that wraps). A
    /// container is never narrower than its parts need, so on a row, a
    /// column, a wrap, a frame or a scroller the floor is `floor` or what
    /// its parts need, whichever is more; and a cap below that gives way
    /// and is reported ([`Mistake::CapBelowTheLeastWidth`]).
    fn shrinks_to(self, floor: impl Into<Extent<Wide>>) -> Part<'a, Message> {
        let floor = floor.into();
        self.into_part().said(|words| {
            // Whether it grows is as it was: a container told nothing
            // grows where a part in it does.
            let grows = words.grows();
            words.width = Some(Width::Shrinks { floor, grows });
        })
    }

    /// Takes its share of the room that is left. Whether and how far it is
    /// squeezed is as it was.
    ///
    /// A component, a scroller, a [`frame`], an own root, and a row, column
    /// or wrap of a kind that has an inset or a least height
    /// ([`Kind::inset`], [`Kind::least_height`]) is then as wide as it is
    /// given. A row, column or wrap of any other kind is only as wide as
    /// its parts come out in that width, so its box reaches the end of it
    /// only where a part in it grows.
    fn grows(self) -> Part<'a, Message> {
        self.into_part().said(|words| {
            words.width = Some(match words.width {
                Some(width) => width.and_grows(),
                None => Width::Grows,
            });
        })
    }

    /// No wider than `measure`: it prefers no more than that, and growing
    /// gives it no more; what it leaves goes to the other parts that grow.
    ///
    /// A cap below what the part can be is a mistake, which
    /// [`View::problems`] reports ([`Mistake::CapBelowTheLeastWidth`]). A
    /// container or a strip is then as wide as it needs. A component is
    /// refused, and the stage it is in is never shown.
    fn caps_at(self, measure: Measure) -> Part<'a, Message> {
        self.into_part().said(|words| words.cap = Some(measure))
    }

    /// As wide as `measure`, whatever is in it: never squeezed and never
    /// widened. It is for a part whose width is the design's to say, such as a
    /// list of sections beside the sections. Its box is that wide where that of
    /// a part that grows is as wide as it is given ([`grows`](Self::grows)).
    ///
    /// A part that needs more than `measure` is a mistake, as one is that needs
    /// more than its cap ([`caps_at`](Self::caps_at)).
    ///
    /// ```
    /// use household_widgets::view::{IntoPart, Kind, Label, Part, column, measures, scroller};
    ///
    /// fn sections<'a, Message: 'a>() -> Part<'a, Message> {
    ///     let entries = ["Tides", "Harbour"].map(|name| Label::new(name).into());
    ///     scroller(column(Kind::RowList, entries)).wide(measures::SEARCH)
    /// }
    /// ```
    fn wide(self, measure: Measure) -> Part<'a, Message> {
        self.into_part().said(|words| {
            words.width = Some(Width::Fixed);
            words.wide = Some(measure);
        })
    }

    /// In the middle of the width left over round it, and not at the
    /// start: "caps at the measure, centred" in a tree of the
    /// specification. It is about width only, and it changes nothing
    /// unless the part's holder has width that no part takes, which is
    /// when every part in it that grows is at its cap, or none grows.
    ///
    /// - **In a column**, each part by itself: this part stands in the
    ///   middle of the column's width, where it is narrower.
    /// - **In a row**, the parts together: half of the room left over goes
    ///   before the first centred part and half after the last. The parts
    ///   before the first stay at the start, the parts after the last
    ///   stand at the end, and the gaps are the row's.
    /// - **As the one part** of a [`frame`], of a [`scroller`], or of a
    ///   stage, of a view ([`stages`]) or of an own root ([`own_root`]):
    ///   as in a column.
    ///
    /// In a [`wrap`] each line is a row. The content of a [`sideways`]
    /// scroller is not centred.
    ///
    /// ```
    /// use household_widgets::spacing::Kind;
    /// use household_widgets::view::{IntoPart, Part, measure, row};
    ///
    /// /// Two columns of cards, each no wider than a card: in a wide
    /// /// window they stand together in the middle.
    /// fn columns<'a, Message: 'a>(
    ///     first: Part<'a, Message>,
    ///     second: Part<'a, Message>,
    /// ) -> Part<'a, Message> {
    ///     row(
    ///         Kind::GroupSeparate,
    ///         [first, second].map(|column| column.grows().caps_at(measure::LABEL).centred()),
    ///     )
    /// }
    /// ```
    ///
    /// It is planned, and not drawn by an alignment: the part's box is
    /// where it is drawn and where it is pressed. A holder is never made
    /// narrower because its parts are capped; the room stays in it. A
    /// centred part that never has room round it is no mistake, and
    /// [`View::problems`] says nothing of it.
    fn centred(self) -> Part<'a, Message> {
        self.into_part().said(|words| words.centred = true)
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for Part<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        self
    }
}

impl<'a, Message: 'a, L: Leaf<'a, Message> + 'a> IntoPart<'a, Message> for L {
    fn into_part(self) -> Part<'a, Message> {
        leaf(self)
    }
}

/// The layout module's parts of `parts`, and what their container follows
/// of them.
fn children<'a, Message: 'a>(
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> (Vec<Child<'a, Message>>, Inside) {
    let mut inside = Inside::default();
    let children = parts
        .into_iter()
        .map(|part| {
            let of = part.inside();
            inside.ranges |= of.ranges;
            inside.grows |= of.grows;
            part.into_child()
        })
        .collect();
    (children, inside)
}

/// A container of `parts`: the parts as `arranged` says, `kind`'s
/// gap apart, in `kind`'s inset where the kind has one.
fn container<'a, Message: 'a>(
    arranged: Arranged,
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    let (children, inside) = children(parts);
    let gap = kind.gap();
    let inset = kind.inset();
    let none = [inset.top, inset.right, inset.bottom, inset.left]
        .iter()
        .all(|side| *side == 0.0);
    // The kind's surface is painted by the container's outermost box:
    // the parts' own box where the kind has no inset and no least
    // height, and the frame that gives it those where it has.
    let child = if none && kind.least_height().is_none() {
        layout::arranged_child(arranged, children, gap, kind.surface())
    } else {
        in_inset(kind, layout::arranged_child(arranged, children, gap, None))
    };
    Part::holding(child, Made::Container { arranged, kind }, inside)
}

/// `content` in `kind`'s inset, at least as high as the kind says where it
/// says a least height ([`Kind::least_height`]), and painted with the
/// kind's surface where it has one ([`Kind::surface`]): what a container
/// and a [`frame`] of that kind are outside their parts.
///
/// **The inset is room and nothing else.** No widget of the toolkit goes
/// round the content for it: the part is a box of its own size that holds
/// the content at the place the plan gives it (`layout::inset_child`). So
/// the part's box reaches as far as its holder gives it, and a card can
/// paint across a row from side to side, where a toolkit container round
/// the row's content would stop the paint at the inset.
///
/// **The least height.** A setting's row is never lower than a control and
/// its inset, so a row of one line with a switch is as high as a row with
/// a dropdown. The least height is the frame's own, as the inset is: the
/// layout's frame is as high as the larger of its content with the inset
/// and the least height, and holds content that is lower in the middle of
/// the height that is left (`household_layout::Frame`). So a one-line
/// setting stands in the middle of its row, and content that reaches the
/// least height is where it would be in a kind that says none.
///
/// Nothing else differs between a kind that says a least height and one
/// that does not. The content has the width the inset leaves, an empty
/// container of the kind is hidden, one round a part that is no size is no
/// size, and a part centred in it is centred, as in every other kind with
/// an inset.
///
/// **The surface.** A page is its tone because it is `column(Kind::Page,
/// ..)` or a frame of that kind, and for no other reason: the box made
/// here paints the kind's fill and corners. It draws no line, since it
/// holds one part and has no gap; the lines of a kind that draws them are
/// drawn by the box of its parts ([`container`]), and such a kind has no
/// inset and no least height.
fn in_inset<'a, Message: 'a>(kind: Kind, content: Child<'a, Message>) -> Child<'a, Message> {
    layout::inset_child(content, kind.inset(), kind.least_height(), kind.surface())
}

/// Parts beside one another, in `kind`'s inset and `kind`'s gap apart,
/// centred on one line.
pub fn row<'a, Message: 'a>(
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    container(Arranged::Row, kind, parts)
}

/// One line of a container of `kind`, for a component that builds such a
/// container with more in it than the line: parts beside one another,
/// `kind`'s gap apart and centred on the line, and nothing else of the
/// kind. The container that holds the line has the kind's inset, its
/// least height and its surface; the line has none, so that they are not
/// there twice.
///
/// A setting's row has one where its preview stands under it: the label
/// and the control are a line still, the row kind's gap apart, in a
/// column of the row kind (`settings::SettingRow`). It is made as a row
/// of that kind ([`Made::Container`]), which says whose gap it has.
pub(crate) fn line<'a, Message: 'a>(
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    let (children, inside) = children(parts);
    let child = layout::arranged_child(Arranged::Row, children, kind.gap(), None);
    Part::holding(
        child,
        Made::Container {
            arranged: Arranged::Row,
            kind,
        },
        inside,
    )
}

/// Parts beside one another as [`row`] has them, each at the top of the
/// line and not centred on it: "row, top aligned" in a tree of the
/// specification. It is for parts that are columns of their own, such as
/// two columns of cards of unequal height, which read from the top.
///
/// ```ignore
/// row_top_aligned(Kind::GroupSeparate, [first_column, second_column]).named("columns")
/// ```
///
/// (A word of its own and not a word on a part, because only a row has a
/// line to align on: `column(..).top_aligned()` would compile and say
/// nothing.)
pub fn row_top_aligned<'a, Message: 'a>(
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    container(Arranged::RowTopAligned, kind, parts)
}

/// Parts one under another, in `kind`'s inset and `kind`'s gap apart.
pub fn column<'a, Message: 'a>(
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    container(Arranged::Column, kind, parts)
}

/// Parts beside one another, in `kind`'s inset and `kind`'s gap apart,
/// going on to a new line where the room ends.
///
/// A part that is centred ([`IntoPart::centred`]) is centred in its own
/// line, with the other centred parts of that line, as in a [`row`].
///
/// **A scroller does not go in a wrap.** A line of a wrap is as high as
/// its parts need, so a scroller in one is left at its floor, one line
/// high ([`Words::takes_height`]). That is a mistake in the view, which
/// [`View::problems`] reports.
pub fn wrap<'a, Message: 'a>(
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    container(Arranged::Wrap, kind, parts)
}

/// The container of one part: `kind`'s inset round it. ([`row`], [`column`]
/// and [`wrap`] give their kind's inset themselves, so a frame is not put
/// round them for that.)
///
/// Where the kind has a surface ([`Kind::surface`]) the frame paints it
/// in its box, as a container of that kind does.
pub fn frame<'a, Message: 'a>(kind: Kind, part: impl Into<Part<'a, Message>>) -> Part<'a, Message> {
    let part = part.into();
    let inside = part.inside();
    Part::holding(in_inset(kind, part.into_child()), Made::Frame(kind), inside)
}

/// The container of one part, as [`frame`] is, with a widget of the toolkit's
/// round it that `decorate` makes: for a component whose box has a paint that
/// is no kind's (`preview::on_ground`). `decorate` puts `kind`'s inset round
/// what it is given and nothing else that takes room.
pub(super) fn decorated<'a, Message: 'a>(
    kind: Kind,
    part: Part<'a, Message>,
    decorate: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
) -> Part<'a, Message> {
    let inside = part.inside();
    let child = layout::framed_child(part.into_child(), kind.inset(), decorate);
    Part::holding(child, Made::Frame(kind), inside)
}

/// A part that scrolls along `Axis`: down ([`scroller`], [`High`]) or
/// across ([`sideways`], [`Wide`]). Along that axis it ranges: it takes the
/// length it is given, from its floor up, whatever its content needs, and
/// where that is less than its content needs, the content scrolls. What
/// it scrolls is a part of the view like any other, planned with the stage
/// it is in: in the scroller's width and as high as it needs, or for a
/// strip as wide as it likes and in the strip's height. It is a part like
/// any other (`.into()`, or a word from [`IntoPart`]).
pub struct Scroller<'a, Message, Axis> {
    content: Part<'a, Message>,
    floor: Option<Extent<Axis>>,
    /// The most it takes along its axis ([`Scroller::up_to`]).
    most: Option<Extent<Axis>>,
    /// The list it scrolls, where it is a list's
    /// ([`List::in_one_column`](super::List::in_one_column)).
    list: Option<ScrolledList<'a, Message>>,
}

/// `part` in a scroller: it takes the height it is given, from its floor
/// up, and `part` scrolls down in it. Its floor is one line of text unless
/// the view says ([`Scroller::ranges_from`]). In width it is as its
/// content is: as wide as `part` prefers, never squeezed below what `part`
/// can be, and growing where `part` grows (a label in it does), unless the
/// view says a word. Where it does not grow its box is as wide as `part`
/// comes out, as a frame's is; where it grows, or `part` is centred, it
/// has the width it is given, and `part` stands at its start or in the
/// middle.
///
/// **A scroller does not go in a scroller that scrolls the same way**, nor
/// in a [`wrap`]: neither has height to give it, and it is left at its
/// floor. That is a mistake in the view, which [`View::problems`] reports.
///
/// It needs a holder that has height to give: a view that fills its
/// window, and columns on the way down that hold it.
///
/// **What takes the focus in it is brought into view**, by the keyboard or by the
/// application, and by no more than that needs. A person who scrolls away from it is
/// left alone, and a press moves nothing.
///
/// **A scroller whose place matters must be named.** iced keeps how far a
/// scroller is scrolled by the scroller's place in the tree of widgets,
/// and each stage builds it in another place, so an unnamed scroller
/// starts from the top whenever the stage changes. A named one
/// (`.named("cards")`) is the same scroller in every stage that has a
/// scroller of that name path, and keeps its place. Two scrollers shown
/// at once need different name paths. This holds for [`sideways`] too.
pub fn scroller<'a, Message: 'a>(
    part: impl Into<Part<'a, Message>>,
) -> Scroller<'a, Message, High> {
    Scroller {
        content: part.into(),
        floor: None,
        most: None,
        list: None,
    }
}

/// `part` in a scroller that scrolls across: it takes the width that is
/// left, from its floor up, and `part` scrolls sideways in it. Its floor is
/// two ems unless the view says ([`Scroller::ranges_from`]).
///
/// It is as high as `part`, and higher by the room of its bar where it
/// scrolls: the bar never lies over what is in it. Where `part` takes the height it is given (a
/// [`scroller`] in it, a strip of columns that each scroll down), the strip
/// takes it too, as a [`frame`] round `part` would
/// ([`Words::takes_height`]).
///
/// `part` starts at the scroller's start whether or not it is centred
/// ([`IntoPart::centred`]): what scrolls sideways has no width left over.
pub fn sideways<'a, Message: 'a>(
    part: impl Into<Part<'a, Message>>,
) -> Scroller<'a, Message, Wide> {
    Scroller {
        content: part.into(),
        floor: None,
        most: None,
        list: None,
    }
}

impl<'a, Message: 'a, Axis> Scroller<'a, Message, Axis> {
    /// The least length it takes along the axis it scrolls: a height for
    /// [`scroller`] (`Extent::lines(8)`), a width for [`sideways`]
    /// (`Extent::characters(12)`); a named measure or ems for either.
    pub fn ranges_from(mut self, floor: impl Into<Extent<Axis>>) -> Self {
        self.floor = Some(floor.into());
        self
    }
}

impl<'a, Message: 'a> Scroller<'a, Message, High> {
    /// The most height it takes. Without this word a scroller takes the
    /// height it is given, whatever is in it. With it, it is as high as its
    /// content at the width it has, no lower than its floor and no higher
    /// than `most`, and its content scrolls where it needs more. Where the
    /// room is lower than that, it takes what there is, down to its floor.
    ///
    /// ```
    /// use household_widgets::view::{Extent, IntoPart, Label, Part, scroller};
    ///
    /// /// The text of a message being written: from 2 to 12 lines.
    /// fn draft<'a, Message: 'a>(text: &'a str) -> Part<'a, Message> {
    ///     scroller(Label::new(text))
    ///         .ranges_from(Extent::lines(2))
    ///         .up_to(Extent::lines(12))
    ///         .grows()
    /// }
    /// ```
    ///
    /// **`most` below the floor is not a range**, and the part has no plan:
    /// it is invalid input to the layout, so no stage that holds it fits
    /// any room. That is found when the two are
    /// resolved and not when they are written, because `Extent::lines(3)`
    /// and a measure of 40 can only be compared once the font is known.
    /// [`View::problems`] reports it by the part's name, as
    /// [`Mistake::RangeEndsBelowItsFloor`], so that a test of the
    /// application finds it.
    pub fn up_to(mut self, most: impl Into<Extent<High>>) -> Self {
        self.most = Some(most.into());
        self
    }

    /// This scroller as the scroller of a list.
    pub(super) fn of_list(mut self, list: ScrolledList<'a, Message>) -> Self {
        self.list = Some(list);
        self
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for Scroller<'a, Message, High> {
    fn into_part(self) -> Part<'a, Message> {
        let floor = self.floor.unwrap_or(Extent::lines(1));
        let most = self.most;
        // In width it passes on its content's growing, as a frame does.
        let followed = self.content.inside();
        let content = self.content.into_child();
        let from = move |_, _: &Renderer, _| floor.pixels();
        let child = match most {
            None => Child::scroller(content, Way::Down, from),
            Some(most) => {
                Child::scroller_between(content, Way::Down, from, move |_, _, _| most.pixels())
            }
        };
        let child = match self.list {
            None => child,
            Some(list) => child.of_list(list),
        };
        Part::holding(
            child,
            // One with no upper end takes the height it is given
            // (`Words::takes_height`), which `Part::into_child` declares
            // as growth in height: it starts from its floor and is never
            // asked what its content would take. One with an upper end is
            // as high as its content between its two ends.
            Made::Scroller {
                from: floor,
                up_to: most,
            },
            followed,
        )
    }
}

/// A strip that scrolls sideways has the words of a part but one: it has
/// no `.shrinks_to`. How far it comes down along the way it scrolls is
/// [`Scroller::ranges_from`], and a second word for the same thing could
/// only disagree with it.
///
/// ```compile_fail,E0599
/// use household_widgets::view::{Label, measure, sideways};
///
/// let strip = sideways::<()>(Label::new("Sections")).shrinks_to(measure::LABEL);
/// ```
impl<'a, Message: 'a> Scroller<'a, Message, Wide> {
    /// This strip with a name. Names nest as paths.
    pub fn named(self, name: impl Into<Name>) -> Part<'a, Message> {
        self.into_part().named(name)
    }

    /// This strip with a tip ([`IntoPart::tooltip`]).
    pub fn tooltip(self, words: impl Into<TipText>) -> Part<'a, Message> {
        self.into_part().tooltip(words)
    }

    /// This strip with a menu of its own ([`IntoPart::menu`]).
    pub fn menu(self, menu: Menu<Message>) -> Part<'a, Message>
    where
        Message: 'static,
    {
        self.into_part().menu(menu)
    }

    /// This strip with the menu that the control in it opens
    /// ([`IntoPart::opens`]).
    pub fn opens(self, menu: Menu<Message>) -> Part<'a, Message>
    where
        Message: 'static,
    {
        self.into_part().opens(menu)
    }

    /// Never squeezed and never widened: as wide as its content.
    pub fn fixed(self) -> Part<'a, Message> {
        self.into_part().fixed()
    }

    /// Takes its share of the room that is left, which it does unless it
    /// was told otherwise.
    pub fn grows(self) -> Part<'a, Message> {
        self.into_part().grows()
    }

    /// No wider than `measure`.
    pub fn caps_at(self, measure: Measure) -> Part<'a, Message> {
        self.into_part().caps_at(measure)
    }

    /// In the middle of the width left over round it ([`IntoPart::centred`]).
    pub fn centred(self) -> Part<'a, Message> {
        self.into_part().centred()
    }

    /// The part.
    pub fn into_part(self) -> Part<'a, Message> {
        let floor = self.floor.unwrap_or(Extent::em(2.0));
        // In height it is a holder of one part, and passes on what the
        // part does (`Words::takes_height`).
        let inside = self.content.inside();
        let child = Child::scroller(self.content.into_child(), Way::Sideways, move |_, _, _| {
            floor.pixels()
        });
        // In width it takes what is left: that is what ranging in width
        // is, and it is the strip's own word, whatever its content does
        // (`Words::grows` reads the word before what is inside). A view's
        // word may say otherwise.
        Part::new(
            child,
            Words {
                made: Made::Sideways { from: floor },
                width: Some(Width::Grows),
                inside,
                ..Words::default()
            },
        )
    }
}

impl<'a, Message: 'a> From<Scroller<'a, Message, High>> for Part<'a, Message> {
    fn from(scroller: Scroller<'a, Message, High>) -> Self {
        scroller.into_part()
    }
}

impl<'a, Message: 'a> From<Scroller<'a, Message, Wide>> for Part<'a, Message> {
    fn from(scroller: Scroller<'a, Message, Wide>) -> Self {
        scroller.into_part()
    }
}

/// One stage of a stage list: one arrangement at one level. A part is a
/// stage at the level the list is given; [`Part::at`] names the level.
pub struct Stage<'a, Message> {
    part: Part<'a, Message>,
    level: Option<Level>,
}

impl<'a, Message: 'a> From<Part<'a, Message>> for Stage<'a, Message> {
    fn from(part: Part<'a, Message>) -> Self {
        Self { part, level: None }
    }
}

impl<'a, Message: 'a> From<Scroller<'a, Message, High>> for Stage<'a, Message> {
    fn from(scroller: Scroller<'a, Message, High>) -> Self {
        scroller.into_part().into()
    }
}

impl<'a, Message: 'a> From<Scroller<'a, Message, Wide>> for Stage<'a, Message> {
    fn from(scroller: Scroller<'a, Message, Wide>) -> Self {
        scroller.into_part().into()
    }
}

/// A part that chooses its arrangement by the room it is given, alone: the
/// first of `earlier` that fits that room in width, or else `last`, which
/// must fit the smallest room the part can be given. A stage with no level
/// of its own ([`Part::at`]) is at the level the holder's stage is at.
///
/// A choice that takes room from a neighbour is not this: it belongs to
/// the stage list of the part that holds both.
///
/// Where not even `last` fits the room the part is given, the stage of
/// the view that holds the part does not fit and gives way to the next;
/// in the view's last stage, which is shown whatever happens ([`stages`]),
/// the part shows its `last` at its least width, in the scroller the view
/// puts round a last stage that does not fit.
///
/// **Every stage shows something.** "This, or nothing" is not something an
/// own root says: a list in which one stage is empty (`row(kind, [])`)
/// while another is not fits nowhere, and the view with it. A part that
/// may be absent is the application's decision, written in the view as an
/// `if`. [`View::problems`] reports an empty stage by the part's name.
///
/// **A name on an own root** is a name as on any other part (the module's
/// documentation, "Names"), and does not keep what is in the own root. A
/// component whose own roots are the items of a list, as a setting's rows
/// are of a card, makes each one an item, and it is the item that is
/// matched by its name and kept.
///
/// **A component with an own root owes one test.** The list is written
/// once, for content that is a parameter: a setting row has three stages
/// whatever its control is, and for a switch, which is narrower than the
/// label's floor, the last is never used. That is correct, and
/// [`View::problems`] does not report a stage that is never chosen, of an
/// own root or of a view: the rule tried for it was not sound, since a
/// stage can be higher where it is wider, so that more room does not
/// always choose an earlier stage.
/// So the component has a test, beside it, showing that each stage of its
/// list is chosen for some content in some room: a stage that no content
/// can reach is then found there, once.
pub fn own_root<'a, Message: 'a, S: Into<Stage<'a, Message>>>(
    earlier: impl IntoIterator<Item = S>,
    last: impl Into<Stage<'a, Message>>,
) -> Part<'a, Message> {
    let mut inside = Inside::default();
    let mut own = |stage: Stage<'a, Message>| {
        let of = stage.part.inside();
        inside.ranges |= of.ranges;
        inside.grows |= of.grows;
        // A centred stage stands in the middle of the own root's width:
        // the own root places it (`household_layout::Child::centre_width`).
        let child = stage.part.into_child();
        match stage.level {
            Some(level) => OwnStage::at(level, child),
            None => OwnStage::given(child),
        }
    };
    let earlier = earlier.into_iter().map(|stage| own(stage.into())).collect();
    let last = own(last.into());
    Part::holding(layout::own_root(earlier, last), Made::OwnRoot, inside)
}

/// `part` at each level in turn: the own root whose stages are this one
/// arrangement at `Preferred`, at `Mild`, at `Strong`, and last at
/// `AllPermitted`. For an arrangement of components that have forms (a
/// toolbar of buttons that drop their labels).
pub fn levels<'a, Message: 'a>(part: impl Into<Part<'a, Message>>) -> Part<'a, Message> {
    let part = part.into();
    own_root(
        [Level::Preferred, Level::Mild, Level::Strong].map(|level| part.clone().at(level)),
        part.at(Level::AllPermitted),
    )
}

/// What [`stages`] gives: a view or a pane's content, which chooses its
/// stage from the room it is given each time it is laid out. It fills that
/// room. `.into()` makes the element an app's `view` returns.
pub struct View<'a, Message> {
    root: layout::Root<'a, Message>,
}

/// A mistake in a view that laying out does not report, or reports only
/// as a stage that does not fit ([`View::problems`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// The number of the stage of the view it is in, counted from 0.
    pub stage: usize,
    /// The name path of the part it is about: the names of the named
    /// parts round it, outermost first, and its own, joined by `/`. Empty
    /// where the part has no name of its own: it is then told by what
    /// holds it (`holder`), and is never given that part's name.
    pub part: String,
    /// The name path of the nearest named part that holds that part.
    /// Empty where none does: the part is then in the stage with nothing
    /// named round it, or is the stage's root (`root`).
    pub holder: String,
    /// Whether the part is the stage's root: the problem is then of the
    /// stage as a whole, and a root with no name is called the stage.
    pub root: bool,
    /// What is wrong.
    pub mistake: Mistake,
}

impl Problem {
    /// A mistake in the stage numbered `stage`, about the part called
    /// `names`.
    fn about(stage: usize, names: layout::Names, mistake: Mistake) -> Self {
        Self {
            stage,
            part: names.part,
            holder: names.holder,
            root: names.root,
            mistake,
        }
    }
}

/// What a view showed in place of its last stage in the room, where a part
/// of that stage does not fit ([`Mistake::DoesNotFit`]): what laying the
/// view out did ([`Shown`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownInstead {
    /// The stage, planned in the room it needs at least, in a scroller as
    /// large as the view that scrolls both ways ([`Shown::scrolled`]).
    Scrolled,
    /// Nothing: the stage has no plan in the room it needs at least
    /// either. The cause to look for first is invalid input, which no room
    /// cures (a range that ends below its floor, an own root with an empty
    /// stage), and the other mistakes say which; the other cause is a part
    /// that needs more width than is said for it.
    Nothing,
}

/// What is wrong ([`Problem`]).
///
/// More are found as the kit learns to look for them, so a `match` on one has an
/// arm for the rest. A test asks that there is none, or compares with one that it
/// names.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Mistake {
    /// A scroller that is left at its floor along the way it ranges, the
    /// least length it can have, with part of what it scrolls out of
    /// sight. It was given no room to range in (in a [`wrap`], in a
    /// scroller that scrolls the same way, or in a room too small for
    /// more), or its own cap holds it there (a strip capped at or below
    /// its floor). One that shows all it holds at its floor hides nothing,
    /// and is not reported.
    ScrollerAtItsFloor,
    /// A stage of an own root that shows nothing while another stage of
    /// it shows something ([`own_root`]). The part does not fit anywhere.
    EmptyStage {
        /// The stage's number in the own root, from 0.
        stage: usize,
    },
    /// A cap below the least width the part can have. It is found for
    /// every stage, whatever the room, and what becomes of the part is one
    /// of two things, by what it is.
    ///
    /// **A part that holds others**, which is a container, a strip that
    /// scrolls sideways, and one of the kit's own widgets that is a family
    /// of forms capped as a whole: its parts, or the strip's floor, cannot
    /// be that narrow, and the cap does not hold. The part is as wide as
    /// it needs, and is shown.
    ///
    /// **A component**: asked its size at its cap, its view answers wider.
    /// A component is never wider than its cap, so this one is refused: it
    /// has no plan in any room, and neither has the stage it is in, of the
    /// view or of an own root, which is therefore never shown. An own root
    /// is refused with it where its first or its last stage is the
    /// component, or measures as no size round it. Where such a stage
    /// measures as a size all the same (the component in a column in a
    /// row, or in a row in a column: `household_layout::Child::query` says
    /// why), that stage alone is refused, and the own root shows another
    /// of its stages that fits. In a stage of the view before the last
    /// the stage gives way in every room, and this is the one report of
    /// it. In the view's last stage nothing is shown, and
    /// [`Mistake::DoesNotFit`] says so beside this.
    ///
    /// The sentence names the two, since the two numbers do not say which
    /// the part is.
    CapBelowTheLeastWidth {
        /// The cap, in logical pixels.
        cap: f32,
        /// The least width of the part: what a container's parts or a
        /// strip's floor need, and what a component's view answers at its
        /// cap.
        least: f32,
    },
    /// A scroller told to range up to less than it ranges from
    /// ([`Scroller::up_to`]). It is not a range: the part has no plan, and
    /// neither has any stage that holds it, in any room.
    RangeEndsBelowItsFloor {
        /// What it ranges from, in logical pixels.
        from: f32,
        /// What it ranges up to.
        up_to: f32,
    },
    /// A scroller with an upper end that is given growth in height by
    /// what holds it. Growth has no end to stop at, so the two together
    /// have no plan, nor has any stage that holds them, wherever the
    /// scroller would be given height to grow into: take the upper end
    /// away, or the growth.
    ///
    /// **No part written with the words of this module can make it.** A
    /// [`scroller`] told an upper end ([`Scroller::up_to`]) takes no
    /// height ([`Words::takes_height`]), so nothing declares growth in
    /// height on it and no frame round it passes it any; and a strip has
    /// no upper end. It is said of a part still made with the layout
    /// module's constructors, where the growth and the end are written
    /// separately, because the layout's problem must be said as something
    /// here. It goes when the last such part does.
    GrowsPastItsEnd,
    /// The part does not fit the room it has in the view's last stage,
    /// and so that stage does not fit the view's room. What the view
    /// showed is `shown`. A stage as a whole that does not fit is said of
    /// its root.
    DoesNotFit {
        /// What the view showed.
        shown: ShownInstead,
    },
    /// The part needs `needs` of width where its stage, a stage before
    /// the view's last, had `given` for it, though the stage's own least
    /// width fits the room. Something says less than the part needs: a
    /// least width on it or on a part round it that is below what it
    /// needs. (A cap on a component below what its view can be is another
    /// mistake, [`Mistake::CapBelowTheLeastWidth`].) The stage gave way to
    /// the next, and it does so at every width where its author expects
    /// it, so it is a mistake of the view and no giving way.
    ///
    /// A stage that gives way as a whole (it is wider than the room, by
    /// its own least width), or for height, is what a list of stages is
    /// for, and is not reported.
    LeastWidthUnderstated {
        /// The width the part needs, in logical pixels.
        needs: f32,
        /// The width its stage had for it.
        given: f32,
    },
    /// The part came out, when its stage was laid out, as its plan does
    /// not say ([`Differs`]): a component that is another size than it
    /// said, or a decoration that changes the size it was given. The
    /// stage is shown as it came out.
    NotAsPlanned(Differs),
    /// Two parts or more of one stage have this name path. A name path is
    /// how the specification's test finds a part, how a named scroller's
    /// reading position is kept and how an item of a list keeps what is
    /// in it, so each must be one part's: two scrollers of one name path
    /// have one position between them, and two items of one name in one
    /// holder one state. Name the holders differently, or the parts
    /// (`row-1`, `row-2`).
    NamePathUsedTwice {
        /// How many parts have it.
        parts: usize,
    },
    /// The part has a menu ([`IntoPart::menu`], [`IntoPart::opens`], a
    /// [`Dropdown`](super::Dropdown)'s list) and no name, nor is it what a
    /// named scroller or own root shows. A menu is known by the name path of
    /// its part, by which it stays with the part while the view changes. So
    /// this menu is not declared, and never opens. Give the part a name.
    MenuWithNoName,
    /// The part is a control that opens a menu
    /// ([`MenuButton`](super::MenuButton)), and no part round it has one, nor
    /// was one said on the control, so its press opens nothing. Say
    /// [`IntoPart::menu`] on the part it stands in, for the menu of that
    /// thing, or [`IntoPart::opens`] on the control. A menu that is empty now
    /// is no mistake.
    OpensNothing,
    /// The control in the part has what it opens already, and
    /// [`IntoPart::opens`] was said on it: a [`Dropdown`](super::Dropdown)
    /// opens its list, and a control that was told a menu once opens that one.
    /// It keeps what it had, and the menu said last never opens. For a menu of
    /// the part beside what its control opens, say [`IntoPart::menu`].
    OpensAlready,
    /// The part has no name, and is all that a named scroller or own root
    /// shows, by whose name its menu is known; and that one was given a menu
    /// with the same word ([`IntoPart::menu`] on both, or
    /// [`IntoPart::opens`]). To the window the two menus are one, so a press
    /// on either part can open the other's. Give the part a name of its own,
    /// or say one of the two menus alone.
    MenuOfItsHoldersName,
    /// The part, in a list's column, can be no narrower than `needs`, where
    /// the column is said to come down to `least`
    /// ([`ColumnWidth::between`](super::ColumnWidth::between)). The column is then never
    /// narrower than the part, and hiding the part changes that, and with it
    /// the stage the view shows. It is found for every stage, whatever the
    /// room, among the items that are not hidden.
    WiderThanItsColumn {
        /// The least width the column is said to have, in logical pixels.
        least: f32,
        /// The least width the part can have.
        needs: f32,
    },
    /// Two items of one list were given this part's key, or two of its groups
    /// this part's id. A key is what an item keeps its state by and what
    /// [`ListState::reveal`](super::ListState::reveal) finds, so the two items
    /// have one state between them, and the first is the one that is found. It
    /// is said once for each key, of the last part shown that has it; and of
    /// the list's scroller where every item that has it is hidden.
    KeyGivenTwice,
    /// The scroller shows a list whose [`ListState`](super::ListState) another
    /// scroller of the stage shows too. Each of the two moves the one place,
    /// and their items have one state between them. Give each list a state of
    /// its own.
    ListShownTwice,
    /// The scroller shows a list and is in a list itself, in an item or beside
    /// the items. The outer list knows nothing of what is in it. Show the two
    /// beside one another, or one list with more groups.
    ListInAList,
    /// The scroller is a list's, and the list is not in it: the page that was
    /// made round the list's columns
    /// ([`List::in_a_page`](super::List::in_a_page)) leaves them out.
    ListNotInItsPage,
    /// The scroller shows a list whose second column was to begin at the list's
    /// first group, or at a group that it was not given
    /// ([`List::in_two_columns`](super::List::in_two_columns)), so there is one
    /// column. A later group that is given and hidden is no mistake.
    SecondColumnAtNoGroup,
    /// The part is a [`Slider`](super::Slider) with more steps than its rail
    /// prefers to be long, so two values fall on one place of it and some cannot
    /// be chosen by pointing. Give it a larger step, or the setting a box for a
    /// number.
    MoreStepsThanTheRail {
        /// How many steps it has from end to end.
        steps: u32,
        /// How long its rail prefers to be, in logical pixels.
        rail: f32,
    },
    /// The part is a control that assistive technology can say nothing of but
    /// what kind it is: it shows no words of its own, and nothing says what it is
    /// for. A setting's row calls the control in it by its title; elsewhere the
    /// view says it, by the words that stand beside it
    /// ([`IntoPart::called`]). A button or an entry was given no words, or an icon
    /// alone an empty name: such a control is called by its own name and by
    /// nothing else.
    ControlWithNoName,
    /// The part is a [`Dropdown`](super::Dropdown) or [`Segments`](super::Segments)
    /// told that a value is chosen which none of its choices has, so it shows none
    /// chosen. Where a value may be one that is no longer offered, as one read from
    /// a file may, give it a choice of its own, or say that none is chosen.
    ChosenIsNoChoice,
    /// The part is a [`Dropdown`](super::Dropdown) or [`Segments`](super::Segments)
    /// with two choices of one value. A person who takes the second sees the first
    /// chosen.
    TwoChoicesOfOneValue {
        /// The place of the first of them among the choices, from 0.
        first: usize,
        /// The place of the other.
        second: usize,
    },
    /// The part is a [`Dropdown`](super::Dropdown) or [`Segments`](super::Segments)
    /// with a choice that has no words. One that shows its icon alone needs them
    /// too: assistive technology can say nothing else of it.
    ChoiceWithNoWords {
        /// The place of it among the choices, from 0.
        at: usize,
    },
    /// The part is a control, one of its choices or a row of its menu, that cannot be
    /// used and does not say why: `.disabled` was given a text with nothing in it.
    /// It is disabled all the same. Where nothing is in the way, say `None`
    /// ([`Reason`](super::Reason)).
    DisabledWithNoReason,
    /// The scroller shows a list that has rows ([`Group::rows`](super::Group::rows))
    /// and was asked for in two columns. There is one, as what is built of the rows is
    /// chosen down one column. Give the groups their items, or ask for one column.
    RowsInTwoColumns,
    /// The scroller shows a list that was given more items
    /// ([`Group::items`](super::Group::items)) than can be built in every view without
    /// the person noticing ([`Mistake::MOST_ITEMS`]). Give a group that can become long
    /// its [`rows`](super::Group::rows).
    TooManyItems {
        /// How many it was given, the hidden ones among them.
        items: usize,
    },
}

impl Mistake {
    /// The most items a list may be given that are no rows. Each is built in every
    /// view, and an event has 4 ms for its view: a thousand rows like a setting's take
    /// 29 ms, so 150 take what there is.
    pub const MOST_ITEMS: usize = 150;
}

/// What limits of `least` to `most` do to a box that is planned `planned`
/// and that they do not admit, as the end of a sentence about the box
/// ("it"): "gives it 32 of width", "makes it at least 110 by 30", or both.
/// Each end of the limits is said only where it does not admit the size,
/// and of it only the way that does not: a decoration often leaves one way
/// unbounded, and that way is not the news.
fn not_admitted(planned: Size, least: Size, most: Size) -> String {
    let gives = match (most.width < planned.width, most.height < planned.height) {
        (true, true) => Some(format!("gives it {} by {}", most.width, most.height)),
        (true, false) => Some(format!("gives it {} of width", most.width)),
        (false, true) => Some(format!("gives it {} of height", most.height)),
        (false, false) => None,
    };
    let makes = match (least.width > planned.width, least.height > planned.height) {
        (true, true) => Some(format!(
            "makes it at least {} by {}",
            least.width, least.height
        )),
        (true, false) => Some(format!("makes it at least {} wide", least.width)),
        (false, true) => Some(format!("makes it at least {} high", least.height)),
        (false, false) => None,
    };
    match (gives, makes) {
        (Some(gives), Some(makes)) => format!("{gives} and {makes}"),
        (Some(said), None) | (None, Some(said)) => said,
        // Limits that admit the size: no rendering records the fault
        // with such, and the type lets anybody write one.
        (None, None) => "does not let it be that size".to_owned(),
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Each sentence says what is known of the part and no more. A
        // part with a name is said by its name path and what holds it; a
        // part with none by what holds it; and a stage's root with none
        // is the stage.
        let holder = if self.holder.is_empty() {
            "the stage".to_owned()
        } else {
            format!("`{}`", self.holder)
        };
        // The part as the subject of a sentence.
        let part = match (self.part.is_empty(), self.root) {
            (false, _) => format!("`{}` in {holder}", self.part),
            (true, true) => "the stage".to_owned(),
            (true, false) => format!("a part with no name in {holder}"),
        };
        // The part said with what it is: "the scroller `a/b` in `a`".
        let the = |what: &str| match (self.part.is_empty(), self.root) {
            (false, _) => format!("the {what} {part}"),
            (true, true) => format!("the {what} at the stage's root"),
            (true, false) => format!("a {what} with no name in {holder}"),
        };
        write!(formatter, "stage {}: ", self.stage)?;
        match self.mistake {
            Mistake::ScrollerAtItsFloor => {
                write!(formatter, "{} is left at its floor", the("scroller"))
            }
            Mistake::EmptyStage { stage } => write!(
                formatter,
                "stage {stage} of {} shows nothing",
                the("own root")
            ),
            Mistake::CapBelowTheLeastWidth { cap, least } => write!(
                formatter,
                "{part} is capped at {cap} and can be no narrower than {least}: a part that \
                 holds others is then as wide as that, and a component is refused, so that the \
                 stage it is in is never shown"
            ),
            Mistake::RangeEndsBelowItsFloor { from, up_to } => write!(
                formatter,
                "{} ranges from {from} up to {up_to}, which is less",
                the("scroller")
            ),
            Mistake::GrowsPastItsEnd => write!(
                formatter,
                "{} has an upper end and is given growth in height",
                the("scroller")
            ),
            Mistake::DoesNotFit {
                shown: ShownInstead::Scrolled,
            } => write!(
                formatter,
                "{part} does not fit: the stage is shown in a scroller"
            ),
            Mistake::DoesNotFit {
                shown: ShownInstead::Nothing,
            } => write!(formatter, "{part} does not fit: nothing is shown"),
            Mistake::LeastWidthUnderstated { needs, given } => write!(
                formatter,
                "{part} needs {needs} of width where its stage had {given} for it, \
                 though the stage's least width fits the room: a least width or a cap on it or \
                 round it is below what it needs, and the stage gave way to the next"
            ),
            Mistake::NotAsPlanned(Differs::InSize { least, most, shown }) => {
                write!(
                    formatter,
                    "{part} came out {} by {} and its plan allows ",
                    shown.width, shown.height
                )?;
                if least == most {
                    write!(formatter, "{} by {}", most.width, most.height)
                } else {
                    write!(
                        formatter,
                        "{} by {} up to {} by {}",
                        least.width, least.height, most.width, most.height
                    )
                }
            }
            Mistake::NotAsPlanned(Differs::InRoom {
                planned,
                least,
                most,
            }) => {
                write!(
                    formatter,
                    "{part} is planned {} by {} and what decorates it {}",
                    planned.width,
                    planned.height,
                    not_admitted(planned, least, most)
                )
            }
            Mistake::NotAsPlanned(Differs::InPadding {
                inside,
                least,
                most,
            }) => {
                write!(
                    formatter,
                    "{part} has a box {} by {} inside its padding by its plan, and its chrome {}",
                    inside.width,
                    inside.height,
                    not_admitted(inside, least, most)
                )
            }
            Mistake::NotAsPlanned(Differs::InShape) => write!(
                formatter,
                "{part} was given a plan that is not its own, and nothing is laid out there"
            ),
            Mistake::NamePathUsedTwice { parts } => {
                write!(
                    formatter,
                    "the name path `{}` is used by {parts} parts",
                    self.part
                )
            }
            Mistake::MenuWithNoName => write!(
                formatter,
                "{part} has a menu, which never opens: a menu is known by the name of its part"
            ),
            Mistake::OpensNothing => write!(
                formatter,
                "{part} opens a menu, and neither it nor anything round it has one"
            ),
            Mistake::OpensAlready => write!(
                formatter,
                "{part} was told what it opens, and has that already: it keeps what it had"
            ),
            Mistake::MenuOfItsHoldersName => write!(
                formatter,
                "{part} has a menu, and so has what holds it, by whose name both are known: a \
                 part with no name of its own is known by its holder's"
            ),
            Mistake::WiderThanItsColumn { least, needs } => write!(
                formatter,
                "{part} can be no narrower than {needs}, and its list's column is said to come \
                 down to {least}"
            ),
            Mistake::KeyGivenTwice => {
                write!(
                    formatter,
                    "{part} has a key or an id that its list has twice"
                )
            }
            Mistake::ListShownTwice => write!(
                formatter,
                "{} shows a list that another scroller shows too",
                the("scroller")
            ),
            Mistake::ListInAList => {
                write!(formatter, "{} shows a list in a list", the("scroller"))
            }
            Mistake::ListNotInItsPage => write!(
                formatter,
                "{} has a list's page without the list's columns",
                the("scroller")
            ),
            Mistake::SecondColumnAtNoGroup => write!(
                formatter,
                "{} shows a list whose second column begins at no group after its first",
                the("scroller")
            ),
            Mistake::MoreStepsThanTheRail { steps, rail } => write!(
                formatter,
                "{part} is a slider of {steps} steps on a rail that is {rail} long: some of its \
                 values cannot be pointed at"
            ),
            Mistake::ControlWithNoName => write!(
                formatter,
                "{part} is a control with no name for assistive technology: say what stands beside \
                 it with `.called`, or give the icon or the button its name"
            ),
            Mistake::ChosenIsNoChoice => write!(
                formatter,
                "{part} is told that a value is chosen which is none of its choices: it shows \
                 none chosen"
            ),
            Mistake::TwoChoicesOfOneValue { first, second } => write!(
                formatter,
                "{part} has one value in two choices, {first} and {second}, counted from 0: the \
                 second is never shown chosen"
            ),
            Mistake::ChoiceWithNoWords { at } => write!(
                formatter,
                "{part} has a choice with no words, {at} counted from 0: assistive technology can \
                 say nothing of it"
            ),
            Mistake::DisabledWithNoReason => write!(
                formatter,
                "{part} is disabled, or a choice or a menu's row of it is, by a text with nothing \
                 in it: say why, or `None` where nothing is in the way"
            ),
            Mistake::RowsInTwoColumns => write!(
                formatter,
                "{} shows a list with rows, which has one column, in two",
                the("scroller")
            ),
            Mistake::TooManyItems { items } => write!(
                formatter,
                "{} shows a list of {items} items that are all built in every view: a list \
                 has at most {} that are not given as rows",
                the("scroller"),
                Mistake::MOST_ITEMS
            ),
        }
    }
}

impl<'a, Message: 'a> View<'a, Message> {
    /// What this view shows in `room`: the stage, its level, the plan it
    /// was rendered from, the room that plan was made in and where the
    /// stage stands in it, whether the stage is scrolled, every stage
    /// that gave way with why, and what was not as planned when the stage
    /// was laid out ([`Shown`]).
    ///
    /// The view is laid out in `room` as a window lays it out, in a tree
    /// of its own, so nothing the application keeps is touched. What is
    /// given is the account that layout made of itself: nothing is worked
    /// out a second time, and a test reads every fact about what was shown
    /// from this one value. [`Shown::boxes`] gives every named part's box
    /// by its name path.
    ///
    /// ```ignore
    /// let shown = app.settings().shown(&renderer, Size::new(360.0, 180.0));
    /// assert_eq!((shown.stage(), shown.scrolled()), (Some(4), false));
    /// ```
    pub fn shown(&self, renderer: &Renderer, room: Size) -> Shown<'a, Message> {
        self.root.shown(renderer, room)
    }

    /// Every mistake found in this view laid out in `room`: the check for
    /// an application's test to call, in each room it draws.
    ///
    /// It lays the view out in `room`, in a tree of its own, and reads
    /// what it reports from what that layout showed ([`View::shown`]).
    /// Each problem has the name path of its part and of what holds it, so
    /// name the parts a report should point at. A problem of a stage as a
    /// whole is said of the stage's root, by its name.
    ///
    /// **For every stage, whatever the room**, what measuring finds: a
    /// stage of an own root that shows nothing, a cap below the least
    /// width its part can have (round a container it does not hold, and a
    /// component is refused), and a scroller whose two ends are no range
    /// or that is given growth past its upper end.
    ///
    /// **For the stage shown**: the scrollers left at their floor with
    /// content out of sight, at any depth, since what a scroller scrolls
    /// is a part of the stage, in its plan; two parts with one name path;
    /// the mistakes in what is said of menus (listed at the end of "Menus" in
    /// the module's documentation); a control that has no name for assistive
    /// technology ([`Mistake::ControlWithNoName`]), and a choice of several whose values are not
    /// right ([`Mistake::ChosenIsNoChoice`], [`Mistake::TwoChoicesOfOneValue`]) or
    /// that lacks its words ([`Mistake::ChoiceWithNoWords`]);
    /// what cannot be used and does not say why
    /// ([`Mistake::DisabledWithNoReason`]);
    /// and each part that came out, when the stage was laid out, as its
    /// plan does not say ([`Mistake::NotAsPlanned`]). The stage shown is
    /// the first with a plan in the room, or the last: nothing found when
    /// it is laid out changes that.
    ///
    /// **For the last stage, where it does not fit `room`**: the part
    /// that does not fit ([`Mistake::DoesNotFit`]), with what the view
    /// showed: the stage in a scroller, or nothing.
    ///
    /// **For a stage before the last that gave way**: nothing, where the
    /// stage as a whole is too wide for the room, or where it lacks
    /// height. That is what a list of stages is for. Where it lacks width
    /// at a part inside it, though its own least width fits the room, a
    /// part needs more width than is said for it, and that is reported
    /// ([`Mistake::LeastWidthUnderstated`]).
    ///
    /// Laying out never calls it, and it costs more than a layout. An
    /// empty list is a view with none of these mistakes in this room.
    ///
    /// ```ignore
    /// let found = app.settings().problems(&renderer, Size::new(360.0, 180.0));
    /// assert!(found.is_empty(), "{found:#?}");
    /// ```
    pub fn problems(&self, renderer: &Renderer, room: Size) -> Vec<Problem> {
        // The whole check is one pass, as a layout is: each different
        // question about a leaf's size is put to its view once, by the
        // layout or by what reads it afterwards.
        let _pass = layout::Pass::open(renderer);
        let shown = self.root.shown(renderer, room);
        let stage_shown = shown.stage();
        // What the view showed in place of its last stage in the room,
        // where that stage has no plan there: the stage scrolled, by the
        // layout's own answer, or nothing.
        let instead = if shown.scrolled() {
            ShownInstead::Scrolled
        } else {
            ShownInstead::Nothing
        };
        // A problem of the layout module, in a stage, as a mistake of the
        // view.
        let said = |stage: usize, found: layout::NamedProblem| {
            let mistake = match found.problem {
                layout::Problem::AtFloor { .. } => Mistake::ScrollerAtItsFloor,
                layout::Problem::PartlyHidden { stage, .. } => Mistake::EmptyStage { stage },
                // An own root's list belongs to a component, and its
                // content is whatever the caller put in: a stage that
                // this content never uses is no mistake of the view's
                // (`own_root` says what the component owes instead).
                layout::Problem::NeverChosen { .. } => return None,
                layout::Problem::CapBelowLeast { cap, least, .. } => {
                    Mistake::CapBelowTheLeastWidth { cap, least }
                }
                layout::Problem::NotARange { from, up_to, .. } => {
                    Mistake::RangeEndsBelowItsFloor { from, up_to }
                }
                layout::Problem::GrowsPastItsEnd { .. } => Mistake::GrowsPastItsEnd,
                layout::Problem::NoPlan { .. } => Mistake::DoesNotFit { shown: instead },
            };
            Some(Problem::about(stage, found.names, mistake))
        };
        // Every stage, whatever the room.
        let mut problems: Vec<Problem> = self
            .root
            .problems_in_any_room(renderer)
            .into_iter()
            .filter_map(|(stage, found)| said(stage, found))
            .collect();
        let columns = self.root.wider_than_their_columns(renderer).into_iter();
        problems
            .extend(columns.map(|(stage, (names, mistake))| Problem::about(stage, names, mistake)));
        // The stage shown, by its plan.
        if let Some(stage) = stage_shown {
            problems.extend(
                shown
                    .problems_planned(renderer)
                    .into_iter()
                    .filter_map(|found| said(stage, found)),
            );
        }
        // The stages with no plan in the room.
        let last = self.root.last_index();
        for refused in shown.refused() {
            let (stage, failure) = (refused.stage, &refused.why);
            if stage == last {
                // The last does not fit: the part its failure names.
                problems.extend(
                    self.root
                        .does_not_fit(stage, renderer, failure)
                        .into_iter()
                        .filter_map(|found| said(stage, found)),
                );
            } else if let (
                Some(Dimension::Width),
                AllocationError::NoFit {
                    required,
                    available,
                },
            ) = (failure.dimension(), failure.error())
                && self.root.least_width_fits(stage, renderer, room)
            {
                // An earlier stage that lacks width although its own
                // least width fits the room: the part the failure names
                // needs more than is said for it. The path is for the
                // name only; the part may be the stage's root itself (a
                // component wider than it says it can be), where the path
                // is empty.
                problems.push(Problem::about(
                    stage,
                    self.root.names_at(stage, failure.path()),
                    Mistake::LeastWidthUnderstated {
                        needs: required,
                        given: available,
                    },
                ));
            }
        }
        if let Some(stage) = stage_shown {
            // What was not as planned when the stage shown was laid out.
            problems.extend(shown.named_faults().into_iter().map(|(names, differs)| {
                Problem::about(stage, names, Mistake::NotAsPlanned(differs))
            }));
            // What the stage shown says of menus.
            let menus = shown.menu_mistakes().into_iter();
            problems.extend(menus.map(|(names, mistake)| Problem::about(stage, names, mistake)));
            // What a component of it was given that it cannot be.
            let own = shown.component_mistakes().into_iter();
            problems.extend(own.map(|(names, mistake)| Problem::about(stage, names, mistake)));
            // What it says of lists.
            let lists = shown.list_mistakes().into_iter();
            problems.extend(lists.map(|(names, mistake)| Problem::about(stage, names, mistake)));
            // One name path for two parts of the stage shown.
            let mut names: Vec<String> = shown.parts().into_iter().map(|part| part.path).collect();
            names.sort();
            problems.extend(names.chunk_by(|a, b| a == b).filter_map(|same| {
                let [path, _, ..] = same else {
                    return None;
                };
                // A name path's holder is the path without its last name;
                // a path of one name is its stage's root or a part of a
                // stage with nothing named round it, and which is not
                // known from the names.
                Some(Problem {
                    stage,
                    part: path.clone(),
                    holder: path
                        .rsplit_once('/')
                        .map_or_else(String::new, |(holder, _)| holder.to_owned()),
                    root: false,
                    mistake: Mistake::NamePathUsedTwice { parts: same.len() },
                })
            }));
        }
        problems
    }

    /// Which view this is, said by the application: for a view that
    /// moves, and for a view that must be told from whatever else can
    /// stand at its place.
    ///
    /// A named scroller keeps its reading position under its view and its
    /// name path, and an item of a list what is in it. What is said below
    /// of a scroller and its position is as true of an item and its
    /// state, which are kept under the same key.
    ///
    /// With no word said, a view is known by **its place in the window's
    /// tree of widgets**: the toolkit keeps a state for whatever is built
    /// at a place, over every rebuild, and matches what is built with
    /// what was there by position. So one view shown twice in a window
    /// (two panes, each with a conversation) keeps two sets of positions
    /// without this word, for as long as each pane stays where it is and
    /// shows what it showed.
    ///
    /// The place is all the toolkit knows, and that fails both ways.
    /// **Nothing reports either**: [`View::problems`] is asked about one
    /// view in one room and sees no rebuild.
    ///
    /// | What changes | What happens with no word |
    /// |---|---|
    /// | The view is built at another place: a pane goes from beside another to below it, the application wraps the view in another widget in some states, or the view is inside a leaf of another view that shows another stage | it is a new view to the toolkit, and its scrollers start at the top |
    /// | Another view is built at its place: the pane before it closes, two panes change order, or one pane shows another conversation | the view now at the place takes the positions of the view that stood there, for every scroller of the same name path |
    ///
    /// (A view inside a leaf is a view of its own and does not go on from
    /// the outer view's names. Where a named scroller of the outer view
    /// holds the leaf in both stages, the inner view moves with that
    /// scroller, which is kept by its name with all that is in it, and
    /// nothing is lost.)
    ///
    /// So say this word **wherever what stands at a place can change, as
    /// well as where a view moves**. With it the view is known by `which`
    /// wherever it is built in the window, or, for a view inside a leaf of
    /// another, wherever it is built in that one: any value that hashes,
    /// that stays the same for as long as the view should keep its
    /// positions, and that differs from the value of every other view in the
    /// window that is told one.
    /// The conversation's id is such a value, and so is the pane's where a
    /// pane always shows one thing.
    ///
    /// **Two views told equal values are one view to the kept state**:
    /// scrollers of one name path in the two share a position, of which the
    /// first built takes it and the other starts at the top. Inside two
    /// different views they keep their own positions, but the menus of their
    /// parts are still known by the same names in the window. A component
    /// that says this word on a view of its own must therefore be given the
    /// value by whoever shows it.
    ///
    /// **What a view keeps does not leave it.** A view inside a leaf that
    /// moves into another view starts afresh there, and so does a native
    /// widget with an id of its own.
    ///
    /// The word says which view a view is. It does not keep the position
    /// of a view that is not built: when a pane shows another conversation
    /// and then the first again, the first starts at the top.
    ///
    /// ```ignore
    /// let pane = |conversation: &Conversation| conversation.view().instance(conversation.id);
    /// ```
    #[must_use]
    pub fn instance(mut self, which: impl std::hash::Hash) -> Self {
        self.root = self.root.instance(which);
        self
    }
}

impl<'a, Message: 'a> From<View<'a, Message>> for Element<'a, Message> {
    fn from(view: View<'a, Message>) -> Self {
        view.root.into()
    }
}

/// The stage list at the root of a view or a pane: the first of `earlier`
/// that fits the room, in width and in height, or else `last`, which must
/// fit the smallest room the view can be given (the window's least size).
///
/// A view is never blank. A stage before the last that does not fit gives
/// way to the next. The last is shown whatever the room: in a room smaller
/// than it needs it is laid out in the room it needs at least, and the
/// view shows it in a scroller as large as the view that scrolls both
/// ways. That is a mistake of the view, which [`View::problems`] reports
/// by the name of the part that does not fit; nothing is logged, since
/// this crate has no logging route. Which stage is shown is decided by the
/// plans alone: a component that comes out another size than it said when
/// the stage is laid out is shown as it came out, and reported.
///
/// A stage with no level of its own ([`Part::at`]) is at `Preferred`. A
/// stage is planned in the view's whole room: its parts that grow have the
/// view's width to grow into, and a part of it that ranges the view's
/// height. A stage in which nothing grows is as wide as its parts, and
/// stands at the view's start, or in the middle of its width where the
/// stage says `.centred()`. `.fixed()` on a stage does nothing: a stage's
/// root has no neighbour to share width with.
pub fn stages<'a, Message: 'a, S: Into<Stage<'a, Message>>>(
    earlier: impl IntoIterator<Item = S>,
    last: impl Into<Stage<'a, Message>>,
) -> View<'a, Message> {
    let root = |stage: Stage<'a, Message>| {
        // The stage's root is the part as it was written: the view's root
        // places a centred one in the room, and gives every one the room's
        // height (`household_layout::choose_shown`).
        layout::Stage::new(
            stage.level.unwrap_or(Level::Preferred),
            stage.part.into_child(),
        )
    };
    let earlier = earlier
        .into_iter()
        .map(|stage| root(stage.into()))
        .collect();
    View {
        root: layout::Root::new(earlier, root(last.into())),
    }
}
