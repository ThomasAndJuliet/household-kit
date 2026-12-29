// SPDX-License-Identifier: GPL-3.0-only

//! The per-window interaction owner: one menu chain and one informational
//! hover per actual window.
//!
//! An app keeps one [`WindowUi`] for each window it opens, and mounts the
//! window's whole view through [`WindowUi::mount`]. The mounted root is the
//! ordinary [`popup::Host`](crate::popup::Host); while any of its widget or
//! overlay methods runs, it makes the window current. Declarations in this
//! module ([`anchor`], [`hover_box`], [`trigger`], [`focus_regions`], …) take
//! no registry: they reach the window being traversed, so the same
//! declaration tree can be mounted in two windows. A declaration traversed
//! outside any window root is a construction error (a debug assertion; inert
//! in release).
//!
//! The root renders the window's single chain, which is opened in one of two
//! ways. A source declares its menu where it is drawn ([`context_menu`],
//! [`menu_button`], a dropdown), and the owner builds the panels from that.
//! Or a [`trigger`], a [`context_root`] or a menu bar opens a root `R` of the
//! app's own: the app is asked for it ([`WindowUi::chain`]), builds its
//! panels ([`ChainRequest::menu_panels`]) and hands them to `mount`. Deep
//! widgets never publish the window's actions themselves: they
//! queue them on the current window, and the root publishes them as
//! [`UiEvent::Internal`] for the app to give back to [`WindowUi::apply`].

use crate::forward::InChild;
use crate::layout::{Alignment, AnchorCandidate, Side};
use crate::menu::{FindIcon, Menu};
use crate::popup::{Anchors, Panel};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme};
use std::any::{Any, TypeId, type_name};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::rc::Rc;

/// How a chain was opened. A keyboard opening shows the first row as the
/// keyboard's target and lets its information follow, as a keyboard opening
/// of a focused trigger does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Entry {
    #[default]
    Pointer,
    Keyboard,
}

/// What a [`trigger`]'s content publishes, typically from its button's press,
/// to open its root's chain, or close it when it is the one open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Toggle;

/// A window's own action. Opaque: the app hands it back to
/// [`WindowUi::apply`] for the window it came from, and interprets nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowAction<R>(Internal<R>);

/// Whose menu is open
#[derive(Clone, Debug, PartialEq)]
enum Root<R> {
    /// One that a source declares: the owner builds it
    Declared(Declared),
    /// One of the application's, which it provides
    Application(R),
}

