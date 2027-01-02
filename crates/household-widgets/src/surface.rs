// SPDX-License-Identifier: GPL-3.0-only

//! A kind's surface: what a container of that kind paints in its own box.
//!
//! A card of a Settings page is a box in the household's tone for cards
//! with small corners and a line between each two of its rows; a page is a
//! box in the page's tone, and a pop-up is a box raised over the window.
//! That paint depends on the theme alone, so it is a value in the table of kinds, beside the kind's spaces
//! ([`Kind::surface`](crate::spacing::Kind::surface)), and the part of a
//! view that has the kind draws it. No part of a view is a divider, and no
//! application styles a container to make a card.
//!
//! **What a surface is.** [`Surface`] says the paint by its roles: which of
//! the household's tones fills the box, which corners the box has, whether
//! a line is drawn in each gap between the parts, and whether the box is raised
//! ([`Raised`]).
//! [`Surface::paint`] reads a theme and gives the colours ([`Paint`]): the
//! fill, the corners' radius, the lines' colour, the border and the shadow,
//! and the colours of text and of icons, which
//! the surface hands to everything that is drawn inside it, so that text
//! on a card is in the colour that reads on a card. One function draws a
//! surface in a box with its lines ([`draw`]); whatever shows a surface
//! calls it (the placing widget of a view's part does), so a card looks
//! the same wherever one is drawn.
//!
//! **A surface of a meaning.** A kind's [`Surface`] depends on the theme
//! alone, so it lives in the table of kinds. A box that carries a
//! [`Meaning`] (an emphasised notice, a toast) depends on its meaning and on
//! the ground it lies on as well, so it has no kind's surface: [`of_meaning`]
//! makes its [`Paint`] — fill, contour, corners, text and icon colour — from
//! one call of `meaning::tones`, and [`draw`] draws it like any other.
//!
//! **What a surface is not.**
//!
//! - Nothing that changes with the pointer, the keys or the window's focus
//!   is a kind's surface. Paint that answers those belongs to a component
//!   that has the state: an information card that can be chosen, the composer's box, a panel's header. Those kinds have no
//!   surface here. Where such a component fills its box with a household
//!   tone, it has the fill and what stands on it from the function a
//!   surface has them from ([`filled`]), so the two cannot come apart.
//! - A surface has no border for its looks. The two that there are say
//!   something: that the box is raised, or what its contour means. A border
//!   is drawn inside its box's edge and takes no room, so the kind's inset
//!   covers it (household rule 24c). A card of a Settings page has no inset,
//!   as its rows run to its sides, and so it has neither.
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
use cosmic::iced::{Padding, Shadow, Vector};
use cosmic::{Renderer, Theme};
use household_tones::{Arrangement, Meaning, Mode};

/// The surface of a kind, by its roles (the module's documentation). It
/// is the same in every theme; [`Surface::paint`] gives its colours in one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// What fills the box: the household's tone for this place, in the
    /// household's arrangement of tones ([`household_tones::Arrangement::A`]).
    pub fill: household_tones::Surface,
    /// The box's corners.
    pub corners: Corners,
    /// Whether a line is drawn in each gap between the container's parts,
    /// from side to side of the box.
    pub lines: bool,
    /// How it stands over what is behind it, where it does.
    pub raised: Option<Raised>,
}

/// How a surface that is raised over the window is told from what is behind it:
/// a border inside its edge, a shadow, and the room that the shadow needs. It is
/// one value, so that whoever draws the shadow and whoever keeps room for it
/// cannot differ. Menus and information cards read it (`popup_surface.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raised {
    /// The width of the border, which takes no room: the inset of a kind
    /// that is raised is at least this
    pub(crate) border: f32,
    /// How far the shadow reaches
    blur: f32,
    /// How far below the box the shadow lies
    down: f32,
}

impl Raised {
    /// A pop-up's: menus, information cards, and what else lies over a window.
    pub const POPUP: Self = Self {
        border: 1.0,
        blur: 8.0,
        down: 2.0,
    };

    /// A pop-up's that holds one thing: the same shadow, and no border, as the thing's own
    /// edge is the pop-up's.
    const ONE_THING: Self = Self {
        border: 0.0,
        ..Self::POPUP
    };

    /// The room round the box that the shadow is drawn in. It is outside the
    /// surface: what places the box keeps it free.
    pub fn room(self) -> Padding {
        Padding::new(self.blur)
            .top(self.blur - self.down)
            .bottom(self.blur + self.down)
    }

    /// How strongly the border is in the colour of the theme's text
    const BORDER_STRENGTH: f32 = 0.12;
}

/// The corners of a box, by which of the theme's radii they have. Whatever has a box of
/// its own draws it by this value and says the same of itself
/// ([`Leaf::corners`](crate::view::Leaf::corners)), so a pop-up that holds it alone has
/// its shape ([`popup_surface::holding`](crate::popup_surface::holding)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corners {
    /// Square: a page, which fills what it is in.
    Square,
    /// The theme's small radius, as COSMIC's own cards and lists have.
    Small,
    /// The theme's middle radius, as a dropdown has.
    Medium,
    /// The theme's largest, which makes a pill of what is a control high: a button's.
    Round,
    /// Of these radii, from the top left clockwise: those of a thing that is content and
    /// not the interface's.
    Of([f32; 4]),
}

