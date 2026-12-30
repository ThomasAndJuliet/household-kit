// SPDX-License-Identifier: GPL-3.0-only

//! The press round a part (`view_pressed.rs`): the part keeps its stages in it, and
//! the controls in the part are not the press's.

use super::super::part_tests::{block, named};
use super::super::{
    ActionButton, IntoPart, Level, Slider, Switch, View, column, frame, own_root, row, stages,
};
use super::*;
use crate::button::{ButtonLook, paint};
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::{Size, mouse};
use std::time::Instant;

fn press<M>(message: M) -> Pressed<'static, M> {
    Pressed::new("Harbour", message, |state, theme| {
        paint(ButtonLook::Plain, false, None, state, theme)
    })
    .standing(Standing::Opens(true))
}

fn alone<M: Clone + 'static>(part: Part<'static, M>) -> View<'static, M> {
    stages(Vec::<Part<'static, M>>::new(), part)
}

// A name and a value stand beside one another where there is room, and else one
// under the other. The press leaves them the room that a frame of the kind leaves
// them, and all is where it is in the frame: in a kind with a least height too, and
// where what is pressed grows.
#[test]
fn a_part_has_the_stage_in_a_press_that_it_has_in_a_frame() {
    let two = |grows: bool| {
        let parts = || {
            let name = block(100.0, 12.0).named("name");
            let name = if grows { name.grows() } else { name };
            [name, block(60.0, 12.0).named("value")]
        };
        own_root(
            [row(Kind::GroupRelated, parts())],
            column(Kind::RowList, parts()).at(Level::Mild),
        )
    };
    for kind in [Kind::DenseRow, Kind::ListRow, Kind::SettingRow] {
        let needs = 100.0 + 60.0 + Kind::GroupRelated.gap() + kind.inset().x();
        for grows in [false, true] {
            let mut stacked = Vec::new();
            for width in [needs + 80.0, needs, needs - 1.0] {
                let room = Size::new(width, 200.0);
                let boxes = |part: Part<'static, ()>| {
                    let view = alone(part.named("row"));
                    // It is drawn as it was planned
                    assert_eq!(view.problems(&renderer(), room), [], "{kind:?} {width}");
                    view.shown(&renderer(), room).boxes()
                };
                let framed = boxes(frame(kind, two(grows)));
                let pressed = boxes(pressed(two(grows), kind, press(())));
                assert_eq!(pressed, framed, "{kind:?} {width} {grows}");
                let [name, value] = ["row/name", "row/value"].map(|part| named(&pressed, part));
                stacked.push(value.y > name.y);
            }
            assert_eq!(stacked, [false, false, true], "{kind:?} {grows}");
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Row,
    Control,
}

// What is pressed is the control under the pointer or the row, and never both. A
// control that cannot be used does nothing, and the row does nothing for it. Nor
// does a row that cannot be pressed keep a control in it from being used.
#[test]
fn a_control_in_a_press_does_not_set_it_off() {
    let controls = |reason: Option<&'static str>| -> [Part<'static, Sent>; 3] {
        let button = ActionButton::secondary("Remove", Sent::Control).disabled(reason);
        let switch = Switch::new(true, |_| Sent::Control).disabled(reason);
        // Pressed in the middle, it is to have another value
        let slider = Slider::new(0..=10, 1, 0, |_| Sent::Control).disabled(reason);
        [button.into(), switch.called("Lamp"), slider.called("Depth")]
    };
    const CLOSED: Option<&str> = Some("The harbour is closed");
    for (reason, of_the_row) in [(None, None), (CLOSED, None), (None, CLOSED)] {
        for at in 0..3 {
            let row = move || {
                let control = controls(reason).into_iter().nth(at);
                let control = control.map(|control| control.named("control"));
                let name = block(60.0, 12.0).named("name");
                let parts = row(Kind::GroupRelated, [name].into_iter().chain(control));
                pressed(parts, Kind::DenseRow, press(Sent::Row).disabled(of_the_row)).named("row")
            };
            let room = Size::new(400.0, 200.0);
            let boxes = alone(row()).shown(&renderer(), room).boxes();
            let view = move || alone(row()).into();
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            let mut press =
                |part: &str| window.press(&view, named(&boxes, part).center(), mouse::Button::Left);
            let sends = |why_not: Option<&str>, sent| match why_not {
                None => vec![sent],
                Some(_) => vec![],
            };
            let of_the_control = sends(reason, Sent::Control);
            assert_eq!(press("row/control"), of_the_control, "{at}, {reason:?}");
            assert_eq!(press("row/name"), sends(of_the_row, Sent::Row), "{at}");
        }
    }
}
