// SPDX-License-Identifier: GPL-3.0-only

//! A scrollable list of boxes, and its optional virtualisation.
//!
//! [`scroll_list`] declares one list along an [`Axis`]: some leading
//! children (a loading line, a "Load earlier" button), the items, and some
//! trailing children (a status line), each a gap after the child before
//! it. Along the main axis the list's extent grows with its content; across
//! it, its parent gives its size (a vertical list's width, a horizontal
//! list's height). The list owns the scrollable, its viewport and the
//! reader's place in it; the app supplies the items' keys and gaps, a child
//! for each item, and what each item holds, for an estimate of its extent
//! before it is laid out ([`Estimate`]).
//!
//! An ordinary list builds every item. A [`ScrollList::virtualised`] list
//! builds only the items that meet the viewport and a screen either side
//! of it; every other item is room of its known or estimated extent, so the
//! scrollable's content is as long as the whole list, and nothing but the
//! items near the view is laid out, diffed, drawn or sent events. Both are
//! the same contract: the same keys, children, reveal and reading position.
//!
//! The list keeps the reader's place across layouts: when items before the
//! view turn out larger or smaller than their estimates, rewrap at a new
//! cross size, or arrive, it moves the scroll offset by the difference, in the
//! same layout, so no frame shows the jump. Children are diffed by key, so
//! an item's widgets keep their state as the window slides.
//!
//! [`ListState`] is retained by the app for the list's logical lifetime
//! (a conversation, a panel's list), not the widget's, and it outlives
//! offscreen eviction and tab switches: several lists can share one widget
//! tree position, as tabs do, and each restores its own scroll position.
//! The app forwards [`ListAction`]s to [`ListState::apply`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;

use crate::forward::InChild;
use cosmic::iced::advanced::widget::operation::Scrollable;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::widget::scrollable::{
    self, AbsoluteOffset, Direction, RelativeOffset, Scrollbar, Viewport,
};
use cosmic::iced::{Event, Length, Padding, Point, Rectangle, Size, Task, Vector};
use cosmic::{Element, Renderer, Theme, widget};

#[path = "scroll_list_estimate.rs"]
mod estimate;
#[cfg_attr(
    not(test),
    expect(clippy::indexing_slicing, reason = "the list's redesign")
)]
#[path = "scroll_list_geometry.rs"]
mod geometry;

pub use estimate::{ContentSummary, Estimate, EstimateClass, MONO_SCALE, Segment, TextMetrics};
pub use geometry::{Counts, ItemSpec, Last, Place, mix};
use geometry::{Geometry, Which};

use crate::scroll::{SCROLLBAR_GAP, SCROLLBAR_WIDTH};

pub use crate::list_navigation::Axis;

/// The main axis's measure of sizes, offsets and points: along a vertical
/// list's height, a horizontal list's width
trait Along {
    fn main(self, size: Size) -> f32;
    fn cross(self, size: Size) -> f32;
    fn size(self, main: f32, cross: f32) -> Size;
    fn point(self, main: f32, cross: f32) -> Point;
    fn of(self, offset: Vector) -> f32;
    fn to(self, main: f32) -> AbsoluteOffset<Option<f32>>;
    fn by(self, main: f32) -> AbsoluteOffset;
    fn fraction(self, fraction: f32) -> RelativeOffset<Option<f32>>;
    fn end(self) -> scrollable::Position;
}

impl Along for Axis {
    fn main(self, size: Size) -> f32 {
        match self {
            Axis::Vertical => size.height,
            Axis::Horizontal => size.width,
        }
    }
    fn cross(self, size: Size) -> f32 {
        match self {
            Axis::Vertical => size.width,
            Axis::Horizontal => size.height,
        }
    }
    fn size(self, main: f32, cross: f32) -> Size {
        match self {
            Axis::Vertical => Size::new(cross, main),
            Axis::Horizontal => Size::new(main, cross),
        }
    }
    fn point(self, main: f32, cross: f32) -> Point {
        match self {
            Axis::Vertical => Point::new(cross, main),
            Axis::Horizontal => Point::new(main, cross),
        }
    }
    fn of(self, offset: Vector) -> f32 {
        match self {
            Axis::Vertical => offset.y,
            Axis::Horizontal => offset.x,
        }
    }
    fn to(self, main: f32) -> AbsoluteOffset<Option<f32>> {
        match self {
            Axis::Vertical => AbsoluteOffset {
                x: None,
                y: Some(main),
            },
            Axis::Horizontal => AbsoluteOffset {
                x: Some(main),
                y: None,
            },
        }
    }
    fn by(self, main: f32) -> AbsoluteOffset {
        match self {
            Axis::Vertical => AbsoluteOffset { x: 0.0, y: main },
            Axis::Horizontal => AbsoluteOffset { x: main, y: 0.0 },
        }
    }
    fn fraction(self, fraction: f32) -> RelativeOffset<Option<f32>> {
        match self {
            Axis::Vertical => RelativeOffset {
                x: None,
                y: Some(fraction),
            },
            Axis::Horizontal => RelativeOffset {
                x: Some(fraction),
                y: None,
            },
        }
    }
    fn end(self) -> scrollable::Position {
        match self {
            Axis::Vertical => RelativeOffset { x: 0.0, y: 1.0 }.into(),
            Axis::Horizontal => RelativeOffset { x: 1.0, y: 0.0 }.into(),
        }
    }
}

/// What a list reports, for [`ListState::apply`]
#[derive(Clone, Debug)]
pub enum ListAction {
    /// The view scrolled, by the user or by a layout
    Scrolled(Viewport),
    /// Tab or Shift+Tab from the list's target: the keyboard leaves the
    /// list, which is one stop in the window's Tab order
    Leave { forward: bool },
    /// An arrow key past the list's first target. The app may take the
    /// keyboard somewhere (a filter field above the list); the list stays
    PastStart,
    /// An arrow key past the list's last target
    PastEnd,
}

/// Where a revealed item is brought to
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reveal {
    /// Its start `margin` after the view's start, as a jump to it does
    Start { margin: f32 },
    /// Just into view, moving no more than needed, as keyboard
    /// navigation does; not at all if it is in view already
    Nearest,
}

