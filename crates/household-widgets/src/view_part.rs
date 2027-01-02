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
//!     frame(Kind::Card, column(Kind::Card, [heading, row(Kind::DenseRow, [body])])).named("card")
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
//! **What a name does.** Three things, and nothing else:
//!
//! - *It is how a part's box is found.* The boxes are read from what a
//!   view showed ([`View::shown`]), each under its name path, which is
//!   what the test against the specification reads.
//! - *A part keeps its state by it*: the focus, the caret, the text being
//!   typed, an open dropdown, how far a scroller is scrolled. The toolkit alone
//!   gives a widget the state of what stood at its place. But the stages of a
//!   view, and of an own root in it, have one part at several places, and
//!   neighbours come and go. So everything in a named part is kept under the
//!   view ([`View::instance`]) and the part's name path, wherever a stage builds
//!   it. (An item of a [`list`](super::list()) keeps its state by its key, in
//!   whichever column and stage it stands.)
//! - *A menu is known by it* ("Menus", below).
//!
//! So **a component that arranges a control in more than one way names it**, by
//! the same path in each, and has nothing else to do. A scroller or an own root
//! and the part it shows have one name: the control that is `control` in a row is
//! the same one in the last stage, where `control` is the strip it scrolls in.
//! A part with no name is matched by its place in what holds it.
//!
//! A name path is one part's in a stage, and [`View::problems`] reports
//! one that two parts have ([`Mistake::NamePathUsedTwice`]). It is then neither's:
//! each keeps what is in it only while nothing about them changes, and never takes
//! what the other left. A development build stops when it shows such a view.
//!
//! In a pop-up of the [`layout`](crate::layout) module names keep nothing: what is in it
//! is matched by its place, and a menu or a [`Dropdown`](super::Dropdown) in it is not
//! declared and does not open.
//!
//! Measuring and planning read nothing of a name. A name written in the code
//! (`&'static str`) is stored as it is, with no copy.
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
//!         Kind::DenseRow,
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
//!         [row(Kind::DenseRow, [label.clone(), value.clone()])],
//!         column(Kind::DenseRow, [label, value]).at(Level::Mild),
//!     )
//!     .named("reading")
//! }
//! ```

use super::{Extent, High, Kind, Leaf, Level, Measure, Wide, leaf};
use crate::layout::shown::Shown;
use crate::layout::{self, Child, OwnStage};
use crate::list_state::{InList, ScrolledList};
use crate::menu::Menu;
use crate::problem::{Mistake, Problem, ShownInstead};
use crate::reading::passage::{Passage, Told};
use crate::said::{Arranged, Beside, InAField, Inside, Made, Name, TipText, Width, Words};
use crate::surface::Corners;
use crate::window::{AnswersTo, declare};
use cosmic::iced::Size;
use cosmic::{Element, Renderer};
use household_layout::{AllocationError, Dimension, Way};
use std::rc::Rc;

/// One part of a view: a component, or a container of parts. See the
/// module's documentation.
pub struct Part<'a, Message> {
    /// The layout module's part. What the view says about it is in its
    /// note ([`Words`]), and is declared on it by `into_child` and not
    /// before.
    child: Child<'a, Message>,
    /// Whether this part already holds its own bounded vertical scroller
    /// (such as [`CommandBox`](super::CommandBox)), so a card holding it
    /// avoids wrapping it in a second scroller in its primary stage.
    scrolls_itself: bool,
}

// Written by hand: a derived `Clone` would ask for `Message: Clone`.
impl<Message> Clone for Part<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            child: self.child.clone(),
            scrolls_itself: self.scrolls_itself,
        }
    }
}

