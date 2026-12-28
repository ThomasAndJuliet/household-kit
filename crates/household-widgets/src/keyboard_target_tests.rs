// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard's outline round a native button ([`super::Target`]), and the
//! key that activates a focus target ([`super::activation`]). The switch,
//! which has the focus itself, has its own tests of the same two rules
//! (`switch_tests.rs`).

use cosmic::iced::{Point, keyboard};

use crate::button::Button;
use crate::switch_tests::{Window, alone, enter, key, space};

/// The outline is drawn while the button has the focus and its window has
/// the keyboard, and a frame is asked for each change of that, once. With no
/// focus there is nothing to draw, and nothing is asked
#[test]
fn a_native_buttons_outline_goes_and_comes_with_the_window() {
    let mut window = Window::new(|| Button::primary("Send").on_press(("send", true)).into());
    let away = Point::new(200.0, 40.0);
    window.move_to(away);
    assert!(!window.front(false).frame, "no focus, no outline to remove");
    assert!(!window.front(true).frame);
    let rest = window.draw();

    window.tab();
    assert_eq!(window.focused(), [true]);
    // An operation asks for nothing itself: this is the next event
    assert!(window.move_to(away).frame, "a frame for the outline");
    assert!(!window.move_to(away).frame, "and one is enough");
    let focused = window.draw();
    assert!(focused.rgba != rest.rgba);

    assert!(window.front(false).frame, "a frame without it");
    assert!(window.draw().rgba == rest.rgba, "gone in that frame");
    assert_eq!(window.focused(), [true], "the button keeps the focus");
    assert!(window.front(true).frame, "a frame with it");
    assert!(window.draw().rgba == focused.rgba);
}

/// Content made a focus target (`popup_focus.rs`) goes by the same key as
/// the switch: Space or Enter, alone. Held, the key activates it at every
/// repeat, where a switch does nothing more
#[test]
fn a_focus_target_is_activated_by_space_or_enter_alone() {
    let mut window = Window::new(|| {
        let words = cosmic::widget::text("A row");
        crate::popup::focus_target("row", words)
            .on_activate(("row", true))
            .into()
    });
    let away = Point::new(200.0, 40.0);
    for named in [space(), enter()] {
        window.move_to(away);
        window.press();
        assert_eq!(window.focused(), [false]);
        let unfocused = window.send(key(named.clone(), alone(), false));
        assert!(unfocused.messages.is_empty() && !unfocused.captured);
        window.tab();
        for held in [false, true] {
            let heard = window.send(key(named.clone(), alone(), held));
            assert_eq!(heard.messages, [("row", true)], "{named:?}, held {held}");
            assert!(heard.captured);
        }
        let shifted = window.send(key(named.clone(), keyboard::Modifiers::SHIFT, false));
        assert!(shifted.messages.is_empty() && !shifted.captured);
    }
    let other = window.send(key(keyboard::Key::Character("a".into()), alone(), false));
    assert!(other.messages.is_empty() && !other.captured);
}
