// SPDX-License-Identifier: GPL-3.0-only

//! The per-window interaction owner: one menu chain and one informational
//! hover per actual window.
//!
//! An app keeps one [`WindowUi`] for each window it opens, and mounts the
//! window's whole view through [`WindowUi::mount`]. The mounted root is the
//! ordinary `window_layers::Host`; while any of its widget or
//! overlay methods runs, it makes the window current. Declarations in this
//! module ([`anchor`], [`hover_box`], [`trigger`], [`focus_regions`], …) take
//! no registry: they reach the window being traversed, so the same
//! declaration tree can be mounted in two windows. A declaration traversed
//! outside any window root is a construction error (a debug assertion; inert
//! in release).
//!
//! The root renders the window's single chain, which is opened in one of two
//! ways. A source declares its menu where it is drawn ([`context_menu`],
//! [`menu_button`], a dropdown), a press asks for it, a right press or that of
//! a control ([`menu_control`]), and the owner builds the panels from what the
//! nearest source that answers declares.
//! Or a [`trigger`], a [`context_root`] or a menu bar opens a root `R` of the
//! app's own: the app is asked for it ([`WindowUi::chain`]), builds its
//! panels ([`ChainRequest::menu_panels`]) and hands them to `mount`. Deep
//! widgets never publish the window's actions themselves: they
//! queue them on the current window, and the root publishes them as
//! [`UiEvent::Internal`] for the app to give back to [`WindowUi::apply`].

use crate::forward::InChild;
use crate::layout::{Alignment, AnchorCandidate, Side};
use crate::menu::{FindIcon, Menu};
use crate::menu_surface::MenuSurface;
use crate::popup::{Anchors, Ident, Panel, Told};
use crate::reading::selecting::{self, Selecting};
use crate::window_layers::Heard;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard, window};
use cosmic::{Element, Renderer, Theme};
use std::any::Any;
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

/// What the content of a control that opens a menu publishes, typically from
/// its button's press: a [`trigger`]'s, which opens the chain of its root, and
/// a [`menu_control`]'s, which opens the menu of what is round it. Where that
/// is the chain that is open, it closes.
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
    Declared(Opened),
    /// One of the application's, which it provides
    Application(R),
}

