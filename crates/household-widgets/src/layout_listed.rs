// SPDX-License-Identifier: GPL-3.0-only

//! A list where it is laid out (`crate::view::list`): its items' boxes, read
//! from the plan; the widget of its scroller, which keeps the reader's place;
//! and what the check of a view finds wrong in it.
use super::*;
use crate::focus::{Follow, LeavesTheFocus, Look, ScrollProbe, ScrollTo, leaves_the_focus};
use crate::list_state::{Boxes, Controls, Items, ScrolledList, Stop};
use crate::problem::Mistake;
use crate::said::Name;
use cosmic::iced::Point;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::widget::Scrollable;
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use std::collections::HashSet;

/// The boxes of the list of these `items` in `content`, which `plan` lays out at
/// `level` and which stands at `corner` in what the list's scroller scrolls.
pub(super) fn boxes<'a, Message: 'a>(
    content: &Part<'a, Message>,
    level: Level,
    plan: &GeometryPlan,
    corner: Point,
    items: Rc<Items>,
) -> Boxes {
    let mut found = Boxes::of(items);
    let path = &mut Vec::new();
    collect(content, level, plan, corner, path, &mut found);
    found
}

/// Tell `found` of what the node of `plan` at `path` is in the list, and then
/// of the nodes in it. `corner` is where the node stands. Nothing in an item is
/// looked at, nor in another list's scroller. What is hidden is not in a plan,
/// so it has no box here. Items that are left out are in it as one empty part,
/// and are told as one.
fn collect<'a, Message: 'a>(
    content: &Part<'a, Message>,
    level: Level,
    plan: &GeometryPlan,
    corner: Point,
    path: &mut Vec<usize>,
    found: &mut Boxes,
) {
    let Some(part) = content.part_at(level, path) else {
        return;
    };
    let reach = || corner.y..corner.y + plan.size.height;
    match &part.note().in_list {
        Some(InList::Item(_, number)) => {
            found.item(*number, corner.y, plan.size.height);
            return;
        }
        Some(InList::LeftOut(run)) => {
            found.left_out(run.items.clone(), run.gap, corner.y, plan.size.height);
            return;
        }
        Some(InList::Column { .. }) => found.column(corner.x..corner.x + plan.size.width),
        Some(InList::Group(id)) => found.group(id.clone(), reach()),
        None => {}
    }
    if part.note().list.is_some() {
        return;
    }
    for placed in &plan.children {
        path.push(placed.index);
        let corner = Point::new(corner.x + placed.position.x, corner.y + placed.position.y);
        collect(content, level, &placed.geometry, corner, path, found);
        path.pop();
    }
}

/// The scroller of a list: the toolkit's scrollable, which stands where the
/// reader is after every layout (`crate::list_state`'s `Reader` has the rule
/// for where that is), and which tells the application when other groups are being
/// read.
///
/// The scrollable is what is scrolled. It moves how far it is scrolled by
/// itself, on the wheel, a drag or a key, and this widget reads it: after each
/// event, and at the start of a layout, since an operation can move it with no
/// event. What it reads is a place among the boxes of the layout before, so it
/// is read before those are replaced.
///
/// **What takes the focus is brought into view**, by the rule of every scroller
/// ([`Follow`]). Where that is, the list says itself: all of the item that the control
/// is in is shown, if there is room, and one that has nothing built round it is gone to
/// in the next view. So it is a jump of the reader's, which a layout makes, and not the
/// scroller's own ([`Follows`](crate::scroll::Follows)).
///
/// Of a list that leaves items out (`crate::list_state`'s `window`) it does three
/// things more, none of which a layout can do:
///
/// - it asks for a view where the one there is has too little built round the
///   reader;
/// - it looks which control has the focus after each layout and scroll as well, so
///   that the next view has its item built;
/// - it takes Tab where the next control may be in an item that is left out. The
///   items there are built, a view's height of them at a time, until one has a
///   control, and that is given the focus. Where none has one, it tells the
///   application that Tab goes on (`ListState::update`). Any other Tab it leaves
///   to the window, which knows what comes before the list and after it.
///
/// **It tells assistive technology how many items the list shows**, built or not, on
/// the scrollable's own node. Which of them an item is, the item says
/// (`told::ToldAsAnItem`).
pub(super) struct Listed<'a, Message> {
    content: Element<'a, Message>,
    /// The scrollable's. It is the list's own and the same in every build: the
    /// toolkit gives a widget with any other the one that was there before.
    id: widget::Id,
    list: ScrolledList<'a, Message>,
    boxes: Rc<Boxes>,
    /// Whether the view that this widget is in has asked for the next one, which
    /// is one time enough: the next has a widget of its own.
    asked: bool,
}

