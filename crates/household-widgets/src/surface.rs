// SPDX-License-Identifier: GPL-3.0-only

//! A kind's surface: what a container of that kind paints in its own box.
//!
//! A card of a Settings page is a box in the household's tone for cards
//! with small corners and a line between each two of its rows; a page is a
//! box in the page's tone. That paint depends on the theme alone, so it is
//! a value in the table of kinds, beside the kind's spaces
//! ([`Kind::surface`](crate::spacing::Kind::surface)), and the part of a
//! view that has the kind draws it. No part of a view is a divider, and no
//! application styles a container to make a card.
//!
//! **What a surface is.** [`Surface`] says the paint by its roles: which of
//! the household's tones fills the box, which corners the box has, and
//! whether a line is drawn in each gap between the parts. [`Surface::paint`]
//! reads a theme and gives the colours ([`Paint`]): the fill, the corners'
//! radius, the lines' colour, and the colours of text and of icons, which
//! the surface hands to everything that is drawn inside it, so that text
//! on a card is in the colour that reads on a card. One function draws a
//! surface in a box with its lines ([`draw`]); whatever shows a surface
//! calls it (the placing widget of a view's part does), so a card looks
//! the same wherever one is drawn.
//!
//! **What a surface is not.**
//!
//! - Nothing that changes with the pointer, the keys or the window's focus
//!   is a kind's surface. Paint that answers those belongs to a component
//!   that has the state: a pop-up's surface, an information card that can
//!   be chosen, the composer's box, a panel's header. Those kinds have no
//!   surface here. Where such a component fills its box with a household
//!   tone, it has the fill and what stands on it from the function a
//!   surface has them from ([`filled`]), so the two cannot come apart.
//! - A surface has no border. A border is drawn inside its box's edge and
//!   takes no room, so the kind's inset would have to cover it (household
//!   rule 24c), and a card of a Settings page has no inset: its rows run
//!   to its sides.
//! - A part inside a surface draws nothing across its own whole box. What
//!   is drawn across one row of a card (a wash, a highlight) is the card's
//!   to draw, because only the card knows which of its rows stands at a
//!   rounded corner.
//!
//! **The highlighted part.** A card may be told that one of its parts is the
//! one a person was brought to (a setting a link goes to). It lays a wash
//! over the whole box of that part, on its own fill and under what the part
//! draws, with its own corners where the part reaches them ([`Highlighted`]).
//! The lines beside the part stay as they are.
//!
//! **The lines are boxes.** A line is not a part of the view and has no
//! plan of its own: where a view is rendered, the gaps between the parts
//! of the container are read from the container's plan, and each is a box
//! that [`draw`] fills. The gap of a kind that draws lines is as wide as
//! the line (`spacing`'s table), so the line fills its gap exactly.

use cosmic::iced::advanced::Renderer as _;
use cosmic::iced::advanced::renderer::{self, Quad};
use cosmic::iced::{Background, Border, Color, Rectangle};
use cosmic::{Renderer, Theme};
use household_tones::{Arrangement, Mode};

/// The surface of a kind, by its roles (the module's documentation). It
/// is the same in every theme; [`Surface::paint`] gives its colours in one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// What fills the box: the household's tone for this place, in the
    /// household's arrangement of tones ([`household_tones::Arrangement::A`]).
    pub fill: household_tones::Surface,
    /// The box's corners.
    pub corners: Corners,
    /// Whether a line is drawn in each gap between the container's parts,
    /// from side to side of the box.
    pub lines: bool,
}

/// The corners of a surface's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    /// Square: a page, which fills what it is in.
    Square,
    /// The theme's small radius, as COSMIC's own cards and lists have.
    Small,
}

/// A surface's colours in one theme ([`Surface::paint`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// What fills the box.
    pub fill: Color,
    /// The radius of each corner, from the top left clockwise.
    pub radius: [f32; 4],
    /// The colour of the lines in the gaps, where the surface draws them.
    pub line: Option<Color>,
    /// The wash over the part that is highlighted, where one is.
    pub highlight: Color,
    /// The colour of text inside the surface.
    pub text: Color,
    /// The colour of symbolic icons inside the surface.
    pub icon: Color,
}

/// The part of a surface that is highlighted, as [`draw`] is told it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlighted {
    /// The part's whole box, in the coordinates of the surface's.
    pub bounds: Rectangle,
    /// Whether it is the first of the parts, one under another, that are
    /// shown: it has the surface's two corners at the top then.
    pub first: bool,
    /// Whether it is the last: it has the two at the bottom.
    pub last: bool,
}

/// How strong the wash over a highlighted part is: the design library's light
/// wash (`grey/wash/light`).
const HIGHLIGHT: f32 = 0.16;

/// A household tone under a theme ([`filled`]): the colour that fills a
/// box of that tone, and the colour of what stands on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    /// What fills the box.
    pub fill: Color,
    /// The colour of text and of symbolic icons on the fill.
    pub on: Color,
}

