// SPDX-License-Identifier: GPL-3.0-only

//! What a bar does when it is pressed and gone along: by the pointer, by the
//! keys and through assistive technology, in a window of the kit's with other
//! controls beside it. What a press is, is `press.rs`'s; here is that each part
//! goes by it, and what is the bar's own: that it is one stop, where the arrows
//! go, and what is said of a part that cannot be had.

use cosmic::iced::keyboard::{self, Modifiers, key::Named};
use cosmic::iced::{Event, Point, Rectangle, Size, mouse};
use cosmic::{Element, widget};

use super::{Choice, view};
use crate::button::Button;
use crate::switch_tests::{Flip, Heard, Window, alone, enter, key, space};
use crate::window::fixture::Mounted;

/// Every part is this wide, so part `n` begins at `1 + 40 n`
const PART: f32 = 40.0;
const NAMES: [&str; 3] = ["Ash", "Elm", "Yew"];
const WHY: &str = "No elm grows here";

/// A bar of three, of which `chosen` is chosen and the second `can` be had
fn bar(chosen: Option<usize>, can: bool) -> Element<'static, Flip> {
    let choices = NAMES.iter().enumerate().map(|(n, name)| Choice {
        label: (*name).into(),
        icon: None,
        message: (n != 1 || can).then_some((*name, true)),
        tip: (n == 1 && !can).then(|| WHY.into()),
    });
    view(choices.collect(), chosen, Some(PART), false)
}

/// The bar between two buttons
fn between(chosen: Option<usize>, can: bool) -> Element<'static, Flip> {
    let button = |name| Button::secondary("Go").width(PART).on_press((name, true));
    widget::row::with_children(vec![
        button("before").into(),
        bar(chosen, can),
        button("after").into(),
    ])
    .into()
}

fn send(window: &mut Window, named: Named) -> Heard {
    window.send(key(keyboard::Key::Named(named), alone(), false))
}

/// What Space chooses where the keyboard is now
fn at(window: &mut Window) -> Vec<Flip> {
    window.send(key(space(), alone(), false)).messages
}

/// The middle of part `n` of a bar that stands alone
fn on(n: usize) -> Point {
    Point::new(1.0 + PART * (n as f32 + 0.5), 13.0)
}

fn click(window: &mut Window, down: Point, up: Point) -> Vec<Flip> {
    window.move_to(down);
    let mut sent = window.press().messages;
    window.move_to(up);
    let up = mouse::Event::ButtonReleased(mouse::Button::Left);
    sent.extend(window.send(Event::Mouse(up)).messages);
    sent
}

/// Tab comes to the chosen part, or to the first where none is chosen or the
/// chosen one is none of the choices, and goes on from there to what is after
/// the bar, and back
#[test]
fn a_bar_is_one_stop_at_the_chosen_part() {
    for (chosen, name) in [(Some(2), "Yew"), (None, "Ash"), (Some(9), "Ash")] {
        let mut window = Window::new(move || between(chosen, true));
        assert_eq!(window.focused().len(), 3, "the bar is one stop");
        for wanted in ["before", name, "after"] {
            window.tab();
            assert_eq!(at(&mut window), [(wanted, true)], "{chosen:?}");
        }
    }
}

/// Also from a part that is not the chosen one, Tab leaves the bar
#[test]
fn tab_leaves_the_bar_from_any_part() {
    let mut window = Window::new(|| between(Some(0), true));
    window.tab();
    window.tab();
    send(&mut window, Named::ArrowRight);
    assert_eq!(window.focused(), [false, true, false]);
    window.tab();
    assert_eq!(at(&mut window), [("after", true)]);
}

