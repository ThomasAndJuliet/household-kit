// SPDX-License-Identifier: GPL-3.0-only

//! A chain of pop-up panels shown over a window's content, inside the window:
//! a menu with its open submenus. The [`Host`] wraps the content, places each
//! [`Panel`] by its [`Attachment`], and keeps what lasts from one view to the
//! next: the focus, the keyboard's target, and the state of each panel's own
//! controls. What is open is not the host's to say: it is given the panels of
//! each view, and answers with the messages that close or change the chain.
//!
//! A panel hangs from a source registered in [`Anchors`] while the content is
//! traversed, or from a given rectangle. The host clips by the source's
//! visible part, lets one press switch from one trigger's chain to
//! another's, and gives the focus back when the chain closes. It knows
//! nothing of the kinds of widgets in a panel.
//!
//! In an application the host is a window's root ([`crate::window`]), whose
//! owner says what is open and makes the panels.

use crate::forward::InChild;
use crate::layout::{
    AttachedPlan, Attachment, ChainCard, ChainFailure, NoFit, RetainedGeometry, Stage,
    choose_attached_avoiding, choose_attached_chain, commit_attached_retaining_avoiding,
    isolate_named_state, with_named_states,
};
use crate::list_navigation::{Axis, EndPolicy, Navigation};
use crate::window::SourceRegion;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Padding, Point, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme, widget};

#[path = "popup_anchor.rs"]
mod anchor;
pub use anchor::{Anchors, FrozenClock, INFORMATION_DELAY, drawn};
pub(crate) use anchor::{Answer, Ident, Told, retained_source, source};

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

pub(crate) fn host<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Host<'a, Message> {
    Host {
        content: content.into(),
        open: Open::None,
        dismiss: None,
        close: None,
        no_fit: None,
        anchors: Anchors::default(),
        open_sources: Vec::new(),
        window: None,
        protected_keys: false,
    }
}

type Provide<'a, Message> = Box<dyn FnOnce() -> Vec<Panel<'a, Message>> + 'a>;

/// The chain a host shows over its content
#[derive(Default)]
enum Open<'a, Message> {
    #[default]
    None,
    /// One is asked for, and its panels are not made yet
    Asked {
        /// What the root panel hangs from, where that is a source
        source: Option<Id>,
        /// The control that asked for the chain, where one did
        control: Option<Id>,
        panels: Provide<'a, Message>,
    },
    /// Its panels have been met ([`OpenChain::meet`]). Where there turned out
    /// to be none, no chain is open.
    Met(Vec<Panel<'a, Message>>),
}

impl<'a, Message> Open<'a, Message> {
    fn is_some(&self) -> bool {
        match self {
            Self::None => false,
            Self::Asked { .. } => true,
            Self::Met(panels) => !panels.is_empty(),
        }
    }
    fn panels(&self) -> &[Panel<'a, Message>] {
        match self {
            Self::Met(panels) => panels,
            Self::None | Self::Asked { .. } => &[],
        }
    }
    fn panels_mut(&mut self) -> &mut [Panel<'a, Message>] {
        match self {
            Self::Met(panels) => panels,
            Self::None | Self::Asked { .. } => &mut [],
        }
    }
    /// The sources its panels hang from, as far as they are known: the
    /// root's first
    fn sources(&self) -> impl Iterator<Item = &Id> {
        let asked = match self {
            Self::Asked { source, .. } => source.as_ref(),
            Self::None | Self::Met(_) => None,
        };
        let met = self.panels().iter();
        asked
            .into_iter()
            .chain(met.filter_map(|panel| panel.source.as_ref()))
    }
}

