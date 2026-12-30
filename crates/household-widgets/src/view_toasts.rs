// SPDX-License-Identifier: GPL-3.0-only

//! The stack of a window's toasts: how each looks, where it stands, and how long it has
//! been seen ([`Stack`]).
//!
//! Which there are is the application's to keep ([`Toasts`]). Where the stack is among
//! the window's layers, who hears what beside it and what has the focus once a toast has
//! gone are the window's to see to (`crate::window_layers`).
//!
//! **Time.** A toast's time begins at the first frame that shows it, and is counted only
//! while nobody can be reading it or about to press it: it stands still while the pointer
//! or the focus is on the stack, while something is pressed there, while a dialog covers
//! it and while the window is hidden. The stack asks for a frame at the moment when the
//! first runs out.
//!
//! **The hold.** While something is pressed on the stack, and while the pointer or the
//! focus is on it, nothing on it moves and none is taken away: what a person is about to
//! press is where they saw it ([`State::is_held`]).
//!
//! - The place of a toast that has gone stays empty, and takes the presses there. So a
//!   second click does nothing, where the first undid something.
//! - One that comes stands after the last, and takes its own place when the hold ends. If
//!   there is no room there it waits.
//! - One that has been pushed out goes when the hold ends.
//! - One whose words become others keeps its height, and what is more scrolls in it, but
//!   for the last, under which there is nothing to move.
//! - Only the person moves something there: as they open the details of a toast or hide
//!   them, those under it make way.
//!
//! A finger that was lifted is nowhere, so it holds nothing.
//!
//! **Less room.** The words wrap, and the buttons go under them. Then open details are
//! lower, down to three lines, and then the oldest toasts are not shown.

use super::{ActionButton, Extent, Icon, IconButton, IntoPart, Kind, Leaf, Level};
use super::{Meaning, Part, Text, TextStyle, TipText, Value, View, Width, measures};
use super::{column, row, scroller, stages, wrap};
use crate::focus::{FocusProbe, LeavesTheFocus, leaves_the_focus};
use crate::forward::untold;
use crate::frames;
use crate::popup::{now, redraw_time};
use crate::press::Pointer;
use crate::spacing::{SPACE_S, SPACE_XS, SPACE_XXS};
use crate::surface::{Contour, Paint, Raised, Surface};
use crate::toasts::{Did, Number, Says, Toast, ToastEvent, Toasts, Which};
use crate::window_layers::Layer;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard, touch, window};
use cosmic::widget::icon;
use cosmic::{Element, Renderer, Theme, theme};
use std::borrow::Cow;
use std::time::{Duration, Instant};

/// The least that is seen of open details, and the most
const DETAILS: [Extent<super::High>; 2] = [Extent::lines(3), Extent::lines(12)];

/// The layer of a window that shows `toasts`, also where there are none now
pub(crate) fn layer<Undo>(toasts: &Toasts<Undo>) -> Layer<'_, ToastEvent> {
    // Those behind the newest too, as they can be held in their places
    let ones = toasts.all().map(One::new).collect();
    Layer::toasts(Element::new(Stack { ones }))
}

/// Whether the stack that `tree` is of has a place for something: for a toast, or for one
/// that has gone
pub(crate) fn takes_room(tree: &Tree) -> bool {
    let has_places = || !tree.state.downcast_ref::<State>().places.is_empty();
    !tree.children.is_empty() || (tree.tag == tree::Tag::of::<State>() && has_places())
}

/// Whether the pointer is on one of the toasts of the stack that `layout` is, or in the
/// place of one that has gone
pub(crate) fn are_under(layout: Layout<'_>, cursor: mouse::Cursor) -> bool {
    layout
        .children()
        .any(|toast| cursor.is_over(toast.bounds()))
}

// --- One toast -----------------------------------------------------------------

/// A toast as the stack shows it
struct One<'a> {
    which: Which,
    lasts: Option<Duration>,
    /// It is behind the newest, and has a place only where that is held
    is_behind: bool,
    is_pushed_out: bool,
    /// The application was told so last
    has_room: bool,
    are_open: bool,
    meaning: Option<Meaning>,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    words: &'a str,
    /// What there is to copy
    details: Option<&'a str>,
    content: Element<'a, ToastEvent>,
}