impl<R: PartialEq> Root<R> {
    /// Whether the control that opens `self` closes `open`, its own menu. A
    /// source has one menu, wherever on it that was asked for.
    fn closes(&self, open: &Self) -> bool {
        match (self, open) {
            (Self::Declared(asked), Self::Declared(open)) => asked.source() == open.source(),
            _ => self == open,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Internal<R> {
    Toggle {
        root: Root<R>,
        entry: Entry,
    },
    /// Open `root` unless it is the one open: a right-click menu, or a menu
    /// bar's neighbour, by the pointer moving onto its title or by Left and
    /// Right
    Open {
        root: Root<R>,
        entry: Entry,
    },
    Path {
        session: u64,
        path: Vec<usize>,
        /// The pointer resting on a submenu's row opened its last level
        hover: bool,
    },
    Expand {
        session: u64,
        row: usize,
        open: bool,
    },
    Close {
        session: u64,
        keep: usize,
    },
    Dismiss {
        session: u64,
    },
    Activated {
        session: u64,
    },
    NoFit {
        session: u64,
        depth: usize,
    },
}

/// What a mounted window publishes: its own actions, separate from the app's
/// messages, so the app's message type never contains its own envelope.
#[derive(Clone, Debug)]
pub enum UiEvent<R, M> {
    Internal(WindowAction<R>),
    Application(M),
}

fn is_application<R, M>(event: &UiEvent<R, M>) -> bool {
    matches!(event, UiEvent::Application(_))
}

struct Session<R> {
    root: Root<R>,
    session: u64,
    path: Vec<usize>,
    expanded: BTreeSet<usize>,
    entry: Entry,
    /// The level the pointer's resting opened, if the last one is
    hover: Option<usize>,
}

/// One actual native window's interaction state: its registry of sources,
/// hover owner and timer, the surfaces of its chain and its queue, and the
/// one chain open in it. Create it where the window opens and drop it where
/// the window closes; never in a view.
pub struct WindowUi<R> {
    context: Context,
    chain: Option<Session<R>>,
    next_session: u64,
    /// Finds the icons of its menus' marks
    find_icon: FindIcon,
}

impl<R: Clone + PartialEq + Debug + 'static> WindowUi<R> {
    /// The owner of a window that has just opened. `find_icon` finds one of
    /// the app's bundled icons by its name: the check, the two radio glyphs
    /// and the arrow of a branch, which every menu of the window is drawn
    /// with.
    pub fn new(find_icon: FindIcon) -> Self {
        Self {
            context: Context::default(),
            chain: None,
            next_session: 1,
            find_icon,
        }
    }

    /// How the window's own events say it was hidden or shown, in its
    /// platform's form (Wayland's `WindowState`): the owner records its
    /// suspension from them (`crate::frames`, "What a window is doing")
    pub fn read_suspension(&self, reader: crate::frames::SuspensionReader) {
        self.context.frames.read_suspension(reader);
    }

    /// For tests that cannot hand the window its own events: record that
    /// it came to the front or went behind another. The owner records this
    /// itself, from the window's own events; an app never calls it
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_focused_for_tests(&self, focused: bool) {
        self.context.frames.presence().set_window_focused(focused);
    }

    /// For tests that cannot hand the window its own events: record that
    /// it was hidden or shown. An app installs [`Self::read_suspension`]
    /// instead
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_suspended_for_tests(&self, suspended: bool) {
        self.context.frames.presence().set_suspended(suspended);
    }

    /// Whether the window is in front and whether it is hidden, as its
    /// owner records them: a handle the app keeps to read them, from any
    /// thread
    pub fn presence(&self) -> crate::frames::Presence {
        self.context.frames.presence().clone()
    }

    /// Apply an action this window published. An action of an earlier chain
    /// session is ignored, so a late action cannot close or steer a newer one.
    pub fn apply(&mut self, action: WindowAction<R>) {
        match action.0 {
            Internal::Toggle { root, entry } => {
                if self
                    .chain
                    .as_ref()
                    .is_some_and(|chain| root.closes(&chain.root))
                {
                    self.chain = None;
                } else {
                    self.open_root(root, entry);
                }
            }
            Internal::Open { root, entry } => {
                if self.chain.as_ref().is_none_or(|chain| chain.root != root) {
                    self.open_root(root, entry);
                }
            }
            Internal::Path {
                session,
                path,
                hover,
            } => {
                if let Some(chain) = self.session(session) {
                    chain.hover = hover.then_some(path.len());
                    chain.path = path;
                }
            }
            Internal::Expand { session, row, open } => {
                if let Some(chain) = self.session(session) {
                    if open {
                        chain.expanded.insert(row);
                    } else {
                        chain.expanded.remove(&row);
                    }
                }
            }
            Internal::Close { session, keep } => {
                if let Some(chain) = self.session(session) {
                    // Keeping n panels keeps the path to the (n - 1)th submenu
                    if keep == 0 {
                        self.chain = None;
                    } else {
                        chain.path.truncate(keep - 1);
                        chain.hover = chain.hover.filter(|level| *level <= chain.path.len());
                    }
                }
            }
            // A level the pointer opened that has no room beside its parent
            // is not shown inline instead: it closes, and the rest stays
            Internal::NoFit { session, depth }
                if depth > 0
                    && self.chain.as_ref().is_some_and(|chain| {
                        chain.session == session && chain.hover == Some(depth)
                    }) =>
            {
                if let Some(chain) = self.session(session) {
                    chain.path.truncate(depth - 1);
                    chain.hover = None;
                }
            }
            // A stale source (NoFit) closes the session rather than showing
            // a chain detached from what opened it
            Internal::Dismiss { session }
            | Internal::Activated { session }
            | Internal::NoFit { session, .. } => {
                if self.session(session).is_some() {
                    self.chain = None;
                }
            }
        }
    }

    fn session(&mut self, session: u64) -> Option<&mut Session<R>> {
        self.chain.as_mut().filter(|chain| chain.session == session)
    }

    /// Open `root`'s chain, replacing whatever chain is open: an app's own
    /// shortcut for a menu, for example.
    pub fn open(&mut self, root: R, entry: Entry) {
        self.open_root(Root::Application(root), entry);
    }

    fn open_root(&mut self, root: Root<R>, entry: Entry) {
        let session = self.next_session;
        self.next_session += 1;
        self.chain = Some(Session {
            root,
            session,
            path: Vec::new(),
            expanded: BTreeSet::new(),
            entry,
            hover: None,
        });
    }

    /// Close the open chain, if any: when something more important arrives.
    pub fn close(&mut self) {
        self.chain = None;
    }

    /// The open chain, for the app to build its panels, where its root is
    /// one of the app's. None when no menu is open, and when the one open is
    /// a menu that a source declares ([`Self::declared`]): that one is the
    /// window's to build.
    pub fn chain(&self) -> Option<ChainRequest<'_, R>> {
        let chain = self.chain.as_ref()?;
        match &chain.root {
            Root::Application(root) => Some(ChainRequest {
                root,
                chain,
                find_icon: self.find_icon,
            }),
            Root::Declared(_) => None,
        }
    }

    /// The menu open now that a source declares, if one is: for a view that
    /// draws the source of an open menu differently.
    pub fn declared(&self) -> Option<&Declared> {
        match &self.chain.as_ref()?.root {
            Root::Declared(declared) => Some(declared),
            Root::Application(_) => None,
        }
    }

    /// What is wrong in the menus that the sources of the view last shown
    /// declare, for a test of an app's view: a view without mistakes gives an
    /// empty list. The window finds them where it finds its sources, in what
    /// it shows, whether or not a menu is opened: so once the view has had an
    /// event or been drawn, and not when it has only been built.
    pub fn menu_mistakes(&self) -> Vec<MenuMistake> {
        self.context.anchors.menu_mistakes()
    }

    /// For tests: the menu the open source declares now, in the message type
    /// `V` it is declared in
    #[cfg(any(test, feature = "test-support"))]
    pub fn declared_menu_for_tests<V: Clone + 'static>(&self) -> Option<Menu<V>> {
        Some(self.context.declaration::<V>()?.menu.clone())
    }

