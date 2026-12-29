// SPDX-License-Identifier: GPL-3.0-only

//! The navigation entry as a part of a view (`view_navigation_entry.rs`):
//! its two shapes, that being current changes no box, and what a person
//! does with it in a window.

use super::part_tests::{block, boxes_in, named};
use super::*;
use crate::spacing::{SPACE_XS, SPACE_XXS, SPACE_XXXS, control_height, toggle_height};
use crate::test_renderer::renderer;
use crate::text_style::tests::WithInterfaceSize;
use crate::window::fixture::Mounted;
use cosmic::iced::advanced::widget::{Id, Operation, operation};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Point, Rectangle, Size, mouse};
use cosmic::widget::icon;
use std::time::Instant;

const WHY: &str = "Nothing here is changed";

fn mark() -> icon::Handle {
    icon::from_name("view-more-symbolic").handle()
}

/// How wide an entry is that has the room of its words: the words, the icon
/// and its gap where there is one, and the sides.
fn own_width(words: &str, icon: bool) -> f32 {
    let style = TextStyle::InterfaceEmphasised;
    let before = if icon {
        f32::from(style.letter_sized()) + SPACE_XXS
    } else {
        0.0
    };
    SPACE_XS + before + style.width_of(words) + SPACE_XS
}

/// Every kind of entry, with the same words.
fn every_entry() -> Vec<NavigationEntry<'static, u8>> {
    let mut entries = Vec::new();
    for icon in [false, true] {
        for in_a_row in [false, true] {
            for entry in [
                NavigationEntry::new("Harbour", 1),
                NavigationEntry::new("Harbour", 1).current(true),
                NavigationEntry::disabled("Harbour", WHY),
                NavigationEntry::disabled("Harbour", WHY).current(true),
            ] {
                let entry = if icon { entry.icon(mark()) } else { entry };
                entries.push(if in_a_row { entry.in_a_row() } else { entry });
            }
        }
    }
    entries
}

#[test]
fn an_entry_may_be_kept_by_value() {
    let renderer = renderer();
    for entry in every_entry() {
        assert_eq!(check::<u8, _>(&entry, &renderer), [], "{entry:?}");
    }
}

// The two shapes, at every interface size: in a list a control high and as
// wide as the list; in a row a toggle high and as wide as its words. Current
// or not, enabled or not, the box is the same.
#[test]
fn an_entry_has_the_box_of_its_shape_whatever_its_state() {
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for icon in [false, true] {
            for state in 0..4 {
                let entry = || {
                    let entry = match state {
                        0 => NavigationEntry::new("Harbour", ()),
                        1 => NavigationEntry::new("Harbour", ()).current(true),
                        2 => NavigationEntry::disabled("Harbour", WHY),
                        _ => NavigationEntry::disabled("Harbour", WHY).current(true),
                    };
                    if icon { entry.icon(mark()) } else { entry }
                };
                let list = column(
                    Kind::RowList,
                    [entry().named("first"), entry().named("second")],
                );
                let found = boxes_in(&list, 220.0, 200.0);
                let first = named(&found, "first");
                let what = format!("{size:?}, icon {icon}, state {state}");
                assert_eq!(first.size(), Size::new(220.0, control_height()), "{what}");
                let second = named(&found, "second");
                assert_eq!(second.y, control_height() + SPACE_XXXS, "{what}");

                let row = wrap(Kind::RowList, [entry().in_a_row().named("entry")]);
                let found = boxes_in(&row, 400.0, 200.0);
                let entry = named(&found, "entry");
                assert_eq!(entry.height, toggle_height(), "{what}");
                let own = own_width("Harbour", icon);
                assert!((entry.width - own).abs() < 0.01, "{entry:?} {own} {what}");
            }
        }
    }
}

// A wrapped row of them breaks where the next does not fit.
#[test]
fn entries_in_a_row_wrap() {
    let entries = ["Pine", "Elm", "Willow"]
        .map(|words| NavigationEntry::new(words, ()).in_a_row().named(words));
    let width = own_width("Pine", false) + SPACE_XXXS + own_width("Elm", false) + 1.0;
    let found = boxes_in(&wrap(Kind::RowList, entries), width, 200.0);
    assert_eq!(named(&found, "Elm").y, 0.0);
    assert_eq!(
        named(&found, "Willow").position(),
        Point::new(0.0, toggle_height() + SPACE_XXXS)
    );
}

/// A list of three entries in a window: an ordinary one, the current one and
/// a disabled one. `current` is the place being read.
fn list(current: u8) -> impl Fn() -> Element<'static, u8> {
    move || {
        stages(
            Vec::<Part<'static, u8>>::new(),
            column(
                Kind::RowList,
                [
                    NavigationEntry::new("Tides", 1)
                        .current(current == 1)
                        .into(),
                    NavigationEntry::new("Harbour", 2)
                        .current(current == 2)
                        .into(),
                    NavigationEntry::disabled("Willow", WHY).into_part(),
                    block(200.0, 10.0).into(),
                ],
            ),
        )
        .into()
    }
}