impl<R: PartialEq> Root<R> {
    /// Whether the control that opens `self` closes `open`, its own menu. A
    /// source has one menu, wherever on it that was asked for.
    fn closes(&self, open: &Self) -> bool {
        match (self, open) {
            (Self::Declared(asked), Self::Declared(open)) => asked.source == open.source,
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
    /// What is selected to be read, where it was opened by a press on that
    copies: Option<String>,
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
            copies: self.context.reading.borrow_mut().take_offered(),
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
    pub fn declared(&self) -> Option<Declared<'_>> {
        let chain = self.chain.as_ref()?;
        match &chain.root {
            Root::Declared(opened) => Some(Declared {
                opened,
                entry: chain.entry,
            }),
            Root::Application(_) => None,
        }
    }

    /// What is wrong in the menus that the sources of the present view
    /// declare, for a test of an app's view: a view without mistakes gives an
    /// empty list. A source declares its menu when it is laid out, whether or
    /// not the menu is opened, so the list is there once the view is built,
    /// before it has any event. What a pop-up of the toolkit's shows (a
    /// dialog) is laid out with the window's first event: where there is
    /// one, give the view an event first. Ask while the built interface is
    /// kept (or its cache is): two sources share an identity only while both
    /// exist.
    pub fn menu_mistakes(&self) -> Vec<MenuMistake> {
        self.context.menu_mistakes()
    }

    /// For tests: the menu the open source declares now, in the message type
    /// `V` it is declared in
    #[cfg(any(test, feature = "test-support"))]
    pub fn declared_menu_for_tests<V: Clone + 'static>(&self) -> Option<Menu<V>> {
        let source = self.declared()?.source();
        Some(self.context.open_menu::<V>(source)?.as_ref().clone())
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
    /// the window's own message type. It is said beside `content`, and
    /// `content` is not taken in `V`, since a window's view can hold messages
    /// of the window's own type that come from no `V`: libcosmic gives an
    /// application its main view already in `cosmic::Action`, with the
    /// actions of its own header bar in it. The app's views are all in one type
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
    ) -> Mount<'a, R, V, M> {
        debug_assert!(
            provided.is_empty() || self.chain().is_some(),
            "panels provided for a window with no open chain of the app's"
        );
        self.context.view_begins::<V>();
        let lift: Rc<dyn Fn(V) -> M + 'a> = Rc::new(lift);
        let event = |action: Internal<R>| UiEvent::Internal(WindowAction(action));
        let session = self.chain.as_ref().map_or(0, |chain| chain.session);
        let binding = Binding {
            context: self.context.clone(),
            publish: Rc::new(|queued| {
                let action = match queued {
                    Queued::Declared(asked) => asked.into_action(),
                    Queued::Application(action) => {
                        let action = action.downcast::<Internal<R>>();
                        debug_assert!(action.is_ok(), "a window action for another root type");
                        *action.ok()?
                    }
                };
                Some(UiEvent::Internal(WindowAction(action)))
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
        let mut host = crate::window_layers::host(content.into().map(UiEvent::Application));
        if let Some(chain) = &self.chain {
            let (source, control) = match &chain.root {
                Root::Application(_) => (provided.first().and_then(Panel::hangs_from), None),
                Root::Declared(opened) => (Some(&opened.source), opened.control.as_ref()),
            };
            let lift = lift.clone();
            host = host.chain_from(source.cloned(), control.cloned(), move || {
                let panels = match &chain.root {
                    Root::Application(_) => provided,
                    Root::Declared(opened) => {
                        self.declared_panels(chain, opened, |message| lift(message))
                    }
                };
                let panels = panels.into_iter();
                panels
                    .map(|panel| panel.in_session(chain.session))
                    .collect()
            });
        }
        let host = host
            .anchors(self.context.anchors.clone())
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
        Mount { host, lift }
    }

    /// The panels of the menu that is open from a source, made of what the
    /// source declares now: none where it has no menu to open any more, and
    /// the menu closes.
    fn declared_panels<'a, V: Clone + 'static, M: Clone + 'static>(
        &self,
        chain: &Session<R>,
        opened: &Opened,
        lift: impl Fn(V) -> M,
    ) -> Vec<Panel<'a, UiEvent<R, M>>> {
        let Opened {
            source,
            place,
            control,
        } = opened;
        // A menu that a control opened stays at the control, wherever that
        // is in this view
        let control = control
            .as_ref()
            .and_then(|control| self.context.anchors.control_of(source, control));
        let place = control.map_or(*place, |control| control.place);
        let menu = match self.context.open_menu::<V>(source) {
            Some(menu) => {
                (menu.as_ref().clone()).map(|message| UiEvent::Application(lift(message)))
            }
            None if *source == selecting::source() => Menu::new(),
            None => return Vec::new(),
        };
        chain.menu_panels(
            self.find_icon,
            menu,
            format!("declared-{source:?}"),
            source.clone(),
            place,
        )
    }
}