    /// The cards of the open declared menu, as the root last had them, for a
    /// test of what the window builds
    #[cfg(test)]
    pub(crate) fn declared_panels_for_tests<V: Clone + 'static>(
        &self,
    ) -> Vec<Panel<'static, UiEvent<R, V>>> {
        match (&self.chain, self.declared()) {
            (Some(chain), Some(declared)) => {
                self.declared_panels(chain, declared, |message: V| message)
            }
            _ => Vec::new(),
        }
    }

    /// The window's registry, for queries (what is visible, open or hovered).
    /// Declarations reach it through the window root, not through this.
    pub fn anchors(&self) -> &Anchors {
        &self.context.anchors
    }

    /// Mount the window's whole view. `provided` are the panels of the open
    /// chain, built for [`WindowUi::chain`] in the window's message type;
    /// empty when that gives none. An open chain with no panels closes as
    /// having no fit.
    ///
    /// `lift` says how a message of a menu that is declared in the view
    /// (`V`) becomes one of the window's: the identity where the view is in
    /// the window's own message type. The app's views are all in one type
    /// `V`, and a menu declared in any other cannot be opened
    /// ([`MenuMistake::ForeignMessages`]). So a view that declares menus is
    /// not mapped (`Element::map`): a component is given the constructors of
    /// its messages instead.
    ///
    /// Every application message a chain row publishes is an activation: the
    /// window closes the chain before the message is routed. Session state,
    /// the open submenus and disclosures, goes through the request's own
    /// messages ([`ChainRequest::on_path`], [`ChainRequest::expand`]).
    pub fn mount<'a, V: Clone + 'static, M: Clone + 'static>(
        &'a self,
        content: impl Into<Element<'a, M>>,
        provided: Vec<Panel<'a, UiEvent<R, M>>>,
        lift: impl Fn(V) -> M + 'a,
    ) -> Mount<'a, R, M> {
        debug_assert!(
            provided.is_empty() || self.chain().is_some(),
            "panels provided for a window with no open chain of the app's"
        );
        let open = self.declared().map(|declared| declared.source().clone());
        self.context.view_begins(MessageType::of::<V>(), open);
        let panels = move || {
            let Some(chain) = &self.chain else {
                return Vec::new();
            };
            let panels = match &chain.root {
                Root::Application(_) => provided,
                Root::Declared(declared) => self.declared_panels(chain, declared, lift),
            };
            panels
                .into_iter()
                .map(|panel| panel.in_session(chain.session))
                .collect()
        };
        let event = |action: Internal<R>| UiEvent::Internal(WindowAction(action));
        let session = self.chain.as_ref().map_or(0, |chain| chain.session);
        let binding = Binding {
            context: self.context.clone(),
            publish: Rc::new(|queued: Box<dyn Any>| {
                let action = queued.downcast::<Internal<R>>().or_else(|queued| {
                    let asked = queued.downcast::<Asked>()?;
                    Ok::<_, Box<dyn Any>>(Box::new(asked.into_action()))
                });
                debug_assert!(action.is_ok(), "a window action for another root type");
                Some(UiEvent::Internal(WindowAction(*action.ok()?)))
            }),
            activation: Some((event(Internal::Activated { session }), is_application)),
            chain_without_panels: self
                .chain
                .is_some()
                .then(|| event(Internal::NoFit { session, depth: 0 })),
            keyboard_open: self
                .chain
                .as_ref()
                .is_some_and(|chain| chain.entry == Entry::Keyboard),
        };
        let host = crate::popup::host(content.into().map(UiEvent::Application))
            .anchors(self.context.anchors.clone())
            .chain_from(panels)
            .on_dismiss(event(Internal::Dismiss { session }))
            .on_close(move |keep| {
                UiEvent::Internal(WindowAction(if keep == 0 {
                    Internal::Dismiss { session }
                } else {
                    Internal::Close { session, keep }
                }))
            })
            .on_no_fit(move |depth| {
                UiEvent::Internal(WindowAction(Internal::NoFit { session, depth }))
            })
            .window(binding);
        Mount { host }
    }

    /// The panels of the menu that is open from a source, made of what the
    /// source declares now: none where it declares nothing any more, and the
    /// menu closes.
    fn declared_panels<'a, V: Clone + 'static, M: Clone + 'static>(
        &self,
        chain: &Session<R>,
        declared: &Declared,
        lift: impl Fn(V) -> M,
    ) -> Vec<Panel<'a, UiEvent<R, M>>> {
        let Some(declaration) = self.context.declaration::<V>() else {
            return Vec::new();
        };
        let source = declared.source();
        let menu = declaration.menu.clone();
        chain.menu_panels(
            self.find_icon,
            menu.map(|message| UiEvent::Application(lift(message))),
            format!("declared-{source:?}"),
            source.clone(),
            match &declaration.rows {
                Rows::Actions => MenuPlace::Invocation(declared.invocation()),
                Rows::Choices { width, selected } => MenuPlace::Choices {
                    width: width.now(),
                    selected: *selected,
                },
            },
        )
    }
}

/// Where a menu's root card opens from its source, and with that what its
/// rows are and how wide it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuPlace {
    /// On this side of the whole source, from its start: a menu bar's menu,
    /// a control's menu that the app provides. Its exclusive choices are
    /// shown by their whole row. It is `width` wide where the app gives a
    /// width (a menu of a family that has one), and as wide as its rows need
    /// where it does not.
    Beside { side: Side, width: Option<f32> },
    /// Where it was asked for: at the pointer, at the focused control, or
    /// below the whole source (a button's menu), above it where there is no
    /// room below. Its exclusive choices keep their radio marks. It is as
    /// wide as [`Menu::width`] says.
    Invocation(Invocation),
    /// A dropdown's list: below its trigger, or above it, and no narrower
    /// than `width`, the trigger's. The keyboard's target starts on the
    /// `selected` row.
    Choices { width: f32, selected: Option<usize> },
}