impl Reveal {
    /// Where a view starts once it shows what goes from `start` to `end` in
    /// the content, if it starts at `view` now, is `page` long, and can start
    /// at `most` at the furthest
    pub(crate) fn view_start(self, start: f32, end: f32, view: f32, page: f32, most: f32) -> f32 {
        let wanted = match self {
            Self::Start { margin } => start - margin,
            Self::Nearest if start < view => start,
            Self::Nearest if end > view + page => end - page,
            Self::Nearest => view,
        };
        wanted.clamp(0.0, most)
    }
}

/// The retained state of one list: where its items are, how far it is
/// scrolled and whether it follows its end.
///
/// A list being shown borrows it, so while one is built and laid out the
/// application can read it, in the closures it gives the list and in its
/// items' widgets, and cannot change it: what changes it takes `&mut self`.
/// The list's side of that is to hold none of it borrowed while it calls
/// any of them. While it asks for the items' specs and estimates, the
/// state still answers for the items as they were at the build before: the
/// new ones are taken in together, once all are told
#[derive(Debug)]
pub struct ListState<K> {
    geometry: Rc<RefCell<Geometry<K>>>,
    id: Id,
    axis: Axis,
    /// Restored when the list's widget tree position is reused by another
    /// list, as tabs reuse theirs
    position: scrollable::Position,
    /// Where the scrollable last reported that the view starts
    reported: Option<f32>,
    page: f32,
    content: f32,
}

impl<K: Copy + Eq + Hash> Default for ListState<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Eq + Hash> ListState<K> {
    /// A vertical list at its start
    pub fn new() -> Self {
        Self {
            geometry: Rc::default(),
            id: Id::unique(),
            axis: Axis::Vertical,
            position: AbsoluteOffset::default().into(),
            reported: None,
            page: 0.0,
            content: 0.0,
        }
    }

    /// A list along `axis`, at its start
    pub fn along(axis: Axis) -> Self {
        Self {
            axis,
            ..Self::new()
        }
    }

    /// A vertical list that follows its end as items arrive, as a
    /// conversation does
    pub fn following_end() -> Self {
        let mut state = Self::new();
        state.geometry.borrow_mut().follow = true;
        state.position = state.axis.end();
        state
    }

    /// The list's main axis
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// The scrollable's id, for operations the list does not offer yet
    pub fn id(&self) -> &Id {
        &self.id
    }

