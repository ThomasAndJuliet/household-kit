// SPDX-License-Identifier: GPL-3.0-only

//! The press round a part (`view_pressed.rs`): the part keeps its stages in it, and
//! the controls in the part are not the press's.

use super::super::part_tests::{block, named};
use super::super::{
    ActionButton, IntoPart, Kind, Level, Slider, Switch, View, column, frame, own_root, row, stages,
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
    for kind in [Kind::DenseRow, Kind::Sample, Kind::SettingRow] {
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

#[derive(Clone, Debug, PartialEq)]
enum RowSent {
    Open,
    Select(RowSelect),
    Toggle,
}

// Ctrl+click sends Toggle and Shift+click sends Range on both active and
// passive rows; plain click activates only active rows; disabled sends nothing.
#[test]
fn ctrl_and_shift_clicks_select_active_and_passive_rows() {
    use cosmic::iced::keyboard::{self, Modifiers};
    for (passive, disabled) in [(false, false), (true, false), (false, true), (true, true)] {
        let make = move || {
            let name = block(100.0, 20.0).named("name");
            let look = |state, theme: &Theme| paint(ButtonLook::Plain, false, None, state, theme);
            let mut p = if passive {
                Pressed::passive("Harbour", look)
            } else {
                Pressed::new("Harbour", RowSent::Open, look)
            }
            .selects(RowSent::Select);
            if disabled {
                p = p.disabled("Offline");
            }
            pressed(name, Kind::DenseRow, p).named("row")
        };
        let boxes = alone(make()).shown(&renderer(), ROOM).boxes();
        let center = named(&boxes, "row").center();
        let view = move || alone(make()).into();
        let mut window = Mounted::new(ROOM);
        window.frame(&view, Instant::now());

        let expected_plain = if !passive && !disabled {
            vec![RowSent::Open]
        } else {
            vec![]
        };
        assert_eq!(
            window.press(&view, center, mouse::Button::Left),
            expected_plain,
            "plain passive={passive} disabled={disabled}"
        );

        let expected_ctrl = if !disabled {
            vec![RowSent::Select(RowSelect::Toggle)]
        } else {
            vec![]
        };
        window.send(
            &view,
            &[Event::Keyboard(keyboard::Event::ModifiersChanged(
                Modifiers::CTRL,
            ))],
        );
        assert_eq!(
            window.press(&view, center, mouse::Button::Left),
            expected_ctrl,
            "ctrl passive={passive} disabled={disabled}"
        );

        let expected_shift = if !disabled {
            vec![RowSent::Select(RowSelect::Range)]
        } else {
            vec![]
        };
        window.send(
            &view,
            &[Event::Keyboard(keyboard::Event::ModifiersChanged(
                Modifiers::SHIFT,
            ))],
        );
        assert_eq!(
            window.press(&view, center, mouse::Button::Left),
            expected_shift,
            "shift passive={passive} disabled={disabled}"
        );
    }
}

/// Reads the RGBA pixels inside `rect` from a framebuffer of size `room`.
fn pixels_in(rgba: &[u8], room: Size, rect: cosmic::iced::Rectangle) -> Vec<u8> {
    let w = room.width as usize;
    let x0 = (rect.x.floor().max(0.0) as usize).min(w);
    let x1 = (rect.x + rect.width).ceil().clamp(0.0, room.width) as usize;
    let y0 = (rect.y.floor().max(0.0) as usize).min(room.height as usize);
    let y1 = (rect.y + rect.height).ceil().clamp(0.0, room.height) as usize;
    let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 {
        let start = (y * w + x0) * 4;
        let end = (y * w + x1) * 4;
        if let Some(slice) = rgba.get(start..end) {
            out.extend_from_slice(slice);
        }
    }
    out
}

// A hover/focus-revealed control keeps its layout room, is genuinely absent in
// its own box at rest (comparing a row with the hidden control against one
// with an empty space of the same size), appears in its box on row hover and
// on focus inside the row, and stays reachable by Tab and Enter.
#[test]
fn reveal_on_row_keeps_room_and_shows_on_hover_or_focus() {
    use cosmic::iced::keyboard::key::Named;
    let make = |with_toggle: bool| {
        let name = block(100.0, 20.0).named("name");
        let toggle: Part<'static, RowSent> = if with_toggle {
            reveal_on_row(
                ActionButton::secondary("Star", RowSent::Toggle).named("toggle"),
                false,
            )
        } else {
            let measured = alone(ActionButton::secondary("Star", RowSent::Toggle).named("t"))
                .shown(&renderer(), ROOM)
                .boxes();
            let sz = named(&measured, "t").size();
            block(sz.width, sz.height).named("toggle")
        };
        let parts = row(Kind::DenseRow, [name, toggle]);
        let p = Pressed::new("Harbour", RowSent::Open, |state, theme| {
            paint(ButtonLook::Plain, false, None, state, theme)
        })
        .reveals();
        pressed(parts, Kind::DenseRow, p).named("row")
    };
    let boxes = alone(make(true)).shown(&renderer(), ROOM).boxes();
    let toggle_box = named(&boxes, "row/toggle");
    let row_box = named(&boxes, "row");
    assert!(toggle_box.width > 0.0 && toggle_box.height > 0.0);

    // Compare toggle's own box against a row with no toggle at rest, hovered
    // and focused so the row's wash/outline alone cannot fool the test.
    let view_with = move || alone(make(true)).into();
    let view_without = move || alone(make(false)).into();
    let mut with_win = Mounted::new(ROOM);
    let mut without_win = Mounted::new(ROOM);
    with_win.frame(&view_with, Instant::now());
    without_win.frame(&view_without, Instant::now());

    let away = Point::new(ROOM.width - 1.0, ROOM.height - 1.0);
    with_win.point(&view_with, away);
    without_win.point(&view_without, away);
    assert_eq!(
        pixels_in(&with_win.drawn(&view_with), ROOM, toggle_box),
        pixels_in(&without_win.drawn(&view_without), ROOM, toggle_box),
        "hidden toggle must draw nothing in its box at rest"
    );

    // Tab once to row: focus inside row draws the toggle in its box.
    with_win.tab(&view_with, false);
    without_win.tab(&view_without, false);
    assert_ne!(
        pixels_in(&with_win.drawn(&view_with), ROOM, toggle_box),
        pixels_in(&without_win.drawn(&view_without), ROOM, toggle_box),
        "focusing row must draw the toggle in its own box"
    );
    // Second Tab focuses the toggle and Enter activates it.
    with_win.tab(&view_with, false);
    assert_eq!(with_win.key(&view_with, Named::Enter), [RowSent::Toggle]);

    // Hovering over the row draws the toggle in its box and clicking it works.
    with_win.point(&view_with, row_box.center());
    without_win.point(&view_without, row_box.center());
    assert_ne!(
        pixels_in(&with_win.drawn(&view_with), ROOM, toggle_box),
        pixels_in(&without_win.drawn(&view_without), ROOM, toggle_box),
        "hovering row must draw the toggle in its own box"
    );
    assert_eq!(
        with_win.press(&view_with, toggle_box.center(), mouse::Button::Left),
        [RowSent::Toggle]
    );
}

// Finding 2: a press begun on a revealed toggle, slid off the row and released
// ends cleanly; returning to the row or releasing a later outside press over
// the toggle does not fire it.
#[test]
fn hidden_toggle_ends_press_when_released_off_row() {
    let make = || {
        let name = block(100.0, 20.0).named("name");
        let toggle = reveal_on_row(
            ActionButton::secondary("Star", RowSent::Toggle).named("toggle"),
            false,
        );
        let parts = row(Kind::DenseRow, [name, toggle]);
        let p = Pressed::new("Harbour", RowSent::Open, |state, theme| {
            paint(ButtonLook::Plain, false, None, state, theme)
        })
        .reveals();
        pressed(parts, Kind::DenseRow, p).named("row")
    };
    let boxes = alone(make()).shown(&renderer(), ROOM).boxes();
    let toggle_box = named(&boxes, "row/toggle");
    let away = Point::new(ROOM.width - 1.0, ROOM.height - 1.0);
    let view = move || alone(make()).into();
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());

    // Hover row so toggle is revealed, press mouse down on toggle, slide off
    // row (hiding toggle), release off row.
    window.point(&view, toggle_box.center());
    let down = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert_eq!(window.send(&view, std::slice::from_ref(&down)), []);
    window.point(&view, away);
    assert_eq!(window.send(&view, std::slice::from_ref(&up)), []);

    // A fresh press begun outside and released over the toggle must NOT fire
    // the toggle (proving the earlier press actually ended while hidden).
    assert_eq!(window.send(&view, &[down]), []);
    window.point(&view, toggle_box.center());
    assert_eq!(window.send(&view, &[up]), []);
}

