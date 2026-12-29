// SPDX-License-Identifier: GPL-3.0-only

//! A part that keeps its room and is not there otherwise
//! (`view::IntoPart::unseen`): what is held for a part that was told the
//! word, seen now or not.
use super::*;
use crate::forward::InChild;
use cosmic::iced::advanced::widget::operation::focusable;

/// What is held for a part that was told whether it is unseen.
///
/// It is round the part either way, so that what is inside keeps its place in
/// the tree of widgets, and with it its state, as the part comes and goes. It
/// is laid out and brought up to date as ever. While it is unseen every other
/// hook stops here: nothing is drawn, no event, operation or drag reaches what
/// is inside, nothing hangs from it, and assistive technology is told of
/// nothing. That holds for a tip and a menu of the part's own too, which are
/// inside this (`Child::held`).
///
/// **A part that is no longer seen lets go of the focus**, at the next event.
/// A key must not go to a control that is not there; and the control must not
/// have the focus again when it is seen again, as something else may have
/// taken it.
pub(super) struct Unseen<'a, Message> {
    content: Element<'a, Message>,
    unseen: bool,
}

/// What the tree keeps of an [`Unseen`]
#[derive(Default)]
struct Kept {
    /// What is inside has let go of the focus since it was last seen
    has_let_go: bool,
}

impl<'a, Message> Unseen<'a, Message> {
    pub(super) fn new(content: Element<'a, Message>, unseen: bool) -> Self {
        Self { content, unseen }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Unseen<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Kept>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Kept::default())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let kept = tree.state.downcast_mut::<Kept>();
        let content = self.content.as_widget_mut();
        if !self.unseen {
            kept.has_let_go = false;
            content.update_in(
                &mut tree.children,
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        } else if !kept.has_let_go {
            kept.has_let_go = true;
            let mut let_go = focusable::unfocus::<()>();
            content.operate_in(&mut tree.children, layout, renderer, &mut let_go);
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if !self.unseen {
            let content = self.content.as_widget_mut();
            content.operate_in(&mut tree.children, layout, renderer, operation);
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if !self.unseen {
            let content = self.content.as_widget();
            content.draw_in(
                &tree.children,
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
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.unseen {
            return mouse::Interaction::default();
        }
        let content = self.content.as_widget();
        content.mouse_interaction_in(&tree.children, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if self.unseen {
            return None;
        }
        let content = self.content.as_widget_mut();
        content.overlay_in(&mut tree.children, layout, renderer, viewport, translation)
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        destinations: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        if !self.unseen {
            let content = self.content.as_widget();
            content.drag_destinations_in(&tree.children, layout, renderer, destinations);
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        if self.unseen {
            return iced_accessibility::A11yTree::default();
        }
        let content = self.content.as_widget();
        content.a11y_nodes_in(layout, &tree.children, cursor)
    }
}
