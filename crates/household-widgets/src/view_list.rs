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
//!   stage is shown, and when items come and go. Where that item itself moves to
//!   another place in the list, the reader stays with those round it.
//! - **An item keeps what is in it**, by its key: the text being typed, how far
//!   a strip is scrolled. It does so in every arrangement of the list, in
//!   whichever column and group it stands.
//! - **An application goes to an item or to a group by its key**
//!   ([`ListState::reveal`]), and is told which group is being read
//!   ([`ListState::groups_in_view`]).
//!
//! ```
//! use cosmic::iced::Task;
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
//!                 .items_where(
//!                     &wood.trees,
//!                     |tree| **tree,
//!                     // Whether it is shown now.
//!                     |tree| tree.contains(&self.filter),
//!                     |tree| Label::new(*tree),
//!                 )
//!         }));
//!         let column = ColumnWidth::between(measures::LABEL, measures::LABEL);
//!         stages(
//!             [trees.in_two_columns("harbour", column).named("trees")],
//!             trees.in_one_column(column).named("trees"),
//!         )
//!     }
//!
//!     fn update(&mut self, message: Message) -> Task<Message> {
//!         match message {
//!             Message::Trees(action) => return self.trees.update(action),
//!             Message::Find(tree) => self.trees.reveal(tree, Reveal::Start),
//!         }
//!         Task::none()
//!     }
//! }
//! ```
//!
//! # Hidden items
//!
//! An item that a filter hides is given all the same, and said to be hidden
//! ([`Group::items_where`]), and so is a
//! group with nothing to show, which is then hidden whole. The list knows
//! where such an item stands among the others, so the reader's place is kept
//! while it is hidden: the next item shown stands for it.
//!
//! # Long lists
//!
//! A group that can have hundreds of items is given its **rows**
//! ([`Group::rows`]) and not its items. The list makes the parts of the rows near
//! what is seen, and of no others. Nothing else that is written changes, and
//! nothing that is said above.
//!
//! ```
//! # use household_widgets::view::{ColumnWidth, Group, Kind, Label, ListAction, ListState,
//! #     Rows, Scroller, High, list, measures};
//! # #[derive(Clone)]
//! # enum Message { Harbours(ListAction) }
//! struct App {
//!     harbours: ListState,
//!     /// Kept by the application, and changed where its data changes.
//!     names: imbl::Vector<String>,
//!     filter: String,
//! }
//!
//! impl App {
//!     fn view(&self) -> Scroller<'_, Message, High> {
//!         let found = Rows::of(&self.names, |name| name.clone())
//!             .shown_by(&self.filter, |filter, name| name.contains(filter));
//!         let all = Group::new(Kind::RowList, "harbours")
//!             .rows(found, |name| Label::new(name.as_str()));
//!         list(&self.harbours, Message::Harbours)
//!             .groups([all])
//!             .in_one_column(ColumnWidth::between(measures::LABEL, measures::LABEL))
//!     }
//! }
//! ```
//!
//! **What a view costs.** The rows are in an `imbl::Vector`, of which two that are
//! nearly the same share what is the same. The list compares the one of this view
//! with that of the view before, and asks for keys, and for what is shown, only where
//! they differ. The application raises no number and says nothing of what it changed. It
//! promises one thing: a row that changes is put into the vector again, and is not
//! changed inside itself ([`Rows::of`] has this in full). A vector that is made anew each time is right
//! too, and every row of it is asked again.
//!
//! A group's heading is built wherever the reader is, so a view costs something for
//! each group. Rows in a few long groups are cheap however many there are. Hundreds of
//! short groups are not.
//!
//! **Which of the two.** `rows` for what can become long, and `items` for what is made
//! in the view and stays short: a page of settings, the entries of a panel. More than
//! 150 items in a list is a mistake ([`Mistake::TooManyItems`](super::Mistake::TooManyItems)).
//! One list can have groups of both kinds.
//!
//! In a list that has rows:
//!
//! - **An item starts afresh when it comes back into view**, unless it has the
//!   focus, for which it is built wherever it is. What has to outlast that (what
//!   is open, text half written) is the application's to keep.
//! - **A screen reader is told how many items are shown, and of each that is built
//!   which it is**, counted over the whole list. Where it reads on item by item it ends
//!   at the last that is built, unless it moves the focus or scrolls.
//! - **The list asks for a view as the reader scrolls**, with a [`ListAction`].
//! - **Tab goes to the next control also where that is in an item far away**, and
//!   leaves the list where no item that comes next has one. The list may have to
//!   build items to know that, and then moves the focus with the task that
//!   [`ListState::update`] gives.
//! - **There is one column** ([`Mistake::RowsInTwoColumns`](super::Mistake::RowsInTwoColumns)).
//! - **Something in every group has to grow in width** ([`IntoPart::grows`]), as
//!   every text and every setting's row does. A card is as wide as its column
//!   because of what grows in it. One in which nothing grows is as wide as the
//!   widest item in it, and whether that one is built changes with scrolling.
//! - **Its column says its least width** ([`ColumnWidth::between`]). That of
//!   [`ColumnWidth::up_to`] is what the items that are built can come down to, so in
//!   a room narrower than that of the widest item it can change with scrolling.
//! - **What is wrong in a row that is not built is not found.** So a test that
//!   asks for a list's mistakes has it built whole ([`NewList::whole`]).
//! - **The list keeps the vector of the last view**, and with it the rows in it. An
//!   application that lets go of the rows to have the memory back lets go of the
//!   [`ListState`] too.
//!
//! # Widths
//!
//! How wide a column may become is said by the view ([`ColumnWidth`]) and not by
//! the items in it. So a search that hides the widest item changes neither a
//! column's width nor the view's stage. A column whose groups are all hidden
//! keeps its room for the same reason; one that was given no group is not
//! there.

