// SPDX-License-Identifier: GPL-3.0-only

//! A list where it is laid out (`crate::view::list`): its items' boxes, read
//! from the plan; the widget of its scroller, which keeps the reader's place;
//! and what the check of a view finds wrong in it.
use super::*;
use crate::focus::{
    FocusChangedNotice, FocusEffect, Follow, LeavesTheFocus, Look, ScrollProbe, ScrollTo,
    SkipListRows, TrackFocusMutated, Wanted, leaves_the_focus,
};
use crate::list_navigation::Axis;
use crate::list_state::{
    Boxes, Controls, FocusedRow, Items, Keyboard, KeyboardEffects, KeyboardInput, Reader, RowFocus,
    ScrolledList, Stop,
};
use crate::problem::Mistake;
use crate::said::Name;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::widget::Scrollable;
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Point, touch};
use std::cell::RefCell;
use std::collections::HashSet;

// A sample belongs to an immutable stage column. Its width is independent
// of the offer. Keep the answer through the engine's repeated measurements
// of that column, never across layouts (fonts and scale can change).
thread_local! {
    static PASS: Cell<Option<u64>> = const { Cell::new(None) };
    static NEXT: Cell<u64> = const { Cell::new(0) };
    #[cfg(test)]
    static PROBES: Cell<usize> = const { Cell::new(0) };
}

pub(super) struct Samples(Option<u64>);

impl Samples {
    pub(super) fn open() -> Self {
        let next = NEXT.get().wrapping_add(1);
        NEXT.set(next);
        Self(PASS.replace(Some(next)))
    }
}

impl Drop for Samples {
    fn drop(&mut self) {
        PASS.set(self.0);
    }
}

/// Widths that should agree between rows. A named slot ends the descent:
/// the text or controls inside it can differ without changing its width.
#[derive(Default)]
struct RowWidths {
    slots: Vec<(Option<crate::said::Width>, f32)>,
    least: f32,
}

impl RowWidths {
    // Measured text need not end on a whole pixel. Use the same
    // tolerance as the planner after adding the deficits to the floors.
    fn agrees_with(&self, other: &Self) -> bool {
        (self.least - other.least).abs() <= FIT_EPSILON
            && self.slots.len() == other.slots.len()
            && self
                .slots
                .iter()
                .zip(&other.slots)
                .all(|((a, x), (b, y))| a == b && (x - y).abs() <= FIT_EPSILON)
    }

    fn of<Message>(part: &Part<'_, Message>, level: Level, renderer: &Renderer) -> Self {
        let mut widths = Self::default();
        widths.least = widths.measure(part, level, renderer, Sides::NONE);
        widths
    }

    // Only the amount by which short words fall short of their named floor
    // needs adding. Keep the engine's own measurement for gaps, insets,
    // overhangs, fixed parts and caps.
    fn measure<Message>(
        &mut self,
        part: &Part<'_, Message>,
        level: Level,
        renderer: &Renderer,
        room: Sides,
    ) -> f32 {
        use crate::said::Width;
        if part.is_hidden(level) {
            return 0.0;
        }
        let words = part.note().words;
        let size = part.measured_in(level, renderer, room);
        let fixed = part.sharing().weight == 0.0;
        let natural = if fixed {
            size.preferred.width
        } else {
            size.minimum.width
        };
        if fixed || words.wide.is_some() {
            self.slots.push((words.width, natural));
            return natural;
        }
        let mut least = natural;
        match part.structure() {
            Structure::Composition(c) => {
                let row = c.arrangement() == Arrangement::Row;
                for (i, child) in c.children().iter().enumerate() {
                    let beside = part.room_inside(level, i, room);
                    let width = self.measure(child, level, renderer, beside);
                    if row {
                        let given = child.measured_in(level, renderer, beside);
                        let before = if child.sharing().weight == 0.0 {
                            given.preferred.width
                        } else {
                            given.minimum.width
                        };
                        least += (width - before).max(0.0);
                    } else {
                        least = least.max(width);
                    }
                }
            }
            Structure::Frame(frame) => {
                let inside = self.measure(
                    frame.content(),
                    level,
                    renderer,
                    part.room_inside(level, 0, room),
                );
                least = least.max(inside + frame.padding().x());
            }
            Structure::Forms(forms) => {
                least = least.max(self.measure(forms.select(level), level, renderer, room));
            }
            Structure::Leaf(_) | Structure::OwnRoot(_) | Structure::Scroller(_) => {
                if !matches!(words.width, Some(Width::Shrinks { .. })) {
                    self.slots.push((words.width, natural));
                }
            }
        }
        if let Some(Width::Shrinks { floor, .. }) = words.width {
            let floor = floor.pixels().min(part.sharing().cap);
            self.slots.push((words.width, floor));
            least = least.max(floor);
        }
        least
    }
}

