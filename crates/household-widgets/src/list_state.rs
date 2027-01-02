// SPDX-License-Identifier: GPL-3.0-only

//! What a list keeps while it is shown and while it is not ([`ListState`]), and what
//! the layout is told of one: which part is what of it ([`InList`]), and the list
//! that a scroller scrolls ([`ScrolledList`]).
//!
//! A view makes a list's parts (`crate::view::list`, which says what a list is), and
//! the layout puts them where the reader is (`layout::listed`). Both read and write
//! what is here, so it stands below both. An application has its types from `view`.

// For the links of the documentation alone
use crate::said::Name;
use crate::view::measure::{Extent, Wide};
#[cfg(doc)]
use crate::view::{ColumnWidth, Group, List, NewList};
use cosmic::iced::Task;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[path = "list_state_blocks.rs"]
mod blocks;
pub use blocks::Rows;
pub(crate) use blocks::{Block, Items, KeptOf};
#[path = "list_state_keyboard.rs"]
mod keyboard;
pub use keyboard::RowFocus;
pub(crate) use keyboard::{FocusedRow, Keyboard, KeyboardEffects, KeyboardInput};
#[path = "list_state_place.rs"]
mod place;
use place::Jump;
pub use place::Reveal;
pub(crate) use place::{Boxes, Reader};
#[path = "list_state_window.rs"]
mod window;
pub(crate) use window::{Built, Controls, SettleTarget, Stop};

/// The next number to give a list ([`ListState::new`]).
static NEXT_LIST: AtomicU64 = AtomicU64::new(0);

/// What a list keeps while it is shown, and while it is not. An application
/// keeps one for each list, gives it to [`list`](crate::view::list()) in its view and to nothing
/// else, and passes on what the list sends ([`ListState::update`]), whose task it
/// runs.
///
/// It is also which list this is: what an item keeps is kept under it. So one
/// state is shown by one list at a time.
#[derive(Debug)]
pub struct ListState {
    number: u64,
    /// The id of the toolkit's scrollable that scrolls the list. It is made once: an
    /// id has a number beside its name, by which a screen reader knows the list from
    /// one view to the next, and which is another each time one is made.
    scroller: cosmic::widget::Id,
    /// Shared with the list's widget, which lays the list out.
    reader: Rc<RefCell<Reader>>,
    groups_in_view: Arc<[Name]>,
}

impl Default for ListState {
    fn default() -> Self {
        Self::new()
    }
}

impl ListState {
    /// The state of a list that was not shown yet. It opens at its top.
    pub fn new() -> Self {
        let number = NEXT_LIST.fetch_add(1, Ordering::Relaxed);
        Self {
            number,
            scroller: cosmic::widget::Id::new(format!("{}:scroller", kept_under(number))),
            reader: Rc::default(),
            groups_in_view: Arc::default(),
        }
    }

    /// Take in what the list sent. The application runs the task: where Tab
    /// goes on out of the list it moves the focus, which nothing but a task can,
    /// and otherwise it does nothing.
    pub fn update<T: Send + 'static>(&mut self, action: ListAction) -> Task<T> {
        match action.0 {
            Said::InView(groups) => {
                self.groups_in_view = groups;
                Task::none()
            }
            Said::TabGoesOn { forward } => window::go_on(self.scroller.clone(), forward),
        }
    }

    /// Bring the item of this key into view, in the next layout of the list.
    /// It may be asked before the list was ever shown. Where the list then has
    /// no such item, or has it hidden, nothing moves.
    pub fn reveal(&mut self, key: impl Into<Name>, reveal: Reveal) {
        self.go_to(Jump::Item(key.into(), reveal));
    }

    /// Put the item of `key` in hand in a `.one_stop()` list, bring it into
    /// view, and give the keyboard to `focus` (the row's own stop, or a named
    /// control inside it). Works for an item added in the same update and not
    /// built yet.
    pub fn focus_in_hand(&mut self, key: impl Into<Name>, focus: RowFocus) {
        self.reader.borrow_mut().focus_in_hand(key.into(), focus);
    }

    /// Bring the group of this id to the top of the view with its heading, as
    /// [`ListState::reveal`] does an item.
    pub fn reveal_group(&mut self, id: impl Into<Name>) {
        self.go_to(Jump::Group(id.into()));
    }

    /// Bring the very top into view, with whatever a page that scrolls whole
    /// has above the list ([`List::in_a_page`]), in the next layout of the
    /// list.
    pub fn to_top(&mut self) {
        self.go_to(Jump::Top);
    }

    /// Bring the beginning of the list into view, in its next layout, moving
    /// only where the view begins below it. So in a page that scrolls whole
    /// ([`List::in_a_page`]) nothing moves while what is above the list is in
    /// view, such as the control that asked for this.
    pub fn to_start(&mut self) {
        self.go_to(Jump::Start);
    }

    fn go_to(&mut self, jump: Jump) {
        self.reader.borrow_mut().go_to(jump);
    }

    /// The ids of the groups being read, for a navigation to mark: the group
    /// that has the reader's place, and in the other column the first that
    /// reaches below the top of the view. A group that was gone to
    /// ([`ListState::reveal_group`]) is being read until the reader moves away,
    /// also where the list ends too soon for it to come to the top. Empty
    /// before the list was shown. When they change the list sends a
    /// [`ListAction`] with the frame that shows it, and these are the new ones
    /// once that is taken in ([`ListState::update`]).
    pub fn groups_in_view(&self) -> &[Name] {
        &self.groups_in_view
    }

    #[cfg(test)]
    pub(crate) fn reader_in_hand_for_tests(&self) -> Option<String> {
        self.reader
            .borrow()
            .in_hand()
            .map(|name| name.as_str().to_owned())
    }
}

