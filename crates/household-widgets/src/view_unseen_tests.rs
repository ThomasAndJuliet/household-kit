// SPDX-License-Identifier: GPL-3.0-only

//! A part that keeps its room and is not there otherwise
//! (`IntoPart::unseen`): what of it is left, under a window's owner
//! (`window::fixture::Mounted`), and what it has again when it is seen.

use super::part_tests::{block, named};
use super::review_tests::Offsets;
use super::*;
use crate::menu::MenuItem;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Rectangle, Size, mouse};
use std::time::Instant;

const ROOM: Size = Size::new(400.0, 120.0);
const LEFT: mouse::Button = mouse::Button::Left;
const RIGHT: mouse::Button = mouse::Button::Right;

/// What stands first in the row
#[derive(Clone, Copy, PartialEq)]
enum First {
    /// A switch that sends 1, with a tip and a menu of its own, told whether
    /// it is unseen
    Told(bool),
    /// Nothing that is drawn, of a switch's size
    Empty,
}

/// A row, `row`, that has a tip and a menu: what is first, and a switch that
/// sends 2
fn two(first: First) -> View<'static, u8> {
    let menu = |label: &str| Menu::new().item(MenuItem::new(label, 9_u8));
    let part = match first {
        First::Told(unseen) => Switch::new(true, |_| 1_u8)
            .tooltip("The first of the two")
            .menu(menu("Of the first"))
            .unseen(unseen),
        First::Empty => block(52.0, 26.0).into(),
    };
    let second = Switch::new(false, |_| 2_u8).named("second");
    let row = row(Kind::GroupSeparate, [part.named("first"), second])
        .named("row")
        .tooltip("The two of them")
        .menu(menu("Of the row"));
    stages(Vec::<Part<'static, u8>>::new(), row)
}

fn boxes(first: First) -> Vec<(String, Rectangle)> {
    two(first).shown(&renderer(), ROOM).boxes()
}

/// A window with that row in it, after its first frame
fn window(first: First) -> Mounted {
    let mut window = Mounted::new(ROOM);
    window.frame(&move || two(first).into(), Instant::now());
    window
}

// An unseen part has the box it has when it is seen, and so has what is beside
// it. The window is drawn as if the room were empty.
#[test]
fn an_unseen_part_has_its_box_and_is_not_drawn() {
    assert_eq!(boxes(First::Told(true)), boxes(First::Told(false)));
    assert_eq!(boxes(First::Told(true)), boxes(First::Empty));
    let drawn = |first| window(first).drawn(&move || two(first).into());
    let empty = drawn(First::Empty);
    assert!(drawn(First::Told(true)) == empty, "it is not drawn");
    assert!(drawn(First::Told(false)) != empty, "it is drawn when seen");
}

// The pointer finds nothing there: a press sends nothing, a right press opens
// the menu of what is round the part, and the card is that thing's too.
#[test]
fn the_pointer_does_not_reach_an_unseen_part() {
    for unseen in [true, false] {
        let first = First::Told(unseen);
        let view = move || two(first).into();
        let of = |path| named(&boxes(first), path);
        let mut window = window(first);
        let sent = window.press(&view, of("row/first").center(), LEFT);
        assert_eq!(sent.contains(&1), !unseen);
        window.wait(&view);
        let whole = window.informing() == Some(of("row"));
        assert_eq!(whole, unseen, "{:?}", window.informing());
        window.press(&view, of("row/first").center(), RIGHT);
        assert_eq!(window.menu_row("Of the row").is_some(), unseen);
        assert_eq!(window.menu_row("Of the first").is_some(), !unseen);
    }
}

// Nor does the keyboard: on its way through the row it stops at the second
// switch alone.
#[test]
fn the_keyboard_does_not_stop_at_an_unseen_part() {
    for unseen in [true, false] {
        let first = First::Told(unseen);
        let view = move || two(first).into();
        let of = |path| named(&boxes(first), path);
        let mut window = window(first);
        let stop = window.focus_at(&view, of("row/first"));
        assert_eq!(stop, (!unseen).then_some(of("row/first")));
        let stop = window.focus_at(&view, of("row/second"));
        assert_eq!(stop, Some(of("row/second")));
    }
}

