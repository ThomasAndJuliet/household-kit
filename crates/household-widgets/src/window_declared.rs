// SPDX-License-Identifier: GPL-3.0-only

//! Menus that a source in the window declares, and the sources whose menu
//! the app provides.
//!
//! A menu usually hangs from the thing it acts on: a row's right-click
//! menu, a ⋮ button's menu, a dropdown's list. Such a menu is declared
//! where the thing is drawn ([`context_menu`], [`menu_button`],
//! [`Dropdown`](crate::dropdown::Dropdown)): the source holds the whole
//! [`Menu`], and gives it to the window each time the view is laid out
//! ([`ViewMenus`]). A press on it asks the window to open it, and the window
//! builds the cards of the open menu from what its source gave it in the
//! same view. So the menu always shows, and does, what its source declares
//! now, and the app has nothing to do for it but say, where it mounts the
//! window, how a declared message becomes one of the window's
//! ([`WindowUi::mount`](super::WindowUi::mount)).
//!
//! A press asks, and the nearest declaration answers. What asks does not know
//! what will answer: a right press anywhere on a source, or a menu key inside
//! it, and the press of a control
//! ([`menu_control`](super::menu_control)). Each source says which of them it
//! answers, and with that where its menu then stands ([`AnswersTo`]). One that
//! has no menu to open, now or for this window, is passed over, and what is
//! round it is asked.
//!
//! A source has an identity, and its open menu belongs to that identity: if
//! the row moves, its menu moves with it, and if the row goes, its menu
//! closes. See [`context_menu`] for what that asks of a caller.
//!
//! [`context_root`] is the other kind: a source whose target only the app
//! can tell, from its own state at the moment of the press. It opens a root
//! of the app's, whose cards the app provides.

use super::{
    Context, Entry, Internal, MenuPlace, Queued, Root, SourceRegion, Toggle, current, queue, window,
};
use crate::focus::FocusProbe;
use crate::forward::InChild;
use crate::menu::Menu;
use crate::popup::Answer;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};
use std::any::{Any, TypeId, type_name};
use std::rc::{Rc, Weak};

/// Where on its source a right-click menu was asked for, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Invocation {
    /// The pointer's point, or the control focused when a key asked
    pub region: SourceRegion,
    pub entry: Entry,
}

/// The menu open now that a source declares
#[derive(Clone, Copy, Debug)]
pub struct Declared<'w> {
    pub(super) opened: &'w Opened,
    pub(super) entry: Entry,
}

impl<'w> Declared<'w> {
    /// The source, whose identity is that of what the menu acts on: a
    /// row's, a card's
    pub fn source(&self) -> &'w Id {
        &self.opened.source
    }
    pub fn entry(&self) -> Entry {
        self.entry
    }
}

/// Which source's menu a chain is, and where its root card opened
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Opened {
    pub(super) source: Id,
    pub(super) place: MenuPlace,
    /// The control that asked for it, where one did: the menu stays at it,
    /// and gives the focus back to it
    pub(super) control: Option<Id>,
}

/// What a source answers with its menu. Where the menu then stands follows
/// from that ([`Self::place`]).
#[derive(Clone, Copy, Debug)]
pub(crate) enum AnswersTo {
    /// A right press on it, a menu key inside it, and the press of any control
    /// in it ([`menu_control`](super::menu_control)): it is the thing the menu
    /// acts on. The menu stands where it was asked for, at the pointer or at
    /// the control.
    EveryPress,
    /// The press of its control alone: the source is a button. The menu
    /// stands below the source, or above it.
    ItsControl,
    /// The same, of a dropdown: the menu is a list of choices, of which
    /// `selected` is the present one.
    ItsDropdown { selected: Option<usize> },
}

impl AnswersTo {
    /// Where the menu stands for a control, or None where that is at the
    /// control
    fn place(self) -> Option<MenuPlace> {
        match self {
            Self::EveryPress => None,
            Self::ItsControl => Some(MenuPlace::BelowOrAbove),
            Self::ItsDropdown { selected } => Some(MenuPlace::Choices { selected }),
        }
    }
    /// Whether a right press on the source, or a menu key in it, is for the
    /// menu
    fn right_press(self) -> bool {
        matches!(self, Self::EveryPress)
    }
}