/// The part of a source that a menu was asked for at, relative to the source's
/// top-left corner. A card meets a control edge to edge. The pointer has no
/// edge, so a card opened at it may stand a little beside it where its shadow
/// needs the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SourceRegion {
    /// The pointer was here
    Pointer(Point),
    /// A control with this box: the one that had the focus when a key asked,
    /// or the one that was pressed
    Control(Rectangle),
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
    /// At this region of the source: the pointer's point, or the focused
    /// control ([`Invocation::region`]), or the control inside the source whose
    /// press asked for the menu ([`menu_control`]). A right-click menu. Its
    /// exclusive choices keep their radio marks, and it is as wide as
    /// [`Menu::width`] says.
    At(SourceRegion),
    /// Below the whole source, or above it where there is no room below: a
    /// button's menu. Its rows and its width are as those of [`Self::At`].
    BelowOrAbove,
    /// A dropdown's list: below its source, the trigger, or above it, and
    /// no narrower than it. The keyboard's target starts on the `selected`
    /// row.
    Choices { selected: Option<usize> },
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
        let session = self.session;
        let menu = match &self.copies {
            Some(words) => {
                let closes = UiEvent::Internal(WindowAction(Internal::Dismiss { session }));
                menu.copies(words, closes, find_icon)
            }
            None => menu,
        };
        let own_width = f32::from(menu.width());
        let surface = MenuSurface::new(menu, find_icon, Owner::Window, namespace)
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
            MenuPlace::At(region) => surface.root_region(Some(region)).preferred_width(own_width),
            MenuPlace::BelowOrAbove => surface.preferred_width(own_width),
            MenuPlace::Choices { selected } => surface.dropdown_rows().initial_target(selected),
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
    /// The keys of the rows whose submenus are open, from the root's down
    /// ([`row_key`](crate::menu_surface::row_key)). For a root whose cards
    /// are not a menu's, and which the app makes itself.
    pub fn path(&self) -> &'w [usize] {
        &self.chain.path
    }
    /// Whether the session's disclosure `row` is expanded.
    pub fn is_expanded(&self, row: usize) -> bool {
        self.chain.expanded.contains(&row)
    }
    pub fn entry(&self) -> Entry {
        self.chain.entry
    }
    /// The message a row of such a root sends to change the open path
    /// ([`Self::path`])
    pub fn on_path<M>(&self) -> impl Fn(Vec<usize>) -> UiEvent<R, M> + Clone + 'static {
        self.chain.on_path(false)
    }
    /// The message that opens `root`'s chain in place of this one, as a
    /// menu bar's Left and Right open its neighbours ([`Panel::lateral`]).
    pub fn open<M>(&self, root: R, entry: Entry) -> UiEvent<R, M> {
        UiEvent::Internal(WindowAction(Internal::Open {
            root: Root::Application(root),
            entry,
        }))
    }
    /// The message that expands or collapses the disclosure `row`; it is
    /// session state, gone when the chain closes.
    pub fn expand<M>(&self, row: usize, open: bool) -> UiEvent<R, M> {
        self.chain.on_expand()(row, open)
    }
}

/// A mounted window root; an [`Element`] of the window's [`UiEvent`]s.
///
/// `V` is the type of the messages that menus of the view and its dialogs are declared in
/// ([`WindowUi::mount`]).
pub struct Mount<'a, R, V, M> {
    host: crate::window_layers::Host<'a, UiEvent<R, M>>,
    lift: Rc<dyn Fn(V) -> M + 'a>,
}