/// What this widget keeps in the tree: the last layout of its scrollable. None
/// until there was one: how far a new scrollable is scrolled says nothing of
/// the reader, and is not read.
#[derive(Default)]
struct Last(Option<LastLayout>);

struct LastLayout {
    /// How the scrollable stood when this widget saw it last.
    scrolled: Scrolled,
    /// Whether the reader may see other things now than when that was looked
    /// at last: since this layout, or since the scrollable was moved.
    due: bool,
    /// When it is looked which control has the focus.
    follow: Follow,
    /// The groups in view that were sent last.
    sent: Option<Arc<[Name]>>,
}

/// How a scrollable stands.
#[derive(Clone, Copy)]
struct Scrolled {
    /// How far down it is scrolled, in whole pixels, as it says itself.
    top: f32,
    /// Its size, and that of what it scrolls.
    view: Size,
    content: Size,
}

impl Last {
    /// This widget's state in `tree`, and the trees of what it holds.
    fn of(tree: &mut Tree) -> (Option<&mut Self>, &mut [Tree]) {
        let last = match &mut tree.state {
            tree::State::Some(state) => state.downcast_mut(),
            tree::State::None => None,
        };
        (last, &mut tree.children)
    }
}

impl<'a, Message: 'a> Listed<'a, Message> {
    /// `scrollable` as the scroller of `list`, whose items its content shows
    /// at `boxes`.
    pub(super) fn new(
        scrollable: Scrollable<'a, Message, Theme, Renderer>,
        list: ScrolledList<'a, Message>,
        boxes: Boxes,
    ) -> Self {
        let id = list.scroller();
        Self {
            content: scrollable.id(id.clone()).into(),
            id,
            list,
            boxes: Rc::new(boxes),
            asked: false,
        }
    }

    /// How the scrollable stands as it is laid out in `layout`. Where
    /// `scroll_to` is said it is scrolled there after.
    fn probe(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        scroll_to: Option<f32>,
    ) -> Option<Scrolled> {
        let to = scroll_to.map(|top| {
            ScrollTo::At(AbsoluteOffset {
                x: None,
                y: Some(top),
            })
        });
        let mut probe = ScrollProbe::new(self.id.clone(), to);
        crate::forward::InChild::operate_in(
            self.content.as_widget_mut(),
            children,
            layout,
            renderer,
            &mut probe,
        );
        probe.found.map(|(view, content, by)| Scrolled {
            top: by.y,
            view: view.size(),
            content: content.size(),
        })
    }

    /// Take the place from how the scrollable stands in `layout`, where it was
    /// moved since `last`.
    fn read(
        &mut self,
        last: &mut LastLayout,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
    ) {
        if let Some(now) = self.probe(children, layout, renderer, None)
            && now.top != last.scrolled.top
        {
            last.scrolled.top = now.top;
            last.due = true;
            self.list.reader.borrow_mut().moved_to(now.top);
        }
    }

    /// The controls in the list as they stand in `layout`.
    fn controls(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> Controls {
        use crate::forward::InChild;
        let mut find = FindControls {
            list: self.id.clone(),
            found: Controls::default(),
            inside: Vec::new(),
        };
        let content = self.content.as_widget_mut();
        content.operate_in(children, layout, renderer, &mut find);
        find.found
    }

    /// Note which control has the focus, bring it into view where the keyboard or
    /// the application moved it there, and go on with Tab. The window is drawn
    /// after whatever moved the focus, so it is mostly done then. The answer is
    /// whether the list needs a view, with items built that are left out.
    fn mind_the_focus(
        &mut self,
        last: &mut LastLayout,
        children: &mut [Tree],
        event: &Event,
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        use crate::forward::InChild;
        let leaves_out = self.list.leaves_out();
        let pressed = tab(event).filter(|_| leaves_out && !shell.is_event_captured());
        let mut look = last.follow.heard(event, shell);
        let is_drawn = matches!(
            event,
            Event::Window(cosmic::iced::window::Event::RedrawRequested(_))
        );
        let is_seeking = self.list.reader.borrow().is_seeking().is_some();
        let is_wanted = leaves_out && last.due || is_drawn && is_seeking;
        if look == Look::No && is_wanted {
            if shell.is_layout_invalid() {
                // The boxes are not true. The next layout is looked at in its place.
                crate::frames::redraw(shell, crate::frames::Kind::Change);
            } else {
                look = last.follow.now();
            }
        }
        // Tab that was pressed is the list's to take now or never.
        if look == Look::No && pressed.is_none() {
            return false;
        }
        let controls = self.controls(children, layout, renderer);
        let reader = self.list.reader.clone();
        let is_lent = crate::window::focus_is_lent();
        let has_moved = look != Look::No && reader.borrow_mut().focus_moved(&controls, is_lent);
        let top = last.scrolled.top;
        let shows = has_moved && look == Look::Show || look == Look::Bring;
        let is_short = shows && self.show_focus(&controls, top, shell);
        if !leaves_out {
            return false;
        }
        reader.borrow_mut().looked();
        let Some(forward) = pressed.or(reader.borrow().is_seeking()) else {
            return is_short;
        };
        let stop = reader.borrow().next_stop(&controls, forward);
        match stop {
            Stop::LeftOut(key) => {
                reader.borrow_mut().seek(key, forward);
                if pressed.is_some() {
                    shell.capture_event();
                }
                true
            }
            // The next control is built and nothing is left out before it, or
            // there is none: that is the window's to go to.
            _ if pressed.is_some() => {
                reader.borrow_mut().seek_no_more();
                is_short
            }
            // The press was taken to look, so the list has to say that it goes
            // on.
            Stop::End => {
                reader.borrow_mut().seek_no_more();
                shell.publish(self.list.tab_goes_on(forward));
                is_short
            }
            Stop::Control(at) => {
                let mut give = GiveToNumber {
                    number: at,
                    met: 0,
                    id: None,
                };
                let content = self.content.as_widget_mut();
                content.operate_in(children, layout, renderer, &mut give);
                crate::window::focus_moved(give.id.as_ref());
                let controls = self.controls(children, layout, renderer);
                crate::frames::redraw(shell, crate::frames::Kind::Change);
                let mut noted = reader.borrow_mut();
                noted.seek_no_more();
                noted.focus_moved(&controls, false);
                drop(noted);
                self.show_focus(&controls, top, shell)
            }
        }
    }

    /// Bring the one of `controls` that has the focus into a view that begins at
    /// `top` now. The next layout does it. In a list that leaves items out that has
    /// to be the next view's, with what is round the control built, and the answer
    /// is whether it needs one.
    fn show_focus(&self, controls: &Controls, top: f32, shell: &mut Shell<'_, Message>) -> bool {
        let moves = self.list.reader.borrow_mut().show_focus(controls, top);
        if moves && !self.list.leaves_out() {
            shell.invalidate_layout();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
        moves && self.list.leaves_out()
    }
}

/// Whether `event` is a press of Tab, which goes forward, or of Shift+Tab, which
/// does not.
fn tab(event: &Event) -> Option<bool> {
    use cosmic::iced::keyboard::{Event::KeyPressed, Key, key::Named};
    match event {
        Event::Keyboard(KeyPressed {
            key: Key::Named(Named::Tab),
            modifiers,
            ..
        }) if !(modifiers.control() || modifiers.alt() || modifiers.logo()) => {
            Some(!modifiers.shift())
        }
        _ => None,
    }
}

/// Gives the focus to the control of this number among those that it meets, and takes
/// it from every other.
struct GiveToNumber {
    number: usize,
    met: usize,
    /// The id of the control, where it has one.
    id: Option<widget::Id>,
}

impl widget::Operation for GiveToNumber {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&widget::Id>,
        _: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if self.met == self.number {
            state.focus();
            self.id = id.cloned();
        } else {
            state.unfocus();
        }
        self.met += 1;
    }
}

