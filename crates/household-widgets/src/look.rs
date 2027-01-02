// SPDX-License-Identifier: GPL-3.0-only

//! How a text box looks: household rule 25a, "Text boxes come in two kinds" (8
//! Nov 2026). A prominent one, such as the composer, has a thicker border in
//! the accent colour; a normal one is more subtle. One place for both boxes:
//! [`crate::text_box::editor`] and [`crate::view::TextEntry`] draw by it; apps do not style text boxes themselves.
//!
//! | | at rest | hovered | focused | focused, window behind others |
//! |---|---|---|---|---|
//! | **Prominent** (a window's main input) | 4 px rest colour | as at rest | 4 px accent | 4 px accent faded halfway |
//! | **Normal** (every other box) | 1 px rest colour | 1 px rest colour a step towards the text | 2 px muted accent | 2 px rest colour |
//!
//! A normal box can be one whose border is not seen at rest
//! ([`Look::borderless_at_rest`]): for words that are mostly read, and are edited where they
//! stand. Its fill is then not seen either, as the words would stand on a pale box where the
//! ground is a card. In every other state it is a normal box, and nothing in it moves.
//!
//! Both are rounded at libcosmic's small radius, on the page's colour. A
//! selection kept while the box is unfocused is drawn with the unfocused
//! border, and the tint (rule 6). The colour maths is household-tones'
//! (`rest_border`, `hovered_border`, `faded_accent`, `muted_accent`).

use crate::surface::Corners;
use cosmic::Theme;
use cosmic::iced::{Background, Border, Color};
use household_tones::{FixedRole, Mode, Srgb, faded_accent, hovered_border, rest_border};

/// Which of the two kinds of text box, and whether its window is behind
/// others. Only the app knows the second, per window, so it says so per
/// box as it builds each window's view ([`Look::behind`]); and libcosmic
/// draws every window in the theme of the window in front, so an app whose
/// windows have accents of their own says the box's own ([`Look::accent`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    kind: Kind,
    behind: bool,
    accent: Option<Color>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Normal,
    BorderlessAtRest,
    Prominent,
}

/// The corners of every text box
pub(crate) const CORNERS: Corners = Corners::Small;

/// A box's state, as its border shows it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Rest,
    Hovered,
    Focused,
}

impl Look {
    /// A normal text box: every box but a window's main input
    pub fn normal() -> Self {
        Self::default()
    }

    /// The prominent text box: a window's main input (the terminal's
    /// prompt, a chat's message box)
    pub fn prominent() -> Self {
        Self {
            kind: Kind::Prominent,
            ..Self::default()
        }
    }

    /// A normal text box of which nothing but its words is seen at rest: neither its border
    /// nor its fill. Hovered and focused it is as any other normal box, its words where they
    /// were. The box needs a placeholder: while it is empty nothing else of it is seen at
    /// rest, and a look does not know what is in its box, so nothing reports that it has none.
    pub fn borderless_at_rest() -> Self {
        Self {
            kind: Kind::BorderlessAtRest,
            ..Self::default()
        }
    }

    /// What the box is filled with in `state`: the page's colour, or nothing where the box
    /// is not seen
    pub(crate) fn fill(self, theme: &Theme, state: State) -> Color {
        match (self.kind, state) {
            (Kind::BorderlessAtRest, State::Rest) => Color::TRANSPARENT,
            _ => page(theme),
        }
    }

    /// Whether the box's window is behind others
    pub fn behind(self, behind: bool) -> Self {
        Self { behind, ..self }
    }

    /// The accent of the box's own window, where the theme it is drawn in
    /// is another window's: a prominent box focuses in it, or fades it
    pub fn accent(self, accent: Color) -> Self {
        Self {
            accent: Some(accent),
            ..self
        }
    }

    /// The thickest border this box ever draws, in any state: what a
    /// container's inset round the box must be at least (household padding
    /// system, section 4a). A border is part of its box, drawn inside its
    /// edge and taking no layout room, so a border that thickens with state
    /// (a focused box's 2 px, a prominent box's 4 px) never moves what is
    /// inside, provided the inset is this much or more
    pub fn thickest_border(self, theme: &Theme) -> f32 {
        [State::Rest, State::Hovered, State::Focused]
            .into_iter()
            .map(|state| self.border(theme, state).width)
            .fold(0.0, f32::max)
    }