/// What a list sends its application, for [`ListState::update`].
#[derive(Clone, Debug, PartialEq)]
pub struct ListAction(pub(crate) Said);

/// What a list has to say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Said {
    /// These groups are being read now. It is sent when they change, and when a
    /// list that has rows ([`Group::rows`]) needs some built that are
    /// not: the view that follows every message has them.
    InView(Arc<[Name]>),
    /// Tab was pressed in a list that has rows, or Shift+Tab where it is not
    /// `forward`, and no item that comes next has a control: the focus goes on to
    /// what is beside the list.
    TabGoesOn { forward: bool },
}

/// What a part is in a list. It is kept in the part's note, and read where the
/// part is rendered in a view (`layout::listed`). The list's scroller is none
/// of these: it is said to be a list's by [`ScrolledList`].
#[derive(Clone)]
pub(crate) enum InList {
    /// A column of the list, with the least width it is said to have
    /// ([`ColumnWidth::between`]). None where that is its items' to say.
    Column { least: Option<Extent<Wide>> },
    /// The group of this id.
    Group(Name),
    /// A column of the group's rows in one of their shared arrangements.
    Together,
    /// The group's one heading, in its normal place in the plan.
    Heading(Heading),
    /// An item, and its number in the whole list.
    Item(ItemOf, usize),
    /// Items that are not built.
    LeftOut(LeftOut),
}

/// Only the scroller knows the displacement. Its placing widget reads
/// that same value for every way of reaching the heading.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Heading {
    Plain,
    Folded,
    Sticky(Rc<std::cell::Cell<f32>>),
}

impl Heading {
    pub(crate) fn shift(&self) -> f32 {
        match self {
            Self::Sticky(offset) => offset.get(),
            Self::Plain | Self::Folded => 0.0,
        }
    }
}

/// Which item of which list a part is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ItemOf {
    pub(crate) list: u64,
    pub(crate) key: Name,
}

impl ItemOf {
    /// The item of this key in the list that keeps `state`.
    #[cfg(test)]
    pub(crate) fn for_test(state: &ListState, key: Name) -> Self {
        Self {
            list: state.number,
            key,
        }
    }

    /// What the item keeps its state under. The key's length stands before it,
    /// so that nothing that follows can be read as a part of the key.
    pub(crate) fn kept_under(&self) -> String {
        let key = self.key.as_str();
        format!("{}/{}:{key}", kept_under(self.list), key.len())
    }
}

/// What the scroller of the list of this number keeps its state under, and the
/// first part of what its items do. A view's key begins with another word
/// (`layout::Root`).
fn kept_under(list: u64) -> String {
    format!("list-{list:016x}")
}

/// The items of a list, as its widget hands them to every operation: what is known by a key
/// that begins with an item's (`ItemOf::kept_under`) can be there and not built
pub(crate) struct ItemsOf {
    list: u64,
    items: Rc<Items>,
    reader: Rc<RefCell<Reader>>,
}

impl ItemsOf {
    /// Whether what is known by `key` is in an item that the list shows, built or not
    pub(crate) fn show(&self, key: &str) -> bool {
        self.item_round(key).is_some()
    }

    /// The item that the list shows, built or not, which what is known by `key` is in
    pub(crate) fn item_round(&self, key: &str) -> Option<&Name> {
        let item = key
            .strip_prefix(&kept_under(self.list))?
            .strip_prefix('/')?;
        let (length, rest) = item.split_once(':')?;
        let item = rest.get(..length.parse().ok()?)?;
        self.item(&item.to_owned().into())
    }