/// Finds the controls in a list's scrollable.
///
/// A control in another scroller inside the list is where that scroller is: it can
/// be scrolled out of its box, and then reaches over another item's.
struct FindControls {
    /// The list's scrollable.
    list: widget::Id,
    found: Controls,
    /// The scrollables that are being gone through, each with how many controls
    /// were found before it.
    inside: Vec<(widget::Id, usize)>,
}

leaves_the_focus!(FindControls);
impl LeavesTheFocus for FindControls {
    fn focusable(&mut self, _: Option<&widget::Id>, bounds: Rectangle, has_focus: bool) {
        if has_focus {
            self.found.focused = Some(self.found.boxes.len());
        }
        self.found.boxes.push(bounds);
    }

    fn pre_operation(&mut self, id: Option<&widget::Id>) {
        if let Some(id) = id {
            self.inside.push((id.clone(), self.found.boxes.len()));
        }
    }

    // A scrollable says where it is once what is in it was gone through.
    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: cosmic::iced::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        let begun = self.inside.pop_if(|(inside, _)| Some(&*inside) == id);
        let Some((_, before)) = begun else {
            return;
        };
        for control in self.found.boxes.iter_mut().skip(before) {
            if id == Some(&self.list) {
                control.x -= content.x;
                control.y -= content.y;
            } else {
                *control = bounds;
            }
        }
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for Listed<'a, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, draw, mouse_interaction, overlay, drag_destinations);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Last>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Last::default())
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        use crate::forward::InChild;
        let (last, children) = Last::of(tree);
        // A layout that only measures moves neither the reader nor the
        // scrollable.
        let Some(last) = last.filter(|_| !is_speculative()) else {
            return self
                .content
                .as_widget_mut()
                .layout_in(children, renderer, limits);
        };
        let mut before = last.0.take();
        if let Some(before) = &mut before {
            // As it was laid out: how far a scrollable is scrolled is
            // reckoned from its size and its content's.
            let content = layout::Node::new(before.scrolled.content);
            let node = layout::Node::with_children(before.scrolled.view, vec![content]);
            self.read(before, children, Layout::new(&node), renderer);
        }
        let node = self
            .content
            .as_widget_mut()
            .layout_in(children, renderer, limits);
        let layout = Layout::new(&node);
        let Some(mut scrolled) = self.probe(children, layout, renderer, None) else {
            return node;
        };
        let most = (scrolled.content.height - scrolled.view.height).max(0.0);
        let top =
            self.list
                .reader
                .borrow_mut()
                .laid_out(self.boxes.clone(), scrolled.view.height, most);
        // The scrollable says in whole pixels how far it is scrolled, and is
        // scrolled by parts of one. Where it says already what it must, it is
        // left alone, so that a slow scroll adds up over many layouts.
        if scrolled.top != top.round() {
            self.probe(children, layout, renderer, Some(top));
            if let Some(moved) = self.probe(children, layout, renderer, None) {
                scrolled = moved;
            }
        }
        let (follow, sent) =
            before.map_or_else(Default::default, |before| (before.follow, before.sent));
        last.0 = Some(LastLayout {
            scrolled,
            due: true,
            follow,
            sent,
        });
        node
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        use crate::forward::InChild;
        let (last, children) = Last::of(tree);
        let last = last.and_then(|last| last.0.as_mut());
        let look = last.map_or(Look::No, |last| {
            last.follow.operated(operation, layout.bounds())
        });
        let content = self.content.as_widget_mut();
        content.operate_in(children, layout, renderer, operation);
        if look == Look::Note {
            let controls = self.controls(children, layout, renderer);
            self.list.reader.borrow_mut().focus_moved(&controls, false);
        }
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
        use crate::forward::InChild;
        let (last, children) = Last::of(tree);
        let mut last = last.and_then(|last| last.0.as_mut());
        if let Some(last) = &mut last {
            last.follow.hears();
        }
        self.content.as_widget_mut().update_in(
            children, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        let Some(last) = last else {
            return;
        };
        self.read(last, children, layout, renderer);
        // A layout can send nothing, so what it changed is sent here too: the
        // window is drawn after every layout, and that is an event.
        let needs_a_view = self.mind_the_focus(last, children, event, layout, renderer, shell);
        let is_due = std::mem::take(&mut last.due);
        let is_short = needs_a_view
            || self.list.leaves_out()
                && is_due
                && self.list.reader.borrow().is_short(last.scrolled.top);
        let asks = is_short && !self.asked;
        self.asked |= is_short;
        if !is_due && !asks {
            return;
        }
        let now = self.list.reader.borrow().groups_read(last.scrolled.top);
        let known = |groups: &[Name]| *groups == *now;
        let is_told = known(&self.list.told) || last.sent.as_deref().is_some_and(known);
        if !is_told || asks {
            let now: Arc<[_]> = now.into();
            last.sent = Some(now.clone());
            shell.publish(self.list.groups_in_view(now));
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use crate::forward::InChild;
        use iced_accessibility::accesskit::Role;
        let content = self.content.as_widget();
        let mut told = content.a11y_nodes_in(layout, &tree.children, cursor);
        // The one node there is the scrollable's.
        for scroller in told.root_mut() {
            let node = scroller.node_mut();
            // AccessKit passes on how many there are from a list box and not from a
            // plain list (`selection_container` in its consumer).
            node.set_role(Role::ListBox);
            node.set_size_of_set(self.list.items.shown_before(self.list.items.len()));
        }
        told
    }
}

impl<'a, Message: 'a> From<Listed<'a, Message>> for Element<'a, Message> {
    fn from(listed: Listed<'a, Message>) -> Self {
        Self::new(listed)
    }
}

/// A list that a plan shows, as the check reads it: each part by its path.
struct ShownList<'a, Message> {
    list: ScrolledList<'a, Message>,
    scroller: Vec<usize>,
    /// The groups shown, by their ids, and the items shown, by their keys.
    groups: Vec<(Name, Vec<usize>)>,
    items: Vec<(Name, Vec<usize>)>,
    /// Whether a column of it is there.
    has_a_column: bool,
}

