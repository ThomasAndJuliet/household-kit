// SPDX-License-Identifier: GPL-3.0-only

//! What every group that is one stop promises the keyboard, asked of each of the
//! kit's: the bar of choices, the section tabs and the tab strip. What only one of
//! them does is tested with that one.

use super::*;
use crate::button::Button;
use crate::focus::{FocusEffect, FocusProbe, give_focus};
use crate::layout::{Level, child};
use crate::switch_tests::{Flip, Window, alone, enter, key};
use crate::{segmented_control, tab_strip, tabs};
use cosmic::iced::keyboard::{Key, key::Named};
use cosmic::widget;

type Parts = &'static [&'static str];

/// A group of parts with these names, each of which publishes its own, with the
/// first of them chosen
type Group = fn(Parts) -> Element<'static, Flip>;

/// Each group, by its name in an assertion
const GROUPS: [(&str, Group); 3] = [
    ("choices", choices),
    ("sections", sections),
    ("strip", strip),
];
const ALL: Parts = &["Ash", "Elm", "Yew"];

fn choices(parts: Parts) -> Element<'static, Flip> {
    let choice = |name: &&'static str| segmented_control::Choice {
        label: (*name).into(),
        icon: None,
        message: Some((*name, true)),
        tip: None,
    };
    let choices = parts.iter().map(choice).collect();
    segmented_control::view(choices, Some(0), None, false)
}

fn sections(parts: Parts) -> Element<'static, Flip> {
    let tab = |name: &&str| tabs::Tab {
        label: (*name).into(),
        icon: widget::icon::from_name("computer-symbolic").handle(),
    };
    let model = tabs::Model::new(parts.iter().map(tab).collect(), 0);
    let named = |at| (ALL.get(at).copied().unwrap_or("none"), true);
    tabs::strip(Box::leak(Box::new(model)), tabs::Overflow::Dropdown, named).view(Level::Preferred)
}

fn strip(parts: Parts) -> Element<'static, Flip> {
    // A tab is itself wherever it stands, as an application's are
    let number = |name: &str| ALL.iter().position(|one| *one == name).unwrap_or(9) as u64;
    let order: Vec<_> = (parts.iter())
        .map(|name| tab_strip::TabId(number(name)))
        .collect();
    let model = tab_strip::TabStripModel::new(order.clone(), order.first().copied());
    let tabs = parts.iter().zip(order).map(|(name, id)| tab_strip::Tab {
        id,
        title: std::rc::Rc::new(|_| child(|_| widget::text(*name).into())),
        icon: None,
        identity: None,
        action: String::new(),
        preview: None,
        on_select: (*name, true),
        on_close: Some(("close", true)),
    });
    tab_strip::TabStrip::new("woods", &model, tabs.collect(), (), ()).view()
}

/// The group between two buttons
fn between(group: Group, parts: Parts) -> Window {
    Window::new(move || around(group, parts))
}

fn around(group: Group, parts: Parts) -> Element<'static, Flip> {
    let button = |name: &'static str| Button::secondary("Go").on_press((name, true)).into();
    // As much room as the group likes, so that no tab is out of view
    let group = cosmic::iced::widget::scrollable(group(parts))
        .direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
            Default::default(),
        ))
        .into();
    widget::column::with_children(vec![button("before"), group, button("after")]).into()
}

/// The key goes down, and whether it was taken
fn send(window: &mut Window, named: Named) -> bool {
    let heard = window.send(key(Key::Named(named), alone(), false));
    assert!(heard.messages.is_empty(), "{named:?} presses nothing");
    heard.captured
}

/// What Enter presses: that which has the focus
fn at(window: &mut Window) -> Option<&'static str> {
    let heard = window.send(key(enter(), alone(), false)).messages;
    heard.first().map(|(name, _)| *name)
}

/// Tab comes to the chosen part and goes on past the others, also from a part that
/// the arrows went to
#[test]
fn a_group_is_one_stop() {
    for (which, group) in GROUPS {
        let mut window = between(group, ALL);
        assert_eq!(window.focused().len(), 3, "{which}");
        for name in ["before", "Ash", "after"] {
            window.tab();
            assert_eq!(at(&mut window), Some(name), "{which}");
        }
        window.tab();
        window.tab();
        send(&mut window, Named::End);
        assert_eq!(at(&mut window), Some("Yew"), "{which}");
        assert_eq!(window.focused(), [false, true, false], "{which}");
        window.tab();
        assert_eq!(at(&mut window), Some("after"), "{which}");
    }
}

/// At an end the arrow that goes on from there is taken, and the part keeps the
/// focus. Without the focus in the group no key is the group's
#[test]
fn a_key_at_an_end_is_the_groups_and_goes_nowhere() {
    for (which, group) in GROUPS {
        let mut window = between(group, ALL);
        window.tab();
        assert!(!send(&mut window, Named::ArrowRight), "{which}");
        window.tab();
        for (named, name) in [
            (Named::ArrowLeft, "Ash"),
            (Named::End, "Yew"),
            (Named::ArrowRight, "Yew"),
        ] {
            assert!(send(&mut window, named), "{which}: {named:?}");
            assert_eq!(at(&mut window), Some(name), "{which}: {named:?}");
        }
    }
}

/// What gives the focus back by name reaches a part that is not the stop
#[test]
fn the_focus_is_given_to_any_part_by_its_name() {
    for (which, group) in GROUPS {
        let mut window = between(group, ALL);
        window.tab();
        window.tab();
        send(&mut window, Named::ArrowRight);
        let mut probe = FocusProbe::default();
        window.operate(&mut probe);
        assert!(probe.focused.is_some(), "{which}");
        window.tab();
        assert_eq!(at(&mut window), Some("after"), "{which}");
        window.operate(&mut give_focus(probe.focused, FocusEffect::MayMove));
        assert_eq!(at(&mut window), Some("Elm"), "{which}");
    }
}

/// The part that has the focus is taken away. In a group that is all there is to
/// choose from, the one now at its place has it, or the last. In a tab strip it is
/// the current tab, whose content is what is seen
#[test]
fn a_part_that_goes_leaves_the_focus_in_the_group() {
    for (which, group) in GROUPS {
        for (to, left, next) in [
            (Named::ArrowRight, &["Ash", "Yew"], "Yew"),
            (Named::End, &["Ash", "Elm"], "Elm"),
        ] {
            let mut window = between(group, ALL);
            window.tab();
            window.tab();
            send(&mut window, to);
            window.frame(std::time::Instant::now());
            window.show(move || around(group, left));
            window.frame(std::time::Instant::now());
            let next = if which == "strip" { "Ash" } else { next };
            assert_eq!(window.focused(), [false, true, false], "{which}: {to:?}");
            // The section tabs publish by place
            let place = left.iter().position(|name| *name == next);
            let next = match which {
                "sections" => place.and_then(|place| ALL.get(place)).copied(),
                _ => Some(next),
            };
            assert_eq!(at(&mut window), next, "{which}: {to:?}");
        }
    }
}