impl<'a> One<'a> {
    fn new<Undo>((toast, is_behind): (&'a Toast<Undo>, bool)) -> Self {
        let (number, which) = (toast.number, toast.which());
        let id = |name| Id::from(format!("toast/{number}/{name}"));
        let button = |label: &str, name, did| {
            ActionButton::tertiary(label, ToastEvent(did)).known_as(id(name))
        };
        let words = |meaning| Words {
            words: Cow::Borrowed(&toast.words),
            meaning,
        };
        let (view, meaning, details) = match &toast.says {
            Says::Done { undo, .. } => {
                let undo = undo.as_ref();
                let undo = undo.map(|_| button("Undo", "undo", Did::Undone(number)).into());
                (done(words(None).into(), undo), None, None)
            }
            Says::Ended { meaning, .. } => {
                let details = &toast.details;
                let close = IconButton::new(
                    icon::from_name("window-close-symbolic"),
                    "Close",
                    ToastEvent(Did::Closed(which)),
                );
                let text = details.text.as_deref();
                let actions = text.map(|_| {
                    let labels = ["Show details", "Hide details"];
                    let opens = !details.are_open;
                    let label = if opens { labels[0] } else { labels[1] };
                    let open = button(label, "open", Did::Opened(which, opens));
                    let labels_of_copy = ["Copy details", "Copied"];
                    let label = match details.are_copied() {
                        true => labels_of_copy[1],
                        false => labels_of_copy[0],
                    };
                    let copy = button(label, "copy", Did::Copied(which));
                    let buttons = [
                        open.other_labels(labels).named("open"),
                        copy.other_labels(labels_of_copy).named("copy"),
                    ];
                    wrap(Kind::GroupRelated, buttons).named("actions")
                });
                let said = Ended {
                    sign: Sign(*meaning).into(),
                    words: words(Some(*meaning)).into(),
                    close: close.known_as(id("close")).named("close"),
                    actions,
                    details: text.filter(|_| details.are_open),
                };
                (said.view(), Some(*meaning), text)
            }
        };
        let content = Element::from(view.instance(("toast", number)));
        // As high as what it shows
        let content = cosmic::widget::container(content).height(Length::Shrink);
        Self {
            which,
            lasts: toast.lasts(),
            is_behind,
            is_pushed_out: toast.is_pushed_out(),
            has_room: toast.has_room,
            are_open: toast.details.are_open,
            meaning,
            words: &toast.words,
            details,
            content: content.into(),
        }
    }

    /// What assistive technology is told: a meaning is not told by a colour alone
    #[cfg(feature = "a11y")]
    fn says(&self) -> String {
        match self.meaning {
            Some(meaning) => format!("{}: {}", name_of(meaning), self.words),
            None => self.words.to_owned(),
        }
    }

    fn paint(&self, theme: &Theme) -> Paint {
        let width = Raised::POPUP.border;
        let contour = self.meaning.map(|meaning| Contour { meaning, width });
        let paint = Surface::POPUP.contoured(contour).paint(theme);
        let Some(meaning) = self.meaning else {
            return paint;
        };
        let tones = crate::meaning::tones(meaning, paint.fill, theme);
        Paint {
            fill: tones.fill,
            icon: tones.icon,
            ..paint
        }
    }
}

/// What was done: its words, and its Undo beside them or under them
fn done<'a>(
    words: Part<'a, ToastEvent>,
    undo: Option<Part<'a, ToastEvent>>,
) -> View<'a, ToastEvent> {
    let words = words.named("words");
    let undo = undo.map(|undo| undo.named("undo"));
    let toast = |parts: Vec<Part<'a, ToastEvent>>| column(Kind::Toast, parts).grows();
    let with = |words: Part<'a, ToastEvent>| [Some(words), undo.clone()].into_iter().flatten();
    // On one line, or the Undo is under them
    let whole = words.clone().fixed().grows();
    let beside = row(Kind::Toast, with(whole)).grows();
    let under = toast(with(words.clone()).collect());
    stages([beside, under], toast(with(scrolled(words)).collect()))
}

/// What has ended
struct Ended<'a> {
    sign: Part<'a, ToastEvent>,
    words: Part<'a, ToastEvent>,
    close: Part<'a, ToastEvent>,
    actions: Option<Part<'a, ToastEvent>>,
    /// Where they are open
    details: Option<&'a str>,
}