    /// Bring the list's state up to date with what its scrollable reported.
    /// A deliberate scroll to the end follows it again: the list goes on
    /// following it at its next layout, so the task returned has nothing to
    /// pin
    pub fn apply<T: Send + 'static>(&mut self, action: ListAction) -> Task<T> {
        match action {
            ListAction::Scrolled(viewport) => self.scrolled(&viewport),
            ListAction::Leave { forward } => leave(self.id.clone(), forward),
            ListAction::PastStart | ListAction::PastEnd => Task::none(),
        }
    }

    fn scrolled<T: Send + 'static>(&mut self, viewport: &Viewport) -> Task<T> {
        let axis = self.axis;
        let bounds = axis.main(viewport.bounds().size());
        let content = axis.main(viewport.content_bounds().size());
        let offset = axis.of(Vector::new(
            viewport.absolute_offset().x,
            viewport.absolute_offset().y,
        ));
        // When the layout changes under the reader, who did not scroll, the
        // list has kept their place already, in the same layout
        let at_end = offset + bounds >= content - 0.5;
        // Only a vertical scrollable keeps a pin to its end as content grows
        let pinned = match axis {
            Axis::Vertical => viewport.is_pinned_to_end(),
            Axis::Horizontal => self.follows_end() && at_end,
        };
        let mut geometry = self.geometry.borrow_mut();
        if viewport.is_user_scroll() {
            geometry.jump = None;
        }
        // Only the user, or a move away from the end, decides whether the
        // list follows it: a layout that changed the content or the view
        // under an unchanged offset does not, as the next layout pins a
        // list that follows to its new end
        let unmoved = self
            .reported
            .is_some_and(|last| (last - offset).abs() < 0.5);
        geometry.follow = if pinned {
            true
        } else if viewport.is_user_scroll() {
            at_end
        } else if at_end || unmoved {
            geometry.follow
        } else {
            false
        };
        self.position = if geometry.follow {
            axis.end()
        } else {
            viewport.position()
        };
        self.page = bounds;
        self.content = content;
        self.reported = Some(offset);
        geometry.start = Some(offset);
        geometry.scrolling_up = false;
        geometry.scrolled(offset);
        Task::none()
    }

    /// Show the list from its start, not following its end, as a fresh view
    /// of earlier items does
    pub fn show_start(&mut self) {
        self.move_to(Some(0.0));
        self.position = AbsoluteOffset::default().into();
    }

    /// The scroll position restored when the list's widget is rebuilt
    pub fn position(&self) -> scrollable::Position {
        self.position
    }

    /// Whether the list follows its end as items arrive
    pub fn follows_end(&self) -> bool {
        self.geometry.borrow().follow
    }

    /// Stop following the end, as a deliberate move elsewhere does, keeping
    /// the view where it is
    pub fn stop_following(&mut self) {
        self.geometry.borrow_mut().follow = false;
    }

    /// Scroll so that the content's `offset` is at the view's start, as
    /// dragging a stand-in for the scrollbar does. Stops following the end
    pub fn scroll_to<T: Send + 'static>(&mut self, offset: f32) -> Task<T> {
        self.move_to(Some(offset.max(0.0)));
        scrollable::scroll_to(self.id.clone(), self.axis.to(offset.max(0.0)))
    }

    /// Scroll `fraction` of the way along, as a jump to somewhere the list
    /// cannot place by key (an item not loaded yet) does. Stops following
    /// the end
    pub fn scroll_to_fraction<T: Send + 'static>(&mut self, fraction: f32) -> Task<T> {
        self.move_to(None);
        scrollable::snap_to(
            self.id.clone(),
            self.axis.fraction(fraction.clamp(0.0, 1.0)),
        )
    }

    /// Follow the end again and go there
    pub fn follow_end<T: Send + 'static>(&mut self) -> Task<T> {
        let mut geometry = self.geometry.borrow_mut();
        geometry.jump = None;
        geometry.follow = true;
        drop(geometry);
        self.position = self.axis.end();
        scrollable::snap_to(self.id.clone(), self.axis.fraction(1.0))
    }

    /// Scroll by `pages` of the view, keeping a little of the last page in
    /// sight to read on from; forward to the end follows it again
    pub fn scroll_pages<T: Send + 'static>(&mut self, pages: f32) -> Task<T> {
        let mut geometry = self.geometry.borrow_mut();
        geometry.jump = None;
        if pages < 0.0 {
            geometry.follow = false;
        }
        drop(geometry);
        let page = if self.page > 0.0 {
            self.page * 0.9
        } else {
            400.0
        };
        let by = pages * page;
        let (start, content, view) = self.stands();
        if pages > 0.0 {
            // Decide against the live scrollable, including earlier queued
            // pages. Preserve a predicted arrival across content growth only
            // while the scrollable still stands at that predicted origin.
            return cosmic::iced::runtime::task::widget(PageToEnd {
                id: self.id.clone(),
                axis: self.axis,
                from: (start + by >= content - view - 0.5).then_some(start),
                by,
            });
        }
        scrollable::scroll_by(self.id.clone(), self.axis.by(by))
    }

    /// The application moves the view, to `start` if it knows where that is:
    /// a jump that waits is not made any more, nor the end followed
    fn move_to(&mut self, start: Option<f32>) {
        let mut geometry = self.geometry.borrow_mut();
        geometry.jump = None;
        geometry.follow = false;
        geometry.start = start.or(geometry.start);
    }

    /// Bring item `key` into view, built or not, and keep it there as the
    /// items around it are laid out and their extents corrected. A list
    /// that follows its end stops when that moves its view.
    ///
    /// `None` if the list was built and has no such item. `Some` says that
    /// the jump was taken, and promises this: if the list's next build has
    /// the item, that build's layout shows it, unless the view is moved some
    /// other way first. If that build has not got it, which a list not
    /// built yet cannot tell when asked, nothing moves and the jump is over.
    /// A list that is on no screen has its next build when it is shown again,
    /// and the jump waits for that. The task has nothing to do
    pub fn reveal<T: Send + 'static>(&mut self, key: K, reveal: Reveal) -> Option<Task<T>> {
        let mut geometry = self.geometry.borrow_mut();
        if geometry.built() {
            geometry.index_of(key)?;
        }
        geometry.reveal(Which::first(key), reveal);
        Some(Task::none())
    }

    /// Where the view's start stands, as last laid out or scrolled, or at
    /// the end; with a jump waiting to be made ([`Self::reveal`]), where
    /// that is expected to bring it
    pub fn view_start(&self) -> f32 {
        self.geometry.borrow().view_start(self.page_extent())
    }

    /// The view's extent, as last scrolled, or a likely one before then
    pub fn page_extent(&self) -> f32 {
        if self.page > 0.0 { self.page } else { 1000.0 }
    }

    /// The items a virtualised list builds: those meeting the view and a
    /// screen either side of it
    pub fn window(&self) -> Range<usize> {
        let geometry = self.geometry.borrow();
        let page = self.page_extent();
        geometry.window(geometry.view_start(page), page)
    }

    /// Whether item `index` meets the view, rather than only being near it
    pub fn on_screen(&self, index: usize) -> bool {
        let geometry = self.geometry.borrow();
        let Some(item) = geometry.item(index).filter(|item| item.shown) else {
            return false;
        };
        let view = geometry.view_start(self.page_extent());
        let at = geometry.lead + geometry.offset_of(index);
        at + item.extent >= view && at <= view + self.page_extent()
    }

    /// The reader's place, as last laid out or scrolled: what the list keeps
    /// where it is in the view. None while it follows its end, when it
    /// keeps none, and before its first layout
    pub fn place(&self) -> Option<Place<K>> {
        let geometry = self.geometry.borrow();
        geometry.last.filter(|_| !geometry.follow)?.place
    }

    /// The place at `offset` in the content
    pub fn place_at(&self, offset: f32) -> Option<Place<K>> {
        self.geometry.borrow().place_at(offset)
    }

    /// Where item `key`'s start, past its gap, is in the content
    pub fn start_of(&self, key: K) -> Option<f32> {
        self.geometry.borrow().start_of(key)
    }

    /// Item `key`'s index, among all the items synced
    pub fn index_of(&self, key: K) -> Option<usize> {
        self.geometry.borrow().index_of(key)
    }

    /// The keys the application gave to more than one item, in the items'
    /// order and each once: none when all is well, which is for an
    /// application's test to check.
    ///
    /// Such items are all shown, each with its own extent and its own
    /// widgets' state. What is asked for by the key is the first of them;
    /// and which is the first goes by their order alone, so where the first
    /// goes, or another comes before it, they take each other's state
    pub fn keys_given_twice(&self) -> Vec<K> {
        self.geometry.borrow().given_twice.clone()
    }

    /// The content's extent: its items' known and estimated extents and
    /// the room around them
    pub fn content_extent(&self) -> f32 {
        let geometry = self.geometry.borrow();
        if geometry.last.is_some() || self.content <= 0.0 {
            geometry.content_extent()
        } else {
            self.content
        }
    }

    /// The view as last laid out or scrolled: its start, its content's
    /// extent and its own
    pub fn stands(&self) -> (f32, f32, f32) {
        let geometry = self.geometry.borrow();
        match geometry.last {
            Some(last) => {
                let main = |(width, height): (f32, f32)| self.axis.main(Size::new(width, height));
                (last.offset, main(last.content), main(last.bounds))
            }
            None => (geometry.start.unwrap_or_default(), self.content, self.page),
        }
    }

    /// Item `key`'s content was laid out `extent` long elsewhere at the
    /// list's cross size (by a worker that shapes text): a better estimate
    /// until the list lays the item out itself
    pub fn content_extent_known(&mut self, key: K, extent: f32) {
        self.geometry.borrow_mut().content_extent_known(key, extent);
    }

    /// Forget every item, as when what the list shows is unloaded: what was
    /// laid out and learned of them, the place among them, the keyboard's
    /// target and the item with the focus, and a jump that waits. The list
    /// is then as one never built, until its next build. How far it is
    /// scrolled and whether it follows its end stay
    pub fn clear(&mut self) {
        self.geometry.borrow_mut().clear();
    }

    /// Whether any item takes room
    pub fn any_shown(&self) -> bool {
        self.geometry.borrow().total() > 0.0
    }

    /// The keys of the items laid out at the current cross size, for tests
    pub fn measured_keys(&self) -> Vec<K> {
        let geometry = self.geometry.borrow();
        (0..geometry.len())
            .filter_map(|i| geometry.item(i))
            .filter(|item| item.shown && item.is_laid_out())
            .map(|item| item.which.key)
            .collect()
    }

    /// What the list did, for tests and benchmarks
    pub fn counts(&self) -> Counts {
        self.geometry.borrow().counts
    }

    /// The keyboard's target: the item arrow keys move from. It is not a
    /// selection and activates nothing
    pub fn target(&self) -> Option<K> {
        self.geometry
            .borrow()
            .keyboard_target
            .map(|target| target.key)
    }

    /// Give the keyboard to the list's first (`first`) or last target, as
    /// moving down from a filter field above the list does: it is
    /// revealed, and takes the focus once it is built. `None` if the list
    /// has no item that can be a target, as one not built yet has not
    pub fn enter<T: Send + 'static>(&mut self, first: bool) -> Option<Task<T>> {
        let mut geometry = self.geometry.borrow_mut();
        let index = geometry.end(first)?;
        geometry.send_keyboard_to(index, false, false)?;
        Some(Task::none())
    }

    /// Make item `key` the keyboard's target and give it the focus, as a
    /// command that goes to an item does. `None` if the item is not there,
    /// as nothing is in a list not built yet, or cannot be a target
    pub fn target_key<T: Send + 'static>(&mut self, key: K) -> Option<Task<T>> {
        let mut geometry = self.geometry.borrow_mut();
        let index = geometry.index_of(key)?;
        if !geometry.navigable(index) {
            return None;
        }
        geometry.send_keyboard_to(index, false, false)?;
        Some(Task::none())
    }
}

