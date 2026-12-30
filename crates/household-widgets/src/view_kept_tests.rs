// SPDX-License-Identifier: GPL-3.0-only

//! What a view keeps while it is built again and again, which is after every
//! message: a press held down, the text being typed, a reading position. It
//! is the same for a view that is the window's and for one in a dialog of the
//! toolkit's, which the toolkit lays out later than the window's view, and
//! after it has let go of all state that it kept by name (`layout_root.rs`).

use super::part_tests::{block, named};
use super::review_tests::Offsets;
use super::*;
use crate::layout as lay;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::{self, key};
use cosmic::iced::widget as native;
use cosmic::iced::{Event, Length, Point, Size, Vector, mouse};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Opened(&'static str),
    Typed(&'static str, String),
}

const ROOM: Size = Size::new(600.0, 480.0);
const TEXT: &str = "tide";

/// `view` as the window's own, or in a dialog at the window's corner
pub(super) fn shown<M: Clone + 'static>(
    dialog: bool,
    view: impl Into<Element<'static, M>>,
) -> Element<'static, M> {
    use cosmic::widget::popover;
    if !dialog {
        return view.into();
    }
    let page = native::space().width(Length::Fill).height(Length::Fill);
    popover(page)
        .modal(true)
        .position(popover::Position::Point(Point::ORIGIN))
        .popup(view)
        .into()
}

