// SPDX-License-Identifier: GPL-3.0-only

//! A named place in the widget tree whose state stays together, for what moves
//! from one of a chain's cards to another.

use cosmic::iced::advanced::renderer;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme};

/// Give an arbitrary native composite a stable named retention boundary.
/// Anonymous children and native controls with composite IDs (for example a
/// scrollable's viewport/scrollbar ID set) remain together when a component
/// moves between physical popup surfaces. Use a name distinct from focus and
/// anchor IDs. This scope adds no geometry, focus behavior, or input policy.
pub fn state_scope<'a, Message: 'a>(
    id: impl Into<Id>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(StateScope {
        id: id.into(),
        content: content.into(),
    })
}

struct StateScope<'a, Message> {
    id: Id,
    content: Element<'a, Message>,
}
struct ScopeState;
impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for StateScope<'a, Message> {
    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }
    fn set_id(&mut self, id: Id) {
        self.id = id;
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScopeState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(ScopeState)
    }
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, draw, update, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
}
