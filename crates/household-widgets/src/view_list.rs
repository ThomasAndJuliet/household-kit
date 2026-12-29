// SPDX-License-Identifier: GPL-3.0-only

//! A list: items in groups, in one column or in two, in one scroller.
//!
//! What a list gives is parts of a view like any other: a scroller, in it the
//! columns, in a column its groups, and in a group its heading and a column of
//! its items. Names, tips, menus and [`View::problems`](super::View::problems)
//! work in a list as they do anywhere, and the layout's engine
//! (`household-layout`) knows nothing of lists. What a list adds is that it
//! knows its items by their keys:
//!
//! - **The reader keeps their place.** The item at the top of the view stays
//!   there when the width changes, when two columns become one, when another
//!   stage is shown, and when items come and go.
//! - **An item keeps what is in it**, by its key: the text being typed, how far
//!   a strip is scrolled. It does so in every arrangement of the list, in
//!   whichever column and group it stands.
//! - **An application goes to an item or to a group by its key**
//!   ([`ListState::reveal`]), and is told which group is being read
//!   ([`ListState::groups_in_view`]).
//!
//! ```
//! use household_widgets::view::{
//!     ColumnWidth, Group, IntoPart, Kind, Label, ListAction, ListState, Reveal, View, list, measures,
//!     stages,
//! };
//!
//! struct Wood {
//!     name: &'static str,
//!     trees: Vec<&'static str>,
//! }
//!
//! struct App {
//!     trees: ListState,
//!     woods: Vec<Wood>,
//!     filter: String,
//! }
//!
//! #[derive(Clone)]
//! enum Message {
//!     Trees(ListAction),
//!     Find(&'static str),
//! }
//!
//! impl App {
//!     fn view(&self) -> View<'_, Message> {
//!         let trees = list(&self.trees, Message::Trees).groups(self.woods.iter().map(|wood| {
//!             Group::new(Kind::SettingsSection, wood.name)
//!                 .heading(Label::new(wood.name))
//!                 .framed(Kind::SettingsCard, "card")
//!                 .items(
//!                     &wood.trees,
//!                     |tree| **tree,
//!                     // An item that is not shown now is given as none.
//!                     |tree| tree.contains(&self.filter).then(|| Label::new(*tree).into_part()),
//!                 )
//!         }));
//!         let column = ColumnWidth::between(measures::LABEL, measures::LABEL);
//!         stages(
//!             [trees.in_two_columns("harbour", column).named("trees")],
//!             trees.in_one_column(column).named("trees"),
//!         )
//!     }
//!
//!     fn update(&mut self, message: Message) {
//!         match message {
//!             Message::Trees(action) => self.trees.update(action),
//!             Message::Find(tree) => self.trees.reveal(tree, Reveal::Start),
//!         }
//!     }
//! }
//! ```
//!
//! # Hidden items
//!
//! An item that a filter hides is given all the same, as `None`, and so is a
//! group with nothing to show, which is then hidden whole. The list knows
//! where such an item stands among the others, so the reader's place is kept
//! while it is hidden: the next item shown stands for it.
//!
//! # Widths
//!
//! How wide a column may become is said by the view ([`ColumnWidth`]) and not by
//! the items in it. So a search that hides the widest item changes neither a
//! column's width nor the view's stage. A column whose groups are all hidden
//! keeps its room for the same reason; one that was given no group is not
//! there.

use super::part::in_list;
use super::{Extent, column, row_top_aligned, scroller};
use super::{High, IntoPart, Kind, Leaf, Level, Measure, Name, Part, Scroller, Value, Wide, Width};
use cosmic::Element;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[path = "view_list_place.rs"]
mod place;
pub use place::Reveal;
use place::Target;
pub(crate) use place::{Boxes, Reader};

/// The next number to give a list ([`ListState::new`]).
static NEXT_LIST: AtomicU64 = AtomicU64::new(0);