/// Where a list's children begin and end among the operations that visit
/// a window's widgets, so that the keyboard can leave the list
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boundary {
    Begin,
    End,
}

/// Move the keyboard's focus from inside the list `id` to the first
/// focusable widget after it (`forward`) or the last before it
fn leave<T: Send + 'static>(id: Id, forward: bool) -> Task<T> {
    use cosmic::iced::advanced::widget::operation::{Focusable, Outcome};
    /// Counts the focusable widgets before the list, then focuses the one
    /// wanted: the count is known only once every widget was visited
    struct Count {
        id: Id,
        forward: bool,
        before: usize,
        after: Option<usize>,
        seen: usize,
    }
    impl<T> Operation<T> for Count {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
            operate(self);
        }
        fn custom(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
            if id == Some(&self.id)
                && let Some(boundary) = state.downcast_ref::<Boundary>()
            {
                if *boundary == Boundary::Begin {
                    self.before = self.seen;
                } else {
                    self.after = Some(self.seen);
                }
            }
        }
        fn focusable(&mut self, _: Option<&Id>, _: Rectangle, _: &mut dyn Focusable) {
            self.seen += 1;
        }
        fn finish(&self) -> Outcome<T> {
            let target = match (self.forward, self.after) {
                (true, Some(after)) if after < self.seen => Some(after),
                (false, _) if self.before > 0 => Some(self.before - 1),
                _ => None,
            };
            match target {
                Some(index) => Outcome::Chain(Box::new(FocusNth { index, seen: 0 })),
                None => Outcome::None,
            }
        }
    }
    struct FocusNth {
        index: usize,
        seen: usize,
    }
    impl<T> Operation<T> for FocusNth {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
            operate(self);
        }
        fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
            if self.seen == self.index {
                state.focus();
            } else {
                state.unfocus();
            }
            self.seen += 1;
        }
    }
    cosmic::iced::runtime::task::widget(Count {
        id,
        forward,
        before: 0,
        after: None,
        seen: 0,
    })
}

/// An item's child, as the app builds it
pub struct ListChild<'a, Message> {
    element: Element<'a, Message>,
    provisional: bool,
}

impl<'a, Message> ListChild<'a, Message> {
    pub fn new(element: impl Into<Element<'a, Message>>) -> Self {
        Self {
            element: element.into(),
            provisional: false,
        }
    }

    /// A child standing in for content still being prepared (text a worker
    /// has not shaped yet): room is kept at the item's estimated extent,
    /// not at the extent of what stands in for it meanwhile
    pub fn provisional(element: impl Into<Element<'a, Message>>) -> Self {
        Self {
            element: element.into(),
            provisional: true,
        }
    }
}

/// How the list's scrollbar shows
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarLane {
    /// In its own lane beside the content, as every list's is by default
    #[default]
    Lane,
    /// None: something else stands in for it, as a conversation's jump
    /// rail does
    Hidden,
}

/// Declare a scrollable list, along the axis of `state`, its retained
/// state. Add its leading children, then its [`ScrollList::items`], then
/// its trailing children, in that order
pub fn scroll_list<'a, K: Copy + Eq + Hash + 'static, Message: 'a>(
    state: &'a ListState<K>,
) -> ScrollList<'a, K, Message> {
    ScrollList {
        state,
        virtualised: false,
        spacing: 0.0,
        padding: Padding::ZERO,
        max_cross: f32::INFINITY,
        metrics: TextMetrics::default(),
        scrollbar: ScrollbarLane::Lane,
        children: Vec::new(),
        keys: Vec::new(),
        roles: Vec::new(),
        items_added: false,
        content: None,
        on_action: None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key<K> {
    Leading(usize),
    Item(Which<K>),
    Trailing(usize),
}

#[derive(Clone, Copy, Debug)]
enum Role {
    /// Before the items, with the gap before it
    Leading(f32),
    /// The item at `index`, with the gap before it, and whether it is
    /// provisional: then its extent stays the estimate
    Item {
        index: usize,
        gap: f32,
        provisional: bool,
    },
    /// After the items, with the gap before it
    Trailing(f32),
}

type ContentMap<'a, Message> = Box<dyn FnOnce(Element<'a, Message>) -> Element<'a, Message> + 'a>;

/// A list being declared; see [`scroll_list`]
pub struct ScrollList<'a, K, Message> {
    state: &'a ListState<K>,
    virtualised: bool,
    spacing: f32,
    padding: Padding,
    max_cross: f32,
    metrics: TextMetrics,
    scrollbar: ScrollbarLane,
    children: Vec<Element<'a, Message>>,
    keys: Vec<Key<K>>,
    roles: Vec<Role>,
    items_added: bool,
    content: Option<ContentMap<'a, Message>>,
    on_action: Option<Rc<dyn Fn(ListAction) -> Message + 'a>>,
}

impl<'a, K: Copy + Eq + Hash + 'static, Message: 'a> ScrollList<'a, K, Message> {
    /// Build only the items near the view (`true`), or every item
    pub fn virtualised(mut self, virtualised: bool) -> Self {
        self.virtualised = virtualised;
        self
    }