impl<R: 'static> Session<R> {
    /// What a row sends to change the open submenus' path; `hover` where the
    /// pointer's resting on it does
    fn on_path<X>(&self, hover: bool) -> impl Fn(Vec<usize>) -> UiEvent<R, X> + Clone + 'static {
        let session = self.session;
        move |path| {
            UiEvent::Internal(WindowAction(Internal::Path {
                session,
                path,
                hover,
            }))
        }
    }
    /// What a disclosure row sends to expand or collapse itself
    fn on_expand<X>(&self) -> impl Fn(usize, bool) -> UiEvent<R, X> + Clone + 'static {
        let session = self.session;
        move |row, open| UiEvent::Internal(WindowAction(Internal::Expand { session, row, open }))
    }
}

impl<R: Clone + 'static> Session<R> {
    /// The cards of `menu`, opened from `source` at `place`, with the
    /// submenus and disclosures open in this session. A menu that a source
    /// declares and one that the app provides are both built here.
    fn menu_panels<'a, X: Clone + 'static>(
        &self,
        find_icon: FindIcon,
        menu: Menu<UiEvent<R, X>>,
        namespace: String,
        source: Id,
        place: MenuPlace,
    ) -> Vec<Panel<'a, UiEvent<R, X>>> {
        let own_width = f32::from(menu.width());
        let surface = menu_surface(menu, find_icon, namespace)
            .hover(self.on_path(true), self.hover)
            .disclosures(self.expanded.clone(), self.on_expand());
        let surface = match place {
            MenuPlace::Beside { side, width } => {
                let beside = vec![AnchorCandidate::new(side, Alignment::StartBounded)];
                let surface = surface.choice_rows().root_candidates(beside);
                match width {
                    Some(width) => surface.preferred_width(width),
                    None => surface,
                }
            }
            MenuPlace::Invocation(invocation) => surface
                .root_region(invocation.region)
                .preferred_width(own_width),
            MenuPlace::Choices { width, selected } => {
                surface.dropdown_rows(width).initial_target(selected)
            }
        };
        surface.panels(source, self.path.clone(), self.on_path(false), |message| {
            message
        })
    }
}

/// The open chain, as the app's panel provider sees it.
pub struct ChainRequest<'w, R> {
    root: &'w R,
    chain: &'w Session<R>,
    find_icon: FindIcon,
}

impl<'w, R: Clone + 'static> ChainRequest<'w, R> {
    pub fn root(&self) -> &'w R {
        self.root
    }
    /// The panels of `menu`, for a root whose menu the app makes from its
    /// own state: the same cards as those of a menu that a source declares.
    /// `source` is what it opens from ([`trigger`], [`context_root`]), and
    /// `place` where on it. `namespace` begins the identities of its rows
    /// ([`row_id`](crate::menu_surface::row_id)). The menu is in the window's
    /// events ([`Menu::map`]), so that a row can also send one of this
    /// request's own.
    pub fn menu_panels<'a, X: Clone + 'static>(
        &self,
        menu: Menu<UiEvent<R, X>>,
        namespace: impl Into<String>,
        source: impl Into<Id>,
        place: MenuPlace,
    ) -> Vec<Panel<'a, UiEvent<R, X>>> {
        let (namespace, source) = (namespace.into(), source.into());
        self.chain
            .menu_panels(self.find_icon, menu, namespace, source, place)
    }
    /// The open submenus' row keys, as [`MenuSurface`](crate::menu_surface::MenuSurface) uses them.
    pub fn path(&self) -> &'w [usize] {
        &self.chain.path
    }
    /// Whether the session's disclosure `row` is expanded.
    pub fn is_expanded(&self, row: usize) -> bool {
        self.chain.expanded.contains(&row)
    }
    /// The session's expanded disclosures, as expansion keys
    /// ([`expansion_key`](crate::menu_surface::expansion_key)), for
    /// [`MenuSurface::disclosures`](crate::menu_surface::MenuSurface::disclosures).
    pub fn expanded(&self) -> BTreeSet<usize> {
        self.chain.expanded.clone()
    }
    pub fn entry(&self) -> Entry {
        self.chain.entry
    }
    /// The message a row sends to change the open submenus' path, for
    /// `MenuSurface::panels`.
    pub fn on_path<M>(&self) -> impl Fn(Vec<usize>) -> UiEvent<R, M> + Clone + 'static {
        self.chain.on_path(false)
    }
    /// The message the pointer resting on a submenu's row sends to open it
    /// beside its parent ([`MenuSurface::hover`](crate::menu_surface::MenuSurface::hover)).
    pub fn on_hover_path<M>(&self) -> impl Fn(Vec<usize>) -> UiEvent<R, M> + Clone + 'static {
        self.chain.on_path(true)
    }
    /// The panel index of the open level the pointer's resting opened, if
    /// the last level is one.
    pub fn hover_level(&self) -> Option<usize> {
        self.chain.hover
    }
    /// The message that opens `root`'s chain in place of this one, as a
    /// menu bar's Left and Right open its neighbours ([`Panel::lateral`]).
    pub fn open<M>(&self, root: R, entry: Entry) -> UiEvent<R, M> {
        UiEvent::Internal(WindowAction(Internal::Open {
            root: Root::Application(root),
            entry,
        }))
    }
    /// The message a menu's disclosure row sends to expand or collapse itself,
    /// for `MenuSurface::disclosures`: like [`Self::expand`], but owning the
    /// session, so a surface can hold it.
    pub fn on_expand<M>(&self) -> impl Fn(usize, bool) -> UiEvent<R, M> + Clone + 'static {
        self.chain.on_expand()
    }
    /// The message that expands or collapses the disclosure `row`; it is
    /// session state, gone when the chain closes.
    pub fn expand<M>(&self, row: usize, open: bool) -> UiEvent<R, M> {
        self.chain.on_expand()(row, open)
    }
}

