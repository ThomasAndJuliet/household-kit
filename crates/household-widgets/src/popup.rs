// SPDX-License-Identifier: GPL-3.0-only

//! A chain of pop-up panels, inside the window: a menu with its open submenus.
//! It places each [`Panel`] by its [`Attachment`], and keeps what lasts from one
//! view to the next: the keyboard's target, and the state of each panel's own
//! controls. What is open is not the chain's to say: it is given the panels of
//! each view, and answers with the messages that close or change it.
//!
//! A panel hangs from a source registered in [`Anchors`] while the window is
//! traversed, or from a given rectangle. The chain clips by the source's
//! visible part, and lets one press switch from one trigger's chain to
//! another's. It knows nothing of the kinds of widgets in a panel.
//!
//! What the chain stands over, and who has the focus once it has closed, is the
//! window's root to say (`crate::window_layers`). The window's owner
//! ([`crate::window`]) says what is open and makes the panels.

use crate::focus::{FocusEffect, FocusProbe, give_focus};
use crate::layout::{
    AttachedPlan, Attachment, ChainCard, ChainFailure, NoFit, RetainedGeometry, Stage,
    choose_attached_avoiding, choose_attached_chain, commit_attached_retaining_avoiding,
    isolate_named_state, with_named_states,
};
use crate::list_navigation::{Axis, EndPolicy, Navigation};
use crate::window::SourceRegion;
use crate::window_layers::{Act, Asked, State};
#[cfg(test)]
pub(crate) use crate::window_layers::{Host, host};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Padding, Point, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme, widget};

#[path = "popup_anchor.rs"]
mod anchor;
pub use anchor::{Anchors, FrozenClock, INFORMATION_DELAY, drawn};
pub(crate) use anchor::{
    Answer, Ident, Told, is_escape, now, redraw_time, retained_source, source,
};

#[path = "popup_state.rs"]
mod state;
pub use state::state_scope;

/// A place among a panel's rows that the arrows go to, in the order they go:
/// which control it is, and what Right opens from it. A panel's controls hear
/// a key first, and the one that has the focus acts on Enter and Space itself,
/// as any button does; so a target says nothing of what it does. A row that
/// cannot be chosen is a target too, as it says there why
/// ([`menu_parts::ActionRow`](crate::menu_parts::ActionRow)).
///
/// `id` is the identity of a control that can have the focus. The panel does
/// not look at what kind it is.
pub struct FocusTarget<Message> {
    pub id: Id,
    /// What Right publishes here: the message that opens the row's submenu
    pub open: Option<Message>,
    /// The control shows itself that it has the focus
    /// ([`shows_its_focus`](Self::shows_its_focus))
    shows_focus: bool,
}
impl<Message> FocusTarget<Message> {
    pub fn new(id: impl Into<Id>) -> Self {
        Self {
            id: id.into(),
            open: None,
            shows_focus: false,
        }
    }
    /// The control shows whenever it has the focus, as a text box does by its
    /// caret. A row shows it only once a key has moved the focus there. So a
    /// panel that begins at this target gives it the focus also where the
    /// pointer opened the panel ([`Panel::focus_first`]).
    pub fn shows_its_focus(mut self) -> Self {
        self.shows_focus = true;
        self
    }
    pub fn open(mut self, message: Message) -> Self {
        self.open = Some(message);
        self
    }
}

