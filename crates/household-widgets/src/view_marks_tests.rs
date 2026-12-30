// SPDX-License-Identifier: GPL-3.0-only

//! The words of a search (`view_marks.rs`): what they find, where they
//! stand, and that marking them changes nothing but what is behind them.

use super::part_tests::drawn_in;
use super::surface_tests::{Picture, bytes, drawn, same};
use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::{Color, Rectangle, Size};

/// The letters of `text` that `typed` marks, place by place.
fn marked<'t>(typed: &str, text: &'t str) -> Vec<&'t str> {
    SearchWords::typed(typed)
        .places_in(text)
        .into_iter()
        .map(|place| &text[place])
        .collect()
}

// Every word typed is somewhere in the texts together, whatever the case,
// and it may be a part of a word there.
#[test]
fn texts_are_found_by_every_word_whatever_the_case() {
    let texts = ["Harbour lights", "How bright the lamps are, by night."];
    for typed in ["", "  ", "harbour", "LAMPS har", "bright HARB", "ight"] {
        assert!(SearchWords::typed(typed).find(texts), "{typed:?}");
    }
    for typed in ["harbour tides", "harbourlights", "lights,"] {
        assert!(!SearchWords::typed(typed).find(texts), "{typed:?}");
    }
    // A word does not run from one text into the next.
    assert!(!SearchWords::typed("lightshow").find(["Lights", "how"]));
    assert!(!SearchWords::typed("pine").find([]));
}

// Each place a word stands is marked, each once, and two words that overlap
// or touch are one place.
#[test]
fn every_place_is_marked_and_none_twice() {
    assert_eq!(marked("elm", "Elm by elm"), ["Elm", "elm"]);
    assert_eq!(marked("tide tides", "Tides"), ["Tides"]);
    assert_eq!(marked("wil low", "Willow"), ["Willow"]);
    assert_eq!(marked("ana", "banana"), ["anana"]);
    assert_eq!(marked("pine", "Cedar"), Vec::<&str>::new());
    assert_eq!(marked("", "Cedar"), Vec::<&str>::new());
}

// A letter whose small form is another length, before the word and in it.
// `İ` is two bytes and its small form three; `ß` is one letter and its
// capital two; `ẞ` is three bytes and its small form two; `K` is the kelvin
// sign, three bytes, whose small form is one. The letters marked are the
// text's own, whole.
#[test]
fn a_text_whose_small_letters_have_another_length_is_marked_rightly() {
    assert_eq!(marked("tide", "İİİ Tide"), ["Tide"]);
    assert_eq!(marked("tide", "ẞK Tide pool"), ["Tide"]);
    assert_eq!(marked("STRASSE", "Die Straße"), ["Straße"]);
    assert_eq!(marked("straße", "STRASSE am Hafen"), ["STRASSE"]);
    assert_eq!(marked("s", "Maß"), ["ß"]);
    assert_eq!(marked("ΟΔΟΣ", "η οδος"), ["οδος"]);
    assert_eq!(marked("οδός", "ΟΔΌΣ"), ["ΟΔΌΣ"]);
    assert_eq!(marked("élan", "ÉLAN"), ["ÉLAN"]);
}

const TITLE: &str = "Harbour lights by the willow";
const ABOUT: &str = "How bright the lamps of the harbour are\nwhile the tide is out, from dusk.";

/// The labels a mark is tested in: with a description and without, on one
/// line and wrapping.
fn labels() -> [Label<'static>; 4] {
    [
        Label::new(TITLE),
        Label::new(TITLE).description(ABOUT),
        Label::new(TITLE).one_line(),
        Label::new(TITLE).description(ABOUT).one_line(),
    ]
}