    /// The gap before each leading and trailing child but the list's first
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// The list's largest cross size, padding included (a vertical list's
    /// widest); it stands at the start of the content's cross axis unless
    /// [`Self::map_content`] places it
    pub fn max_cross(mut self, max_cross: f32) -> Self {
        self.max_cross = max_cross;
        self
    }

    /// The text measures item estimates are made with
    pub fn metrics(mut self, metrics: TextMetrics) -> Self {
        self.metrics = metrics;
        self
    }

    pub fn scrollbar(mut self, scrollbar: ScrollbarLane) -> Self {
        self.scrollbar = scrollbar;
        self
    }

    /// What the list's scrollable reports, as the app's message
    pub fn on_action(mut self, on_action: impl Fn(ListAction) -> Message + 'a) -> Self {
        self.on_action = Some(Rc::new(on_action));
        self
    }

    /// Place or decorate the column inside the scrollable: centred, on a
    /// page's colour, under a context menu of its free space
    pub fn map_content(
        mut self,
        map: impl FnOnce(Element<'a, Message>) -> Element<'a, Message> + 'a,
    ) -> Self {
        self.content = Some(Box::new(map));
        self
    }

    /// Whether anything is before the next child
    fn anything_before(&self) -> bool {
        !self.children.is_empty() || (self.items_added && self.state.any_shown())
    }

    /// A child before the items
    pub fn leading(mut self, element: impl Into<Element<'a, Message>>) -> Self {
        debug_assert!(!self.items_added, "leading children come before the items");
        let gap = if self.anything_before() {
            self.spacing
        } else {
            0.0
        };
        let key = Key::Leading(self.children.len());
        self.push(key, Role::Leading(gap), element.into());
        self
    }

    /// The items: `len` of them, item `i` described by `spec(i)`, its
    /// estimate by `estimate(i)` (asked only when its revision changed) and
    /// its child by `child(i)` (asked only for items that are built: every
    /// shown item, or those near the view when virtualised). The first
    /// shown item has no gap before it when nothing leads the list.
    ///
    /// `revision` must change whenever anything `spec` answers does: the
    /// items' keys, their order, or what is said of one. While it and `len`
    /// stay the same the list asks for neither specs nor estimates, and
    /// goes on with the items it has
    pub fn items(
        mut self,
        revision: u64,
        len: usize,
        spec: impl Fn(usize) -> ItemSpec<K>,
        estimate: impl Fn(usize) -> Estimate,
        child: impl Fn(usize) -> ListChild<'a, Message>,
    ) -> Self {
        debug_assert!(!self.items_added, "a list has one run of items");
        let leading = !self.children.is_empty();
        Geometry::sync(&self.state.geometry, revision, len, leading, spec, estimate);
        self.state.geometry.borrow_mut().decide_jump();
        let window = if self.virtualised {
            self.state.window()
        } else {
            0..len
        };
        // In their order, with the items kept built outside the window
        let mut indices: Vec<usize> = self.state.geometry.borrow().kept_built().collect();
        indices.retain(|index| !window.contains(index));
        indices.extend(window);
        indices.sort_unstable();
        let mut built = 0;
        for index in indices {
            let shown = {
                let geometry = self.state.geometry.borrow();
                let item = geometry.item(index).filter(|item| item.shown);
                item.map(|item| (item.which, item.gap))
            };
            let Some((which, gap)) = shown else {
                continue;
            };
            built += 1;
            let ListChild {
                element,
                provisional,
            } = child(index);
            let role = Role::Item {
                index,
                gap,
                provisional,
            };
            self.push(Key::Item(which), role, element);
        }
        self.state.geometry.borrow_mut().counts.built += built;
        self.items_added = true;
        self
    }

    /// A child after the items
    pub fn trailing(mut self, element: impl Into<Element<'a, Message>>) -> Self {
        let gap = if self.anything_before() {
            self.spacing
        } else {
            0.0
        };
        let key = Key::Trailing(self.children.len());
        self.push(key, Role::Trailing(gap), element.into());
        self
    }

    fn push(&mut self, key: Key<K>, role: Role, element: Element<'a, Message>) {
        self.keys.push(key);
        self.roles.push(role);
        self.children.push(element);
    }
}

impl<'a, K: Copy + Eq + Hash + 'static, Message: 'a> From<ScrollList<'a, K, Message>>
    for Element<'a, Message>
{
    fn from(list: ScrollList<'a, K, Message>) -> Self {
        let state = list.state;
        let axis = state.axis;
        let column = Element::new(Column {
            geometry: state.geometry.clone(),
            id: state.id.clone(),
            on_action: list.on_action.clone(),
            axis,
            metrics: list.metrics,
            padding: list.padding,
            max_cross: list.max_cross,
            children: list.children,
            keys: list.keys,
            roles: list.roles,
        });
        let content = match list.content {
            Some(map) => map(column),
            None => column,
        };
        let scrollbar = match list.scrollbar {
            ScrollbarLane::Lane => Scrollbar::new()
                .width(SCROLLBAR_WIDTH)
                .scroller_width(SCROLLBAR_WIDTH)
                .spacing(SCROLLBAR_GAP),
            ScrollbarLane::Hidden => Scrollbar::hidden(),
        };
        let direction = match axis {
            Axis::Vertical => Direction::Vertical(scrollbar),
            Axis::Horizontal => Direction::Horizontal(scrollbar),
        };
        let mut scroll = widget::scrollable(content)
            .direction(direction)
            .id(state.id.clone())
            .initial_position(state.position)
            .height(Length::Fill)
            .width(Length::Fill);
        if let Some(on_action) = list.on_action {
            scroll = scroll.on_scroll(move |viewport| on_action(ListAction::Scrolled(viewport)));
        }
        Element::new(Anchored {
            content: scroll.into(),
            id: state.id.clone(),
            axis,
            geometry: state.geometry.clone(),
        })
    }
}

#[derive(Default)]
struct ColumnState<K> {
    keys: Vec<Key<K>>,
}

/// The list's children along its axis: leading, the items built,
/// trailing. Every item not built is room of its known or estimated extent
struct Column<'a, K, Message> {
    geometry: Rc<RefCell<Geometry<K>>>,
    /// The list's id, marking where its children begin and end
    id: Id,
    on_action: Option<Rc<dyn Fn(ListAction) -> Message + 'a>>,
    axis: Axis,
    metrics: TextMetrics,
    padding: Padding,
    max_cross: f32,
    children: Vec<Element<'a, Message>>,
    keys: Vec<Key<K>>,
    roles: Vec<Role>,
}