pub(crate) struct Host<'a, Message> {
    content: Element<'a, Message>,
    /// Exactly one chain, or none
    open: Open<'a, Message>,
    dismiss: Option<Message>,
    close: Option<Box<dyn Fn(usize) -> Message + 'a>>,
    no_fit: Option<Box<dyn Fn(usize) -> Message + 'a>>,
    anchors: Anchors,
    open_sources: Vec<Id>,
    window: Option<crate::window::Binding<'a, Message>>,
    protected_keys: bool,
}
impl<'a, Message: 'a> Host<'a, Message> {
    /// The host's chain, in place of any it was given before: a host has one
    /// at the most. No panels are no chain. A test gives it so: a window makes its
    /// panels once their source is laid out ([`Self::chain_from`]).
    #[cfg(test)]
    pub fn chain(mut self, panels: Vec<Panel<'a, Message>>) -> Self {
        let Some(root) = panels.first() else {
            self.open = Open::None;
            return self;
        };
        let source = root.source.clone();
        self.chain_from(source, None, move || panels)
    }
    /// The host's chain, opened from `source`, its panels made once `source`
    /// has been laid out: for panels made from what a source declares.
    /// `control` is the control in it that asked for them
    /// ([`Anchors::record_control`]), which has the focus once they close.
    pub(crate) fn chain_from(
        mut self,
        source: Option<Id>,
        control: Option<Id>,
        provide: impl FnOnce() -> Vec<Panel<'a, Message>> + 'a,
    ) -> Self {
        self.open = Open::Asked {
            source,
            control,
            panels: Box::new(provide),
        };
        self
    }
    pub fn anchors(mut self, anchors: Anchors) -> Self {
        self.anchors = anchors;
        self
    }
    pub fn on_dismiss(mut self, message: Message) -> Self {
        self.dismiss = Some(message);
        self
    }
    /// Escape/Left in a submenu asks the app to keep this many parent panels.
    pub fn on_close(mut self, close: impl Fn(usize) -> Message + 'a) -> Self {
        self.close = Some(Box::new(close));
        self
    }
    /// Actual opening sources of existing native surfaces outside this chain.
    /// They use the same own-source information suppression and timer lifecycle
    /// as in-window panels, without rebuilding or disabling their controls.
    pub fn open_sources(mut self, sources: impl IntoIterator<Item = Id>) -> Self {
        self.open_sources = sources.into_iter().collect();
        self
    }
    /// Emitted once on the next event when a panel has no complete fit. No
    /// implicit clipping or scrolling is introduced; the app chooses fallback.
    pub fn on_no_fit(mut self, no_fit: impl Fn(usize) -> Message + 'a) -> Self {
        self.no_fit = Some(Box::new(no_fit));
        self
    }
    /// Make this host a window's root (see `crate::window`).
    pub(crate) fn window(mut self, binding: crate::window::Binding<'a, Message>) -> Self {
        self.window = Some(binding);
        self
    }
    /// See `crate::window::Mount::protected_keys`.
    pub(crate) fn protected_keys(mut self, protected: bool) -> Self {
        self.protected_keys = protected;
        self
    }
    fn enter(&self) -> Option<crate::window::Scope> {
        self.window.as_ref().map(crate::window::Binding::enter)
    }
    /// The root's own handling of an event, inside its window's frame
    /// policy (`Widget::update`)
    #[allow(clippy::too_many_arguments)]
    fn update_window(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) where
        Message: Clone,
    {
        if let Some(window) = &self.window {
            window.begin_event();
        }
        if self.open.panels().is_empty()
            && let Some(missing) = self
                .window
                .as_ref()
                .and_then(|w| w.chain_without_panels.as_ref())
        {
            shell.publish(missing.clone());
        }
        if matches!(event, Event::Window(cosmic::iced::window::Event::Unfocused)) {
            self.anchors.deactivate();
            tree.state.downcast_mut::<State>().chain.keyboard_entry = None;
            if self.open.is_some()
                && let Some(message) = &self.dismiss
            {
                shell.publish(message.clone());
            }
        } else if matches!(event, Event::Window(cosmic::iced::window::Event::Focused)) {
            self.anchors.activate();
        }
        // Tab leaves a menu through the same native group route as the
        // surrounding controls: what opened the menu has the focus before
        // the base wrapper handles this event, and the move starts there.
        let state = tree.state.downcast_mut::<State>();
        if state.chain.act == Some(Act::Left)
            && is_leaving_key(event)
            && let Some(base) = tree.children.first_mut()
        {
            let target = |shown: &FocusProbe| {
                // What the application has given the focus to since keeps it, as
                // in `overlay`, and the move starts there
                if shown.focused.is_some() {
                    return (Loan::None, None);
                }
                let opener = state.opener(state.active_source.as_ref(), shown, &self.anchors);
                (Loan::GivenBack, opener)
            };
            move_focus(
                &mut self.content,
                base,
                layout,
                renderer,
                viewport,
                Vector::ZERO,
                target,
            );
        }
        // Only keys need the focus. A protected input (an embedded page
        // that gets the keys the tree leaves) takes every key.
        let keys = matches!(event, Event::Keyboard(_)) && !self.protected_keys;
        let probe = |content: &mut Element<'a, Message>, children: &mut [Tree]| {
            let mut probe = FocusProbe::default();
            if keys {
                content
                    .as_widget_mut()
                    .operate_in(children, layout, renderer, &mut probe);
            }
            probe.focused
        };
        let before = probe(&mut self.content, &mut tree.children);
        if matches!(event, Event::Keyboard(_) | Event::Mouse(_)) {
            let state = tree.state.downcast_mut::<State>();
            state.chain.keyboard_entry = None;
            if self.open.panels().is_empty()
                && is_opening_event(event)
                && before
                    .as_ref()
                    .is_some_and(|id| self.anchors.focused_trigger(id))
            {
                state.chain.keyboard_entry = Some(0);
            }
        }
        if keys && self.anchors.dismiss_keyboard_card(event, shell) {
            return;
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
        let after = probe(&mut self.content, &mut tree.children);
        if keys && is_navigation_event(event) && before != after {
            if let Some(id) = &after {
                self.anchors.keyboard_target(id);
            } else {
                self.anchors.leave_keyboard_target();
            }
        }
        // Native children first: an editor that acted on Escape (left, or
        // captured it) keeps it, and a card the pointer owns stays until the
        // pointer leaves. Otherwise Escape dismisses it and Alt+H opens the
        // focused control's information.
        let native_escape = anchor::is_escape(event) && before != after;
        if keys && !shell.is_event_captured() && !native_escape {
            self.anchors.information_key(event, after.as_ref(), shell);
        }
        // F10 opens the window's first top menu, as on the desktop; an
        // input that takes F10 itself (a terminal) has it first
        if keys
            && !shell.is_event_captured()
            && is_first_menu_key(event)
            && self
                .window
                .as_ref()
                .is_some_and(crate::window::Binding::open_first_menu)
        {
            shell.capture_event();
        }
        self.anchors.update_timer(event, shell);
        if let Some(window) = &self.window {
            window.flush(shell);
        }
    }
}