/// `menu` as the window opens it, or None where there is none to open: while
/// it is empty, and where its messages are of a type the window does not take
pub(super) fn opens_in<'m, M: 'static>(
    menu: &'m Rc<Menu<M>>,
    context: &Context,
) -> Option<&'m Rc<Menu<M>>> {
    (!menu.is_empty() && context.takes::<M>()).then_some(menu)
}

/// The menus of one view: what each of its sources has declared.
///
/// A source declares when it is laid out, and nowhere else. The window builds
/// the open menu's cards once what holds its source has been laid out, be it
/// the view or a pop-up over it (`popup::OpenChain`), and whether the toolkit
/// has made the source's widget anew, brought it up to date or kept it as it
/// was. And a layout that only measures
/// ([`crate::layout::is_speculative`]) can be told apart, and declares
/// nothing. All that the window wants of a declared menu is found here: what
/// the open one holds ([`Context::open_menu`]), and what is wrong with any
/// ([`Context::menu_mistakes`]). The next view begins with none.
#[derive(Default)]
pub(super) struct ViewMenus {
    /// The message type of the menus that the window opens, as the mount was
    /// told
    takes: Option<MessageType>,
    /// In the order in which they were last laid out
    sources: Vec<SourceMenu>,
}

/// What one source declared
struct SourceMenu {
    source: Id,
    /// The widget, for as long as it exists
    widget: Weak<WidgetIdentity>,
    messages: MessageType,
    /// A [`Menu`] in the type `messages`
    menu: Rc<dyn Any>,
}

/// What the tree keeps of a [`Declarer`], and so what tells one source from
/// another of the same identity: it is this one widget's for as long as the
/// widget exists.
#[derive(Default)]
pub(super) struct WidgetIdentity;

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

/// A mistake in a menu that a view declares
/// ([`WindowUi::menu_mistakes`](super::WindowUi::menu_mistakes))
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuMistake {
    /// The menu's messages are of another type than those the window takes
    /// ([`WindowUi::mount`](super::WindowUi::mount)), so the window cannot
    /// open it.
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

impl Context {
    /// A view is about to be shown, whose menus are declared in the type
    /// `V`. What the view before it declared is dropped once the borrow is
    /// over: it holds an app's values, and what their `Drop` does may come
    /// back here.
    pub(super) fn view_begins<V: 'static>(&self) {
        let before = self.menus.replace(ViewMenus {
            takes: Some(MessageType::of::<V>()),
            sources: Vec::new(),
        });
        drop(before);
    }
    /// The source `source` has been laid out in the view, as the widget
    /// `widget`, and declares this, in place of what the same widget declared
    /// before in this view. What widgets that are gone declared is dropped
    /// too, all as in [`Self::view_begins`].
    ///
    /// Each source looks through those before it. For 300 sources that is
    /// 0.05 ms in all as a view is laid out, and 0.13 ms as it is laid out
    /// again.
    pub(super) fn declare<M: 'static>(
        &self,
        source: &Id,
        widget: &Rc<WidgetIdentity>,
        menu: &Rc<Menu<M>>,
    ) {
        let declared = SourceMenu {
            source: source.clone(),
            widget: Rc::downgrade(widget),
            messages: MessageType::of::<M>(),
            menu: menu.clone(),
        };
        let before: Vec<_> = {
            let sources = &mut self.menus.borrow_mut().sources;
            let replaced = |earlier: &mut SourceMenu| {
                earlier.widget.strong_count() == 0 || earlier.widget.ptr_eq(&declared.widget)
            };
            let before = sources.extract_if(.., replaced).collect();
            sources.push(declared);
            before
        };
        drop(before);
    }
    /// The menu that `source` declares in this view, if there is one to
    /// open ([`opens_in`]) and it is in the type `V`: that of the last to
    /// have been laid out, where two widgets are the source
    pub(super) fn open_menu<V: 'static>(&self, source: &Id) -> Option<Rc<Menu<V>>> {
        let menu = {
            let menus = self.menus.borrow();
            let mut latest = menus.sources.iter().rev();
            let declared = latest.find(|declared| declared.source == *source)?;
            declared.menu.clone()
        };
        opens_in(&menu.downcast().ok()?, self).cloned()
    }
    /// Whether the window opens menus whose messages are `M`
    fn takes<M: 'static>(&self) -> bool {
        self.menus.borrow().takes == Some(MessageType::of::<M>())
    }
    /// What is wrong in the menus declared in this view, in the order of
    /// their sources.
    ///
    /// Two widgets share an identity only while both exist, and that is
    /// judged here, when it is asked, and not when the second one declares:
    /// a view laid out again can lay out a part's new form before it drops
    /// the old one, and the source in it is then two widgets for a moment.
    pub(super) fn menu_mistakes(&self) -> Vec<MenuMistake> {
        let menus = self.menus.borrow();
        let mut mistakes = Vec::new();
        let mut found = |mistake| {
            if !mistakes.contains(&mistake) {
                mistakes.push(mistake);
            }
        };
        for (at, declared) in menus.sources.iter().enumerate() {
            let source = &declared.source;
            if let Some(taken) = menus.takes
                && taken != declared.messages
            {
                found(MenuMistake::ForeignMessages {
                    source: source.clone(),
                    declared: declared.messages.name,
                    taken: taken.name,
                });
            }
            let exists = |declared: &SourceMenu| declared.widget.strong_count() > 0;
            let mut others = menus.sources.iter().skip(at + 1);
            if exists(declared) && others.any(|other| other.source == *source && exists(other)) {
                found(MenuMistake::SharedIdentity {
                    source: source.clone(),
                });
            }
        }
        mistakes
    }
}

