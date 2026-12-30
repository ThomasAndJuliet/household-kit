// SPDX-License-Identifier: GPL-3.0-only

//! The switch as a part of a view (`view_switch.rs`): a leaf that may be
//! kept by value, fixed at the track's size, that sends its message when
//! it is pressed in a view.

use super::part_tests::{block, boxes_in, named};
use super::review_tests::click;
use super::*;
use crate::spacing::toggle_height;
use crate::test_renderer::renderer;
use crate::text_style::tests::WithInterfaceSize;
use cosmic::iced::{Point, Size, mouse};

// A switch's size is a function of its value: it may be kept by value, on
// or off, enabled or not (`check`).
#[test]
fn the_switch_may_be_kept_by_value() {
    let renderer = renderer();
    for switch in [
        Switch::new(true, |_| 1_u8),
        Switch::new(false, |_| 1),
        Switch::new(true, |_| 1).disabled("It is foggy"),
        Switch::new(false, |_| 1).disabled("It is foggy"),
    ] {
        assert_eq!(check::<u8, _>(&switch, &renderer), [], "{switch:?}");
    }
}

// It is its track: a toggle high and twice as wide at every interface
// size, whatever it shows, and fixed, so beside a part that grows it
// stands at the end of the row, and in a room narrower than the two it is
// not squeezed.
#[test]
fn a_switch_is_a_fixed_leaf_of_the_tracks_size() {
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        let track = Size::new(2.0 * toggle_height(), toggle_height());
        for switch in [
            Switch::new(true, |_| ()),
            Switch::new(false, |_| ()).disabled("It is foggy"),
        ] {
            let beside: Part<'static, ()> = row(
                Kind::GroupRelated,
                [
                    block(100.0, 10.0)
                        .named("label")
                        .shrinks_to(measures::LABEL)
                        .grows(),
                    switch.clone().named("switch"),
                ],
            );
            let found = boxes_in(&beside, 400.0, 200.0);
            let shown = named(&found, "switch");
            assert_eq!(shown.size(), track, "{size:?}");
            assert_eq!(shown.x, 400.0 - track.width, "{size:?}");
            // Its words: fixed, by its own answer.
            let width = <Switch<()> as Leaf<'_, ()>>::width(&switch);
            assert_eq!(width, Width::Fixed);
        }
    }
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    assert_eq!(
        Size::new(2.0 * toggle_height(), toggle_height()),
        Size::new(52.0, 26.0)
    );
}

// A press on a switch in a view sends the switch's message, once, and the
// pointer over it has the shape of a thing that can be pressed. A switch
// that cannot be turned sends nothing.
#[test]
fn a_press_on_a_switch_in_a_view_sends_its_message() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let room = Size::new(400.0, 200.0);
    let view = |switch: Switch<u8>| -> Element<'static, u8> {
        stages(
            Vec::<Part<'static, u8>>::new(),
            row(
                Kind::GroupRelated,
                [
                    block(100.0, 10.0).named("label").grows(),
                    switch.named("switch"),
                ],
            ),
        )
        .into()
    };
    // The switch is at the end of the row: its middle.
    let at = Point::new(400.0 - 26.0, 13.0);
    let (sent, shape) = click(view(Switch::new(false, |_| 7)), room, at);
    assert_eq!(sent, [7]);
    assert_eq!(shape, mouse::Interaction::Pointer);
    assert_eq!(click(view(Switch::new(true, |_| 8)), room, at).0, [8]);
    // Beside the switch nothing is pressed.
    assert_eq!(
        click(
            view(Switch::new(false, |_| 7)),
            room,
            Point::new(100.0, 13.0)
        )
        .0,
        Vec::<u8>::new()
    );
    let (sent, shape) = click(
        view(Switch::new(true, |_| 9).disabled("It is foggy")),
        room,
        at,
    );
    assert_eq!(sent, Vec::<u8>::new());
    assert_ne!(shape, mouse::Interaction::Pointer);
}