/// Give the focus to what `target` says, of all that `content` shows: the
/// content and the pop-ups over it, whatever they are and at any depth.
/// `target` is told what can have the focus and what has it, and says whether
/// this lends the focus or gives it back, and to what. Where that is nothing the
/// focus stays, and what remembers who has it is told of the [`Loan`] all the
/// same. The pop-ups are laid out and traversed for it, once, before it is asked,
/// so that what they hold is in the registry then. This is done only as a chain
/// opens and closes.
fn move_focus<Message>(
    content: &mut Element<'_, Message>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
    viewport: &Rectangle,
    translation: Vector,
    target: impl FnOnce(&FocusProbe) -> (Loan, Option<Id>),
) {
    let content = content.as_widget_mut();
    let mut shown = FocusProbe::default();
    content.operate(tree, layout, renderer, &mut shown);
    let over = content.overlay(tree, layout, renderer, viewport, translation);
    let mut over = over.map(|over| {
        let mut over = overlay::Nested::new(over);
        let node = over.layout(renderer, viewport.size());
        (over, node)
    });
    if let Some((over, node)) = &mut over {
        over.operate(Layout::new(node), renderer, &mut shown);
    }
    let (loan, target) = target(&shown);
    let mut focus = GiveFocus {
        focus: target.clone().map(operation::focusable::focus::<()>),
        target,
        loan,
    };
    if let Some((over, node)) = &mut over {
        over.operate(Layout::new(node), renderer, &mut focus);
    }
    drop(over);
    content.operate(tree, layout, renderer, &mut focus);
}

