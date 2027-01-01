//! A widget that wraps one other: its hooks passed on to what it holds.
//!
//! A wrapper's content has its own tree, which `children` and `diff` keep as
//! the first child of the wrapper's tree. [`InChild`] is the one place that
//! finds it there: each of its methods is a hook of the content's, given the
//! wrapper's children in place of the content's tree. The child is always
//! taken by checked access, never by index: children without it were not
//! made for this wrapper, and a user application must never panic over that.
//! There the hook does nothing and gives its neutral answer: a layout of no
//! size, no interaction, no overlay, an empty tree of accessibility nodes.
//!
//! A hook the wrapper only passes on is named in `forward_widget!`; one it
//! adds something to is written by hand in its impl, and calls the same
//! method of [`InChild`] where it passes the hook on. The methods take the
//! children, not the whole tree, so that such a hook can hold its own state
//! (`tree.state`) while the content runs.

use cosmic::iced::advanced::clipboard::DndDestinationRectangles;
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer, Shell, Widget, layout, mouse, overlay, renderer,
};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};

/// A wrapped widget's hooks, called with its wrapper's `children`, the first
/// of which is this widget's tree
pub(crate) trait InChild<M, T, R: Renderer>: Widget<M, T, R> {
    fn layout_in(
        &mut self,
        children: &mut [Tree],
        renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        match children.first_mut() {
            Some(child) => self.layout(child, renderer, limits),
            None => layout::Node::new(Size::ZERO),
        }
    }

    fn operate_in(
        &mut self,
        children: &mut [Tree],
        layout: Layout<'_>,
        renderer: &R,
        operation: &mut dyn Operation,
    ) {
        if let Some(child) = children.first_mut() {
            self.operate(child, layout, renderer, operation);
        }
    }