/// The arrows, Home and End go along all the parts, one that cannot be had among
/// them, and stop at the ends. They are the bar's and choose nothing; Space and
/// Enter choose the part one is at
#[test]
fn the_arrows_go_along_the_parts_and_choose_nothing() {
    let mut window = Window::new(|| bar(Some(0), false));
    window.tab();
    for (named, wanted) in [
        (Named::ArrowRight, None),
        (Named::ArrowRight, Some("Yew")),
        (Named::ArrowRight, Some("Yew")),
        (Named::ArrowLeft, None),
        (Named::ArrowLeft, Some("Ash")),
        (Named::ArrowLeft, Some("Ash")),
        (Named::End, Some("Yew")),
        (Named::Home, Some("Ash")),
    ] {
        let heard = send(&mut window, named);
        assert!(heard.messages.is_empty() && heard.captured, "{named:?}");
        assert!(heard.frame, "{named:?}: a frame for the outline");
        let wanted: Vec<Flip> = wanted.map(|name| (name, true)).into_iter().collect();
        assert_eq!(at(&mut window), wanted, "{named:?}");
        let entered = window.send(key(enter(), alone(), false)).messages;
        assert_eq!(entered, wanted, "{named:?}");
    }
}

/// The keys along the bar are its own only while it has the focus and with no
/// modifier, and those across it never
#[test]
fn other_keys_and_other_places_are_not_the_bars() {
    let mut window = Window::new(|| bar(Some(0), true));
    assert!(!send(&mut window, Named::ArrowRight).captured, "no focus");
    window.tab();
    for named in [Named::ArrowUp, Named::ArrowDown] {
        assert!(!send(&mut window, named).captured, "{named:?}");
    }
    for modifier in [Modifiers::CTRL, Modifiers::ALT, Modifiers::SHIFT] {
        let right = keyboard::Key::Named(Named::ArrowRight);
        assert!(!window.send(key(right, modifier, false)).captured);
    }
    assert_eq!(at(&mut window), [("Ash", true)]);
}

/// The arrow keys of a bar of one part have nowhere to go, and are its own
#[test]
fn a_bar_of_one_part_keeps_the_arrows() {
    let mut window = Window::new(|| {
        let only = Choice {
            label: "Ash".into(),
            icon: None,
            message: Some(("Ash", true)),
            tip: None,
        };
        view(vec![only], Some(0), None, false)
    });
    window.tab();
    for named in [Named::ArrowRight, Named::ArrowLeft, Named::Home] {
        assert!(send(&mut window, named).captured);
        assert_eq!(at(&mut window), [("Ash", true)]);
    }
}

/// A click chooses the part it began and ended on, and one that cannot be had
/// not. It leaves no focus behind, so Enter after it chooses nothing, neither as
/// it goes down nor as it comes up
#[test]
fn a_click_chooses_a_part_and_leaves_no_focus() {
    let mut window = Window::new(|| bar(Some(0), false));
    assert_eq!(click(&mut window, on(2), on(2)), [("Yew", true)]);
    let up = Event::Keyboard(keyboard::Event::KeyReleased {
        key: enter(),
        modified_key: enter(),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
        location: keyboard::Location::Standard,
        modifiers: alone(),
    });
    for event in [key(enter(), alone(), false), up] {
        assert_eq!(window.send(event).messages, []);
    }
    assert_eq!(click(&mut window, on(1), on(1)), []);
    assert_eq!(click(&mut window, on(0), on(2)), [], "a drag");
}

/// A part that is disabled while it has the focus, its reason now said by a tip
/// it did not have, keeps the keyboard's place: the key does nothing, and the
/// arrows go on from there
#[test]
fn a_part_disabled_while_it_has_the_focus_keeps_the_place() {
    let mut window = Window::new(|| between(Some(0), true));
    window.tab();
    window.tab();
    send(&mut window, Named::ArrowRight);
    assert_eq!(at(&mut window), [("Elm", true)]);
    window.show(|| between(Some(0), false));
    let heard = window.send(key(enter(), alone(), false));
    assert!(heard.messages.is_empty() && heard.captured);
    assert_eq!(window.focused(), [false, true, false]);
    send(&mut window, Named::ArrowRight);
    assert_eq!(at(&mut window), [("Yew", true)]);
}