/// Who is to have the focus, as a control of several parts that is one stop
/// asks it of the operation it is handed ([`Operation::custom`]): a bar of
/// choices, a set of radio buttons, a list.
///
/// Such a control shows an operation the one part that Tab comes to, and so an
/// operation that gives the focus to another of its parts by name would not
/// find it. The focus can well have been there: the arrows took it there, a
/// menu opened and took it, and gives it back as it closes. The control does
/// not remember that. It hands this to every operation first, and shows all of
/// its parts to one that says it wants one of them. Every operation leaves it
/// empty but the one that gives the focus back ([`GiveFocus`]).
#[derive(Default)]
pub(crate) struct Wanted(pub(crate) Option<Id>);

/// Whether an operation lends the focus, as what remembers who has it asks of
/// the operation it is handed ([`Operation::custom`]): a list, a tab strip or a bar
/// of tabs, which brings into view what takes the focus. Whether a menu has it now is
/// asked of the window ([`has_open_menu`](crate::window::has_open_menu)).
///
/// An open menu has the focus for as long as it is open, and what had it has it
/// again after. To what is under the menu nothing has happened: nobody went away
/// from the control that had the focus, and nobody went to it. By the focus alone
/// that cannot be told from a person who does both. Every operation leaves this
/// as it is but the one by which a menu takes the focus and gives it back
/// ([`GiveFocus`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Loan {
    /// It does not: what has the focus after it has it for good
    #[default]
    None,
    /// It takes the focus for a menu
    Taken,
    /// The menu has done with the focus. It goes to what is to have it after the
    /// menu, or stays where it is if that is nothing
    GivenBack,
}

/// The toolkit's operation that gives the focus to `target`, if there is one,
/// which says so to what asks ([`Wanted`], [`Loan`])
struct GiveFocus<O> {
    target: Option<Id>,
    focus: Option<O>,
    loan: Loan,
}
impl<O: Operation> Operation for GiveFocus<O> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(wanted) = state.downcast_mut::<Wanted>() {
            wanted.0.clone_from(&self.target);
        } else if let Some(loan) = state.downcast_mut::<Loan>() {
            *loan = self.loan;
        }
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if let Some(focus) = &mut self.focus {
            focus.focusable(id, bounds, state);
        }
    }
}

/// What a host keeps between views: a record for each panel of its chain,
/// what belongs to the chain as a whole, and where the focus goes when the
/// chain closes.
#[derive(Default)]
struct State {
    /// A chain was open in the last view
    open: bool,
    /// The chain's panels by depth, the root first: as many as the host has
    /// panels, from [`Self::hold`]
    panels: Vec<PanelState>,
    chain: ChainState,
    /// What the root panel of the open chain hangs from. A chain that has
    /// closed leaves none, whatever closed it.
    active_source: Option<Id>,
    /// The control that asked for the chain, where one did
    control: Option<Id>,
    return_focus: Option<Id>,
    /// What is to be done about the focus once the window has been traversed
    focus: Option<FocusMove>,
}

/// The open chain has the keyboard's focus
enum FocusMove {
    /// A chain has opened: take the focus, and keep what had it
    Take,
    /// A key has closed the chain that hung from this source: give it to what
    /// opened the chain ([`State::opener`])
    ToOpener(Option<Id>),
    /// The chain that hung from this source has closed in another way: give it
    /// back to what had it
    GiveBack(Option<Id>),
}

impl FocusMove {
    /// The source of the chain that has closed
    fn closed(&self) -> Option<&Id> {
        match self {
            Self::Take => None,
            Self::ToOpener(source) | Self::GiveBack(source) => source.as_ref(),
        }
    }
}