impl Corners {
    /// The radius of each corner in `theme`, from the top left clockwise.
    pub fn radius(self, theme: &Theme) -> [f32; 4] {
        let cosmic = theme.cosmic();
        match self {
            Self::Square => [0.0; 4],
            Self::Small => cosmic.radius_s(),
            Self::Medium => cosmic.radius_m(),
            Self::Round => cosmic.radius_xl(),
            Self::Of(radius) => radius,
        }
    }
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
    /// The line round the box, inside its edge: the contour, or else the
    /// border of a surface that is raised. Its corners are the box's.
    pub border: Option<(Color, f32)>,
    /// The shadow of a surface that is raised.
    pub shadow: Shadow,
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

/// What lies over a window under something that covers it, a dialog: the theme's shade,
/// which the shadow of what is raised is in too.
pub(crate) fn shade(theme: &Theme) -> Color {
    theme.cosmic().shade.into()
}

/// The corners of a neutral surface with an optional contour ([`contoured`]).
pub(crate) const CONTOURED_CORNERS: Corners = Corners::Small;

/// The corners of a meaning's surface ([`of_meaning`]).
pub(crate) const MEANING_CORNERS: Corners = Corners::Small;

/// The colours of a neutral surface `tone` with an optional meaning `contour`
/// (in logical pixels, drawn inside the box's edge) and [`CONTOURED_CORNERS`]: used by
/// request cards (elevated surface with a warning contour) and command boxes
/// (inset code well with no contour).
pub(crate) fn contoured(
    tone: household_tones::Surface,
    contour: Option<(Meaning, f32)>,
    theme: &Theme,
) -> Paint {
    let cosmic = theme.cosmic();
    let Filled { fill, on } = filled(tone, theme);
    let mut highlight: Color = cosmic.palette.neutral_5.into();
    highlight.a = HIGHLIGHT;
    let border = contour.map(|(meaning, width)| {
        let tones = crate::meaning::tones(meaning, fill, theme);
        (tones.contour, width)
    });
    Paint {
        fill,
        radius: CONTOURED_CORNERS.radius(theme),
        line: None,
        border,
        shadow: Shadow::default(),
        highlight,
        text: on,
        icon: on,
    }
}

/// The colours of a box that carries `meaning` on `ground` in `theme`: its
/// tinted fill, its 1 px contour inside its edge, small corners, and the
/// colours for text and for icons on it, all from one call to
/// `meaning::tones(meaning, ground, theme)`.
///
/// Unlike [`Surface::paint`], which depends on `theme` alone, this depends on
/// `meaning` and on the `ground` the box lies on. An emphasised notice draws
/// this paint directly; a toast takes it on the pop-up's ground and keeps its
/// own shadow and neutral body colour.
pub fn of_meaning(meaning: Meaning, ground: Color, theme: &Theme) -> Paint {
    let cosmic = theme.cosmic();
    let tones = crate::meaning::tones(meaning, ground, theme);
    let mut highlight: Color = cosmic.palette.neutral_5.into();
    highlight.a = HIGHLIGHT;
    Paint {
        fill: tones.fill,
        radius: MEANING_CORNERS.radius(theme),
        line: None,
        border: Some((tones.contour, Raised::POPUP.border)),
        shadow: Shadow::default(),
        highlight,
        text: tones.text,
        icon: tones.icon,
    }
}

/// The fill of a household surface in `theme`, and what stands on it:
/// `tone` is the household's tone for the surface's place, in the
/// household's arrangement of tones ([`household_tones::Arrangement::A`]).
///
/// This is the one place that says it. Whatever fills a box with a
/// household tone has its colours from here, as a kind's surface has
/// ([`Surface::paint`]), so a change to how a tone is read from a theme is
/// made once.
///
/// The fill is the tone, light or dark as the theme is. A page under a
/// translucent theme keeps the theme's own translucent background
/// instead, as the applications' pages do, so that what is behind the
/// window shows through it. A pop-up is in COSMIC's own colour for a component
/// on its background, as COSMIC's menus are. Every other tone is itself under
/// every theme.
/// What stands on the fill is in the theme's colour for what stands on
/// its background, and in a pop-up on such a component.
pub fn filled(tone: household_tones::Surface, theme: &Theme) -> Filled {
    let cosmic = theme.cosmic();
    let mode = if cosmic.is_dark {
        Mode::Dark
    } else {
        Mode::Light
    };
    let ground = cosmic.background(theme.transparent);
    if tone == household_tones::Surface::Popup {
        return Filled {
            fill: cosmic.bg_component_color().into(),
            on: ground.component.on.into(),
        };
    }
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

/// What a part stands on, as far as it is known: the surface that the nearest holder
/// paints, or else the one that the application said of the view
/// ([`View::standing_on`](crate::view::View::standing_on)).
///
/// It is read as a widget is built ([`Ground::here`]) and kept by what needs it, since
/// nothing tells a widget of it as it is drawn. A view that is built inside another's
/// part has it from there in the same way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ground(Option<household_tones::Surface>);

thread_local! {
    static GROUND: std::cell::Cell<Ground> = const { std::cell::Cell::new(Ground(None)) };
}

impl Ground {
    pub(crate) const POPUP: Self = Self::of(household_tones::Surface::Popup);

    pub(crate) const fn of(surface: household_tones::Surface) -> Self {
        Self(Some(surface))
    }

    /// The ground of what is being built.
    pub(crate) fn here() -> Self {
        GROUND.get()
    }

    /// What is built while the answer lives stands on this.
    pub(crate) fn hold(self) -> impl Drop {
        struct Held(Ground);
        impl Drop for Held {
            fn drop(&mut self) {
                GROUND.set(self.0);
            }
        }
        Held(GROUND.replace(self))
    }

    /// The surface: the page where nobody said.
    pub(crate) fn surface(self) -> household_tones::Surface {
        self.0.unwrap_or(household_tones::Surface::Page)
    }

    /// The colour that a meaning's tones are chosen against: the surface's, or the
    /// theme's container where nobody said.
    pub(crate) fn colour(self, theme: &Theme) -> Color {
        match self.0 {
            Some(surface) => filled(surface, theme).fill,
            None => theme.current_container().base.into(),
        }
    }
}

impl Surface {
    /// A pop-up's, wherever one is drawn ([`Kind::Popup`](crate::spacing::Kind::Popup)).
    pub const POPUP: Self = Self {
        fill: household_tones::Surface::Popup,
        corners: Corners::Small,
        lines: false,
        raised: Some(Raised::POPUP),
    };

    /// A pop-up's that holds one thing, which fills it and has these `corners`: the
    /// pop-up's ground in the shape of the thing, so that nothing behind shows through what
    /// has no fill of its own, and the shadow. The thing is all else that is seen.
    pub(crate) const fn of_one_thing(corners: Corners) -> Self {
        Self {
            corners,
            raised: Some(Raised::ONE_THING),
            ..Self::POPUP
        }
    }

    /// This surface's colours in `theme`.
    ///
    /// The fill, and the colour of the text and the icons inside the
    /// surface, are those of the surface's tone under the theme
    /// ([`filled`]). The lines are in the theme's colour for a divider on
    /// its background, which is the colour COSMIC draws the dividers of
    /// its own lists in. The wash over a highlighted part is a neutral grey
    /// of the theme's, as the wash of a current navigation entry is
    /// (`navigation_style`), so it is seen on a light card and on a dark one.
    /// The border of a surface that is raised is a little of the theme's text
    /// colour, and its shadow is the theme's shade.
    pub fn paint(self, theme: &Theme) -> Paint {
        let cosmic = theme.cosmic();
        let Filled { fill, on } = filled(self.fill, theme);
        let mut highlight: Color = cosmic.palette.neutral_5.into();
        highlight.a = HIGHLIGHT;
        let bordered = self.raised.filter(|raised| raised.border > 0.0);
        let border = bordered.map(|raised| {
            let text: Color = cosmic.on_bg_color().into();
            let a = Raised::BORDER_STRENGTH;
            (Color { a, ..text }, raised.border)
        });
        let shadow = self.raised.map(|raised| Shadow {
            color: shade(theme),
            offset: Vector::new(0.0, raised.down),
            blur_radius: raised.blur,
        });
        Paint {
            fill,
            radius: self.corners.radius(theme),
            line: self
                .lines
                .then(|| cosmic.background(theme.transparent).divider.into()),
            border,
            shadow: shadow.unwrap_or_default(),
            highlight,
            text: on,
            icon: on,
        }
    }
}

impl Paint {
    /// The box's edge: its corners, and the line inside it, where there is one.
    pub(crate) fn edge(&self) -> Border {
        let (color, width) = self.border.unwrap_or((Color::TRANSPARENT, 0.0));
        Border {
            color,
            width,
            radius: self.radius.into(),
        }
    }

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

/// Draws a surface in `bounds`: its fill with its corners, its border and, round
/// `bounds`, its shadow, then the wash over the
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
    let mut quad = |bounds: Rectangle, border: Border, shadow: Shadow, colour: Color| {
        renderer.fill_quad(
            Quad {
                bounds,
                border,
                shadow,
                snap: true,
            },
            Background::Color(colour),
        );
    };
    quad(bounds, paint.edge(), paint.shadow, paint.fill);
    let mut fill = |bounds: Rectangle, radius: [f32; 4], colour: Color| {
        let border = Border {
            radius: radius.into(),
            ..Border::default()
        };
        quad(bounds, border, Shadow::default(), colour);
    };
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