use super::part::{in_list, item};
use super::{Extent, column, row_top_aligned, scroller};
use super::{
    High, IntoPart, Kind, Leaf, Level, LogicalPixels, Measure, Name, Part, Scroller, Value, Wide,
    Width,
};
use cosmic::Element;
use cosmic::iced::Task;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[path = "view_list_blocks.rs"]
mod blocks;
pub(crate) use blocks::Items;
pub use blocks::Rows;
use blocks::{Block, KeptOf};
#[path = "view_list_place.rs"]
mod place;
use place::Jump;
pub use place::Reveal;
pub(crate) use place::{Boxes, Reader};
#[path = "view_list_window.rs"]
mod window;
use window::Built;
pub(crate) use window::{Controls, Stop};

/// The next number to give a list ([`ListState::new`]).
static NEXT_LIST: AtomicU64 = AtomicU64::new(0);

/// What a list keeps while it is shown, and while it is not. An application
/// keeps one for each list, gives it to [`list`] in its view and to nothing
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
}

/// What a list sends its application, for [`ListState::update`].
#[derive(Clone, Debug, PartialEq)]
pub struct ListAction(pub(super) Said);

/// What a list has to say.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Said {
    /// These groups are being read now. It is sent when they change, and when a
    /// list that has rows ([`Group::rows`]) needs some built that are
    /// not: the view that follows every message has them.
    InView(Arc<[Name]>),
    /// Tab was pressed in a list that has rows, or Shift+Tab where it is not
    /// `forward`, and no item that comes next has a control: the focus goes on to
    /// what is beside the list.
    TabGoesOn { forward: bool },
}

/// A list that was given no groups yet ([`list`]).
pub struct NewList<'a, Message> {
    list: ScrolledList<'a, Message>,
}

/// A list being written: its groups, to be arranged by
/// [`List::in_one_column`], [`List::in_two_columns`] and [`List::in_a_page`].
/// A view that has several arrangements, one in each of its stages, asks one
/// list for them all: every item's part is made once, and each arrangement has
/// a copy of it.
pub struct List<'a, Message> {
    list: ScrolledList<'a, Message>,
    /// Each group's part, or none where nothing in it is shown.
    parts: Vec<Option<Part<'a, Message>>>,
}

/// A list of nothing yet, that keeps its place in `state` and sends its
/// [`ListAction`]s as `send` makes them.
pub fn list<'a, Message: 'a>(
    state: &ListState,
    send: impl Fn(ListAction) -> Message + 'a,
) -> NewList<'a, Message> {
    NewList {
        list: ScrolledList {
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
            send: Rc::new(send),
        },
    }
}