/// An item called `name`: a button, and a text box which has a name of its
/// own among the toolkit's widgets where `with_id`
fn sheet(name: &'static str, with_id: bool) -> Part<'static, Message> {
    let button = part::unconverted(lay::child(move |_| {
        native::button("Open")
            .on_press(Message::Opened(name))
            .width(100)
            .height(40)
            .into()
    }));
    let text = part::unconverted(lay::child(move |_| {
        let typed = move |text| Message::Typed(name, text);
        let text = native::text_input("", TEXT).on_input(typed).width(200);
        if with_id { text.id(name) } else { text }.into()
    }));
    item(
        row(
            Kind::GroupRelated,
            [button.named("open"), text.named("text")],
        ),
        name,
    )
}

/// A list of `names`, each a [`sheet`]
fn sheets(names: &[&'static str], with_id: bool) -> View<'static, Message> {
    let names = names.iter().map(|name| sheet(name, with_id));
    stages(
        [] as [Part<'_, Message>; 0],
        column(Kind::GroupRelated, names),
    )
}

/// The middle of the right edge of the part at `path` in that list, just
/// inside it
fn end_of(names: &[&'static str], path: &str) -> Point {
    let boxes = sheets(names, false).shown(&renderer(), ROOM).boxes();
    let part = named(&boxes, path);
    Point::new(part.x + part.width, part.center_y()) - Vector::new(5.0, 0.0)
}

/// A press begun in one view is ended in the next: in the same place, and
/// where the row before it has gone and it is somewhere else
#[test]
fn a_press_held_while_the_view_is_built_again_is_a_press() {
    let left = mouse::Button::Left;
    for dialog in [false, true] {
        let both = || shown(dialog, sheets(&["Dunes", "Kelp"], false));
        let one = || shown(dialog, sheets(&["Kelp"], false));
        let mut window = Mounted::new(ROOM);
        window.frame(&both, Instant::now());
        let (before, after) = (
            end_of(&["Dunes", "Kelp"], "Kelp/open"),
            end_of(&["Kelp"], "Kelp/open"),
        );
        let sent = window.press(&both, before, left);
        assert_eq!(sent, [Message::Opened("Kelp")], "{dialog}");
        window.send(&both, &[Event::Mouse(mouse::Event::ButtonPressed(left))]);
        window.point(&one, after);
        let sent = window.send(&one, &[Event::Mouse(mouse::Event::ButtonReleased(left))]);
        assert_eq!(sent, [Message::Opened("Kelp")], "{dialog}: it moved");
    }
}

/// The text box being typed in keeps the focus and its caret where the row
/// before it has gone
#[test]
fn text_half_typed_goes_on_as_its_neighbours_come_and_go() {
    for (dialog, with_id) in [(false, false), (false, true), (true, false), (true, true)] {
        let both = || shown(dialog, sheets(&["Dunes", "Kelp"], with_id));
        let one = || shown(dialog, sheets(&["Kelp"], with_id));
        let mut window = Mounted::new(ROOM);
        window.frame(&both, Instant::now());
        let text = end_of(&["Dunes", "Kelp"], "Kelp/text");
        window.press(&both, text, mouse::Button::Left);
        // The caret is before the last letter
        window.key(&both, key::Named::ArrowLeft);
        let letter = keyboard::Key::Character("x".into());
        let pressed = keyboard::Event::KeyPressed {
            modified_key: letter.clone(),
            key: letter,
            modifiers: keyboard::Modifiers::default(),
            physical_key: key::Physical::Code(key::Code::KeyX),
            location: keyboard::Location::Standard,
            text: Some("x".into()),
            repeat: false,
        };
        let sent = window.send(&one, &[Event::Keyboard(pressed)]);
        let typed = Message::Typed("Kelp", "tidxe".to_owned());
        assert_eq!(sent, [typed], "dialog {dialog}, id {with_id}");
    }
}

/// The reading positions found as each of `builds` is built in turn in one
/// window: in the first they are set to `to`
fn positions(builds: &[(&dyn Fn() -> Element<'static, ()>, Size)], to: &[f32]) -> Vec<Vec<f32>> {
    let mut window = Mounted::new(ROOM);
    let mut found = Vec::new();
    for (pass, (view, room)) in builds.iter().enumerate() {
        window.resize(*room);
        let mut read = Offsets {
            to: if pass == 0 { to.to_vec() } else { Vec::new() },
            found: Vec::new(),
        };
        window.operate(*view, &mut read);
        found.push(read.found);
    }
    found
}

/// A named scroller keeps its position in every stage of its view
#[test]
fn a_named_scroller_keeps_its_position_from_stage_to_stage() {
    let narrow = Size::new(300.0, 480.0);
    for dialog in [false, true] {
        let view = || {
            let text = || scroller(block(200.0, 3000.0)).named("text");
            let beside = row(Kind::GroupSeparate, [block(400.0, 30.0).into(), text()]);
            let under = [block(100.0, 30.0).into(), block(90.0, 30.0).into(), text()];
            shown(dialog, stages([beside], column(Kind::GroupSeparate, under)))
        };
        let rooms = [ROOM, ROOM, narrow, narrow, ROOM].map(|room| (&view as _, room));
        let found = positions(&rooms, &[1250.0]);
        assert_eq!(found[0], [0.0], "{dialog}");
        assert_eq!(found[1..], [[1250.0]; 4], "{dialog}");
    }
}

/// A view that was told which it is keeps its positions where it is built in
/// another's place, and one that was not told takes the other's
#[test]
fn a_view_told_which_it_is_takes_what_it_keeps_with_it() {
    let pane = |told: Option<&'static str>| -> Element<'static, ()> {
        let view = stages(
            [] as [Part<'_, ()>; 0],
            scroller(block(100.0, 3000.0)).named("text"),
        );
        let view = match told {
            Some(told) => view.instance(told),
            None => view,
        };
        native::container(view).width(200).into()
    };
    for dialog in [false, true] {
        for (names, moved) in [([None, None], 500.0), ([Some("a"), Some("b")], 20.0)] {
            let [a, b] = names;
            let both = || shown(dialog, native::row![pane(a), pane(b)]);
            let one = || shown(dialog, native::row![pane(b)]);
            let builds: [(&dyn Fn() -> _, Size); 4] =
                [(&both, ROOM), (&both, ROOM), (&one, ROOM), (&one, ROOM)];
            let found = positions(&builds, &[500.0, 20.0]);
            assert_eq!(found[1], [500.0, 20.0], "{dialog} {names:?}");
            assert_eq!(found[2..], [[moved], [moved]], "{dialog} {names:?}");
        }
    }
}