impl<K: Copy + Eq + Hash + 'static, Message> Widget<Message, Theme, Renderer>
    for Column<'_, K, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ColumnState<K>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ColumnState {
            keys: self.keys.clone(),
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.children
            .iter()
            .map(|child| Tree::new(child.as_widget()))
            .collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<ColumnState<K>>();
        if state.keys == self.keys {
            tree.diff_children(&mut self.children);
            return;
        }
        // By key: an item's widgets keep their state wherever it moves.
        // Through the tree's own diff, which makes the state afresh where
        // the widget under a key changed kind, and gives named widgets back
        // the state the runtime set aside for them
        let mut old: HashMap<Key<K>, Tree> = state
            .keys
            .iter()
            .copied()
            .zip(std::mem::take(&mut tree.children))
            .collect();
        tree.children = self
            .children
            .iter_mut()
            .zip(&self.keys)
            .map(|(child, key)| {
                let mut child_tree = old
                    .remove(key)
                    .unwrap_or_else(|| Tree::new(child.as_widget()));
                child_tree.diff(child.as_widget_mut());
                child_tree
            })
            .collect();
        state.keys.clone_from(&self.keys);
    }

    fn size(&self) -> Size<Length> {
        match self.axis {
            Axis::Vertical => Size::new(Length::Fill, Length::Shrink),
            Axis::Horizontal => Size::new(Length::Shrink, Length::Fill),
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let axis = self.axis;
        let padding = self.padding;
        // Padding at the main axis's start and end, and across it
        let (lead_pad, trail_pad, cross_start, cross_pad) = match axis {
            Axis::Vertical => (
                padding.top,
                padding.bottom,
                padding.left,
                padding.left + padding.right,
            ),
            Axis::Horizontal => (
                padding.left,
                padding.right,
                padding.top,
                padding.top + padding.bottom,
            ),
        };
        let size = self.size();
        let limits = match axis {
            Axis::Vertical => limits.max_width(self.max_cross),
            Axis::Horizontal => limits.max_height(self.max_cross),
        }
        .width(size.width)
        .height(size.height);
        let cross = axis.cross(limits.max());
        let inner = (cross - cross_pad).max(0.0);
        // As a column or row lays its children out: the cross size given,
        // the main axis unbounded and compressed as the scrollable asks
        let compression = limits.compression();
        let child_limits = match axis {
            Axis::Vertical => layout::Limits::with_compression(
                Size::ZERO,
                Size::new(inner, f32::INFINITY),
                Size::new(false, compression.height),
            ),
            Axis::Horizontal => layout::Limits::with_compression(
                Size::ZERO,
                Size::new(f32::INFINITY, inner),
                Size::new(compression.width, false),
            ),
        };
        // A disposable measurement reads the geometry but commits nothing
        // to it: the retained extents are those of the layout presented
        let commit = !crate::layout::is_speculative();
        if commit {
            let surroundings = crate::layout::surroundings(renderer);
            self.geometry
                .borrow_mut()
                .set_cross(inner, self.metrics, surroundings);
        }
        let mut at = lead_pad;
        // Where the first item's start is: after the leading children
        let mut items_lead = None;
        let mut after_items = false;
        let mut nodes = Vec::with_capacity(self.children.len());
        for ((child, child_tree), role) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(&self.roles)
        {
            // An application's widget, which may read the list's state: the
            // geometry is borrowed once it is laid out
            let node = child
                .as_widget_mut()
                .layout(child_tree, renderer, &child_limits);
            let extent = axis.main(node.size());
            match *role {
                Role::Leading(gap) => {
                    nodes.push(node.move_to(axis.point(at + gap, cross_start)));
                    at += gap + extent;
                }
                Role::Item {
                    index,
                    gap,
                    provisional,
                } => {
                    let lead = *items_lead.get_or_insert(at);
                    let mut geometry = self.geometry.borrow_mut();
                    if commit && !provisional {
                        geometry.measured(index, gap + extent);
                    }
                    nodes.push(
                        node.move_to(
                            axis.point(lead + geometry.offset_of(index) + gap, cross_start),
                        ),
                    );
                }
                Role::Trailing(gap) => {
                    if !after_items {
                        at = *items_lead.get_or_insert(at) + self.geometry.borrow().total();
                        after_items = true;
                    }
                    nodes.push(node.move_to(axis.point(at + gap, cross_start)));
                    at += gap + extent;
                }
            }
        }
        let mut geometry = self.geometry.borrow_mut();
        let items_lead = items_lead.unwrap_or(at);
        if !after_items {
            at = items_lead + geometry.total();
        }
        let end = at + trail_pad;
        if commit {
            geometry.lead = items_lead;
            geometry.trail = end - (items_lead + geometry.total());
        }
        let size = limits.resolve(size.width, size.height, axis.size(end, cross));
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.custom(Some(&self.id), layout.bounds(), &mut Boundary::Begin);
        operation.traverse(&mut |operation| {
            for ((child, state), child_layout) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                child.as_widget_mut().operate(
                    state,
                    child_layout.with_virtual_offset(layout.virtual_offset()),
                    renderer,
                    operation,
                );
            }
        });
        operation.custom(Some(&self.id), layout.bounds(), &mut Boundary::End);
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
        for ((child, state), child_layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                state,
                event,
                child_layout.with_virtual_offset(layout.virtual_offset()),
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        self.keyboard(tree, event, layout, renderer, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), child_layout)| {
                child.as_widget().mouse_interaction(
                    state,
                    child_layout.with_virtual_offset(layout.virtual_offset()),
                    cursor,
                    viewport,
                    renderer,
                )
            })
            .max()
            .unwrap_or_default()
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
        if layout.bounds().intersection(viewport).is_none() {
            return;
        }
        for ((child, state), child_layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .filter(|(_, child_layout)| child_layout.bounds().intersects(viewport))
        {
            child.as_widget().draw(
                state,
                renderer,
                theme,
                style,
                child_layout.with_virtual_offset(layout.virtual_offset()),
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn drag_destinations(
        &self,
        state: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        dnd_rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        for ((child, state), child_layout) in self
            .children
            .iter()
            .zip(&state.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .drag_destinations(state, child_layout, renderer, dnd_rectangles);
        }
    }

    /// The nodes of the children built, joined, as the toolkit's column
    /// answers
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let offset = layout.virtual_offset();
        iced_accessibility::A11yTree::join(
            self.children
                .iter()
                .zip(&tree.children)
                .zip(layout.children())
                .map(|((child, state), child_layout)| {
                    child.as_widget().a11y_nodes(
                        child_layout.with_virtual_offset(offset),
                        state,
                        cursor,
                    )
                }),
        )
    }
}

/// Whether any focusable widget it visits has the keyboard's focus
#[derive(Default)]
struct FocusProbe {
    focused: bool,
}

impl Operation for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        self.focused |= state.is_focused();
    }
}