/// A mounted window root; an [`Element`] of the window's [`UiEvent`]s.
pub struct Mount<'a, R, M> {
    host: crate::popup::Host<'a, UiEvent<R, M>>,
}

impl<'a, R: Clone + 'static, M: Clone + 'a> Mount<'a, R, M> {
    /// While true, the root handles no key: Escape, Alt+H and keyboard
    /// openings all go to the protected input, such as an embedded browser
    /// page that receives keys only when the tree leaves them. An open chain
    /// still owns the keyboard.
    pub fn protected_keys(mut self, protected: bool) -> Self {
        self.host = self.host.protected_keys(protected);
        self
    }
    /// Temporary adapter A1: see [`Host::open_sources`](crate::popup::Host::open_sources).
    pub fn open_sources(mut self, sources: impl IntoIterator<Item = Id>) -> Self {
        self.host = self.host.open_sources(sources);
        self
    }
}

impl<'a, R: Clone + 'static, M: Clone + 'a> From<Mount<'a, R, M>> for Element<'a, UiEvent<R, M>> {
    fn from(mount: Mount<'a, R, M>) -> Self {
        mount.host.into()
    }
}

// --- The current window -----------------------------------------------------

type Queue = Rc<RefCell<Vec<Box<dyn Any>>>>;
/// How a root turns a queued action into its message
type Publish<'a, Message> = Rc<dyn Fn(Box<dyn Any>) -> Option<Message> + 'a>;
/// What a root publishes before an activation, and which messages are ones
pub(crate) type Activation<Message> = (Message, fn(&Message) -> bool);

/// A window's registry and queue, current while its root is traversed.
#[derive(Clone, Default)]
pub(crate) struct Context {
    anchors: Anchors,
    queue: Queue,
    /// The declared menu that is open
    open: Rc<RefCell<OpenDeclared>>,
    /// The message type of the menus declared in the view, as the mount was
    /// told
    takes: Rc<Cell<Option<MessageType>>>,
    /// A right press a menu target inside marked in this event, which
    /// the nearest enclosing context menu opens for
    claimed: Rc<Cell<bool>>,
    /// What F10 opens: the first of the window's menu bar's menus, as the
    /// first menu bar traversed declares it
    first_menu: Rc<RefCell<Option<FirstMenu>>>,
    /// Which frames the window draws (`crate::frames`)
    frames: Rc<crate::frames::Frames>,
}

/// What F10 queues: the opening of the window's first top menu
type FirstMenu = Rc<dyn Fn() -> Box<dyn Any>>;

/// The declared menu that is open: whose it is, and what its source last
/// declared. It is kept from one view to the next, since a part of the view
/// that has not changed may be kept as it was (`widget::lazy`), and its
/// sources then declare nothing anew. A source that has left the view has no
/// box in the window's registry, and its menu closes for that.
#[derive(Default)]
struct OpenDeclared {
    source: Option<Id>,
    /// A [`Declaration`] in the window's message type (`Context::takes`);
    /// None where the source declares nothing now
    declaration: Option<Rc<dyn Any>>,
}

/// The type of a menu's messages
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MessageType {
    id: TypeId,
    name: &'static str,
}

impl MessageType {
    fn of<M: 'static>() -> Self {
        Self {
            id: TypeId::of::<M>(),
            name: type_name::<M>(),
        }
    }
}

/// A mistake in a menu that a view declares ([`WindowUi::menu_mistakes`])
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuMistake {
    /// The menu's messages are of another type than those the window takes
    /// ([`WindowUi::mount`]), so the window cannot open it.
    ForeignMessages {
        /// The source that declares it
        source: Id,
        /// The type of its messages, by name
        declared: &'static str,
        /// The type the window takes, by name
        taken: &'static str,
    },
    /// Two sources in the view declare a menu under this one identity. The
    /// menu opened on one shows and does what the other declares.
    SharedIdentity { source: Id },
}

thread_local! {
    static CURRENT: RefCell<Vec<Context>> = const { RefCell::new(Vec::new()) };
}

/// The window stays current until this is dropped.
pub(crate) struct Scope(());

impl Drop for Scope {
    fn drop(&mut self) {
        // Taken off first and dropped after, as in `Context::declare`
        let left = CURRENT.with_borrow_mut(Vec::pop);
        drop(left);
    }
}

