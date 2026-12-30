// SPDX-License-Identifier: GPL-3.0-only

//! Live source geometry is collected during native overlay traversal. Pure
//! staged-engine measurements only invoke layout, so disposable probes never
//! publish geometry into this registry.
//!
//! What a window shows lies in layers, its view and the pop-ups over it, and
//! each is traversed after the one under it. The registry keeps what each
//! layer's traversal recorded apart ([`Layer`]).

use crate::forward::InChild;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::window::{MenuPlace, Owner, SourceRegion};

/// Pointer and keyboard targeting share this discovery delay.
pub const INFORMATION_DELAY: Duration = Duration::from_millis(500);

std::thread_local! {
    static FROZEN: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// The time the information delay counts from: the wall clock, unless this
/// thread holds a [`FrozenClock`]
fn now() -> Instant {
    FROZEN
        .with(std::cell::Cell::get)
        .unwrap_or_else(Instant::now)
}

/// The time a redraw's own `at` counts as: itself, or on a stopped clock only
/// how far ahead of now it is, since a stopped clock has no "now" to compare
/// a past time with
fn redraw_time(at: Instant) -> Instant {
    match FROZEN.with(std::cell::Cell::get) {
        Some(frozen) => frozen + at.saturating_duration_since(Instant::now()),
        None => at,
    }
}

/// A test thread's information delay counted on a stopped clock, for as
/// long as this is held. Events that carry no time of their own (moves,
/// presses, keys) then never let the delay run out, however slow the machine
/// is; only the test itself does, with [`FrozenClock::pass`]. (A redraw dated
/// ahead, `RedrawRequested(now + delay)`, does too, but by what is left of its
/// lead when it is met: a slow machine uses that up.)
/// Without it a loaded test thread passes 500 ms between a pointer resting
/// on a control and the next key, and a card the pointer opened takes that
/// key (Escape) from what the test is doing.
#[must_use = "the clock runs again when this is dropped"]
pub struct FrozenClock(Option<Instant>);

impl FrozenClock {
    /// Stop the clock where it stands: at the present, or where a clock this
    /// thread holds already has been moved to.
    pub fn new() -> Self {
        let now = now();
        Self(FROZEN.with(|frozen| frozen.replace(Some(now))))
    }

    /// Let exactly `time` go by on this thread's stopped clock. What waits
    /// for it is told by the next event, a redraw say.
    pub fn pass(&self, time: Duration) {
        FROZEN.with(|frozen| frozen.set(frozen.get().map(|at| at + time)));
    }
}

impl Default for FrozenClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for FrozenClock {
    fn drop(&mut self) {
        FROZEN.with(|frozen| frozen.set(self.0));
    }
}

#[derive(Clone, Default)]
pub struct Anchors(Rc<RefCell<Registry>>);

#[derive(Clone)]
struct Registry {
    /// What has been recorded of the layer traversed last
    last: Layer,
    /// The same of each layer under it, the window's view first
    under: Vec<Layer>,
    open: HashSet<SourceKey>,
    surfaces: Vec<Rectangle>,
    hovered: Option<Id>,
    pointer_owner: bool,
    /// How many times a source has claimed the hover for the pointer
    /// (`Anchors::pointer_claims`)
    pointer_claims: u64,
    deadline: Option<Instant>,
    opened: bool,
    suppressed: bool,
    active: bool,
    /// The nearest source, round what is being traversed, that has a menu to
    /// open for a control
    round: Option<Answer>,
}

/// What the traversal of one layer of a window recorded: the window's view,
/// or what stands over the layer under it. An open chain stands over the last,
/// which has also what is traversed after that: the chain's own cards.
#[derive(Clone, Default)]
struct Layer {
    /// The sources in it, in view or not
    present: HashSet<SourceKey>,
    visible: HashMap<SourceKey, Source>,
    information: HashMap<SourceKey, crate::layout::SourceReport>,
    /// The sources that have information to show
    help: HashSet<SourceKey>,
    focus_sources: HashMap<SourceKey, Id>,
    /// The controls that ask for a menu some source round them has, by the
    /// identity each keeps ([`Anchors::record_control`])
    controls: HashMap<SourceKey, Control>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            last: Layer::default(),
            under: Vec::new(),
            open: HashSet::new(),
            surfaces: Vec::new(),
            hovered: None,
            pointer_owner: false,
            pointer_claims: 0,
            deadline: None,
            opened: false,
            suppressed: false,
            active: true,
            round: None,
        }
    }
}

impl Registry {
    /// What `find` finds in a layer, the uppermost first
    fn find<'r, T>(&'r self, find: impl FnMut(&'r Layer) -> Option<T>) -> Option<T> {
        let layers = std::iter::once(&self.last).chain(self.under.iter().rev());
        layers.into_iter().find_map(find)
    }
    /// The source, if it is in view
    fn visible(&self, key: &SourceKey) -> Option<&Source> {
        self.find(|layer| layer.visible.get(key))
    }
    fn is_present(&self, key: &SourceKey) -> bool {
        self.find(|layer| layer.present.get(key)).is_some()
    }
    fn has_help(&self, key: &SourceKey) -> bool {
        self.find(|layer| layer.help.get(key)).is_some()
    }
    /// The source whose information the control `key` shows
    fn focus_source(&self, key: &SourceKey) -> Option<&Id> {
        self.find(|layer| layer.focus_sources.get(key))
    }
}

