// SPDX-License-Identifier: GPL-3.0-only

//! An item of a list as assistive technology is told of it
//! (`crate::view::list`): that it is an item, and which one of those the list
//! shows. How many there are is said by the list's scroller (`listed::Listed`).
use super::*;
use crate::forward::InChild;
use crate::list_state::Items;
use iced_accessibility::accesskit::{Node, Rect, Role};
use iced_accessibility::{A11yNode, A11yTree};

/// What is held for an item of a list. It adds one node round those of what is in
/// the item, and passes everything else on.
///
/// Its place is counted in the whole list and not among what is built, so an item
/// far down a long list is told as the 5,000th and not as the third.
pub(super) struct ToldAsAnItem<'a, Message> {
    content: Element<'a, Message>,
    /// The node's. It is a number and no name: the toolkit hands a number on to the
    /// widget of the next view, and gives a name another number in every view, which a
    /// screen reader takes for another item.
    id: widget::Id,
    items: Rc<Items>,
    /// The item's number in the whole list, the hidden ones counted.
    number: usize,
}

impl<'a, Message> ToldAsAnItem<'a, Message> {
    /// `content` as the item of this `number` of a list's `items`.
    pub(super) fn new(content: Element<'a, Message>, items: Rc<Items>, number: usize) -> Self {
        Self {
            content,
            id: widget::Id::unique(),
            items,
            number,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for ToldAsAnItem<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, draw, update, operate, mouse_interaction, overlay, drag_destinations);

    fn a11y_nodes(&self, layout: Layout<'_>, tree: &Tree, cursor: mouse::Cursor) -> A11yTree {
        let content = self.content.as_widget();
        let mut content = content.a11y_nodes_in(layout, &tree.children, cursor);
        // The first is 0 here, and is told to a person as 1.
        let place = self.items.shown_before(self.number);
        // Where the row's own root is a list item already (such as a passive
        // ListRow), put its place on that node instead of wrapping it in a
        // second Role::ListItem.
        let roots = content.root_mut();
        if roots.len() == 1
            && let Some(only) = roots.first_mut()
            && only.node().role() == Role::ListItem
        {
            only.node_mut().set_position_in_set(place);
            return content;
        }
        let bounds = layout.bounds();
        let mut node = Node::new(Role::ListItem);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_position_in_set(place);
        A11yTree::node_with_child_tree(A11yNode::new(node, self.id.clone()), content)
    }

    fn id(&self) -> Option<widget::Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: widget::Id) {
        self.id = id;
    }
}
