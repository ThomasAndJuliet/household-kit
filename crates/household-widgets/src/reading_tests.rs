// SPDX-License-Identifier: GPL-3.0-only

//! Where the letters of a text that is read stand (`reading.rs`): laws over generated
//! texts, widths and passages, for each way in which the kit draws one.

use super::*;
use crate::test_renderer::renderer;
use crate::text_style::TextStyle;
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::text::Wrapping;

/// Numbers from a seed (SplitMix64), the same on every machine
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn text(&mut self) -> String {
        const WORDS: [&str; 9] = [
            "harbour",
            "i",
            "lamps",
            "a\u{301}b",
            "tide,",
            "caf\u{e9}",
            "WILLOW",
            "1,204",
            "elm.",
        ];
        const GAPS: [&str; 7] = [" ", " ", " ", " ", "  ", "\n", "\r\n"];
        let mut text = String::new();
        for _ in 0..1 + self.below(12) {
            text.push_str(WORDS[self.below(WORDS.len())]);
            text.push_str(GAPS[self.below(GAPS.len())]);
        }
        text.truncate(text.trim_end().len());
        text
    }
}

/// The ways in which a text is drawn
#[derive(Clone, Copy, Debug)]
enum Way {
    Wrapping,
    Centred,
    CutAtItsEnd,
    CutAtItsStart,
    Broken,
}

const WAYS: [Way; 5] = [
    Way::Wrapping,
    Way::Centred,
    Way::CutAtItsEnd,
    Way::CutAtItsStart,
    Way::Broken,
];

/// A text laid out in a room so wide
struct Laid {
    text: Box<dyn Reads>,
    tree: Tree,
    size: Size,
}

fn lay(element: Element<'static, ()>, text: Box<dyn Reads>, width: f32) -> Laid {
    let mut element = element;
    let mut tree = Tree::new(element.as_widget());
    let limits = layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY));
    let node = (element.as_widget_mut()).layout(&mut tree, &renderer(), &limits);
    let (tree, size) = (tree.children.remove(0), node.size());
    Laid { text, tree, size }
}

fn laid(words: &str, way: Way, width: f32) -> Laid {
    let style = TextStyle::Interface;
    let plain = || Box::new(Plain(words.to_owned().into()));
    let cut = |at: fn(EllipsizeHeightLimit) -> Ellipsize| {
        let at = at(EllipsizeHeightLimit::Lines(1));
        let text = style.text(words.to_owned());
        read(
            text.wrapping(Wrapping::None).ellipsize(at),
            words.to_owned(),
        )
    };
    match way {
        Way::Wrapping => lay(
            read(style.text(words.to_owned()), words.to_owned()),
            plain(),
            width,
        ),
        Way::Centred => {
            let text = style.text(words.to_owned()).width(Length::Fill);
            let text = text.align_x(cosmic::iced::alignment::Horizontal::Center);
            lay(read(text, words.to_owned()), plain(), width)
        }
        Way::CutAtItsEnd => lay(cut(Ellipsize::End), plain(), width),
        Way::CutAtItsStart => lay(cut(Ellipsize::Start), plain(), width),
        Way::Broken => {
            let (element, text) = crate::view::broken_for_tests(words.to_owned(), 2);
            lay(element, Box::new(text), width)
        }
    }
}

impl Reads for Box<dyn Reads> {
    fn source(&self) -> &str {
        (**self).source()
    }
    fn words(&self, passage: Range<usize>) -> String {
        (**self).words(passage)
    }
    fn around(&self, at: usize, unit: Unit) -> Range<usize> {
        (**self).around(at, unit)
    }
    fn blocks<'t>(&self, tree: &'t Tree, size: Size) -> Vec<Block<'t>> {
        (**self).blocks(tree, size)
    }
    fn letters(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        bounds: Rectangle,
        scale: f32,
        colour: Color,
        within: Rectangle,
    ) {
        (**self).letters(tree, renderer, bounds, scale, colour, within);
    }
    fn in_source(&self, tree: &Tree, drawn: usize) -> usize {
        (**self).in_source(tree, drawn)
    }
    fn in_drawn(&self, tree: &Tree, place: usize) -> usize {
        (**self).in_drawn(tree, place)
    }
}