pub struct Panel<'a, Message> {
    pub attachment: Attachment,
    pub stages: Vec<Stage<'a, Message>>,
    pub targets: Vec<FocusTarget<Message>>,
    embedded: Vec<Vec<Stage<'a, Message>>>,
    lateral: Option<(Message, Message)>,
    parent_edges: bool,
    surface_insets: Padding,
    source: Option<Id>,
    region: Option<SourceRegion>,
    lateral_only: bool,
    focus_first: bool,
    /// The target the keyboard begins at, where that is not the first
    initial_target: Option<usize>,
    relative: bool,
    key: u64,
    reset_native: bool,
    retained: RetainedGeometry,
    content: Element<'a, Message>,
    selection: Result<AttachedPlan, NoFit>,
}
impl<'a, Message: 'a> Panel<'a, Message> {
    pub fn new(attachment: Attachment, stages: Vec<Stage<'a, Message>>) -> Self {
        Self {
            attachment,
            stages,
            targets: Vec::new(),
            embedded: Vec::new(),
            lateral: None,
            parent_edges: false,
            surface_insets: Padding::ZERO,
            source: None,
            region: None,
            lateral_only: false,
            focus_first: false,
            initial_target: None,
            relative: false,
            key: 0,
            reset_native: true,
            retained: RetainedGeometry::default(),
            content: widget::space().width(0).height(0).into(),
            selection: Err(NoFit { attempted: 0 }),
        }
    }
    /// Component-owned compositions embedding one, two, ... following logical
    /// levels in this surface. These are queried only after the next attached
    /// level exhausts its permitted candidates. The host never inspects them.
    pub fn embedded_compositions(mut self, alternatives: Vec<Vec<Stage<'a, Message>>>) -> Self {
        self.embedded = alternatives;
        self
    }
    /// The compositions given to [`Self::embedded_compositions`], for the
    /// tests of a component that makes them
    #[cfg(test)]
    pub(crate) fn into_embedded(self) -> Vec<Vec<Stage<'a, Message>>> {
        self.embedded
    }
    /// A menu bar's menu: Left at this root panel publishes `previous`, and
    /// Right where the keyboard's target opens no submenu publishes `next`
    /// (at any depth), opening the bar's neighbouring menus.
    pub fn lateral(mut self, previous: Message, next: Message) -> Self {
        self.lateral = Some((previous, next));
        self
    }
    /// Keep a row's vertical anchor while placing side candidates beyond its
    /// parent's complete surface. This includes the parent's declared chrome.
    pub fn beside_previous_surface(mut self) -> Self {
        self.parent_edges = true;
        self
    }
    /// The measured outer box includes reserved shadow. Attach visible surfaces
    /// at their actual edges while still constraining the complete paint box.
    pub fn surface_insets(mut self, insets: Padding) -> Self {
        self.surface_insets = insets;
        self
    }
    fn stages_for(&self, span: usize) -> &[Stage<'a, Message>] {
        composition(&self.stages, &self.embedded, span)
    }
    /// The panel's targets as its navigation knows them
    fn entries(&self) -> Vec<Id> {
        let ids = self.targets.iter().map(|target| target.id.clone());
        ids.collect()
    }
    /// The attachment's anchor is expressed in the preceding panel's local
    /// coordinates. A submenu follows that panel when the window is resized.
    pub fn relative_to_previous(mut self) -> Self {
        self.relative = true;
        self
    }
    /// Resolve this panel's anchor from the source's live, clipped native
    /// geometry. An absent/hidden source is explicit NoFit, never stale bounds.
    pub fn source(mut self, id: impl Into<Id>) -> Self {
        self.source = Some(id.into());
        self
    }
    /// The source it was given ([`Self::source`])
    pub(crate) fn hangs_from(&self) -> Option<&Id> {
        self.source.as_ref()
    }
    /// Anchor at `region` of the [`source`](Self::source): the pointer's
    /// point for a context menu, the focused control for one opened from the
    /// keyboard. The region follows the source; once it is out of view the
    /// panel has no fit.
    pub fn source_region(mut self, region: SourceRegion) -> Self {
        self.region = Some(region);
        self
    }
    /// A level opened by the pointer resting on its row: it shows as a card
    /// of its own beside its parent or not at all, never as an inline
    /// expansion, which opens only explicitly (12 Nov 2026). With
    /// no room beside, the chain reports no fit at its depth.
    pub fn lateral_only(mut self) -> Self {
        self.lateral_only = true;
        self
    }
    /// The keyboard goes to the first opted-in target: as this panel session
    /// opens, where a key opened it, and else as Down is pressed. A panel the
    /// pointer opened gives a row no focus: the outline is for one who works
    /// by the keyboard. A target that
    /// [shows its focus itself](FocusTarget::shows_its_focus) has it either way.
    pub fn focus_first(mut self) -> Self {
        self.focus_first = true;
        self
    }
    /// The keyboard begins at target `index` rather than at the first, as in
    /// a dropdown's list at the selected option. Where the pointer opened the
    /// list, Down and Up go on from that option, which is marked.
    pub fn focus_initial(mut self, index: usize) -> Self {
        self.focus_first = true;
        self.initial_target = Some(index);
        self
    }
    /// A stable identity for this panel session. Change the key when replacing
    /// a root/menu at the same depth; keep it across normal view rebuilds and
    /// resizes. The default key is suitable for one fixed menu definition.
    pub fn key(mut self, key: u64) -> Self {
        self.key = key;
        self
    }
    pub fn focus_targets(mut self, targets: Vec<FocusTarget<Message>>) -> Self {
        self.targets = targets;
        self
    }
    /// The panel's key within one window chain session: a new session is a
    /// new menu even at the same depth with the same declared key.
    pub(crate) fn in_session(mut self, session: u64) -> Self {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (session, self.key).hash(&mut hash);
        self.key = hash.finish();
        self
    }
    pub fn selection(&self) -> &Result<AttachedPlan, NoFit> {
        &self.selection
    }
}

/// What a card draws that shows `span` levels, its own first: a panel's own
/// `stages`, or the composition that embeds the levels after it. One it has
/// no composition for is no stages, which fit nowhere.
fn composition<'s, 'a, Message>(
    stages: &'s [Stage<'a, Message>],
    embedded: &'s [Vec<Stage<'a, Message>>],
    span: usize,
) -> &'s [Stage<'a, Message>] {
    match span.checked_sub(2) {
        None => stages,
        Some(at) => embedded.get(at).map_or(&[], Vec::as_slice),
    }
}

pub(crate) type Provide<'a, Message> = Box<dyn FnOnce() -> Vec<Panel<'a, Message>> + 'a>;

/// The chain a host shows over its content
#[derive(Default)]
pub(crate) enum Open<'a, Message> {
    #[default]
    None,
    /// One is asked for, and its panels are not made yet
    Asked {
        asked: Asked,
        panels: Provide<'a, Message>,
    },
    /// Its panels have been met ([`OpenChain::meet`]). Where there turned out
    /// to be none, no chain is open.
    Met {
        asked: Asked,
        panels: Vec<Panel<'a, Message>>,
    },
}

impl<'a, Message> Open<'a, Message> {
    pub(crate) fn is_some(&self) -> bool {
        self.asked().is_some()
    }
    /// What asked for the chain, where one is open
    pub(crate) fn asked(&self) -> Option<&Asked> {
        match self {
            Self::Asked { asked, .. } => Some(asked),
            Self::Met { asked, panels } => (!panels.is_empty()).then_some(asked),
            Self::None => None,
        }
    }
    pub(crate) fn panels(&self) -> &[Panel<'a, Message>] {
        match self {
            Self::Met { panels, .. } => panels,
            Self::None | Self::Asked { .. } => &[],
        }
    }
    pub(crate) fn panels_mut(&mut self) -> &mut [Panel<'a, Message>] {
        match self {
            Self::Met { panels, .. } => panels,
            Self::None | Self::Asked { .. } => &mut [],
        }
    }
    /// The sources its panels hang from, as far as they are known: the
    /// root's first
    pub(crate) fn sources(&self) -> impl Iterator<Item = &Id> {
        let root = self.asked().and_then(|asked| asked.source.as_ref());
        let others = self.panels().iter().skip(1);
        root.into_iter()
            .chain(others.filter_map(|panel| panel.source.as_ref()))
    }
}

/// What is kept of the chain as a whole
#[derive(Default)]
pub(crate) struct ChainState {
    /// The depth of the panel that the key now handled opens
    pub(crate) keyboard_entry: Option<usize>,
    pub(crate) reported_no_fit: Option<usize>,
    /// How many panels, from the root, have a place in the window
    visible_count: usize,
    pending_focus: Option<Id>,
    /// What the chain sent its last message for, where that was a key. A view
    /// is built after a message and takes this (`Host::diff`): a chain found
    /// closed there was closed by the key, and one that closes later was not.
    pub(crate) act: Option<Act>,
}