impl State {
    /// Keep one record for each of `count` panels: a panel that has closed
    /// loses its own, and one that opens starts with a new one.
    fn hold(&mut self, count: usize) {
        self.panels.resize_with(count, PanelState::default);
    }
    /// The control that asked for the chain that hangs from `source`, as the
    /// window has it now: its widget may have been made anew since.
    fn asked(&self, source: Option<&Id>, anchors: &Anchors) -> Option<Id> {
        let asked = self.control.as_ref()?;
        let now = source.and_then(|source| anchors.control_of(source, asked));
        Some(now.map_or_else(|| asked.clone(), |control| control.id))
    }
    /// What has the focus once a key has closed the chain that hangs from
    /// `source`: the control that asked for it, or the source, where that is in
    /// view and among what can have the focus (`shown`), and otherwise whatever
    /// had it before.
    fn opener(&self, source: Option<&Id>, shown: &FocusProbe, anchors: &Anchors) -> Option<Id> {
        let source = source.filter(|source| anchors.visible(source).is_some());
        let control = source
            .zip(self.control.as_ref())
            .and_then(|(source, asked)| anchors.control_of(source, asked)?.focus);
        control
            .as_ref()
            .or(source)
            .filter(|id| shown.ids.contains(id))
            .or(self.return_focus.as_ref())
            .cloned()
    }
}

/// What is kept of the chain as a whole
#[derive(Default)]
struct ChainState {
    /// The depth of the panel that the key now handled opens
    keyboard_entry: Option<usize>,
    reported_no_fit: Option<usize>,
    /// How many panels, from the root, have a place in the window
    visible_count: usize,
    pending_focus: Option<Id>,
    /// What the chain sent its last message for, where that was a key. A view
    /// is built after a message and takes this ([`Host::diff`]): a chain found
    /// closed there was closed by the key, and one that closes later was not.
    act: Option<Act>,
}

/// A key that the chain itself sent a message for. One that it sent nothing
/// for is none, whether it kept the key (Down) or passed it on: where the
/// application closes the menu for such a key, the application has closed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// It chose a row or closed a menu
    Key,
    /// Tab or F6 left the chain. The focus moves on from what opened it, or
    /// from what the application has given it to since, and
    /// is not given to it once more when the chain has closed.
    Left,
}

/// Who has the focus when a chain has closed goes by what closed it, unless the
/// application has given it to something since the chain opened, which keeps it
/// ([`Host::overlay`](Widget::overlay)). A key of
/// the chain's: what opened the chain, so that the keyboard goes on from
/// there. Anything else (a press, the wheel, the application, the window's
/// losing the keyboard, a source that has gone): what had the focus as the
/// chain opened. A press on a button drops the focus, so after a menu worked
/// with the pointer alone that is nothing; and a text box whose menu a right
/// press opened has it again. Where one menu took the place of another, it is
/// what had the focus as the first opened.
fn focus_when_closed(act: Option<Act>, source: Option<Id>) -> Option<FocusMove> {
    match act {
        Some(Act::Key) => Some(FocusMove::ToOpener(source)),
        Some(Act::Left) => None,
        None => Some(FocusMove::GiveBack(source)),
    }
}