// A part that had the focus as it went out of sight keeps the place, so that
// Tab goes on from there: it hears no key, and is a stop until the focus has
// left it and not after. Seen again meanwhile, it has the focus still.
#[test]
fn a_part_that_is_unseen_keeps_the_place_of_the_focus() {
    let seen = || two(First::Told(false)).into();
    let unseen = || two(First::Told(true)).into();
    let boxes = boxes(First::Told(false));
    let (first, second) = (named(&boxes, "row/first"), named(&boxes, "row/second"));
    for (back, next) in [(false, second), (true, second)] {
        let mut window = window(First::Told(false));
        assert_eq!(window.focus_at(&seen, first), Some(first));
        assert_eq!(window.key(&seen, Named::Enter), [1]);
        assert_eq!(window.key(&unseen, Named::Enter), [0_u8; 0]);
        assert_eq!(window.focused(&unseen), Some(first));
        assert_eq!(window.key(&seen, Named::Enter), [1], "it is seen again");
        assert_eq!(window.tab(&unseen, back), Some(next));
        // The focus has left it, so it is a stop no more.
        assert_eq!(window.tab(&unseen, back), Some(next));
        assert_eq!(window.focus_at(&unseen, first), None);
    }
}

// A press anywhere takes the focus from every control, and so from one that
// is unseen: otherwise two would have it once another is given it.
#[test]
fn a_press_takes_the_focus_from_an_unseen_part() {
    let seen = || two(First::Told(false)).into();
    let unseen = || two(First::Told(true)).into();
    let first = named(&boxes(First::Told(false)), "row/first");
    let elsewhere = cosmic::iced::Point::new(390.0, 110.0);
    for (button, left) in [(LEFT, None), (RIGHT, Some(first))] {
        let mut window = window(First::Told(false));
        window.focus_at(&seen, first);
        window.press(&unseen, elsewhere, button);
        assert_eq!(window.focused(&unseen), left);
    }
}

// What is inside keeps its state meanwhile. The state here is a reading
// position, of a scroller with no name, which is kept by its place alone.
#[test]
fn what_is_inside_an_unseen_part_keeps_its_state() {
    let reader = |unseen| -> Element<'static, ()> {
        let reader = scroller(block(100.0, 3000.0)).up_to(Extent::lines(5));
        let column = column(Kind::GroupSeparate, [reader.unseen(unseen)]);
        stages(Vec::<Part<'static, ()>>::new(), column).into()
    };
    let mut window = Mounted::new(ROOM);
    let mut positions = |unseen, to: &[f32]| {
        let mut read = Offsets {
            to: to.to_vec(),
            found: Vec::new(),
        };
        window.operate(&move || reader(unseen), &mut read);
        read.found
    };
    positions(false, &[700.0]);
    assert_eq!(positions(false, &[]), [700.0]);
    assert_eq!(positions(true, &[]), [0.0; 0], "no operation reaches it");
    assert_eq!(positions(false, &[]), [700.0]);
}

// Assistive technology is told of nothing there. The button is one of the
// toolkit's, which says its name to it.
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_nothing_of_an_unseen_part() {
    use cosmic::iced::advanced::{Layout, layout, widget::Tree};
    let nodes = |unseen| {
        let button = MenuButton::new(crate::button::ButtonLook::Secondary, "Sort").unseen(unseen);
        let column = column(Kind::GroupSeparate, [button]);
        let mut view: Element<'static, ()> = stages(Vec::<Part<'static, ()>>::new(), column).into();
        let mut tree = Tree::new(&view);
        tree.diff(&mut view);
        let limits = layout::Limits::new(Size::ZERO, ROOM);
        let node = view.as_widget_mut().layout(&mut tree, &renderer(), &limits);
        let told =
            view.as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        told.root().len()
    };
    assert_eq!((nodes(false), nodes(true)), (1, 0));
}