/// What is kept of one panel while it is open
pub(crate) struct PanelState {
    /// The key of the panel this is the record of ([`Panel::key`]): a panel
    /// with another key at the same depth is another menu, and starts
    /// afresh. `None` until a panel has been met.
    key: Option<u64>,
    /// The state of the panel's own widgets. It is here, and not among the
    /// children of the host's tree, because the runtime takes the state of
    /// every named widget out of that tree as it builds a view, and gives
    /// back only what is claimed before the view has been laid out. A
    /// panel is made later than that ([`OpenChain::meet`]).
    tree: Tree,
    source: Option<Id>,
    navigation: Navigation<Id>,
    /// Which of the panel's targets has the keyboard's focus
    focused: Option<usize>,
    /// The panel is worked by the keyboard: a key opened it, or has moved to a
    /// target since the last press in the menu. The focus is on a row then, or
    /// comes back to it from the submenu that it opened.
    keyboard_target: bool,
    /// The panel has just opened. Once it has a place, its initial target has
    /// the focus where a key opened it or the target shows its focus itself,
    /// and else nothing in the chain has
    initial_focus: bool,
    /// That target's information follows, as the panel was opened from the
    /// keyboard
    entry_information: bool,
    /// The card this panel draws, while it draws one of its own
    plan: Option<AttachedPlan>,
    /// The depth of the panel whose card shows this one: its own, or that of
    /// the ancestor it is embedded in; `None` while no card shows it. A new
    /// panel counts as the root's until the chain is laid out.
    card: Option<usize>,
    /// How many levels this panel's own card shows, itself the first
    span: usize,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            key: None,
            tree: Tree::empty(),
            source: None,
            navigation: Navigation::new(Axis::Vertical).end_policy(EndPolicy::Wrap),
            focused: None,
            keyboard_target: false,
            initial_focus: false,
            entry_information: false,
            plan: None,
            card: Some(0),
            span: 1,
        }
    }
}

/// The open chain on its way to its place among what the window shows.
///
/// What a window shows lies in layers: its view, the pop-ups over the view (a
/// dialog of the toolkit's), what those show over themselves, and so on. A
/// layer is laid out, and then traversed for what it shows over itself, and
/// the traversal puts its sources in the registry. The chain goes up from
/// layer to layer ([`Under`]) and stands over the last, wherever its source
/// is: an open menu is over everything the window shows. It is drawn over all
/// of it, and has each event first; what it takes goes no further.
///
/// By then every source has said that it is there, what its menu is and where
/// it is. So the panels are made at the end of the way up ([`Self::meet`]),
/// and what the window shows information about is looked over there too
/// ([`Anchors::set_surfaces`]), also where no menu is open and there is
/// nothing to put over the last layer.
pub(crate) struct OpenChain<'b, 'a, Message> {
    pub(crate) open: &'b mut Open<'a, Message>,
    pub(crate) state: &'b mut State,
    pub(crate) dismiss: Option<&'b Message>,
    pub(crate) close: Option<&'b (dyn Fn(usize) -> Message + 'a)>,
    pub(crate) no_fit: Option<&'b (dyn Fn(usize) -> Message + 'a)>,
    pub(crate) window: Option<&'b crate::window::Binding<'a, Message>>,
    pub(crate) viewport: Rectangle,
    pub(crate) translation: Vector,
    pub(crate) anchors: &'b Anchors,
    pub(crate) open_sources: &'b [Id],
}

impl<'b, 'a, Message: Clone + 'a> OpenChain<'b, 'a, Message> {
    /// Meet the chain's panels, once for each time the view is built: ask for
    /// them, and bring what is kept of each ([`State::panels`]) in line with
    /// them. A panel is made from what its source declares now, since every
    /// layer has been laid out by the time the chain is over the last.
    pub(crate) fn meet(&mut self) {
        *self.open = match std::mem::take(self.open) {
            Open::Asked { asked, panels } => Open::Met {
                asked,
                panels: panels(),
            },
            met => {
                *self.open = met;
                return;
            }
        };
        let panels = self.open.panels_mut();
        let state = &mut *self.state;
        if !panels.is_empty() {
            // The first panel that closed gives the focus back to the row it
            // was opened from, where that row had it, or a key has closed
            // the panel
            if let Some((parent, closed)) = panels
                .len()
                .checked_sub(1)
                .and_then(|last| state.panels.get(last))
                .zip(state.panels.get(panels.len()))
                && parent.keyboard_target
            {
                state.chain.pending_focus = closed.source.clone();
            }
        }
        state.hold(panels.len());
        let active_depth = state.panels.iter().rposition(|held| held.focused.is_some());
        // A window's chain opened from the keyboard enters as a focused
        // trigger's keyboard opening does
        let keyboard_entry = state.chain.keyboard_entry.take().or_else(|| {
            self.window
                .is_some_and(|window| window.keyboard_open)
                .then_some(0)
        });
        for (depth, (panel, held)) in panels.iter_mut().zip(&mut state.panels).enumerate() {
            panel.reset_native = held.key != Some(panel.key);
            held.source = panel.source.clone();
            if panel.reset_native {
                held.tree = Tree::empty();
                let entered = keyboard_entry == Some(depth);
                held.key = Some(panel.key);
                held.navigation.clear();
                held.focused = None;
                held.keyboard_target = entered;
                held.entry_information = entered;
                held.initial_focus = panel.focus_first;
                held.plan = None;
                state.chain.reported_no_fit = None;
            }
            let previous = held.navigation.current().cloned();
            held.navigation.reconcile(&panel.entries());
            let current = held.navigation.current().cloned();
            if active_depth == Some(depth)
                && held.keyboard_target
                && previous.is_some()
                && previous != current
            {
                state.chain.pending_focus = current.clone();
            }
            // The arrows' place in the panel may be kept with no focus there
            held.focused = held
                .focused
                .and(current)
                .and_then(|id| panel.targets.iter().position(|target| target.id == id));
        }
        if panels.is_empty() {
            state.chain.reported_no_fit = None;
        }
    }
    /// The chain over the last layer, its panels met
    pub(crate) fn stand(self) -> overlay::Element<'b, Message, Theme, Renderer> {
        let asked = self.open.asked();
        let asked = asked.and_then(|asked| asked.control_now(self.anchors));
        let sources = self.open.sources().chain(self.open_sources);
        self.anchors.set_open(sources.cloned().chain(asked));
        let levels = self
            .open
            .panels_mut()
            .iter_mut()
            .zip(&mut self.state.panels)
            .map(|(panel, held)| Level {
                panel,
                held,
                node: layout::Node::default(),
                refused: false,
            })
            .collect();
        overlay::Element::new(Box::new(Chain {
            levels,
            state: &mut self.state.chain,
            dismiss: self.dismiss,
            close: self.close,
            no_fit: self.no_fit,
            activation: self.window.and_then(|window| window.activation.as_ref()),
            viewport: self.viewport,
            translation: self.translation,
            anchors: self.anchors.clone(),
            base_registry: self.anchors.snapshot(),
        }))
    }
}

