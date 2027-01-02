// SPDX-License-Identifier: GPL-3.0-only

//! What a person sees of the surface under a part that has a meaning (`surface::Ground`):
//! its tones are chosen against that surface, a card that holds the part or the panel
//! that the view was told of. Each part reads the surface for itself as it is built, so
//! each is in the table.

use super::surface_tests::bytes;
use super::*;
use crate::meaning::tones;
use crate::short_text_box::ShortTextBox;
use crate::spacing::control_height;
use crate::surface::filled;
use crate::window::fixture::Mounted;
use cosmic::cosmic_theme::palette::{Srgb, Srgba};
use cosmic::iced::{Color, Size};
use household_tones::{Meaning, Share, Surface};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

const ROOM: Size = Size::new(240.0, 120.0);
const STATUS: &str = "a field's status";

pub(super) type Made = fn() -> Part<'static, ()>;

static STEPS: LazyLock<[PlanStep<'static>; 1]> = LazyLock::new(|| [PlanStep::done("Dig the bed")]);

fn full(percent: f64) -> Share {
    Share::of(percent, 100.0).expect("a share")
}

pub(super) const PARTS: [(&str, Meaning, Made); 6] = [
    ("a quiet notice", Meaning::Warning, || {
        Notice::new(Meaning::Warning, "Frost tonight").into_part()
    }),
    ("a ring", Meaning::Failure, || {
        Gauge::ring(full(100.0), "Water").into_part()
    }),
    ("a bar", Meaning::Warning, || {
        Gauge::bar(full(80.0), "Water").into_part()
    }),
    ("a failure count", Meaning::Failure, || {
        Tally::new(9).failed(2).into_part(false)
    }),
    ("a finished step", Meaning::Success, || {
        PlanSteps::new(&*STEPS, true, ()).into_part()
    }),
    (STATUS, Meaning::Failure, || {
        let typed: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::new()));
        let status = Status::failure("That name is taken");
        TextEntry::new(typed, |_| ()).status(status).called("Name")
    }),
];

/// A light theme with a white window, whose own tones of meaning read on white and on
/// the page and not on a card or a side panel. There its palette's stand for them.
fn telling() -> cosmic::Theme {
    let colour = |r, g, b| Srgba::from(Srgb::<u8>::new(r, g, b).into_format::<f32>());
    let builder = cosmic::cosmic_theme::ThemeBuilder::light();
    let mut theme = builder.bg_color(colour(255, 255, 255)).build();
    for own in [
        &mut theme.success,
        &mut theme.warning,
        &mut theme.destructive,
    ] {
        own.base = colour(16, 136, 208);
    }
    let palette = &mut theme.palette;
    for bright in [
        &mut palette.bright_green,
        &mut palette.bright_orange,
        &mut palette.bright_red,
    ] {
        *bright = colour(160, 0, 48);
    }
    cosmic::Theme::custom(Arc::new(theme))
}

/// Whether `pixel` is `tone` over `under`, and at least half of it: the strokes of small
/// words do not fill a pixel.
fn is_half(pixel: [u8; 4], tone: [u8; 4], under: [u8; 4]) -> bool {
    (50..=100).any(|percent| {
        let mixed =
            |i: usize| (u32::from(tone[i]) * percent + u32::from(under[i]) * (100 - percent)) / 100;
        (0..3).all(|i| u32::from(pixel[i]).abs_diff(mixed(i)) <= 3)
    })
}

#[test]
fn each_part_with_a_meaning_has_the_tones_for_the_surface_that_it_stands_on() {
    let theme = telling();
    let on = |meaning, ground: Color| bytes(tones(meaning, ground, &theme).text);
    let window_ground = theme.current_container().base.into();
    let mut wrong = Vec::new();
    for (name, meaning, part) in PARTS {
        for surface in [Surface::Card, Surface::SidePanel] {
            let view = || -> Element<'static, ()> {
                let alone = Vec::<Part<()>>::new();
                match surface {
                    Surface::Card => stages(alone, frame(Kind::Card, part())).into(),
                    _ => stages(alone, part()).standing_on(surface).into(),
                }
            };
            let mut window = Mounted::new(ROOM).under(theme.clone());
            window.frame(&view, Instant::now());
            let pixels = window.drawn(&view);
            // The application paints a side panel, so that here the window is under it.
            let (under, inset) = match surface {
                Surface::Card => (filled(surface, &theme).fill, Kind::Card.inset().top),
                _ => (window_ground, 0.0),
            };
            // The line round a field's box is chosen against the box's own fill, which
            // it is on. The status is under the box.
            let above = match name {
                STATUS => inset + control_height(),
                _ => 0.0,
            };
            let above = above.ceil() as usize * ROOM.width as usize;
            let drawn = pixels.as_chunks::<4>().0.iter().skip(above);
            let is_drawn = |tone| drawn.clone().any(|p| is_half(*p, tone, bytes(under)));
            let right = on(meaning, filled(surface, &theme).fill);
            let others = [window_ground, filled(Surface::Page, &theme).fill];
            let others = others.map(|ground| on(meaning, ground));
            assert!(
                !others.contains(&right),
                "the theme tells the grounds apart"
            );
            if !is_drawn(right) || others.into_iter().any(is_drawn) {
                wrong.push((name, surface));
            }
        }
    }
    assert_eq!(wrong, []);
}