/// The names that are given more than once in `all`, each once.
fn given_twice<'n>(all: impl IntoIterator<Item = &'n Name>) -> impl Iterator<Item = &'n Name> {
    let (mut met, mut again) = (HashSet::new(), HashSet::new());
    all.into_iter()
        .filter(move |name| !met.insert(*name) && again.insert(*name))
}

impl<'a, Message: 'a> Child<'a, Message> {
    /// The mistakes in what `plan`, which this child made at `level`, shows of
    /// lists, each with the names of the part it is about.
    pub(crate) fn list_mistakes(
        &self,
        level: Level,
        plan: &household_layout::Plan,
    ) -> Vec<(Names, Mistake)> {
        let mut found = Vec::new();
        let mut lists: Vec<ShownList<'a, Message>> = Vec::new();
        let mut numbers = HashSet::new();
        // The depths of the lists' scrollers on the way down to the node being
        // visited. What is in a list in a list is not looked at: it is neither
        // the outer one's nor worth a word before that is mended.
        let mut scrollers: Vec<usize> = Vec::new();
        self.part.walk(level, plan, |visit| {
            let depth = visit.path.len();
            scrollers.retain(|at| *at < depth);
            if scrollers.len() > 1 {
                return;
            }
            let path = || visit.path.to_vec();
            if let Some(outer) = lists.last_mut() {
                match &visit.part.note().in_list {
                    Some(InList::Item(item, _)) => outer.items.push((item.key.clone(), path())),
                    Some(InList::Group(id)) => outer.groups.push((id.clone(), path())),
                    Some(InList::Column { .. }) => outer.has_a_column = true,
                    Some(InList::LeftOut(_)) | None => {}
                }
            }
            let Some(list) = &visit.part.note().list else {
                return;
            };
            if !numbers.insert(list.number()) {
                found.push((path(), Mistake::ListShownTwice));
            }
            if scrollers.is_empty() {
                lists.push(ShownList {
                    list: list.clone(),
                    scroller: path(),
                    groups: Vec::new(),
                    items: Vec::new(),
                    has_a_column: false,
                });
            } else {
                found.push((path(), Mistake::ListInAList));
            }
            scrollers.push(depth);
        });
        for shown in lists {
            let ids = &shown.list.groups;
            if !ids.is_empty() && !shown.has_a_column {
                found.push((shown.scroller.clone(), Mistake::ListNotInItsPage));
            }
            if let Some(second) = &shown.list.second {
                let mistake = if shown.list.has_rows {
                    Some(Mistake::RowsInTwoColumns)
                } else {
                    let begins = ids.iter().skip(1).any(|id| id == second);
                    (!begins).then_some(Mistake::SecondColumnAtNoGroup)
                };
                found.extend(mistake.map(|mistake| (shown.scroller.clone(), mistake)));
            }
            let items = shown.list.given_whole;
            if items > Mistake::MOST_ITEMS {
                found.push((shown.scroller.clone(), Mistake::TooManyItems { items }));
            }
            let mut again = |name: &Name, parts: &[(Name, Vec<usize>)]| {
                // Of two of one name, the last shown.
                let part = parts.iter().rfind(|(shown, _)| shown == name);
                let at = part.map_or(&shown.scroller, |(_, at)| at);
                found.push((at.clone(), Mistake::KeyGivenTwice));
            };
            for key in shown.list.items.given_twice() {
                again(key, &shown.items);
            }
            for id in given_twice(ids.iter()) {
                again(id, &shown.groups);
            }
        }
        let named = |(path, mistake): (Vec<usize>, _)| (self.names_at(level, &path), mistake);
        found.into_iter().map(named).collect()
    }

    /// What needs more width than the list's column it is in is said to come
    /// down to, in this child's tree at `level`: the items that do, or where
    /// none does, the column, for what else is in it.
    pub(crate) fn wider_than_their_columns(
        &self,
        level: Level,
        renderer: &Renderer,
    ) -> Vec<(Names, Mistake)> {
        let mut found = Vec::new();
        let needs = |part: &Part<'a, Message>, level, room| {
            part.measured_in(level, renderer, room).minimum.width
        };
        each_part(
            &self.part,
            level,
            Sides::NONE,
            &mut Vec::new(),
            &mut |column, level, room, path| {
                let Some(InList::Column { least: Some(least) }) = &column.note().in_list else {
                    return Below::Visited;
                };
                let least = least.pixels();
                let too_wide = |needs: f32| needs > least + FIT_EPSILON;
                let column_needs = needs(column, level, room);
                if !too_wide(column_needs) {
                    return Below::Visited;
                }
                let mut wide = Vec::new();
                each_part(
                    column,
                    level,
                    room,
                    &mut path.to_vec(),
                    &mut |part, level, room, path| {
                        if !matches!(part.note().in_list, Some(InList::Item(..))) {
                            return Below::Visited;
                        }
                        let needs = needs(part, level, room);
                        if too_wide(needs) {
                            wide.push((path.to_vec(), needs));
                        }
                        Below::PassedOver
                    },
                );
                if wide.is_empty() {
                    wide.push((path.to_vec(), column_needs));
                }
                found.extend(wide.into_iter().map(|(path, needs)| {
                    let names = self.names_at(level, &path);
                    (names, Mistake::WiderThanItsColumn { least, needs })
                }));
                Below::Visited
            },
        );
        found
    }
}