/// What is kept of one panel while it is open
struct PanelState {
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

impl<'a, Message: Clone + 'a> Widget<Message, Theme, Renderer> for Host<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        // A panel's tree is kept with its record (`PanelState::tree`)
        vec![Tree::new(self.content.as_widget())]
    }
    fn diff(&mut self, tree: &mut Tree) {
        let _window = self.enter();
        if tree.children.is_empty() {
            tree.children.push(Tree::new(self.content.as_widget()));
        }
        if let Some(base) = tree.children.first_mut() {
            base.diff(self.content.as_widget_mut());
        }
        let state = tree.state.downcast_mut::<State>();
        let open = self.open.is_some();
        if open && !state.open {
            state.focus = Some(FocusMove::Take);
        }
        let act = state.chain.act.take();
        if state.open && !open {
            state.focus = focus_when_closed(act, state.active_source.take());
        }
        state.open = open;
        if let Open::Asked { control, .. } = &self.open {
            state.control.clone_from(control);
        }
        if !open {
            state.hold(0);
            state.chain.keyboard_entry = None;
            state.chain.reported_no_fit = None;
        }
    }
    forward_widget!(Message, Theme, Renderer; size, drag_destinations, a11y_nodes);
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
        let _window = self.enter();
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let _window = self.enter();
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, operation);
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let _window = self.enter();
        self.content.as_widget().mouse_interaction_in(
            &tree.children,
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        let _window = self.enter();
        // A window's root applies its frame policy to all the frames its
        // event asks for (`crate::frames`)
        let frames = self.window.as_ref().map(crate::window::Binding::frames);
        // The window's focus and suspension, as iced tells the window
        // itself (`crate::frames`)
        if let Some(frames) = &frames {
            frames.observe(event);
        }
        let begun = frames.as_ref().map(|frames| frames.begin(event, shell));
        self.update_window(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if let (Some(frames), Some(begun)) = (frames, begun) {
            frames.end(begun, shell);
        }
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _window = self.enter();
        self.content
            .as_widget_mut()
            .layout_in(&mut tree.children, renderer, limits)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let _window = self.enter();
        // A host's tree has its content's as its child. Given a tree
        // without it, which was not made for a host, there is no content
        // to show anything over: no overlay.
        let base = tree.children.first_mut()?;
        let state = tree.state.downcast_mut::<State>();
        let anchors = self.anchors.clone();
        // The open menus' sources, and the control that asked for the chain
        let mut opened: Vec<Id> = self.open.sources().cloned().collect();
        if self.open.is_some() {
            opened.extend(state.asked(opened.first(), &anchors));
        }
        opened.extend_from_slice(&self.open_sources);
        let content = &mut self.content;
        // The menu owns the keyboard's focus while it is open, and gives it
        // back when it closes: to something in the window's view, or in a
        // pop-up over it. Where the application has given the focus to
        // something meanwhile, the menu has none to give
        if let Some(focus) = state.focus.take() {
            // What opened a chain that has just closed still counts as open
            // here, and so can have the focus though the menu's own row has
            // disabled it
            let closed = focus.closed();
            let asked = state.asked(closed, &anchors);
            anchors.begin(opened.iter().chain(closed).cloned().chain(asked));
            let target = |shown: &FocusProbe| match &focus {
                FocusMove::Take => {
                    state.return_focus.clone_from(&shown.focused);
                    (Loan::Taken, Some(Id::unique()))
                }
                // The menu took the focus from everything, so what has it now was
                // given it since by the application (a box to write a new name in,
                // which a row of the menu asked for). It keeps it, and a list
                // shows it as it shows anything that is given the focus
                _ if shown.focused.is_some() => (Loan::None, None),
                FocusMove::ToOpener(source) => {
                    let opener = state.opener(source.as_ref(), shown, &anchors);
                    (Loan::GivenBack, opener)
                }
                FocusMove::GiveBack(_) => (Loan::GivenBack, state.return_focus.clone()),
            };
            move_focus(
                content,
                base,
                layout,
                renderer,
                viewport,
                translation,
                target,
            );
        }
        if let Some(window) = &self.window {
            window.begin();
        }
        anchors.begin(opened);
        let shown = content
            .as_widget_mut()
            .overlay(base, layout, renderer, viewport, translation);
        let chain = OpenChain {
            open: &mut self.open,
            state,
            dismiss: self.dismiss.as_ref(),
            close: self.close.as_deref(),
            no_fit: self.no_fit.as_deref(),
            window: self.window.as_ref(),
            viewport: *viewport,
            translation,
            anchors: &self.anchors,
            open_sources: &self.open_sources,
        };
        let overlay = chain.over(shown);
        match &self.window {
            Some(window) => overlay.map(|overlay| window.scope_overlay(overlay)),
            None => overlay,
        }
    }
}