impl<'a, Message: 'a> NewList<'a, Message> {
    /// The list with every one of its rows built, wherever the reader is. It is for a
    /// test that asks what is wrong in a view ([`View::problems`](super::View::problems)):
    /// a mistake in a row is found where the row is built.
    pub fn whole(mut self) -> Self {
        self.list.is_whole = true;
        self
    }

    /// This list, of these groups in this order. An item's key is given once
    /// in the whole list, and a group's id once
    /// ([`Mistake::KeyGivenTwice`](super::Mistake::KeyGivenTwice)).
    pub fn groups(self, groups: impl IntoIterator<Item = Group<'a, Message>>) -> List<'a, Message> {
        let mut list = self.list;
        let groups: Vec<_> = groups.into_iter().collect();
        list.groups = groups.iter().map(|group| group.id.clone()).collect();
        // The application's code says what the keys are and what is shown, and makes
        // the items' parts: with nothing of the reader borrowed.
        let (before, mut kept) = {
            let mut reader = list.reader.borrow_mut();
            (reader.latest.clone(), std::mem::take(&mut reader.kept))
        };
        let mut now = HashMap::new();
        let given = groups.iter().map(|group| {
            let (blocks, keeps) = group.blocks(kept.remove(&group.id).unwrap_or_default());
            now.insert(group.id.clone(), keeps);
            (group.id.clone(), blocks)
        });
        let given = given.collect();
        // Those that are built wherever the reader is.
        let mut always = Vec::new();
        let mut at = 0;
        for given in groups.iter().flat_map(|group| &group.items) {
            let its = at..at + given.len();
            at = its.end;
            match given {
                Given::Rows(_) => list.has_rows = true,
                Given::Whole(items) => {
                    list.given_whole += items.len();
                    always.push(its);
                }
            }
        }
        let items = Rc::new(Items::after(&before, given));
        let mut reader = list.reader.borrow_mut();
        (reader.latest, reader.kept) = (items.clone(), now);
        let every = 0..items.len();
        let built = if list.leaves_out() {
            reader.choose(&items, always)
        } else {
            Built::of(vec![every])
        };
        drop(reader);
        list.items = items;
        let mut from = 0;
        let parts = groups.into_iter().map(|group| {
            let its = from..from + group.items.iter().map(Given::len).sum::<usize>();
            from = its.end;
            group.into_part(&list, its, &built)
        });
        let parts = parts.collect();
        List { list, parts }
    }
}

impl<'a, Message: 'a> List<'a, Message> {
    /// The list in one column, in a scroller. The scroller is a part like any
    /// other: it takes the height it is given, from one line up unless the
    /// view says ([`Scroller::ranges_from`]).
    pub fn in_one_column(&self, width: ColumnWidth) -> Scroller<'a, Message, High> {
        self.in_a_page(width, |columns| columns)
    }

    /// The list, its columns as `columns` says, in the part that `page` makes
    /// round them, all of it in the list's scroller. It is for what scrolls
    /// with the list and is no item of it: a line under the columns, or a whole
    /// page, in a room too low for the list to have a scroller of its own. The
    /// reader's place is kept in it as in the other arrangements.
    ///
    /// ```
    /// use household_widgets::view::{
    ///     ColumnWidth, High, IntoPart, Kind, Label, List, Scroller, column, measures,
    /// };
    ///
    /// fn whole<'a, Message: 'a>(list: &List<'a, Message>) -> Scroller<'a, Message, High> {
    ///     list.in_a_page(ColumnWidth::up_to(measures::LABEL), |columns| {
    ///         column(Kind::Page, [Label::new("Trees").named("title"), columns])
    ///     })
    /// }
    /// ```
    ///
    /// A page that leaves the columns out is a mistake
    /// ([`Mistake::ListNotInItsPage`](super::Mistake::ListNotInItsPage)).
    pub fn in_a_page(
        &self,
        columns: impl Into<Columns>,
        page: impl FnOnce(Part<'a, Message>) -> Part<'a, Message>,
    ) -> Scroller<'a, Message, High> {
        let Columns { second, width } = columns.into();
        let begins = |second: &Name| self.list.groups.iter().position(|id| id == second);
        // What is built is chosen down one column.
        let two = second.as_ref().filter(|_| !self.list.has_rows);
        let at = two.and_then(begins);
        let (first, rest) = self.parts.split_at(at.unwrap_or(self.parts.len()));
        let list = ScrolledList {
            second,
            ..self.list.clone()
        };
        scroller(page(self.columns([first, rest], width))).of_list(list)
    }

    /// The list in two columns beside one another, in a scroller. The second
    /// begins at the group `second`: the order is the same as in one column,
    /// down the first and then down the second. A list that was given no such
    /// group, or has it first, has one column, which is a mistake
    /// ([`Mistake::SecondColumnAtNoGroup`](super::Mistake::SecondColumnAtNoGroup)).
    /// So has one with rows ([`Group::rows`]), which is a mistake too
    /// ([`Mistake::RowsInTwoColumns`](super::Mistake::RowsInTwoColumns)).
    pub fn in_two_columns(
        &self,
        second: impl Into<Name>,
        width: ColumnWidth,
    ) -> Scroller<'a, Message, High> {
        self.in_a_page(width.in_two(second), |columns| columns)
    }

    /// These groups in their columns: one that is given no group is not there.
    fn columns(
        &self,
        columns: [&[Option<Part<'a, Message>>]; 2],
        width: ColumnWidth,
    ) -> Part<'a, Message> {
        let columns = columns
            .into_iter()
            .filter(|groups| !groups.is_empty())
            .enumerate()
            .map(|(at, groups)| {
                let mut shown: Vec<_> = groups.iter().flatten().cloned().collect();
                if shown.is_empty() {
                    shown.push(Nothing.into());
                }
                let part = width.of(column(Kind::GroupSeparate, shown));
                let least = width.least;
                in_list(
                    part.named(format!("column-{}", at + 1)),
                    InList::Column { least },
                )
            });
        row_top_aligned(Kind::GroupSeparate, columns).named("columns")
    }
}