/// One open level of the chain, with all that is the level's own
struct Level<'b, 'a, Message> {
    panel: &'b mut Panel<'a, Message>,
    held: &'b mut PanelState,
    /// Its card, while the chain is being laid out; empty where it has none
    /// of its own
    node: layout::Node,
    /// A card of its own beside its parent was refused in this layout
    refused: bool,
}

impl<Message> Level<'_, '_, Message> {
    fn has_target(&self, id: &Id) -> bool {
        self.panel.targets.iter().any(|target| &target.id == id)
    }
    /// The target that has the focus. A row that has it shows that: a press
    /// gives a row none ([`crate::press`])
    fn focused_target(&self) -> Option<&FocusTarget<Message>> {
        self.panel.targets.get(self.held.focused?)
    }
    /// A press in the menu: the panel is worked by the pointer from now on. The
    /// arrows go on from the row that is pressed, if one is
    fn pressed(&mut self, at: Option<Point>, anchors: &Anchors) {
        self.held.keyboard_target = false;
        let row = at.and_then(|at| {
            self.panel.targets.iter().find(|target| {
                let row = anchors.visible(&target.id);
                row.is_some_and(|row| row.contains(at))
            })
        });
        if let Some(row) = row {
            self.held.navigation.set_current(&row.id);
        }
    }
}

struct Chain<'b, 'a, Message> {
    /// The chain's levels by depth, the root first
    levels: Vec<Level<'b, 'a, Message>>,
    state: &'b mut ChainState,
    dismiss: Option<&'b Message>,
    close: Option<&'b (dyn Fn(usize) -> Message + 'a)>,
    no_fit: Option<&'b (dyn Fn(usize) -> Message + 'a)>,
    /// A window root's: what to publish before an activation, and which
    /// messages a row publishes are activations
    activation: Option<&'b crate::window::Activation<Message>>,
    viewport: Rectangle,
    translation: Vector,
    anchors: Anchors,
    base_registry: anchor::RegistrySnapshot,
}

impl<'b, 'a, Message> Chain<'b, 'a, Message> {
    /// The levels the card of level `index` shows: that one and those
    /// embedded in it, `span` together
    fn shown_by<'c>(
        &'c mut self,
        index: usize,
        span: usize,
    ) -> impl Iterator<Item = &'c mut Level<'b, 'a, Message>> {
        self.levels.iter_mut().skip(index).take(span)
    }
    /// The room round the visible surface of `card`, for the level beside it
    fn insets_of(&self, card: Option<&ChainCard>) -> Padding {
        card.and_then(|card| self.levels.get(card.index))
            .map_or(Padding::ZERO, |level| level.panel.surface_insets)
    }
    /// Whether the window has the panel's source, in view or not
    fn has_source(&self, panel: &Panel<'_, Message>) -> bool {
        panel
            .source
            .as_ref()
            .is_some_and(|source| self.anchors.present(source))
    }
    /// What Left and Right publish at the ends of a menu bar's menu
    fn lateral(&self) -> Option<&(Message, Message)> {
        self.levels.first()?.panel.lateral.as_ref()
    }
    /// Record which card shows each level. Where that has changed, native
    /// controls move between physical surfaces, and the same compatible
    /// state goes with them. Trial trees have never consumed this state.
    fn assign_cards(&mut self, cards: &[ChainCard]) {
        let mut assigned = vec![(None, 1); self.levels.len()];
        for card in cards {
            let shown = assigned.iter_mut().skip(card.index).take(card.span);
            for (embedded, level) in shown.enumerate() {
                *level = (Some(card.index), if embedded == 0 { card.span } else { 1 });
            }
        }
        let moved = self
            .levels
            .iter()
            .zip(&assigned)
            .any(|(level, assigned)| (level.held.card, level.held.span) != *assigned);
        if moved {
            for (depth, level) in self.levels.iter_mut().enumerate() {
                level.panel.retained.clear();
                if level.held.card != Some(depth) || level.held.plan.is_none() {
                    continue;
                }
                // The surface's named state goes to the store, from
                // which the surface that now owns the controls takes
                // it, and the tree it was in starts again. Where the
                // store cannot be had (`with_named_states`) the tree
                // is left whole: its state stays where it is, and the
                // controls start afresh on their new surface.
                with_named_states(|registry| {
                    registry.extend(level.held.tree.take_all_named());
                    level.held.tree = Tree::empty();
                });
            }
        }
        for (level, (card, span)) in self.levels.iter_mut().zip(assigned) {
            level.held.card = card;
            level.held.span = span;
        }
    }
}

/// What a new card keeps clear of beside its parent: the cards before that
fn obstacles(cards: &[ChainCard]) -> Vec<Rectangle> {
    cards
        .iter()
        .take(cards.len().saturating_sub(1))
        .map(|card| card.plan.bounds)
        .collect()
}

