// SPDX-License-Identifier: GPL-3.0-only

//! The surface of menus and of informational hover cards, for what is drawn with
//! the toolkit's containers: a pop-up's surface ([`Surface::POPUP`]), which says
//! its colours, its border, its shadow and the shadow's room, as the toolkit has
//! such things. Nothing of its look is decided here.
use crate::surface::{Raised, Surface};

/// Transparent space reserved by fit negotiation for the shared shadow.
pub fn shadow_padding() -> cosmic::iced::Padding {
    Raised::POPUP.room()
}

/// Include the shared surface's shadow in its complete outer layout box.
/// The content already owns its card, border and internal padding.
pub fn reserve_shadow<'a, Message: 'a>(
    content: crate::layout::Child<'a, Message>,
) -> crate::layout::Child<'a, Message> {
    let padding = shadow_padding();
    crate::layout::framed_child(content, padding, move |content| {
        cosmic::widget::container(content).padding(padding).into()
    })
}

/// The surface's border, drawn inside its edge: it takes no layout room, and
/// the surface's inset ([`crate::spacing::Kind::Popup`]) is at least this, so
/// a row's wash never paints over it
pub const BORDER: f32 = Raised::POPUP.border;

pub fn style() -> cosmic::theme::Container<'static> {
    cosmic::theme::Container::custom(|theme| {
        let paint = Surface::POPUP.paint(theme);
        cosmic::iced::widget::container::Style {
            icon_color: Some(paint.icon),
            text_color: Some(paint.text),
            background: Some(cosmic::iced::Background::Color(paint.fill)),
            border: paint.edge(),
            shadow: paint.shadow,
            snap: true,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{self, Level, Stage};
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::{Widget, widget::Tree};
    use cosmic::iced::{Point, Size};

    /// A menu keeps the room that its shadow is drawn in: 8 at the sides, and
    /// 2 less above and 2 more below, as the shadow lies lower. And the shadow
    /// that is drawn there reaches no further
    #[test]
    fn a_pop_up_keeps_the_room_of_its_shadow() {
        let menu = layout::child(|_| cosmic::widget::space().width(100).height(50).into());
        let mut root =
            layout::stages::<()>(vec![Stage::new(Level::Preferred, reserve_shadow(menu))]);
        let limits = Limits::new(Size::ZERO, Size::new(400.0, 400.0));
        let renderer = crate::test_renderer::renderer();
        root.layout(&mut Tree::empty(), &renderer, &limits);
        let selection = root.selection();
        let shown = selection.as_ref().and_then(|shown| shown.as_ref().ok());
        let size = shown.map(|shown| shown.geometry.size);
        assert_eq!(size, Some(Size::new(116.0, 66.0)));

        let room = shadow_padding();
        assert_eq!(Point::new(room.left, room.top), Point::new(8.0, 6.0));
        let shadow = Surface::POPUP.paint(&cosmic::Theme::light()).shadow;
        assert_eq!(shadow.blur_radius - shadow.offset.y, room.top);
        assert_eq!(shadow.blur_radius + shadow.offset.y, room.bottom);
        assert_eq!(shadow.blur_radius, room.left);
    }
}