// The pinned native Custom ID compares by name but hashes its allocation
// number. Keep that upstream inconsistency out of registry hash collections;
// focus operations and widget events still receive the original native IDs.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum SourceKey {
    Named(Cow<'static, str>),
    Unique(u64),
    Set(Vec<SourceKey>),
}
impl SourceKey {
    fn of(id: &Id) -> Self {
        Self::internal(&id.0)
    }
    fn internal(id: &cosmic::iced::core::id::Internal) -> Self {
        use cosmic::iced::core::id::Internal;
        match id {
            Internal::Custom(_, name) => Self::Named(name.clone()),
            Internal::Unique(number) => Self::Unique(*number),
            Internal::Set(ids) => Self::Set(ids.iter().map(Self::internal).collect()),
        }
    }
}

/// A source that has a menu for the controls inside it
#[derive(Clone)]
pub(crate) struct Answer {
    pub(crate) source: Id,
    /// The source's whole box, in the window
    pub(crate) bounds: Rectangle,
    /// Where the menu stands, or None where it stands at the control that
    /// asked
    pub(crate) place: Option<MenuPlace>,
}

/// A control that asks for a menu, and what answers it: the nearest source
/// round it that has one
#[derive(Clone)]
pub(crate) struct Control {
    /// The identity it asks by
    pub(crate) id: Id,
    /// The part of it in view
    seen: Option<Rectangle>,
    pub(crate) source: Id,
    pub(crate) place: MenuPlace,
    /// What of it can have the focus
    pub(crate) focus: Option<Id>,
}

/// The source answers for what is traversed until this is dropped
/// ([`Anchors::answer`])
pub(crate) struct Answering {
    anchors: Anchors,
    /// What answered before, round the source
    outer: Option<Answer>,
}
impl Drop for Answering {
    fn drop(&mut self) {
        self.anchors.0.borrow_mut().round = self.outer.take();
    }
}

#[derive(Clone, Copy)]
struct Source {
    bounds: Rectangle,
    /// The source's whole bounds before clipping, for a region within it
    full: Rectangle,
    /// A control whose own press opens a root of the app's
    trigger: bool,
    /// A right press on it opens a menu of its own (a context menu)
    context: bool,
    /// What the source draws within `bounds`, when its traversal says so
    content: Option<Rectangle>,
}

/// The union of the text a source's native traversal reports as drawn.
/// Fill-width text reports its whole box, so it is as wide as it is told:
/// narrow content must be laid out narrow to be found narrow.
#[derive(Default)]
struct ContentProbe {
    union: Option<Rectangle>,
}
impl Operation for ContentProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.add(bounds);
    }
    fn custom(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if state.is::<DrawnMark>() {
            self.add(bounds);
        }
    }
}
impl ContentProbe {
    fn add(&mut self, bounds: Rectangle) {
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        self.union = Some(match self.union {
            Some(union) => union.union(&bounds),
            None => bounds,
        });
    }
}

/// Tells the button of a control that opens a menu whether the menu is open,
/// and finds what of the control can have the focus.
///
/// This is the one statement of it: the button goes by it for its look, for
/// assistive technology and for whether it is a stop
/// ([`MenuOpen`](crate::pressable::MenuOpen)), and nothing is said by the
/// application. What makes a control an opener tells it as the window is
/// traversed, which comes before the frame is drawn.
pub(crate) struct Told {
    pub(crate) open: bool,
    pub(crate) focus: Option<Id>,
}
impl Operation for Told {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(menu) = state.downcast_mut::<crate::pressable::MenuOpen>() {
            menu.0 = Some(self.open);
        }
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, _: &mut dyn operation::Focusable) {
        if self.focus.is_none() {
            self.focus = id.cloned();
        }
    }
}

/// What [`drawn`] reports to a source's traversal
struct DrawnMark;

/// `content` as drawn content of the source it is in: icons and pictures
/// report nothing to a traversal, so an information card would attach to
/// the text beside them alone. Wrap a source's icon with its text, as wide
/// as they are drawn.
pub fn drawn<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Drawn {
        content: content.into(),
    })
}

struct Drawn<'a, Message> {
    content: Element<'a, Message>,
}
impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for Drawn<'a, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, update, draw, mouse_interaction, overlay, drag_destinations);
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.custom(None, layout.bounds(), &mut DrawnMark);
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, operation);
    }
}