// Finding 3: assistive technology can Click a hidden off toggle even while the
// row is neither hovered nor focused.
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_can_click_hidden_toggle() {
    use cosmic::iced::advanced::widget::Id;
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, TreeId};

    let toggle_id = Id::new("hidden-star");
    let make = {
        let id = toggle_id.clone();
        move || {
            let name = block(100.0, 20.0).named("name");
            let toggle = reveal_on_row(
                ActionButton::secondary("Star", RowSent::Toggle)
                    .known_as(id.clone())
                    .named("toggle"),
                false,
            );
            let parts = row(Kind::DenseRow, [name, toggle]);
            let p = Pressed::new("Harbour", RowSent::Open, |state, theme| {
                paint(ButtonLook::Plain, false, None, state, theme)
            })
            .reveals();
            pressed(parts, Kind::DenseRow, p).named("row")
        }
    };
    let view = move || alone(make()).into();
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());
    window.point(&view, Point::new(ROOM.width - 1.0, ROOM.height - 1.0));
    let click = Event::A11y(
        toggle_id,
        ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(0),
            data: None,
        },
    );
    assert_eq!(window.send(&view, &[click]), [RowSent::Toggle]);
}

// Finding 4: a finger tap directly over an unseen toggle does not activate the
// toggle (it opens the row instead, since the toggle was not revealed before
// the tap).
#[test]
fn finger_tap_cannot_activate_unseen_toggle() {
    use cosmic::iced::touch;

    let make = || {
        let name = block(100.0, 20.0).named("name");
        let toggle = reveal_on_row(
            ActionButton::secondary("Star", RowSent::Toggle).named("toggle"),
            false,
        );
        let parts = row(Kind::DenseRow, [name, toggle]);
        let p = Pressed::new("Harbour", RowSent::Open, |state, theme| {
            paint(ButtonLook::Plain, false, None, state, theme)
        })
        .reveals();
        pressed(parts, Kind::DenseRow, p).named("row")
    };
    let boxes = alone(make()).shown(&renderer(), ROOM).boxes();
    let pt = named(&boxes, "row/toggle").center();
    let view = move || alone(make()).into();
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());
    window.point(&view, Point::new(ROOM.width - 1.0, ROOM.height - 1.0));

    let id = touch::Finger(1);
    let mut sent = window.finger(&view, touch::Event::FingerPressed { id, position: pt });
    sent.extend(window.finger(&view, touch::Event::FingerLifted { id, position: pt }));
    assert!(
        !sent.contains(&RowSent::Toggle),
        "finger tap on unseen toggle must not fire toggle: {sent:?}"
    );
    assert_eq!(sent, [RowSent::Open]);
}