impl<'a, Message: 'a> Child<'a, Message> {
    pub(crate) fn measured_by_row(self, row: Self, inset: f32) -> Self {
        let kept = RefCell::new(Vec::new());
        self.in_list(InList::Together)
            .with_measurement(move |level, renderer| {
                let pass = PASS.get();
                if pass.is_some()
                    && let Some((_, _, size)) = kept
                        .borrow()
                        .iter()
                        .find(|(p, l, _)| *p == pass && *l == level)
                {
                    return *size;
                }
                #[cfg(test)]
                PROBES.set(PROBES.get() + 1);
                let width = RowWidths::of(&row.part, level, renderer).least + inset;
                // A growing column in a vertical scroller takes the width offered
                // and its actual planned height. No row height is a shared floor.
                let size = Size::new(width, 0.0);
                let answer = MeasuredSize {
                    minimum: size,
                    preferred: size,
                };
                if pass.is_some() {
                    let mut kept = kept.borrow_mut();
                    kept.retain(|(p, _, _)| *p == pass);
                    kept.push((pass, level, answer));
                }
                answer
            })
    }
}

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
        Some(InList::Heading(mode)) => {
            found.heading(mode.clone(), reach());
            return;
        }
        Some(InList::Together) => {}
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
    /// The `Reader::layout_gen` last seen when settling `Keyboard::OnItsWay`,
    /// so wait limits count layouts rather than events within one layout.
    settled_layout_gen: u64,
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
            let mut reader = self.list.reader.borrow_mut();
            reader.position_headings(now.top);
            reader.moved_to(now.top);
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

    /// The row currently holding keyboard focus in a `.one_stop()` list, and
    /// whether the focused widget is a text input.
    fn find_focused(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> FindFocused {
        use crate::forward::InChild;
        let mut find = FindFocused {
            list: self.list.number(),
            ..FindFocused::default()
        };
        self.content
            .as_widget_mut()
            .operate_in(children, layout, renderer, &mut find);
        find
    }

    /// Unfocus every focusable stop inside built rows of this list (never
    /// headings or page controls outside rows).
    fn unfocus_rows(&mut self, children: &mut [Tree], layout: Layout<'_>, renderer: &Renderer) {
        use crate::forward::InChild;
        let mut op = UnfocusRows {
            list: self.list.number(),
            in_row: false,
        };
        self.content
            .as_widget_mut()
            .operate_in(children, layout, renderer, &mut op);
    }

    /// Which built rows of this `.one_stop()` list contain at least one
    /// focusable stop.
    fn rows_with_stops(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> HashSet<Name> {
        rows_with_stops_in(
            self.content.as_widget_mut(),
            self.list.number(),
            children,
            layout,
            renderer,
        )
    }

    /// Which built row of this `.one_stop()` list contains `point`, if any.
    fn row_at(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        point: Point,
    ) -> Option<Name> {
        use crate::forward::InChild;
        let mut find = FindRowAt {
            list: self.list.number(),
            point,
            found: None,
        };
        self.content
            .as_widget_mut()
            .operate_in(children, layout, renderer, &mut find);
        find.found
    }

    /// Carry out `effects` returned by `Reader::apply_keyboard`, `take_deferred`,
    /// or `settle_on_its_way`. Returns `(needs_a_view, captured)`.
    fn carry_out(
        &mut self,
        effects: KeyboardEffects,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        mut shell: Option<&mut Shell<'_, Message>>,
    ) -> (bool, bool) {
        let mut needs_a_view = effects.need_view;
        let captured = effects.capture_event;
        if effects.capture_event
            && let Some(shell) = shell.as_deref_mut()
        {
            shell.capture_event();
        }
        if effects.unfocus_rows {
            self.unfocus_rows(children, layout, renderer);
        }
        if effects.reveal_in_hand
            && let Some(shell) = shell.as_deref_mut()
        {
            shell.invalidate_layout();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
        if effects.claim_focus {
            crate::window::claim_list_focus(self.list.number());
            if let Some(shell) = shell.as_deref_mut() {
                crate::frames::redraw(shell, crate::frames::Kind::Change);
            }
        }
        if effects.focus_in_hand {
            needs_a_view |= self.settle_on_its_way(children, layout, renderer, shell, false);
        }
        (needs_a_view, captured)
    }

    /// Carry out any deferred effects produced outside the widget (`focus_in_hand`,
    /// `reconcile_in_hand`, `mounted`).
    fn flush_deferred(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: Option<&mut Shell<'_, Message>>,
    ) -> bool {
        let deferred = self.list.reader.borrow_mut().take_deferred();
        self.carry_out(deferred, children, layout, renderer, shell)
            .0
    }

    /// Drive `Keyboard::OnItsWay` through `Reader::settle_on_its_way` and carry
    /// out its effects. Returns whether the list needs a new view.
    fn settle_on_its_way(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: Option<&mut Shell<'_, Message>>,
        laid_out_anew: bool,
    ) -> bool {
        struct ListedTarget<'c, 't, 'l, 'r, Message> {
            content: &'c mut dyn Widget<Message, Theme, Renderer>,
            list: u64,
            children: &'t mut [Tree],
            layout: Layout<'l>,
            renderer: &'r Renderer,
            cached_stops: Option<HashSet<Name>>,
        }
        impl<Message> crate::list_state::SettleTarget for ListedTarget<'_, '_, '_, '_, Message> {
            fn focus_row(&mut self, key: &Name, target: &RowFocus) -> Option<bool> {
                focus_row_in(
                    self.content,
                    self.list,
                    self.children,
                    self.layout,
                    self.renderer,
                    key.clone(),
                    target.clone(),
                )
            }

            fn built_has_stop(&mut self, key: &Name) -> bool {
                let content = &mut *self.content;
                let list = self.list;
                let children = &mut *self.children;
                let layout = self.layout;
                let renderer = self.renderer;
                let stops = self.cached_stops.get_or_insert_with(|| {
                    rows_with_stops_in(content, list, children, layout, renderer)
                });
                stops.contains(key)
            }
        }

        let leaves_out = self.list.leaves_out();
        let reader = self.list.reader.clone();
        let mut target = ListedTarget {
            content: self.content.as_widget_mut(),
            list: self.list.number(),
            children,
            layout,
            renderer,
            cached_stops: None,
        };
        let effects = reader
            .borrow_mut()
            .settle_on_its_way(leaves_out, laid_out_anew, &mut target);
        self.carry_out(effects, children, layout, renderer, shell).0
    }

    /// Drive the one-stop keyboard state machine for `event`. Returns
    /// `(needs_a_view, suppress_show_focus)`.
    #[allow(clippy::too_many_arguments)]
    fn mind_one_stop(
        &mut self,
        last: &mut LastLayout,
        children: &mut [Tree],
        event: &Event,
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        pressed_row: Option<Name>,
    ) -> (bool, bool) {
        let leaves_out = self.list.leaves_out();
        let mut needs_a_view = self.flush_deferred(children, layout, renderer, Some(shell));
        let mut stepped = false;

        // 1. Pointer presses (inside a row or outside all rows).
        if is_pointer_press(event) {
            let input = match pressed_row {
                Some(key) => {
                    let find = self.find_focused(children, layout, renderer);
                    let focused_in_pressed = find.focused().filter(|f| f.row == key);
                    KeyboardInput::PressInRow {
                        key,
                        focused_in_pressed,
                    }
                }
                None => KeyboardInput::PressOutside,
            };
            let effects = self.list.reader.borrow_mut().apply_keyboard(input);
            let (more, _) = self.carry_out(effects, children, layout, renderer, Some(shell));
            needs_a_view |= more;
        }

        // 2. Navigation steps (Up, Down, Home, End, PageUp, PageDown).
        if !shell.is_event_captured()
            && let Some(step) = Axis::Vertical.list_step(event)
        {
            let accepts_step = matches!(
                self.list.reader.borrow().keyboard(),
                Keyboard::InHand {
                    is_text_input: false
                } | Keyboard::OnItsWay(_)
            );
            if accepts_step {
                let with_stops = self.rows_with_stops(children, layout, renderer);
                let candidate = self
                    .list
                    .reader
                    .borrow()
                    .step_candidate(step, |k| with_stops.contains(k));
                let effects = self
                    .list
                    .reader
                    .borrow_mut()
                    .apply_keyboard(KeyboardInput::Step(candidate));
                let (more, captured) =
                    self.carry_out(effects, children, layout, renderer, Some(shell));
                needs_a_view |= more;
                stepped |= captured;
            }
        }

        // 3. Observe current focus / settle `OnItsWay`.
        let current_gen = self.list.reader.borrow().layout_gen();
        let laid_out_anew = current_gen != last.settled_layout_gen;
        last.settled_layout_gen = current_gen;

        let is_on_its_way = matches!(self.list.reader.borrow().keyboard(), Keyboard::OnItsWay(_));
        if is_on_its_way {
            needs_a_view |=
                self.settle_on_its_way(children, layout, renderer, Some(shell), laid_out_anew);
        } else {
            let find = self.find_focused(children, layout, renderer);
            let effects = self
                .list
                .reader
                .borrow_mut()
                .apply_keyboard(KeyboardInput::Observe(find.focused()));
            let (more, _) = self.carry_out(effects, children, layout, renderer, Some(shell));
            needs_a_view |= more;
        }

        let in_hand_in_view = self.list.reader.borrow().in_hand_in_view(last.scrolled.top);
        if stepped && leaves_out && !in_hand_in_view {
            needs_a_view = true;
        }
        if leaves_out && self.list.reader.borrow().has_pending_jump() {
            needs_a_view = true;
        }
        let suppress_show_focus =
            stepped || matches!(self.list.reader.borrow().keyboard(), Keyboard::OnItsWay(_));
        (needs_a_view, suppress_show_focus)
    }

    /// Note which control has the focus, bring it into view where the keyboard or
    /// the application moved it there, and go on with Tab. The window is drawn
    /// after whatever moved the focus, so it is mostly done then. The answer is
    /// whether the list needs a view, with items built that are left out.
    #[allow(clippy::too_many_arguments)]
    fn mind_the_focus(
        &mut self,
        last: &mut LastLayout,
        children: &mut [Tree],
        event: &Event,
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        suppress_show_focus: bool,
    ) -> bool {
        use crate::forward::InChild;
        let leaves_out = self.list.leaves_out();
        let one_stop = self.list.one_stop;
        let pressed = tab(event).filter(|_| leaves_out && !one_stop && !shell.is_event_captured());
        let mut look = last.follow.heard(event, shell);
        let is_drawn = matches!(
            event,
            Event::Window(cosmic::iced::window::Event::RedrawRequested(_))
        );
        let is_seeking = !one_stop && self.list.reader.borrow().is_seeking().is_some();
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
        let shows =
            !suppress_show_focus && (has_moved && look == Look::Show || look == Look::Bring);
        let is_short = shows && self.show_focus(&controls, top, shell);
        if !leaves_out || one_stop {
            return is_short;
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

pub(super) struct NaturalSlots(pub(super) bool);

leaves_the_focus!(FindControls);
impl LeavesTheFocus for FindControls {
    fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(slots) = state.downcast_mut::<NaturalSlots>() {
            slots.0 = true;
        }
    }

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
        if self.list.one_stop && before.is_none() {
            self.list.reader.borrow_mut().mounted();
        }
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
        let (follow, sent, settled_layout_gen) = before.map_or_else(Default::default, |before| {
            (before.follow, before.sent, before.settled_layout_gen)
        });
        self.boxes
            .position_headings(scrolled.top, scrolled.view.height);
        last.0 = Some(LastLayout {
            scrolled,
            due: true,
            follow,
            sent,
            settled_layout_gen,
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
        let mut last = last.and_then(|last| last.0.as_mut());

        if !self.list.one_stop {
            let look = last.as_mut().map_or(Look::No, |last| {
                last.follow.operated(operation, layout.bounds())
            });
            self.content
                .as_widget_mut()
                .operate_in(children, layout, renderer, operation);
            if self.boxes.has_sticky
                && let Some(last) = last.as_mut()
            {
                self.read(last, children, layout, renderer);
            }
            if look == Look::Note {
                let controls = self.controls(children, layout, renderer);
                self.list.reader.borrow_mut().focus_moved(&controls, false);
            }
            return;
        }

        // Carry out any pre-widget effects (e.g. `unfocus_rows` from
        // `focus_in_hand` or `reconcile_in_hand`) before observing or probing.
        let _ = self.flush_deferred(children, layout, renderer, None);

        // Window-wide focus-mutation notification sent by `Host::operate` or
        // `finish_claimed_list_focus`.
        let mut notice = FocusChangedNotice::default();
        operation.custom(None, layout.bounds(), &mut notice);
        if notice.0 {
            let find = self.find_focused(children, layout, renderer);
            let effects = self
                .list
                .reader
                .borrow_mut()
                .apply_keyboard(KeyboardInput::FocusOperation(find.focused()));
            let _ = self.carry_out(effects, children, layout, renderer, None);
            return;
        }

        let mut effect = FocusEffect::default();
        operation.custom(None, layout.bounds(), &mut effect);
        let _ = last.as_mut().map_or(Look::No, |last| {
            last.follow.operated(operation, layout.bounds())
        });

        match effect {
            FocusEffect::Leaves => {
                self.content
                    .as_widget_mut()
                    .operate_in(children, layout, renderer, operation);
            }
            FocusEffect::Lends => {
                self.content
                    .as_widget_mut()
                    .operate_in(children, layout, renderer, operation);
                let effects = self
                    .list
                    .reader
                    .borrow_mut()
                    .apply_keyboard(KeyboardInput::FocusLent);
                let _ = self.carry_out(effects, children, layout, renderer, None);
            }
            FocusEffect::GivesBack => {
                self.content
                    .as_widget_mut()
                    .operate_in(children, layout, renderer, operation);
                let controls = self.controls(children, layout, renderer);
                self.list.reader.borrow_mut().focus_moved(&controls, false);
                let find = self.find_focused(children, layout, renderer);
                let effects = self
                    .list
                    .reader
                    .borrow_mut()
                    .apply_keyboard(KeyboardInput::FocusReturned(find.focused()));
                let _ = self.carry_out(effects, children, layout, renderer, None);
            }
            FocusEffect::MayMove | FocusEffect::Moves => {
                let mut watch = TrackFocusMutated {
                    inner: operation,
                    mutated: false,
                };
                self.content
                    .as_widget_mut()
                    .operate_in(children, layout, renderer, &mut watch);
                if watch.mutated {
                    let find = self.find_focused(children, layout, renderer);
                    let effects = self
                        .list
                        .reader
                        .borrow_mut()
                        .apply_keyboard(KeyboardInput::FocusOperation(find.focused()));
                    let _ = self.carry_out(effects, children, layout, renderer, None);
                }
            }
        }
        if self.boxes.has_sticky
            && let Some(last) = last.as_mut()
        {
            self.read(last, children, layout, renderer);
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
        let mut swallowed = false;
        let mut pressed_row = None;
        let mut deferred_needs_view = false;
        if self.list.one_stop {
            deferred_needs_view = self.flush_deferred(children, layout, renderer, Some(shell));
            if !shell.is_event_captured() && crate::keyboard_target::activation(event).is_some() {
                let effects = self
                    .list
                    .reader
                    .borrow_mut()
                    .apply_keyboard(KeyboardInput::ActivationKey);
                let (more, captured) =
                    self.carry_out(effects, children, layout, renderer, Some(shell));
                deferred_needs_view |= more;
                swallowed = captured;
            }
            if is_pointer_press(event)
                && !shell.is_event_captured()
                && let Some(point) = cursor.position()
                && layout.bounds().contains(point)
            {
                let scroll_top = match last.as_mut() {
                    Some(last) => {
                        self.read(last, children, layout, renderer);
                        last.scrolled.top
                    }
                    None => 0.0,
                };
                let in_content = Point::new(point.x, point.y + scroll_top);
                if !self
                    .boxes
                    .over_heading(in_content - Vector::new(layout.bounds().x, layout.bounds().y))
                {
                    pressed_row = self.row_at(children, layout, renderer, in_content);
                }
            }
        }
        if !swallowed {
            self.content.as_widget_mut().update_in(
                children, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
        let Some(last) = last else {
            return;
        };
        self.read(last, children, layout, renderer);
        // A layout can send nothing, so what it changed is sent here too: the
        // window is drawn after every layout, and that is an event.
        let (one_stop_needs_view, suppress_show_focus) = if self.list.one_stop {
            let (more, suppress) =
                self.mind_one_stop(last, children, event, layout, renderer, shell, pressed_row);
            (deferred_needs_view || more, suppress)
        } else {
            (false, false)
        };
        let needs_a_view = one_stop_needs_view
            || self.mind_the_focus(
                last,
                children,
                event,
                layout,
                renderer,
                shell,
                suppress_show_focus,
            );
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

/// Whether `event` is a pointer press (left mouse, right mouse, or touch).
fn is_pointer_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left | mouse::Button::Right
        )) | Event::Touch(touch::Event::FingerPressed { .. })
    )
}

/// Marker asked of an `Operation` by [`ListedItem`] to see whether it is an
/// internal list operation that must visit every built row.
struct SeeAllRows(bool);

/// Row boundary notifications emitted to internal list operations that opted
/// into [`SeeAllRows`].
enum RowVisit {
    Enter(u64, Name),
    Leave,
}

/// One built row of a `.one_stop()` list: marks row boundaries for internal
/// list operations and hides the focus stops of every row except the row in
/// hand.
///
/// Neither `Declarer` (absent on rows without a menu), nor `KeepsState` (a
/// temporary workaround for named widgets that wraps every named part and is
/// omitted outside a view's keys), nor `ToldAsAnItem` (`a11y`-only) is present
/// on every one-stop row, so this wrapper is the one layer added for them.
pub(super) struct ListedItem<'a, Message> {
    content: Element<'a, Message>,
    list: u64,
    key: Name,
    reader: Rc<RefCell<Reader>>,
}

impl<'a, Message> ListedItem<'a, Message> {
    pub(super) fn new(
        content: Element<'a, Message>,
        list: u64,
        key: Name,
        reader: Rc<RefCell<Reader>>,
    ) -> Self {
        Self {
            content,
            list,
            key,
            reader,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for ListedItem<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, draw, update, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        use crate::forward::InChild;
        let bounds = layout.bounds();
        let mut skip = SkipListRows {
            list: self.list,
            skip: false,
        };
        operation.custom(None, bounds, &mut skip);
        if skip.skip {
            return;
        }
        let mut see_all = SeeAllRows(false);
        operation.custom(None, bounds, &mut see_all);
        if see_all.0 {
            let mut enter = RowVisit::Enter(self.list, self.key.clone());
            operation.custom(None, bounds, &mut enter);
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                operation,
            );
            let mut leave = RowVisit::Leave;
            operation.custom(None, bounds, &mut leave);
            return;
        }
        let mut wanted = Wanted::default();
        operation.custom(None, bounds, &mut wanted);
        let is_in_hand = self.reader.borrow().in_hand() == Some(&self.key);
        if is_in_hand || wanted.0.is_some() {
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                operation,
            );
        } else {
            let mut hidden = HideFocusables(operation);
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                &mut hidden,
            );
        }
    }
}

/// Forwards every operation except `focusable` and `text_input` for rows that
/// are not in hand, so controls in other rows are never Tab stops.
struct HideFocusables<'o>(&'o mut dyn widget::Operation);

impl widget::Operation for HideFocusables<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        self.0
            .traverse(&mut |operation| operate(&mut HideFocusables(operation)));
    }
    fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        self.0.container(id, bounds);
    }
    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        self.0.scrollable(id, bounds, content, translation, state);
    }
    fn text(&mut self, id: Option<&widget::Id>, bounds: Rectangle, text: &str) {
        self.0.text(id, bounds, text);
    }
    fn custom(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn std::any::Any,
    ) {
        self.0.custom(id, bounds, state);
    }
    fn set_window_id(&mut self, id: cosmic::iced::window::Id) {
        self.0.set_window_id(id);
    }
    fn pre_operation(&mut self, id: Option<&widget::Id>) {
        self.0.pre_operation(id);
    }
}