/// A source asked for its menu: what the window opens
pub(super) struct Asked {
    opened: Opened,
    entry: Entry,
    /// Asked by its control, which closes the menu it has open
    toggle: bool,
}

impl Asked {
    /// The menu of `source`, where the pointer is at `at` in it
    pub(super) fn at_the_pointer(source: Id, at: Point) -> Self {
        Self {
            opened: Opened {
                source,
                place: MenuPlace::At(SourceRegion::Pointer(at)),
                control: None,
            },
            entry: Entry::Pointer,
            toggle: false,
        }
    }

    /// What it asks, as an action of a window whose own roots are `R`
    pub(super) fn into_action<R>(self) -> Internal<R> {
        let (root, entry) = (Root::Declared(self.opened), self.entry);
        if self.toggle {
            Internal::Toggle { root, entry }
        } else {
            Internal::Open { root, entry }
        }
    }
}

/// The control `control` asks for a menu: what answers it now
/// ([`Anchors::record_control`](crate::popup::Anchors::record_control)) opens
/// its own. Nothing, where nothing does.
pub(super) fn ask(control: Id, entry: Entry) {
    let Some(context) = window() else {
        return;
    };
    if let Some(answered) = context.anchors.control(&control) {
        context.queue(Queued::Declared(Asked {
            opened: Opened {
                source: answered.source,
                place: answered.place,
                control: Some(control),
            },
            entry,
            toggle: true,
        }));
    }
}

/// The right-click menu of `content`: a press of the right button on it
/// that nothing inside took, or the Menu key or Shift+F10 while a control
/// inside it has the focus, opens `menu` in the window's one chain, at the
/// pointer or at the focused control. So does the press of a control in it
/// that asks for a menu ([`menu_control`](super::menu_control)), at that
/// control: a row's ⋮ button opens the row's one menu. An empty menu is no
/// menu: the press is left to what is round `content`.
///
/// `source` is the identity of the thing the menu acts on, and must be made
/// from the thing itself: a row's key, a file's path, a message's number in
/// its conversation. It must be the same each time the view is built, and no
/// other source in the window may declare a menu under it: two that do are
/// reported ([`MenuMistake::SharedIdentity`]). The window's pop-ups count too:
/// a thing shown both in the view and in a dialog over it is two sources, and
/// under one identity a menu asked for on either would hang from the one in
/// the dialog. An open menu stays with its
/// source, whatever it then declares. So an identity made from a *place* (the
/// third row) is wrong: when a row above goes, the open menu passes to the
/// next row, and acts on it. One made afresh for each view (`Id::unique()`)
/// is wrong too: the menu closes at the next view.
pub fn context_menu<'a, M: 'static>(
    source: impl Into<Id>,
    menu: Menu<M>,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    declare(
        source.into(),
        Rc::new(menu),
        AnswersTo::EveryPress,
        content.into(),
    )
}