/// Items one under another, with a heading over them where they have one. It
/// is known by its id, which is also its part's name.
pub struct Group<'a, Message> {
    kind: Kind,
    id: Name,
    heading: Option<Part<'a, Message>>,
    frame: Option<(Kind, Name)>,
    highlighted: Option<Name>,
    /// In the order they were given.
    items: Vec<Given<'a, Message>>,
}

/// Some of a group's items, as the group was given them.
enum Given<'a, Message> {
    /// Each with its key, and its part or none while it is hidden.
    Whole(Vec<(Name, Option<Part<'a, Message>>)>),
    /// Rows, whose parts are made where they are built.
    Rows(Box<dyn MakesRows<'a, Message> + 'a>),
}

impl<Message> Given<'_, Message> {
    fn len(&self) -> usize {
        match self {
            Self::Whole(items) => items.len(),
            Self::Rows(rows) => rows.len(),
        }
    }

    /// The blocks of these items, and what to keep of them for the next view, where
    /// `before` was kept in the last.
    fn blocks(&self, before: Option<KeptOf>) -> (Vec<Block>, KeptOf) {
        let items = match self {
            Self::Whole(items) => items,
            Self::Rows(rows) => return rows.blocks(before),
        };
        let before = before.and_then(|before| before.downcast::<Block>().ok());
        let keys = items.iter().map(|(key, _)| key.clone()).collect();
        let shown = items.iter().map(|(_, part)| part.is_some());
        let block = Block::new(keys, shown, before.as_deref());
        (vec![block.clone()], Box::new(block))
    }
}

/// The rows of a group with what makes a row's part, whatever their type is.
trait MakesRows<'a, Message> {
    fn len(&self) -> usize;
    /// What [`Given::blocks`] says of them.
    fn blocks(&self, before: Option<KeptOf>) -> (Vec<Block>, KeptOf);
    /// The part of the row of this number.
    fn part(&self, number: usize) -> Option<Part<'a, Message>>;
}

struct RowParts<'a, T, K, W, F> {
    rows: Rows<'a, T, K, W>,
    part: F,
}