impl Anchors {
    /// Native trial traversals discover clipped descendant sources without
    /// publishing rejected geometry, source reports, or hover ownership.
    pub(crate) fn snapshot(&self) -> RegistrySnapshot {
        RegistrySnapshot(self.0.borrow().clone())
    }
    pub(crate) fn restore(&self, snapshot: &RegistrySnapshot) {
        *self.0.borrow_mut() = snapshot.0.clone();
    }
    pub(crate) fn transaction(&self, base: &RegistrySnapshot) -> RegistryTransaction {
        let saved = self.0.borrow().clone();
        self.restore(base);
        RegistryTransaction {
            anchors: self.clone(),
            saved: Some(saved),
        }
    }
    /// Register arbitrary content as a source for menus or informational hover.
    ///
    /// With an explicit registry, for the host tests; windows use
    /// [`crate::window::anchor`].
    #[cfg(test)]
    pub(crate) fn anchor<'a, Message: 'a>(
        &self,
        id: impl Into<Id>,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        self.wrap(id.into(), content.into(), false)
    }
    /// A menu-opening source. Outside presses over other visible triggers may
    /// reach their native children, allowing a single press to switch menus.
    /// Give a focusable trigger child the same native ID for focus restoration.
    ///
    /// With an explicit registry, for the host tests; windows use
    /// [`crate::window::trigger`].
    #[cfg(test)]
    pub(crate) fn trigger<'a, Message: 'a>(
        &self,
        id: impl Into<Id>,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        self.wrap(id.into(), content.into(), true)
    }
    #[cfg(test)]
    fn wrap<'a, Message: 'a>(
        &self,
        id: Id,
        content: Element<'a, Message>,
        trigger: bool,
    ) -> Element<'a, Message> {
        source(Owner::Anchors(self.clone()), id, content, trigger, None)
    }
    /// Register a source and collect its current, verified layout-box report.
    /// The revision must identify the prepared content used by the caller.
    /// Wrap this in `trigger` too when it opens a menu.
    ///
    /// With an explicit registry, for the host tests; windows use
    /// [`crate::window::reported_anchor`].
    #[cfg(test)]
    pub(crate) fn reported_anchor<'a, Message: 'a>(
        &self,
        id: impl Into<Id>,
        source: crate::layout::SourceId,
        revision: u64,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        self::source(
            Owner::Anchors(self.clone()),
            id.into(),
            content.into(),
            false,
            Some((source, revision)),
        )
    }
    /// Information loss reported by the currently accepted source layout.
    /// Absence is not a claim that all information is visible.
    pub fn information(&self, id: &Id) -> Option<crate::layout::SourceReport> {
        let registry = self.0.borrow();
        let key = SourceKey::of(id);
        registry.find(|layer| layer.information.get(&key)).cloned()
    }
    /// The source exists in the native traversal, even when clipped out of view.
    pub(crate) fn present(&self, id: &Id) -> bool {
        self.0.borrow().is_present(&SourceKey::of(id))
    }
    /// The positive-area intersection of the source and its native clip viewport.
    pub fn visible(&self, id: &Id) -> Option<Rectangle> {
        self.0
            .borrow()
            .visible(&SourceKey::of(id))
            .map(|source| source.bounds)
    }
    /// How wide the source is, whatever part of it is in view: None while
    /// none is.
    pub(crate) fn source_width(&self, id: &Id) -> Option<f32> {
        let registry = self.0.borrow();
        let source = registry.visible(&SourceKey::of(id))?;
        Some(source.full.width)
    }
    /// Where `region` of the source is in the window, and of a control the part
    /// in view. None where the source shows nothing of it: the pointer's point
    /// is clipped out of view, or the whole control.
    pub fn visible_region(&self, id: &Id, region: SourceRegion) -> Option<SourceRegion> {
        let registry = self.0.borrow();
        let source = registry.visible(&SourceKey::of(id))?;
        let seen = source.bounds;
        let corner = Vector::new(source.full.x, source.full.y);
        match region {
            SourceRegion::Pointer(at) => {
                let at = at + corner;
                let inside = (seen.x..=seen.x + seen.width).contains(&at.x)
                    && (seen.y..=seen.y + seen.height).contains(&at.y);
                inside.then_some(SourceRegion::Pointer(at))
            }
            SourceRegion::Control(control) => (control + corner)
                .intersection(&seen)
                .filter(|part| part.width > 0.0 && part.height > 0.0)
                .map(SourceRegion::Control),
        }
    }
    /// Where an information card attaches: the visible content the source
    /// draws (its text), clipped to the source's visible region, or that
    /// region itself when the source reports no content. The hover area is
    /// always the whole source. A card at the text itself shows better what it is
    /// about (18 Nov).
    pub fn information_anchor(&self, id: &Id) -> Option<Rectangle> {
        self.0
            .borrow()
            .visible(&SourceKey::of(id))
            .map(|source| source.content.unwrap_or(source.bounds))
    }
    /// State comes from the actual host chain, rather than per-tooltip booleans.
    pub fn is_open(&self, id: &Id) -> bool {
        self.0.borrow().open.contains(&SourceKey::of(id))
    }
    /// Whether any menu is open. Every menu hangs from a source.
    pub(crate) fn has_open(&self) -> bool {
        !self.0.borrow().open.is_empty()
    }
    /// Existing committed panel rectangles, in paint order, for hover avoidance.
    pub fn surfaces(&self) -> Vec<Rectangle> {
        self.0.borrow().surfaces.clone()
    }
    pub fn hovered(&self) -> Option<Id> {
        let registry = self.0.borrow();
        registry
            .hovered
            .as_ref()
            .filter(|id| {
                let key = SourceKey::of(id);
                registry.visible(&key).is_some() && !registry.open.contains(&key)
            })
            .cloned()
    }
    fn target_at(&self, id: &Id, pointer: bool, now: Instant) -> bool {
        let mut registry = self.0.borrow_mut();
        let source = registry
            .focus_source(&SourceKey::of(id))
            .cloned()
            .unwrap_or_else(|| id.clone());
        let key = SourceKey::of(&source);
        if !registry.active
            || registry.open.contains(&key)
            || (pointer && registry.visible(&key).is_none())
            || (!pointer && !registry.is_present(&key))
            || !registry.has_help(&key)
        {
            if registry.hovered.as_ref() == Some(&source) {
                Self::clear_target(&mut registry);
            }
            return false;
        }
        if registry.hovered.as_ref() != Some(&source) || registry.pointer_owner != pointer {
            registry.hovered = Some(source);
            registry.pointer_owner = pointer;
            registry.deadline = Some(now + INFORMATION_DELAY);
            registry.opened = false;
            registry.suppressed = false;
        }
        true
    }
    /// A deliberate navigation action targets information without moving or
    /// activating the control. Ordinary typing must not call this operation.
    pub fn keyboard_target(&self, id: &Id) {
        if !self.target_at(id, false, now()) {
            Self::clear_target(&mut self.0.borrow_mut());
        }
    }
    /// The pointer is on source `id`, and on no source inside it that
    /// takes the hover: the hover is its own. False where the source has
    /// nothing to show now, and then it has claimed nothing.
    pub(crate) fn claim_hover(&self, id: &Id) -> bool {
        let claimed = self.target_at(id, true, now());
        if claimed {
            let mut registry = self.0.borrow_mut();
            registry.pointer_claims = registry.pointer_claims.wrapping_add(1);
        }
        claimed
    }
    /// How many claims the pointer's sources have made so far. Sources
    /// nest, and the hover is the innermost one's under the pointer: a
    /// source hands a movement to its content first, and where this number
    /// is another afterwards, a source inside it has the hover.
    ///
    /// The owner itself does not say so. It is the same before and after
    /// where the source inside had the hover already, and the same where
    /// nothing inside is under the pointer.
    pub(crate) fn pointer_claims(&self) -> u64 {
        self.0.borrow().pointer_claims
    }
    fn clear_target(registry: &mut Registry) {
        registry.hovered = None;
        registry.deadline = None;
        registry.opened = false;
        registry.suppressed = false;
    }
    pub(crate) fn release_hover(&self, id: &Id) {
        let mut registry = self.0.borrow_mut();
        if registry.pointer_owner && registry.hovered.as_ref() == Some(id) {
            Self::clear_target(&mut registry);
        }
    }
    pub(crate) fn leave_keyboard_target(&self) {
        let mut registry = self.0.borrow_mut();
        if !registry.pointer_owner {
            Self::clear_target(&mut registry);
        }
    }
    /// Run after the accepted native traversal, never during a trial query.
    fn prune_information(&self) {
        let mut registry = self.0.borrow_mut();
        let invalid = registry.hovered.as_ref().is_some_and(|id| {
            let key = SourceKey::of(id);
            registry.visible(&key).is_none()
                || !registry.has_help(&key)
                || registry.open.contains(&key)
        });
        if invalid {
            Self::clear_target(&mut registry);
        }
    }
    pub(crate) fn hover_is_owner(&self, id: &Id) -> bool {
        self.hovered().as_ref() == Some(id)
    }
    /// The source's information is shown: it owns the hover and its delay has passed.
    pub fn information_visible(&self, id: &Id) -> bool {
        self.hover_is_owner(id) && self.0.borrow().opened
    }
    pub(crate) fn register_information(&self, source: &Id, focus: impl IntoIterator<Item = Id>) {
        let mut registry = self.0.borrow_mut();
        registry.last.help.insert(SourceKey::of(source));
        for id in focus {
            registry
                .last
                .focus_sources
                .insert(SourceKey::of(&id), source.clone());
        }
    }
    /// Suppress automatic reopening for this unchanged target. Alt+H or a new
    /// deliberate targeting action can reopen it. Returns whether a card was open.
    pub fn dismiss_information(&self) -> bool {
        let mut registry = self.0.borrow_mut();
        let opened = registry.opened;
        registry.opened = false;
        registry.deadline = None;
        registry.suppressed = true;
        opened
    }
    /// Escape dismisses a card the keyboard owns before any control sees the
    /// key, even an editor: the keyboard asked for it. A card the pointer
    /// owns waits for the controls (see `Host::update`).
    pub(crate) fn dismiss_keyboard_card<Message>(
        &self,
        event: &Event,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let keyboard_card = self.hovered().is_some() && {
            let registry = self.0.borrow();
            registry.opened && !registry.pointer_owner
        };
        if keyboard_card && is_escape(event) {
            self.dismiss_information();
            shell.invalidate_layout();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
            shell.capture_event();
            return true;
        }
        false
    }
    /// Cancel ownership and every pending opening when the native window leaves
    /// focus. A later activation starts with no information target.
    pub fn deactivate(&self) {
        let mut registry = self.0.borrow_mut();
        registry.active = false;
        Self::clear_target(&mut registry);
    }
    pub(crate) fn activate(&self) {
        self.0.borrow_mut().active = true;
    }
    pub(crate) fn advance(&self, now: Instant) -> (bool, Option<Instant>) {
        let mut registry = self.0.borrow_mut();
        if !registry.active {
            return (false, None);
        }
        if registry.deadline.is_some_and(|at| now >= at) {
            registry.deadline = None;
            registry.opened = registry.hovered.as_ref().is_some_and(|id| {
                let key = SourceKey::of(id);
                registry.visible(&key).is_some() && !registry.open.contains(&key)
            });
            return (registry.opened, None);
        }
        (false, registry.deadline)
    }
    pub(crate) fn update_timer<Message>(&self, event: &Event, shell: &mut Shell<'_, Message>) {
        let now = match event {
            Event::Window(cosmic::iced::window::Event::RedrawRequested(at)) => redraw_time(*at),
            _ => now(),
        };
        let (changed, deadline) = self.advance(now);
        if changed {
            shell.invalidate_layout();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
        // The card opens when its delay is over
        if let Some(at) = deadline {
            crate::frames::request(shell, crate::frames::Kind::Timer, at);
        }
    }
    /// Opens the information of the focused control's source at once; false
    /// when the control has none.
    fn open_information_for(&self, id: &Id) -> bool {
        let source = {
            let registry = self.0.borrow();
            registry
                .focus_source(&SourceKey::of(id))
                .cloned()
                .or_else(|| registry.has_help(&SourceKey::of(id)).then(|| id.clone()))
        };
        let Some(source) = source else {
            return false;
        };
        self.target_at(&source, false, now());
        let mut registry = self.0.borrow_mut();
        if registry.hovered.as_ref() == Some(&source) && registry.active {
            registry.deadline = None;
            registry.opened = true;
            registry.suppressed = false;
            return true;
        }
        false
    }
    pub(crate) fn information_key<Message>(
        &self,
        event: &Event,
        focused: Option<&Id>,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
            return false;
        };
        let information = modifiers.alt()
            && !modifiers.control()
            && !modifiers.logo()
            && matches!(key, keyboard::Key::Character(value) if value.eq_ignore_ascii_case("h"));
        if information {
            // A shortcut must not swallow a key it does not use: only an
            // Alt+H that opened information is handled
            let opened = focused.is_some_and(|id| self.open_information_for(id));
            if opened {
                shell.invalidate_layout();
                crate::frames::redraw(shell, crate::frames::Kind::Change);
                shell.capture_event();
            }
            return opened;
        }
        if is_escape(event) && self.dismiss_information() {
            shell.invalidate_layout();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
            shell.capture_event();
            return true;
        }
        false
    }
    /// The window's view is traversed next: nothing recorded before is so any
    /// longer.
    pub(crate) fn begin(&self, open: impl IntoIterator<Item = Id>) {
        let mut registry = self.0.borrow_mut();
        registry.last = Layer::default();
        registry.under.clear();
        registry.round = None;
        drop(registry);
        self.set_open(open);
    }
    /// How many layers of the window have been traversed
    pub(crate) fn layers(&self) -> usize {
        self.0.borrow().under.len() + 1
    }
    /// The layer with `under` layers under it is traversed next. What it and
    /// those above it recorded the last time is so no longer: a layer is
    /// traversed again at each step of an event.
    pub(crate) fn begin_layer(&self, under: usize) {
        let mut registry = self.0.borrow_mut();
        let before = std::mem::take(&mut registry.last);
        if registry.under.len() < under {
            registry.under.push(before);
        } else {
            registry.under.truncate(under);
        }
    }
    /// The sources whose menus are open, and the control that asked for the
    /// chain they are in
    pub(crate) fn set_open(&self, open: impl IntoIterator<Item = Id>) {
        let open = open.into_iter().map(|id| SourceKey::of(&id)).collect();
        self.0.borrow_mut().open = open;
    }
    /// What is traversed until the guard is dropped lies in a source that
    /// has a menu, and so is the nearest to answer a control in it.
    pub(crate) fn answer(&self, answer: Answer) -> Answering {
        Answering {
            anchors: self.clone(),
            outer: self.0.borrow_mut().round.replace(answer),
        }
    }
    /// A control that asks for a menu has been traversed: `id` is its own for
    /// as long as its widget exists, and `focus` what of it can have the
    /// focus. Where nothing round it answers there is nothing to record, and
    /// its press opens nothing.
    pub(crate) fn record_control(
        &self,
        id: &Id,
        bounds: Rectangle,
        viewport: &Rectangle,
        focus: Option<Id>,
    ) {
        let mut registry = self.0.borrow_mut();
        let Some(Answer {
            source,
            bounds: round,
            place,
        }) = registry.round.clone()
        else {
            return;
        };
        let at = Rectangle {
            x: bounds.x - round.x,
            y: bounds.y - round.y,
            ..bounds
        };
        let control = Control {
            id: id.clone(),
            seen: bounds.intersection(viewport),
            source,
            place: place.unwrap_or(MenuPlace::At(SourceRegion::Control(at))),
            focus,
        };
        registry.last.controls.insert(SourceKey::of(id), control);
    }
    /// The control `id`, if something answers it
    pub(crate) fn control(&self, id: &Id) -> Option<Control> {
        let registry = self.0.borrow();
        let key = SourceKey::of(id);
        registry.find(|layer| layer.controls.get(&key)).cloned()
    }
    /// The control `id` that asked for the menu of `source`, as it is now, or
    /// None where another source answers it by now. Where it is no longer
    /// there, a view of another form (a narrower stage) has made the control's
    /// widget anew: it is then the one control that `source` answers, if there
    /// is one alone.
    pub(crate) fn control_of(&self, source: &Id, id: &Id) -> Option<Control> {
        let source = SourceKey::of(source);
        let answers = |control: &Control| SourceKey::of(&control.source) == source;
        if let Some(asked) = self.control(id) {
            return Some(asked).filter(answers);
        }
        let registry = self.0.borrow();
        // The source is in one layer, and so is what it answers
        registry.find(|layer| {
            let mut all = layer.controls.values().filter(|it| answers(it));
            let only = all.next()?;
            all.next().is_none().then(|| only.clone())
        })
    }
    /// The cards that are shown, now that the window has been traversed, and
    /// with that the information that can still be
    pub(crate) fn set_surfaces(&self, surfaces: Vec<Rectangle>) {
        self.0.borrow_mut().surfaces = surfaces;
        self.prune_information();
    }
    pub(crate) fn focused_trigger(&self, id: &Id) -> bool {
        let registry = self.0.borrow();
        let source = registry.focus_source(&SourceKey::of(id)).unwrap_or(id);
        registry
            .visible(&SourceKey::of(source))
            .is_some_and(|source| source.trigger)
    }
    /// Whether a press at `point` is on a control that opens another menu
    /// than that of `open`, the open one's source, so that it switches menus
    /// in one press. A right press (`context`) also counts a context menu's
    /// source, the open one included: right-clicking again opens the menu
    /// where the pointer is now.
    ///
    /// The controls that count are those of the layer that the open source is
    /// in, and of the layers over it, be they a dialog or a tooltip. What lies
    /// under that layer it covers.
    pub(crate) fn trigger_at(&self, point: Point, open: Option<&Id>, context: bool) -> bool {
        let registry = self.0.borrow();
        let open = open.map(SourceKey::of);
        let covered = |layer: &&Layer| open.as_ref().is_some_and(|it| !layer.present.contains(it));
        let layers = registry.under.iter().chain([&registry.last]);
        let layers = layers.skip_while(covered);
        if context
            && layers
                .clone()
                .flat_map(|layer| layer.visible.values())
                .any(|source| source.context && source.bounds.contains(point))
        {
            return true;
        }
        // What the controls at the point open: a declared menu by a control
        // inside its source, a root of the app's by the trigger itself
        let declared = layers
            .clone()
            .flat_map(|layer| layer.controls.values())
            .filter(|control| control.seen.is_some_and(|seen| seen.contains(point)))
            .map(|control| SourceKey::of(&control.source));
        let provided = layers
            .flat_map(|layer| &layer.visible)
            .filter(|(_, source)| source.trigger && source.bounds.contains(point))
            .map(|(id, _)| id.clone());
        let opened: Vec<_> = declared.chain(provided).collect();
        // Closing the open menu by its own control consumes the press.
        // Otherwise the control's native pressed state could survive the
        // close rebuild and reopen the menu on release using the new view's
        // opening callback.
        let own = open.as_ref().is_some_and(|open| opened.contains(open));
        !opened.is_empty() && !own
    }
    #[cfg(test)]
    pub(crate) fn record(&self, id: Id, bounds: Rectangle, viewport: Rectangle, trigger: bool) {
        self.record_source(&id, bounds, &viewport, trigger, false, None);
    }
    /// The source `id` of a menu, and whether a right press on it opens the
    /// menu (`context`). The content of such a source (a whole conversation,
    /// say) is not walked for what it draws, as that of a source of
    /// information is.
    pub(crate) fn record_menu(
        &self,
        id: &Id,
        bounds: Rectangle,
        viewport: &Rectangle,
        context: bool,
    ) {
        self.record_source(id, bounds, viewport, false, context, None);
    }
    fn record_source(
        &self,
        id: &Id,
        bounds: Rectangle,
        viewport: &Rectangle,
        trigger: bool,
        context: bool,
        content: Option<Rectangle>,
    ) {
        self.0.borrow_mut().last.present.insert(SourceKey::of(id));
        let full_bounds = bounds;
        if let Some(bounds) = bounds
            .intersection(viewport)
            .filter(|bounds| bounds.width > 0.0 && bounds.height > 0.0)
        {
            let mut registry = self.0.borrow_mut();
            let key = SourceKey::of(id);
            let earlier = registry.last.visible.get(&key);
            let trigger = trigger || earlier.is_some_and(|source| source.trigger);
            let context = context || earlier.is_some_and(|source| source.context);
            let full = full_bounds;
            // A source that draws no information of its own (a menu's)
            // keeps what another source of the same id found
            let content = content
                .and_then(|content| content.intersection(&bounds))
                .filter(|content| content.width > 0.0 && content.height > 0.0)
                .or(earlier.and_then(|source| source.content));
            registry.last.visible.insert(
                key,
                Source {
                    bounds,
                    full,
                    trigger,
                    context,
                    content,
                },
            );
        }
    }
}