impl Laid {
    fn lines(&self, passage: Range<usize>) -> Vec<Rectangle> {
        lines(&self.text, &self.tree, self.size, &passage)
    }

    fn place(&self, point: Point) -> usize {
        place(&self.text, &self.tree, self.size, point, Unit::Letter)
    }

    /// The word that a double click at `point` takes
    fn word(&self, point: Point) -> Range<usize> {
        let at = place(&self.text, &self.tree, self.size, point, Unit::Word);
        self.text.around(at, Unit::Word)
    }

    /// The letters that are seen whole, each with its bytes and its box: not those that
    /// an ellipsis stands for, nor one that reaches the edge, where it may be cut
    fn letters_seen(&self) -> Vec<(Range<usize>, Rectangle)> {
        let source = self.text.source().to_owned();
        let letters = source.grapheme_indices(true);
        let letters = letters.map(|(from, letter)| from..from + letter.len());
        let boxed = letters.filter_map(|it| match self.lines(it.clone()).as_slice() {
            [one] if one.width > 1.0 => Some((it, *one)),
            _ => None,
        });
        let boxed: Vec<_> = boxed.collect();
        let blocks = self.text.blocks(&self.tree, self.size);
        let hidden: Vec<Rectangle> = (blocks.iter())
            .flat_map(|block| {
                let runs = block.buffer.layout_runs();
                runs.filter_map(|run| {
                    let at = Point::new(Ellipsis::of(&run)?.x + 1.0, run.line_top + 1.0);
                    Some(Rectangle::new(at + (block.at - Point::ORIGIN), Size::UNIT))
                })
            })
            .collect();
        let stands_for = |it: &Rectangle| hidden.iter().any(|at| it.contains(at.position()));
        // The shaper can set a line that is cut at its start wider than its room
        let is_cut = |it: &Rectangle| it.x + it.width > self.size.width - 0.01;
        let whole = boxed.into_iter();
        whole
            .filter(|(_, it)| !stands_for(it) && !is_cut(it))
            .collect()
    }
}

/// Each generated text in each way at a few widths
fn each(mut with: impl FnMut(&Laid, &mut Random, &str)) {
    for seed in 0..60 {
        let mut random = Random(seed);
        let words = random.text();
        for way in WAYS {
            for width in [60.0, 130.0, 300.0, 900.0] {
                let laid = laid(&words, way, width);
                with(&laid, &mut random, &format!("{words:?} {way:?} {width}"));
            }
        }
    }
}

// The place under a letter is that letter: its start from the left half, its end from
// the right.
#[test]
fn the_place_under_a_letter_is_that_letter() {
    let mut met = 0;
    each(|laid, _, what| {
        let source = laid.text.source().to_owned();
        for (letter, at) in laid.letters_seen() {
            // A break shows as two blanks where a line has all the rest
            if source[letter.clone()].starts_with(['\r', '\n']) {
                continue;
            }
            // At the cut a place is at the far end of what is hidden, which is of the
            // line as it is written
            let start = source[..letter.start].rfind('\n').map_or(0, |at| at + 1);
            let end = source[letter.end..].find(['\r', '\n']);
            let end = end.map_or(source.len(), |at| letter.end + at);
            let middle = at.center();
            let before = laid.place(Point::new(middle.x - at.width / 4.0, middle.y));
            let after = laid.place(Point::new(middle.x + at.width / 4.0, middle.y));
            assert!(
                before == letter.start || before == start,
                "{what} {letter:?} {before}"
            );
            // Where the kit breaks the lines, the last has all the rest
            let ends = [letter.end, end, source.len()];
            assert!(ends.contains(&after), "{what} {letter:?} {after}");
            met += 1;
        }
    });
    assert!(met > 5_000, "{met}");
}

