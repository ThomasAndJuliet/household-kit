// SPDX-License-Identifier: GPL-3.0-only

//! Success, a warning and a failure, as the widgets show them: the tones that
//! household-tones chooses ([`household_tones::Meaning`]) among those of the
//! theme that is drawn in.
//!
//! The fill of a destructive button is no tone of meaning. It is the theme's
//! own button colour, as the fill of a primary button is.

use crate::forward::InChild;
use crate::look::{opaque, srgb};
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Color, Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, cosmic_theme::palette::Srgba};
use household_tones::{InTheme, Meaning, ShareTone, ThemeColours};

/// [`household_tones::Tones`] as the toolkit has colours
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tones {
    pub(crate) text: Color,
    pub(crate) icon: Color,
    pub(crate) contour: Color,
    pub(crate) fill: Color,
}

/// The spoken name of `meaning` for assistive technology and icon tips: one
/// wording across toasts and notices so a meaning is never called two things.
pub(crate) fn name(meaning: Meaning) -> &'static str {
    match meaning {
        Meaning::Success => "Done",
        Meaning::Warning => "Warning",
        Meaning::Failure => "Failed",
    }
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

/// The window's container ground: what subtle notices and text entry statuses
/// choose their meaning tones against.
pub(crate) fn window_ground(theme: &Theme) -> Color {
    theme.current_container().base.into()
}

/// A pop-up's ground: what toasts choose their meaning tones against.
pub(crate) fn popup_ground(theme: &Theme) -> Color {
    crate::surface::Surface::POPUP.paint(theme).fill
}

/// The colour for a [`ShareTone`] on `ground` in `theme`: the theme's accent
/// text colour below 75 %, warning from 75 %, failure from 95 %.
pub(crate) fn share_colour(tone: ShareTone, ground: Color, theme: &Theme) -> Color {
    match tone.meaning() {
        Some(meaning) => tones(meaning, ground, theme).icon,
        None => theme.cosmic().accent_text_color().into(),
    }
}

/// Neutral track fill shared by horizontal bars (`Gauge::bar`) and pending
/// plan steps (`PlanSteps`). Light keeps the theme's pressed icon-button
/// neutral; dark uses `palette.neutral_5` (the neutral the kit already draws
/// for progress-bar tracks and neutral washes on dark panels, where
/// `icon_button.pressed` is darker than a card).
pub(crate) fn track_colour(theme: &Theme) -> Color {
    let cosmic = theme.cosmic();
    if cosmic.is_dark {
        cosmic.palette.neutral_5.into()
    } else {
        cosmic.icon_button.pressed.into()
    }
}

/// Draws `content` with the theme's text and icon tones for `meaning` on
/// `ground(theme)`: one place for notices, toasts and text entry statuses.
pub(crate) fn tinted<'a, Message: 'a>(
    meaning: Meaning,
    ground: fn(&Theme) -> Color,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    inked(content, move |theme, holder| {
        let tones = tones(meaning, ground(theme), theme);
        renderer::Style {
            icon_color: tones.icon,
            text_color: tones.text,
            scale_factor: holder.scale_factor,
        }
    })
}

/// Draws `content` with the inks that `ink` makes of the theme and of the
/// inks it would have from its holder.
pub(crate) fn inked<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    ink: impl Fn(&Theme, &renderer::Style) -> renderer::Style + 'a,
) -> Element<'a, Message> {
    Element::new(Inked {
        content: content.into(),
        ink,
    })
}

struct Inked<'a, Message, Ink> {
    content: Element<'a, Message>,
    ink: Ink,
}

impl<Message, Ink> Widget<Message, Theme, Renderer> for Inked<'_, Message, Ink>
where
    Ink: Fn(&Theme, &renderer::Style) -> renderer::Style,
{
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
        let style = (self.ink)(theme, style);
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            &style,
            layout,
            cursor,
            viewport,
        );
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
