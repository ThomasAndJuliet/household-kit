// SPDX-License-Identifier: GPL-3.0-only

//! Declared roots: menus whose content the declaring widget holds (a row's
//! right-click menu, a ⋮ button's menu) rather than the app building it
//! from its state. The declaring widget is the root's source; while its
//! root is open it gives the window its declaration on every traversal, and
//! the app's panel provider builds the panels from what it last gave
//! ([`ChainRequest::declaration`](super::ChainRequest::declaration)).

use super::{Context, Entry, Internal, Slot, Toggle, current, queue};
use crate::forward::InChild;
use crate::popup::{FocusProbe, Ident};
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};
use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;

/// Where a declared menu was asked for, relative to its source's top-left
/// corner, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Invocation {
    /// The pointer's point, or the control focused when a key asked; None
    /// for the whole source (a button's menu)
    pub region: Option<Rectangle>,
    pub entry: Entry,
}

/// A declared root: the source that declares its menu, and where that menu
/// was asked for. An app's root type takes it in through `From`, so that
/// one of its roots is "the menu this source declares".
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub(super) source: Id,
    pub(super) invocation: Invocation,
}

impl Declared {
    /// The source, whose identity is its target's: a row's, a card's
    pub fn source(&self) -> &Id {
        &self.source
    }
    pub fn invocation(&self) -> Invocation {
        self.invocation
    }
}

/// What a declaring widget gives the window: the app's own menu data, with
/// what identifies it.
pub trait Declaration: 'static {
    /// What the menu acts on. A source without a key of its own keeps its
    /// place in the widget tree; a different target in that place is
    /// another menu, so the one open closes rather than act on it.
    fn target(&self) -> u64;
    /// What it shows and does now: a change while it is open shows at once.
    fn revision(&self) -> u64;
}

/// Store the declaration of `source`, whose root is opening now
pub(super) fn declare(
    context: &Context,
    source: &Id,
    declaration: Rc<dyn Any>,
    target: u64,
    revision: u64,
) {
    context.redeclare(|_| {
        Some(Slot {
            open: Some(source.clone()),
            payload: Some(declaration),
            target: Some(target),
            revision: Some(revision),
            served: None,
            stale: false,
        })
    });
}

/// The right-click menu of `content`: a press of the right button on it
/// that nothing inside took, or the Menu key or Shift+F10 while a control
/// inside it has the focus, opens the window's chain for `declaration`. The
/// menu opens at the pointer, or at the focused control from the keyboard.
///
/// `source` is the menu's identity in the window, made from its target's
/// (a row's key); None keeps its place in the widget tree as its identity,
/// checked against the declaration's [`Declaration::target`].
pub fn context_menu<'a, M: 'a, R, T>(
    source: Option<Id>,
    declaration: T,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M>
where
    R: From<Declared> + Clone + 'static,
    T: Declaration,
{
    let ident = Ident::new(source.clone().unwrap_or_else(Id::unique));
    let inner = crate::popup::declared_source(ident.clone(), content.into(), false, true);
    Element::new(Declarer::<M, R, T> {
        ident,
        explicit: source,
        declaration: Rc::new(declaration),
        context: true,
        content: inner,
        root: PhantomData,
    })
}

/// A button whose press opens the window's chain for `declaration`, below
/// it, or closes it when it is the one open (a ⋮ or ▾ menu). Its content
/// publishes [`Toggle`] where it would publish its press. `source` as for
/// [`context_menu`].
pub fn menu_button<'a, M: 'a, R, T>(
    source: Option<Id>,
    declaration: T,
    content: impl Into<Element<'a, Toggle>>,
) -> Element<'a, M>
where
    R: From<Declared> + Clone + 'static,
    T: Declaration,
{
    let ident = Ident::new(source.clone().unwrap_or_else(Id::unique));
    let declaration = Rc::new(declaration);
    let opening = {
        let (ident, declaration) = (ident.clone(), declaration.clone());
        Rc::new(move |entry: Entry| {
            let source = ident.get();
            if let Some(context) = current() {
                let payload: Rc<dyn Any> = declaration.clone();
                declare(
                    &context,
                    &source,
                    payload,
                    declaration.target(),
                    declaration.revision(),
                );
            }
            let declared = Declared {
                source,
                invocation: Invocation {
                    region: None,
                    entry,
                },
            };
            queue(Internal::Toggle {
                root: R::from(declared.clone()),
                entry,
                declared: Some(declared),
            });
        }) as Rc<dyn Fn(Entry)>
    };
    let opener = Element::new(super::Opener {
        on_toggle: opening,
        content: content.into(),
    });
    let inner = crate::popup::declared_source(ident.clone(), opener, true, false);
    Element::new(Declarer::<M, R, T> {
        ident,
        explicit: source,
        declaration,
        context: false,
        content: inner,
        root: PhantomData,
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
    let ident = Ident::new(source.into());
    let inner = crate::popup::declared_source(ident, content.into(), false, true);
    Element::new(Rooted {
        root: Box::new(root),
        content: inner,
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
                root: root.clone(),
                entry: Entry::Keyboard,
                declared: None,
            }) as Box<dyn Any>
        }),
        content: content.into(),
    })
}