// The lines of a passage cover its letters and no others.
#[test]
fn the_lines_of_a_passage_cover_its_letters_and_no_others() {
    each(|laid, random, what| {
        let source = laid.text.source().to_owned();
        let mut places: Vec<usize> = source.grapheme_indices(true).map(|(at, _)| at).collect();
        places.push(source.len());
        let seen = laid.letters_seen();
        for _ in 0..6 {
            let (one, other) = (
                places[random.below(places.len())],
                places[random.below(places.len())],
            );
            let passage = one.min(other)..one.max(other);
            let lines = laid.lines(passage.clone());
            for (letter, at) in &seen {
                let covered = lines.iter().any(|line| line.contains(at.center()));
                let is_in = passage.start <= letter.start && letter.end <= passage.end;
                assert_eq!(covered, is_in, "{what} {passage:?} {letter:?}");
            }
        }
    });
}

// The words of two passages end to end are the words of both, and a text that is read
// to its cut is read whole.
#[test]
fn the_words_of_two_passages_are_the_words_of_both() {
    each(|laid, _, what| {
        let source = laid.text.source().to_owned();
        for (at, _) in source.grapheme_indices(true) {
            let both = laid.text.words(0..at) + &laid.text.words(at..source.len());
            assert_eq!(both, source, "{what} {at}");
        }
        let below = Point::new(laid.size.width + 50.0, laid.size.height + 50.0);
        assert_eq!(laid.place(below), source.len(), "{what}");
        assert_eq!(laid.place(Point::new(-50.0, -50.0)), 0, "{what}");
    });
}

// The word at a point is the one of the letter there, from both halves of that.
#[test]
fn the_word_at_a_point_is_the_one_of_the_letter_there() {
    each(|laid, _, what| {
        let source = laid.text.source().to_owned();
        for (letter, at) in laid.letters_seen() {
            if source[letter.clone()].starts_with(['\r', '\n']) {
                continue;
            }
            let words = source.split_word_bound_indices();
            let mut words = words.map(|(from, word)| from..from + word.len());
            let word = words.find(|word| word.contains(&letter.start));
            for by in [-0.25, 0.25] {
                let point = Point::new(at.center_x() + by * at.width, at.center_y());
                // Beside an ellipsis the place is at the far end of what that hides
                let place = laid.place(point);
                if [letter.start, letter.end].contains(&place) {
                    assert_eq!(Some(laid.word(point)), word, "{what} {letter:?} {by}");
                }
            }
        }
    });
}

#[test]
fn a_word_is_what_stands_between_its_bounds() {
    let text = "Tide, by night";
    assert_eq!(around(text, 2, Unit::Word), 0..4);
    assert_eq!(around(text, 4, Unit::Word), 4..5);
    assert_eq!(around(text, text.len(), Unit::Word), 9..14);
    assert_eq!(around("", 0, Unit::Word), 0..0);
    assert_eq!(around(text, 2, Unit::Whole), 0..text.len());
    assert_eq!(around(text, 2, Unit::Letter), 2..2);
}

// Inline text: the letters that show are those of the source, a formula is one letter,
// and a shortened one is copied whole from its cut.
#[cfg(feature = "content")]
#[test]
fn inline_text_is_read_by_its_source() {
    use crate::content::{InlineContent, inline_text_shared};
    use std::rc::Rc;
    let text = "The **bright** lamps of $x^2$ &amp; `tides` by night";
    let content = Rc::new(InlineContent::parse(text));
    for width in [90.0, 200.0, 900.0] {
        for lines in [crate::content::Lines::One, crate::content::Lines::Unlimited] {
            let inline = inline_text_shared(content.clone(), TextStyle::Interface).lines(lines);
            let words = crate::content::inline_words_for_tests(content.clone());
            let laid = lay(inline.into(), Box::new(words), width);
            let bright = text.find("bright").expect("it is there");
            let (from, to) = (
                laid.lines(bright..bright + 1),
                laid.lines(bright + 1..bright + 2),
            );
            assert_eq!((from.len(), to.len()), (1, 1), "{width} {lines:?}");
            let middle = from[0].center();
            assert_eq!(laid.place(Point::new(middle.x - 1.0, middle.y)), bright);
            assert_eq!(laid.text.around(bright + 2, Unit::Word), bright..bright + 6);
            let end = Point::new(5_000.0, 5_000.0);
            assert_eq!(laid.place(end), text.len(), "{width} {lines:?}");
        }
    }
}