impl<'a, R: Clone + 'static, V: Clone + 'static, M: Clone + 'static> Mount<'a, R, V, M> {
    /// `dialog` stands over the view, where there is one. The view under it is seen and
    /// cannot be used; the menus of the dialog's own controls open as the view's do.
    ///
    /// The application says at each view which dialog is open, as it says everything
    /// else, and the window finds by itself that one has opened, closed or taken the
    /// place of another: it moves the focus there and back
    /// ([`Dialog`](crate::view::Dialog)).
    ///
    /// **While it is open no key goes on to the application**, but Tab, by which the toolkit
    /// moves the focus. What nobody in the dialog took is taken here, so the
    /// application's own shortcuts rest until the person has answered: Ctrl+W does not
    /// close the tab that the question is about. F11 is one of them.
    ///
    /// ```ignore
    /// self.window
    ///     .mount(self.view(), Vec::new(), Message::into_window)
    ///     .dialog(self.question.as_ref().map(Question::dialog))
    /// ```
    pub fn dialog(self, dialog: Option<crate::view::Dialog<'a, V>>) -> Self {
        let lift = self.lift.clone();
        self.over(dialog.map(|dialog| dialog.layer().map(move |message| lift(message))))
    }
    /// `pop_up` stands at a passage of the view, where there is one. The view goes on as
    /// ever under it ([`PopUp`](crate::view::PopUp)).
    ///
    /// The application says at each view which is open, as it does of a
    /// [`dialog`](Self::dialog), and the kit closes nothing by itself. A dialog is over it,
    /// and it is over the toasts.
    ///
    /// ```ignore
    /// self.window
    ///     .mount(self.view(), Vec::new(), Message::into_window)
    ///     .pop_up(self.selected.as_ref().map(|passage| {
    ///         let comment = ActionButton::secondary("Comment", Message::Comment);
    ///         PopUp::offers("comment", comment).at(passage).left(Message::Left)
    ///     }))
    /// ```
    pub fn pop_up(self, pop_up: Option<crate::view::PopUp<'a, V>>) -> Self {
        let lift = self.lift.clone();
        self.over(pop_up.map(|pop_up| pop_up.layer().map(move |message| lift(message))))
    }
    /// The window's `toasts` stand over the view, at the top of its content, the newest
    /// first; a dialog is over them. What becomes of them goes to the application as
    /// `event`, for [`Toasts::update`](crate::toasts::Toasts::update).
    ///
    /// There is no time to pass in and no timer to set: the window counts how long each
    /// has been seen. The time stands still while the pointer or the keyboard's focus is
    /// on them, while a dialog is open and while the window is hidden. **That it is hidden
    /// the window knows from [`WindowUi::read_suspension`] alone**: without it the time goes
    /// on there, and a toast has gone before the person is back.
    ///
    /// While something is pressed on them, or the pointer or the focus is there, they keep
    /// their places, and one that comes stands after the last.
    ///
    /// They never take the focus. Their buttons are the window's last stops for Tab, and
    /// where one goes that has the focus, what had it before has it again. A press beside
    /// them reaches the view.
    ///
    /// It is said at every view, whether or not there are any. Said twice, the second is in
    /// place of the first.
    ///
    /// ```ignore
    /// self.window
    ///     .mount(self.view(), Vec::new(), Message::into_window)
    ///     .toasts(&self.toasts, Message::Toast)
    /// ```
    pub fn toasts<Undo>(
        self,
        toasts: &'a crate::toasts::Toasts<Undo>,
        event: impl Fn(crate::toasts::ToastEvent) -> V + 'a,
    ) -> Self {
        let lift = self.lift.clone();
        let layer = crate::view::toasts::layer(toasts);
        self.over(Some(layer.map(move |did| lift(event(did)))))
    }
    /// While true, the root handles no key: Escape, Alt+H and keyboard
    /// openings all go to the protected input, such as an embedded browser
    /// page that receives keys only when the tree leaves them. An open chain
    /// still owns the keyboard, and so does an open dialog ([`Self::dialog`]): nothing
    /// is typed into a page under it.
    pub fn protected_keys(mut self, protected: bool) -> Self {
        self.host = self.host.protected_keys(protected);
        self
    }
    /// `layer` stands over the view, where there is one
    pub(crate) fn over(mut self, layer: Option<crate::window_layers::Layer<'a, M>>) -> Self {
        self.host = (self.host).over(layer.map(|layer| layer.map(UiEvent::Application)));
        self
    }
    /// Temporary adapter A1: see `Host::open_sources` (`crate::window_layers`).
    pub fn open_sources(mut self, sources: impl IntoIterator<Item = Id>) -> Self {
        self.host = self.host.open_sources(sources);
        self
    }
}

impl<'a, R: Clone + 'static, V, M: Clone + 'a> From<Mount<'a, R, V, M>>
    for Element<'a, UiEvent<R, M>>
{
    fn from(mount: Mount<'a, R, V, M>) -> Self {
        mount.host.into()
    }
}

// --- The current window -----------------------------------------------------

/// What a deep widget asks of its window, whose type of roots it does not
/// name
enum Queued {
    /// To open, or close, the menu that a source declares
    Declared(Asked),
    /// An [`Internal`] of the window's root type, made by a widget that was
    /// given one of the app's roots
    Application(Box<dyn Any>),
}

type Queue = Rc<RefCell<Vec<Queued>>>;
/// How a root turns a queued action into its message
type Publish<'a, Message> = Rc<dyn Fn(Queued) -> Option<Message> + 'a>;
/// What a root publishes before an activation, and which messages are ones
pub(crate) type Activation<Message> = (Message, fn(&Message) -> bool);