impl Context {
    /// A view is about to be shown, whose menus are declared in the type
    /// `takes`, while the menu of `open` is open. What was declared for any
    /// other source is let go.
    fn view_begins(&self, takes: MessageType, open: Option<Id>) {
        self.takes.set(Some(takes));
        if self.open.borrow().source != open {
            self.declare(open, None);
        }
    }
    /// `source`'s menu is the open one, and this is what it declares. What
    /// was declared before is dropped once the borrow is over: it holds an
    /// app's values, and what their `Drop` does may come back here.
    fn declare(&self, source: Option<Id>, declaration: Option<Rc<dyn Any>>) {
        let before = self.open.replace(OpenDeclared {
            source,
            declaration,
        });
        drop(before);
    }
    /// What the source of the open menu declares now
    fn declaration<V: 'static>(&self) -> Option<Rc<Declaration<V>>> {
        let declaration = self.open.borrow().declaration.clone()?;
        declaration.downcast().ok()
    }
    /// Whether the open declared menu is `source`'s
    fn has_open(&self, source: &Id) -> bool {
        self.open.borrow().source.as_ref() == Some(source)
    }
    /// Whether the window opens menus whose messages are `M`
    fn takes<M: 'static>(&self) -> bool {
        self.takes.get() == Some(MessageType::of::<M>())
    }
    /// The view shows the source `source`, which declares a menu in `M` and
    /// is known by the token `widget` ([`Anchors::declares_menu`]): find what
    /// is wrong with it
    fn shows_menu<M: 'static>(&self, source: &Id, widget: &Rc<()>) {
        self.anchors.declares_menu(source, widget);
        let declared = MessageType::of::<M>();
        if let Some(taken) = self.takes.get()
            && taken != declared
        {
            self.anchors.menu_mistake(MenuMistake::ForeignMessages {
                source: source.clone(),
                declared: declared.name,
                taken: taken.name,
            });
        }
    }
    pub(crate) fn enter(&self) -> Scope {
        CURRENT.with(|stack| stack.borrow_mut().push(self.clone()));
        Scope(())
    }
}

fn current() -> Option<Context> {
    CURRENT.with(|stack| stack.borrow().last().cloned())
}

/// The current window's frame state, for `crate::frames`
pub(crate) fn current_frames() -> Option<Rc<crate::frames::Frames>> {
    CURRENT.with(|stack| stack.borrow().last().map(|context| context.frames.clone()))
}

/// Open `root` in the current window unless it is the one open
pub(crate) fn queue_open<R: 'static>(root: R, entry: Entry) {
    queue(Internal::Open {
        root: Root::Application(root),
        entry,
    });
}

fn queue<R: 'static>(action: Internal<R>) {
    match current() {
        Some(context) => context.queue.borrow_mut().push(Box::new(action)),
        None => debug_assert!(false, "a window trigger outside any window root"),
    }
}

/// Mark this right press as one a context menu opens for, though the
/// marking widget takes it: a target inside a larger surface that tells the
/// app what was right-clicked (and keeps the press from the selection under
/// it), whose surrounding menu then shows that thing's actions. The nearest
/// enclosing [`context_menu`] or [`context_root`] opens; a menu inside
/// that opened itself has already taken the press. False outside a window
/// root, or when another target inside took this press first.
pub fn claim_right_press() -> bool {
    match current() {
        Some(context) if !context.claimed.get() => {
            context.claimed.set(true);
            true
        }
        _ => false,
    }
}

/// Whether a target inside claimed this right press: consumed, so that
/// only the nearest enclosing menu opens for it
pub(crate) fn take_right_press_claim() -> bool {
    current().is_some_and(|context| context.claimed.replace(false))
}

/// A deliberate keyboard navigation moved the keyboard's target to `id`:
/// its information follows after the usual delay. Lists and other widgets
/// with their own keyboard target call this when they move it; outside a
/// window root it does nothing.
pub fn keyboard_target(id: &Id) {
    if let Some(context) = current() {
        context.anchors.keyboard_target(id);
    }
}

/// Whose registry a declaration uses: the current window's. The host tests
/// also name one explicitly.
#[derive(Clone)]
pub(crate) enum Owner {
    #[cfg(test)]
    Anchors(Anchors),
    Window,
    /// The current window if there is one, and nothing where there is
    /// none: a tip (`hover_card::tip`), whose part or control also appears
    /// in views that no window owner mounts (a native popup's menu, the
    /// file chooser), where it shows nothing.
    WindowIfAny,
}

impl Owner {
    /// Resolve during a traversal method, never at construction.
    pub(crate) fn resolve(&self) -> Option<Anchors> {
        match self {
            #[cfg(test)]
            Self::Anchors(anchors) => Some(anchors.clone()),
            Self::WindowIfAny => current().map(|context| context.anchors),
            Self::Window => {
                let context = current();
                debug_assert!(
                    context.is_some(),
                    "a window declaration traversed outside any window root"
                );
                context.map(|context| context.anchors)
            }
        }
    }
}

/// What a window root adds to its `Host`.
pub(crate) struct Binding<'a, Message> {
    context: Context,
    publish: Publish<'a, Message>,
    /// Published before the first activation a chain row publishes in one
    /// event, and which messages are activations
    pub(crate) activation: Option<Activation<Message>>,
    /// Published while there are no panels, where the window has a chain
    /// open: it closes
    pub(crate) chain_without_panels: Option<Message>,
    /// The open chain was entered from the keyboard
    pub(crate) keyboard_open: bool,
}

