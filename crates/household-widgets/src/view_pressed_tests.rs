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
use cosmic::iced::{Event, Point, Size, mouse};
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

/// A button, a switch and a slider, which cannot be used where there is a `reason`
fn controls(reason: Option<&'static str>) -> [Part<'static, Sent>; 3] {
    let button = ActionButton::secondary("Remove", Sent::Control).disabled(reason);
    let switch = Switch::new(true, |_| Sent::Control).disabled(reason);
    // Pressed in the middle, it is to have another value
    let slider = Slider::new(0..=10, 1, 0, |_| Sent::Control).disabled(reason);
    [button.into(), switch.called("Lamp"), slider.called("Depth")]
}

const CLOSED: Option<&str> = Some("The harbour is closed");
const ROOM: Size = Size::new(400.0, 200.0);

/// A row that is pressed, with a name and the control `at` in it, each of the two
/// with the reason why it cannot be used, or none
fn a_row(
    at: usize,
    of_the_control: Option<&'static str>,
    of_the_row: Option<&'static str>,
) -> Part<'static, Sent> {
    let control = controls(of_the_control).into_iter().nth(at);
    let control = control.map(|control| control.named("control"));
    let name = block(60.0, 12.0).named("name");
    let parts = row(Kind::GroupRelated, [name].into_iter().chain(control));
    pressed(parts, Kind::DenseRow, press(Sent::Row).disabled(of_the_row)).named("row")
}

// What is pressed is the control under the pointer or the row, and never both. A
// control that cannot be used does nothing, and the row does nothing for it. Nor
// does a row that cannot be pressed keep a control in it from being used.
#[test]
fn a_control_in_a_press_does_not_set_it_off() {
    for (reason, of_the_row) in [(None, None), (CLOSED, None), (None, CLOSED)] {
        for at in 0..3 {
            let row = move || a_row(at, reason, of_the_row);
            let boxes = alone(row()).shown(&renderer(), ROOM).boxes();
            let view = move || alone(row()).into();
            let mut window = Mounted::new(ROOM);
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

// The shape of the pointer says what a press there would do: over a control it is
// the control's own, in a row that cannot be pressed too, and over one that cannot
// be used it is the plain one. There the row is not lit either.
#[test]
fn the_pointer_over_a_control_in_a_press_is_the_controls() {
    use mouse::Interaction::{Grab, Grabbing, None as Plain, Pointer};
    for (reason, of_the_row) in [(None, None), (CLOSED, None), (None, CLOSED)] {
        for (at, own) in [Pointer, Pointer, Grab].into_iter().enumerate() {
            let what = format!("control {at}, {reason:?}, the row {of_the_row:?}");
            let row = move || a_row(at, reason, of_the_row);
            let boxes = alone(row()).shown(&renderer(), ROOM).boxes();
            let [control, name] = ["row/control", "row/name"].map(|part| named(&boxes, part));
            let view = move || alone(row()).into();
            let mut window = Mounted::new(ROOM);
            window.frame(&view, Instant::now());
            let or_plain = |shape, why_not: Option<&str>| match why_not {
                None => shape,
                Some(_) => Plain,
            };
            let of_the_name = or_plain(Pointer, of_the_row);
            assert_eq!(window.shape_at(&view, name.center()), of_the_name, "{what}");
            let lit = window.drawn(&view);
            let of_the_control = or_plain(own, reason);
            let over = window.shape_at(&view, control.center());
            assert_eq!(over, of_the_control, "{what}");
            if reason.is_some() {
                let over = window.drawn(&view);
                window.point(&view, Point::new(ROOM.width - 1.0, ROOM.height - 1.0));
                let at_rest = window.drawn(&view);
                assert!(lit != at_rest, "the row is lit over its name, {what}");
                assert!(over == at_rest, "and not over the control, {what}");
            } else if own == Grab {
                let down = mouse::Event::ButtonPressed(mouse::Button::Left);
                window.send(&view, &[Event::Mouse(down)]);
                let held = window.shape_at(&view, name.center());
                assert_eq!(held, Grabbing, "{what}");
            }
        }
    }
}
