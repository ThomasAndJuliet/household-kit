// SPDX-License-Identifier: GPL-3.0-only

//! A pop-up at a passage of what is read ([`PopUp`]): what it holds, how it is laid out
//! and where it stands.
//!
//! Which layer of the window it is, and who hears what, is the window's to see to
//! (`crate::window_layers`).
//!
//! # Where it stands
//!
//! It hangs from its passage as a menu does from what opened it, and by the same placing
//! ([`crate::layout::Attachment`]): under the last line that is seen, from where the first
//! begins, or over the first line where there is no room below. It is moved to the side
//! only as far as the window needs. Where it has no room as it is on either side, what it
//! holds scrolls, on the side with more room. Only where that is not room for one line does
//! it lie on the passage.
//!
//! **The place is worked out anew in each overlay pass** of the window, which comes before
//! each of its events and before each frame, and not by its layout, which comes only when
//! something has another size. So the pop-up goes with its text when that is scrolled.
//! The window looks where the passage is ([`find`](crate::reading::selecting::find)) and
//! sends that through the pop-up ([`Stands`]); the pop-up keeps its box ([`Stood`]), and is
//! drawn, pressed and told to assistive technology there, whatever box the window's layout
//! gives it.
//!
//! What it holds is rendered then too. So its widgets' state is kept in the pop-up's own
//! state, as a menu's panel keeps it (`crate::popup`), and not among the children of its
//! tree, where the runtime would look for it while the view is being built.

use super::{Extent, IntoPart, Part, scroller};
use crate::focus::{LeavesTheFocus, leaves_the_focus};
use crate::layout::{
    Alignment, AnchorCandidate, Attachment, Child, Level, RetainedGeometry, Stage,
    commit_attached_retaining, isolate_named_state,
};
use crate::popup_surface::{holding, shadow_padding};
use crate::reading::passage::Passage;
use crate::reading::selecting::Found;
use crate::window_layers::Layer;
use cosmic::iced::advanced::clipboard::DndDestinationRectangles;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use household_layout::Side;
use std::any::Any;
use std::hash::{DefaultHasher, Hash, Hasher};

/// A pop-up at a passage of what is read, which a window shows where its root is told of
/// one ([`Mount::pop_up`](crate::window::Mount::pop_up)).
///
/// [`offers`](Self::offers) is for something to press about a passage that was selected. It
/// takes no keys from the person: these stay where they are. It goes with its passage.
///
/// **It closes when the application shows none**, and never by itself. What it is
/// [`left`](PlacedPopUp::left) with is a message, which the application answers by a view
/// without it.
///
/// Its shape is that of what it holds ([`popup_surface::holding`](crate::popup_surface::holding)):
/// a button alone is the button, with a shadow.
///
/// ```
/// use household_widgets::view::{ActionButton, Passage, PopUp};
///
/// #[derive(Clone)]
/// enum Message {
///     Comment(Passage),
///     Left,
/// }
///
/// fn offer<'a>(selected: &Passage) -> PopUp<'a, Message> {
///     let comment = ActionButton::secondary("Comment", Message::Comment(selected.clone()));
///     PopUp::offers("comment", comment)
///         .at(selected)
///         .left(Message::Left)
/// }
/// ```
///
/// It says where it stands and what leaves it, and there is no other way to write one:
///
/// ```compile_fail,E0308
/// use household_widgets::view::{ActionButton, PopUp};
///
/// let offer: PopUp<'_, ()> = PopUp::offers("comment", ActionButton::secondary("Comment", ()));
/// ```
pub struct PopUp<'a, Message> {
    which: String,
    content: Part<'a, Message>,
    at: Passage,
    left: Message,
}

/// A [`PopUp`] that was not told yet where it stands
#[must_use]
pub struct UnplacedPopUp<'a, Message> {
    which: String,
    content: Part<'a, Message>,
}

/// A [`PopUp`] that was not told yet what it sends when it is left
#[must_use]
pub struct PlacedPopUp<'a, Message> {
    unplaced: UnplacedPopUp<'a, Message>,
    at: Passage,
}

impl<'a, Message: 'a> PopUp<'a, Message> {
    /// Something to press about a passage. `which` tells it from another that takes its
    /// place: that one starts afresh.
    ///
    /// It takes nothing from anybody: who is typing goes on typing, a press beside it goes
    /// on to what is there, and Tab comes to it after all that the view has. Escape leaves
    /// it, and so it does when its passage is not there any more.
    pub fn offers(
        which: impl Hash,
        content: impl IntoPart<'a, Message>,
    ) -> UnplacedPopUp<'a, Message> {
        let mut hash = DefaultHasher::new();
        which.hash(&mut hash);
        UnplacedPopUp {
            which: format!("offer-{:016x}", hash.finish()),
            content: content.into_part(),
        }
    }

    /// The layer of a window that this is
    pub(crate) fn layer(self) -> Layer<'a, Message> {
        let stage = |content: Child<'a, Message>| Stage::new(Level::Preferred, content);
        let scrolled = scroller(self.content.clone()).ranges_from(Extent::lines(1));
        let scrolled = Part::from(scrolled);
        let standing = Standing {
            name: Id::from(self.which.clone()),
            stages: [stage(holding(self.content)), stage(holding(scrolled))],
            content: nothing(),
            retained: RetainedGeometry::known_by(self.which),
        };
        Layer::pop_up(Element::new(standing), self.at, self.left)
    }
}