    /// The item of this key, where it is among those that the list shows, built or not
    pub(crate) fn item(&self, key: &Name) -> Option<&Name> {
        let number = self.items.number(key)?;
        let key = self.items.key(number)?;
        self.items.is_shown(number).then_some(key)
    }

    /// The next layout of the list brings this item just into view
    pub(crate) fn reveal(&self, key: &Name) {
        let jump = Jump::Item(key.clone(), Reveal::Nearest);
        self.reader.borrow_mut().go_to(jump);
    }
}

/// A list as its scroller knows it.
pub(crate) struct ScrolledList<'a, Message> {
    pub(crate) number: u64,
    pub(crate) scroller: cosmic::widget::Id,
    pub(crate) reader: Rc<RefCell<Reader>>,
    /// The groups in view that the application was told last.
    pub(crate) told: Arc<[Name]>,
    /// Every item, hidden or not, in their order.
    pub(crate) items: Rc<Items>,
    /// The id of every group, hidden or not, in their order.
    pub(crate) groups: Rc<[Name]>,
    /// The group its second column was said to begin at.
    pub(crate) second: Option<Name>,
    /// Whether one of its groups was given rows ([`Group::rows`]).
    pub(crate) has_rows: bool,
    /// Whether the rows are built wherever the reader is ([`NewList::whole`]).
    pub(crate) is_whole: bool,
    /// How many items it was given that are no rows ([`Group::items`]).
    pub(crate) given_whole: usize,
    /// Whether the list is one Tab stop over its rows ([`NewList::one_stop`]).
    pub(crate) one_stop: bool,
    pub(crate) send: Rc<dyn Fn(ListAction) -> Message + 'a>,
}

impl<Message> Clone for ScrolledList<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            number: self.number,
            scroller: self.scroller.clone(),
            reader: self.reader.clone(),
            told: self.told.clone(),
            items: self.items.clone(),
            groups: self.groups.clone(),
            second: self.second.clone(),
            has_rows: self.has_rows,
            is_whole: self.is_whole,
            given_whole: self.given_whole,
            one_stop: self.one_stop,
            send: self.send.clone(),
        }
    }
}

impl<'a, Message> ScrolledList<'a, Message> {
    /// A list of nothing yet, that keeps its place in `state` and sends its
    /// [`ListAction`]s as `send` makes them.
    pub(crate) fn new(state: &ListState, send: impl Fn(ListAction) -> Message + 'a) -> Self {
        Self {
            number: state.number,
            scroller: state.scroller.clone(),
            reader: state.reader.clone(),
            told: state.groups_in_view.clone(),
            items: Rc::default(),
            groups: Rc::default(),
            second: None,
            has_rows: false,
            is_whole: false,
            given_whole: 0,
            one_stop: false,
            send: Rc::new(send),
        }
    }
}

impl<Message> ScrolledList<'_, Message> {
    /// Whether only the rows near what is seen are built, and others are left out.
    pub(crate) fn leaves_out(&self) -> bool {
        self.has_rows && !self.is_whole
    }

    /// Which list it is.
    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    /// Its items, for an operation
    pub(crate) fn items_of(&self) -> ItemsOf {
        ItemsOf {
            list: self.number,
            items: self.items.clone(),
            reader: self.reader.clone(),
        }
    }

    /// What the scroller keeps how far it is scrolled under.
    pub(crate) fn kept_under(&self) -> String {
        kept_under(self.number)
    }

    /// The id of the toolkit's scrollable that scrolls it.
    pub(crate) fn scroller(&self) -> cosmic::widget::Id {
        self.scroller.clone()
    }

    /// The message that says these groups are in view now.
    pub(crate) fn groups_in_view(&self, groups: Arc<[Name]>) -> Message {
        (self.send)(ListAction(Said::InView(groups)))
    }

    /// The message that says Tab goes on out of the list.
    pub(crate) fn tab_goes_on(&self, forward: bool) -> Message {
        (self.send)(ListAction(Said::TabGoesOn { forward }))
    }
}

/// A run of items of one group that are not built, with none that is between
/// them: they are one part that draws nothing and is as long as they are taken
/// to be, the gaps between them included. The gap before the run and that after
/// it are the column's, as they are of any part.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LeftOut {
    /// Their numbers in the whole list. A hidden one among them has no length.
    pub(crate) items: Range<usize>,
    /// The gap between two of them.
    pub(crate) gap: f32,
    pub(crate) length: f32,
}

impl LeftOut {
    /// These of `items`, in a column with this `gap`. None where none is shown.
    pub(crate) fn of(items: &Items, run: Range<usize>, gap: f32) -> Option<Self> {
        let of = items.length_of(run.clone(), gap);
        (of.shown > 0).then_some(Self {
            items: run,
            gap,
            length: of.length,
        })
    }
}
