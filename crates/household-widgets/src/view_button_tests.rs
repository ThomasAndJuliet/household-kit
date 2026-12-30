// SPDX-License-Identifier: GPL-3.0-only

//! The buttons as parts of a view (`view_button.rs`): their sizes, the smaller
//! form of a button with an icon, and what a press and a tip say in a window.

use super::part_tests::{block, named};
use super::*;
use crate::button::{ButtonLook, label_width};
use crate::spacing::{control_height, toggle_height};
use crate::test_renderer::renderer;
use crate::text_style::tests::WithInterfaceSize;
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Event, Rectangle, Size, mouse};
use cosmic::widget::icon;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

const ROOM: Size = Size::new(400.0, 200.0);

fn pin() -> icon::Handle {
    icon::from_name("view-pin-symbolic").handle()
}

/// `part`, called `part`, alone in a view
fn alone<M: Clone + 'static>(part: impl IntoPart<'static, M>) -> View<'static, M> {
    let column = column(Kind::GroupSeparate, [part.named("part")]);
    stages(Vec::<Part<'static, M>>::new(), column)
}

fn size_of(part: impl IntoPart<'static, u8>) -> Size {
    let boxes = alone(part).shown(&renderer(), ROOM).boxes();
    named(&boxes, "part").size()
}

// A button is a control high and as wide as its look makes its label; an icon
// button is a square of that height, and a toggle a square a toggle high. No
// state of any of them is another size. Each is a value that may be kept.
#[test]
fn a_button_has_one_size_in_every_state() {
    type Make = fn(&'static str, u8) -> ActionButton<u8>;
    let looks: [(ButtonLook, Make); 5] = [
        (ButtonLook::Primary, ActionButton::primary),
        (ButtonLook::Secondary, ActionButton::secondary),
        (ButtonLook::Tertiary, ActionButton::tertiary),
        (ButtonLook::Destructive, ActionButton::destructive),
        (
            ButtonLook::TertiaryDestructive,
            ActionButton::tertiary_destructive,
        ),
    ];
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for (look, make) in looks {
            let copy = || make("Copy", 1).other_labels(["Copied"]);
            let expected = Size::new(
                label_width(look, &["Copy", "Copied"], None, false),
                control_height(),
            );
            assert_eq!(size_of(copy()), expected, "{look:?}");
            let copied = make("Copied", 1).other_labels(["Copy"]);
            assert_eq!(size_of(copied), expected, "{look:?}");
            let disabled = copy().disabled("Nothing is selected");
            assert_eq!(size_of(disabled.clone()), expected, "{look:?}");
            let with_an_icon = || copy().icon(Icon::silent(pin()));
            let counts = || {
                let three = NonZeroU32::new(3).expect("a count");
                copy().icon(Icon::silent(pin()).mark(Mark::count(three, "3 running")))
            };
            // Known by its name, so that its mark is beside it
            let finished = || {
                let pin = icon::from_name("view-pin-symbolic");
                copy().icon(Icon::silent(pin).mark(Mark::finished("finished")))
            };
            for (ready, under_way) in [
                (copy(), copy().under_way(true)),
                (with_an_icon(), with_an_icon().under_way(true)),
                (counts(), counts().under_way(true)),
                (finished(), finished().under_way(true)),
            ] {
                assert_eq!(size_of(under_way.clone()), size_of(ready), "{look:?}");
                assert_eq!(check::<u8, _>(&under_way, &renderer()), []);
            }
            assert_eq!(
                check::<u8, _>(&copy().icon(Icon::silent(pin())), &renderer()),
                []
            );
            assert_eq!(check::<u8, _>(&disabled, &renderer()), []);
        }
        let button = IconButton::new(pin(), "Pin", 1_u8);
        let square = Size::new(control_height(), control_height());
        assert_eq!(size_of(button.clone()), square);
        assert_eq!(check::<u8, _>(&button, &renderer()), []);
        for on in [false, true] {
            let toggle = IconToggle::new(pin(), "Pinned", on, |_| 1_u8);
            let square = Size::new(toggle_height(), toggle_height());
            assert_eq!(size_of(toggle.clone()), square);
            assert_eq!(check::<u8, _>(&toggle, &renderer()), []);
        }
    }
}

