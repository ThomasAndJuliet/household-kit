// SPDX-License-Identifier: GPL-3.0-only

//! The root of a window ([`Host`]): the window's view, and what is shown over it.

use crate::focus::{FocusEffect, FocusProbe, give_focus};
use crate::forward::InChild;
use crate::popup::{
    Anchors, ChainState, Open, OpenChain, Panel, PanelState, is_escape, is_leaving_key,
    is_navigation_event, is_opening_event,
};
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};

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

pub(crate) struct Host<'a, Message> {
    content: Element<'a, Message>,
    /// Exactly one chain, or none
    pub(crate) open: Open<'a, Message>,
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
        let source = root.hangs_from().cloned();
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
                    return (FocusEffect::MayMove, None);
                }
                let opener = state.opener(state.active_source.as_ref(), shown, &self.anchors);
                (FocusEffect::GivesBack, opener)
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
        let native_escape = is_escape(event) && before != after;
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
/// focus stays, and what remembers who has it is told of the [`FocusEffect`] all the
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
    target: impl FnOnce(&FocusProbe) -> (FocusEffect, Option<Id>),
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
    let (effect, target) = target(&shown);
    let mut focus = give_focus(target, effect);
    if let Some((over, node)) = &mut over {
        over.operate(Layout::new(node), renderer, &mut focus);
    }
    drop(over);
    content.operate(tree, layout, renderer, &mut focus);
}

/// What a host keeps between views: a record for each panel of its chain,
/// what belongs to the chain as a whole, and where the focus goes when the
/// chain closes.
#[derive(Default)]
pub(crate) struct State {
    /// A chain was open in the last view
    open: bool,
    /// The chain's panels by depth, the root first: as many as the host has
    /// panels, from [`Self::hold`]
    pub(crate) panels: Vec<PanelState>,
    pub(crate) chain: ChainState,
    /// What the root panel of the open chain hangs from. A chain that has
    /// closed leaves none, whatever closed it.
    pub(crate) active_source: Option<Id>,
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
    pub(crate) fn hold(&mut self, count: usize) {
        self.panels.resize_with(count, PanelState::default);
    }
    /// The control that asked for the chain that hangs from `source`, as the
    /// window has it now: its widget may have been made anew since.
    pub(crate) fn asked(&self, source: Option<&Id>, anchors: &Anchors) -> Option<Id> {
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

/// A key that the chain itself sent a message for. One that it sent nothing
/// for is none, whether it kept the key (Down) or passed it on: where the
/// application closes the menu for such a key, the application has closed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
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
                    (FocusEffect::Lends, Some(Id::unique()))
                }
                // The menu took the focus from everything, so what has it now was
                // given it since by the application (a box to write a new name in,
                // which a row of the menu asked for). It keeps it, and a list
                // shows it as it shows anything that is given the focus
                _ if shown.focused.is_some() => (FocusEffect::MayMove, None),
                FocusMove::ToOpener(source) => {
                    let opener = state.opener(source.as_ref(), shown, &anchors);
                    (FocusEffect::GivesBack, opener)
                }
                FocusMove::GiveBack(_) => (FocusEffect::GivesBack, state.return_focus.clone()),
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

/// The chain's way up through the layers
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