/// A button whose press opens `menu` in the window's one chain, below it,
/// or closes it when it is the one open (a ⋮ or ▾ menu). Its content
/// publishes [`Toggle`] where it would publish its press. An empty menu is
/// no menu: the press is for the menu of what is round the button, if that
/// has one. `source` is as for [`context_menu`]: the identity of what the
/// menu acts on.
///
/// It is a [`menu_control`](super::menu_control) that is a source of its own.
/// Where the menu is that of the thing the button is in, which has it on a
/// right press too, the thing has the menu ([`context_menu`]) and the button
/// is a `menu_control` alone.
pub fn menu_button<'a, M: 'static>(
    source: impl Into<Id>,
    menu: Menu<M>,
    content: impl Into<Element<'a, Toggle>>,
) -> Element<'a, M> {
    declare(
        source.into(),
        Rc::new(menu),
        AnswersTo::ItsControl,
        super::menu_control(content),
    )
}

/// `content` as the source `source`, which declares `menu` and answers with
/// it what `answers` says
pub(crate) fn declare<'a, M: 'static>(
    source: Id,
    menu: Rc<Menu<M>>,
    answers: AnswersTo,
    content: Element<'a, M>,
) -> Element<'a, M> {
    Element::new(Declarer {
        source,
        menu,
        answers,
        content,
    })
}

/// `content` as the source `source` of a context menu the app provides: a
/// right press nothing inside took, or the Menu key or Shift+F10 while a
/// control inside has the focus, opens `root` of that [`Invocation`] (the
/// pointer's point, the focused control), if it gives one. For a source
/// whose target the app knows only from its own state at that moment (the
/// tab under the pointer in a tab bar): the root captures it, and the
/// menu keeps to it whatever the state becomes.
pub fn context_root<'a, M: 'a, R: Clone + 'static>(
    source: impl Into<Id>,
    root: impl Fn(Invocation) -> Option<R> + 'a,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    Element::new(Rooted {
        source: source.into(),
        root: Box::new(root),
        content: content.into(),
    })
}

/// Declare `root` the window's first top menu, the one F10 opens, unless a
/// menu bar traversed before has: the first title of a
/// [`MenuBar`](crate::menu_bar::MenuBar) is, and so must be the three-bar
/// button that takes the titles' place.
pub fn first_menu<'a, M: 'a, R: Clone + 'static>(
    root: R,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    Element::new(FirstMenu {
        opener: Rc::new(move || {
            Box::new(Internal::Toggle {
                root: Root::Application(root.clone()),
                entry: Entry::Keyboard,
            }) as Box<dyn Any>
        }),
        content: content.into(),
    })
}

/// The widget of a source that declares its menu
struct Declarer<'a, M> {
    source: Id,
    menu: Rc<Menu<M>>,
    answers: AnswersTo,
    content: Element<'a, M>,
}

/// Where a right press or a menu key on `layout` asks for a context menu,
/// once what lies inside (`inner`, whose tree is the first of `children`) had
/// first refusal; None for any other event
fn context_invocation<M>(
    inner: &mut Element<'_, M>,
    children: &mut [Tree],
    event: &Event,
    layout: Layout<'_>,
    cursor: mouse::Cursor,
    renderer: &Renderer,
) -> Option<Invocation> {
    let bounds = layout.bounds();
    match event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
            cursor.position_over(bounds).map(|at| Invocation {
                region: SourceRegion::Pointer(Point::new(at.x - bounds.x, at.y - bounds.y)),
                entry: Entry::Pointer,
            })
        }
        _ if asks_for_menu(event) => {
            let mut probe = FocusProbe::default();
            inner
                .as_widget_mut()
                .operate_in(children, layout, renderer, &mut probe);
            probe.focused_bounds().map(|focused| Invocation {
                region: SourceRegion::Control(Rectangle {
                    x: focused.x - bounds.x,
                    y: focused.y - bounds.y,
                    ..focused
                }),
                entry: Entry::Keyboard,
            })
        }
        _ => None,
    }
}