pub(crate) fn is_escape(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        })
    )
}

#[derive(Clone)]
pub(crate) struct RegistrySnapshot(Registry);

pub(crate) struct RegistryTransaction {
    anchors: Anchors,
    saved: Option<Registry>,
}
impl Drop for RegistryTransaction {
    fn drop(&mut self) {
        if let Some(saved) = self.saved.take() {
            *self.anchors.0.borrow_mut() = saved;
        }
    }
}

/// A source's identity as its widgets read it: the declared id, or for a
/// legacy source the one its tree retains ([`retained_source`]).
#[derive(Clone)]
pub(crate) struct Ident(Rc<RefCell<Id>>);

impl Ident {
    pub(crate) fn new(id: Id) -> Self {
        Self(Rc::new(RefCell::new(id)))
    }
    pub(crate) fn get(&self) -> Id {
        self.0.borrow().clone()
    }
    /// The identity the tree keeps
    pub(crate) fn set(&self, id: Id) {
        *self.0.borrow_mut() = id;
    }
}

/// Register `content` as source `id` of the registry `owner` resolves to.
pub(crate) fn source<'a, Message: 'a>(
    owner: Owner,
    id: Id,
    content: Element<'a, Message>,
    trigger: bool,
    information: Option<(crate::layout::SourceId, u64)>,
) -> Element<'a, Message> {
    Element::new(SourceWidget {
        id: Ident::new(id),
        retained: None,
        at: None,
        content,
        owner,
        trigger,
        information,
    })
}