impl<'a, Message: Clone + 'a> Chain<'_, 'a, Message> {
    /// Select one logical target, then apply one native focus operation
    /// across the whole accepted chain (`cards`). Separate physical cards
    /// share a keyboard route; focusing a child must unfocus its ancestors.
    /// `before` is the card each level was shown by before this layout: a
    /// target whose card has changed is focused again on its new one.
    fn settle_focus(&mut self, cards: &[ChainCard], before: &[Option<usize>], renderer: &Renderer) {
        let pending = self.state.pending_focus.take().filter(|id| {
            cards
                .iter()
                .flat_map(|card| self.levels.iter().skip(card.index).take(card.span))
                .any(|level| level.has_target(id))
        });
        let previous = self
            .levels
            .iter()
            .take(self.state.visible_count)
            .rev()
            .find_map(|level| level.panel.targets.get(level.held.focused?))
            .map(|target| target.id.clone());
        let mut initial = None;
        // A panel has opened whose first target would not show the focus
        let mut unseen = false;
        let mut information_entry = None;
        for card in cards {
            for level in self.shown_by(card.index, card.span) {
                if !level.held.initial_focus {
                    continue;
                }
                level.held.initial_focus = false;
                let targets = &level.panel.targets;
                let first = level
                    .panel
                    .initial_target
                    .and_then(|index| targets.get(index))
                    .or_else(|| targets.first());
                if !level.held.keyboard_target && !first.is_some_and(|it| it.shows_focus) {
                    unseen = true;
                    continue;
                }
                let informs = std::mem::take(&mut level.held.entry_information);
                if let Some(target) = first {
                    initial = Some(target.id.clone());
                    if informs {
                        information_entry = Some(target.id.clone());
                    }
                }
            }
        }
        let moved = self
            .levels
            .iter()
            .zip(before)
            .any(|(level, before)| level.held.card != *before);
        // A focus on what nobody is takes it from every card
        let nobody = unseen.then(Id::unique);
        let Some(target) = initial
            .or(pending)
            .or(nobody)
            .or_else(|| moved.then_some(previous).flatten())
        else {
            return;
        };
        let mut native_focus = give_focus(Some(target.clone()), FocusEffect::Moves);
        for card in cards {
            let Some(level) = self.levels.get_mut(card.index) else {
                continue;
            };
            let layout = Layout::new(&level.node);
            let content = level.panel.content.as_widget_mut();
            content.operate(&mut level.held.tree, layout, renderer, &mut native_focus);
        }
        for level in self.levels.iter_mut().take(self.state.visible_count) {
            let targets = &level.panel.targets;
            level.held.focused = targets.iter().position(|entry| entry.id == target);
            if level.held.focused.is_some() {
                level.held.navigation.set_current(&target);
            }
        }
        if information_entry.as_ref() == Some(&target) {
            self.anchors.keyboard_target(&target);
        }
    }
    fn dismiss(&self, shell: &mut Shell<'_, Message>) {
        if let Some(message) = self.dismiss {
            shell.publish(message.clone());
        }
        shell.capture_event();
    }
}

