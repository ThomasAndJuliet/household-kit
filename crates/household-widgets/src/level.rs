// SPDX-License-Identifier: GPL-3.0-only

//! Settings control alignment over the first label and caption lines.

use cosmic::Element;

use crate::text_style::TextStyle;

/// How many of a row's first lines of text its control is centred on
pub const LEVEL_CAP: usize = 2;

/// How tall the first `lines` lines of a row's text are: of a label
/// `label` high and, `gap` under it, a description `description` high.
///
/// A label is in the `Interface` style and a description in the `Caption`
/// style, so a line of each is the style's line at the interface size in
/// force, and how many lines a label has is its height in those lines.
/// The lines the label leaves of `lines` are the description's first
/// ones, or all of a description that is shorter; a label with at least
/// `lines` lines, or with no description, is cut to `lines` of its own.
pub fn first_lines(lines: usize, label: f32, gap: f32, description: Option<f32>) -> f32 {
    let line = TextStyle::Interface.line();
    let label_lines = (label / line).round().max(1.0) as usize;
    match description {
        Some(description) if label_lines < lines => {
            let rest = (lines - label_lines) as f32 * TextStyle::Caption.line();
            label + gap + rest.min(description)
        }
        _ => label.min(lines as f32 * line),
    }
}

/// A settings row with its control (the last child) moved to the middle
/// of the row's first [`LEVEL_CAP`] lines of text, or of the control's own
/// height where that is more. The text is the child before the control,
/// or the first child ([`Level::text_first`]) where a preview sits
/// between them. libcosmic's row centres the control on the whole row, so
/// it drifts down as the description wraps; and its flex row, for a bar,
/// asks for `justify_items`, which a flex row ignores, so the bar sat at
/// the row's top, nearer the divider above than the row's padding. A
/// control the flex row has put under the text is left where it is. The
/// control's band starts at the row's top and is never shorter than the
/// control, so it keeps the row's padding from the dividers
pub struct Level<'a, M> {
    content: Element<'a, M>,
    text_first: bool,
}

impl<'a, M> Level<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>) -> Self {
        Self {
            content: content.into(),
            text_first: false,
        }
    }

    /// The row's text is its first child, not the one before its control
    pub fn text_first(mut self) -> Self {
        self.text_first = true;
        self
    }
}

impl<'a, M: 'a> From<Level<'a, M>> for Element<'a, M> {
    fn from(level: Level<'a, M>) -> Self {
        Element::new(level)
    }
}

mod widget_impl {
    use cosmic::Renderer;
    use cosmic::iced::advanced::layout::{self, Layout};
    use cosmic::iced::advanced::renderer;
    use cosmic::iced::advanced::widget::{Operation, Tree, Widget};
    use cosmic::iced::advanced::{Clipboard, Shell, mouse, overlay};
    use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector};

    use super::{LEVEL_CAP, Level, first_lines};
    use crate::forward::InChild;

    // `Level` is for a native row given to it directly; a part of a layout
    // is levelled by its plan. A decoration of a part of a layout is given
    // that part as one widget of its plan's size and cannot re-place what
    // is inside (`layout::Child::map_view`): there `Level` finds no row and
    // does nothing. So a row read here is an application's own row, and
    // nothing of the layout stands between the row and its text.
    //
    // What may stand between them is the application's: the label and its
    // description in a container that pads them at the sides, fills the
    // width or moves them sideways. None of that changes the row's first
    // lines. So this goes down through a single child for as long as the
    // child starts at its holder's top and is as high as its holder, and
    // answers the node it reaches, whose children are the label and the
    // description. It stops at a child that is padded or moved in height,
    // and at a node with more than one child or none: that is the text as
    // the row has it.
    fn text_content(mut node: &layout::Node) -> &layout::Node {
        while let [child] = node.children() {
            let bounds = child.bounds();
            if bounds.y.abs() > 0.001 || (child.size().height - node.size().height).abs() > 0.001 {
                break;
            }
            node = child;
        }
        node
    }

    impl<M> Widget<M, cosmic::Theme, Renderer> for Level<'_, M> {
        forward_widget!(M, cosmic::Theme, Renderer; children, diff, size, operate, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

        fn layout(
            &mut self,
            tree: &mut Tree,
            renderer: &Renderer,
            limits: &layout::Limits,
        ) -> layout::Node {
            let node = self
                .content
                .as_widget_mut()
                .layout_in(&mut tree.children, renderer, limits);
            let mut children = node.children().to_vec();
            // The control stands last. A row without one, or with nothing
            // before it, has no text to level it with
            let Some((control_node, before_control)) = children.split_last_mut() else {
                return node;
            };
            let text_node = if self.text_first {
                before_control.first()
            } else {
                before_control.last()
            };
            let Some(text_node) = text_node else {
                return node;
            };
            let text = text_node.bounds();
            let control = control_node.bounds();
            // Under the text, in a flex row too narrow for both
            if control.y >= text.y + text.height {
                return node;
            }
            // The label and description, or a label alone
            let first = match text_content(text_node).children() {
                [label, description] => {
                    let (label, description) = (label.bounds(), description.bounds());
                    let gap = (description.y - (label.y + label.height)).max(0.0);
                    first_lines(LEVEL_CAP, label.height, gap, Some(description.height))
                }
                _ => first_lines(LEVEL_CAP, text.height, 0.0, None),
            };
            let band = first.min(text.height).max(control.height);
            control_node.move_to_mut(Point::new(control.x, (band - control.height) / 2.0));
            // Alignment is internal to the existing row box. In particular,
            // moving a tall control must not change the parent's requirements.
            layout::Node::with_children(node.size(), children).move_to(node.bounds().position())
        }
    }
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