/// A source whose identity is retained by its place in the widget tree: it
/// keeps the one it first had while the tree keeps the widget, and takes a
/// new one when `content_key` changes, so another occupant of the place is
/// a new source with its own delay. `id` is what the declaring widgets read.
pub(crate) fn retained_source<'a, Message: 'a>(
    owner: Owner,
    id: Ident,
    content_key: u64,
    at: Option<f32>,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    Element::new(SourceWidget {
        id,
        retained: Some(content_key),
        at,
        content,
        owner,
        trigger: false,
        information: None,
    })
}

/// What a retained source's tree keeps.
struct Retained {
    id: Id,
    content_key: u64,
}

struct SourceWidget<'a, Message> {
    id: Ident,
    retained: Option<u64>,
    /// The source is the point this far from its content's left edge
    at: Option<f32>,
    content: Element<'a, Message>,
    owner: Owner,
    trigger: bool,
    information: Option<(crate::layout::SourceId, u64)>,
}
impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for SourceWidget<'a, Message> {
    forward_widget!(Message, Theme, Renderer; children, size, layout, draw, update, operate, mouse_interaction, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        match self.retained {
            Some(_) => tree::Tag::of::<Retained>(),
            None => tree::Tag::stateless(),
        }
    }
    fn state(&self) -> tree::State {
        match self.retained {
            Some(content_key) => tree::State::new(Retained {
                id: self.id.get(),
                content_key,
            }),
            None => tree::State::None,
        }
    }
    fn diff(&mut self, tree: &mut Tree) {
        if let Some(content_key) = self.retained {
            let kept = tree.state.downcast_mut::<Retained>();
            if kept.content_key != content_key {
                *kept = Retained {
                    id: Id::unique(),
                    content_key,
                };
            }
            self.id.set(kept.id.clone());
        }
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let mut bounds = Rectangle {
            x: layout.bounds().x + translation.x,
            y: layout.bounds().y + translation.y,
            ..layout.bounds()
        };
        if let Some(at) = self.at {
            bounds = Rectangle {
                x: bounds.x + at - 0.5,
                width: 1.0,
                ..bounds
            };
        }
        let Some(anchors) = self.owner.resolve() else {
            return self.content.as_widget_mut().overlay_in(
                &mut tree.children,
                layout,
                renderer,
                viewport,
                translation,
            );
        };
        let id = self.id.get();
        // The content drawn inside the source, for information cards; a
        // point source (`at`) is already exact
        let content = self.at.is_none().then(|| {
            let mut probe = ContentProbe::default();
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                &mut probe,
            );
            probe.union.map(|content| Rectangle {
                x: content.x + translation.x,
                y: content.y + translation.y,
                ..content
            })
        });
        anchors.record_source(
            &id,
            bounds,
            viewport,
            self.trigger,
            false,
            content.flatten(),
        );
        // A trigger is the source of the menu it opens
        if self.trigger {
            let (open, focus) = (anchors.is_open(&id), None);
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                &mut Told { open, focus },
            );
        }
        if let Some((source, revision)) = self.information {
            let mut reports = crate::layout::SourceReports::default();
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                &mut reports,
            );
            let mut matching = reports.into_reports().into_iter().filter(|accepted| {
                accepted.report.source == source && accepted.report.revision == revision
            });
            let report = matching.next();
            let unique = matching.next().is_none();
            let key = SourceKey::of(&id);
            let mut registry = anchors.0.borrow_mut();
            registry.last.information.remove(&key);
            if unique
                && registry.last.visible.contains_key(&key)
                && let Some(report) = report
            {
                registry.last.information.insert(key, report.report);
            }
        }
        self.content.as_widget_mut().overlay_in(
            &mut tree.children,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    #[test]
    fn rebuilt_named_ids_resolve_the_same_source_without_aliasing_other_ids() {
        let anchors = Anchors::default();
        let bounds = Rectangle::new(Point::new(20.0, 30.0), Size::new(40.0, 20.0));
        let window = Rectangle::with_size(Size::new(300.0, 200.0));
        anchors.record(Id::new("source"), bounds, window, true);
        assert_eq!(
            anchors.visible(&Id::new("source")),
            Some(bounds),
            "fresh native IDs with the same custom name resolve after view rebuilding"
        );
        assert_eq!(anchors.visible(&Id::new("different-source")), None);
        // Source/hover wrappers may register the same name independently.
        anchors.record(Id::new("source"), bounds, window, false);
        assert!(
            anchors.trigger_at(Point::new(30.0, 40.0), None, false),
            "duplicate named source registration preserves its trigger marker"
        );
        let first = Id::unique();
        let second = Id::unique();
        anchors.record(first.clone(), bounds, window, false);
        assert_eq!(anchors.visible(&first), Some(bounds));
        assert_eq!(
            anchors.visible(&second),
            None,
            "distinct unique IDs remain distinct"
        );
    }

    /// A layer traversed again drops what it and those above it recorded, and
    /// nothing of those under it. A press beside an open menu is for the
    /// controls of the layer its source is in and of those over it, and not
    /// for what that layer covers.
    #[test]
    fn a_layer_traversed_again_begins_anew_with_all_above_it() {
        const NAMES: [&str; 3] = ["view", "dialog", "over it"];
        let anchors = Anchors::default();
        let window = Rectangle::with_size(Size::new(300.0, 200.0));
        let place = |of: usize| Point::new(50.0 * of as f32, 0.0);
        let record = |of: usize| {
            let bounds = Rectangle::new(place(of), Size::new(40.0, 20.0));
            anchors.record(Id::new(NAMES[of]), bounds, window, true);
        };
        let layer = |under: usize| {
            anchors.begin_layer(under);
            record(under);
        };
        let shown = || NAMES.map(|name| anchors.present(&Id::new(name)));
        // Whether a press on each control switches from the menu of `open`
        let switches = |open: &'static str| {
            [0, 1, 2].map(|of| {
                let at = place(of) + Vector::new(10.0, 10.0);
                anchors.trigger_at(at, Some(&Id::new(open)), false)
            })
        };
        anchors.begin([]);
        record(0);
        layer(1);
        layer(2);
        assert_eq!((shown(), anchors.layers()), ([true; 3], 3));
        assert_eq!(switches("view"), [false, true, true]);
        assert_eq!(switches("dialog"), [false, false, true]);
        assert_eq!(switches("over it"), [false; 3]);
        layer(1);
        assert_eq!((shown(), anchors.layers()), ([true, true, false], 2));
        assert_eq!(switches("view"), [false, true, false]);
        anchors.begin([]);
        assert_eq!((shown(), anchors.layers()), ([false; 3], 1));
    }

    #[test]
    fn named_open_and_hover_ownership_use_the_same_canonical_source_key() {
        let anchors = Anchors::default();
        let bounds = Rectangle::with_size(Size::new(40.0, 20.0));
        anchors.record(Id::new("source"), bounds, bounds, true);
        anchors.register_information(&Id::new("source"), []);
        assert!(anchors.claim_hover(&Id::new("source")));
        assert!(anchors.hover_is_owner(&Id::new("source")));
        anchors.release_hover(&Id::new("other"));
        assert!(anchors.hover_is_owner(&Id::new("source")));
        anchors.begin([Id::new("source")]);
        anchors.record(Id::new("source"), bounds, bounds, true);
        assert!(anchors.is_open(&Id::new("source")));
        assert!(!anchors.is_open(&Id::new("other")));
        assert!(
            !anchors.claim_hover(&Id::new("source")),
            "the live open source suppresses only its own hover card"
        );
        assert_eq!(anchors.hovered(), None);
    }
}