/// The part that is chosen can change while another has the focus, which stays
#[test]
fn the_focus_stays_when_the_choice_changes() {
    let mut window = Window::new(|| bar(Some(0), true));
    window.tab();
    send(&mut window, Named::ArrowRight);
    assert_eq!(at(&mut window), [("Elm", true)]);
    window.show(|| bar(Some(1), true));
    assert_eq!(at(&mut window), [("Elm", true)]);
    window.show(|| bar(Some(2), true));
    assert_eq!(at(&mut window), [("Elm", true)]);
}

/// Where the part that has the focus is taken away, the last that is left has
/// it. A bar without the focus gets none by losing a part, and one whose
/// focused part stays keeps the place
#[test]
fn the_focus_of_a_part_taken_away_goes_to_the_last_one_left() {
    fn first(count: usize) -> Element<'static, Flip> {
        let choices = NAMES.iter().take(count).map(|name| Choice {
            label: (*name).into(),
            icon: None,
            message: Some((*name, true)),
            tip: None,
        });
        view(choices.collect(), Some(0), Some(PART), false)
    }
    for (to, wanted) in [
        (Some(Named::End), vec![("Elm", true)]),
        (Some(Named::Home), vec![("Ash", true)]),
        (None, vec![]),
    ] {
        let mut window = Window::new(|| first(3));
        if let Some(to) = to {
            window.tab();
            send(&mut window, to);
        }
        window.show(|| first(2));
        assert_eq!(at(&mut window), wanted, "{to:?}");
        assert_eq!(window.focused(), [to.is_some()]);
    }
}

/// A menu takes the focus as it opens and gives it back as it closes, by a key
/// or by a press outside it: to the part that had it, though that is not the
/// chosen one
#[test]
fn a_menu_gives_the_focus_back_to_the_part_that_had_it() {
    use crate::menu::{Menu, MenuItem};
    let view = || {
        let menu = Menu::new().item(MenuItem::new("Water", ("Water", true)));
        let garden = widget::container(bar(Some(0), true))
            .width(400.0)
            .height(300.0);
        crate::window::context_menu("garden", menu, garden)
    };
    for by_key in [true, false] {
        let mut window = Mounted::new(Size::new(400.0, 300.0));
        window.tab(&view, false);
        window.key(&view, Named::ArrowRight);
        let second = window.focused(&view);
        window.press(&view, Point::new(200.0, 100.0), mouse::Button::Right);
        assert!(window.open_menu().is_some());
        assert_ne!(window.focused(&view), second, "the menu has the keyboard");
        if by_key {
            window.key(&view, Named::Escape);
        } else {
            window.press(&view, Point::new(20.0, 280.0), mouse::Button::Left);
        }
        assert!(window.open_menu().is_none());
        assert_eq!(window.focused(&view), second, "by a key: {by_key}");
        assert_eq!(window.key(&view, Named::Enter), [("Elm", true)]);
    }
}

/// The box of part `n` of a bar alone in a window, as its tip has it
fn tipped(n: usize) -> Rectangle {
    let start = if n == 0 { 0.0 } else { 1.0 + PART * n as f32 };
    let end = 1.0 + PART * (n + 1) as f32 + if n == 2 { 1.0 } else { 0.0 };
    Rectangle::new(Point::new(start, 0.0), Size::new(end - start, 26.0))
}

fn alt_h() -> Event {
    key(keyboard::Key::Character("h".into()), Modifiers::ALT, false)
}

/// Going by the arrows to a part that cannot be had says why, after the usual
/// delay, and going on takes the words away. Alt+H says it at once, and says
/// nothing at a part that has nothing to say
#[test]
fn a_part_that_cannot_be_had_says_why_when_it_is_reached() {
    let view = || bar(Some(0), false);
    let mut window = Mounted::new(Size::new(400.0, 200.0));
    window.tab(&view, false);
    window.send(&view, &[alt_h()]);
    assert_eq!(window.informing(), None, "the first part has no words");
    window.key(&view, Named::ArrowRight);
    assert_eq!(window.informing(), None, "not before the delay");
    window.wait(&view);
    assert_eq!(window.informing(), Some(tipped(1)));
    window.key(&view, Named::ArrowRight);
    assert_eq!(window.informing(), None, "the third has none");
    window.key(&view, Named::ArrowLeft);
    window.send(&view, &[alt_h()]);
    assert_eq!(window.informing(), Some(tipped(1)), "at once");
}