/// A window's registry and queue, current while its root is traversed.
#[derive(Clone, Default)]
pub(crate) struct Context {
    anchors: Anchors,
    queue: Queue,
    /// The menus that the sources of the present view declare
    menus: Rc<RefCell<declared::ViewMenus>>,
    /// A right press a menu target inside marked in this event, which
    /// the nearest enclosing context menu opens for
    claimed: Rc<Cell<bool>>,
    /// A `.one_stop()` list that just claimed keyboard focus during this update
    /// pass, so the host unfocuses any control outside it
    claimed_focus_list: Rc<Cell<Option<u64>>>,
    /// To whom what is being gone through has lent the focus ([`focus_is_lent`])
    lent: Rc<Cell<Lent>>,
    /// The keys that are down in the window
    keys: Rc<RefCell<crate::window_layers::Keys>>,
    /// What is selected of what is read
    reading: Rc<RefCell<Selecting>>,
    /// The keyboard modifiers last reported for this window, cleared when the
    /// window loses focus
    modifiers: Rc<Cell<keyboard::Modifiers>>,
    /// What F10 opens: the first of the window's menu bar's menus, as the
    /// first menu bar traversed declares it
    first_menu: Rc<RefCell<Option<FirstMenu>>>,
    /// Which frames the window draws (`crate::frames`)
    frames: Rc<crate::frames::Frames>,
}

/// To whom a layer of a window has lent the focus
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Lent {
    /// It has it, or anything in the layers beside it can
    #[default]
    No,
    ToAMenu,
    /// A pop-up that stands at a passage of it, which covers nothing
    ToAPopUp,
    /// A dialog covers it, which can have lent it on to a menu
    ToADialog,
}

/// What F10 queues: the opening of the window's first top menu
type FirstMenu = Rc<dyn Fn() -> Box<dyn Any>>;

thread_local! {
    static CURRENT: RefCell<Vec<Context>> = const { RefCell::new(Vec::new()) };
}

/// The window stays current until this is dropped.
pub(crate) struct Scope(());

impl Drop for Scope {
    fn drop(&mut self) {
        // Taken off first and dropped after: what it holds may come back here
        let left = CURRENT.with_borrow_mut(Vec::pop);
        drop(left);
    }
}

impl Context {
    fn queue(&self, asked: Queued) {
        self.queue.borrow_mut().push(asked);
    }
    pub(crate) fn enter(&self) -> Scope {
        CURRENT.with(|stack| stack.borrow_mut().push(self.clone()));
        Scope(())
    }
}

fn current() -> Option<Context> {
    CURRENT.with(|stack| stack.borrow().last().cloned())
}

/// The current window, for a declaration that must be in one
fn window() -> Option<Context> {
    let context = current();
    debug_assert!(
        context.is_some(),
        "a window declaration laid out or traversed outside any window root"
    );
    context
}

/// The current window's frame state, for `crate::frames`
pub(crate) fn current_frames() -> Option<Rc<crate::frames::Frames>> {
    CURRENT.with(|stack| stack.borrow().last().map(|context| context.frames.clone()))
}

/// `with` what is selected to be read in the current window. None outside a window root,
/// and while that is in use
pub(crate) fn reading<T>(with: impl FnOnce(&mut Selecting) -> T) -> Option<T> {
    let reading = CURRENT.with(|stack| Some(stack.borrow().last()?.reading.clone()))?;
    let mut reading = reading.try_borrow_mut().ok()?;
    Some(with(&mut reading))
}

/// The keyboard modifiers currently held in the window being traversed, or
/// empty outside a window root.
pub(crate) fn modifiers() -> keyboard::Modifiers {
    current().map_or_else(keyboard::Modifiers::empty, |context| {
        context.modifiers.get()
    })
}

/// Whether the window being traversed itself has the keyboard, from its
/// [`Presence`](crate::frames::Presence), or `None` outside a window root.
pub(crate) fn window_has_keyboard() -> Option<bool> {
    current().map(|context| context.frames.presence().window_has_keyboard())
}

/// Whether a menu is open that hangs from the source `id` of the current
/// window, or that the control `id` asked for
pub(crate) fn is_open(id: &Id) -> bool {
    current().is_some_and(|context| context.anchors.is_open(id))
}