/// What a list keeps while it is shown, and while it is not. An application
/// keeps one for each list, gives it to [`list`] in its view and to nothing
/// else, and passes on what the list sends ([`ListState::update`]).
///
/// It is also which list this is: what an item keeps is kept under it. So one
/// state is shown by one list at a time.
#[derive(Debug)]
pub struct ListState {
    number: u64,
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
        Self {
            number: NEXT_LIST.fetch_add(1, Ordering::Relaxed),
            reader: Rc::default(),
            groups_in_view: Arc::default(),
        }
    }

    /// Take in what the list sent.
    pub fn update(&mut self, action: ListAction) {
        self.groups_in_view = action.groups_in_view;
    }

    /// Bring the item of this key into view, in the next layout of the list.
    /// It may be asked before the list was ever shown. Where the list then has
    /// no such item, or has it hidden, nothing moves.
    pub fn reveal(&mut self, key: impl Into<Name>, reveal: Reveal) {
        self.go_to(Target::Item(key.into()), reveal);
    }

    /// Bring the group of this id to the top of the view with its heading, as
    /// [`ListState::reveal`] does an item.
    pub fn reveal_group(&mut self, id: impl Into<Name>) {
        self.go_to(Target::Group(id.into()), Reveal::Start);
    }

    fn go_to(&mut self, target: Target, reveal: Reveal) {
        self.reader.borrow_mut().go_to(target, reveal);
    }

    /// The ids of the groups being read, for a navigation to mark: in each
    /// column, the first group that reaches below the top of the view. Empty
    /// before the list was shown. When they change the list sends a
    /// [`ListAction`] with the frame that shows it, and these are the new ones
    /// once that is taken in ([`ListState::update`]).
    pub fn groups_in_view(&self) -> &[Name] {
        &self.groups_in_view
    }
}

/// What a list sends its application, for [`ListState::update`]: that other
/// groups are being read now.
#[derive(Clone, Debug, PartialEq)]
pub struct ListAction {
    groups_in_view: Arc<[Name]>,
}

/// A list being written: its groups, to be set in columns by
/// [`List::in_one_column`] and [`List::in_two_columns`]. A view that has both
/// arrangements, in two of its stages, asks one list for each: every item's
/// part is made once, and each arrangement has a copy of it.
pub struct List<'a, Message> {
    list: ScrolledList<'a, Message>,
    /// Each group's id, and its part, or none where nothing in it is shown.
    groups: Vec<(Name, Option<Part<'a, Message>>)>,
}

/// A list of nothing yet, that keeps its place in `state` and sends its
/// [`ListAction`]s as `send` makes them.
pub fn list<'a, Message: 'a>(
    state: &ListState,
    send: impl Fn(ListAction) -> Message + 'a,
) -> List<'a, Message> {
    List {
        list: ScrolledList {
            number: state.number,
            reader: state.reader.clone(),
            told: state.groups_in_view.clone(),
            keys: Rc::default(),
            send: Rc::new(send),
        },
        groups: Vec::new(),
    }
}

