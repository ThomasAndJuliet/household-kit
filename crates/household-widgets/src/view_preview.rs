// SPDX-License-Identifier: GPL-3.0-only

//! What a setting's preview stands on, and the colours of a scheme shown as
//! one. What is shown on the ground is the application's own: a preview is worth
//! something only if it is the real thing.

use super::part::decorated;
use super::{IntoPart, Leaf, Part, Unmeasured, Value};
use crate::layout::Level;
use crate::look::{Look, State};
use crate::spacing::{Kind, SPACE_XXXS};
use crate::surface::Corners;
use cosmic::iced::Color;
use cosmic::iced::border::Radius;
use cosmic::{Element, theme, widget};

/// `part` on a ground of `colour`, where the colour is content and not the
/// interface's: the background of a colour scheme, the paper of a page.
///
/// It has the outline that a box of the interface has at rest, always, as the
/// colour may be that of what is behind it, and COSMIC's small corners unless
/// [`Ground::corners`] says others. It is as wide as its part needs.
///
/// Nothing on it takes a colour from it: what is written there is in the
/// application's own colours, as the scheme or the paper has them.
///
/// ```
/// use cosmic::iced::Color;
/// use household_widgets::view::{Part, Swatches, on_ground};
///
/// fn scheme<'a, Message: 'a>(background: Color, colours: &[Color]) -> Part<'a, Message> {
///     on_ground(background, Swatches::new(colours.iter().copied())).into()
/// }
/// ```
pub fn on_ground<'a, Message: 'a>(
    colour: Color,
    part: impl Into<Part<'a, Message>>,
) -> Ground<'a, Message> {
    Ground {
        colour,
        corners: None,
        part: part.into(),
    }
}

/// A part on a ground of its own ([`on_ground`]).
pub struct Ground<'a, Message> {
    colour: Color,
    corners: Option<Corners>,
    part: Part<'a, Message>,
}

impl<Message> Ground<'_, Message> {
    /// With corners of this radius, where what it shows is a thing with corners
    /// of its own, as a control is.
    pub fn corners(mut self, radius: impl Into<Radius>) -> Self {
        self.corners = Some(Corners::Of(radius.into().into()));
        self
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for Ground<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let Self {
            colour,
            corners,
            part,
        } = self;
        let corners = corners.unwrap_or(crate::look::CORNERS);
        let look = move |theme: &cosmic::Theme| {
            let mut border = Look::normal().border(theme, State::Rest);
            border.radius = corners.radius(theme).into();
            widget::container::Style {
                background: Some(colour.into()),
                border,
                ..Default::default()
            }
        };
        decorated(Kind::Sample, part, move |content| {
            widget::container(content)
                .class(theme::Container::custom(look))
                .into()
        })
        .with_corners(corners)
    }
}

impl<'a, Message: 'a> From<Ground<'a, Message>> for Part<'a, Message> {
    fn from(ground: Ground<'a, Message>) -> Self {
        ground.into_part()
    }
}

/// The side of a swatch
const SWATCH: f32 = 14.0;

/// The colours of a scheme, a small square each, on one line. It is fixed.
///
/// They are shown to be compared with one another and with the ground they are
/// on ([`on_ground`]), and are no control: to assistive technology they are
/// nothing.
#[derive(Clone, Debug, Value)]
pub struct Swatches {
    count: usize,
    colours: Unmeasured<Vec<Color>>,
}

impl Swatches {
    /// A square for each of `colours`, in their order.
    pub fn new(colours: impl IntoIterator<Item = Color>) -> Self {
        let colours: Vec<_> = colours.into_iter().collect();
        Self {
            count: colours.len(),
            colours: Unmeasured(colours),
        }
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for Swatches {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let square = |colour: Color| {
            let look = move |theme: &cosmic::Theme| widget::container::Style {
                background: Some(colour.into()),
                border: cosmic::iced::Border {
                    radius: theme.cosmic().corner_radii.radius_xs.into(),
                    ..Default::default()
                },
                ..Default::default()
            };
            widget::container(widget::space().width(SWATCH).height(SWATCH))
                .class(theme::Container::custom(look))
                .into()
        };
        widget::row::with_children(self.colours.0.iter().copied().map(square))
            .spacing(SPACE_XXXS)
            .into()
    }
}

#[cfg(test)]
#[path = "view_preview_tests.rs"]
mod tests;