/// Whether a menu, a dialog or a pop-up is open over what asks, in the current window, and
/// has the focus, on loan ([`FocusEffect`](crate::focus::FocusEffect)). What is in the dialog
/// itself has lent it to no one but a menu of the dialog's. What remembers which of its controls
/// has the focus asks this where it finds that none has: while the focus is lent nobody
/// has gone away from the control it remembers. It is asked at each look and not kept,
/// so that nothing goes on believing in a menu that has closed.
pub(crate) fn focus_is_lent() -> bool {
    current().is_some_and(|context| context.lent.get() != Lent::No)
}

/// Whether a dialog covers what asks, in the current window
pub(crate) fn is_covered() -> bool {
    current().is_some_and(|context| context.lent.get() == Lent::ToADialog)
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
        Some(context) => context.queue(Queued::Application(Box::new(action))),
        None => debug_assert!(false, "a window trigger outside any window root"),
    }
}

/// Take a right press on a target inside a surrounding [`context_menu`] or
/// [`context_root`] and claim it for that enclosing menu: if the event is not
/// yet captured and no inner target has claimed this press, publish `message`
/// (when given), capture the event on `shell`, and mark the press so the
/// nearest enclosing menu still opens (keeping the press from any selection
/// underneath without losing the menu).
///
/// The claim cannot be called on its own, so taking the press and claiming it
/// cannot come apart:
///
/// ```compile_fail,E0603
/// household_widgets::window::claim_right_press();
/// ```
///
/// Returns `false` and does nothing if another widget already captured the
/// event, if another target inside already claimed this right press, or
/// outside a window root.
pub fn take_right_press<M>(shell: &mut Shell<'_, M>, message: impl Into<Option<M>>) -> bool {
    if shell.is_event_captured() || !claim_right_press() {
        return false;
    }
    if let Some(message) = message.into() {
        shell.publish(message);
    }
    shell.capture_event();
    true
}

/// Private to [`take_right_press`]: marks this right press as claimed for the
/// nearest enclosing [`context_menu`] or [`context_root`].
fn claim_right_press() -> bool {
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

/// Records that the `.one_stop()` list `list` just focused a stop inside
/// itself, so the window host clears any keyboard focus outside that list
/// before the update pass ends.
pub(crate) fn claim_list_focus(list: u64) {
    if let Some(context) = current() {
        context.claimed_focus_list.set(Some(list));
    }
}

/// A widget has moved the focus itself for a key that it had before, to the control
/// `id` if that has a name. This is for a list, which moves the focus in a later frame,
/// once the item it goes to is built. For a key that moves it at once nobody says
/// anything: the window compares before and after, and what scrolls looks after a key.
///
/// What the widget is in brings the control into view ([`moves`](crate::focus::moves)),
/// and the control's information follows after the usual delay, if it is in a window
/// root
pub(crate) fn focus_moved(id: Option<&Id>) {
    crate::focus::count_a_move();
    if let Some(context) = current() {
        match id {
            Some(id) => context.anchors.keyboard_target(id),
            None => context.anchors.leave_keyboard_target(),
        }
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

#[cfg(test)]
impl From<Anchors> for Owner {
    fn from(anchors: Anchors) -> Self {
        Self::Anchors(anchors)
    }
}

impl Owner {
    /// Resolve during a traversal method, never at construction.
    pub(crate) fn resolve(&self) -> Option<Anchors> {
        match self {
            #[cfg(test)]
            Self::Anchors(anchors) => Some(anchors.clone()),
            Self::WindowIfAny => current().map(|context| context.anchors),
            Self::Window => window().map(|context| context.anchors),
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
    /// The keys that are down in the window
    pub(crate) fn keys(&self) -> std::cell::RefMut<'_, crate::window_layers::Keys> {
        self.context.keys.borrow_mut()
    }
    /// Records the window's current keyboard modifiers and clears them when
    /// the window loses focus, so newly built controls read the same state.
    pub(crate) fn observe_modifiers(&self, event: &Event) {
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                self.context.modifiers.set(*modifiers);
            }
            Event::Window(window::Event::Unfocused) => {
                self.context.modifiers.set(keyboard::Modifiers::empty());
            }
            _ => {}
        }
    }
    /// Whether this window itself has the keyboard (`Presence`).
    pub(crate) fn window_has_keyboard(&self) -> bool {
        self.context.frames.presence().window_has_keyboard()
    }
    /// To whom what is gone through next has lent the focus ([`focus_is_lent`])
    pub(crate) fn lend(&self, lent: Lent) {
        self.context.lent.set(lent);
    }
    /// An event begins: no right press is claimed yet
    pub(crate) fn begin_event(&self) {
        self.context.claimed.set(false);
        self.context.claimed_focus_list.set(None);
    }
    /// Take the `.one_stop()` list that claimed focus during this update pass.
    pub(crate) fn take_claimed_list_focus(&self) -> Option<u64> {
        self.context.claimed_focus_list.take()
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
    /// A right press at `at` in the window is on what is selected to be read, and nothing
    /// there has a menu of its own: the window's opens, which copies it
    pub(crate) fn open_reading_menu(&self, at: Point) {
        let asked = Asked::at_the_pointer(selecting::source(), at);
        self.context.queue(Queued::Declared(asked));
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
                self.context.queue(Queued::Application(opening));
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
            is_lowest: true,
            is_covered: false,
            context: self.context.clone(),
            publish: self.publish.clone(),
        }))
    }
}