    /// The box's border in `state`, for an app's tests to say what it
    /// expects
    pub fn border(self, theme: &Theme, state: State) -> Border {
        let cosmic = theme.cosmic();
        let page = page(theme);
        let rest = colour(rest_border(
            rgba(cosmic.bg_divider().into()),
            cosmic.is_dark,
        ));
        let (width, color) = match (self.kind, state) {
            (Kind::Prominent, State::Focused) => {
                let accent = self.accent.unwrap_or_else(|| cosmic.accent_color().into());
                let colour = match self.behind {
                    true => opaque(faded_accent(rgba(accent), rgba(rest), srgb(page))),
                    false => accent,
                };
                (PROMINENT_WIDTH, colour)
            }
            (Kind::Prominent, _) => (PROMINENT_WIDTH, rest),
            (Kind::BorderlessAtRest, State::Rest) => (0.0, Color::TRANSPARENT),
            (Kind::Normal, State::Rest) => (NORMAL_WIDTH, rest),
            (Kind::Normal | Kind::BorderlessAtRest, State::Hovered) => {
                let text: Color = cosmic.on_bg_color().into();
                let on_page = flat(rest, page);
                (
                    NORMAL_WIDTH,
                    opaque(hovered_border(srgb(on_page), srgb(text))),
                )
            }
            (Kind::Normal | Kind::BorderlessAtRest, State::Focused) => match self.behind {
                true => (NORMAL_FOCUSED_WIDTH, rest),
                false => (NORMAL_FOCUSED_WIDTH, crate::muted_colours(theme).0),
            },
        };
        Border {
            width,
            color,
            radius: CORNERS.radius(theme).into(),
        }
    }
}

// The widths of a text box's border, in pixels: the table at the head of
// this module. A border's width is not a space. It is part of its box,
// drawn inside the box's edge, and takes no room from what is inside, so
// these are numbers of their own and no steps of the spacing scale
// (`crate::spacing`), though the prominent box's is as much as the scale's
// smallest step.

/// The prominent box's border, in every state
const PROMINENT_WIDTH: f32 = 4.0;
/// A normal box's border at rest and hovered
const NORMAL_WIDTH: f32 = 1.0;
/// A normal box's border while it is focused, in front or behind others
const NORMAL_FOCUSED_WIDTH: f32 = 2.0;

/// What a text box's field is filled with: the page's colour (rule 25d's
/// light tone), or a translucent theme's own background
pub(crate) fn page(theme: &Theme) -> Color {
    let cosmic = theme.cosmic();
    if theme.transparent {
        return cosmic.background(true).base.into();
    }
    opaque(FixedRole::Light.tone(mode(theme)))
}

/// The mode the theme is in, for the household's tones
fn mode(theme: &Theme) -> Mode {
    match theme.cosmic().is_dark {
        true => Mode::Dark,
        false => Mode::Light,
    }
}

/// The colour of words and symbols on the page that cannot act now: the
/// page's text colour, faded ([`fade`](crate::button::fade)). A disabled
/// Icon button's icon has it, a disabled switch's label, and the divider of
/// a split button whose look has no fill
pub(crate) fn disabled_text(theme: &Theme) -> Color {
    crate::button::fade(theme.cosmic().on_bg_color().into(), page(theme))
}

/// The household's dark grey ([`FixedRole::Dark`], the design's
/// `grey/text-body`) for the mode the theme is in: a menu row's shortcut
/// and the outline of a keyboard target
pub(crate) fn dark_grey(theme: &Theme) -> Color {
    opaque(FixedRole::Dark.tone(mode(theme)))
}

fn rgba(c: Color) -> household_tones::Srgba {
    household_tones::Srgba::new(c.r, c.g, c.b, c.a)
}

pub(crate) fn srgb(c: Color) -> Srgb {
    Srgb::new(c.r, c.g, c.b)
}

fn colour(c: household_tones::Srgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

pub(crate) fn opaque(c: Srgb) -> Color {
    Color::from_rgb(c.r, c.g, c.b)
}

/// `top` as it shows over `under`
fn flat(top: Color, under: Color) -> Color {
    crate::kept::flat(Background::Color(top), under)
}