fn view_of(part: impl IntoPart<'static, ()>) -> View<'static, ()> {
    stages(Vec::<Part<'static, ()>>::new(), part.into_part())
}

// A mark changes no box. At every width a label with words marked in it is
// laid out as the same label without: every box, down to the text widgets'
// own, and so every line break, which would change a height.
#[test]
fn a_mark_changes_no_box() {
    let renderer = renderer();
    for typed in ["harbour", "l i t", "harbour lights by the willow", "of"] {
        let words = SearchWords::typed(typed);
        for (at, plain) in labels().into_iter().enumerate() {
            let marked = plain.clone().marking(&words);
            for width in (60..460).step_by(7) {
                let room = Size::new(width as f32, 400.0);
                // Nothing kept from the one to the other: a label's marks
                // are no part of its value.
                crate::layout::drop_kept();
                let before = drawn_in(view_of(plain.clone()), &renderer, room);
                crate::layout::drop_kept();
                let after = drawn_in(view_of(marked.clone()), &renderer, room);
                assert_eq!(before, after, "{typed:?}, label {at}, {width}");
            }
            assert_eq!(check::<(), _>(&marked, &renderer), []);
        }
    }
}

/// The boxes of the pixels that differ, line by line: for each row of
/// pixels, whether anything in it changed.
fn changed(before: &Picture, after: &Picture, size: Size<u32>) -> Vec<(u32, u32)> {
    let all = (0..size.height).flat_map(|y| (0..size.width).map(move |x| (x, y)));
    all.filter(|&(x, y)| before.at(x, y) != after.at(x, y))
        .collect()
}

// What is drawn: the letters where they were, and behind the found ones the
// accent, a full line high. Off the marks no pixel is another, and a pixel
// that is the text's own colour is that colour still. In both themes.
#[test]
fn a_mark_is_behind_the_letters_and_a_line_high() {
    let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
    for (theme, ground, ink) in [
        (cosmic::Theme::light(), Color::WHITE, Color::BLACK),
        (cosmic::Theme::dark(), Color::BLACK, Color::WHITE),
    ] {
        let size = Size::new(400, 60);
        let picture = |label: Label<'static>| {
            let part = label.named("label");
            drawn(&part, &theme, size, ground, (ink, ink))
        };
        let label = Label::new("Harbour lights").description("By the harbour");
        let plain = picture(label.clone());
        let marked = picture(label.marking(&SearchWords::typed("harbour")));
        let mut accent: Color = theme.cosmic().accent_color().into();
        accent.a = 0.32;
        let mark = bytes(crate::kept::flat(accent.into(), ground));

        // The first text's word is at the start of a line of 20; the second's is
        // after "By the ", in a line of 18 that starts 4 lower.
        let title = Rectangle {
            x: 0.0,
            y: 0.0,
            width: TextStyle::Interface.width_of("Harbour"),
            height: 20.0,
        };
        let about = Rectangle {
            x: TextStyle::Caption.width_of("By the "),
            y: 24.0,
            width: TextStyle::Caption.width_of("harbour"),
            height: 18.0,
        };
        for (x, y) in changed(&plain, &marked, size) {
            let at = Rectangle::new(
                cosmic::iced::Point::new(x as f32, y as f32),
                Size::new(1.0, 1.0),
            );
            let near = |place: Rectangle| at.intersection(&place.expand(1.0)).is_some();
            assert!(near(title) || near(about), "{x},{y} is off both marks");
        }
        for place in [title, about] {
            // The first and the last row of the line, above and below the
            // letters, from side to side
            for y in [place.y, place.y + place.height - 1.0] {
                for x in [place.x + 1.0, place.center_x(), place.x + place.width - 2.0] {
                    let (x, y) = (x as u32, y as u32);
                    assert!(
                        same(marked.at(x, y), mark),
                        "{x},{y}: {:?} and not {mark:?}",
                        marked.at(x, y)
                    );
                }
            }
        }
        let mut letters = 0;
        for y in 0..size.height {
            for x in 0..size.width {
                if plain.at(x, y) == bytes(ink) {
                    letters += 1;
                    assert_eq!(marked.at(x, y), bytes(ink), "{x},{y}");
                }
            }
        }
        assert!(letters > 20, "{letters}");
    }
}

// A word found on the second of the lines written in a text is marked there,
// and one that is cut off with the end of its line is not marked beside it.
#[test]
fn a_mark_is_on_its_own_line_and_inside_the_text() {
    let theme = cosmic::Theme::light();
    let size = Size::new(200, 60);
    let picture = |label: Label<'static>, typed: &str| {
        let part = label.marking(&SearchWords::typed(typed)).named("label");
        drawn(
            &part,
            &theme,
            size,
            Color::WHITE,
            (Color::BLACK, Color::BLACK),
        )
    };
    let line = TextStyle::Interface.line() as u32;
    let two = || Label::new("Pine\nElm");
    let found = changed(&picture(two(), ""), &picture(two(), "elm"), size);
    assert!(!found.is_empty());
    assert!(found.iter().all(|&(_, y)| y >= line && y < 2 * line));

    let cut = || Label::new("Harbour lights by the pine and the willow").one_line();
    let found = changed(&picture(cut(), ""), &picture(cut(), "willow"), size);
    assert_eq!(found, [], "the word is not shown");
}