/// Finds which row (if any) currently holds keyboard focus and whether the
/// focused widget is a text input (so keys typed in a rename field stay there).
#[derive(Default)]
struct FindFocused {
    list: u64,
    current_row: Option<Name>,
    focused_row: Option<Name>,
    focused_id: Option<widget::Id>,
    focused_bounds: Option<Rectangle>,
    text_inputs: Vec<(Option<widget::Id>, Rectangle)>,
}

impl FindFocused {
    fn focused(&self) -> Option<FocusedRow> {
        let row = self.focused_row.clone()?;
        Some(FocusedRow {
            row,
            is_text_input: self.focused_is_text_input(),
        })
    }

    fn focused_is_text_input(&self) -> bool {
        let Some(bounds) = self.focused_bounds else {
            return false;
        };
        self.text_inputs.iter().any(|(id, text_bounds)| {
            (self.focused_id.is_some() && *id == self.focused_id) || *text_bounds == bounds
        })
    }
}

leaves_the_focus!(FindFocused);
impl LeavesTheFocus for FindFocused {
    fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(see) = state.downcast_mut::<SeeAllRows>() {
            see.0 = true;
        } else if let Some(visit) = state.downcast_ref::<RowVisit>() {
            match visit {
                RowVisit::Enter(list, key) if *list == self.list => {
                    self.current_row = Some(key.clone());
                }
                RowVisit::Enter(_, _) => {}
                RowVisit::Leave => self.current_row = None,
            }
        }
    }

    fn text_input(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        self.text_inputs.push((id.cloned(), bounds));
    }

    fn focusable(&mut self, id: Option<&widget::Id>, bounds: Rectangle, has_focus: bool) {
        if has_focus {
            self.focused_row = self.current_row.clone();
            self.focused_id = id.cloned();
            self.focused_bounds = Some(bounds);
        }
    }
}