impl<'a, Message: Clone + 'a> overlay::Overlay<Message, Theme, Renderer>
    for Chain<'_, 'a, Message>
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.viewport = Rectangle::with_size(bounds);
        // The named state that moves between cards here is this chain's
        let _named = isolate_named_state();
        for level in &mut self.levels {
            level.held.navigation.reconcile(&level.panel.entries());
            level.refused = false;
        }
        let original_cards: Vec<_> = self.levels.iter().map(|level| level.held.card).collect();
        // No card embeds a level opened by hover
        let lateral_only = self
            .levels
            .iter()
            .position(|level| level.panel.lateral_only);
        // Native scrolling can make a declared source unavailable for a
        // detached card even when a fresh trial starts with scroll offset zero.
        // Each refused detached boundary (`Level::refused`) is permanent for
        // this negotiation, so at most one retry per logical level is possible.
        loop {
            let selection = choose_attached_chain(
                self.levels.len(),
                |index| {
                    let span = self
                        .levels
                        .get(index)
                        .map_or(1, |level| level.panel.embedded.len() + 1);
                    match lateral_only {
                        Some(level) if index < level => span.min(level - index),
                        _ => span,
                    }
                },
                |prefix, index, span| {
                    let panel = match self.levels.get(index) {
                        Some(level) if !level.refused => &*level.panel,
                        _ => return Err(ChainFailure::NoFit(NoFit { attempted: 0 })),
                    };
                    // All source discovery for trial ownership uses fresh trees
                    // and a reversible registry. No trial consumes named state or
                    // changes live focus, hover ownership, or accepted reports.
                    let _named = isolate_named_state();
                    let _speculation = crate::layout::speculate();
                    let _registry = self.anchors.transaction(&self.base_registry);
                    for card in prefix {
                        let stages = self
                            .levels
                            .get(card.index)
                            .map_or(&[][..], |parent| parent.panel.stages_for(card.span));
                        let mut content = widget::space().into();
                        let mut tree = Tree::empty();
                        let node = card
                            .plan
                            .commit(stages, renderer, &mut content, &mut tree)
                            .map_err(ChainFailure::NoFit)?;
                        drop(content.as_widget_mut().overlay(
                            &mut tree,
                            Layout::new(&node),
                            renderer,
                            &self.viewport,
                            Vector::ZERO,
                        ));
                    }
                    let attachment = resolved_attachment(
                        panel,
                        prefix.last(),
                        self.insets_of(prefix.last()),
                        &self.anchors,
                        self.viewport,
                        self.translation,
                    )
                    .ok_or_else(|| {
                        let error = NoFit { attempted: 0 };
                        if self.has_source(panel) {
                            // A valid row can be outside its parent's explicit
                            // scrolling viewport. It still permits embedding.
                            ChainFailure::NoFit(error)
                        } else {
                            ChainFailure::MissingSource(error)
                        }
                    })?;
                    choose_attached_avoiding(
                        panel.stages_for(span),
                        renderer,
                        self.viewport,
                        &attachment,
                        &obstacles(prefix),
                    )
                    .map_err(ChainFailure::NoFit)
                },
            );
            self.assign_cards(&selection.cards);
            self.state.visible_count = selection
                .no_fit
                .as_ref()
                .map_or(self.levels.len(), |(index, _)| *index);
            self.anchors.restore(&self.base_registry);
            for level in &mut self.levels {
                // Embedded logical levels no longer own native content. Never
                // replay a previous detached card during the next named-state
                // reconciliation.
                level.held.plan = None;
                level.panel.selection = Err(NoFit { attempted: 0 });
                level.node = layout::Node::new(Size::ZERO);
            }
            let mut retry = false;
            let mut accepted_cards: Vec<ChainCard> = Vec::new();
            for card in &selection.cards {
                let parent = accepted_cards.last();
                let insets = self.insets_of(parent);
                let Some(level) = self.levels.get(card.index) else {
                    break;
                };
                let attachment = resolved_attachment(
                    level.panel,
                    parent,
                    insets,
                    &self.anchors,
                    self.viewport,
                    self.translation,
                );
                let embeds = attachment.is_some() || self.has_source(level.panel);
                let _isolation = level.panel.reset_native.then(isolate_named_state);
                let placed = attachment.and_then(|attachment| {
                    let Level {
                        panel, held, node, ..
                    } = self.levels.get_mut(card.index)?;
                    panel.reset_native = false;
                    let (plan, placed) = commit_attached_retaining_avoiding(
                        composition(&panel.stages, &panel.embedded, card.span),
                        renderer,
                        self.viewport,
                        &attachment,
                        &mut panel.content,
                        &mut held.tree,
                        &mut panel.retained,
                        &obstacles(&accepted_cards),
                    )
                    .ok()?;
                    *node = placed;
                    Some(plan)
                });
                let Some(plan) = placed else {
                    self.state.visible_count = card.index;
                    if card.index > 0
                        && embeds
                        && let Some(level) = self.levels.get_mut(card.index)
                    {
                        level.refused = true;
                        retry = true;
                    }
                    break;
                };
                for level in self.shown_by(card.index, card.span) {
                    level.panel.selection = Ok(plan.clone());
                    level.panel.reset_native = false;
                }
                if let Some(level) = self.levels.get_mut(card.index) {
                    level.held.plan = Some(plan.clone());
                    drop(level.panel.content.as_widget_mut().overlay(
                        &mut level.held.tree,
                        Layout::new(&level.node),
                        renderer,
                        &self.viewport,
                        Vector::ZERO,
                    ));
                }
                accepted_cards.push(ChainCard {
                    index: card.index,
                    span: card.span,
                    plan,
                });
            }
            if retry {
                continue;
            }
            self.settle_focus(&accepted_cards, &original_cards, renderer);
            let visible = self.state.visible_count;
            if visible == self.levels.len() {
                self.state.reported_no_fit = None;
            }
            for level in self.levels.iter_mut().skip(visible) {
                level.held.plan = None;
            }
            self.anchors.set_surfaces(
                selection
                    .cards
                    .iter()
                    .filter(|card| card.index < visible)
                    .filter_map(|card| self.levels.get(card.index))
                    .map(|level| level.node.bounds())
                    .collect(),
            );
            return layout::Node::with_children(
                bounds,
                self.levels
                    .iter_mut()
                    .map(|level| std::mem::take(&mut level.node))
                    .collect(),
            );
        }
    }
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let top = hit_panel(layout, cursor);
        for (depth, (level, child)) in self.levels.iter().zip(layout.children()).enumerate() {
            if child.bounds().width == 0.0 {
                continue;
            }
            level.panel.content.as_widget().draw(
                &level.held.tree,
                renderer,
                theme,
                style,
                child,
                if top == Some(depth) {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                },
                &self.viewport,
            );
        }
    }
    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        operation.traverse(&mut |operation| {
            for (level, child) in self.levels.iter_mut().zip(layout.children()) {
                if child.bounds().width == 0.0 {
                    continue;
                }
                level.panel.content.as_widget_mut().operate(
                    &mut level.held.tree,
                    child,
                    renderer,
                    operation,
                );
            }
        });
    }
    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let before = self.state.act.take();
        let mut published = Vec::new();
        let mut local = Shell::new(&mut published);
        self.respond(event, layout, cursor, renderer, clipboard, &mut local);
        crate::window::forward_status(&local, shell);
        drop(local);
        self.state.act = if published.is_empty() {
            self.state.act.or(before)
        } else {
            match crate::window::entry_of(event) {
                crate::window::Entry::Keyboard => self.state.act.or(Some(Act::Key)),
                crate::window::Entry::Pointer => None,
            }
        };
        // A row publishes only what it means; the window learns of the
        // activation first, so the chain closes before the action is routed
        if let Some((activated, is_activation)) = self.activation
            && published.iter().any(is_activation)
        {
            shell.publish(activated.clone());
        }
        for message in published {
            shell.publish(message);
        }
    }
    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let Some(index) = hit_panel(layout, cursor) else {
            return mouse::Interaction::None;
        };
        // The level the pointer is over has its layout at the same number.
        // Where either is missing, which this overlay's own layout does not
        // leave, the pointer is over nothing of this overlay's.
        let (Some(child), Some(level)) = (layout.children().nth(index), self.levels.get(index))
        else {
            return mouse::Interaction::None;
        };
        level
            .panel
            .content
            .as_widget()
            .mouse_interaction(&level.held.tree, child, cursor, &self.viewport, renderer)
            .max(mouse::Interaction::Idle)
    }
    fn overlay<'b>(
        &'b mut self,
        layout: Layout<'b>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        // Preserve arbitrary nested child overlays, including explanations for
        // disabled rows. Base overlays are also forwarded by Host::overlay.
        let overlays: Vec<_> = self
            .levels
            .iter_mut()
            .zip(layout.children())
            .filter_map(|(level, child)| {
                if child.bounds().width == 0.0 {
                    return None;
                }
                level.panel.content.as_widget_mut().overlay(
                    &mut level.held.tree,
                    child,
                    renderer,
                    &self.viewport,
                    Vector::ZERO,
                )
            })
            .collect();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }
    fn index(&self) -> f32 {
        0.5
    }
}