// Finding 5: Ctrl and Shift are kept once for the window, so a row built while
// Ctrl is already held selects on its first click, and losing window focus
// clears held modifiers.
#[test]
fn window_modifiers_apply_to_newly_built_row_and_clear_on_unfocus() {
    use cosmic::iced::keyboard::{self, Modifiers};
    use cosmic::iced::window;
    use std::cell::Cell;

    let show_new = Cell::new(false);
    let make = || {
        let name = block(100.0, 20.0).named("name");
        let look = |state, theme: &Theme| paint(ButtonLook::Plain, false, None, state, theme);
        let label = if show_new.get() { "New" } else { "Old" };
        let key = if show_new.get() { "row-new" } else { "row-old" };
        let p = Pressed::new(label, RowSent::Open, look).selects(RowSent::Select);
        pressed(name, Kind::DenseRow, p).named(key)
    };
    let boxes = alone(make()).shown(&renderer(), ROOM).boxes();
    let center = named(&boxes, "row-old").center();
    let view = || alone(make()).into();
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());

    // Hold Ctrl before the new row even exists.
    window.send(
        &view,
        &[Event::Keyboard(keyboard::Event::ModifiersChanged(
            Modifiers::CTRL,
        ))],
    );
    show_new.set(true);
    window.frame(&view, Instant::now());
    assert_eq!(
        window.press(&view, center, mouse::Button::Left),
        [RowSent::Select(RowSelect::Toggle)],
        "row built while Ctrl is held must see Ctrl"
    );

    // Losing window focus with Ctrl held clears the window's modifiers.
    window.send(&view, &[Event::Window(window::Event::Unfocused)]);
    assert_eq!(
        window.press(&view, center, mouse::Button::Left),
        [RowSent::Open],
        "unfocus must clear held Ctrl"
    );
}
