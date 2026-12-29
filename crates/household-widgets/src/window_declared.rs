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
//! now, and the app has nothing to do for it but say, where it mounts the window, how a declared message
//! becomes one of the window's ([`WindowUi::mount`](super::WindowUi::mount)).
//!
//! A source has an identity, and its open menu belongs to that identity: if
//! the row moves, its menu moves with it, and if the row goes, its menu
//! closes. See [`context_menu`] for what that asks of a caller.
//!
//! [`context_root`] is the other kind: a source whose target only the app
//! can tell, from its own state at the moment of the press. It opens a root
//! of the app's, whose cards the app provides.

use super::{Context, Entry, Internal, Root, Toggle, current, queue};
use crate::forward::InChild;
use crate::menu::Menu;
use crate::popup::FocusProbe;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};
use std::any::{Any, TypeId, type_name};
use std::cell::Cell;
use std::rc::{Rc, Weak};

/// Where a menu was asked for, relative to its source's top-left corner,
/// and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Invocation {
    /// The pointer's point, or the control focused when a key asked; None
    /// for the whole source (a button's menu)
    pub region: Option<Rectangle>,
    pub entry: Entry,
}

/// The open menu of a source that declares it: which source, and where on
/// it the menu was asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    source: Id,
    invocation: Invocation,
}

impl Declared {
    /// The source, whose identity is that of what the menu acts on: a
    /// row's, a card's
    pub fn source(&self) -> &Id {
        &self.source
    }
    pub fn invocation(&self) -> Invocation {
        self.invocation
    }
}

/// What a source declares to its window: a menu, and what its rows are.
pub(crate) struct Declaration<M> {
    pub(crate) menu: Menu<M>,
    pub(crate) rows: Rows,
}

impl<M: 'static> Declaration<M> {
    /// Whether there is a menu here for the window to open: not while the
    /// menu is empty, nor where its messages are of a type the window does
    /// not take
    pub(super) fn opens_in(&self, context: &Context) -> bool {
        !self.menu.is_empty() && context.takes::<M>()
    }
}

/// What the rows of a declared menu are
pub(crate) enum Rows {
    /// Actions, as in a right-click menu or a button's
    Actions,
    /// The choices of a dropdown
    Choices {
        /// The chosen row, which the keyboard's target starts on
        selected: Option<usize>,
    },
}

/// The menus of one view: what each of its sources has declared.
///
/// A source declares when it is laid out, and nowhere else. Each widget that
/// a view shows is laid out before the window builds the open menu's cards,
/// whether the toolkit has made the widget anew, brought it up to date or
/// kept it as it was. And a layout that only measures
/// ([`crate::layout::is_speculative`]) can be told apart, and declares
/// nothing. All that the window wants of a declared menu is found here: what
/// the open one holds ([`Context::declaration`]), and what is wrong with any
/// ([`Context::menu_mistakes`]). The next view begins with none.
#[derive(Default)]
pub(super) struct ViewMenus {
    /// The message type of the menus that the window opens, as the mount was
    /// told
    takes: Option<MessageType>,
    /// In the order in which they were first laid out
    sources: Vec<SourceMenu>,
}

/// What one source declared
struct SourceMenu {
    source: Id,
    /// The widget, for as long as it exists
    widget: Weak<Shown>,
    messages: MessageType,
    /// A [`Declaration`] in the type `messages`
    declaration: Rc<dyn Any>,
}

/// What the tree keeps of a [`Declarer`], and so what tells one source from
/// another of the same identity: it is this one widget's for as long as the
/// widget exists.
#[derive(Default)]
pub(super) struct Shown {
    /// The widget's place among [`ViewMenus::sources`], if it has declared in
    /// this view: a widget laid out again takes its own place again
    place: Cell<usize>,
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
    /// `widget`, and declares this. In place of what the same widget
    /// declared before in this view, which is dropped as in
    /// [`Self::view_begins`].
    pub(super) fn declare<M: 'static>(
        &self,
        source: &Id,
        widget: &Rc<Shown>,
        declaration: &Rc<Declaration<M>>,
    ) {
        let declared = SourceMenu {
            source: source.clone(),
            widget: Rc::downgrade(widget),
            messages: MessageType::of::<M>(),
            declaration: declaration.clone(),
        };
        let before = {
            let sources = &mut self.menus.borrow_mut().sources;
            let own = sources
                .get_mut(widget.place.get())
                .filter(|earlier| earlier.widget.ptr_eq(&declared.widget));
            match own {
                Some(earlier) => Some(std::mem::replace(earlier, declared)),
                None => {
                    widget.place.set(sources.len());
                    sources.push(declared);
                    None
                }
            }
        };
        drop(before);
    }
    /// What `source` declares in this view, where that is in the type `V`:
    /// the last to have been laid out, where two widgets are the source
    pub(super) fn declaration<V: 'static>(&self, source: &Id) -> Option<Rc<Declaration<V>>> {
        let declaration = {
            let menus = self.menus.borrow();
            let mut latest = menus.sources.iter().rev();
            let declared = latest.find(|declared| declared.source == *source)?;
            declared.declaration.clone()
        };
        declaration.downcast().ok()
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

/// A source asked for its menu: what the window opens, in no type of the
/// app's, so that a component that declares a menu names none.
pub(super) struct Asked {
    declared: Declared,
    /// Asked by its button, which closes the menu it has open
    toggle: bool,
}