/// Gives the keyboard's focus to the control whose box is `at`, as Tab does on
/// its way through a view, and says the box that has it then. A press by
/// pointer does not move the focus.
pub(super) fn focus(
    window: &mut Mounted,
    view: &dyn Fn() -> Element<'static, u8>,
    at: Rectangle,
) -> Option<Rectangle> {
    struct Focus(Rectangle);
    impl Operation for Focus {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn focusable(
            &mut self,
            _: Option<&Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if bounds == self.0 {
                state.focus();
            } else {
                state.unfocus();
            }
        }
    }
    window.operate(view, &mut Focus(at));
    window.focused(view)
}

/// The box of the entry of number `at` in [`list`].
fn entry_box(at: usize) -> Rectangle {
    Rectangle {
        x: 0.0,
        y: at as f32 * (control_height() + SPACE_XXXS),
        width: 240.0,
        height: control_height(),
    }
}

const ROOM: Size = Size::new(240.0, 220.0);

// A press sends the entry's message, by the pointer anywhere in its box and by
// Enter while it has the focus; the current one too, as a press on it goes
// back to the start of its place.
#[test]
fn an_entry_is_pressed_by_pointer_and_by_key() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let view = list(2);
    for (at, message) in [(0, 1), (1, 2)] {
        // A window each: the toolkit's button is held down by Enter until the
        // pointer's next release, which it takes for itself.
        let mut window = Mounted::new(ROOM);
        window.frame(&view, Instant::now());
        let entry = entry_box(at);
        // Its far end, where there are no words
        let end = Point::new(entry.width - 4.0, entry.center_y());
        assert_eq!(window.press(&view, end, mouse::Button::Left), [message]);
        assert_eq!(focus(&mut window, &view, entry), Some(entry));
        assert_eq!(window.key(&view, Named::Enter), [message]);
    }
}

// A disabled one sends nothing, by pointer or by key, and its tip says why:
// the others have none, since their words are whole.
#[test]
fn a_disabled_entry_sends_nothing_and_says_why() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let view = list(1);
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());
    let disabled = entry_box(2);
    assert_eq!(
        window.press(&view, disabled.center(), mouse::Button::Left),
        Vec::<u8>::new()
    );
    assert_eq!(focus(&mut window, &view, disabled), Some(disabled));
    assert_eq!(window.key(&view, Named::Enter), Vec::<u8>::new());
    for (at, says) in [(0, false), (1, false), (2, true)] {
        window.point(&view, entry_box(at).center());
        window.wait(&view);
        assert_eq!(window.informing().is_some(), says, "entry {at}");
    }
}

// Words with less room than they need are cut, and the tip says them whole.
#[test]
fn words_that_are_cut_are_said_whole_in_the_tip() {
    const LONG: &str = "Willow, cedar and the pine by the harbour";
    let view = || -> Element<'static, u8> {
        stages(
            Vec::<Part<'static, u8>>::new(),
            column(Kind::RowList, [NavigationEntry::new(LONG, 1).into()]),
        )
        .into()
    };
    for (width, cut) in [(200.0, true), (500.0, false)] {
        assert_eq!(own_width(LONG, false) > width, cut);
        let mut window = Mounted::new(Size::new(width, 200.0));
        window.frame(&view, Instant::now());
        window.point(&view, Point::new(20.0, 10.0));
        window.wait(&view);
        assert_eq!(window.informing().is_some(), cut, "{width}");
    }
}

// Going from one place to the next repaints the two entries and moves
// nothing: outside their boxes no pixel changes. In both themes.
#[test]
fn the_current_entry_has_a_wash_over_its_whole_box() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        let mut window = Mounted::new(ROOM).under(theme);
        let first = window.drawn(&list(1));
        let second = window.drawn(&list(2));
        let changed: Vec<Point> = (first.chunks(4).zip(second.chunks(4)).enumerate())
            .filter(|(_, (was, is))| was != is)
            .map(|(at, _)| {
                let wide = ROOM.width as usize;
                Point::new((at % wide) as f32 + 0.5, (at / wide) as f32 + 0.5)
            })
            .collect();
        let (one, two) = (entry_box(0), entry_box(1));
        assert!(
            changed
                .iter()
                .all(|at| one.contains(*at) || two.contains(*at))
        );
        for entry in [one, two] {
            let middle = entry.center_y() + 0.5;
            for x in [0.5, entry.width - 0.5] {
                assert!(changed.contains(&Point::new(x, middle)), "{entry:?} at {x}");
            }
        }
    }
}