impl<'a, Message, T, K, W, F> MakesRows<'a, Message> for RowParts<'a, T, K, W, F>
where
    T: Clone + 'static,
    K: Into<Name> + 'static,
    W: Clone + PartialEq + 'static,
    F: Fn(&'a T) -> Part<'a, Message>,
{
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn blocks(&self, before: Option<KeptOf>) -> (Vec<Block>, KeptOf) {
        self.rows.compare(before)
    }

    fn part(&self, number: usize) -> Option<Part<'a, Message>> {
        self.rows.get(number).map(&self.part)
    }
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
            highlighted: None,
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

    /// With the item named `name` highlighted by the frame of the items, or
    /// none ([`framed`](Self::framed), in a kind that paints a surface). An item
    /// is named by its key unless its part has a name. A name that no item has
    /// highlights nothing.
    pub fn highlighted(mut self, name: Option<Name>) -> Self {
        self.highlighted = name;
        self
    }

    /// With an item for each of `values`: its `key`, and the `part` that shows
    /// it. Said again, the items go after those there are.
    ///
    /// An item is as wide as its column. Its part's name is the one it was
    /// given, or else the key. The key is what the item keeps its state by,
    /// so it is made from the thing (a setting's id) and not from its place.
    ///
    /// Every item is built, so this is for a group that stays short. One that can
    /// become long is given its [`rows`](Self::rows).
    pub fn items<T: 'a, K: Into<Name>, P: Into<Part<'a, Message>>>(
        self,
        values: impl IntoIterator<Item = T>,
        key: impl Fn(&T) -> K,
        part: impl Fn(T) -> P + 'a,
    ) -> Self {
        self.items_where(values, key, |_| true, part)
    }

    /// [`items`](Self::items), of which those are shown that `shown` says and the
    /// others are hidden. A filter hides an item so, and does not leave it out:
    /// the list then knows where it stands among the others.
    pub fn items_where<T: 'a, K: Into<Name>, P: Into<Part<'a, Message>>>(
        mut self,
        values: impl IntoIterator<Item = T>,
        key: impl Fn(&T) -> K,
        shown: impl Fn(&T) -> bool,
        part: impl Fn(T) -> P + 'a,
    ) -> Self {
        let given = values.into_iter().map(|value| {
            let key = key(&value).into();
            (key, shown(&value).then(|| part(value).into()))
        });
        self.items.push(Given::Whole(given.collect()));
        self
    }

    /// With a row for each thing in a vector that the application keeps: the `part`
    /// that shows it. It is for a group that can become long: only the rows near what
    /// is seen are built, and a view asks only for what changed (the module's "Long
    /// lists"). [`Rows`] says what a row's key is and which rows are shown.
    ///
    /// `part` can use all that the view can, and is called again for every row that is
    /// built, in every view. So whatever a row shows is as it is now.
    pub fn rows<T, K, W, P>(
        mut self,
        rows: Rows<'a, T, K, W>,
        part: impl Fn(&'a T) -> P + 'a,
    ) -> Self
    where
        T: Clone + 'static,
        K: Into<Name> + 'static,
        W: Clone + PartialEq + 'static,
        P: Into<Part<'a, Message>>,
    {
        let part = move |row: &'a T| part(row).into();
        self.items
            .push(Given::Rows(Box::new(RowParts { rows, part })));
        self
    }

    /// The blocks of its items, and what to keep of them for the next view, where
    /// `before` was kept in the last.
    fn blocks(&self, before: Vec<KeptOf>) -> (Vec<Block>, Vec<KeptOf>) {
        let before = before
            .into_iter()
            .map(Some)
            .chain(std::iter::repeat_with(|| None));
        let given = self.items.iter().zip(before);
        let (blocks, kept): (Vec<_>, _) = given.map(|(given, before)| given.blocks(before)).unzip();
        (blocks.concat(), kept)
    }

    /// The part of the item of this number among the group's. None where it is hidden,
    /// or was asked for before.
    fn take(&mut self, number: usize) -> Option<Part<'a, Message>> {
        let mut at = number;
        for given in &mut self.items {
            if at < given.len() {
                return match given {
                    Given::Whole(items) => items.get_mut(at)?.1.take(),
                    Given::Rows(rows) => rows.part(at),
                };
            }
            at -= given.len();
        }
        None
    }

    /// The group's part in `list`, whose items `its` are this group's, or none
    /// where it shows no item. Those that are `built` are parts, and each run of
    /// others between them is one empty part ([`LeftOut`]).
    fn into_part(
        mut self,
        list: &ScrolledList<'a, Message>,
        its: Range<usize>,
        built: &Built,
    ) -> Option<Part<'a, Message>> {
        list.items.first_shown(its.clone())?;
        let gap = self.holds_the_items().gap();
        let mut parts = Vec::new();
        for (run, is_built) in built.cut(its.clone()) {
            if !is_built {
                parts.extend(LeftOut::of(&list.items, run, gap).map(LeftOut::into_part));
                continue;
            }
            for number in run.filter(|number| list.items.is_shown(*number)) {
                let key = list.items.key(number).cloned();
                let Some((key, part)) = key.zip(self.take(number - its.start)) else {
                    continue;
                };
                let item = ItemOf {
                    list: list.number,
                    key,
                };
                parts.push(in_list(part.grows(), InList::Item(item, number)));
            }
        }
        let id = self.id.clone();
        Some(in_list(self.arranged(parts), InList::Group(id)))
    }

    /// The kind of the column its items are in.
    fn holds_the_items(&self) -> Kind {
        self.frame.as_ref().map_or(self.kind, |(kind, _)| *kind)
    }

    /// The group as a part by itself, in no list: a panel's. Each item keeps
    /// what is in it by its key, among the others of the group. A group that
    /// shows no item is its heading alone.
    pub(crate) fn alone(mut self) -> Part<'a, Message> {
        let (blocks, _) = self.blocks(Vec::new());
        let all = Items::after(&Items::default(), vec![(self.id.clone(), blocks)]);
        let shown = (0..all.len()).filter(|number| all.is_shown(*number));
        let made = shown.filter_map(|number| {
            let part = self.take(number)?.grows();
            Some(item(part, all.key(number)?.clone()))
        });
        let items = made.collect();
        self.arranged(items)
    }

    /// The heading, and under it `items`: those that are shown, each made an
    /// item.
    fn arranged(self, items: Vec<Part<'a, Message>>) -> Part<'a, Message> {
        let items = match self.frame {
            Some(_) if items.is_empty() => items,
            Some((kind, name)) => {
                let framed = column(kind, items).highlighting(self.highlighted);
                vec![framed.named(name)]
            }
            None => items,
        };
        column(self.kind, self.heading.into_iter().chain(items)).named(self.id)
    }
}