/// Focuses `target` inside the built row `key` of `list` and unfocuses every
/// other stop inside built rows of `list`, leaving headings and page controls
/// outside rows untouched. Returns `Some(is_text_input)` on success.
fn focus_row_in<Message>(
    content: &mut dyn Widget<Message, Theme, Renderer>,
    list: u64,
    children: &mut [Tree],
    layout: Layout<'_>,
    renderer: &Renderer,
    key: Name,
    target: RowFocus,
) -> Option<bool> {
    use crate::forward::InChild;
    let mut focus = FocusRow::new(list, key, target);
    content.operate_in(children, layout, renderer, &mut focus);
    if let Some(id) = focus.focused_id.as_ref() {
        let is_text_input = focus.focused_is_text_input();
        crate::window::focus_moved(id.as_ref());
        Some(is_text_input)
    } else {
        None
    }
}

/// Which built rows of `list` contain at least one focusable stop.
fn rows_with_stops_in<Message>(
    content: &mut dyn Widget<Message, Theme, Renderer>,
    list: u64,
    children: &mut [Tree],
    layout: Layout<'_>,
    renderer: &Renderer,
) -> HashSet<Name> {
    use crate::forward::InChild;
    let mut find = FindRowsWithStops {
        list,
        current_row: None,
        with_stops: HashSet::new(),
    };
    content.operate_in(children, layout, renderer, &mut find);
    find.with_stops
}