fn flush<Message>(
    context: &Context,
    publish: &dyn Fn(Queued) -> Option<Message>,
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
    /// The next to be given what this one does not take is the root
    is_lowest: bool,
    /// Something is over this one, as it said when it was last asked: the toolkit asks
    /// before it hands on anything
    is_covered: bool,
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
        self.context.frames.observe(event);
        let has_keyboard = self.context.frames.presence().window_has_keyboard();
        let heard = (self.context.keys.borrow_mut()).over(event, !self.is_covered, has_keyboard);
        if heard == Heard::ByNoOne {
            shell.capture_event();
        }
        if !heard.is_for_menus() {
            let is_taken = shell.is_event_captured();
            let mut keys = self.context.keys.borrow_mut();
            keys.has_been_over(event, is_taken, self.is_lowest);
            return;
        }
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
        let is_taken = shell.is_event_captured();
        let mut keys = self.context.keys.borrow_mut();
        keys.has_been_over(event, is_taken, self.is_lowest);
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
        let nested = self.inner.as_overlay_mut().overlay(layout, renderer);
        self.is_covered = nested.is_some();
        let nested = nested?;
        Some(overlay::Element::new(Box::new(Scoped {
            inner: nested,
            is_lowest: false,
            is_covered: false,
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
/// opening message. Give the content's button the same `id`, so that the focus
/// finds it when a key has closed the chain, and give `id` as the source of the
/// root's cards ([`ChainRequest::menu_panels`]).
pub fn trigger<'a, M: 'a, R: Clone + 'static>(
    id: impl Into<Id>,
    root: R,
    content: impl Into<Element<'a, Toggle>>,
) -> Element<'a, M> {
    let id = id.into();
    let opens = Rc::new(move |entry| {
        queue(Internal::Toggle {
            root: Root::Application(root.clone()),
            entry,
        });
    });
    let opener = Element::new(Opener {
        opens: OpenerOf::Root(opens),
        content: content.into(),
    });
    crate::popup::source(Owner::Window, id, opener, true, None)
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

// --- Triggers ---------------------------------------------------------------

/// How a menu opened by `event` is entered. Who clicks through assistive
/// technology works by keys
pub(crate) fn entry_of(event: &Event) -> Entry {
    match event {
        Event::Keyboard(_) => Entry::Keyboard,
        #[cfg(feature = "a11y")]
        Event::A11y(..) => Entry::Keyboard,
        _ => Entry::Pointer,
    }
}

/// What the [`Toggle`] of an [`Opener`]'s content opens, or closes
#[derive(Clone)]
enum OpenerOf {
    /// A root of the app's, whose opening this queues ([`trigger`])
    Root(Rc<dyn Fn(Entry)>),
    /// The menu of the nearest source round the control that has one
    /// ([`menu_control`]). The control asks for it by the identity that the
    /// tree keeps for its widget.
    Nearest(Ident),
}

impl OpenerOf {
    fn toggle(&self, entry: Entry) {
        match self {
            Self::Root(opens) => opens(entry),
            Self::Nearest(control) => declared::ask(control.get(), entry),
        }
    }
}

/// A control that opens a menu. What its content publishes as a [`Toggle`],
/// also from over itself, goes no further, and is turned into what it opens.
///
/// One that asks for the nearest menu puts itself in the window's registry,
/// where it meets the source that answers it. That happens as the window is
/// traversed, which is when both are known with their places in the window,
/// also inside a scroller. It then tells its button too whether the menu is
/// open, as a trigger's source does ([`Told`]).
struct Opener<'a> {
    opens: OpenerOf,
    content: Element<'a, Toggle>,
}

impl<'a, M> Widget<M, Theme, Renderer> for Opener<'a> {
    forward_widget!(M, Theme, Renderer; children, size, layout, draw, operate, mouse_interaction, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        match &self.opens {
            OpenerOf::Root(_) => tree::Tag::stateless(),
            OpenerOf::Nearest(_) => tree::Tag::of::<Id>(),
        }
    }
    fn state(&self) -> tree::State {
        match &self.opens {
            OpenerOf::Root(_) => tree::State::None,
            OpenerOf::Nearest(control) => tree::State::new(control.get()),
        }
    }
    fn diff(&mut self, tree: &mut Tree) {
        if let OpenerOf::Nearest(control) = &self.opens {
            control.set(tree.state.downcast_ref::<Id>().clone());
        }
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }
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
            self.opens.toggle(entry_of(event));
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
        if let OpenerOf::Nearest(control) = &self.opens
            && let Some(context) = window()
        {
            let id = control.get();
            let mut told = Told {
                open: context.anchors.is_open(&id),
                focus: None,
            };
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                &mut told,
            );
            context.anchors.record_control(
                &id,
                layout.bounds() + translation,
                viewport,
                told.focus,
            );
        }
        let inner = self.content.as_widget_mut().overlay_in(
            &mut tree.children,
            layout,
            renderer,
            viewport,
            translation,
        )?;
        Some(overlay::Element::new(Box::new(Intercepted {
            inner,
            opens: self.opens.clone(),
        })))
    }
}

/// What an [`Opener`]'s content shows over itself (its information, say),
/// whose toggles are the control's too
struct Intercepted<'b> {
    inner: overlay::Element<'b, Toggle, Theme, Renderer>,
    opens: OpenerOf,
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
            self.opens.toggle(entry_of(event));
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
            opens: self.opens.clone(),
        })))
    }
    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