impl<'a, Message> UnplacedPopUp<'a, Message> {
    /// It stands at this passage: as [`on_passage`](crate::view::IntoPart::on_passage) told
    /// it, or as the application has kept it.
    pub fn at(self, passage: &Passage) -> PlacedPopUp<'a, Message> {
        PlacedPopUp {
            unplaced: self,
            at: passage.clone(),
        }
    }
}

impl<'a, Message> PlacedPopUp<'a, Message> {
    /// `message` is sent when the person leaves it. What becomes of it then is for the
    /// application to say.
    pub fn left(self, message: Message) -> PopUp<'a, Message> {
        let UnplacedPopUp { which, content } = self.unplaced;
        PopUp {
            which,
            content,
            at: self.at,
            left: message,
        }
    }
}

// --- Its place ------------------------------------------------------------------

/// Sent through a pop-up, it says where the passage is that this stands at
pub(crate) struct Stands {
    pub(crate) at: Found,
    /// The room there is for it
    pub(crate) window: Rectangle,
}

/// What a pop-up hands to every operation, to be told where it stands
#[derive(Default)]
struct Asks(Option<(Found, Rectangle)>);

leaves_the_focus!(Stands);
impl LeavesTheFocus for Stands {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(asks) = state.downcast_mut::<Asks>() {
            asks.0 = Some((self.at, self.window));
        }
    }
}

/// A pop-up, as its window keeps it from one view to the next
pub(crate) struct Stood {
    /// Which it is
    name: Id,
    /// The state of what it holds (the module's documentation)
    tree: Tree,
    /// What it holds, laid out where it stands
    node: layout::Node,
    is_seen: bool,
    gone: Gone,
}

/// Whether the passage has gone that a pop-up stands at
#[derive(Clone, Copy, PartialEq)]
enum Gone {
    No,
    Yes,
    /// The application knows it
    Told,
}

impl Stood {
    fn new(name: Id) -> Self {
        Self {
            name,
            tree: Tree::empty(),
            node: layout::Node::new(Size::ZERO),
            is_seen: false,
            gone: Gone::No,
        }
    }

    /// The pop-up that a layer of a window is which has this `tree`
    pub(crate) fn kept_in(tree: &Tree) -> Option<&Self> {
        (tree.tag == tree::Tag::of::<Self>()).then(|| tree.state.downcast_ref())
    }

    pub(crate) fn kept_in_mut(tree: &mut Tree) -> Option<&mut Self> {
        (tree.tag == tree::Tag::of::<Self>()).then(|| tree.state.downcast_mut())
    }

    /// It is drawn: what it stands at is in sight
    pub(crate) fn is_seen(&self) -> bool {
        self.is_seen
    }

    /// The pointer is on it, and not on its shadow
    pub(crate) fn is_under(&self, cursor: mouse::Cursor) -> bool {
        let room = shadow_padding();
        self.is_seen && cursor.is_over(self.node.bounds().shrink(room))
    }

    /// Whether what it stands at has gone and that was not asked yet
    pub(crate) fn has_gone(&mut self) -> bool {
        let gone = self.gone == Gone::Yes;
        if gone {
            self.gone = Gone::Told;
        }
        gone
    }
}

/// The pop-up as a widget, which stands where it was told last ([`Stands`])
struct Standing<'a, Message> {
    name: Id,
    /// What it holds, as it is and in a scroller
    stages: [Stage<'a, Message>; 2],
    /// The one of them that is shown
    content: Element<'a, Message>,
    retained: RetainedGeometry,
}

fn nothing<'a, Message: 'a>() -> Element<'a, Message> {
    widget::space().width(0).height(0).into()
}