/// Gives keyboard focus to `target` (the first stop or a named control) inside
/// `row` and unfocuses every other stop inside built rows of `list`.
struct FocusRow {
    list: u64,
    row: Name,
    target: RowFocus,
    current_row: Option<Name>,
    focused_id: Option<Option<widget::Id>>,
    focused_bounds: Option<Rectangle>,
    text_inputs: Vec<(Option<widget::Id>, Rectangle)>,
}

impl FocusRow {
    fn new(list: u64, row: Name, target: RowFocus) -> Self {
        Self {
            list,
            row,
            target,
            current_row: None,
            focused_id: None,
            focused_bounds: None,
            text_inputs: Vec::new(),
        }
    }

    fn focused_is_text_input(&self) -> bool {
        let Some(bounds) = self.focused_bounds else {
            return false;
        };
        let focused_id = self.focused_id.as_ref().and_then(Option::as_ref);
        self.text_inputs.iter().any(|(id, text_bounds)| {
            (focused_id.is_some() && id.as_ref() == focused_id) || *text_bounds == bounds
        })
    }
}

impl widget::Operation for FocusRow {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        operate(self);
    }

    fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(see) = state.downcast_mut::<SeeAllRows>() {
            see.0 = true;
        } else if let Some(visit) = state.downcast_ref::<RowVisit>() {
            match visit {
                RowVisit::Enter(list, key) if *list == self.list => {
                    self.current_row = Some(key.clone());
                }
                RowVisit::Enter(..) | RowVisit::Leave => self.current_row = None,
            }
        }
    }

    fn text_input(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        _: &mut dyn operation::TextInput,
    ) {
        self.text_inputs.push((id.cloned(), bounds));
    }

    fn focusable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        let Some(current) = &self.current_row else {
            return;
        };
        let in_target_row = current == &self.row;
        let matches_target = match &self.target {
            RowFocus::Row => true,
            RowFocus::Control(wanted) => id == Some(wanted),
        };
        if in_target_row && matches_target && self.focused_id.is_none() {
            state.focus();
            self.focused_id = Some(id.cloned());
            self.focused_bounds = Some(bounds);
        } else {
            state.unfocus();
        }
    }
}

/// Unfocuses every stop inside built rows of `list`, leaving headings and page
/// controls outside rows untouched.
struct UnfocusRows {
    list: u64,
    in_row: bool,
}

impl widget::Operation for UnfocusRows {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation)) {
        operate(self);
    }

    fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(see) = state.downcast_mut::<SeeAllRows>() {
            see.0 = true;
        } else if let Some(visit) = state.downcast_ref::<RowVisit>() {
            match visit {
                RowVisit::Enter(list, _) if *list == self.list => self.in_row = true,
                RowVisit::Enter(..) | RowVisit::Leave => self.in_row = false,
            }
        }
    }

    fn focusable(
        &mut self,
        _: Option<&widget::Id>,
        _: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if self.in_row {
            state.unfocus();
        }
    }
}

/// Finds which built rows of `list` contain at least one focusable stop.
struct FindRowsWithStops {
    list: u64,
    current_row: Option<Name>,
    with_stops: HashSet<Name>,
}

leaves_the_focus!(FindRowsWithStops);
impl LeavesTheFocus for FindRowsWithStops {
    fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(see) = state.downcast_mut::<SeeAllRows>() {
            see.0 = true;
        } else if let Some(visit) = state.downcast_ref::<RowVisit>() {
            match visit {
                RowVisit::Enter(list, key) if *list == self.list => {
                    self.current_row = Some(key.clone());
                }
                RowVisit::Enter(..) | RowVisit::Leave => self.current_row = None,
            }
        }
    }

    fn focusable(&mut self, _: Option<&widget::Id>, _: Rectangle, _: bool) {
        if let Some(key) = &self.current_row {
            self.with_stops.insert(key.clone());
        }
    }
}