struct Rooted<'a, M, R> {
    source: Id,
    root: Box<dyn Fn(Invocation) -> Option<R> + 'a>,
    content: Element<'a, M>,
}

impl<M, R: Clone + 'static> Widget<M, Theme, Renderer> for Rooted<'_, M, R> {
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
        if shell.is_event_captured() && !super::take_right_press_claim() {
            return;
        }
        let Some(invocation) = context_invocation(
            &mut self.content,
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
        ) else {
            return;
        };
        if let Some(root) = (self.root)(invocation) {
            queue(Internal::Open {
                root: Root::Application(root),
                entry: invocation.entry,
            });
            shell.capture_event();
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
        if let Some(context) = window() {
            let bounds = layout.bounds() + translation;
            context
                .anchors
                .record_menu(&self.source, bounds, viewport, true);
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

/// The Menu key, or Shift+F10
fn asks_for_menu(event: &Event) -> bool {
    use keyboard::key::Named;
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return false;
    };
    match key {
        keyboard::Key::Named(Named::ContextMenu) => modifiers.is_empty(),
        keyboard::Key::Named(Named::F10) => *modifiers == keyboard::Modifiers::SHIFT,
        _ => false,
    }
}

impl<M: 'static> Widget<M, Theme, Renderer> for Declarer<'_, M> {
    forward_widget!(M, Theme, Renderer; children, diff, size, draw, operate, mouse_interaction, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Rc<WidgetIdentity>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Rc::<WidgetIdentity>::default())
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        if !crate::layout::is_speculative()
            && let Some(context) = window()
        {
            let widget = tree.state.downcast_ref::<Rc<WidgetIdentity>>();
            context.declare(&self.source, widget, &self.menu);
        }
        self.content
            .as_widget_mut()
            .layout_in(&mut tree.children, renderer, limits)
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
        // Where there is no menu to open, a press, and a claim on it, are for
        // the menu round this one
        let Some(context) = window().filter(|context| {
            self.answers.right_press() && opens_in(&self.menu, context).is_some()
        }) else {
            return;
        };
        // What lies inside has first refusal: a row's own menu, a text
        // box's, an editor's keys; but a press a target inside claimed is
        // this menu's
        if shell.is_event_captured() && !super::take_right_press_claim() {
            return;
        }
        let invocation = context_invocation(
            &mut self.content,
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
        );
        if let Some(Invocation { region, entry }) = invocation {
            context.queue(Queued::Declared(Asked {
                opened: Opened {
                    source: self.source.clone(),
                    place: MenuPlace::At(region),
                    control: None,
                },
                entry,
                toggle: false,
            }));
            shell.capture_event();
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
        // A source with no menu to open is one of the window's still, but no
        // press on it is for a menu of its own
        let answering = window().and_then(|context| {
            let opens = opens_in(&self.menu, &context).is_some();
            let bounds = layout.bounds() + translation;
            let context_menu = opens && self.answers.right_press();
            context
                .anchors
                .record_menu(&self.source, bounds, viewport, context_menu);
            opens.then(|| {
                context.anchors.answer(Answer {
                    source: self.source.clone(),
                    bounds,
                    place: self.answers.place(),
                })
            })
        });
        let shown = self.content.as_widget_mut().overlay_in(
            &mut tree.children,
            layout,
            renderer,
            viewport,
            translation,
        );
        drop(answering);
        shown
    }
}

struct FirstMenu<'a, M> {
    opener: Rc<dyn Fn() -> Box<dyn Any>>,
    content: Element<'a, M>,
}

impl<M> Widget<M, Theme, Renderer> for FirstMenu<'_, M> {
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, draw, operate, update, mouse_interaction, drag_destinations, a11y_nodes);
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        // Only a bar the window shows declares it: a traversal reaches only
        // the form its layout chose
        if let Some(context) = current() {
            let mut first = context.first_menu.borrow_mut();
            if first.is_none() {
                *first = Some(self.opener.clone());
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
