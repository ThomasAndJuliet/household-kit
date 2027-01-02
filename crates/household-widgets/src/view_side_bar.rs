// SPDX-License-Identifier: GPL-3.0-only

//! The side bar: a bar down the left of something, as tall as it is, whose
//! colour says what it means ([`SideBar`]).
//!
//! It is one widget round one part. Beside text, the layout engine is told of
//! the room that the bar takes as an inset at the text's left, as it is told of
//! any frame's. On the edge of a card the bar takes none and the card is laid
//! out as it is without one. Either way the part is measured once, and the bar
//! is drawn down the whole of the box that comes of that.

use super::part::{announced, padded, painted_over};
use super::{IntoPart, Meaning, Part};
use crate::forward::InChild;
use crate::look::{Look, State, opaque, srgb};
use crate::meaning;
use crate::spacing::SPACE_S;
use crate::surface::Ground;
use cosmic::iced::advanced::renderer::{Quad, Renderer as _};
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Background, Border, Color, Event, Length, Padding, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme};
use household_tones::more_muted_accent;

/// The width of the bar. As a border's, it is no step of the spacing scale.
const WIDTH: f32 = 4.0;

/// What the colour of a [`SideBar`] is, in the theme that it is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SideBarColour {
    /// The theme's accent: whose words these are, or where the person is.
    Accent,
    /// How something went or stands.
    Meaning(Meaning),
}

impl From<Meaning> for SideBarColour {
    fn from(meaning: Meaning) -> Self {
        Self::Meaning(meaning)
    }
}

/// A bar down the left of a part, as tall as the part is.
///
/// It stands in one of two places: [`beside_text`](Self::beside_text) that has
/// no box, or as [the edge of a card](Self::edge_of_card). Words that are
/// quoted have a grey one ([`quoted`](Self::quoted)), which may stand inside
/// another.
///
/// **Its colour is never the only sign.** Words in the part, or beside it, say
/// the same: who wrote the message, that the check failed. Assistive
/// technology is told of those words and not of the bar. The bar is not
/// pressed, and everything in the part works as it does without it.
///
/// A bar that changes its colour or its tone leaves everything in the part as
/// it was. One that comes and goes is another level round the part: name what
/// is inside, and not the bar, so that what has the keys there keeps them.
///
/// ```
/// use cosmic::iced::Color;
/// use household_widgets::view::{
///     Kind, Label, Meaning, Part, SideBar, SideBarColour, column, on_ground,
/// };
///
/// fn answer<'a>() -> Part<'a, ()> {
///     let words = column(
///         Kind::GroupRelated,
///         [
///             Label::new("You").into(),
///             SideBar::quoted(Label::new("The list is sorted by name.")),
///             Label::new("Sort it by size instead.").into(),
///         ],
///     );
///     SideBar::beside_text(SideBarColour::Accent, words).into()
/// }
///
/// fn checked<'a>(selected: bool) -> Part<'a, ()> {
///     let words = Label::new("Checked: the sum is even");
///     let card = on_ground(Color::TRANSPARENT, words).corners(0.0);
///     SideBar::edge_of_card(Meaning::Success, card)
///         .at_rest(!selected)
///         .into()
/// }
/// ```
///
/// The grey is for quoted words alone, so it is no colour that a card's edge
/// could be given, and it has no tone at rest:
///
/// ```compile_fail,E0599
/// use household_widgets::view::{Label, Part, SideBar};
///
/// let quoted: Part<'_, ()> = SideBar::quoted(Label::new("Quoted")).at_rest(true);
/// ```
pub struct SideBar<'a, Message> {
    part: Part<'a, Message>,
    place: Place,
    colour: SideBarColour,
    at_rest: bool,
}