/// Whether [`each_part`] visits the parts in the one it was just at.
enum Below {
    Visited,
    PassedOver,
}

/// Call `visit` with `part`, which is at `path` and planned at `level`, and
/// with every part in it, but for what is in a part that `visit` says to pass
/// over: with each stage of an own root, whichever is shown, but of a family of
/// forms the one form that `level` has. Each is visited with the room beside it,
/// as planning hands down the `room` beside `part`
/// (`household_layout::Child::room_inside`).
fn each_part<'a, Message: 'a>(
    part: &Part<'a, Message>,
    level: Level,
    room: Sides,
    path: &mut Vec<usize>,
    visit: &mut impl FnMut(&Part<'a, Message>, Level, Sides, &[usize]) -> Below,
) {
    if matches!(visit(part, level, room, path), Below::PassedOver) {
        return;
    }
    let room_of = |step| part.room_inside(level, step, room);
    let mut below = |step: usize, part: &Part<'a, Message>, level: Level| {
        path.push(step);
        each_part(part, level, room_of(step), path, visit);
        path.pop();
    };
    match part.structure() {
        Structure::Leaf(_) => {}
        Structure::Composition(composition) => {
            for (step, part) in composition.children().iter().enumerate() {
                below(step, part, level);
            }
        }
        Structure::OwnRoot(own) => {
            for (step, stage) in own.stages().enumerate() {
                below(step, stage.part(), stage.level(level));
            }
        }
        Structure::Frame(frame) => below(0, frame.content(), level),
        Structure::Scroller(scroller) => below(0, scroller.content(), level),
        Structure::Forms(forms) => each_part(forms.select(level), level, room_of(0), path, visit),
    }
}

#[cfg(test)]
#[path = "layout_listed_tests.rs"]
mod tests;