impl<'a, Message: 'a> Binding<'a, Message> {
    pub(crate) fn enter(&self) -> Scope {
        self.context.enter()
    }
    /// The window's frame state (`crate::frames`)
    pub(crate) fn frames(&self) -> Rc<crate::frames::Frames> {
        self.context.frames.clone()
    }
    /// An event begins: no right press is claimed yet
    pub(crate) fn begin_event(&self) {
        self.context.claimed.set(false);
    }
    /// Publish what deep widgets queued during this event, in order.
    pub(crate) fn flush(&self, shell: &mut Shell<'_, Message>)
    where
        Message: Clone,
    {
        flush(&self.context, self.publish.as_ref(), shell);
    }
    /// A traversal of the window begins: the menu bars declare F10's menu
    /// anew.
    pub(crate) fn begin(&self) {
        // The app's root in the opener is dropped with nothing borrowed
        drop(self.context.first_menu.take());
    }
    /// F10: open the window's first top menu with its first row the
    /// keyboard's target, or close it when it is the one open. False when
    /// the window has no menu bar.
    pub(crate) fn open_first_menu(&self) -> bool {
        let opener = self.context.first_menu.borrow().clone();
        match opener {
            Some(opener) => {
                // The opener clones the app's root: with nothing borrowed
                let opening = opener();
                self.context.queue.borrow_mut().push(opening);
                true
            }
            None => false,
        }
    }
    /// Keep the window current for every method of the root's overlay.
    pub(crate) fn scope_overlay<'b>(
        &self,
        overlay: overlay::Element<'b, Message, Theme, Renderer>,
    ) -> overlay::Element<'b, Message, Theme, Renderer>
    where
        'a: 'b,
    {
        overlay::Element::new(Box::new(Scoped {
            inner: overlay,
            context: self.context.clone(),
            publish: self.publish.clone(),
        }))
    }
}

fn flush<Message>(
    context: &Context,
    publish: &dyn Fn(Box<dyn Any>) -> Option<Message>,
    shell: &mut Shell<'_, Message>,
) {
    let queued: Vec<_> = context.queue.borrow_mut().drain(..).collect();
    for item in queued {
        if let Some(message) = publish(item) {
            shell.publish(message);
        }
    }
}

/// Carry everything but the messages of a nested shell to its parent.
pub(crate) fn forward_status<A, B>(from: &Shell<'_, A>, to: &mut Shell<'_, B>) {
    if from.is_event_captured() {
        to.capture_event();
    }
    crate::frames::forward_request(from, to);
    if from.is_layout_invalid() {
        to.invalidate_layout();
    }
    if from.are_widgets_invalid() {
        to.invalidate_widgets();
    }
    to.request_input_method(from.input_method());
}

struct Scoped<'b, 'a, Message> {
    inner: overlay::Element<'b, Message, Theme, Renderer>,
    context: Context,
    publish: Publish<'a, Message>,
}

impl<'a, Message: 'a> overlay::Overlay<Message, Theme, Renderer> for Scoped<'_, 'a, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let _scope = self.context.enter();
        self.inner.as_overlay_mut().layout(renderer, bounds)
    }
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let _scope = self.context.enter();
        self.inner
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }
    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let _scope = self.context.enter();
        self.inner
            .as_overlay_mut()
            .operate(layout, renderer, operation);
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
        let _scope = self.context.enter();
        // The window's frame policy, for its popups' frames as for its own
        let begun = self.context.frames.begin(event, shell);
        if matches!(
            event,
            Event::Window(
                cosmic::iced::window::Event::Focused | cosmic::iced::window::Event::Unfocused
            )
        ) {
            // A window focus event goes on to the window's root whatever a
            // popup does with it: the root follows the window's focus from
            // every one, in order (`crate::frames`)
            let mut messages = Vec::new();
            let mut own = Shell::new(&mut messages);
            self.inner
                .as_overlay_mut()
                .update(event, layout, cursor, renderer, clipboard, &mut own);
            crate::frames::forward_request(&own, shell);
            if own.is_layout_invalid() {
                shell.invalidate_layout();
            }
            if own.are_widgets_invalid() {
                shell.invalidate_widgets();
            }
            shell.request_input_method(own.input_method());
            for message in messages {
                shell.publish(message);
            }
        } else {
            self.inner
                .as_overlay_mut()
                .update(event, layout, cursor, renderer, clipboard, shell);
        }
        self.context.frames.end(begun, shell);
        flush(&self.context, self.publish.as_ref(), shell);
    }
    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let _scope = self.context.enter();
        self.inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }
    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, Renderer>> {
        let _scope = self.context.enter();
        let nested = self.inner.as_overlay_mut().overlay(layout, renderer)?;
        Some(overlay::Element::new(Box::new(Scoped {
            inner: nested,
            context: self.context.clone(),
            publish: self.publish.clone(),
        })))
    }
    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

// --- Declarations -----------------------------------------------------------

/// Register `content` as a source of the window: a menu's anchor or the
/// target of information.
pub fn anchor<'a, M: 'a>(id: impl Into<Id>, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    crate::popup::source(Owner::Window, id.into(), content.into(), false, None)
}

/// [`anchor`], collecting the source's accepted layout report for
/// [`hover_box_with_report`]; see `Anchors::reported_anchor`.
pub fn reported_anchor<'a, M: 'a>(
    id: impl Into<Id>,
    source: crate::layout::SourceId,
    revision: u64,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    crate::popup::source(
        Owner::Window,
        id.into(),
        content.into(),
        false,
        Some((source, revision)),
    )
}

/// A control that opens the window's chain for `root`, or closes it when it
/// is the open one; opening it replaces any other chain in the window. Its
/// content publishes [`Toggle`] where it would otherwise publish the
/// opening message. Give the content's focusable control the same `id`, so
/// that focus returns to it when the chain closes, and anchor the provided
/// root panel at it with `Panel::source(id)`.
pub fn trigger<'a, M: 'a, R: Clone + 'static>(
    id: impl Into<Id>,
    root: R,
    content: impl Into<Element<'a, Toggle>>,
) -> Element<'a, M> {
    let opener = Element::new(Opener {
        on_toggle: Rc::new(move |entry| {
            queue(Internal::Toggle {
                root: Root::Application(root.clone()),
                entry,
            });
        }),
        content: content.into(),
    });
    crate::popup::source(Owner::Window, id.into(), opener, true, None)
}