impl<'a, Message: Clone + 'a> Chain<'_, 'a, Message> {
    fn respond(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        if matches!(event, Event::Window(cosmic::iced::window::Event::Unfocused)) {
            self.anchors.deactivate();
            self.state.keyboard_entry = None;
            self.dismiss(shell);
            return;
        }
        if matches!(event, Event::Window(cosmic::iced::window::Event::Focused)) {
            self.anchors.activate();
        }
        // Within a menu, Escape dismisses information before the menu
        if is_escape(event) && self.anchors.information_key(event, None, shell) {
            return;
        }
        self.anchors.update_timer(event, shell);
        let layouts: Vec<_> = layout.children().collect();
        let count = self.state.visible_count;
        if count < self.levels.len() && self.state.reported_no_fit != Some(count) {
            self.state.reported_no_fit = Some(count);
            if let Some(no_fit) = self.no_fit {
                shell.publish(no_fit(count));
            }
        }
        let top = hit_panel(layout, cursor);
        let keyboard = matches!(event, Event::Keyboard(_));
        // Native children have first refusal, including editors, sliders and
        // any future custom control. Keys only reach the deepest open panel.
        let keys_go_to = count
            .checked_sub(1)
            .and_then(|last| self.levels.get(last))
            .and_then(|last| last.held.card);
        for depth in (0..count).rev() {
            let Some((level, layout)) = self.levels.get_mut(depth).zip(layouts.get(depth)) else {
                continue;
            };
            if level.held.card != Some(depth) || (keyboard && keys_go_to != Some(depth)) {
                continue;
            }
            // The levels this one's card shows, itself the first
            let shows = depth..(depth + level.held.span).min(count);
            let mut before = FocusProbe::default();
            level.panel.content.as_widget_mut().operate(
                &mut level.held.tree,
                *layout,
                renderer,
                &mut before,
            );
            if matches!(event, Event::Keyboard(_) | Event::Mouse(_)) {
                self.state.keyboard_entry = None;
            }
            let shown = self.levels.get(shows.clone()).unwrap_or_default();
            let opens = |level: &Level<'_, '_, Message>, id: &Id| {
                let mut targets = level.panel.targets.iter();
                targets.any(|target| &target.id == id && target.open.is_some())
            };
            // The submenu takes the place after the level its row is in. That is
            // not after the last level: another submenu may be open, which this
            // one replaces
            if let Some(id) = opened_from(event, before.focused.as_ref())
                && let Some(level) = shown.iter().position(|level| opens(level, id))
            {
                self.state.keyboard_entry = Some(depth + level + 1);
            }
            let Some(level) = self.levels.get_mut(depth) else {
                continue;
            };
            level.panel.content.as_widget_mut().update(
                &mut level.held.tree,
                event,
                *layout,
                if top == Some(depth) {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                },
                renderer,
                clipboard,
                shell,
                &self.viewport,
            );
            let mut probe = FocusProbe::default();
            level.panel.content.as_widget_mut().operate(
                &mut level.held.tree,
                *layout,
                renderer,
                &mut probe,
            );
            for level in self.levels.get_mut(shows).unwrap_or_default() {
                level.held.focused = probe.focused.as_ref().and_then(|id| {
                    level
                        .panel
                        .targets
                        .iter()
                        .position(|target| &target.id == id)
                });
                if is_press(event) {
                    level.pressed(cursor.position(), &self.anchors);
                }
                if let Some(id) = &probe.focused
                    && level.held.navigation.set_current(id)
                    && is_navigation_event(event)
                    && before.focused != probe.focused
                {
                    level.held.keyboard_target = true;
                }
            }
            if is_navigation_event(event) && before.focused != probe.focused {
                if let Some(id) = &probe.focused {
                    self.anchors.keyboard_target(id);
                } else {
                    self.anchors.leave_keyboard_target();
                }
            }
            if shell.is_event_captured() {
                return;
            }
            if keyboard
                && self
                    .anchors
                    .information_key(event, probe.focused.as_ref(), shell)
            {
                return;
            }
        }
        // A wheel outside the chain would scroll the content from under it:
        // it dismisses the chain and is consumed, as a press there is
        if matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. })) && top.is_none() {
            self.dismiss(shell);
            return;
        }
        // A finger is taken as it goes down, as a button of the mouse is. That is
        // all of it: the toolkit scrolls a page by a finger that the page was told
        // went down on it, and works a control by no other, so what this one does
        // until it is lifted is nothing to what is under the menu
        let goes_down = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(cosmic::iced::touch::Event::FingerPressed { .. })
        );
        if goes_down && top.is_none() {
            if cursor.position().is_some_and(|point| {
                self.anchors.trigger_at(
                    point,
                    self.levels
                        .first()
                        .and_then(|level| level.panel.source.as_ref()),
                    matches!(
                        event,
                        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
                    ),
                )
            }) {
                if let Some(message) = self.dismiss {
                    shell.publish(message.clone());
                }
            } else {
                self.dismiss(shell);
            }
            return;
        }
        let Event::Keyboard(keyboard::Event::KeyPressed { key, repeat, .. }) = event else {
            return;
        };
        // The keys that move the target go on while they are held. Those that
        // open, close or choose act as they go down, and their repeats are
        // taken and do nothing (`crate::press`). Once the menu has closed the
        // window takes them (`crate::window_layers`)
        let held = *repeat;
        use keyboard::key::Named;
        let key = match key {
            keyboard::Key::Named(named) => *named,
            keyboard::Key::Character(value) if value.as_str() == " " => Named::Enter,
            _ => return,
        };
        if is_leaving_key(event) {
            self.state.act = Some(Act::Left);
            self.anchors.leave_keyboard_target();
            if let Some(message) = self.dismiss {
                shell.publish(message.clone());
            }
            return;
        }
        if key == Named::ArrowLeft
            && count == 1
            && let Some((previous, _)) = self.lateral()
        {
            if !held {
                self.anchors.leave_keyboard_target();
                shell.publish(previous.clone());
            }
            shell.capture_event();
            return;
        }
        if matches!(key, Named::Escape) || (key == Named::ArrowLeft && count > 1) {
            if held {
                shell.capture_event();
                return;
            }
            self.anchors.leave_keyboard_target();
            if count > 1 {
                // The row that opened it is the keyboard's target now
                if let Some(parent) = self.levels.get_mut(count - 2) {
                    parent.held.keyboard_target = true;
                }
                if let Some(close) = self.close {
                    shell.publish(close(count - 1));
                    shell.capture_event();
                } else {
                    self.dismiss(shell);
                }
            } else {
                self.dismiss(shell);
            }
            return;
        }
        let Some(deepest) = count.checked_sub(1) else {
            return;
        };
        if let Some(direction) = Axis::Vertical.direction(event) {
            let Some(last) = self.levels.get_mut(deepest) else {
                return;
            };
            if last.panel.targets.is_empty() {
                return;
            }
            if last.held.navigation.current().is_none()
                && let Some(initial) = last.panel.initial_target
                && let Some(target) = last.panel.targets.get(initial)
            {
                last.held.navigation.set_current(&target.id);
            }
            let Some(target) = last.held.navigation.navigate(direction).cloned() else {
                return;
            };
            let focused = last
                .panel
                .targets
                .iter()
                .position(|entry| entry.id == target);
            let mut native_focus = give_focus(Some(target.clone()), FocusEffect::Moves);
            let shown = self.levels.iter_mut().zip(&layouts).take(count);
            for (depth, (level, layout)) in shown.enumerate() {
                if level.held.card != Some(depth) {
                    continue;
                }
                let content = level.panel.content.as_widget_mut();
                content.operate(&mut level.held.tree, *layout, renderer, &mut native_focus);
            }
            for (depth, level) in self.levels.iter_mut().enumerate() {
                level.held.focused = None;
                if depth == deepest {
                    level.held.focused = focused;
                    level.held.keyboard_target = true;
                }
            }
            self.anchors.keyboard_target(&target);
            self.anchors.update_timer(event, shell);
            shell.capture_event();
            shell.invalidate_layout();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        } else {
            // Enter and Space are the menu's, though nothing in it has taken
            // them: a row that has the focus acts on them itself. What is under
            // an open menu is not to act on a key meant for the menu
            if key == Named::Enter {
                shell.capture_event();
                return;
            }
            if key != Named::ArrowRight {
                return;
            }
            let target = self.levels.get(deepest).and_then(Level::focused_target);
            let action = target
                .and_then(|target| target.open.as_ref())
                .or_else(|| self.lateral().map(|(_, next)| next));
            if let Some(action) = action {
                if !held {
                    shell.publish(action.clone());
                }
                shell.capture_event();
            }
        }
    }
}