impl<'a> Ended<'a> {
    /// The words with the way out beside them, then what can be done with the details and
    /// those themselves. In a room that is too low all that is read scrolls
    fn view(self) -> View<'a, ToastEvent> {
        let Self {
            sign,
            words,
            close,
            actions,
            details,
        } = self;
        let [least, most] = DETAILS;
        let details = details.map(|text| Text::new(TextStyle::Interface, text));
        let first = |words: Part<'a, ToastEvent>| {
            let parts = [sign.clone(), words, close.clone()];
            row(Kind::GroupRelated, parts).grows().named("first")
        };
        let toast = |words, details: Option<Part<'a, ToastEvent>>| {
            let parts = [Some(first(words)), actions.clone(), details];
            column(Kind::Toast, parts.into_iter().flatten()).grows()
        };
        let words = words.named("words");
        let read = details.clone().map(|it| it.named("details"));
        let read = [words.clone()].into_iter().chain(read);
        let read = scrolled(column(Kind::GroupRelated, read));
        let details = details.map(|it| {
            let details = scroller(it).ranges_from(least).up_to(most);
            details.grows().named("details")
        });
        stages([toast(words, details)], toast(read, None))
    }
}

/// `part` in as much height as there is for it, from one line
fn scrolled<'a>(part: Part<'a, ToastEvent>) -> Part<'a, ToastEvent> {
    let part = scroller(part).ranges_from(Extent::lines(1));
    part.up_to(Extent::lines(u16::MAX)).grows().named("read")
}

/// The words of a toast, in the tone of what they mean. The toast says them to assistive
/// technology itself, where every text of the toolkit's speaks up on its own
#[derive(Clone, Debug, Value)]
struct Words<'a> {
    words: Cow<'a, str>,
    meaning: Option<Meaning>,
}

impl<'a> Leaf<'a, ToastEvent> for Words<'a> {
    fn view(&self, _: Level) -> Element<'a, ToastEvent> {
        let style = match self.meaning {
            Some(_) => TextStyle::InterfaceEmphasised,
            None => TextStyle::Interface,
        };
        let text = style.text(self.words.clone());
        untold(match self.meaning {
            Some(meaning) => text.class(toned(meaning)),
            None => text,
        })
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// The colour of words that mean something, on a toast
fn toned(meaning: Meaning) -> theme::Text {
    fn style(meaning: Meaning, theme: &Theme) -> cosmic::iced::widget::text::Style {
        let ground = Surface::POPUP.paint(theme).fill;
        cosmic::iced::widget::text::Style {
            color: Some(crate::meaning::tones(meaning, ground, theme).text),
            ..Default::default()
        }
    }
    theme::Text::Custom(match meaning {
        Meaning::Success => |theme| style(Meaning::Success, theme),
        Meaning::Warning => |theme| style(Meaning::Warning, theme),
        Meaning::Failure => |theme| style(Meaning::Failure, theme),
    })
}

/// The sign of a meaning, whose name is its tip
#[derive(Clone, Debug, Value)]
struct Sign(Meaning);

impl<'a> Leaf<'a, ToastEvent> for Sign {
    fn view(&self, form: Level) -> Element<'a, ToastEvent> {
        // The toast says it before its words
        let sign = Icon::meaning(self.0, name_of(self.0));
        untold(sign.draw(crate::button::action_icon(crate::ButtonLook::Icon), form))
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        said.or_else(|| Some(name_of(self.0).into()))
    }
}

fn name_of(meaning: Meaning) -> &'static str {
    match meaning {
        Meaning::Success => "Done",
        Meaning::Warning => "Warning",
        Meaning::Failure => "Failed",
    }
}

// --- How long each has been seen -----------------------------------------------

/// What the stack knows of one toast from view to view
struct Seen {
    number: Number,
    /// How much of its time is left, where it goes by itself
    left: Option<Duration>,
    /// A frame has shown it, so that its time has begun
    has_begun: bool,
    /// The application was told that it ran out
    is_told: bool,
    /// What the application was told last of its room
    has_room: bool,
}

impl Seen {
    fn new(one: &One<'_>) -> Self {
        Self {
            number: one.which.number,
            left: one.lasts,
            has_begun: false,
            is_told: false,
            has_room: one.has_room,
        }
    }
}

/// A place in the stack. It is kept while the stack is held, whatever becomes of the toast
struct Place {
    /// The toast that has it, as it was laid out there
    which: Which,
    are_open: bool,
    height: f32,
}