/// Information attached to `source`; see [`crate::hover_card::hover`].
pub fn hover<'a, M: 'a>(
    source: impl Into<Id>,
    target: impl Into<Element<'a, M>>,
    stages: Vec<crate::layout::Stage<'a, M>>,
    candidates: Vec<crate::layout::AnchorCandidate>,
) -> Element<'a, M> {
    crate::hover_card::hover_owned(
        Owner::Window,
        source.into(),
        target.into(),
        stages,
        candidates,
    )
}

/// One prepared box of information; see [`crate::hover_card::hover_box`].
pub fn hover_box<'a, M: 'a>(
    source: impl Into<Id>,
    target: impl Into<Element<'a, M>>,
    content: crate::layout::Child<'a, M>,
    candidates: Vec<crate::layout::AnchorCandidate>,
) -> Element<'a, M> {
    crate::hover_card::hover_box_owned(
        Owner::Window,
        source.into(),
        target.into(),
        content,
        candidates,
    )
}

/// Information prepared from the source's accepted report; see
/// [`crate::hover_card::hover_box_with_report`].
pub fn hover_box_with_report<'a, M: 'a>(
    source: impl Into<Id>,
    target: impl Into<Element<'a, M>>,
    prepare: impl Fn(Option<crate::layout::SourceReport>) -> crate::layout::Child<'a, M> + 'a,
    candidates: Vec<crate::layout::AnchorCandidate>,
) -> Element<'a, M> {
    crate::hover_card::hover_with_report_owned(
        Owner::Window,
        source.into(),
        target.into(),
        Box::new(prepare),
        candidates,
    )
}

/// Keyboard movement among an editor and groups of controls; see
/// [`crate::focus_regions`].
pub fn focus_regions<'a, M: Clone + 'a>(
    content: impl Into<Element<'a, M>>,
    editor: Id,
    groups: Vec<crate::focus_regions::Group>,
) -> Element<'a, M> {
    crate::focus_regions::regions_owned(content.into(), editor, groups, Owner::Window)
}

/// A menu's panels whose rows are the window's sources; see
/// [`MenuSurface`](crate::menu_surface::MenuSurface).
pub fn menu_surface<M: Clone + 'static>(
    menu: crate::menu::Menu<M>,
    find_icon: crate::menu::FindIcon,
    namespace: String,
) -> crate::menu_surface::MenuSurface<M> {
    crate::menu_surface::MenuSurface::owned(menu, find_icon, Owner::Window, namespace)
}

// --- Triggers ---------------------------------------------------------------

fn entry_of(event: &Event) -> Entry {
    if matches!(event, Event::Keyboard(_)) {
        Entry::Keyboard
    } else {
        Entry::Pointer
    }
}

/// What a trigger's toggle does: queue the opening of its root
type OnToggle = Rc<dyn Fn(Entry)>;

pub(super) struct Opener<'a> {
    pub(super) on_toggle: OnToggle,
    pub(super) content: Element<'a, Toggle>,
}

impl<'a, M> Widget<M, Theme, Renderer> for Opener<'a> {
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, drag_destinations, a11y_nodes);
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let mut toggles = Vec::new();
        let mut local = Shell::new(&mut toggles);
        self.content.as_widget_mut().update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            &mut local,
            viewport,
        );
        forward_status(&local, shell);
        drop(local);
        if !toggles.is_empty() {
            (self.on_toggle)(entry_of(event));
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let inner = self.content.as_widget_mut().overlay_in(
            &mut tree.children,
            layout,
            renderer,
            viewport,
            translation,
        )?;
        Some(overlay::Element::new(Box::new(Intercepted {
            inner,
            on_toggle: self.on_toggle.clone(),
        })))
    }
}

/// A trigger content's overlay (its information, say), turning its toggles
/// into the window's.
struct Intercepted<'b> {
    inner: overlay::Element<'b, Toggle, Theme, Renderer>,
    on_toggle: OnToggle,
}

impl<M> overlay::Overlay<M, Theme, Renderer> for Intercepted<'_> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.inner.as_overlay_mut().layout(renderer, bounds)
    }
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.inner
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }
    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.inner
            .as_overlay_mut()
            .operate(layout, renderer, operation);
    }
    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let mut toggles = Vec::new();
        let mut local = Shell::new(&mut toggles);
        self.inner
            .as_overlay_mut()
            .update(event, layout, cursor, renderer, clipboard, &mut local);
        forward_status(&local, shell);
        drop(local);
        if !toggles.is_empty() {
            (self.on_toggle)(entry_of(event));
        }
    }
    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }
    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'c, M, Theme, Renderer>> {
        let nested = self.inner.as_overlay_mut().overlay(layout, renderer)?;
        Some(overlay::Element::new(Box::new(Intercepted {
            inner: nested,
            on_toggle: self.on_toggle.clone(),
        })))
    }
    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

#[path = "window_declared.rs"]
mod declared;
use declared::Asked;
pub(crate) use declared::{Declaration, Rows, declaring_button};
pub use declared::{Declared, Invocation, context_menu, context_root, first_menu, menu_button};

#[cfg(test)]
#[path = "window_fixture.rs"]
pub(crate) mod fixture;

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "window_declared_tests.rs"]
mod declared_tests;
