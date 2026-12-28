// SPDX-License-Identifier: GPL-3.0-only

//! How a text box looks: household rule 25a, "Text boxes come in two
//! kinds" (Juliet, 8 Nov 2026, from `sheets/text-box-look-sheet-*.png`:
//! "the look should move into the shared widget but we have two cases a
//! prominant text box (like the composer) which uses a thicker border width
//! and the accent colour and normal text boxes which should be more
//! subtle"). One place for both boxes: [`crate::text_box::editor`] and
//! [`crate::short_text_box`]'s fields draw by it; apps do not style text
//! boxes themselves.
//!
//! | | at rest | hovered | focused | focused, window behind others |
//! |---|---|---|---|---|
//! | **Prominent** (a window's main input) | 4 px rest colour | as at rest | 4 px accent | 4 px accent faded halfway |
//! | **Normal** (every other box) | 1 px rest colour | 1 px rest colour a step towards the text | 2 px muted accent | 2 px rest colour |
//!
//! Both are rounded at libcosmic's small radius, on the page's colour. A
//! selection kept while the box is unfocused is drawn with the unfocused
//! border, and the tint (rule 6). The colour maths is household-tones'
//! (`rest_border`, `hovered_border`, `faded_accent`, `muted_accent`).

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
    prominent: bool,
    behind: bool,
    accent: Option<Color>,
}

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
            prominent: true,
            ..Self::default()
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
        let (width, color) = match (self.prominent, state) {
            (true, State::Focused) => {
                let accent = self.accent.unwrap_or_else(|| cosmic.accent_color().into());
                let colour = match self.behind {
                    true => opaque(faded_accent(rgba(accent), rgba(rest), srgb(page))),
                    false => accent,
                };
                (PROMINENT_WIDTH, colour)
            }
            (true, _) => (PROMINENT_WIDTH, rest),
            (false, State::Rest) => (NORMAL_WIDTH, rest),
            (false, State::Hovered) => {
                let text: Color = cosmic.on_bg_color().into();
                let on_page = flat(rest, page);
                (
                    NORMAL_WIDTH,
                    opaque(hovered_border(srgb(on_page), srgb(text))),
                )
            }
            (false, State::Focused) => match self.behind {
                true => (NORMAL_FOCUSED_WIDTH, rest),
                false => (NORMAL_FOCUSED_WIDTH, crate::muted_colours(theme).0),
            },
        };
        Border {
            width,
            color,
            radius: cosmic.corner_radii.radius_s.into(),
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

/// The page's colour as a box's background
pub(crate) fn background(theme: &Theme) -> Background {
    Background::Color(page(theme))
}

fn rgba(c: Color) -> household_tones::Srgba {
    household_tones::Srgba::new(c.r, c.g, c.b, c.a)
}

fn srgb(c: Color) -> Srgb {
    Srgb::new(c.r, c.g, c.b)
}

fn colour(c: household_tones::Srgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

fn opaque(c: Srgb) -> Color {
    Color::from_rgb(c.r, c.g, c.b)
}

/// `top` as it shows over `under`
fn flat(top: Color, under: Color) -> Color {
    crate::kept::flat(Background::Color(top), under)
}