#[cfg(test)]
mod information_state_tests {
    use super::*;
    use cosmic::iced::Point;

    fn sources() -> (Anchors, Id, Id) {
        let anchors = Anchors::default();
        let first = Id::new("first-info");
        let second = Id::new("second-info");
        let window = Rectangle::with_size(Size::new(400.0, 300.0));
        for (id, x) in [(&first, 0.0), (&second, 100.0)] {
            anchors.record(
                id.clone(),
                Rectangle::new(Point::new(x, 0.0), Size::new(80.0, 40.0)),
                window,
                false,
            );
            anchors.register_information(id, []);
        }
        (anchors, first, second)
    }

    #[test]
    fn pointer_and_keyboard_share_delay_and_target_change_restarts_it() {
        let (anchors, first, second) = sources();
        let start = Instant::now();
        assert!(anchors.target_at(&first, true, start));
        assert!(!anchors.advance(start + INFORMATION_DELAY / 2).0);
        assert!(anchors.target_at(&second, false, start + INFORMATION_DELAY / 2));
        assert!(!anchors.advance(start + INFORMATION_DELAY).0);
        assert!(!anchors.information_visible(&first));
        assert!(
            anchors
                .advance(start + INFORMATION_DELAY + INFORMATION_DELAY / 2)
                .0
        );
        assert!(anchors.information_visible(&second));
    }