impl Place {
    /// How high the place is to be for `one`, which has it now, where that is said
    /// already. `is_last` where none is under it that it could move
    fn keeps(&self, one: Option<&One<'_>>, is_last: bool) -> Option<f32> {
        let is_free = one.is_some_and(|one| {
            one.are_open != self.are_open || (is_last && one.which != self.which)
        });
        (!is_free).then_some(self.height)
    }
}

/// Something is pressed on the stack
struct Press {
    by: Presses,
    /// The toasts as they were then: what is closed is what the person read
    on: Vec<Which>,
}

/// What presses, and ends its press alone
#[derive(Clone, Copy, PartialEq, Eq)]
enum Presses {
    APointer(Pointer),
    AKey(keyboard::key::Physical),
}

impl Presses {
    /// What goes down in `event`
    fn down(event: &Event) -> Option<Self> {
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { physical_key, .. }) => {
                Some(Self::AKey(*physical_key))
            }
            _ => Pointer::down(event).map(Self::APointer),
        }
    }

    /// Whether this is up after `event`. A window that has lost the keyboard is not told
    /// of the keys that are released
    fn ends_in(self, event: &Event) -> bool {
        match (self, event) {
            (Self::APointer(it), _) => Pointer::up(event) == Some(it) || it.is_lost(event),
            (
                Self::AKey(it),
                Event::Keyboard(keyboard::Event::KeyReleased { physical_key, .. }),
            ) => it == *physical_key,
            (Self::AKey(_), Event::Window(window::Event::Unfocused)) => true,
            (Self::AKey(_), _) => false,
        }
    }
}

/// What the stack keeps from view to view
#[derive(Default)]
struct State {
    /// As many as there are toasts, in their order
    seen: Vec<Seen>,
    /// The places of the last layout from the top, and the room that it was in
    places: Vec<Place>,
    room: Size,
    /// The toasts that had room in it
    shown: Vec<Number>,
    pressed: Option<Press>,
    /// The places are kept as they are: a person is at the stack
    is_held: bool,
    /// The toolkit still says where the last finger was, and it has been lifted
    has_no_pointer: bool,
    /// Up to when the time is counted
    counted_to: Option<Instant>,
    /// The time has stood still since then
    is_still: bool,
}

impl State {
    fn is_shown(&self, number: Number) -> bool {
        self.shown.contains(&number)
    }

    /// Whether the position of the pointer is one after `event`
    fn note_the_pointer(&mut self, event: &Event) {
        match event {
            Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                self.has_no_pointer = true;
            }
            Event::Touch(_)
            | Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::ButtonPressed(_)) => {
                self.has_no_pointer = false;
            }
            _ => {}
        }
    }

    /// Count the time up to `at` for what was seen in it, unless it stood still
    fn count(&mut self, at: Instant) {
        let last = self.counted_to.replace(at).unwrap_or(at);
        if self.is_still {
            return;
        }
        let gone = at.saturating_duration_since(last);
        let shown = &self.shown;
        let seen = self.seen.iter_mut();
        for seen in seen.filter(|it| it.has_begun && shown.contains(&it.number)) {
            seen.left = seen.left.map(|left| left.saturating_sub(gone));
        }
    }
}

// --- The stack -----------------------------------------------------------------

/// The toasts over a window's content, which `layout` is given the room of
struct Stack<'a> {
    /// The newest first
    ones: Vec<One<'a>>,
}

/// A place as it is being laid out
struct Slot {
    /// Which of the toasts has it, where that has not gone
    at: Option<usize>,
    /// How high it is, where that is said already
    keeps: Option<f32>,
    node: layout::Node,
    place: Place,
}

/// One toast with its tree and its place, of those that are shown
macro_rules! shown {
    ($ones:expr, $trees:expr, $layout:expr, $state:expr) => {
        $ones
            .zip($trees)
            .zip($layout.children())
            .filter(|((one, _), _)| $state.is_shown(one.which.number))
            .map(|((one, tree), layout)| (one, tree, layout))
    };
}

impl Stack<'_> {
    /// Whether one of its controls has the focus
    fn has_focus(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer) -> bool {
        let mut probe = FocusProbe::default();
        self.operate(tree, layout, renderer, &mut probe);
        probe.focused_bounds().is_some()
    }
}

/// How high the open details of a toast are
#[derive(Default)]
struct Scrolled(f32);
leaves_the_focus!(Scrolled);
impl LeavesTheFocus for Scrolled {
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        _: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.0 = self.0.max(bounds.height);
    }
}