impl<'a, Message: 'a> List<'a, Message> {
    /// This list, of these groups in this order. An item's key is given once
    /// in the whole list, and a group's id once
    /// ([`Mistake::KeyGivenTwice`](super::Mistake::KeyGivenTwice)).
    pub fn groups(mut self, groups: impl IntoIterator<Item = Group<'a, Message>>) -> Self {
        let number = self.list.number;
        let mut keys = Vec::new();
        self.groups = groups
            .into_iter()
            .map(|group| {
                keys.extend(group.items.iter().map(|(key, _)| key.clone()));
                (group.id.clone(), group.into_part(number))
            })
            .collect();
        self.list.keys = keys.into();
        self
    }

    /// The list in one column, in a scroller. The scroller is a part like any
    /// other: it takes the height it is given, from one line up unless the
    /// view says ([`Scroller::ranges_from`]).
    pub fn in_one_column(&self, width: ColumnWidth) -> Scroller<'a, Message, High> {
        self.in_columns([self.groups.as_slice(), &[]], width)
    }

    /// The list in two columns of one width beside one another, in a
    /// scroller. The second begins at the group `second`: the order is the
    /// same as in one column, down the first and then down the second. A list
    /// that has no such group has one column.
    pub fn in_two_columns(
        &self,
        second: impl Into<Name>,
        width: ColumnWidth,
    ) -> Scroller<'a, Message, High> {
        let second = second.into();
        let at = self.groups.iter().position(|(id, _)| *id == second);
        let (first, second) = self.groups.split_at(at.unwrap_or(self.groups.len()));
        self.in_columns([first, second], width)
    }

    fn in_columns(
        &self,
        columns: [&[(Name, Option<Part<'a, Message>>)]; 2],
        width: ColumnWidth,
    ) -> Scroller<'a, Message, High> {
        let columns = columns
            .into_iter()
            .filter(|groups| !groups.is_empty())
            .enumerate()
            .map(|(at, groups)| {
                let parts = groups.iter().map(|(_, part)| part);
                let mut shown: Vec<_> = parts.flatten().cloned().collect();
                if shown.is_empty() {
                    shown.push(Nothing.into());
                }
                let part = width.of(column(Kind::GroupSeparate, shown));
                in_list(part.named(format!("column-{}", at + 1)), InList::Column)
            });
        let columns = row_top_aligned(Kind::GroupSeparate, columns).named("columns");
        scroller(columns).of_list(self.list.clone())
    }
}

/// Items one under another, with a heading over them where they have one. It
/// is known by its id, which is also its part's name.
pub struct Group<'a, Message> {
    kind: Kind,
    id: Name,
    heading: Option<Part<'a, Message>>,
    frame: Option<(Kind, Name)>,
    items: Vec<(Name, Option<Part<'a, Message>>)>,
}

impl<'a, Message: 'a> Group<'a, Message> {
    /// A group with nothing in it. `kind` decides the space between its
    /// heading and its items, and between the items unless they are framed.
    pub fn new(kind: Kind, id: impl Into<Name>) -> Self {
        Self {
            kind,
            id: id.into(),
            heading: None,
            frame: None,
            items: Vec::new(),
        }
    }

    /// With `heading` over the items.
    pub fn heading(mut self, heading: impl Into<Part<'a, Message>>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// With the items, and not the heading, in a column of this kind and
    /// name: a card.
    pub fn framed(mut self, kind: Kind, name: impl Into<Name>) -> Self {
        self.frame = Some((kind, name.into()));
        self
    }

    /// With an item for each of `values`: its `key`, and the `part` that shows
    /// it, or none while it is hidden. Said again, the items go after those
    /// there are.
    ///
    /// An item is as wide as its column. Its part's name is the one it was
    /// given, or else the key. The key is what the item keeps its state by,
    /// so it is made from the thing (a setting's id) and not from its place.
    pub fn items<T, K: Into<Name>, P: Into<Option<Part<'a, Message>>>>(
        mut self,
        values: impl IntoIterator<Item = T>,
        key: impl Fn(&T) -> K,
        part: impl Fn(T) -> P,
    ) -> Self {
        let made = values
            .into_iter()
            .map(|value| (key(&value).into(), part(value).into()));
        self.items.extend(made);
        self
    }

    /// The group's part in the list of this number, or none where it shows no
    /// item.
    fn into_part(self, list: u64) -> Option<Part<'a, Message>> {
        let items: Vec<_> = self
            .items
            .into_iter()
            .filter_map(|(key, part)| {
                Some(in_list(part?.grows(), InList::Item(ItemOf { list, key })))
            })
            .collect();
        if items.is_empty() {
            return None;
        }
        let items = match self.frame {
            Some((kind, name)) => vec![column(kind, items).named(name)],
            None => items,
        };
        let part = column(self.kind, self.heading.into_iter().chain(items));
        Some(in_list(part.named(self.id.clone()), InList::Group(self.id)))
    }
}