impl Asked {
    /// What it asks, as an action of a window whose own roots are `R`
    pub(super) fn into_action<R>(self) -> Internal<R> {
        let entry = self.declared.invocation.entry;
        let root = Root::Declared(self.declared);
        if self.toggle {
            Internal::Toggle { root, entry }
        } else {
            Internal::Open { root, entry }
        }
    }
}

/// The right-click menu of `content`: a press of the right button on it
/// that nothing inside took, or the Menu key or Shift+F10 while a control
/// inside it has the focus, opens `menu` in the window's one chain, at the
/// pointer or at the focused control. An empty menu is no menu: the press
/// is left to what is round `content`.
///
/// `source` is the identity of the thing the menu acts on, and must be made
/// from the thing itself: a row's key, a file's path, a message's number in
/// its conversation. It must be the same each time the view is built, and no
/// other source in the window may declare a menu under it: two that do are
/// reported ([`MenuMistake::SharedIdentity`]). An open
/// menu stays with its source, whatever it then declares. So an identity made
/// from a *place* (the third row) is wrong: when a row above goes, the open
/// menu passes to the next row, and acts on it. One made afresh for each view
/// (`Id::unique()`) is wrong too: the menu closes at the next view.
pub fn context_menu<'a, M: 'static>(
    source: impl Into<Id>,
    menu: Menu<M>,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let source = source.into();
    let opens = !menu.is_empty();
    let content = crate::popup::declared_source(source.clone(), content.into(), false, opens);
    let declaration = Declaration {
        menu,
        rows: Rows::Actions,
    };
    Element::new(Declarer {
        source,
        declaration: Rc::new(declaration),
        context: true,
        content,
    })
}

/// A button whose press opens `menu` in the window's one chain, below it,
/// or closes it when it is the one open (a ⋮ or ▾ menu). Its content
/// publishes [`Toggle`] where it would publish its press. An empty menu is
/// no menu, and the press opens nothing. `source` is as for
/// [`context_menu`]: the identity of what the menu acts on. Give the
/// button's focusable control the same `source`, so that the focus returns
/// to it when the menu closes.
pub fn menu_button<'a, M: 'static>(
    source: impl Into<Id>,
    menu: Menu<M>,
    content: impl Into<Element<'a, Toggle>>,
) -> Element<'a, M> {
    let declaration = Declaration {
        menu,
        rows: Rows::Actions,
    };
    declaring_button(source.into(), declaration, content.into())
}

/// A control whose press opens what it declares: a button's menu, or a
/// dropdown's list
pub(crate) fn declaring_button<'a, M: 'static>(
    source: Id,
    declaration: Declaration<M>,
    content: Element<'a, Toggle>,
) -> Element<'a, M> {
    let declaration = Rc::new(declaration);
    let opens = !declaration.menu.is_empty();
    let on_toggle = {
        let (source, declaration) = (source.clone(), declaration.clone());
        Rc::new(move |entry| {
            let invocation = Invocation {
                region: None,
                entry,
            };
            ask(&source, &declaration, invocation, true);
        })
    };
    let opener = Element::new(super::Opener { on_toggle, content });
    let content = crate::popup::declared_source(source.clone(), opener, opens, false);
    Element::new(Declarer {
        source,
        declaration,
        context: false,
        content,
    })
}

/// Ask the window for the menu `source` declares, if it declares one.
fn ask<M: 'static>(
    source: &Id,
    declaration: &Rc<Declaration<M>>,
    invocation: Invocation,
    toggle: bool,
) {
    let Some(context) = current() else {
        debug_assert!(false, "a declared menu outside any window root");
        return;
    };
    if !declaration.opens_in(&context) {
        return;
    }
    context.queue.borrow_mut().push(Box::new(Asked {
        declared: Declared {
            source: source.clone(),
            invocation,
        },
        toggle,
    }));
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
        root: Box::new(root),
        content: crate::popup::declared_source(source.into(), content.into(), false, true),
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
    declaration: Rc<Declaration<M>>,
    /// A right-click menu, rather than a button's
    context: bool,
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
                region: Some(Rectangle::new(
                    cosmic::iced::Point::new(at.x - bounds.x, at.y - bounds.y),
                    Size::new(1.0, 1.0),
                )),
                entry: Entry::Pointer,
            })
        }
        _ if asks_for_menu(event) => {
            let mut probe = FocusProbe::default();
            inner
                .as_widget_mut()
                .operate_in(children, layout, renderer, &mut probe);
            probe.focused_bounds().map(|focused| Invocation {
                region: Some(Rectangle {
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
    root: Box<dyn Fn(Invocation) -> Option<R> + 'a>,
    content: Element<'a, M>,
}

impl<M, R: Clone + 'static> Widget<M, Theme, Renderer> for Rooted<'_, M, R> {
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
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
    forward_widget!(M, Theme, Renderer; children, diff, size, draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Rc<Shown>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Rc::<Shown>::default())
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        if !crate::layout::is_speculative()
            && let Some(context) = current()
        {
            let widget = tree.state.downcast_ref::<Rc<Shown>>();
            context.declare(&self.source, widget, &self.declaration);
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
        // Where this declares no menu, a press, and a claim on it, are for
        // the menu round this one
        let opens = current().is_some_and(|context| self.declaration.opens_in(&context));
        if !self.context || !opens {
            return;
        }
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
        if let Some(invocation) = invocation {
            ask(&self.source, &self.declaration, invocation, false);
            shell.capture_event();
        }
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