/// A button with an icon, and in a room too narrow for it the smaller form
fn copy(reason: Option<&'static str>) -> View<'static, u8> {
    let copy = || {
        let copy = ActionButton::secondary("Copy the whole sheet", 1_u8);
        let copy = copy
            .icon(Icon::silent(pin()))
            .disabled(reason)
            .named("copy");
        column(Kind::GroupSeparate, [copy])
    };
    stages([copy()], copy().at(Level::Strong))
}

// The smaller form of a button with an icon is the icon alone: a lower stage
// has it, and the view says nothing of it. Its tip then says the label, which
// is not shown, and the reason where it cannot be pressed.
#[test]
fn a_button_with_an_icon_is_the_icon_alone_at_a_lower_level() {
    for (wide, is_small) in [(400.0, false), (100.0, true)] {
        let room = Size::new(wide, 200.0);
        for reason in [None, Some("Nothing is selected")] {
            let shown = copy(reason).shown(&renderer(), room);
            let button: Rectangle = named(&shown.boxes(), "copy");
            assert_eq!(button.width == control_height(), is_small);
            let view = move || copy(reason).into();
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            let sent = window.press(&view, button.center(), mouse::Button::Left);
            assert_eq!(sent.is_empty(), reason.is_some());
            window.wait(&view);
            window.frame(&view, Instant::now());
            let says = window.informing().is_some();
            assert_eq!(says, is_small || reason.is_some(), "{wide} {reason:?}");
        }
    }
}

// What was pressed is not asked for again while it is under way. Who pressed it by
// a key keeps their place, and can press it again when it is ready once more.
#[test]
fn what_is_under_way_is_not_asked_for_again() {
    let view = |under_way: bool| {
        move || {
            let delete = ActionButton::destructive("Delete", 1_u8).under_way(under_way);
            alone(delete).into()
        }
    };
    let (ready, busy) = (view(false), view(true));
    let delete = named(
        &alone(ActionButton::destructive("Delete", 1_u8))
            .shown(&renderer(), ROOM)
            .boxes(),
        "part",
    );
    let mut window = Mounted::new(ROOM);
    window.frame(&ready, Instant::now());
    window.tab(&ready, false);
    assert_eq!(window.key(&ready, Named::Enter), [1]);
    window.frame(&busy, Instant::now());
    assert!(window.key(&busy, Named::Enter).is_empty());
    window.frame(&ready, Instant::now());
    assert_eq!(window.key(&ready, Named::Enter), [1]);
    let left = mouse::Button::Left;
    assert_eq!(window.press(&ready, delete.center(), left), [1]);
    assert!(window.press(&busy, delete.center(), left).is_empty());
}

// The view is built again and again while something is under way. The busy mark goes
// on turning, in a button that is cut short too.
#[test]
fn a_busy_mark_turns_on_as_the_view_is_built_again() {
    for wide in [300.0, 100.0] {
        let view = || {
            let button = crate::button::Button::secondary("Copy the whole sheet");
            button.under_way(true).into()
        };
        let mut window = Mounted::new(Size::new(wide, 40.0));
        // A mark stands still in a window that is not in front
        let in_front = Event::Window(cosmic::iced::window::Event::Focused);
        let _: Vec<u8> = window.send(&view, &[in_front]);
        let start = Instant::now();
        let mut poses = Vec::new();
        for step in 0..6 {
            window.frame(&view, start + Duration::from_millis(200 * step));
            poses.push(window.drawn(&view));
        }
        poses.dedup();
        assert!(poses.len() > 3, "{} poses, {wide} wide", poses.len());
    }
}

// What a view says of a button is the button's tip, whether it is said before
// the button's name in the view or after it. A button with a label has no
// other, and an icon alone says its name until something else is said.
#[test]
fn what_a_view_says_of_a_button_is_its_tip() {
    const SAID: &str = "Remove the harbour";
    let icon = || IconButton::new(pin(), "Remove", 1_u8);
    let toggle = || IconToggle::new(pin(), "Pinned", true, |_| 1_u8);
    let label = || ActionButton::secondary("Remove", 1_u8);
    let more = || MenuButton::more("More about the harbour");
    // A box with nothing of its own to say, of which the words are said
    let on_a_box = |size: f32, words| block(size, size).tooltip(words);
    let on_the_label = |words| row(Kind::GroupSeparate, [label().into()]).tooltip(words);
    type Make<'a> = &'a dyn Fn() -> Part<'static, u8>;
    let icons: [(&str, Make<'_>, &str); 8] = [
        ("an icon", &|| icon().into(), "Remove"),
        ("said first", &|| icon().tooltip(SAID).named("a"), SAID),
        ("said last", &|| icon().named("a").tooltip(SAID), SAID),
        (
            "the reason",
            &|| icon().disabled("Not now").into(),
            "Remove\nNot now",
        ),
        (
            "the reason after what is said",
            &|| icon().disabled("Not now").tooltip(SAID),
            "Remove the harbour\nNot now",
        ),
        ("a toggle", &|| toggle().into(), "Pinned"),
        ("said of it", &|| toggle().named("a").tooltip(SAID), SAID),
        ("a menu's", &|| more().tooltip(SAID), SAID),
    ];
    for (what, part, words) in icons {
        let plain = || on_a_box(size_of(part()).width, words);
        assert!(said(part) == said(&plain), "{what}: {words:?}");
    }
    let labels: [(&str, Make<'_>, Option<&str>); 4] = [
        ("a label", &|| label().into(), None),
        ("said of it", &|| label().tooltip(SAID), Some(SAID)),
        (
            "the reason",
            &|| label().disabled("Not now").into(),
            Some("Not now"),
        ),
        (
            "the reason after what is said",
            &|| label().disabled("Not now").tooltip(SAID),
            Some("Remove the harbour\nNot now"),
        ),
    ];
    for (what, part, words) in labels {
        let plain = || on_the_label(words);
        assert!(said(part) == said(&plain), "{what}: {words:?}");
    }
}

/// What the card says of `part`, alone in a window
fn said(part: &dyn Fn() -> Part<'static, u8>) -> Vec<u8> {
    let of = Rectangle::new(cosmic::iced::Point::ORIGIN, size_of(part()));
    Mounted::said_of(&|| alone(part()).into(), ROOM, of)
}

// An icon button and a toggle send what they were given, on or off, and say
// their name in a tip.
#[test]
fn an_icon_sends_its_message_and_says_its_name() {
    let button = || alone(IconButton::new(pin(), "Pin", 1_u8)).into();
    let off = || alone(IconToggle::new(pin(), "Pinned", false, |_| 1_u8)).into();
    let on = || alone(IconToggle::new(pin(), "Pinned", true, |_| 1_u8)).into();
    let views: [&dyn Fn() -> Element<'static, u8>; 3] = [&button, &off, &on];
    for view in views {
        let mut window = Mounted::new(ROOM);
        window.frame(view, Instant::now());
        let at = cosmic::iced::Point::new(13.0, 13.0);
        assert_eq!(window.press(view, at, mouse::Button::Left), [1]);
        window.wait(view);
        window.frame(view, Instant::now());
        assert!(window.informing().is_some());
    }
}

// A toggle that is on is on the muted accent, to the corners' curve; one that
// is off is on nothing.
#[test]
fn a_toggle_that_is_on_is_drawn_on_the_muted_accent() {
    let (muted, _) = crate::muted_colours(&cosmic::Theme::light());
    let muted = [muted.r, muted.g, muted.b].map(|part| (part * 255.0).round() as u8);
    for on in [false, true] {
        let view = move || alone(IconToggle::new(pin(), "Pinned", on, |_| 1_u8)).into();
        let drawn = Mounted::new(ROOM).drawn(&view);
        // In the middle of its left side, clear of the icon
        let at = 13 * ROOM.width as usize + 2;
        let pixel = drawn.chunks(4).nth(at).expect("it is in the window");
        assert_eq!(pixel[..3] == muted, on, "{pixel:?} {muted:?}");
    }
}

// Assistive technology is told a button, called by its name, and whether it is
// on.
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_whether_a_toggle_is_on() {
    use iced_accessibility::accesskit::{Role, Toggled};
    for on in [false, true] {
        let toggle = IconToggle::new(pin(), "Pinned", on, |_| 1_u8);
        let told = super::part_tests::told(&toggle.into(), ROOM);
        let button = told.iter().find(|node| node.role() == Role::Button);
        let node = button.expect("a button");
        assert_eq!(node.label(), Some("Pinned"));
        assert_eq!(node.toggled(), Some(Toggled::from(on)));
    }
}