impl<'a, Message: 'a> Standing<'a, Message> {
    fn stand(&mut self, stood: &mut Stood, at: Found, window: Rectangle, renderer: &Renderer) {
        let anchor = match at {
            Found::InSight(anchor) => Some(anchor),
            Found::OutOfSight | Found::Gone => None,
        };
        stood.gone = match (at, stood.gone) {
            (Found::Gone, Gone::No) => Gone::Yes,
            (Found::Gone, known) => known,
            _ => Gone::No,
        };
        // Out of sight it is laid out all the same: what it holds is there still
        let node = self.lay_out(stood, anchor.unwrap_or_default(), window, renderer);
        stood.is_seen = anchor.is_some() && node.is_some();
        stood.node = node.unwrap_or_default();
    }

    /// The first of these that there is room for (the module's documentation)
    fn lay_out(
        &mut self,
        stood: &mut Stood,
        anchor: Rectangle,
        window: Rectangle,
        renderer: &Renderer,
    ) -> Option<layout::Node> {
        let insets = shadow_padding();
        let hangs = |from: Rectangle, sides: &[Side]| {
            let sides = sides.iter();
            let sides = sides.map(|side| AnchorCandidate::new(*side, Alignment::StartBounded));
            let mut attachment = Attachment::new(from, sides.collect());
            attachment.surface_insets = insets;
            attachment
        };
        let (top, bottom) = (window.y, window.y + window.height);
        let below = bottom - anchor.y - anchor.height;
        let (roomier, other, edge) = match below >= anchor.y - top {
            true => (Side::Below, Side::Above, bottom - insets.bottom),
            false => (Side::Above, Side::Below, top + insets.top),
        };
        let at_the_edge = Rectangle {
            y: edge,
            height: 0.0,
            ..anchor
        };
        let [whole, _] = &self.stages;
        let whole = std::slice::from_ref(whole);
        let ways: [(&[Stage<'a, Message>], Attachment); 3] = [
            (whole, hangs(anchor, &[Side::Below, Side::Above])),
            (&self.stages, hangs(anchor, &[roomier])),
            (&self.stages, hangs(at_the_edge, &[other])),
        ];
        // What is kept under a name here is this pop-up's
        let _named = isolate_named_state();
        let placed = ways.into_iter().find_map(|(stages, attachment)| {
            let placed = commit_attached_retaining(
                stages,
                renderer,
                window,
                &attachment,
                &mut self.content,
                &mut stood.tree,
                &mut self.retained,
            );
            placed.ok()
        });
        placed.map(|(_, node)| node)
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for Standing<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Stood>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Stood::new(self.name.clone()))
    }

    fn diff(&mut self, tree: &mut Tree) {
        let stood = tree.state.downcast_mut::<Stood>();
        if stood.name != self.name {
            *stood = Stood::new(self.name.clone());
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    /// It has no box among what the window lays out
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::ZERO)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        _: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let stood = tree.state.downcast_mut::<Stood>();
        let mut asks = Asks::default();
        operation.custom(None, stood.node.bounds(), &mut asks);
        if let Some((at, window)) = asks.0 {
            return self.stand(stood, at, window, renderer);
        }
        let content = self.content.as_widget_mut();
        let layout = Layout::new(&stood.node);
        content.operate(&mut stood.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let stood = tree.state.downcast_mut::<Stood>();
        let cursor = match stood.is_seen {
            true => cursor,
            false => mouse::Cursor::Unavailable,
        };
        self.content.as_widget_mut().update(
            &mut stood.tree,
            event,
            Layout::new(&stood.node),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        _: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let stood = tree.state.downcast_ref::<Stood>();
        if stood.is_seen {
            let layout = Layout::new(&stood.node);
            let content = self.content.as_widget();
            content.draw(
                &stood.tree,
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        _: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let stood = tree.state.downcast_ref::<Stood>();
        if !stood.is_seen {
            return mouse::Interaction::None;
        }
        let layout = Layout::new(&stood.node);
        let content = self.content.as_widget();
        content.mouse_interaction(&stood.tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        _: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let Stood {
            tree,
            node,
            is_seen: true,
            ..
        } = tree.state.downcast_mut::<Stood>()
        else {
            return None;
        };
        let content = self.content.as_widget_mut();
        content.overlay(tree, Layout::new(node), renderer, viewport, translation)
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        _: Layout<'_>,
        renderer: &Renderer,
        destinations: &mut DndDestinationRectangles,
    ) {
        let stood = tree.state.downcast_ref::<Stood>();
        if stood.is_seen {
            let layout = Layout::new(&stood.node);
            let content = self.content.as_widget();
            content.drag_destinations(&stood.tree, layout, renderer, destinations);
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        _: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let stood = tree.state.downcast_ref::<Stood>();
        if !stood.is_seen {
            return A11yTree::default();
        }
        let layout = Layout::new(&stood.node);
        let bounds = layout.bounds().shrink(shadow_padding());
        let mut node = Node::new(Role::Group);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        let told = (self.content.as_widget()).a11y_nodes(layout, &stood.tree, cursor);
        A11yTree::node_with_child_tree(A11yNode::new(node, self.name.clone()), told)
    }
}

/// The box of the pop-up of a window, without its shadow, where there is one. `through`
/// runs an operation over the window. What a person meets of one is tested with what is
/// selected, which opens it (`view_pop_up_tests.rs`)
#[cfg(test)]
pub(crate) fn box_of(through: &mut dyn FnMut(&mut dyn Operation)) -> Option<Rectangle> {
    struct Box(Option<Rectangle>);
    leaves_the_focus!(Box);
    impl LeavesTheFocus for Box {
        fn custom(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
            if state.is::<Asks>() {
                self.0 = Some(bounds.shrink(shadow_padding()));
            }
        }
    }
    let mut found = Box(None);
    through(&mut found);
    found.0
}