/// Focus the first focusable widget it visits (`focus`), or none, and
/// take the focus from every other
struct FocusFirst {
    focus: bool,
    focused: Option<Option<Id>>,
}

impl Operation for FocusFirst {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        if self.focus && self.focused.is_none() {
            state.focus();
            self.focused = Some(id.cloned());
        } else {
            state.unfocus();
        }
    }
}

impl<K: Copy + Eq + Hash + 'static, Message> Column<'_, K, Message> {
    /// The index among the children of item `index`'s child, if it is built
    fn child_of(&self, index: usize) -> Option<usize> {
        self.roles
            .iter()
            .position(|role| matches!(role, Role::Item { index: i, .. } if *i == index))
    }

    fn operate_child(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        child: usize,
        operation: &mut dyn Operation,
    ) {
        if let (Some(element), Some(state), Some(child_layout)) = (
            self.children.get_mut(child),
            tree.children.get_mut(child),
            layout.children().nth(child),
        ) {
            element.as_widget_mut().operate(
                state,
                child_layout.with_virtual_offset(layout.virtual_offset()),
                renderer,
                operation,
            );
        }
    }

    /// Give the focus to item `index`'s child, which is built, and show it
    /// as the keyboard's target, reporting it to the window so that its
    /// information follows; take it from every other child
    fn focus_item(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        index: usize,
        shell: &mut Shell<'_, Message>,
    ) {
        let Some(target) = self.child_of(index) else {
            return;
        };
        for child in 0..self.children.len() {
            let mut focus = FocusFirst {
                focus: child == target,
                focused: None,
            };
            self.operate_child(tree, layout, renderer, child, &mut focus);
            if let Some(Some(id)) = focus.focused {
                crate::window::keyboard_target(&id);
                let mut show = crate::popup::show_keyboard_target(id, true);
                self.operate_child(tree, layout, renderer, child, &mut show);
            }
        }
        crate::frames::redraw(shell, crate::frames::Kind::Change);
    }

    /// The list's own keys, when one of its items has the keyboard's focus
    /// and no child took the key: arrows along its axis, Home and End,
    /// Page Up and Page Down, and Tab out of the list
    fn keyboard(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        // Which item holds the focus, if any: a click or Tab into a row
        // makes it the target
        let items: Vec<(usize, usize, Which<K>)> = self
            .roles
            .iter()
            .zip(&self.keys)
            .enumerate()
            .filter_map(|(child, (role, key))| match (role, key) {
                (Role::Item { index, .. }, Key::Item(which)) => Some((child, *index, *which)),
                _ => None,
            })
            .collect();
        let focused = items.into_iter().find(|&(child, ..)| {
            let mut probe = FocusProbe::default();
            self.operate_child(tree, layout, renderer, child, &mut probe);
            probe.focused
        });
        {
            let mut geometry = self.geometry.borrow_mut();
            geometry.focused = focused.map(|(_, _, which)| which);
            // Not while the focus is on its way to a target not yet built
            if focused.is_some_and(|(_, index, _)| geometry.navigable(index))
                && !geometry.jump.is_some_and(|jump| jump.focus)
            {
                geometry.keyboard_target = geometry.focused;
            }
        }
        let focused = focused.map(|(_, index, _)| index);
        // A target moved to out of view takes the focus once it is built,
        // which ends the jump to it
        let due = self.geometry.borrow().focus_due();
        if let Some(index) = due {
            self.geometry.borrow_mut().jump = None;
            self.focus_item(tree, layout, renderer, index, shell);
            return;
        }
        // Only a target's focus makes the keys the list's: in a list with
        // no targets (a conversation), a button inside an item keeps them
        let focused = focused.filter(|&index| self.geometry.borrow().navigable(index));
        if shell.is_event_captured() || focused.is_none() {
            return;
        }
        let Event::Keyboard(cosmic::iced::keyboard::Event::KeyPressed {
            key: cosmic::iced::keyboard::Key::Named(key),
            modifiers,
            ..
        }) = event
        else {
            return;
        };
        if modifiers.control() || modifiers.alt() || modifiers.logo() {
            return;
        }
        use cosmic::iced::keyboard::key::Named;
        let axis = self.axis;
        let (back, forth) = match axis {
            Axis::Vertical => (Named::ArrowUp, Named::ArrowDown),
            Axis::Horizontal => (Named::ArrowLeft, Named::ArrowRight),
        };
        if *key == Named::Tab {
            if let Some(on_action) = &self.on_action {
                shell.publish(on_action(ListAction::Leave {
                    forward: !modifiers.shift(),
                }));
                shell.capture_event();
            }
            return;
        }
        if modifiers.shift() {
            return;
        }
        let page = axis.main(viewport.size());
        let geometry = self.geometry.borrow();
        let Some(from) = geometry
            .keyboard_target
            .and_then(|target| geometry.index(target))
        else {
            return;
        };
        let start = geometry.lead + geometry.offset_of(from);
        let to = match *key {
            k if k == forth => geometry.step(from, true).ok_or(ListAction::PastEnd),
            k if k == back => geometry.step(from, false).ok_or(ListAction::PastStart),
            Named::Home => geometry.end(true).ok_or(ListAction::PastStart),
            Named::End => geometry.end(false).ok_or(ListAction::PastEnd),
            Named::PageDown => geometry
                .navigable_at(start + page, true)
                .ok_or(ListAction::PastEnd),
            Named::PageUp => geometry
                .navigable_at((start - page).max(0.0), false)
                .ok_or(ListAction::PastStart),
            _ => return,
        };
        let to = match to {
            Ok(to) => to,
            Err(past) => {
                drop(geometry);
                if let Some(on_action) = &self.on_action {
                    shell.publish(on_action(past));
                }
                shell.capture_event();
                return;
            }
        };
        let built = self.child_of(to).is_some();
        drop(geometry);
        // Its heading with it when going back
        let sent = self
            .geometry
            .borrow_mut()
            .send_keyboard_to(to, to < from, built);
        if sent.is_none() {
            return;
        }
        if built {
            self.focus_item(tree, layout, renderer, to, shell);
        }
        // The jump is made there
        shell.invalidate_layout();
        crate::frames::redraw(shell, crate::frames::Kind::Change);
        shell.capture_event();
    }
}