/// Finds the built row of `list` whose laid-out bounds contain `point`.
struct FindRowAt {
    list: u64,
    point: Point,
    found: Option<Name>,
}

leaves_the_focus!(FindRowAt);
impl LeavesTheFocus for FindRowAt {
    fn custom(&mut self, _: Option<&widget::Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(see) = state.downcast_mut::<SeeAllRows>() {
            see.0 = true;
        } else if self.found.is_none()
            && let Some(RowVisit::Enter(list, key)) = state.downcast_ref::<RowVisit>()
            && *list == self.list
            && bounds.contains(self.point)
        {
            self.found = Some(key.clone());
        }
    }
}

/// Collects every built item of any `.one_stop()` list in a laid-out stage
/// that contains no focusable widget (`Mistake::RowWithNoStop`).
#[derive(Default)]
struct CheckOneStopRows {
    stack: Vec<(u64, Name, usize)>,
    missing: Vec<(u64, Name)>,
}

leaves_the_focus!(CheckOneStopRows);
impl LeavesTheFocus for CheckOneStopRows {
    fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(see) = state.downcast_mut::<SeeAllRows>() {
            see.0 = true;
        } else if let Some(visit) = state.downcast_ref::<RowVisit>() {
            match visit {
                RowVisit::Enter(list, key) => self.stack.push((*list, key.clone(), 0)),
                RowVisit::Leave => {
                    if let Some((list, key, stops)) = self.stack.pop()
                        && stops == 0
                    {
                        self.missing.push((list, key));
                    }
                }
            }
        }
    }

    fn focusable(&mut self, _: Option<&widget::Id>, _: Rectangle, _: bool) {
        if let Some((_, _, stops)) = self.stack.last_mut() {
            *stops += 1;
        }
    }
}