/// How a list's columns stand: one, or two beside one another. One is said by
/// its width alone ([`ColumnWidth`]).
#[derive(Clone, Debug)]
pub struct Columns {
    /// The group the second begins at, where there are two.
    second: Option<Name>,
    width: ColumnWidth,
}

impl From<ColumnWidth> for Columns {
    fn from(width: ColumnWidth) -> Self {
        Self {
            second: None,
            width,
        }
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
    /// can. So how narrow it may become changes as items are hidden and shown,
    /// and of two columns in a narrow room one can be the narrower.
    ///
    /// It is for the narrowest arrangements of a view: those after which none is
    /// narrower, the last and any that differ from it by height alone. In every
    /// room as wide as the widest item needs, hiding an item changes nothing
    /// there. In a narrower one the last arrangement is shown, scrolled
    /// sideways, and to hide the widest item can bring back one before it. An
    /// arrangement that gives way to a narrower one says its least width
    /// ([`ColumnWidth::between`]), or a search would change the stage.
    pub fn up_to(most: Measure) -> Self {
        Self { least: None, most }
    }

    /// Two columns, each of this width, of which the second begins at the group
    /// `second` ([`List::in_two_columns`]).
    pub fn in_two(self, second: impl Into<Name>) -> Columns {
        Columns {
            second: Some(second.into()),
            width: self,
        }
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
    length: f32,
}

impl LeftOut {
    /// These of `items`, in a column with this `gap`. None where none is shown.
    fn of(items: &Items, run: Range<usize>, gap: f32) -> Option<Self> {
        let of = items.length_of(run.clone(), gap);
        (of.shown > 0).then_some(Self {
            items: run,
            gap,
            length: of.length,
        })
    }

    fn into_part<'a, Message: 'a>(self) -> Part<'a, Message> {
        let empty = Empty {
            length: self.length.into(),
        };
        in_list(empty.into(), InList::LeftOut(self))
    }
}

/// A part that is so long, draws nothing and asks for no width.
#[derive(Clone, Copy, Debug, Value)]
struct Empty {
    length: LogicalPixels,
}

impl<'a, Message: 'a> Leaf<'a, Message> for Empty {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let space = cosmic::widget::Space::new();
        space.height(self.length.get()).into()
    }

    fn width(&self) -> Width {
        Width::Grows
    }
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
    /// An item, and its number in the whole list.
    Item(ItemOf, usize),
    /// Items that are not built.
    LeftOut(LeftOut),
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
    scroller: cosmic::widget::Id,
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
    is_whole: bool,
    /// How many items it was given that are no rows ([`Group::items`]).
    pub(crate) given_whole: usize,
    send: Rc<dyn Fn(ListAction) -> Message + 'a>,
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
            send: self.send.clone(),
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
