// SPDX-License-Identifier: GPL-3.0-only

//! The slider as a part of a view: the room of its rail and of its value.

use super::super::part_tests::{block, boxes_in, named};
use super::super::*;
use super::Slider;
use crate::settings::{SettingRow, SettingsSection};
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::{Point, Rectangle, mouse};
use std::time::Instant;

fn percent(value: i32) -> Slider<'static, i32> {
    Slider::new(0..=100, 1, value, |value| value).says(|value| format!("{value}%"))
}

// Its leaves may be kept by value: neither the value nor its words change a
// size.
#[test]
fn its_parts_may_be_kept_by_value() {
    let renderer = renderer();
    for value in [0, 50, 100, 250] {
        for slider in [percent(value), percent(value).disabled("It is opaque")] {
            let (rail, said, _) = slider.leaves();
            assert_eq!(check::<i32, _>(&rail, &renderer), []);
            assert_eq!(check::<i32, _>(&said, &renderer), []);
        }
    }
}

// One with more steps than its rail prefers to be long is a mistake, said of its
// part, and it asks for no more than its two ends and the value it has. At that
// number it is none, and every value is measured.
#[test]
fn more_steps_than_the_rail_is_long_is_a_mistake() {
    let of = |last, step| Slider::new(0..=last, step, 7, |value| value);
    let mistakes = |slider: Slider<'static, i32>| -> Vec<(String, Mistake)> {
        let view = stages(
            Vec::<Part<'static, i32>>::new(),
            slider.called("Depth").named("depth"),
        );
        let found = view.problems(&renderer(), Size::new(400.0, 100.0));
        (found
            .into_iter()
            .map(|problem| (problem.part, problem.mistake)))
        .collect()
    };
    let measured = |slider: Slider<'static, i32>| slider.leaves().1.all.len();
    assert_eq!(mistakes(of(160, 1)), []);
    assert_eq!(measured(of(160, 1)), 161);
    assert_eq!(mistakes(of(10_000, 100)), []);
    for last in [161, i32::MAX] {
        let mistake = Mistake::MoreStepsThanTheRail {
            steps: last.unsigned_abs(),
            rail: 160.0,
        };
        assert_eq!(mistakes(of(last, 1)), [("depth".to_owned(), mistake)]);
        assert_eq!(measured(of(last, 1)), 3);
    }
    let boxes = boxes_in(&of(i32::MAX, 1).named("depth"), 400.0, 100.0);
    assert_eq!(named(&boxes, "depth").width, 400.0);
}

// Beside what grows more it has the width it prefers: a rail of a label's floor
// and the room of its widest value. The rail comes down to half of that, and
// takes what it is given.
#[test]
fn its_rail_shrinks_to_half_and_grows() {
    let style = TextStyle::Interface;
    let room = style.width_of("100%").ceil();
    let rail_in = |wide: f32| {
        let part: Part<'static, i32> = percent(5).named("slider");
        let shown = named(&boxes_in(&part, wide, 100.0), "slider");
        assert_eq!(shown.height, crate::spacing::control_height());
        shown.width - 12.0 - room
    };
    assert_eq!(rail_in(500.0), 500.0 - 12.0 - room);
    assert_eq!(rail_in(12.0 + room + 80.0), 80.0);
    let fixed: Part<'static, i32> = row(
        Kind::GroupRelated,
        [block(10.0, 10.0).into(), percent(5).fixed().named("slider")],
    );
    let shown = named(&boxes_in(&fixed, 500.0, 100.0), "slider");
    assert_eq!(shown.width, 160.0 + 12.0 + room);
}

/// The box of a slider at `value` in a card `wide` wide
fn in_a_card(value: i32, wide: f32) -> Vec<(String, Rectangle)> {
    let row = SettingRow::new("Opacity of the pane", percent(value));
    let section = SettingsSection::new("sheets", "Sheets").rows([("opacity", row)]);
    let view = stages(Vec::<Part<'static, i32>>::new(), Part::from(section));
    view.shown(&renderer(), Size::new(wide, 500.0)).boxes()
}

// Nothing moves as it goes from one end to the other, in no room; and at 200
// wide it does not have to scroll sideways.
#[test]
fn nothing_moves_from_end_to_end() {
    for wide in (200..=900_u16).step_by(20).map(f32::from) {
        let first = in_a_card(0, wide);
        for value in [1, 9, 10, 55, 99, 100] {
            assert_eq!(in_a_card(value, wide), first, "{value} at {wide}");
        }
    }
    let narrow = in_a_card(100, 200.0);
    let (row, control) = (
        named(&narrow, "sheets/card/opacity"),
        named(&narrow, "sheets/card/opacity/control"),
    );
    // Its row's room, with no bar under it
    assert_eq!(control.width, 200.0 - 48.0);
    assert_eq!(row.y + row.height - control.y - control.height, 8.0);
}

// What a view says of it does not hide why it cannot be moved: the card has both,
// the reason on its own line.
#[test]
fn what_a_view_says_of_it_does_not_hide_the_reason() {
    let room = Size::new(300.0, 160.0);
    let of = Rectangle::new(Point::ORIGIN, Size::new(300.0, 32.0));
    let said = |reason: Option<&'static str>, words: &'static str| {
        let slider = move || percent(50).disabled(reason).tooltip(words);
        let view = move || stages(Vec::<Part<'static, i32>>::new(), slider()).into();
        Mounted::said_of(&view, room, of)
    };
    let both = said(Some("The theme is opaque"), "Of the window");
    assert!(both == said(None, "Of the window\nThe theme is opaque"));
    assert!(both != said(None, "Of the window"));
}

// In a view it sends what it is dragged to, and the part's tip is the reason
// where it cannot be moved.
#[test]
fn it_sends_its_value_and_says_why_it_cannot_be_moved() {
    for is_opaque in [false, true] {
        let view = move || {
            let slider = percent(50).disabled(is_opaque.then_some("The theme is opaque"));
            stages(Vec::<Part<'static, i32>>::new(), slider.named("slider")).into()
        };
        let mut window = Mounted::new(Size::new(300.0, 60.0));
        window.frame(&view, Instant::now());
        let sent = window.press(&view, Point::new(1.0, 16.0), mouse::Button::Left);
        assert_eq!(sent.first(), (!is_opaque).then_some(&0));
        window.wait(&view);
        assert_eq!(window.informing().is_some(), is_opaque);
    }
}