impl<'a, Message: 'a> Part<'a, Message> {
    /// The part that `child` is, with `words` for what the view says of it
    /// so far.
    fn new(mut child: Child<'a, Message>, words: Words) -> Self {
        *child.words_mut() = words;
        Self {
            child,
            scrolls_itself: false,
        }
    }

    /// Marks this part as already containing its own bounded vertical scroller.
    pub(super) fn marking_own_scroller(mut self) -> Self {
        self.scrolls_itself = true;
        self
    }

    /// Whether this part already contains its own bounded vertical scroller.
    pub(super) fn has_own_scroller(&self) -> bool {
        self.scrolls_itself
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

    /// Like [`Self::telling`], with the form and laid-out width of this part.
    pub(super) fn telling_in(
        mut self,
        tells: impl Fn(Level, f32, Option<TipText>) -> Option<TipText> + 'a,
    ) -> Self {
        self.child = self.child.telling(tells);
        self
    }

    /// This part, beside whose control `words` are read on the screen: the
    /// control says them no more, by its tip or to assistive technology, where
    /// they are the reason it cannot be used.
    pub(crate) fn beside(mut self, words: impl Into<Rc<str>>) -> Self {
        self.child = self.child.beside(words.into());
        self
    }

    /// Hides this part (and its container's gap beside it) at `at` and every
    /// tighter level, so a view's stages can drop decorative chrome before
    /// words when room runs out.
    pub(super) fn hidden_from(mut self, at: Level) -> Self {
        self.child = self.child.hidden_when(move |level| level >= at);
        self
    }

    /// This part, of whose control the field it is in says `field`.
    pub(super) fn in_a_field(mut self, field: InAField) -> Self {
        self.child = self.child.in_a_field(field);
        self
    }

    /// This part, called `name` where it has no name of its own.
    pub(super) fn named_if_not(mut self, name: impl Into<Name>) -> Self {
        self.child = self.child.named_if_not(name.into());
        self
    }

    /// This part, whose box is drawn with `corners`
    /// ([`Leaf::corners`](super::Leaf::corners) for one that is no leaf).
    pub(super) fn with_corners(mut self, corners: Corners) -> Self {
        self.child = self.child.with_corners(Some(corners));
        self
    }

    /// This part, a box that is typed into.
    pub(super) fn an_entry(mut self) -> Self {
        self.child = self.child.an_entry();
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

    /// The column at one stage of a group. Its choice needs only a width.
    /// The real column is planned at that width, including its empty runs.
    pub(super) fn measured_by_rows(
        mut self,
        group: crate::said::Name,
        rows: Vec<Self>,
        inset: Option<cosmic::iced::Padding>,
    ) -> Self {
        let rows = rows.into_iter().map(Self::into_child).collect();
        let width = inset.map_or(0.0, |p| p.left + p.right);
        self.child = self.child.measured_by_rows(group, rows, width);
        self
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

/// `part` as what it is in a list (`view::list`). An item is named by its key
/// unless it has a name, and is kept by its key and not by its name.
pub(super) fn in_list<'a, Message: 'a>(
    mut part: Part<'a, Message>,
    is: InList,
) -> Part<'a, Message> {
    part.child = part.child.in_list(is);
    part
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

    /// This part, whose texts are read together: a selection that is dragged in it goes on
    /// from one text to the next, in the order in which the part has them, and so does
    /// Ctrl+A after a press on one. They are copied with a line for each, and with a tab
    /// between two that stand side by side. In a part of this one it says nothing more.
    ///
    /// Every text that is read can be selected, each by itself, and nobody says so. This
    /// is for what a person copies as one piece: a card, a message, the rows of a table.
    ///
    /// ```
    /// use household_widgets::view::{IntoPart, Kind, Label, Part, column};
    ///
    /// fn lamp<'a, Message: 'a>(place: &'a str, seen: &'a str) -> Part<'a, Message> {
    ///     let lines = [Label::new(place).into(), Label::new(seen).into()];
    ///     column(Kind::GroupRelated, lines).read_together()
    /// }
    /// ```
    fn read_together(self) -> Part<'a, Message> {
        announced(self.into_part(), crate::reading::selecting::together)
    }

    /// This part, which sends `told` of what a person selects in it: a [`Passage`] once
    /// the pointer is let go, or Ctrl+A has taken a text, and `None` when what was selected
    /// is so no more. Nothing is sent while the pointer is still down.
    ///
    /// It is for what an application does with a passage: a comment on it, a part of it
    /// sent on. What is selected is drawn and copied without this.
    ///
    /// **Each text in it that is read needs a name that no other text in the window has**:
    /// by that the application knows which text it was told of. It is the name of the
    /// text's own part ([`named`](Self::named)), or its key where it is an item of a list.
    /// Of a passage in a text with no name nothing is sent, and
    /// [`View::problems`](super::View::problems) reports the text. Round a list, say it on
    /// the list and not on its items, which are not there while they are out of sight.
    ///
    /// ```
    /// use household_widgets::view::{IntoPart, Label, Part, Passage};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Selected(Option<Passage>),
    /// }
    ///
    /// fn verse<'a>(number: usize, words: &'a str) -> Part<'a, Message> {
    ///     Label::new(words)
    ///         .named(format!("verse-{number}"))
    ///         .on_passage(Message::Selected)
    /// }
    /// ```
    fn on_passage(self, told: impl Fn(Option<Passage>) -> Message + 'a) -> Part<'a, Message> {
        let told: Told<'a, Message> = Rc::new(told);
        announced(self.into_part(), move |content| {
            crate::reading::passage::hears(content, told.clone())
        })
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

/// As [`line`], with each part aligned to the top of the line rather than
/// centred (used when a list row's name wraps across two lines so its leading
/// icon aligns with the first line).
pub(crate) fn line_top_aligned<'a, Message: 'a>(
    kind: Kind,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    let (children, inside) = children(parts);
    let child = layout::arranged_child(Arranged::RowTopAligned, children, kind.gap(), None);
    Part::holding(
        child,
        Made::Container {
            arranged: Arranged::RowTopAligned,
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

/// Parts one under another, with no inset and `gap` between them, appearing as
/// one component to the specification rather than a named container kind.
pub(super) fn stacked<'a, Message: 'a>(
    gap: f32,
    parts: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    let (children, inside) = children(parts);
    let child = layout::arranged_child(Arranged::Column, children, gap, None);
    Part::holding(child, Made::Component, inside)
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

/// The inset and optional least height of a decorated box: either a [`Kind`]'s
/// own (keeping its surface and `Made::Frame(kind)`) or explicit padding and
/// least height (for a control such as a compact
/// [`InformationButton`](super::InformationButton)).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Insets {
    padding: cosmic::iced::Padding,
    least_height: Option<f32>,
    kind: Option<Kind>,
}

impl Insets {
    /// Explicit padding and optional least height, with no container surface.
    pub(crate) const fn new(padding: cosmic::iced::Padding, least_height: Option<f32>) -> Self {
        Self {
            padding,
            least_height,
            kind: None,
        }
    }
}

impl From<Kind> for Insets {
    fn from(kind: Kind) -> Self {
        Self {
            padding: kind.inset(),
            least_height: kind.least_height(),
            kind: Some(kind),
        }
    }
}

fn inset_part<'a, Message: 'a>(
    insets: Insets,
    part: Part<'a, Message>,
) -> (Child<'a, Message>, Made, Inside) {
    let inside = part.inside();
    match insets.kind {
        Some(kind) => (frame(kind, part).into_child(), Made::Frame(kind), inside),
        None => (
            layout::inset_child(part.into_child(), insets.padding, insets.least_height, None),
            Made::Component,
            inside,
        ),
    }
}

/// The container of one part, as [`frame`] is, with a widget of the toolkit's
/// round it that `decorate` makes: for a component whose box has a paint that
/// is no kind's (`preview::on_ground`), or is pressed (`pressed`). `insets` is
/// either a [`Kind`] or explicit [`Insets`]. The inset and the least height are
/// the frame's own, so `decorate` puts nothing that takes room round what it is
/// given.
pub(super) fn decorated<'a, Message: 'a>(
    insets: impl Into<Insets>,
    part: Part<'a, Message>,
    decorate: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
) -> Part<'a, Message> {
    let (inset, made, inside) = inset_part(insets.into(), part);
    let child = layout::framed_child(inset, 0.0, decorate);
    Part::holding(child, made, inside)
}

/// [`decorated`] for a row's primary target: `decorate` is told whether the
/// row stands inside a `.one_stop()` list (`layout::framed_row_stop`).
pub(super) fn decorated_row_stop<'a, Message: 'a>(
    insets: impl Into<Insets>,
    part: Part<'a, Message>,
    decorate: impl Fn(Element<'a, Message>, bool) -> Element<'a, Message> + 'a,
) -> Part<'a, Message> {
    let (inset, made, inside) = inset_part(insets.into(), part);
    let child = layout::framed_row_stop(inset, 0.0, decorate);
    Part::holding(child, made, inside)
}

/// `part` with `padding` round it and no painted surface (used where an outer
/// widget such as `RequestPlace` paints the surface itself).
pub(super) fn padded<'a, Message: 'a>(
    padding: cosmic::iced::Padding,
    part: Part<'a, Message>,
) -> Part<'a, Message> {
    let inside = part.inside();
    let made = part.words().made;
    let child = layout::inset_child(part.into_child(), padding, None, None);
    Part::holding(child, made, inside)
}

/// `part` at least `height` tall, centred vertically when shorter, with no
/// inset and no chrome of its own (keeps an answer row one height across
/// states).
pub(super) fn at_least_height<'a, Message: 'a>(
    height: f32,
    part: Part<'a, Message>,
) -> Part<'a, Message> {
    let inside = part.inside();
    let made = part.words().made;
    let child = layout::inset_child(
        part.into_child(),
        cosmic::iced::Padding::ZERO,
        Some(height),
        None,
    );
    Part::holding(child, made, inside)
}

/// `part` at least `width` wide (raising its preferred offer to `width` when
/// its content is narrower) and `height` tall, centred vertically when its own
/// content is lower, and growing taller when its content wraps past `height`:
/// no inset and no chrome of its own (`layout::inset_child`).
pub(super) fn at_least<'a, Message: 'a>(
    width: f32,
    height: f32,
    part: Part<'a, Message>,
) -> Part<'a, Message> {
    let inside = part.inside();
    let made = part.words().made;
    let child = layout::inset_child(
        part.into_child().minimum_width(move |_, _| width),
        cosmic::iced::Padding::ZERO,
        Some(height),
        None,
    );
    Part::holding(child, made, inside)
}

/// `part` with a widget of the toolkit's round it that takes no room and
/// paints nothing at the part's edges (what assistive technology is told of a
/// subtle notice), or only in room that [`padded`] gave it (a side bar beside
/// text): no frame is added and the part keeps its own edges.
pub(super) fn announced<'a, Message: 'a>(
    mut part: Part<'a, Message>,
    wrap: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
) -> Part<'a, Message> {
    part.child = part.child.map_view_unseen(wrap);
    part
}

/// `part` with a widget of the toolkit's round it that paints on its box and
/// takes no room: as [`announced`], no frame is added, so the part has the size
/// and the words that it has without it, and its edge is seen then.
pub(super) fn painted_over<'a, Message: 'a>(
    mut part: Part<'a, Message>,
    paint: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
) -> Part<'a, Message> {
    part.child = part.child.map_view(paint);
    part
}

/// A row's text block in [`Kind::DenseRow`]: `lines` stacked with no gap and
/// `SPACE_XXXS` above and below (0 at the sides), so a one-line row stays
/// `control_height()` tall, name + detail is 46 px, and a two-line name +
/// detail is 66 px (`spacing::Kind::DenseRow`). Shared by `ListRow` and
/// `ConversationRow`.
pub(super) fn row_text_block<'a, Message: 'a>(
    lines: impl IntoIterator<Item = Part<'a, Message>>,
) -> Part<'a, Message> {
    let (children, inside) = children(lines);
    let stack = layout::arranged_child(Arranged::Column, children, 0.0, None);
    let child = layout::inset_child(
        stack,
        cosmic::iced::Padding::from([crate::spacing::SPACE_XXXS, 0.0]),
        None,
        None,
    );
    Part::holding(
        child,
        Made::Container {
            arranged: Arranged::Column,
            kind: Kind::DenseRow,
        },
        inside,
    )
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
    /// When true, a non-growing scroller stays as short as its content rather
    /// than rising to `floor` ([`Scroller::down_to`]).
    shrink_only: bool,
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
/// **A text box of the toolkit's in it must have an id** (`text_editor` and
/// `text_input` of iced: the kit's controls and libcosmic's text input have one). One
/// without is known by how many controls come before it. Where one of those comes or
/// goes, the box is taken for another that was gone to, and a person who scrolled away
/// from it is taken back at the next key.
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
        shrink_only: false,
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
        shrink_only: false,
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
        self.shrink_only = false;
        self
    }

    /// How far a non-growing scroller may shrink along the axis it scrolls
    /// when room is tight, without raising a shorter content up to `floor`.
    /// Use beside [`up_to`](Scroller::up_to) when a box should be as short as
    /// its text (such as a one-line command) yet still compress down to
    /// `floor` when its content is taller and room runs short.
    pub fn down_to(mut self, floor: impl Into<Extent<Axis>>) -> Self {
        self.floor = Some(floor.into());
        self.shrink_only = true;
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
        let child = match (self.shrink_only, most) {
            (true, most) => Child::scroller_down_to(
                content,
                Way::Down,
                from,
                most.map(|most| move |_, _: &Renderer, _| most.pixels()),
            ),
            (false, None) => Child::scroller(content, Way::Down, from),
            (false, Some(most)) => {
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
        let child = if self.shrink_only {
            Child::scroller_down_to(
                self.content.into_child(),
                Way::Sideways,
                move |_, _, _| floor.pixels(),
                None::<fn(Level, &Renderer, f32) -> f32>,
            )
        } else {
            Child::scroller(self.content.into_child(), Way::Sideways, move |_, _, _| {
                floor.pixels()
            })
        };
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
/// documentation, "Names"), and it is also that of the stage it shows. What
/// stands in more than one stage has the same name in each, and so keeps what
/// is in it.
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
    /// an icon, or a mark on one, whose words have nothing in them
    /// ([`Mistake::IconWithNoWords`]); a status whose words have nothing in them
    /// ([`Mistake::StatusWithNoWords`]); a text entry of which nothing is seen
    /// ([`Mistake::EmptyBoxNotSeen`]); a field of a form with two boxes in it
    /// ([`Mistake::TwoEntriesInAField`]); a text with no name, or with another's, whose
    /// passages go to the application ([`Mistake::PassageInATextWithNoName`],
    /// [`Mistake::PassageInTextsOfOneName`]);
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
            // What an application would be told of no text, or of two.
            let passages = shown.passage_mistakes().into_iter();
            problems.extend(passages.map(|(names, it)| Problem::about(stage, names, it)));
        }
        problems
    }

    /// Which view this is, said by the application: for a view that
    /// moves, and for a view that must be told from whatever else can
    /// stand at its place.
    ///
    /// A named scroller keeps its reading position under its view and its
    /// name path, as every named part keeps what is in it. What is said below
    /// of a scroller and its position is as true of any named part and its
    /// state.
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

    /// Said by whoever puts this view on a surface that they painted themselves.
    ///
    /// A side panel's view is such a one. What has to cover what is under it, as a
    /// heading that stays in view ([`Group::sticky_heading`](super::Group::sticky_heading)),
    /// has the surface's colour then, and the tones of a meaning are chosen against it.
    /// Where it is not said, the heading has the page's, and the tones are chosen against
    /// the window's own ground. A part that paints a surface of its own, a
    /// card, says so itself, and a view inside another has it from where it stands there.
    ///
    /// ```
    /// use household_tones::Surface;
    /// use household_widgets::view::{Label, Part, View, leaf, stages};
    ///
    /// fn panel<'a>() -> View<'a, ()> {
    ///     let trees = leaf(Label::new("Trees"));
    ///     stages([] as [Part<'_, ()>; 0], trees).standing_on(Surface::SidePanel)
    /// }
    /// ```
    #[must_use]
    pub fn standing_on(mut self, surface: household_tones::Surface) -> Self {
        self.root = self.root.standing_on(surface);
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