    #[test]
    fn dismissed_target_stays_suppressed_until_leave_and_new_target() {
        let (anchors, first, _) = sources();
        let start = Instant::now();
        anchors.target_at(&first, true, start);
        anchors.advance(start + INFORMATION_DELAY);
        assert!(anchors.dismiss_information());
        // Motion inside the same source is not entering another target.
        anchors.target_at(&first, true, start + INFORMATION_DELAY * 2);
        assert!(!anchors.advance(start + INFORMATION_DELAY * 3).0);
        assert!(!anchors.information_visible(&first));
        anchors.release_hover(&first);
        anchors.target_at(&first, true, start + INFORMATION_DELAY * 4);
        assert!(anchors.advance(start + INFORMATION_DELAY * 5).0);
    }

    #[test]
    fn latest_owner_leaving_does_not_resurrect_earlier_keyboard_target() {
        let (anchors, first, second) = sources();
        let start = Instant::now();
        anchors.target_at(&first, false, start);
        anchors.target_at(&second, true, start + INFORMATION_DELAY);
        anchors.release_hover(&second);
        assert_eq!(anchors.hovered(), None);
        assert_eq!(
            anchors.advance(start + INFORMATION_DELAY * 3),
            (false, None)
        );
        // Leaving a nonowner pointer source cannot dismiss the keyboard owner.
        anchors.target_at(&first, false, start + INFORMATION_DELAY * 4);
        anchors.release_hover(&first);
        assert_eq!(anchors.hovered(), Some(first));
    }