impl Widget<ToastEvent, Theme, Renderer> for Stack<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            seen: self.ones.iter().map(Seen::new).collect(),
            ..State::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        let ones = self.ones.iter();
        ones.map(|one| Tree::new(&one.content)).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        let seen = std::mem::take(&mut state.seen).into_iter();
        let mut known: Vec<_> = seen.zip(tree.children.drain(..)).collect();
        let mut trees = Vec::with_capacity(self.ones.len());
        // Each is known by its number, wherever it stands now
        for one in &mut self.ones {
            let at = known
                .iter()
                .position(|(seen, _)| seen.number == one.which.number);
            let (seen, tree) = match at.map(|at| known.swap_remove(at)) {
                Some((seen, mut tree)) => {
                    tree.diff(one.content.as_widget_mut());
                    (seen, tree)
                }
                None => (Seen::new(one), Tree::new(&one.content)),
            };
            state.seen.push(seen);
            trees.push(tree);
        }
        tree.children = trees;
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        let room = limits.max();
        let width = (room.width - 2.0 * SPACE_S)
            .min(measures::SAID_OVER.pixels())
            .max(0.0);
        let left = ((room.width - width) / 2.0).round();
        let height = (room.height - 2.0 * SPACE_XS).max(0.0);
        let limits = |height| layout::Limits::new(Size::ZERO, Size::new(width, height));

        // The places that are kept, and then those that come: in a hold each after the last
        let mut kept = std::mem::take(&mut state.places);
        if !state.is_held {
            kept.clear();
        }
        let is_held = !kept.is_empty();
        let is_other_room = std::mem::replace(&mut state.room, room) != room;
        let mut slots: Vec<Slot> = Vec::with_capacity(kept.len() + self.ones.len());
        let last = kept.len().saturating_sub(1);
        for (nth, place) in kept.into_iter().enumerate() {
            let is_it = |one: &One<'_>| one.which.number == place.which.number;
            let at = self.ones.iter().position(is_it);
            let one = at.and_then(|at| self.ones.get(at));
            let keeps = place.keeps(one, nth == last);
            slots.push(Slot {
                at,
                keeps: keeps.filter(|_| one.is_none() || !is_other_room),
                node: layout::Node::new(Size::new(width, place.height)),
                place,
            });
        }
        let old = slots.len();
        for (at, one) in self.ones.iter().enumerate() {
            let has_a_place = slots.iter().any(|slot| slot.at == Some(at));
            if !one.is_behind && !has_a_place {
                let place = Place {
                    which: one.which,
                    are_open: one.are_open,
                    height: 0.0,
                };
                // The newest is the first there is, and in a hold the last
                let to = if is_held { old } else { slots.len() };
                slots.insert(
                    to,
                    Slot {
                        at: Some(at),
                        keeps: None,
                        node: layout::Node::default(),
                        place,
                    },
                );
            }
        }
        let mut ones: Vec<_> = self.ones.iter_mut().zip(&mut tree.children).collect();
        for slot in &mut slots {
            if let Some((one, tree)) = slot.at.and_then(|at| ones.get_mut(at)) {
                let content = one.content.as_widget_mut();
                slot.node = content.layout(tree, renderer, &limits(slot.keeps.unwrap_or(height)));
                slot.place.which = one.which;
                slot.place.are_open = one.are_open;
                slot.place.height = slot.keeps.unwrap_or(slot.node.size().height);
            }
        }
        // Open details are lower first, those of the oldest before those of the newest. In
        // a hold none is for one that comes
        let there = slots
            .iter_mut()
            .take(if is_held { old } else { usize::MAX });
        let there: Vec<_> = there.collect();
        let heights = there.iter().map(|slot| slot.place.height + SPACE_XXS);
        let mut needs = heights.sum::<f32>() - SPACE_XXS;
        let least = DETAILS[0].pixels();
        for slot in there.into_iter().rev() {
            let one = slot.at.and_then(|at| ones.get_mut(at));
            let Some((one, tree)) = one.filter(|_| needs > height && slot.keeps.is_none()) else {
                continue;
            };
            let content = one.content.as_widget_mut();
            let mut details = Scrolled::default();
            content.operate(tree, Layout::new(&slot.node), renderer, &mut details);
            let less = (needs - height).min(details.0 - least);
            if less > 0.0 {
                let had = slot.place.height;
                slot.node = content.layout(tree, renderer, &limits(had - less));
                slot.place.height = slot.node.size().height;
                needs -= had - slot.place.height;
            }
        }

        state.shown.clear();
        let mut nodes = Vec::with_capacity(self.ones.len());
        nodes.resize_with(self.ones.len(), || layout::Node::new(Size::ZERO));
        let mut top = SPACE_XS;
        let mut is_full = false;
        for (nth, slot) in slots.into_iter().enumerate() {
            let Slot {
                at, node, place, ..
            } = slot;
            // The first is shown whatever the room
            is_full |= nth > 0 && top + place.height > SPACE_XS + height;
            if !is_full {
                let node = node.move_to(Point::new(left, top));
                match at.and_then(|at| nodes.get_mut(at)) {
                    Some(its) => {
                        *its = node;
                        state.shown.push(place.which.number);
                    }
                    // Of one that has gone, after those that there are
                    None => nodes.push(node),
                }
                top += place.height + SPACE_XXS;
            }
            // What a person's own act has left no room for has its place again after that
            if !is_full || nth < old {
                state.places.push(place);
            }
        }
        layout::Node::with_children(room, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let ones = self.ones.iter_mut();
        let mut focus = FocusProbe::default();
        for (one, tree, layout) in shown!(ones, &mut tree.children, layout, state) {
            let content = one.content.as_widget_mut();
            content.operate(tree, layout, renderer, operation);
            content.operate(tree, layout, renderer, &mut focus);
        }
        // An operation that brings the focus here is followed by no event
        if focus.focused_bounds().is_some() && !state.is_still {
            state.count(now());
            state.is_still = true;
            state.is_held = true;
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
        shell: &mut Shell<'_, ToastEvent>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        state.note_the_pointer(event);
        let was_held = state.is_held;
        if self.ones.is_empty() && !was_held {
            return;
        }
        let frame = match event {
            Event::Window(window::Event::RedrawRequested(at)) => Some(redraw_time(*at)),
            _ => None,
        };
        let at = frame.unwrap_or_else(now);
        state.count(at);

        let mut did = Vec::new();
        let mut own = Shell::new(&mut did);
        for (one, tree, layout) in shown!(self.ones.iter_mut(), &mut tree.children, layout, state) {
            one.content.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, &mut own, viewport,
            );
        }
        let is_on_one = are_under(layout, cursor);
        if is_on_one && begins(event) {
            // It is the toast's, and not what is under it
            own.capture_event();
        }
        let was_taken = own.is_event_captured();
        crate::window::forward_status(&own, shell);
        let ended = state.pressed.take_if(|press| press.by.ends_in(event));
        for ToastEvent(mut did) in did {
            if let (Did::Closed(which), Some(press)) = (&mut did, &ended) {
                let read = press.on.iter().find(|it| it.number == which.number);
                *which = *read.unwrap_or(which);
            }
            let copied = self.ones.iter().find(|one| did == Did::Copied(one.which));
            if let Some(text) = copied.and_then(|one| one.details) {
                clipboard.write(
                    cosmic::iced::advanced::clipboard::Kind::Standard,
                    text.to_owned(),
                );
            }
            shell.publish(ToastEvent(did));
        }

        let is_key = matches!(event, Event::Keyboard(_));
        if let Some(by) = Presses::down(event).filter(|_| was_taken && (is_key || is_on_one))
            && state.pressed.as_ref().is_none_or(|it| it.by == by)
        {
            let on = self.ones.iter().map(|one| one.which).collect();
            state.pressed = Some(Press { by, on });
        }

        let has_focus = self.has_focus(tree, layout, renderer);
        let state = tree.state.downcast_mut::<State>();
        let is_on_it = !state.has_no_pointer && is_on_the_stack(layout, cursor);
        state.is_held = has_focus || is_on_it || state.pressed.is_some();
        if was_held && !state.is_held {
            // What came and went meanwhile
            shell.invalidate_layout();
            frames::redraw(shell, frames::Kind::Change);
        }
        let is_hidden =
            crate::window::current_frames().is_some_and(|frames| frames.window().suspended);
        state.is_still = state.is_held || is_hidden || crate::window::is_covered();
        let (is_held, is_still) = (state.is_held, state.is_still);

        let mut next: Option<Duration> = None;
        for (one, seen) in self.ones.iter().zip(&mut state.seen) {
            let is_shown = state.shown.contains(&seen.number);
            seen.has_begun |= is_shown && frame.is_some();
            let has_gone = one.is_pushed_out && !is_held;
            let has_run_out = is_shown && !is_still && seen.left == Some(Duration::ZERO);
            if (has_gone || has_run_out) && !seen.is_told {
                seen.is_told = true;
                shell.publish(ToastEvent(Did::RanOut(seen.number)));
            } else if let Some(left) = seen.left.filter(|_| is_shown && !seen.is_told) {
                next = Some(next.map_or(left, |next| next.min(left)));
            }
        }
        let told = self.ones.iter().zip(&mut state.seen);
        for (_, seen) in told.filter(|(one, seen)| !one.is_behind && !seen.is_told) {
            let has_room = state.shown.contains(&seen.number);
            if std::mem::replace(&mut seen.has_room, has_room) != has_room {
                shell.publish(ToastEvent(Did::HasRoom(seen.number, has_room)));
            }
        }
        if let Some(left) = next.filter(|_| !is_still) {
            frames::request(shell, frames::Kind::Timer, at + left);
        }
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
        let state = tree.state.downcast_ref::<State>();
        for (one, tree, layout) in shown!(self.ones.iter(), &tree.children, layout, state) {
            let paint = one.paint(theme);
            crate::surface::draw(renderer, &paint, layout.bounds(), None, &[]);
            let style = paint.handed_on(style);
            let content = one.content.as_widget();
            content.draw(tree, renderer, theme, &style, layout, cursor, viewport);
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
        let state = tree.state.downcast_ref::<State>();
        let shown = shown!(self.ones.iter(), &tree.children, layout, state);
        let shapes = shown.map(|(one, tree, layout)| {
            let content = one.content.as_widget();
            content.mouse_interaction(tree, layout, cursor, viewport, renderer)
        });
        shapes.max().unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, ToastEvent, Theme, Renderer>> {
        let state = tree.state.downcast_ref::<State>();
        let shown = shown!(self.ones.iter_mut(), &mut tree.children, layout, state);
        let overs = shown.filter_map(|(one, tree, layout)| {
            let content = one.content.as_widget_mut();
            content.overlay(tree, layout, renderer, viewport, translation)
        });
        let overs: Vec<_> = overs.collect();
        (!overs.is_empty()).then(|| overlay::Group::with_children(overs).overlay())
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Live, Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let state = tree.state.downcast_ref::<State>();
        let shown = shown!(self.ones.iter(), &tree.children, layout, state);
        A11yTree::join(shown.map(|(one, tree, layout)| {
            let (role, live) = match one.meaning {
                Some(Meaning::Failure) => (Role::Alert, Live::Assertive),
                Some(Meaning::Success | Meaning::Warning) | None => (Role::Status, Live::Polite),
            };
            let mut node = Node::new(role);
            let bounds = layout.bounds();
            node.set_bounds(Rect::new(
                f64::from(bounds.x),
                f64::from(bounds.y),
                f64::from(bounds.x + bounds.width),
                f64::from(bounds.y + bounds.height),
            ));
            node.set_live(live);
            node.set_label(one.says());
            let mut told = one.content.as_widget().a11y_nodes(layout, tree, cursor);
            // The details are read where the person goes to them
            told.root_mut()
                .iter_mut()
                .for_each(super::dialog::is_silent);
            told.children_mut()
                .iter_mut()
                .for_each(super::dialog::is_silent);
            let id = Id::from(format!("toast/{}", one.which.number));
            A11yTree::node_with_child_tree(A11yNode::new(node, id), told)
        }))
    }
}

/// Whether the pointer is on the stack: on a toast, in the place of one that has gone, or
/// between two
fn is_on_the_stack(layout: Layout<'_>, cursor: mouse::Cursor) -> bool {
    let toasts = layout.children().map(|toast| toast.bounds());
    let toasts = toasts.filter(|toast| toast.height > 0.0);
    let stack = toasts.reduce(|stack, toast| stack.union(&toast));
    stack.is_some_and(|stack| cursor.is_over(stack))
}

fn is_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(_))
            | Event::Touch(touch::Event::FingerPressed { .. })
    )
}

/// Whether `event` is for what is under the pointer alone
fn begins(event: &Event) -> bool {
    is_press(event) || matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. }))
}

#[cfg(test)]
#[path = "view_toasts_tests.rs"]
mod tests;