impl<'a, Message: Clone + 'a> From<Host<'a, Message>> for Element<'a, Message> {
    fn from(host: Host<'a, Message>) -> Self {
        Element::new(host)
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
struct OpenChain<'b, 'a, Message> {
    open: &'b mut Open<'a, Message>,
    state: &'b mut State,
    dismiss: Option<&'b Message>,
    close: Option<&'b (dyn Fn(usize) -> Message + 'a)>,
    no_fit: Option<&'b (dyn Fn(usize) -> Message + 'a)>,
    window: Option<&'b crate::window::Binding<'a, Message>>,
    viewport: Rectangle,
    translation: Vector,
    anchors: &'b Anchors,
    open_sources: &'b [Id],
}

impl<'b, 'a, Message: Clone + 'a> OpenChain<'b, 'a, Message> {
    fn reborrow(&mut self) -> OpenChain<'_, 'a, Message> {
        OpenChain {
            open: self.open,
            state: self.state,
            ..*self
        }
    }
    /// What is over the layer just traversed: `shown`, the layer that it shows
    /// over itself, with the chain further up; or where it shows none, the
    /// chain.
    fn over(
        mut self,
        shown: Option<overlay::Element<'b, Message, Theme, Renderer>>,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if let Some(layer) = shown {
            return Some(overlay::Element::new(Box::new(Under {
                layer,
                under: self.anchors.layers(),
                chain: self,
            })));
        }
        self.meet();
        if self.open.is_some() {
            return Some(self.stand());
        }
        self.anchors.set_surfaces(Vec::new());
        None
    }
    /// Meet the chain's panels, once for each time the view is built: ask for
    /// them, and bring what is kept of each ([`State::panels`]) in line with
    /// them. A panel is made from what its source declares now, since every
    /// layer has been laid out by the time the chain is over the last.
    fn meet(&mut self) {
        *self.open = match std::mem::take(self.open) {
            Open::Asked { panels, .. } => Open::Met(panels()),
            met => {
                *self.open = met;
                return;
            }
        };
        let panels = self.open.panels_mut();
        let state = &mut *self.state;
        if let Some(root) = panels.first() {
            state.active_source = root.source.clone();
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
    fn stand(self) -> overlay::Element<'b, Message, Theme, Renderer> {
        let asked = self.state.asked(self.open.sources().next(), self.anchors);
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

/// A layer over the window's view: itself, with the chain further up
struct Under<'b, 'a, Message> {
    layer: overlay::Element<'b, Message, Theme, Renderer>,
    /// How many layers are under it
    under: usize,
    chain: OpenChain<'b, 'a, Message>,
}

impl<'a, Message: Clone + 'a> overlay::Overlay<Message, Theme, Renderer>
    for Under<'_, 'a, Message>
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.layer.as_overlay_mut().layout(renderer, bounds)
    }
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let layer = self.layer.as_overlay();
        layer.draw(renderer, theme, style, layout, cursor);
    }
    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let layer = self.layer.as_overlay_mut();
        layer.operate(layout, renderer, operation);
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
        let layer = self.layer.as_overlay_mut();
        layer.update(event, layout, cursor, renderer, clipboard, shell);
    }
    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let layer = self.layer.as_overlay();
        layer.mouse_interaction(layout, cursor, renderer)
    }
    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        self.chain.anchors.begin_layer(self.under);
        let shown = self.layer.as_overlay_mut().overlay(layout, renderer);
        self.chain.reborrow().over(shown)
    }
    fn index(&self) -> f32 {
        self.layer.as_overlay().index()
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
        let mut native_focus = operation::focusable::focus::<()>(target.clone());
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
        if anchor::is_escape(event) && self.anchors.information_key(event, None, shell) {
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
        // taken and do nothing (`crate::press`). Escape's go on to what is
        // under the menu once it has closed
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
        if key == Named::ArrowLeft && count > 1 && held {
            shell.capture_event();
            return;
        }
        if matches!(key, Named::Escape) || (key == Named::ArrowLeft && count > 1) {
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
            let card = last.held.card;
            let mut native_focus = operation::focusable::focus::<()>(target.clone());
            let shown = self.levels.iter_mut().zip(&layouts).take(count);
            for (depth, (level, layout)) in shown.enumerate() {
                if level.held.card != Some(depth) {
                    continue;
                }
                let content = level.panel.content.as_widget_mut();
                content.operate(&mut level.held.tree, *layout, renderer, &mut native_focus);
                if card == Some(depth) {
                    content.operate(
                        &mut level.held.tree,
                        *layout,
                        renderer,
                        &mut RevealTarget::new(target.clone()),
                    );
                }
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

fn is_first_menu_key(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::F10),
            modifiers,
            ..
        }) if modifiers.is_empty()
    )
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

#[derive(Default)]
pub(crate) struct FocusProbe {
    pub(crate) focused: Option<Id>,
    pub(crate) ids: Vec<Id>,
    focused_bounds: Option<Rectangle>,
}
impl FocusProbe {
    /// The focused control's bounds, in its layout's coordinates
    pub(crate) fn focused_bounds(&self) -> Option<Rectangle> {
        self.focused_bounds
    }
}
impl Operation for FocusProbe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if let Some(id) = id {
            self.ids.push(id.clone());
        }
        if state.is_focused() {
            self.focused = id.cloned();
            self.focused_bounds = Some(bounds);
        }
    }
}