    #[test]
    fn deactivation_and_disappearing_source_cancel_pending_openings() {
        let (anchors, first, _) = sources();
        let start = Instant::now();
        anchors.target_at(&first, false, start);
        anchors.deactivate();
        anchors.activate();
        assert_eq!(
            anchors.advance(start + INFORMATION_DELAY * 3),
            (false, None)
        );
        assert_eq!(anchors.hovered(), None);
        anchors.target_at(&first, false, start + INFORMATION_DELAY * 4);
        anchors.begin([]);
        anchors.prune_information();
        assert_eq!(
            anchors.advance(start + INFORMATION_DELAY * 6),
            (false, None)
        );
    }

    #[test]
    fn rejected_native_probe_cannot_publish_information_ownership_or_timer() {
        let (anchors, first, second) = sources();
        let start = Instant::now();
        anchors.target_at(&first, false, start);
        let snapshot = anchors.snapshot();
        {
            let _trial = anchors.transaction(&snapshot);
            anchors.target_at(&second, true, start + INFORMATION_DELAY);
            anchors.advance(start + INFORMATION_DELAY * 3);
            anchors.deactivate();
        }
        assert_eq!(anchors.hovered(), Some(first.clone()));
        assert!(anchors.advance(start + INFORMATION_DELAY).0);
        assert!(anchors.information_visible(&first));
    }

    #[test]
    fn a_frozen_clock_ignores_the_time_a_slow_thread_takes() {
        let clock = FrozenClock::new();
        let (anchors, first, _) = sources();
        anchors.claim_hover(&first);
        std::thread::sleep(INFORMATION_DELAY + INFORMATION_DELAY / 2);
        // Neither an event with no time of its own nor a frame dated now
        // lets the delay run out
        let key = Event::Keyboard(keyboard::Event::ModifiersChanged(
            keyboard::Modifiers::empty(),
        ));
        let frame = Event::Window(cosmic::iced::window::Event::RedrawRequested(Instant::now()));
        for event in [&key, &frame] {
            let (changed, _) = anchors.advance(match event {
                Event::Window(cosmic::iced::window::Event::RedrawRequested(at)) => redraw_time(*at),
                _ => now(),
            });
            assert!(!changed);
        }
        // The test lets time pass, and it passes exactly
        clock.pass(INFORMATION_DELAY - Duration::from_millis(1));
        assert!(!anchors.advance(now()).0);
        clock.pass(Duration::from_millis(1));
        assert!(anchors.advance(now()).0);
        // A frame dated ahead counts by its lead
        assert!(redraw_time(Instant::now() + INFORMATION_DELAY) > now());
        // A second clock starts where the first stands
        let moved = now();
        let second = FrozenClock::new();
        assert_eq!(now(), moved);
        drop(second);
        drop(clock);
        assert!(now() >= Instant::now() - Duration::from_secs(1));
    }
}