struct State {
    id: Id,
}

struct Declarer<'a, M, R, T> {
    ident: Ident,
    explicit: Option<Id>,
    declaration: Rc<T>,
    /// A right-click menu, rather than a button's
    context: bool,
    content: Element<'a, M>,
    root: PhantomData<R>,
}

impl<M, R: From<Declared> + Clone + 'static, T: Declaration> Declarer<'_, M, R, T> {
    fn open(&self, invocation: Invocation) {
        let source = self.ident.get();
        if let Some(context) = current() {
            let payload: Rc<dyn Any> = self.declaration.clone();
            declare(
                &context,
                &source,
                payload,
                self.declaration.target(),
                self.declaration.revision(),
            );
        }
        let declared = Declared { source, invocation };
        queue(Internal::Open {
            root: R::from(declared.clone()),
            entry: invocation.entry,
            declared: Some(declared),
        });
    }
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
                root,
                entry: invocation.entry,
                declared: None,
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

impl<M, R: From<Declared> + Clone + 'static, T: Declaration> Widget<M, Theme, Renderer>
    for Declarer<'_, M, R, T>
{
    forward_widget!(M, Theme, Renderer; children, size, layout, draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            id: self.explicit.clone().unwrap_or_else(Id::unique),
        })
    }
    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if let Some(explicit) = &self.explicit {
            state.id = explicit.clone();
        }
        self.ident.set(state.id.clone());
        // What the declaration answers is the app's code, which may come back
        // to the window: it is asked with nothing borrowed, and only where the
        // open menu is this source's
        if let Some(context) = current()
            && context.has_open(&state.id)
        {
            let target = self.explicit.is_none().then(|| self.declaration.target());
            let revision = self.declaration.revision();
            context.redeclare(|slot| {
                // Asking may have closed the menu, or opened another
                if slot.open.as_ref() != Some(&state.id) {
                    return None;
                }
                if target.is_some() && slot.target != target {
                    // Another target in this place: the open menu's source
                    // is gone, and that menu closes
                    state.id = Id::unique();
                    self.ident.set(state.id.clone());
                    return None;
                }
                Some(Slot {
                    open: slot.open.clone(),
                    payload: Some(self.declaration.clone()),
                    target: slot.target,
                    revision: Some(revision),
                    served: slot.served,
                    stale: slot.stale || slot.served.is_some_and(|served| served != revision),
                })
            });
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
        // What lies inside has first refusal: a row's own menu, a text
        // box's, an editor's keys; but a press a target inside claimed is
        // this menu's
        if !self.context || (shell.is_event_captured() && !super::take_right_press_claim()) {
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
            self.open(invocation);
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