    #[expect(clippy::too_many_arguments, reason = "the toolkit's own signature")]
    fn update_in(
        &mut self,
        children: &mut [Tree],
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(child) = children.first_mut() {
            self.update(
                child, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    #[expect(clippy::too_many_arguments, reason = "the toolkit's own signature")]
    fn draw_in(
        &self,
        children: &[Tree],
        renderer: &mut R,
        theme: &T,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(child) = children.first() {
            self.draw(child, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn mouse_interaction_in(
        &self,
        children: &[Tree],
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &R,
    ) -> mouse::Interaction {
        match children.first() {
            Some(child) => self.mouse_interaction(child, layout, cursor, viewport, renderer),
            None => mouse::Interaction::default(),
        }
    }

    fn overlay_in<'b>(
        &'b mut self,
        children: &'b mut [Tree],
        layout: Layout<'b>,
        renderer: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, T, R>> {
        self.overlay(
            children.first_mut()?,
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn drag_destinations_in(
        &self,
        children: &[Tree],
        layout: Layout<'_>,
        renderer: &R,
        destinations: &mut DndDestinationRectangles,
    ) {
        if let Some(child) = children.first() {
            self.drag_destinations(child, layout, renderer, destinations);
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes_in(
        &self,
        layout: Layout<'_>,
        children: &[Tree],
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        match children.first() {
            Some(child) => self.a11y_nodes(layout, child, cursor),
            None => iced_accessibility::A11yTree::default(),
        }
    }
}

impl<M, T, R: Renderer, W: Widget<M, T, R> + ?Sized> InChild<M, T, R> for W {}

/// `content` as it is, of which assistive technology is told nothing: what is
/// drawn beside something that says it
struct Untold<'a, M> {
    content: cosmic::Element<'a, M>,
}

/// [`Untold`]
pub(crate) fn untold<'a, M: 'a>(
    content: impl Into<cosmic::Element<'a, M>>,
) -> cosmic::Element<'a, M> {
    let content = content.into();
    cosmic::Element::new(Untold { content })
}

/// Marks every node in `tree` as [`Live::Off`](iced_accessibility::accesskit::Live::Off)
/// so that controls and text inside a live region (a toast, a status notice) do
/// not inherit the parent's live setting and get announced as news.
#[cfg(feature = "a11y")]
pub(crate) fn quiet_inside(tree: &mut iced_accessibility::A11yTree) {
    use iced_accessibility::accesskit::Live;
    for node in tree.root_mut() {
        node.node_mut().set_live(Live::Off);
    }
    for node in tree.children_mut() {
        node.node_mut().set_live(Live::Off);
    }
}

/// Wraps `content` in a `Role::List` node with `size_of_set` for assistive
/// technology (for non-virtualised lists such as [`view::PlanSteps`](crate::view::PlanSteps)).
pub(crate) fn told_list<'a, M: 'a>(
    size_of_set: usize,
    content: impl Into<cosmic::Element<'a, M>>,
) -> cosmic::Element<'a, M> {
    #[cfg(feature = "a11y")]
    {
        cosmic::Element::new(ToldList {
            id: cosmic::iced::advanced::widget::Id::unique(),
            size_of_set,
            content: content.into(),
        })
    }
    #[cfg(not(feature = "a11y"))]
    {
        let _ = size_of_set;
        content.into()
    }
}

/// Builds one `Role::ListItem` accessibility node with `bounds`, 0-based
/// `position_in_set`, and optional `label`, shared by [`told_list_item`] and
/// [`crate::layout::told::ToldAsAnItem`].
#[cfg(feature = "a11y")]
pub(crate) fn list_item_node(
    bounds: Rectangle,
    position_in_set: usize,
    label: Option<&str>,
) -> iced_accessibility::accesskit::Node {
    use iced_accessibility::accesskit::{Node, Rect, Role};
    let mut node = Node::new(Role::ListItem);
    node.set_bounds(Rect::new(
        f64::from(bounds.x),
        f64::from(bounds.y),
        f64::from(bounds.x + bounds.width),
        f64::from(bounds.y + bounds.height),
    ));
    node.set_position_in_set(position_in_set);
    if let Some(label) = label {
        node.set_label(label.to_owned());
    }
    node
}

/// Wraps `content` (whose inner text should be [`untold`]) in a `Role::ListItem`
/// node with 0-based `position_in_set` and `label` for assistive technology.
pub(crate) fn told_list_item<'a, M: 'a>(
    position_in_set: usize,
    label: String,
    content: impl Into<cosmic::Element<'a, M>>,
) -> cosmic::Element<'a, M> {
    #[cfg(feature = "a11y")]
    {
        cosmic::Element::new(ToldListItem {
            id: cosmic::iced::advanced::widget::Id::unique(),
            position_in_set,
            label,
            content: content.into(),
        })
    }
    #[cfg(not(feature = "a11y"))]
    {
        let _ = (position_in_set, label);
        content.into()
    }
}

#[cfg(feature = "a11y")]
struct ToldList<'a, M> {
    id: cosmic::iced::advanced::widget::Id,
    size_of_set: usize,
    content: cosmic::Element<'a, M>,
}

#[cfg(feature = "a11y")]
struct ToldListItem<'a, M> {
    id: cosmic::iced::advanced::widget::Id,
    position_in_set: usize,
    label: String,
    content: cosmic::Element<'a, M>,
}

/// Bring the first of a wrapper's `children` up to date with its `content`,
/// and make it anew where it is missing: this is where the hooks of
/// [`InChild`] get the tree they look for. For a wrapper that does more in
/// its `diff` than `forward_widget!`'s, which is iced's `diff_children`: that
/// one also makes the child anew where the tree there has a name that the
/// content does not, and drops any tree after the first
pub(crate) fn diff_in<'a, M, T, R: Renderer>(
    children: &mut Vec<Tree>,
    content: &mut (dyn Widget<M, T, R> + 'a),
) {
    if children.is_empty() {
        children.push(Tree::new(&*content));
    }
    if let Some(child) = children.first_mut() {
        child.diff(content);
    }
}

/// The hooks named, each passed on to `self.content` as it is
macro_rules! forward_widget {
    ($message:ty, $theme:ty, $renderer:ty; $($hook:ident),* $(,)?) => {
        $(forward_widget!(@hook $message, $theme, $renderer; $hook);)*
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; children) => {
        fn children(&self) -> Vec<Tree> {
                vec![Tree::new(&self.content)]
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; diff) => {
        fn diff(&mut self, tree: &mut Tree) {
                tree.diff_children(std::slice::from_mut(&mut self.content));
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; size) => {
        fn size(&self) -> Size<Length> {
                self.content.as_widget().size()
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; layout) => {
        fn layout(&mut self, tree: &mut Tree, renderer: &$renderer, limits: &layout::Limits) -> layout::Node {
                $crate::forward::InChild::layout_in(self.content.as_widget_mut(), &mut tree.children, renderer, limits)
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; operate) => {
        fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &$renderer, operation: &mut dyn Operation) {
                $crate::forward::InChild::operate_in(self.content.as_widget_mut(), &mut tree.children, layout, renderer, operation);
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; size_hint) => {
        fn size_hint(&self) -> Size<Length> {
            self.content.as_widget().size_hint()
        }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; a11y_nodes) => {
        #[cfg(feature = "a11y")]
        fn a11y_nodes(
            &self,
            layout: Layout<'_>,
            tree: &Tree,
            cursor: mouse::Cursor,
        ) -> iced_accessibility::A11yTree {
            $crate::forward::InChild::a11y_nodes_in(self.content.as_widget(), layout, &tree.children, cursor)
        }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; update) => {
        fn update(
                &mut self,
                tree: &mut Tree,
                event: &Event,
                layout: Layout<'_>,
                cursor: mouse::Cursor,
                renderer: &$renderer,
                clipboard: &mut dyn Clipboard,
                shell: &mut Shell<'_, $message>,
                viewport: &Rectangle,
            ) {
                $crate::forward::InChild::update_in(self.content.as_widget_mut(), &mut tree.children, event, layout, cursor, renderer, clipboard, shell, viewport);
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; draw) => {
        fn draw(
                &self,
                tree: &Tree,
                renderer: &mut $renderer,
                theme: &$theme,
                style: &renderer::Style,
                layout: Layout<'_>,
                cursor: mouse::Cursor,
                viewport: &Rectangle,
            ) {
                $crate::forward::InChild::draw_in(self.content.as_widget(), &tree.children, renderer, theme, style, layout, cursor, viewport);
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; mouse_interaction) => {
        fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &$renderer) -> mouse::Interaction {
                $crate::forward::InChild::mouse_interaction_in(self.content.as_widget(), &tree.children, layout, cursor, viewport, renderer)
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; overlay) => {
        fn overlay<'b>(
                &'b mut self,
                tree: &'b mut Tree,
                layout: Layout<'b>,
                renderer: &$renderer,
                viewport: &Rectangle,
                translation: Vector,
            ) -> Option<overlay::Element<'b, $message, $theme, $renderer>> {
                $crate::forward::InChild::overlay_in(self.content.as_widget_mut(), &mut tree.children, layout, renderer, viewport, translation)
            }
    };
    (@hook $message:ty, $theme:ty, $renderer:ty; drag_destinations) => {
        fn drag_destinations(&self, tree: &Tree, layout: Layout<'_>, renderer: &$renderer, dnd_rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles) {
                $crate::forward::InChild::drag_destinations_in(self.content.as_widget(), &tree.children, layout, renderer, dnd_rectangles);
            }
    };
}

impl<M> Widget<M, cosmic::Theme, cosmic::Renderer> for Untold<'_, M> {
    forward_widget!(M, cosmic::Theme, cosmic::Renderer; children, diff, size, layout, operate, update, draw, mouse_interaction, overlay, drag_destinations);
}

#[cfg(feature = "a11y")]
impl<M> Widget<M, cosmic::Theme, cosmic::Renderer> for ToldList<'_, M> {
    forward_widget!(M, cosmic::Theme, cosmic::Renderer; children, diff, size, size_hint, layout, operate, update, draw, mouse_interaction, overlay, drag_destinations);

    fn id(&self) -> Option<cosmic::iced::advanced::widget::Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: cosmic::iced::advanced::widget::Id) {
        self.id = id;
    }

    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let bounds = layout.bounds();
        let mut node = Node::new(Role::List);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_size_of_set(self.size_of_set);
        let child = self
            .content
            .as_widget()
            .a11y_nodes_in(layout, &tree.children, cursor);
        A11yTree::node_with_child_tree(A11yNode::new(node, self.id.clone()), child)
    }
}

#[cfg(feature = "a11y")]
impl<M> Widget<M, cosmic::Theme, cosmic::Renderer> for ToldListItem<'_, M> {
    forward_widget!(M, cosmic::Theme, cosmic::Renderer; children, diff, size, size_hint, layout, operate, update, draw, mouse_interaction, overlay, drag_destinations);

    fn id(&self) -> Option<cosmic::iced::advanced::widget::Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: cosmic::iced::advanced::widget::Id) {
        self.id = id;
    }

    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let node = list_item_node(layout.bounds(), self.position_in_set, Some(&self.label));
        iced_accessibility::A11yTree::leaf(node, self.id.clone())
    }
}

#[cfg(test)]
#[path = "forward_tests.rs"]
mod tests;
