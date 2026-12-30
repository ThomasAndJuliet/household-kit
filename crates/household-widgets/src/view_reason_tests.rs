// SPDX-License-Identifier: GPL-3.0-only

//! `None` alone is "nothing is in the way": every control, a choice of one and a
//! row of a menu are disabled by any text, and a text with nothing in it is
//! shown to nobody and is a mistake of the view.

use super::super::choice::numbered;
use super::super::part_tests::{boxes_in, mistakes_in, named};
use super::super::*;
use crate::button::ButtonLook;
use crate::window::fixture::Mounted;
use cosmic::iced::mouse::Button::Left;
use cosmic::iced::{Rectangle, Size};
use cosmic::widget::icon;
use std::time::Instant;

const ROOM: Size = Size::new(500.0, 300.0);
/// What is said of each, and whether it is a text with nothing in it
const REASONS: [(Option<&str>, bool); 4] = [
    (None, false),
    (Some(""), true),
    (Some(" "), true),
    (Some("Not now"), false),
];

/// Every control, disabled for `reason`, each called `control`.
fn controls(reason: Option<&'static str>) -> Vec<Part<'static, usize>> {
    let pin = || icon::from_name("view-pin-symbolic");
    let trees = || numbered(["Oak", "Pine", "Elm"]);
    let words = DisclosureWords {
        show_details: "Show details".into(),
        hide_details: "Hide details".into(),
    };
    let menu = || Menu::new().item(MenuItem::new("Fell", 1));
    let parts: Vec<Part<'static, usize>> = vec![
        ActionButton::secondary("Fell", 1).disabled(reason).into(),
        IconButton::new(pin(), "Fell", 1).disabled(reason).into(),
        IconToggle::new(pin(), "Pinned", true, usize::from)
            .disabled(reason)
            .into(),
        Disclosure::new(true, usize::from, &words)
            .disabled(reason)
            .into(),
        NavigationEntry::new("Trees", 1)
            .in_a_row()
            .disabled(reason)
            .into(),
        Switch::new(true, usize::from)
            .disabled(reason)
            .called("Trees"),
        Segments::new(trees(), &0, |at| at)
            .disabled(reason)
            .called("Trees"),
        Slider::new(0..=4, 1, 0, |_| 1)
            .disabled(reason)
            .called("Trees"),
        Dropdown::new(trees(), &0, |at| at)
            .disabled(reason)
            .called("Trees"),
        MenuButton::new(ButtonLook::Tertiary, "Sort")
            .disabled(reason)
            .opens(menu()),
        MenuButton::more("More").disabled(reason).opens(menu()),
    ];
    parts
        .into_iter()
        .map(|part| part.named("control"))
        .collect()
}

/// `part` at the top left of a window, and its box there.
fn window(part: Part<'static, usize>) -> (impl Fn() -> Element<'static, usize>, Rectangle) {
    let page = column(Kind::GroupSeparate, [part]);
    let at = {
        let _window = crate::window::Context::default().enter();
        named(&boxes_in(&page, ROOM.width, ROOM.height), "control")
    };
    let view = move || stages(Vec::<Part<'static, usize>>::new(), page.clone()).into();
    (view, at)
}

/// How often `part` is reported for a reason that says nothing.
fn unexplained(part: Part<'static, usize>) -> usize {
    let found = mistakes_in(part).into_iter();
    found
        .filter(|(_, mistake)| *mistake == Mistake::DisabledWithNoReason)
        .count()
}

// A press on it does nothing for any text. A text with nothing in it is no tip:
// a card is shown for such a control just where one is shown for it enabled.
#[test]
fn only_none_leaves_a_control_as_it_was() {
    let has_a_tip = |part: Part<'static, usize>| {
        let (view, at) = window(part);
        let mut window = Mounted::new(ROOM);
        window.frame(&view, Instant::now());
        window.point(&view, at.center());
        window.wait(&view);
        window.informing().is_some()
    };
    let enabled: Vec<_> = controls(None).into_iter().map(has_a_tip).collect();
    for (reason, is_blank) in REASONS {
        for (at, control) in controls(reason).into_iter().enumerate() {
            let (view, place) = window(control.clone());
            let mut window = Mounted::new(ROOM);
            window.frame(&view, Instant::now());
            let sent = window.press(&view, place.center(), Left);
            let acts = !sent.is_empty() || window.open_menu().is_some();
            assert_eq!(acts, reason.is_none(), "control {at}, {reason:?}");
            let tip = has_a_tip(control.clone());
            let says_why = reason.is_some() && !is_blank;
            assert_eq!(tip, says_why || enabled[at], "control {at}, {reason:?}");
            let found = unexplained(control);
            assert_eq!(found, usize::from(is_blank), "control {at}, {reason:?}");
        }
    }
}