fn resolved_attachment<Message>(
    panel: &Panel<'_, Message>,
    previous: Option<&ChainCard>,
    parent_insets: Padding,
    anchors: &Anchors,
    window: Rectangle,
    translation: Vector,
) -> Option<Attachment> {
    let mut attachment = panel.attachment.clone();
    // A card meets what it hangs from at its visible edge, not at its
    // shadow's, whatever that is: a control, a row, a pointer
    attachment.surface_insets = panel.surface_insets;
    if let Some(source) = &panel.source {
        attachment.anchor = match panel.region {
            Some(region) => match anchors.visible_region(source, region)? {
                SourceRegion::Pointer(at) => inside(at, window, panel.surface_insets),
                SourceRegion::Control(seen) => seen,
            },
            None => anchors.visible(source)?,
        };
        if panel.parent_edges
            && let Some(parent) = previous
        {
            let insets = parent_insets;
            attachment.anchor.x = parent.plan.bounds.x + insets.left;
            attachment.anchor.width =
                (parent.plan.bounds.width - insets.left - insets.right).max(0.0);
        }
    } else if panel.relative {
        let parent = previous?;
        attachment.anchor.x += parent.plan.bounds.x;
        attachment.anchor.y += parent.plan.bounds.y;
    } else {
        attachment.anchor.x += translation.x;
        attachment.anchor.y += translation.y;
    }
    Some(attachment)
}

/// The pixel that a card opened by the pointer at `at` hangs from: the
/// pointer's, brought inside what `insets` leave of `window`, the shadow's
/// reach. A pointer has no edge that a card must be on one line with, so a card
/// may open from beside it, and every corner of the card then has room for its
/// shadow.
fn inside(at: Point, window: Rectangle, insets: Padding) -> Rectangle {
    const PIXEL: Size = Size::new(1.0, 1.0);
    let right = window.x + window.width - insets.right - PIXEL.width;
    let bottom = window.y + window.height - insets.bottom - PIXEL.height;
    let at = Point::new(
        at.x.min(right).max(window.x + insets.left),
        at.y.min(bottom).max(window.y + insets.top),
    );
    Rectangle::new(at, PIXEL)
}

/// Whether the key leaves a menu for what is round what opened it
pub(crate) fn is_leaving_key(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Tab | keyboard::key::Named::F6),
            ..
        })
    )
}

pub(crate) fn is_opening_event(event: &Event) -> bool {
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return false;
    };
    !modifiers.control()
        && !modifiers.alt()
        && !modifiers.logo()
        && (matches!(
            key,
            keyboard::Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::ArrowRight)
        ) || matches!(key, keyboard::Key::Character(value) if value.as_str() == " "))
}

/// The row that `event` may open the submenu of, for one who works by keys:
/// the one that has the focus, by a key; or the one that assistive technology
/// clicks, wherever the focus is
fn opened_from<'e>(event: &'e Event, focused: Option<&'e Id>) -> Option<&'e Id> {
    match event {
        #[cfg(feature = "a11y")]
        Event::A11y(clicked, request)
            if request.action == iced_accessibility::accesskit::Action::Click =>
        {
            Some(clicked)
        }
        _ => focused.filter(|_| is_opening_event(event)),
    }
}

/// The mouse's left button or a finger goes down
fn is_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(cosmic::iced::touch::Event::FingerPressed { .. })
    )
}

pub(crate) fn is_navigation_event(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(
                keyboard::key::Named::Tab
                    | keyboard::key::Named::ArrowUp
                    | keyboard::key::Named::ArrowDown
                    | keyboard::key::Named::ArrowLeft
                    | keyboard::key::Named::ArrowRight
                    | keyboard::key::Named::Home
                    | keyboard::key::Named::End
                    | keyboard::key::Named::PageUp
                    | keyboard::key::Named::PageDown
                    | keyboard::key::Named::F6
            ),
            ..
        })
    )
}

fn hit_panel(layout: Layout<'_>, cursor: mouse::Cursor) -> Option<usize> {
    layout
        .children()
        .enumerate()
        .filter_map(|(i, child)| {
            (child.bounds().width > 0.0 && cursor.is_over(child.bounds())).then_some(i)
        })
        .next_back()
}

/// What the tests below use too
#[cfg(test)]
use cosmic::iced::{
    Length,
    advanced::{Widget, widget::operation},
};

#[cfg(test)]
#[path = "popup_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "popup_runtime_tests.rs"]
mod runtime_tests;

#[cfg(test)]
#[path = "popup_anchor_tests.rs"]
mod anchor_tests;

#[cfg(test)]
#[path = "popup_rebuild_tests.rs"]
mod rebuild_tests;

#[cfg(test)]
#[path = "popup_embedding_tests.rs"]
mod embedding_tests;

#[cfg(test)]
#[path = "information_runtime_tests.rs"]
mod information_runtime_tests;