/// How wide a list's column is: as wide as the most it may be wherever there is
/// room, whatever is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnWidth {
    least: Option<Extent<Wide>>,
    most: Measure,
}

impl ColumnWidth {
    /// A column that can be as narrow as `least` and no wider than `most`.
    /// Every item must fit `least`, in the last of its arrangements
    /// ([`Mistake::WiderThanItsColumn`](super::Mistake::WiderThanItsColumn)).
    /// Two columns of this width are then as wide as one another in every room.
    pub fn between(least: impl Into<Extent<Wide>>, most: Measure) -> Self {
        Self {
            least: Some(least.into()),
            most,
        }
    }

    /// A column no wider than `most` that can be as narrow as the items in it
    /// can. It is for the arrangement that is shown where no other fits: here,
    /// and only here, hiding an item can change how narrow the column may
    /// become, and of two columns in a narrow room one can be the narrower.
    pub fn up_to(most: Measure) -> Self {
        Self { least: None, most }
    }

    /// `part` as wide as this says, in the middle of what is left.
    fn of<'a, Message: 'a>(self, part: Part<'a, Message>) -> Part<'a, Message> {
        let part = match self.least {
            Some(least) => part.shrinks_to(least),
            None => part,
        };
        part.grows().caps_at(self.most).prefers_its_cap().centred()
    }
}

/// What is in a column whose groups are all hidden: it draws nothing and has
/// no size. A column with no part in it would not be there, and this one keeps
/// its width.
#[derive(Clone, Copy, Debug, Value)]
struct Nothing;

impl<'a, Message: 'a> Leaf<'a, Message> for Nothing {
    fn view(&self, _: Level) -> Element<'a, Message> {
        cosmic::widget::Space::new().into()
    }

    fn width(&self) -> Width {
        Width::Grows
    }
}

/// What a part is in a list. It is kept in the part's note, and read where the
/// part is rendered in a view (`layout::listed`).
pub(crate) enum InList<'a, Message> {
    /// The list's scroller.
    Scroller(ScrolledList<'a, Message>),
    /// A column of the list.
    Column,
    /// The group of this id.
    Group(Name),
    /// An item.
    Item(ItemOf),
}

// Written by hand: a derived `Clone` would ask for `Message: Clone`.
impl<Message> Clone for InList<'_, Message> {
    fn clone(&self) -> Self {
        match self {
            Self::Scroller(list) => Self::Scroller(list.clone()),
            Self::Column => Self::Column,
            Self::Group(id) => Self::Group(id.clone()),
            Self::Item(item) => Self::Item(item.clone()),
        }
    }
}

/// Which item of which list a part is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ItemOf {
    list: u64,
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

/// A list as its scroller knows it.
pub(crate) struct ScrolledList<'a, Message> {
    number: u64,
    pub(crate) reader: Rc<RefCell<Reader>>,
    /// The groups in view that the application was told last.
    pub(crate) told: Arc<[Name]>,
    /// The keys of every item, hidden or not, in their order.
    pub(crate) keys: Rc<[Name]>,
    send: Rc<dyn Fn(ListAction) -> Message + 'a>,
}

impl<Message> Clone for ScrolledList<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            number: self.number,
            reader: self.reader.clone(),
            told: self.told.clone(),
            keys: self.keys.clone(),
            send: self.send.clone(),
        }
    }
}

impl<Message> ScrolledList<'_, Message> {
    /// Which list it is.
    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    /// What the scroller keeps how far it is scrolled under.
    pub(crate) fn kept_under(&self) -> String {
        kept_under(self.number)
    }

    /// The id of the toolkit's scrollable that scrolls it.
    pub(crate) fn scroller(&self) -> cosmic::widget::Id {
        cosmic::widget::Id::new(format!("{}:scroller", self.kept_under()))
    }

    /// The message that says these groups are in view now.
    pub(crate) fn groups_in_view(&self, groups: Arc<[Name]>) -> Message {
        (self.send)(ListAction {
            groups_in_view: groups,
        })
    }
}