// One choice alone: in a bar, and in the list of a dropdown, which is made and
// opened whatever its reason is.
#[test]
fn only_none_leaves_a_choice_as_it_was() {
    for (reason, is_blank) in REASONS {
        let trees = || {
            let mut trees: Vec<_> = numbered(["Oak", "Pine", "Elm"]).collect();
            trees[1] = trees[1].clone().disabled(reason);
            trees
        };
        let sends = if reason.is_none() {
            vec![1]
        } else {
            Vec::new()
        };
        let bar = Segments::new(trees(), &0, |at| at).called("Trees");
        let bar = bar.named("control");
        let (view, at) = window(bar.clone());
        let mut shown = Mounted::new(ROOM);
        shown.frame(&view, Instant::now());
        let sent = shown.press(&view, at.center(), Left);
        assert_eq!(sent, sends, "in a bar, {reason:?}");
        assert_eq!(unexplained(bar), usize::from(is_blank), "{reason:?}");

        let list = Dropdown::new(trees(), &0, |at| at).called("Trees");
        let list = list.named("control");
        let (view, at) = window(list.clone());
        let mut shown = Mounted::new(ROOM);
        shown.frame(&view, Instant::now());
        shown.press(&view, at.center(), Left);
        let row = shown.menu_row("Pine").expect("the list is open");
        shown.point(&view, row.center());
        assert_eq!(shown.click(&view), sends, "in a list, {reason:?}");
        assert_eq!(unexplained(list), usize::from(is_blank), "{reason:?}");
    }
}

// A row of a menu, in the menu itself, in one inside it and behind "Show more":
// it is greyed and sends nothing, and the part with the menu is reported for each.
#[test]
fn only_none_leaves_a_row_of_a_menu_as_it_was() {
    for (reason, is_blank) in REASONS {
        let row = || MenuItem::new("Fell", 1).disabled(reason);
        assert_eq!(
            row().tone() == crate::menu::RowTone::Greyed,
            reason.is_some()
        );
        let more = MenuButton::more("More");
        let menu = Menu::new().item(row());
        let inner = Menu::new().item(row());
        let whole = menu.clone().folder("Oak", inner.clone());
        let whole = whole.more("Show more", inner);
        let part = more.opens(menu).named("control");
        let (view, at) = window(part.clone());
        let mut shown = Mounted::new(ROOM);
        shown.frame(&view, Instant::now());
        shown.press(&view, at.center(), Left);
        let row = shown.menu_row("Fell").expect("the menu is open");
        shown.point(&view, row.center());
        assert_eq!(shown.click(&view).is_empty(), reason.is_some());
        let count = |every| if is_blank { every } else { 0 };
        assert_eq!(unexplained(part), count(1), "{reason:?}");
        let held = MenuButton::more("More").named("more");
        let sheet = row_of(held).menu(whole).named("sheet");
        assert_eq!(unexplained(sheet), count(3), "{reason:?}");
    }
}

fn row_of(part: Part<'static, usize>) -> Part<'static, usize> {
    row(Kind::ListRow, [part])
}