impl<'a, Message: 'a> SideBar<'a, Message> {
    /// Beside text that has no box: the bar has round ends, and the text
    /// stands 16 px from it.
    pub fn beside_text(
        colour: impl Into<SideBarColour>,
        text: impl Into<Part<'a, Message>>,
    ) -> Self {
        Self::new(Place::BesideText, colour.into(), text.into())
    }

    /// As the left edge of `card`, over the border that it has there. The card
    /// is a square one, or the bar's ends stand outside its corners. The bar
    /// is square too and takes no room, so the card's own inset keeps its content
    /// clear of it.
    pub fn edge_of_card(
        colour: impl Into<SideBarColour>,
        card: impl Into<Part<'a, Message>>,
    ) -> Self {
        Self::new(Place::EdgeOfCard, colour.into(), card.into())
    }

    /// `text` as words that are quoted: beside it, in the grey of a field's
    /// border.
    pub fn quoted(text: impl Into<Part<'a, Message>>) -> Part<'a, Message> {
        barred(text.into(), Place::BesideText, Tone::Quoted)
    }

    fn new(place: Place, colour: SideBarColour, part: Part<'a, Message>) -> Self {
        Self {
            part,
            place,
            colour,
            at_rest: false,
        }
    }

    /// In the colour's more muted tone while `at_rest`, for one of several of
    /// which the person has another in hand.
    pub fn at_rest(mut self, at_rest: bool) -> Self {
        self.at_rest = at_rest;
        self
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for SideBar<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let tone = match self.at_rest {
            true => Tone::AtRest(self.colour),
            false => Tone::Colour(self.colour),
        };
        barred(self.part, self.place, tone)
    }
}

impl<'a, Message: 'a> From<SideBar<'a, Message>> for Part<'a, Message> {
    fn from(bar: SideBar<'a, Message>) -> Self {
        bar.into_part()
    }
}

#[derive(Clone, Copy)]
enum Place {
    BesideText,
    EdgeOfCard,
}

impl Place {
    /// The radius of the bar's ends.
    fn radius(self) -> f32 {
        match self {
            Self::BesideText => WIDTH / 2.0,
            Self::EdgeOfCard => 0.0,
        }
    }
}

#[derive(Clone, Copy)]
enum Tone {
    Colour(SideBarColour),
    AtRest(SideBarColour),
    Quoted,
}

impl Tone {
    fn colour(self, ground: Ground, theme: &Theme) -> Color {
        let whole = |colour| match colour {
            SideBarColour::Accent => theme.cosmic().accent_color().into(),
            SideBarColour::Meaning(meaning) => {
                meaning::tones(meaning, ground.colour(theme), theme).contour
            }
        };
        match self {
            Self::Colour(colour) => whole(colour),
            Self::AtRest(colour) => opaque(more_muted_accent(
                srgb(whole(colour)),
                theme.cosmic().is_dark,
            )),
            Self::Quoted => Look::normal().border(theme, State::Rest).color,
        }
    }
}

/// `part` with the bar at its left.
fn barred<'a, Message: 'a>(part: Part<'a, Message>, place: Place, tone: Tone) -> Part<'a, Message> {
    let bar = move |content| {
        Element::new(Barred {
            content,
            place,
            tone,
            ground: Ground::here(),
        })
    };
    match place {
        Place::BesideText => announced(padded(Padding::ZERO.left(WIDTH + SPACE_S), part), bar),
        Place::EdgeOfCard => painted_over(part, bar),
    }
}

/// A part, in its inset where it has one, with the bar drawn over the left of
/// the box.
struct Barred<'a, Message> {
    content: Element<'a, Message>,
    place: Place,
    tone: Tone,
    ground: Ground,
}

impl<Message> Widget<Message, Theme, Renderer> for Barred<'_, Message> {
    forward_widget!(
        Message,
        Theme,
        Renderer;
        children,
        diff,
        size,
        layout,
        operate,
        update,
        mouse_interaction,
        overlay,
        drag_destinations,
        a11y_nodes
    );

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
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        // After the card, whose left border it covers
        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    width: WIDTH,
                    ..layout.bounds()
                },
                border: Border {
                    radius: self.place.radius().into(),
                    ..Border::default()
                },
                snap: true,
                ..Quad::default()
            },
            Background::Color(self.tone.colour(self.ground, theme)),
        );
    }
}

#[cfg(test)]
#[path = "view_side_bar_tests.rs"]
mod tests;