/// Everything in `content` that publishes a [`Toggle`] asks for a menu: that
/// of the nearest source round it which has one to open ([`context_menu`],
/// [`menu_button`]), whatever lies between them. The press opens it, or
/// closes it when it is the one open. A source whose menu is empty, or in
/// another message type than the window takes, is passed over, and where none
/// is left the press opens nothing.
///
/// So a row that has a right-click menu needs no second menu for its ⋮ button:
/// the button is a `menu_control` in the row, and opens the row's menu at the
/// button. The control has the focus once a key has closed the menu; closed in
/// any other way, it goes back to what had it as the menu opened.
pub fn menu_control<'a, M: 'a>(content: impl Into<Element<'a, Toggle>>) -> Element<'a, M> {
    Element::new(Opener {
        opens: OpenerOf::Nearest(Ident::new(Id::unique())),
        content: content.into(),
    })
}

#[path = "window_declared.rs"]
mod declared;
pub(crate) use declared::{AnswersTo, declare};
use declared::{Asked, Opened};
pub use declared::{
    Declared, Invocation, MenuMistake, context_menu, context_root, first_menu, menu_button,
};

#[cfg(test)]
#[path = "window_fixture.rs"]
pub(crate) mod fixture;

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "window_layer_tests.rs"]
mod layer_tests;

#[cfg(test)]
#[path = "window_declared_tests.rs"]
mod declared_tests;

#[cfg(test)]
#[path = "opener_tests.rs"]
mod opener_tests;