/// The fill of a household surface in `theme`, and what stands on it:
/// `tone` is the household's tone for the surface's place, in the
/// household's arrangement of tones ([`household_tones::Arrangement::A`]).
///
/// This is the one place that says it. Whatever fills a box with a
/// household tone has its colours from here: a kind's surface
/// ([`Surface::paint`]), and a component that styles a container of the
/// toolkit because its paint is not a kind's (a panel's header,
/// `panel_header::style`). So a card and a header are one colour under
/// every theme because they are one answer, and a change to how a tone is
/// read from a theme is made once.
///
/// The fill is the tone, light or dark as the theme is. A page under a
/// translucent theme keeps the theme's own translucent background
/// instead, as the applications' pages do, so that what is behind the
/// window shows through it; every other tone is itself under every theme.
/// What stands on the fill is in the theme's colour for what stands on
/// its background.
pub fn filled(tone: household_tones::Surface, theme: &Theme) -> Filled {
    let cosmic = theme.cosmic();
    let mode = if cosmic.is_dark {
        Mode::Dark
    } else {
        Mode::Light
    };
    let ground = cosmic.background(theme.transparent);
    let fill = if tone == household_tones::Surface::Page && theme.transparent {
        ground.base.into()
    } else {
        let tone = Arrangement::A.tone(tone, mode);
        Color::from_rgb(tone.r, tone.g, tone.b)
    };
    Filled {
        fill,
        on: ground.on.into(),
    }
}

impl Surface {
    /// This surface's colours in `theme`.
    ///
    /// The fill, and the colour of the text and the icons inside the
    /// surface, are those of the surface's tone under the theme
    /// ([`filled`]). The lines are in the theme's colour for a divider on
    /// its background, which is the colour COSMIC draws the dividers of
    /// its own lists in. The wash over a highlighted part is a neutral grey
    /// of the theme's, as the wash of a current navigation entry is
    /// (`navigation_style`), so it is seen on a light card and on a dark one.
    pub fn paint(self, theme: &Theme) -> Paint {
        let cosmic = theme.cosmic();
        let Filled { fill, on } = filled(self.fill, theme);
        let mut highlight: Color = cosmic.palette.neutral_5.into();
        highlight.a = HIGHLIGHT;
        Paint {
            fill,
            radius: match self.corners {
                Corners::Square => [0.0; 4],
                Corners::Small => cosmic.radius_s(),
            },
            line: self
                .lines
                .then(|| cosmic.background(theme.transparent).divider.into()),
            highlight,
            text: on,
            icon: on,
        }
    }
}

impl Paint {
    /// The corners of the wash over `part`: the surface's own where the part
    /// reaches them, and square where it meets another part.
    fn corners_of(&self, part: &Highlighted) -> [f32; 4] {
        let [top_left, top_right, bottom_right, bottom_left] = self.radius;
        let at = |reached: bool, radius: f32| if reached { radius } else { 0.0 };
        [
            at(part.first, top_left),
            at(part.first, top_right),
            at(part.last, bottom_right),
            at(part.last, bottom_left),
        ]
    }

    /// The style that what is drawn inside the surface is given: `style`
    /// with the surface's colours for text and for icons.
    pub fn handed_on(&self, style: &renderer::Style) -> renderer::Style {
        renderer::Style {
            icon_color: self.icon,
            text_color: self.text,
            scale_factor: style.scale_factor,
        }
    }
}

/// Draws a surface in `bounds`: its fill with its corners, the wash over the
/// part that is `highlighted`, where one is, and then a line in each of
/// `lines`, which are the gaps between the parts in the box, each a box of its
/// own in the same coordinates as `bounds`. Nothing is drawn in `lines` where
/// the surface draws none.
///
/// Each box asks the renderer to put its edges on pixels (`snap`). What
/// comes of that is the renderer's, and is exact only at a scale that is
/// whole:
///
/// - The GPU renderer rounds each edge of a box to a whole pixel after
///   scaling. At a scale of 1 or 2 a line one logical pixel wide is one
///   pixel row or two, the same wherever it stands. At a scale that is
///   not whole (1.5) its two edges are rounded apart, so it is one pixel
///   row or two by where it stands, and the lines of one card need not
///   be one thickness.
/// - The software renderer of the pinned toolkit does not read the
///   request, and draws each edge where it falls.
///
/// The kit's test of a card's pixels is drawn by the software renderer
/// at a scale of 1, where a plan in whole pixels has every edge on a
/// pixel. Nothing here is tested at another scale.
pub fn draw(
    renderer: &mut Renderer,
    paint: &Paint,
    bounds: Rectangle,
    highlighted: Option<Highlighted>,
    lines: &[Rectangle],
) {
    let mut fill = |bounds: Rectangle, radius: [f32; 4], colour: Color| {
        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    radius: radius.into(),
                    ..Border::default()
                },
                snap: true,
                ..Quad::default()
            },
            Background::Color(colour),
        );
    };
    fill(bounds, paint.radius, paint.fill);
    if let Some(part) = highlighted {
        fill(part.bounds, paint.corners_of(&part), paint.highlight);
    }
    let Some(colour) = paint.line else {
        return;
    };
    for line in lines {
        fill(*line, [0.0; 4], colour);
    }
}