#[cfg(feature = "a11y")]
mod assistive {
    use super::*;
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, Shell, clipboard, layout};
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, Role, Toggled, TreeId};
    use iced_accessibility::{A11yNode, A11yTree};

    /// What a bar alone tells, and what comes of asking each part of it for a
    /// click
    fn told(mut element: Element<'static, Flip>) -> (A11yTree, Vec<Vec<Flip>>) {
        let renderer = crate::test_renderer::renderer();
        let room = Size::new(400.0, 100.0);
        let mut tree = Tree::new(element.as_widget());
        tree.diff(element.as_widget_mut());
        let limits = layout::Limits::new(Size::ZERO, room);
        let node = (element.as_widget_mut()).layout(&mut tree, &renderer, &limits);
        let place = Layout::new(&node);
        let nodes = (element.as_widget()).a11y_nodes(place, &tree, mouse::Cursor::Unavailable);
        let parts: Vec<NodeId> = (nodes.children().iter())
            .map(|node| NodeId::from(node.id().clone()))
            .collect();
        let click = |id: NodeId| {
            let request = ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: id,
                data: None,
            };
            let mut messages = Vec::new();
            element.as_widget_mut().update(
                &mut tree,
                &Event::A11y(widget::Id::from(id.0), request),
                place,
                mouse::Cursor::Unavailable,
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut messages),
                &Rectangle::with_size(room),
            );
            messages
        };
        (nodes, parts.into_iter().map(click).collect())
    }

    /// The bar is a group of radio buttons: each says its label, whether it is
    /// the chosen one, and why it cannot be had; and a click chooses the one it
    /// names
    #[test]
    fn a_bar_is_a_group_of_radio_buttons() {
        let (nodes, clicks) = told(bar(Some(0), false));
        let [group] = &nodes.root()[..] else {
            panic!("one group, not {:?}", nodes.root());
        };
        assert_eq!(group.node().role(), Role::RadioGroup);
        assert_eq!(group.node().children().len(), 3);
        let said = |node: &A11yNode| {
            let node = node.node();
            assert_eq!(node.role(), Role::RadioButton);
            (
                node.label().map(str::to_owned),
                node.toggled(),
                node.is_disabled(),
                node.description().map(str::to_owned),
            )
        };
        let wanted = NAMES.iter().enumerate().map(|(n, name)| {
            (
                Some((*name).to_owned()),
                Some(Toggled::from(n == 0)),
                n == 1,
                (n == 1).then(|| WHY.to_owned()),
            )
        });
        let parts: Vec<_> = nodes.children().iter().map(said).collect();
        assert_eq!(parts, wanted.collect::<Vec<_>>());
        assert_eq!(clicks, [vec![("Ash", true)], vec![], vec![("Yew", true)]]);
    }

    /// In a setting's row the group is called by the setting's title, and the
    /// parts keep their own names
    #[test]
    fn a_group_is_called_by_what_it_stands_in() {
        use crate::settings::{SettingRow, SettingsSection};
        let side = crate::view::Segments::new(
            NAMES.map(|name| crate::view::Choice::new(name, name)),
            &NAMES[0],
            |name| (name, true),
        );
        let row = SettingRow::new("Tree by the gate", side);
        let section = SettingsSection::new("garden", "Garden").rows([("tree", row)]);
        let nodes = crate::view::part_tests::told(&section.into(), Size::new(700.0, 400.0));
        let labels = |role| -> Vec<_> {
            let of = nodes.iter().filter(|node| node.role() == role);
            of.map(|node| node.label().map(str::to_owned)).collect()
        };
        let named = |name: &str| Some(name.to_owned());
        assert_eq!(labels(Role::RadioGroup), [named("Tree by the gate")]);
        assert_eq!(labels(Role::RadioButton), NAMES.map(named));
    }
}
