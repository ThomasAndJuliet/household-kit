// SPDX-License-Identifier: GPL-3.0-only

//! A menu's rows under the pointer, the keyboard and assistive technology, in a
//! window: a row is a button of the kit's (`menu_parts.rs`), and the panel
//! moves the focus among them (`popup.rs`).

use crate::menu::{Menu, MenuItem};
use crate::window::fixture::Mounted;
use cosmic::Element;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Event, Point, Rectangle, Size, mouse};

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

/// An arrow with Shift is another key and no menu's: it goes on, and Enter
/// chooses the row that the arrow alone went to
#[test]
fn an_arrow_with_a_modifier_moves_nothing_in_a_menu() {
    use crate::switch_tests::key;
    use cosmic::iced::keyboard::{Key, Modifiers};
    let mut window = open();
    window.key(&view, Named::Home);
    for modifier in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT] {
        window.send(&view, &[key(Key::Named(Named::End), modifier, false)]);
    }
    assert_eq!(window.key(&view, Named::Enter), ["Oak"]);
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

/// An open folder's row has a look of its own, in which it goes on answering the
/// pointer: it is not drawn pressed, as another button is while its menu is
/// open. It is told that it opens a menu, and whether that is open, and so
/// assistive technology is; a row that opens nothing is not
#[test]
fn an_open_folders_row_answers_the_pointer_and_says_that_it_is_open() {
    use crate::pressable::MenuOpen;
    use cosmic::iced::advanced::widget::{Id, Operation};
    struct Told(Id, Option<bool>);
    impl Operation for Told {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn custom(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
            if id == Some(&self.0)
                && let Some(menu) = state.downcast_ref::<MenuOpen>()
            {
                self.1 = menu.0;
            }
        }
    }
    let view = || -> Element<'static, &'static str> {
        let trees = Menu::new().item(MenuItem::new("Oak", "Oak"));
        let menu = Menu::new()
            .item(MenuItem::new("Moss", "Moss"))
            .folder("Trees", trees);
        let thing = cosmic::iced::widget::space().width(40).height(12);
        crate::window::context_menu("thing", menu, thing)
    };
    let mut window = Mounted::new(Size::new(500.0, 300.0));
    window.press(&view, Point::new(5.0, 5.0), mouse::Button::Right);
    let namespace = format!("declared-{:?}", window.open_menu().expect("a menu"));
    let row_of = |label, folder| {
        let key = crate::menu_surface::row_key(label, folder, 0);
        crate::menu_surface::row_id(&namespace, &[], key)
    };
    let (moss, trees) = (row_of("Moss", false), row_of("Trees", true));
    let told = |window: &mut Mounted, row: &Id| {
        window.drawn(&view);
        let mut told = Told(row.clone(), None);
        window.operate(&view, &mut told);
        told.1
    };
    assert_eq!(told(&mut window, &moss), None);
    assert_eq!(told(&mut window, &trees), Some(false));
    window.key(&view, Named::End);
    window.key(&view, Named::ArrowRight);
    assert_eq!(told(&mut window, &moss), None);
    assert_eq!(told(&mut window, &trees), Some(true));

    let row = window.shown(&trees).expect("the folder's row is shown");
    window.point(&view, AWAY);
    let resting = window.drawn(&view);
    window.point(&view, row.center());
    let under_the_pointer = window.drawn(&view);
    window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))],
    );
    let pressed = window.drawn(&view);
    // Beside the words, in the middle of the row's height
    let at = (row.center_y() as usize * 500 + row.center_x() as usize) * 4;
    let of = |picture: &[u8]| picture[at..at + 4].to_vec();
    assert_ne!(of(&resting), of(&under_the_pointer));
    assert_ne!(of(&resting), of(&pressed));
}

/// Assistive technology opens a folder while another is open, and the menu that
/// takes the other's place is entered by the keyboard: Enter chooses its first
/// row
#[cfg(feature = "a11y")]
#[test]
fn a_folder_opened_in_place_of_another_is_entered() {
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, TreeId};
    let view = || -> Element<'static, &'static str> {
        let inside = |label: &'static str| Menu::new().item(MenuItem::new(label, label));
        let menu = Menu::new()
            .folder("Trees", inside("Oak"))
            .folder("Mosses", inside("Fern moss"));
        let thing = cosmic::iced::widget::space().width(40).height(12);
        crate::window::context_menu("thing", menu, thing)
    };
    let mut window = Mounted::new(Size::new(500.0, 300.0));
    window.press(&view, Point::new(5.0, 5.0), mouse::Button::Right);
    let namespace = format!("declared-{:?}", window.open_menu().expect("a menu"));
    let ask = |window: &mut Mounted, label: &str, action| {
        let key = crate::menu_surface::row_key(label, true, 0);
        let row = crate::menu_surface::row_id(&namespace, &[], key);
        let request = ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(0),
            data: None,
        };
        window.send(&view, &[Event::A11y(row, request)]);
        window.drawn(&view);
        window.drawn(&view);
    };
    ask(&mut window, "Trees", Action::Click);
    ask(&mut window, "Mosses", Action::Click);
    assert_eq!(window.key(&view, Named::Enter), ["Fern moss"]);
}
