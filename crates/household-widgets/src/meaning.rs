// SPDX-License-Identifier: GPL-3.0-only

//! Success, a warning and a failure, as the widgets show them: the tones that
//! household-tones chooses ([`household_tones::Meaning`]) among those of the
//! theme that is drawn in.
//!
//! The fill of a destructive button is no tone of meaning. It is the theme's
//! own button colour, as the fill of a primary button is.

use crate::look::{opaque, srgb};
use cosmic::iced::Color;
use cosmic::{Theme, cosmic_theme::palette::Srgba};
use household_tones::{InTheme, Meaning, ThemeColours};

/// [`household_tones::Tones`] as the toolkit has colours
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tones {
    pub(crate) text: Color,
    pub(crate) icon: Color,
    pub(crate) contour: Color,
    pub(crate) fill: Color,
}

/// The tones of `meaning` on `ground` in `theme`. Of a ground that lets what is
/// behind the window through, the colour is taken as if it were opaque
pub(crate) fn tones(meaning: Meaning, ground: Color, theme: &Theme) -> Tones {
    let tones = meaning.tones(srgb(ground), &of_theme(theme));
    Tones {
        text: opaque(tones.text),
        icon: opaque(tones.icon),
        contour: opaque(tones.contour),
        fill: opaque(tones.fill),
    }
}

/// What `theme` has for each meaning: its own colour, then the two of its
/// palette, the bright one (which is COSMIC's own choice where a person made
/// none) and the accent of that hue
fn of_theme(theme: &Theme) -> ThemeColours {
    let cosmic = theme.cosmic();
    let palette = &cosmic.palette;
    let colour = |colour: Srgba| srgb(colour.into());
    let tones = |own, bright, accent| InTheme {
        own: colour(own),
        others: [colour(bright), colour(accent)],
    };
    ThemeColours {
        success: tones(
            cosmic.success_text_color(),
            palette.bright_green,
            palette.accent_green,
        ),
        warning: tones(
            cosmic.warning_text_color(),
            palette.bright_orange,
            palette.accent_orange,
        ),
        failure: tones(
            cosmic.destructive_text_color(),
            palette.bright_red,
            palette.accent_red,
        ),
    }
}
