// SPDX-License-Identifier: GPL-3.0-only

//! A part that keeps its room and is not there otherwise
//! (`view::IntoPart::unseen`): what is held for a part that was told the
//! word, seen now or not.
use super::*;
use crate::forward::InChild;
use cosmic::iced::advanced::widget::operation;

/// What is held for a part that was told whether it is unseen.
///
/// It is round the part either way, so that what is inside keeps its place in
/// the tree of widgets, and with it its state, as the part comes and goes. It
/// is laid out and brought up to date as ever. While it is unseen every other
/// hook stops here: nothing is drawn, no event, operation or drag reaches what
/// is inside but for the focus (below), nothing hangs from it, and assistive
/// technology is told of nothing. That holds for a tip and a menu of the part's own too, which are
/// inside this (`Child::held`).
///
/// **A part that had the focus as it went out of sight keeps the place**, as a
/// control that is disabled while it has the focus does: its own act is the
/// usual reason that it goes, and a person who works by the keyboard is not to
/// lose their place for it. It hears no key, and it is a stop until the focus
/// has left it and no longer, so Tab goes on from there. That is two things
/// that do reach what is inside: the operations of the focus, for the control
/// that has it ([`ForTheFocused`]); and what takes the focus from every control
/// (`takes_the_focus`) or tells it whether its window has the keyboard.
pub(super) struct Unseen<'a, Message> {
    content: Element<'a, Message>,
    unseen: bool,
}

/// An operation, for the control that has the focus alone: no other is a stop
/// of Tab's, and nothing else that an operation asks about is there.
struct ForTheFocused<'o>(&'o mut dyn Operation);

impl Operation for ForTheFocused<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        self.0
            .traverse(&mut |operation| operate(&mut ForTheFocused(operation)));
    }

    fn focusable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        focus: &mut dyn operation::Focusable,
    ) {
        if focus.is_focused() {
            self.0.focusable(id, bounds, focus);
        }
    }

    // What scrolls in the part asks what the operation does to the focus. Without an
    // answer each would count as a move of it.
    fn custom(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn std::any::Any,
    ) {
        if state.is::<crate::focus::FocusEffect>() {
            self.0.custom(id, bounds, state);
        }
    }
}

/// Whether `event` takes the focus from every control: the left button or a
/// finger goes down, anywhere.
fn takes_the_focus(event: &Event) -> bool {
    use cosmic::iced::touch;
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. })
    )
}

impl<'a, Message> Unseen<'a, Message> {
    pub(super) fn new(content: Element<'a, Message>, unseen: bool) -> Self {
        Self { content, unseen }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Unseen<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout);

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
        use cosmic::iced::window::Event::{Focused, Unfocused};
        let content = self.content.as_widget_mut();
        if !self.unseen || matches!(event, Event::Window(Focused | Unfocused)) {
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
        } else if takes_the_focus(event) {
            let mut let_go = operation::focusable::unfocus::<()>();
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
        let content = self.content.as_widget_mut();
        if self.unseen {
            let mut operation = ForTheFocused(operation);
            content.operate_in(&mut tree.children, layout, renderer, &mut operation);
        } else {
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