/// Checks every built item of any `.one_stop()` list in `widget` for at least
/// one focusable control, returning `(list_number, key)` for any that lacks one.
pub(super) fn check_one_stop_rows<Message>(
    widget: &mut dyn Widget<Message, Theme, Renderer>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
) -> Vec<(u64, Name)> {
    let mut check = CheckOneStopRows::default();
    widget.operate(tree, layout, renderer, &mut check);
    check.missing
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
        no_stop_items: &[(u64, Name)],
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
                    Some(InList::LeftOut(_) | InList::Together | InList::Heading(_)) | None => {}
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
            if shown.list.one_stop {
                for (_, key) in no_stop_items
                    .iter()
                    .filter(|(list, _)| *list == shown.list.number())
                {
                    let part = shown.items.iter().find(|(shown_key, _)| shown_key == key);
                    let at = part.map_or(&shown.scroller, |(_, at)| at);
                    found.push((at.clone(), Mistake::RowWithNoStop));
                }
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
                if matches!(column.note().in_list, Some(InList::Together)) {
                    let arrangement = path.last().copied().unwrap_or_default() + 1;
                    let mut sample: Option<RowWidths> = None;
                    each_part(
                        column,
                        level,
                        room,
                        &mut path.to_vec(),
                        &mut |part, level, _, path| {
                            if !matches!(part.note().in_list, Some(InList::Item(..))) {
                                return Below::Visited;
                            }
                            let widths = RowWidths::of(part, level, renderer);
                            if let Some(first) = &sample {
                                if !first.agrees_with(&widths) {
                                    found.push((
                                        self.names_at(level, path),
                                        Mistake::DifferentRowWidth {
                                            arrangement,
                                            expected: first.least,
                                            actual: widths.least,
                                        },
                                    ));
                                }
                            } else {
                                sample = Some(widths);
                            }
                            Below::PassedOver
                        },
                    );
                }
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

#[cfg(test)]
mod together {
    use super::*;
    use crate::test_renderer::renderer;
    use crate::view::part_tests::block;
    use crate::view::{
        ColumnWidth, Group, IntoPart, Kind, Label, ListState, Part as Row, Rows, View, list,
        measures, row, stages,
    };

    fn arrangements(label: &str, end: f32) -> [Row<'_, ()>; 2] {
        let line = row(
            Kind::RowList,
            [Label::new(label).named("wide"), block(end, 20.0).into()],
        );
        [
            line,
            row(
                Kind::RowList,
                [Label::new(label).shrinks_to(measures::RAIL).named("narrow")],
            ),
        ]
    }

    fn view<'a>(
        state: &ListState,
        names: &'a imbl::Vector<String>,
        made: &'a Cell<usize>,
    ) -> View<'a, ()> {
        let group = Group::alike(Kind::RowList, "wood")
            .sticky_heading(block(80.0, 20.0))
            .rows(Rows::of(names, |s| s.clone()), |name| {
                made.set(made.get() + 1);
                arrangements(name, 40.0)
            });
        let rows = list(state, |_| ())
            .groups([group])
            .in_one_column(ColumnWidth::between(measures::RAIL, measures::SEARCH));
        stages([] as [Row<'_, ()>; 0], rows)
    }

    #[test]
    fn short_and_long_samples_choose_together() {
        let renderer = renderer();
        let state = ListState::new();
        let made = Cell::default();
        let mut names = imbl::vector![
            "Fir".to_owned(),
            "A very long name for a small tree".to_owned(),
            "Ash".to_owned()
        ];
        for count in [3, 2] {
            let view = view(&state, &names, &made);
            for (width, suffix) in [(190.0, "/narrow"), (220.0, "/wide")] {
                let room = Size::new(width, 120.0);
                let boxes = view.shown(&renderer, room).boxes();
                assert_eq!(
                    boxes
                        .iter()
                        .filter(|(path, _)| path.ends_with(suffix))
                        .count(),
                    count,
                    "{boxes:?}"
                );
                assert_eq!(view.problems(&renderer, room), []);
            }
            drop(view);
            names.pop_front();
        }
    }

    #[test]
    fn a_different_fixed_part_is_named_even_in_an_unshown_stage() {
        let state = ListState::new();
        let group = Group::alike(Kind::RowList, "wood").items(
            [("ash", 40.0), ("elm", 60.0)],
            |(name, _)| *name,
            |(name, end)| arrangements(name, end),
        );
        let list = list(&state, |_| ()).whole().groups([group]);
        let view = stages(
            [] as [Row<'_, ()>; 0],
            list.in_one_column(ColumnWidth::up_to(measures::SEARCH)),
        );
        let found = view.problems(&renderer(), Size::new(170.0, 100.0));
        assert!(
            found.iter().any(|p| p.part.ends_with("/elm")
                && matches!(p.mistake, Mistake::DifferentRowWidth { arrangement: 1, .. })),
            "{found:?}"
        );
    }

    #[test]
    fn one_sample_per_stage_whatever_the_length() {
        let renderer = renderer();
        let cost = |n: usize| {
            let mut state = ListState::new();
            let names = (0..n).map(|i| format!("oak-{i}")).collect();
            let made = Cell::default();
            let list = ScrolledList::new(&state, |_| ());
            list.reader
                .borrow_mut()
                .laid_out(Rc::new(Boxes::default()), 80.0, 0.0);
            let mut counts = Vec::new();
            for at in [0, n / 2] {
                state.reveal(format!("oak-{at}"), crate::view::Reveal::Start);
                made.set(0);
                let view = view(&state, &names, &made);
                for width in [190.0, 220.0] {
                    PROBES.set(0);
                    assert!(
                        view.shown(&renderer, Size::new(width, 80.0))
                            .stage()
                            .is_some()
                    );
                    assert_eq!(PROBES.get(), 2);
                }
                counts.push(made.get());
            }
            counts
        };
        assert_eq!(cost(10), cost(10_000));
    }
}

#[cfg(test)]
mod headings {
    use super::*;
    use crate::view::{
        ColumnWidth, Group, IntoPart, Kind, Leaf, ListState, Part as Row, Reveal, Rows, Value,
        list, measures, row, stages,
    };
    use crate::window::fixture::{Mounted, blank};

    const ROOM: Size = Size::new(340.0, 150.0);

    #[derive(Clone, Value)]
    struct Button(String, u16);

    impl<'a> Leaf<'a, String> for Button {
        fn view(&self, _: Level) -> Element<'a, String> {
            let button = blank(
                widget::Id::new(self.0.clone()),
                100.0,
                f32::from(self.1),
                Some(self.0.clone()),
            );
            if self.0.contains('-') {
                cosmic::iced::widget::mouse_area(button)
                    .on_enter("over a row".into())
                    .on_scroll(|_| "row wheel".into())
                    .into()
            } else {
                button
            }
        }
    }

    #[derive(Default)]
    struct Look {
        scroll: Option<f32>,
        tops: Vec<f32>,
        stops: Vec<(widget::Id, Rectangle)>,
        focused: Option<widget::Id>,
    }

    impl Operation for Look {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }

        fn scrollable(
            &mut self,
            _: Option<&widget::Id>,
            _: Rectangle,
            _: Rectangle,
            at: Vector,
            state: &mut dyn operation::Scrollable,
        ) {
            self.tops.push(at.y);
            if let Some(y) = self.scroll {
                state.scroll_to(AbsoluteOffset {
                    x: None,
                    y: Some(y),
                });
            }
        }

        fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
            if let Some(all) = state.downcast_mut::<SeeAllRows>() {
                all.0 = true;
            }
        }

        fn focusable(
            &mut self,
            id: Option<&widget::Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if let Some(id) = id {
                self.stops.push((id.clone(), bounds));
                if state.is_focused() {
                    self.focused = Some(id.clone());
                }
            }
        }
    }

    impl Look {
        fn at(&self, name: &str) -> Rectangle {
            let found: Vec<_> = self
                .stops
                .iter()
                .filter(|(id, _)| id == &widget::Id::new(name.to_owned()))
                .collect();
            assert_eq!(found.len(), 1, "{name} in {:?}", self.stops);
            found[0].1 - Vector::new(0.0, self.tops[0])
        }
    }

    type Page<'a> = dyn Fn() -> Element<'static, String> + 'a;

    fn look(window: &mut Mounted, page: &Page<'_>, scroll: Option<f32>) -> Look {
        if scroll.is_some() {
            window.operate(
                page,
                &mut Look {
                    scroll,
                    ..Look::default()
                },
            );
        }
        for _ in 0..3 {
            window.frame(page, std::time::Instant::now());
        }
        let mut read = Look::default();
        window.operate(page, &mut read);
        read
    }

    fn group(name: &'static str, height: u16) -> Group<'static, String> {
        Group::new(Kind::RowList, name)
            .sticky_heading(Button(name.into(), height))
            .items(
                0..18,
                move |n| format!("{name}-{n}"),
                move |n| Button(format!("{name}-{n}"), 24),
            )
    }

    fn width() -> ColumnWidth {
        ColumnWidth::between(measures::RAIL, measures::SEARCH)
    }

    fn page(part: impl Into<Row<'static, String>>) -> Element<'static, String> {
        stages([] as [Row<'_, String>; 0], part.into()).into()
    }

    #[test]
    fn pushed_to_the_next_group_and_too_tall_to_stick() {
        let state = ListState::new();
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([group("ash", 50), group("oak", 51)])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let at = look(&mut window, &show, Some(100.0));
        assert_eq!(at.at("ash").y, 0.0);
        let next = at.at("oak").y + at.tops[0];
        let pushed = look(&mut window, &show, Some(next - 10.0));
        assert_eq!(pushed.at("ash").y, -40.0);
        assert_eq!(pushed.at("oak").y, 10.0);
        assert_eq!(
            look(&mut window, &show, Some(next + 90.0)).at("oak").y,
            -90.0
        );
    }

    #[test]
    fn each_column_and_each_list_has_its_own_heading() {
        let mut window = Mounted::new(Size::new(660.0, ROOM.height));
        let mut left = ListState::new();
        let right = ListState::new();
        let both = || {
            page(
                list(&left, |_| String::new())
                    .groups([group("ash", 20), group("oak", 30)])
                    .in_two_columns("oak", width()),
            )
        };
        let shown = look(&mut window, &both, Some(100.0));
        assert_eq!(shown.at("ash").y, 0.0);
        assert_eq!(shown.at("oak").y, 0.0);
        assert!(shown.at("ash").x < shown.at("oak").x);
        left.reveal("ash-8", Reveal::Start);
        let beside = || {
            page(row(
                Kind::GroupSeparate,
                [(&left, "ash"), (&right, "oak")].map(|(state, name)| {
                    list(state, |_| String::new())
                        .groups([group(name, 20)])
                        .in_one_column(width())
                        .grows()
                        .named(name)
                }),
            ))
        };
        let shown = look(&mut window, &beside, None);
        assert!(shown.tops[0] > 100.0);
        assert_eq!(shown.tops[1], 0.0);
        assert_eq!(shown.at("ash").y, 0.0);
        assert_eq!(shown.at("oak").y + shown.tops[0], 0.0);

        // A root boundary does not change the owner. The outer list
        // scrolls its whole row, the inner one just its own items.
        let mut outer = ListState::new();
        let mut inner = ListState::new();
        outer.reveal("nested", Reveal::Start);
        inner.reveal("fir-7", Reveal::Start);
        let nested = || {
            let inside = list(&inner, |_| String::new())
                .groups([group("fir", 16)])
                .in_one_column(width())
                .up_to(crate::view::Extent::lines(4));
            let root = crate::view::own_root([] as [Row<'_, String>; 0], inside.named("inside"));
            let holder = Group::new(Kind::RowList, "holder")
                .sticky_heading(Button("holder".into(), 24))
                .items(["nested"], |s| *s, move |_| root.clone());
            page(
                list(&outer, |_| String::new())
                    .groups([group("ash", 20), holder, group("elm", 20)])
                    .in_one_column(width()),
            )
        };
        let shown = look(&mut window, &nested, None);
        let [inner_top, outer_top] = shown.tops[..] else {
            panic!("two scrollers")
        };
        assert!(inner_top > 100.0 && outer_top > 400.0);
        assert_eq!(shown.at("holder").y + inner_top - outer_top, 0.0);
        assert_eq!(shown.at("fir").y - outer_top, 24.0);
        assert_eq!(shown.at("fir-7").y - outer_top, 40.0);
    }

    #[test]
    fn folding_and_opening_at_the_heading_and_filtering_everything() {
        let state = ListState::new();
        let folded = Cell::new(false);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([
                        group("ash", 20),
                        group("oak", 20).folded(folded.get()),
                        group("elm", 20),
                    ])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let start = look(&mut window, &show, None).at("oak").y;
        assert_eq!(
            look(&mut window, &show, Some(start + 170.0)).at("oak").y,
            0.0
        );
        folded.set(true);
        let closed = look(&mut window, &show, None);
        assert_eq!(closed.tops[0], start);
        assert!(closed.at("elm").y < ROOM.height);
        folded.set(false);
        let again = look(&mut window, &show, None);
        assert_eq!(again.tops[0], start);
        assert_eq!(again.at("oak").y, 0.0);

        let rows = imbl::vector!["one", "two"];
        for visible in [true, false] {
            for sticky in [true, false] {
                let built = Cell::new(0);
                let heading = Button("oak".into(), 20);
                let group = Group::new(Kind::RowList, "oak");
                let group = if sticky {
                    group.sticky_heading(heading)
                } else {
                    group.heading(heading)
                };
                let group = group
                    .rows(
                        Rows::of(&rows, |n| *n).shown_by(&visible, |v, _| *v),
                        |_| {
                            built.set(built.get() + 1);
                            Button("row".into(), 24)
                        },
                    )
                    .folded(true);
                let list = list(&state, |_| String::new()).whole().groups([group]);
                let view = stages([] as [Row<'_, String>; 0], list.in_one_column(width()));
                let boxes = view.shown(&crate::test_renderer::renderer(), ROOM).boxes();
                assert_eq!(
                    boxes.iter().any(|(path, _)| path.ends_with("/oak")),
                    visible,
                    "{boxes:?}"
                );
                assert_eq!(built.get(), 0);
            }
        }
    }

    #[test]
    fn the_first_uncovered_row_keeps_its_place_when_a_heading_grows() {
        let state = ListState::new();
        let height = Cell::new(20);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([group("oak", height.get())])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let before = look(&mut window, &show, Some(143.0));
        height.set(40);
        let after = look(&mut window, &show, None);
        assert_eq!(before.at("oak-5").y - 20.0, after.at("oak-5").y - 40.0);
        assert_eq!(after.at("oak").y, 0.0);
    }

    #[test]
    fn a_search_hit_named_focus_and_an_arrow_clear_the_heading() {
        let state = RefCell::new(ListState::new());
        let show = || {
            page(
                list(&state.borrow(), |_| String::new())
                    .one_stop()
                    .groups([group("oak", 40)])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        state.borrow_mut().reveal("oak-12", Reveal::Start);
        assert_eq!(look(&mut window, &show, None).at("oak-12").y, 40.0);
        state.borrow_mut().reveal("oak-11", Reveal::Nearest);
        assert_eq!(look(&mut window, &show, None).at("oak-11").y, 40.0);
        let id = widget::Id::new("oak-9");
        state
            .borrow_mut()
            .focus_in_hand("oak-9", RowFocus::Control(id.clone()));
        let focused = look(&mut window, &show, None);
        assert_eq!(focused.focused, Some(id));
        assert_eq!(focused.at("oak-9").y, 40.0);
        window.key(&show, cosmic::iced::keyboard::key::Named::ArrowUp);
        let up = look(&mut window, &show, None);
        assert_eq!(up.focused, Some(widget::Id::new("oak-8")));
        assert_eq!(up.at("oak-8").y, 40.0);
    }

    #[test]
    fn one_button_at_the_top_over_a_row() {
        let mut state = ListState::new();
        state.reveal("oak-9", Reveal::Start);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .one_stop()
                    .groups([group("oak", 40)])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let shown = look(&mut window, &show, None);
        assert!(shown.tops[0] > 150.0);
        let at = shown.at("oak").center();
        assert!(shown.at("oak-8").contains(at));
        assert!(
            window
                .point(&show, shown.at("oak-9").center())
                .iter()
                .any(|m| m == "over a row")
        );
        assert!(!window.point(&show, at).iter().any(|m| m == "over a row"));
        assert_eq!(window.click(&show), ["oak"]);
        assert_eq!(look(&mut window, &show, None).tops, shown.tops);
        #[cfg(feature = "a11y")]
        {
            use iced_accessibility::accesskit::{Node, NodeId, Role};
            let _context = crate::window::Context::default().enter();
            let mut view = show();
            let mut tree = Tree::new(&view);
            let node = view.as_widget_mut().layout(
                &mut tree,
                &crate::test_renderer::renderer(),
                &layout::Limits::new(Size::ZERO, ROOM),
            );
            let nodes: Vec<(NodeId, Node)> = view
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable)
                .into();
            let buttons: Vec<_> = nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::Button)
                .filter_map(|(_, n)| n.bounds())
                .filter(|b| b.y1 - b.y0 == 40.0)
                .collect();
            assert_eq!(buttons.len(), 1);
            assert_eq!(buttons[0].y0, 0.0);
        }
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -8.0 },
        });
        assert!(
            !window
                .send(&show, &[wheel])
                .iter()
                .any(|m| m == "row wheel")
        );
    }
}
