// SPDX-License-Identifier: GPL-3.0-only

use super::super::label::{Lines, Text, TextTone};
use super::super::part_tests::{boxes_in, named};
use super::super::surface_tests::{bytes, drawn, same};
use super::super::{ActionButton, Kind, Label, TextStyle, column, frame, leaf, on_ground, stages};
use super::*;
use crate::window::fixture::Mounted;
use cosmic::iced::Point;
use std::time::Instant;

const LONG: &str = "The list is sorted by name, so the largest files can be anywhere in it.";

fn words() -> Part<'static, ()> {
    Label::new(LONG).named("words")
}

/// A square card, as one with a bar for its edge is.
fn square<'a, Message: 'a>(part: impl Into<Part<'a, Message>>) -> Part<'a, Message> {
    on_ground(Color::TRANSPARENT, part).corners(0.0).into()
}

// The bar is drawn from the top of the part to its end at whatever width the
// words wrap, and the part stands where its place says.
#[test]
fn the_bar_is_as_tall_as_what_it_stands_beside_at_every_width() {
    let theme = Theme::light();
    let ground = Color::WHITE;
    let ink = (Color::BLACK, Color::BLACK);
    let mut heights = Vec::new();
    for width in [220, 320, 700] {
        let card = square(words());
        for (part, left) in [
            (
                SideBar::beside_text(SideBarColour::Accent, words()).named("bar"),
                20.0,
            ),
            (SideBar::quoted(words()).named("bar"), 20.0),
            (
                SideBar::edge_of_card(Meaning::Success, card).named("bar"),
                Kind::Sample.inset().left,
            ),
        ] {
            let boxes = boxes_in(&part, width as f32, 400.0);
            let (whole, inner) = (named(&boxes, "bar"), named(&boxes, "bar/words"));
            // The card has its inset above and below the words as well
            let round = 2.0 * inner.y;
            assert_eq!(inner.x, left, "{width}");
            assert_eq!(whole.height, inner.height + round, "{width}");
            heights.push(whole.height);

            let view = part.named("view");
            let picture = drawn(&view, &theme, Size::new(width, 400), ground, ink);
            let bar: Vec<u32> = (0..400)
                .filter(|y| !same(picture.at(2, *y), bytes(ground)))
                .collect();
            let all: Vec<u32> = (0..whole.height as u32).collect();
            assert_eq!(bar, all, "{width}");
        }
    }
    assert!(heights[0] > heights[6], "the words wrap: {heights:?}");
}

// The card is the size that it is without the bar.
#[test]
fn a_bar_on_a_cards_edge_changes_nothing_of_the_card() {
    for words in [
        "lemma add_zero: n + 0 = n",
        "lemma add_comm: a + b = b + a",
        LONG,
    ] {
        let card = || {
            let code = leaf(Text::new(TextStyle::Monospace, words));
            on_ground(Color::TRANSPARENT, code).named("card")
        };
        let held = |part| {
            boxes_in(
                &column::<()>(Kind::RowList, [part]).named("all"),
                440.0,
                400.0,
            )
        };
        let barred = SideBar::edge_of_card(SideBarColour::Accent, card()).into_part();
        let (alone, barred) = (held(card()), held(barred));
        assert_eq!(
            named(&barred, "all/card"),
            named(&alone, "all/card"),
            "{words}"
        );
    }
}

#[test]
fn a_bar_has_its_themes_colour_and_a_muted_one_at_rest() {
    let size = Size::new(300, 40);
    for theme in [Theme::light(), Theme::dark()] {
        let page = crate::look::page(&theme);
        let at = |part: Part<'static, ()>| drawn(&part, &theme, size, page, (page, page)).at(1, 8);
        let accent: Color = theme.cosmic().accent_color().into();
        let muted = opaque(more_muted_accent(srgb(accent), theme.cosmic().is_dark));
        let bar = || SideBar::beside_text(SideBarColour::Accent, Label::new("Words"));
        let grey = Look::normal().border(&theme, State::Rest).color;
        for (part, colour) in [
            (bar().into(), accent),
            (bar().at_rest(true).into(), muted),
            (SideBar::quoted(Label::new("Words")), grey),
        ] {
            let (is, wanted) = (at(part), bytes(colour));
            assert!(same(is, wanted), "{is:?}, not {wanted:?}");
        }
        let failed = SideBar::edge_of_card(Meaning::Failure, square(Label::new("Words")));
        let tone = meaning::tones(Meaning::Failure, Ground::here().colour(&theme), &theme);
        assert!(same(at(failed.into()), bytes(tone.contour)));
    }
}

#[test]
fn a_press_reaches_the_part_and_the_bar_hears_none() {
    for (left, edge) in [(20.0, false), (0.0, true)] {
        let view = move || -> Element<'static, u8> {
            let button = ActionButton::primary("Open", 7_u8);
            let part = match edge {
                true => SideBar::edge_of_card(SideBarColour::Accent, square(button)),
                false => SideBar::beside_text(SideBarColour::Accent, button),
            };
            stages(Vec::<Part<'static, u8>>::new(), part.into_part()).into()
        };
        let mut window = Mounted::new(Size::new(300.0, 100.0));
        window.frame(&view, Instant::now());
        let inset = if edge {
            Kind::Sample.inset()
        } else {
            Padding::ZERO
        };
        let on_button = Point::new(left + inset.left + 12.0, inset.top + 12.0);
        assert_eq!(window.press(&view, on_button, mouse::Button::Left), [7]);
        let on_bar = Point::new(2.0, inset.top + 12.0);
        assert!(window.press(&view, on_bar, mouse::Button::Left).is_empty());
    }
}

#[test]
fn a_quotation_stands_inside_a_message() {
    let message = || {
        let quoted = SideBar::quoted(words()).named("quoted");
        let answer = Label::new("Sort it by size instead.").named("answer");
        let said = column(Kind::RowList, [quoted, answer]);
        SideBar::beside_text(SideBarColour::Accent, said).named("message")
    };
    let view = stages(Vec::<Part<'_, ()>>::new(), message());
    let room = Size::new(240.0, 300.0);
    assert_eq!(view.problems(&crate::test_renderer::renderer(), room), []);
    let boxes = boxes_in(&message(), room.width, room.height);
    let whole = named(&boxes, "message");
    let quoted = named(&boxes, "message/quoted");
    let answer = named(&boxes, "message/answer");
    assert_eq!((quoted.x, answer.x), (20.0, 20.0));
    assert_eq!(named(&boxes, "message/quoted/words").x, 40.0);
    assert_eq!(whole.y + whole.height, answer.y + answer.height);
}

/// Draws the examples of the design's card, light and dark, as
/// `side-bar-{light,dark}.ppm` in `HOUSEHOLD_EVIDENCE_DIR`.
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_side_bar() {
    let dir = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR");
    let caption = |text: &'static str| leaf(Lines::new(text, TextStyle::Caption));
    let who = |name: &'static str| {
        leaf(Lines::new(name, TextStyle::CaptionEmphasised).tone(TextTone::Accent))
    };
    let message = move |name, said: Vec<Part<'static, ()>>| {
        let lines = std::iter::once(who(name)).chain(said);
        SideBar::beside_text(SideBarColour::Accent, column(Kind::GroupRelated, lines)).into_part()
    };
    let say = |text: &'static str| Label::new(text).into_part();
    let cell = |bar: SideBarColour, rest, text: &'static str| {
        let code = leaf(Text::new(TextStyle::Monospace, text));
        let card = on_ground(Color::TRANSPARENT, code).corners(0.0);
        SideBar::edge_of_card(bar, card).at_rest(rest).into_part()
    };
    let view = move || -> Element<'static, ()> {
        let answered = message(
            "You",
            vec![
                SideBar::quoted(say(LONG)),
                say("Sort it by size instead."),
                SideBar::quoted(say("One button could serve all three pages.")),
                say("Yes, and put it in the header."),
            ],
        );
        let waiting = message(
            "You · waiting for the agent's next step",
            vec![say("Leave the header as it is for now.")],
        );
        let edited = SideBar::beside_text(
            SideBarColour::Accent,
            say("Addition does not depend on the order, which we prove by induction."),
        );
        let all = column(
            Kind::GroupRelated,
            [
                caption("Your message, answering two quoted passages"),
                answered,
                caption("Your message, not yet read by the agent"),
                waiting,
                caption("The paragraph being edited"),
                edited.into(),
                caption("Checked, at rest"),
                cell(
                    Meaning::Success.into(),
                    true,
                    "lemma add_zero: n + 0 = n\n  by simp",
                ),
                caption("Unfinished, at rest"),
                cell(
                    Meaning::Warning.into(),
                    true,
                    "lemma add_comm: a + b = b + a\n  sorry",
                ),
                caption("Failed, in hand"),
                cell(
                    Meaning::Failure.into(),
                    false,
                    "lemma add_one: n + 1 = n\n  by simp",
                ),
                caption("The goal under its cell"),
                cell(SideBarColour::Accent, true, "goal:\n  a + b = b + a"),
            ],
        );
        stages(Vec::<Part<'static, ()>>::new(), frame(Kind::Page, all)).into()
    };
    let room = Size::new(540.0, 840.0);
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let pixels = Mounted::new(room).under(theme).drawn(&view);
        let mut ppm = format!("P6\n{} {}\n255\n", room.width, room.height).into_bytes();
        for pixel in pixels.as_chunks::<4>().0 {
            ppm.extend_from_slice(&pixel[..3]);
        }
        let file = std::path::Path::new(&dir).join(format!("side-bar-{name}.ppm"));
        std::fs::write(file, ppm).expect("write the picture");
    }
}
