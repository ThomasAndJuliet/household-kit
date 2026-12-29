// SPDX-License-Identifier: GPL-3.0-only

//! What assistive technology is told of a thing that the thing does not say
//! itself: what it is called, by what stands beside it (`view::IntoPart::called`),
//! whether it is on, and whether it shows what it opens.
use super::*;

/// Something that says more to assistive technology than it does by itself. It
/// is the same thing in every other way.
///
/// Built without the feature `a11y` it says nothing, as there is nobody to
/// tell, and is there all the same, so that the tree of widgets has one shape.
pub(crate) struct Told<'a, Message> {
    content: Element<'a, Message>,
    #[cfg_attr(not(feature = "a11y"), expect(dead_code, reason = "nobody to tell"))]
    words: Words,
}

/// What is said of it
#[cfg_attr(not(feature = "a11y"), expect(dead_code, reason = "nobody to tell"))]
enum Words {
    /// Its name, which every control in it takes that has none of its own
    Called(Rc<str>),
    /// Whether it is on
    Toggled(bool),
    /// Whether what it opens is there
    Expanded(bool),
}

impl<'a, Message> Told<'a, Message> {
    /// `content`, called `words`.
    pub(super) fn called(content: Element<'a, Message>, words: Rc<str>) -> Self {
        Self {
            content,
            words: Words::Called(words),
        }
    }

    /// `content`, a control that is `on` or off.
    pub(crate) fn toggled(content: Element<'a, Message>, on: bool) -> Self {
        Self {
            content,
            words: Words::Toggled(on),
        }
    }

    /// `content`, a control that opens and closes something, which is
    /// `expanded` now.
    pub(crate) fn expanded(content: Element<'a, Message>, expanded: bool) -> Self {
        Self {
            content,
            words: Words::Expanded(expanded),
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Told<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, operate, update, draw, mouse_interaction, overlay, drag_destinations);

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use crate::forward::InChild;
        use iced_accessibility::accesskit::Role;
        let content = self.content.as_widget();
        let mut told = content.a11y_nodes_in(layout, &tree.children, cursor);
        match &self.words {
            Words::Toggled(on) => {
                for node in told.root_mut() {
                    node.node_mut().set_toggled((*on).into());
                }
            }
            Words::Expanded(expanded) => {
                for node in told.root_mut() {
                    node.node_mut().set_expanded(*expanded);
                }
            }
            Words::Called(words) => {
                // What only holds others or shows something is no control
                let is_control =
                    |role| !matches!(role, Role::ScrollView | Role::ScrollBar | Role::Image);
                let name = |nodes: &mut Vec<iced_accessibility::A11yNode>| {
                    for node in nodes.iter_mut().map(|node| node.node_mut()) {
                        if node.label().is_none() && is_control(node.role()) {
                            node.set_label(&**words);
                        }
                    }
                };
                name(told.root_mut());
                name(told.children_mut());
            }
        }
        told
    }
}
