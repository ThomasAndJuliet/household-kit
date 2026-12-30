// SPDX-License-Identifier: GPL-3.0-only

//! The disclosure: one size open and closed, its name and its message.

use super::super::part_tests::{boxes_in, named};
use super::super::*;
use super::{Disclosure, DisclosureWords, chevron};
use crate::spacing::control_height;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::mouse;
use std::time::Instant;

pub(crate) fn words() -> DisclosureWords {
    DisclosureWords {
        show_details: "Show details".to_owned(),
        hide_details: "Hide details".to_owned(),
    }
}

fn disclosure(open: bool) -> Disclosure<bool> {
    Disclosure::new(open, |open| open, &words())
}

// It is drawn with the open chevron, and not with the filled triangle of a
// dropdown.
#[test]
fn it_has_the_open_chevron() {
    use cosmic::widget::icon::from_name;
    for (open, name) in [(true, "go-down-symbolic"), (false, "go-next-symbolic")] {
        let [is, expected] = [chevron(open), from_name(name)].map(|icon| icon.handle());
        assert_eq!(format!("{is:?}"), format!("{expected:?}"));
    }
}

// It is a square a control high, open and closed, and sends the message it was
// given.
#[test]
fn it_is_one_size_and_sends_its_message() {
    for open in [false, true] {
        assert_eq!(check::<bool, _>(&disclosure(open), &renderer()), []);
        let part: Part<'static, bool> = disclosure(open).named("more");
        let shown = named(&boxes_in(&part, 300.0, 100.0), "more");
        assert_eq!(shown.size(), Size::new(control_height(), control_height()));
        let view = move || {
            stages(
                Vec::<Part<'static, bool>>::new(),
                disclosure(open).named("more"),
            )
            .into()
        };
        let mut window = Mounted::new(Size::new(300.0, 100.0));
        window.frame(&view, Instant::now());
        let sent = window.press(&view, shown.center(), mouse::Button::Left);
        assert_eq!(sent, [!open]);
    }
}

// Assistive technology is told a button, called by what a press does, and
// whether what it shows is there.
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_whether_it_is_open() {
    use iced_accessibility::accesskit::Role;
    for (open, called) in [(false, "Show details"), (true, "Hide details")] {
        let told = crate::view::part_tests::told(&disclosure(open).into(), Size::new(300.0, 100.0));
        let button = told.iter().find(|node| node.role() == Role::Button);
        let node = button.expect("a button");
        assert_eq!(node.label(), Some(called));
        assert_eq!(node.is_expanded(), Some(open));
    }
}