/// Native DFS operation: reveal only scroll ancestors containing the target.
/// Unrelated scrollables and nonfocused editors retain their offsets.
pub(crate) struct RevealTarget {
    target: Target,
    found: Option<Rectangle>,
    subtree: Option<Rectangle>,
}
/// What a [`RevealTarget`] reveals
enum Target {
    /// The control of this name, wherever it is
    Named(Id),
    /// What is at this place of the one scroller that is asked
    At(Rectangle),
}
impl RevealTarget {
    pub(crate) fn new(target: Id) -> Self {
        Self::of(Target::Named(target))
    }
    /// For what is no stop now, and so is not found by its name: its place in the
    /// layout that the operation is handed with, which has one scroller
    pub(crate) fn at(place: Rectangle) -> Self {
        Self::of(Target::At(place))
    }
    fn of(target: Target) -> Self {
        Self {
            target,
            found: None,
            subtree: None,
        }
    }
}
impl Operation for RevealTarget {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let previous = self.found.take();
        match self.target {
            Target::Named(_) => operate(self),
            Target::At(place) => self.found = Some(place),
        }
        self.subtree = self.found;
        self.found = self.found.or(previous);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn operation::Focusable) {
        if matches!(&self.target, Target::Named(name) if id == Some(name)) {
            self.found = Some(bounds);
        }
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        let Some(mut target) = self.subtree else {
            return;
        };
        target.x -= translation.x;
        target.y -= translation.y;
        let delta = |start: f32, extent: f32, view_start: f32, view_extent: f32| {
            if start < view_start {
                start - view_start
            } else if start + extent > view_start + view_extent {
                (start + extent - view_start - view_extent).min(start - view_start)
            } else {
                0.0
            }
        };
        let x = delta(target.x, target.width, bounds.x, bounds.width);
        let y = delta(target.y, target.height, bounds.y, bounds.height);
        state.scroll_by(
            operation::scrollable::AbsoluteOffset { x, y },
            bounds,
            content,
        );
        target.x -= x;
        target.y -= y;
        self.found = Some(target);
        self.subtree = Some(target);
    }
}

/// Whether the key leaves a menu for what is round what opened it
fn is_leaving_key(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Tab | keyboard::key::Named::F6),
            ..
        })
    )
}

fn is_opening_event(event: &Event) -> bool {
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

fn is_navigation_event(event: &Event) -> bool {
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
