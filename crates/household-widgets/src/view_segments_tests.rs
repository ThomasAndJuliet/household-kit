// SPDX-License-Identifier: GPL-3.0-only

//! The segmented control as a part of a view.

use super::super::part_tests::{boxes_in, named};
use super::super::*;
use super::Segments;
use crate::segmented_control::preferred_part_width;
use crate::spacing::toggle_height;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::mouse;
use std::time::Instant;

fn side(selected: Option<usize>) -> Segments<usize> {
    Segments::new(["Left", "In the middle", "Right"], selected, |index| index)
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
