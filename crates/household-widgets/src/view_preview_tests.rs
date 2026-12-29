// SPDX-License-Identifier: GPL-3.0-only

//! What a preview stands on, and the colours of a scheme.

use super::super::part_tests::{block, boxes_in, named};
use super::super::*;
use super::{Swatches, on_ground};
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::Theme;
use cosmic::iced::{Color, Point};

const RED: Color = Color::from_rgb(1.0, 0.0, 0.0);
const BLUE: Color = Color::from_rgb(0.0, 0.0, 1.0);

/// The pixels of `part`, at the corner of a window
fn drawn(theme: Theme, part: impl Fn() -> Part<'static, ()>) -> impl Fn(Point) -> [u8; 4] {
    const SIDE: usize = 120;
    let view = || stages(Vec::<Part<'static, ()>>::new(), part()).into();
    let room = Size::new(SIDE as f32, SIDE as f32);
    let pixels = Mounted::new(room).under(theme).drawn(&view);
    move |at| {
        let from = 4 * (at.y as usize * SIDE + at.x as usize);
        std::array::from_fn(|channel| pixels[from + channel])
    }
}

// The ground is as large as its part and its own inset, whatever its colour.
#[test]
fn a_ground_is_as_large_as_its_part_and_its_inset() {
    let part: Part<'static, ()> = on_ground(RED, block(50.0, 20.0).named("sample")).named("ground");
    let boxes = boxes_in(&part, 300.0, 100.0);
    let (ground, sample) = (named(&boxes, "ground"), named(&boxes, "ground/sample"));
    assert_eq!(ground.size(), Size::new(74.0, 36.0));
    assert_eq!(sample.position(), Point::new(12.0, 8.0));
    assert_eq!(sample.size(), Size::new(50.0, 20.0));
}

// It is filled with its colour, and its outline is there also where the colour
// is that of what is behind it. Its corners are the theme's small ones unless
// others are said.
#[test]
fn a_ground_has_its_colour_and_always_an_outline() {
    for theme in [Theme::light(), Theme::dark()] {
        let behind: Color = theme.cosmic().bg_color().into();
        let at = drawn(theme.clone(), || on_ground(RED, block(50.0, 20.0)).into());
        assert_eq!(at(Point::new(4.0, 18.0)), [255, 0, 0, 255]);
        let square = |colour| move || on_ground(colour, block(50.0, 20.0)).corners(0.0).into();
        let at = drawn(theme.clone(), square(behind));
        let (outline, inside) = (at(Point::new(0.0, 18.0)), at(Point::new(4.0, 18.0)));
        assert_ne!(outline, inside);
        // Nothing is drawn at 100, 100
        let nothing = at(Point::new(100.0, 100.0));
        assert_ne!(at(Point::new(0.0, 0.0)), nothing, "a square corner");
        let at = drawn(theme, move || on_ground(behind, block(50.0, 20.0)).into());
        assert_eq!(at(Point::new(0.0, 0.0)), nothing, "a round one");
    }
}

// A square for each colour, in their order, a small gap apart. Their number is
// their size, and their colours are not.
#[test]
fn a_scheme_is_a_square_for_each_colour() {
    let swatches = || Swatches::new([RED, BLUE, RED]);
    assert_eq!(check::<(), _>(&swatches(), &renderer()), []);
    let part: Part<'static, ()> = swatches().named("scheme");
    let shown = named(&boxes_in(&part, 300.0, 100.0), "scheme");
    assert_eq!(shown.size(), Size::new(3.0 * 14.0 + 2.0 * 4.0, 14.0));
    let at = drawn(Theme::light(), move || swatches().into());
    let middle = |index: f32| at(Point::new(7.0 + 18.0 * index, 7.0));
    assert_eq!(
        [0.0, 1.0, 2.0].map(middle),
        [[255, 0, 0, 255], [0, 0, 255, 255], [255, 0, 0, 255]]
    );
}
