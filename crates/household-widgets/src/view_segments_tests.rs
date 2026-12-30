// SPDX-License-Identifier: GPL-3.0-only

//! The segmented control as a part of a view.

use super::super::choice::numbered;
use super::super::part_tests::{boxes_in, named};
use super::super::*;
use super::Segments;
use crate::segmented_control::preferred_part_width;
use crate::spacing::toggle_height;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::mouse;
use std::time::Instant;

fn side(selected: Option<usize>) -> Segments<'static, usize> {
    let labels = ["Left", "In the middle", "Right"];
    Segments::new(numbered(labels), selected.as_ref(), |index| index)
}

// It is a toggle high and has the room of its widest label for each, whichever
// is chosen, and a press sends the message of the segment under it.
#[test]
fn it_is_one_size_and_sends_the_message_of_a_segment() {
    let widest = preferred_part_width("In the middle", false);
    for selected in [None, Some(0), Some(1), Some(2)] {
        assert_eq!(check::<usize, _>(&side(selected), &renderer()), []);
        let part: Part<'static, usize> = side(selected).named("side");
        let shown = named(&boxes_in(&part, 600.0, 100.0), "side");
        assert_eq!(shown.height, toggle_height());
        assert!((shown.width - 3.0 * widest).abs() <= 2.0, "{shown:?}");
        let view = move || {
            stages(
                Vec::<Part<'static, usize>>::new(),
                side(selected).named("side"),
            )
            .into()
        };
        for index in (0..3_u8).filter(|index| Some(usize::from(*index)) != selected) {
            let mut window = Mounted::new(Size::new(600.0, 100.0));
            window.frame(&view, Instant::now());
            let mut at = shown.center();
            at.x = shown.x + shown.width * (f32::from(index) + 0.5) / 3.0;
            let sent = window.press(&view, at, mouse::Button::Left);
            assert_eq!(sent, [usize::from(index)]);
        }
    }
}

// The one that is chosen is drawn as chosen and no other is; and where the choice
// is none, or one that is not there, none is.
#[test]
fn it_shows_which_is_chosen() {
    let drawn = |selected| {
        let view = move || {
            let side = side(selected).fixed();
            stages(Vec::<Part<'static, usize>>::new(), side).into()
        };
        Mounted::new(Size::new(600.0, 60.0)).drawn(&view)
    };
    let part: Part<'static, usize> = side(None).fixed().named("side");
    let shown = named(&boxes_in(&part, 600.0, 60.0), "side");
    let none = drawn(None);
    // Over the words, in the middle of each
    let colour = |picture: &[u8], index: u8| {
        let x = shown.x + shown.width * (f32::from(index) + 0.5) / 3.0;
        let at = ((shown.y as usize + 3) * 600 + x as usize) * 4;
        picture[at..at + 4].to_vec()
    };
    for chosen in 0..3_u8 {
        let picture = drawn(Some(usize::from(chosen)));
        for index in 0..3 {
            let is_as_none = colour(&picture, index) == colour(&none, index);
            assert_eq!(is_as_none, index != chosen, "{index} with {chosen}");
        }
    }
    assert!(drawn(Some(3)) == none);
}
