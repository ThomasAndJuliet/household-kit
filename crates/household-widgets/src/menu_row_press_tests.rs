// SPDX-License-Identifier: GPL-3.0-only

//! A menu's rows under the pointer, the keyboard and assistive technology, in a
//! window: a row is a button of the kit's (`menu_parts.rs`), and the panel
//! moves the focus among them (`popup.rs`).

use crate::menu::{Menu, MenuItem};
use crate::window::fixture::Mounted;
use cosmic::Element;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Event, Point, Size, mouse};

const AWAY: Point = Point::new(390.0, 290.0);

fn view() -> Element<'static, &'static str> {
    let row = |label: &'static str| MenuItem::new(label, label);
    let menu = Menu::new()
        .item(row("Oak"))
        .item(MenuItem {
            disabled_reason: Some("Not in this wood".into()),
            ..row("Elm")
        })
        .item(row("Ash"));
    let thing = cosmic::iced::widget::space().width(40).height(12);
    crate::window::context_menu("thing", menu, thing)
}

/// The window with its menu open, by the pointer
fn open() -> Mounted {
    let mut window = Mounted::new(Size::new(400.0, 300.0));
    window.press(&view, Point::new(5.0, 5.0), mouse::Button::Right);
    assert!(window.menu_row("Oak").is_some(), "the menu is open");
    window
}

/// Press the row `label` and let go of the pointer elsewhere, which chooses
/// nothing
fn press_and_leave(window: &mut Mounted, label: &str) {
    let row = window.menu_row(label).expect("the row is shown");
    let button = mouse::Button::Left;
    window.point(&view, row.center());
    let mut sent = window.send(&view, &[Event::Mouse(mouse::Event::ButtonPressed(button))]);
    sent.extend(window.point(&view, AWAY));
    sent.extend(window.send(&view, &[Event::Mouse(mouse::Event::ButtonReleased(button))]));
    assert!(sent.is_empty(), "{sent:?}");
    assert!(window.menu_row(label).is_some(), "the menu stays open");
}

/// A press gives a row no focus that Enter would act on unseen
#[test]
fn enter_does_nothing_after_a_press_on_a_row() {
    let mut window = open();
    press_and_leave(&mut window, "Oak");
    assert!(window.key(&view, Named::Enter).is_empty());
    assert!(window.menu_row("Oak").is_some(), "and the menu stays open");
}

/// The arrows go on from the row that was pressed, over one that cannot be
/// chosen too, where Enter does nothing
#[test]
fn the_arrows_go_on_from_a_row_that_was_pressed() {
    let mut window = open();
    press_and_leave(&mut window, "Oak");
    window.key(&view, Named::ArrowDown);
    assert!(window.key(&view, Named::Enter).is_empty());
    assert!(window.menu_row("Elm").is_some(), "the menu stays open");
    window.key(&view, Named::ArrowDown);
    assert_eq!(window.key(&view, Named::Enter), ["Ash"]);
    assert!(window.menu_row("Ash").is_none(), "the menu has closed");
}

/// Assistive technology chooses a row as a press does, and one that cannot be
/// chosen it does not
#[cfg(feature = "a11y")]
#[test]
fn a_click_of_assistive_technology_chooses_a_row() {
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, TreeId};
    let mut window = open();
    let mut click = |label: &str| {
        let namespace = format!("declared-{:?}", window.open_menu().expect("a menu"));
        let key = crate::menu_surface::row_key(label, false, 0);
        let row = crate::menu_surface::row_id(&namespace, &[], key);
        let request = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(0),
            data: None,
        };
        window.send(&view, &[Event::A11y(row, request)])
    };
    assert!(click("Elm").is_empty());
    assert_eq!(click("Ash"), ["Ash"]);
    window.point(&view, AWAY);
    assert!(window.menu_row("Ash").is_none(), "the menu has closed");
}
