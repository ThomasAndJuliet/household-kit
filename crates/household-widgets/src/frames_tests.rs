// SPDX-License-Identifier: GPL-3.0-only
//! The frame policy's table, and the module's example. The busy mark's
//! frames through the native runtime are in `busy_tests`.

use super::*;

const MOTION: Ask = Ask::Claimed(Kind::Motion);
const TIMER: Ask = Ask::Claimed(Kind::Timer);
const CHANGE: Ask = Ask::Claimed(Kind::Change);

/// The module's table, row by row
#[test]
fn each_kind_of_frame_has_its_rule() {
    let front = Window {
        focused: true,
        suspended: false,
    };
    let behind = Window {
        focused: false,
        ..front
    };
    let hidden = Window {
        suspended: true,
        ..front
    };
    // In front: all as asked
    for ask in [MOTION, TIMER, CHANGE, Ask::Unclaimed] {
        assert_eq!(decide(&front, ask), Grant::Keep, "{ask:?}");
    }
    // Behind others: the busy mark held, the rest as asked
    assert_eq!(decide(&behind, MOTION), Grant::Hold);
    for ask in [TIMER, CHANGE, Ask::Unclaimed] {
        assert_eq!(decide(&behind, ask), Grant::Keep, "{ask:?}");
    }
    // Hidden: nothing
    for ask in [MOTION, TIMER, CHANGE, Ask::Unclaimed] {
        assert_eq!(decide(&hidden, ask), Grant::Drop, "{ask:?}");
    }
}

/// The module's example, step by step
#[test]
fn the_module_example_holds() {
    let mut win = Window {
        focused: true,
        suspended: false,
    };
    // In use or idle: the mark's frames kept, a caret's blink as asked
    assert_eq!(decide(&win, MOTION), Grant::Keep);
    assert_eq!(decide(&win, Ask::Unclaimed), Grant::Keep);
    // Behind others: the mark held, a running time kept, a caret's blink
    // as asked
    win.focused = false;
    assert_eq!(decide(&win, MOTION), Grant::Hold);
    assert_eq!(decide(&win, TIMER), Grant::Keep);
    assert_eq!(decide(&win, Ask::Unclaimed), Grant::Keep);
    // Minimised: nothing
    win.suspended = true;
    assert_eq!(decide(&win, MOTION), Grant::Drop);
    assert_eq!(decide(&win, TIMER), Grant::Drop);
}

/// The record: behind others and shown until told; a popup of its own
/// with the keyboard keeps it in front; read from another thread
#[test]
fn a_windows_presence_is_its_own_and_its_popups() {
    let presence = Presence::default();
    assert!(!presence.focused() && !presence.suspended());
    presence.set_window_focused(true);
    presence.set_window_focused(false);
    presence.popup_took_keyboard();
    assert!(presence.focused(), "its popup has the keyboard");
    presence.popup_left_keyboard();
    assert!(!presence.focused());
    presence.popup_left_keyboard();
    assert!(!presence.focused(), "a stray leave does not go below none");
    presence.set_window_focused(true);
    let elsewhere = presence.clone();
    assert!(
        std::thread::spawn(move || elsewhere.focused())
            .join()
            .unwrap_or(false)
    );
}