/// A page forward: if it was predicted to reach the end and the scrollable
/// still stands at that origin, pin it. Otherwise scroll from its current
/// position and pin if that reaches the end. Nothing inside it is visited
struct PageToEnd {
    id: Id,
    axis: Axis,
    from: Option<f32>,
    by: f32,
}

impl<T> Operation<T> for PageToEnd {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id != Some(&self.id) {
            return;
        }
        let axis = self.axis;
        let at = axis.of(translation);
        let end = (axis.main(content.size()) - axis.main(bounds.size())).max(0.0);
        // The translation is rounded, where it stood may not be
        if !self.from.is_some_and(|from| (at - from).abs() <= 0.75) {
            state.scroll_by(axis.by(self.by), bounds, content);
            if at + self.by < end - 0.5 {
                return;
            }
        }
        state.snap_to(axis.fraction(1.0));
    }
}

/// The scrollable `id`'s offset, bounds and content, and a new offset to
/// give it along `axis`, or its end; nothing inside it is visited
pub(crate) struct Probe {
    pub(crate) id: Id,
    pub(crate) axis: Axis,
    pub(crate) found: Option<(Rectangle, Rectangle, Vector)>,
    pub(crate) scroll_to: Option<f32>,
    pub(crate) snap_end: bool,
}

impl Operation for Probe {
    fn traverse(&mut self, _operate: &mut dyn FnMut(&mut dyn Operation)) {}

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.id) {
            self.found = Some((bounds, content, translation));
            if let Some(offset) = self.scroll_to {
                state.scroll_to(self.axis.to(offset));
            }
            if self.snap_end {
                state.snap_to(self.axis.fraction(1.0));
            }
        }
    }
}

/// The list's scrollable, keeping the reader's place in its items across
/// layouts, or its end if it follows the end
struct Anchored<'a, K, Message> {
    content: Element<'a, Message>,
    id: Id,
    axis: Axis,
    geometry: Rc<RefCell<Geometry<K>>>,
}

impl<K: Copy + Eq + Hash, Message> Anchored<'_, K, Message> {
    fn probe(
        &mut self,
        children: &mut [Tree],
        renderer: &Renderer,
        node: &layout::Node,
        scroll_to: Option<f32>,
        snap_end: bool,
    ) -> Option<(Rectangle, Rectangle, Vector)> {
        let mut probe = Probe {
            id: self.id.clone(),
            axis: self.axis,
            found: None,
            scroll_to,
            snap_end,
        };
        self.content
            .as_widget_mut()
            .operate_in(children, Layout::new(node), renderer, &mut probe);
        probe.found
    }
}

impl<K: Copy + Eq + Hash, Message> Widget<Message, Theme, Renderer> for Anchored<'_, K, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, draw, operate, a11y_nodes, mouse_interaction, overlay, drag_destinations);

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
        // The wheel toward the start over the list: by however little, a
        // layout before the list hears of it must not pin it to its end
        // again (the scrollable's offset is rounded, so it cannot tell)
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && cursor.is_over(layout.bounds())
        {
            let (x, y) = match *delta {
                mouse::ScrollDelta::Lines { x, y } | mouse::ScrollDelta::Pixels { x, y } => (x, y),
            };
            let toward_start = match self.axis {
                Axis::Vertical => y > 0.0,
                Axis::Horizontal => x > 0.0,
            };
            if toward_start {
                self.geometry.borrow_mut().scrolling_up = true;
            }
        }
        self.content.as_widget_mut().update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // A disposable measurement neither scrolls nor moves the place
        if crate::layout::is_speculative() {
            return self
                .content
                .as_widget_mut()
                .layout_in(&mut tree.children, renderer, limits);
        }
        let axis = self.axis;
        // Where the scrollable's start stands now, against the layout it had
        let last = self.geometry.borrow().last;
        let before = last.and_then(|last| {
            let node = layout::Node::with_children(
                Size::new(last.bounds.0, last.bounds.1),
                vec![layout::Node::new(Size::new(last.content.0, last.content.1))],
            );
            self.probe(&mut tree.children, renderer, &node, None, false)
                .map(|(_, _, translation)| axis.of(translation))
        });
        // Whether the view stood at its end, decided against the layout it
        // had: content that grew or shrank since, a view that changed size
        // and a scroll that met the end leave it there; a scroll up does not
        let main = |(width, height): (f32, f32)| axis.main(Size::new(width, height));
        let was_at_end = match (last, before) {
            (None, _) => true,
            (Some(last), Some(before)) => before + main(last.bounds) >= main(last.content) - 0.5,
            (Some(_), None) => false,
        };
        let mut geometry = self.geometry.borrow_mut();
        let follow = geometry.follow;
        // A list that follows its end keeps no place
        geometry.begin_layout(before.filter(|_| !follow));
        drop(geometry);
        let node = self
            .content
            .as_widget_mut()
            .layout_in(&mut tree.children, renderer, limits);
        // A list that follows its end is pinned to its new end in this same
        // layout, rather than by a task that may find it moved by then
        let snap_end = follow && was_at_end && !self.geometry.borrow().scrolling_up;
        let Some((bounds, content, translation)) =
            self.probe(&mut tree.children, renderer, &node, None, snap_end)
        else {
            return node;
        };
        let page = axis.main(bounds.size());
        let most = (axis.main(content.size()) - page).max(0.0);
        let stands = if snap_end { most } else { axis.of(translation) };
        // Where it must stand to keep the place, and then for a jump
        let mut geometry = self.geometry.borrow_mut();
        let mut offset = geometry
            .kept_offset()
            .map_or(stands, |target| target.clamp(0.0, most));
        offset = geometry.make_jump(offset, page, most).unwrap_or(offset);
        let moves = (offset - stands).abs() > 0.5;
        geometry.counts.kept += u64::from(moves);
        drop(geometry);
        if moves {
            self.probe(&mut tree.children, renderer, &node, Some(offset), false);
        } else {
            offset = stands;
        }
        self.geometry.borrow_mut().end_layout(
            offset,
            (bounds.width, bounds.height),
            (content.width, content.height),
        );
        node
    }
}
