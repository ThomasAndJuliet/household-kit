// SPDX-License-Identifier: GPL-3.0-only

//! What scrolls: its bar has a lane of its own and does not cover the content, and
//! what takes the focus in it is brought into view ([`Follows`]).

use crate::focus::{FocusProbe, Follow, Held, Look, RevealTarget};
use crate::forward::InChild;
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::widget::scrollable::{Direction, Scrollbar};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};

pub(crate) const SCROLLBAR_WIDTH: f32 = 8.0;
pub(crate) const SCROLLBAR_GAP: f32 = 2.0;

/// The bar of what scrolls. It stands under what scrolls sideways, in a lane of its own, and
/// beside what scrolls down, as far as there is room beside that
/// (`crate::layout`'s scroller)
pub(crate) fn bar() -> Scrollbar {
    Scrollbar::new()
        .width(SCROLLBAR_WIDTH)
        .scroller_width(SCROLLBAR_WIDTH)
}

/// A horizontal viewport with an embedded scrollbar below its content.
/// The outer height includes the shared scrollbar lane, even without overflow.
pub fn horizontal_scroll<'a, Message: 'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    let content = widget::scrollable(content)
        .direction(Direction::Horizontal(bar().spacing(SCROLLBAR_GAP)))
        .width(Length::Fill)
        .height(Length::Shrink);
    let content = Follows::new(content.into()).into();
    Element::new(HorizontalScroll { content })
}

/// A scroller that brings what takes the focus in it into view, by no more than that
/// needs ([`Follow`]). Every scroller of a view is in one, but a list's, which has
/// items to build first (`crate::layout`'s `listed`), and so is that of a menu
/// (`crate::menu_surface`). [`crate::scroll_list`] goes by a rule of its own.
///
/// One in another each does its own part, the inner first: a control that is out of
/// sight in both is seen after
pub(crate) struct Follows<'a, Message> {
    content: Element<'a, Message>,
}

/// What a [`Follows`] keeps
#[derive(Default)]
struct Followed {
    follow: Follow,
    /// What had the focus at the last look
    last: Option<Held>,
}

impl<'a, Message> Follows<'a, Message> {
    /// `scroller` is a scrollable of the toolkit's, or what holds one
    pub(crate) fn new(scroller: Element<'a, Message>) -> Self {
        Self { content: scroller }
    }

    /// Do what `look` says. The answer is whether the scroller was asked to show
    /// something
    fn look(
        &mut self,
        look: Look,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> bool {
        if look == Look::No {
            return false;
        }
        let content = self.content.as_widget_mut();
        let mut probe = FocusProbe::default();
        content.operate_in(&mut tree.children, layout, renderer, &mut probe);
        let now = probe.held();
        let followed = tree.state.downcast_mut::<Followed>();
        let is_another = now.is_some() && now != followed.last;
        followed.last = now;
        let shows = is_another && look == Look::Show || look == Look::Bring;
        if shows {
            let mut reveal = RevealTarget::focused();
            content.operate_in(&mut tree.children, layout, renderer, &mut reveal);
        }
        shows
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Follows<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Followed>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Followed::default())
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let followed = tree.state.downcast_mut::<Followed>();
        let look = followed.follow.operated(operation, layout.bounds());
        let content = self.content.as_widget_mut();
        content.operate_in(&mut tree.children, layout, renderer, operation);
        self.look(look, tree, layout, renderer);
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
        let followed = tree.state.downcast_mut::<Followed>();
        followed.follow.hears();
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
        let followed = tree.state.downcast_mut::<Followed>();
        let look = followed.follow.heard(event, shell);
        if self.look(look, tree, layout, renderer) {
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
    }
}

impl<'a, Message: 'a> From<Follows<'a, Message>> for Element<'a, Message> {
    fn from(follows: Follows<'a, Message>) -> Self {
        Self::new(follows)
    }
}

struct HorizontalScroll<'a, Message> {
    content: Element<'a, Message>,
}

impl<Message> Widget<Message, Theme, Renderer> for HorizontalScroll<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, draw, update, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let maximum = Size::new(limits.max().width, f32::INFINITY);
        // Keep the non-scrolling axis shrink-compressed. Otherwise native
        // fixed-height content can make the scrollable enclose only the
        // control's height, omitting its embedded lane from the outer box.
        let node = self.content.as_widget_mut().layout_in(
            &mut tree.children,
            renderer,
            &layout::Limits::with_compression(
                Size::ZERO,
                maximum,
                Size::new(maximum.width.is_infinite(), true),
            ),
        );
        // Native layout reserves the embedded lane when content overflows,
        // but omits it when it fits. Keep the same useful outer height in both
        // states, without adding a second lane to the overflowing case.
        let content_bottom = node
            .children()
            .first()
            .map_or(0.0, |content| content.bounds().y + content.size().height);
        let height = node
            .size()
            .height
            .max(content_bottom + SCROLLBAR_WIDTH + SCROLLBAR_GAP);
        layout::Node::with_children(
            Size::new(node.size().width, height),
            node.children().to_vec(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;
    use cosmic::iced::Size;
    use cosmic::iced::advanced::{layout, widget::Tree};

    #[test]
    fn horizontal_scroll_keeps_the_bar_below_native_controls_at_any_content_height() {
        let renderer = renderer();
        for height in [32.0, 48.0] {
            for width in [100.0, 600.0] {
                let mut view: Element<'_, ()> =
                    horizontal_scroll(widget::Space::new().width(500.0).height(height).into());
                let mut tree = Tree::new(view.as_widget());
                tree.diff(view.as_widget_mut());
                let node = view.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY)),
                );
                assert_eq!(
                    node.size().height,
                    height + SCROLLBAR_WIDTH + SCROLLBAR_GAP,
                    "content {width}x{height}"
                );
                let content = node.children()[0].bounds();
                assert_eq!(content.height, height);
                assert!(content.y + content.height + SCROLLBAR_WIDTH <= node.size().height);
            }
        }
    }
}

#[cfg(test)]
#[path = "scroll_follow_tests.rs"]
mod follow_tests;
