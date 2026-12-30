// SPDX-License-Identifier: GPL-3.0-only

//! The words of a search: which texts they find, where they stand in one,
//! and how they are marked there.
//!
//! # How letters are compared
//!
//! "Whatever the case" is said of two letters by folding each: its capital,
//! and then the small letters of that. The two steps bring together what one
//! does not (`ß` and `SS`, the two small sigmas). One letter may fold to
//! several, so a text folded is not letter for letter the text, and may be
//! longer: a place in it is no place in the text. So every folded letter is
//! kept with the letter it came from ([`folded`]), a word is looked for among
//! the folded letters, and what is found is the letters they came from, whole.
//!
//! # A mark changes no box
//!
//! The text is laid out and drawn by the toolkit's own text widget, as it is
//! where nothing is marked. A mark is a box behind it ([`Marked`]): once the
//! text has been laid out, its own paragraph is asked where the letters
//! stand. Nothing about the text is said to the toolkit differently, so its
//! size, its breaks and its letters' places cannot be others.

use super::Value;
use crate::forward::InChild;
use cosmic::iced::advanced::renderer::{self, Quad};
use cosmic::iced::advanced::text::{Affinity, Paragraph as _, Renderer as TextRenderer};
use cosmic::iced::advanced::widget::{Operation, Tree, text::State, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay,
};
use cosmic::iced::{Background, Color, Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use std::ops::Range;
use std::rc::Rc;

/// The words of a search, made from what was typed. The same value says
/// which texts are found and marks the words in them, so that what is marked
/// is what was found ([`Label::marking`](super::Label::marking)).
///
/// ```
/// use household_widgets::view::SearchWords;
///
/// let words = SearchWords::typed("dark  Theme");
/// // Every word is somewhere in them, whatever the case.
/// assert!(words.find(["Theme", "Light or dark, or as the system is."]));
/// assert!(!words.find(["Theme", "The colours of the window."]));
/// // Where they stand in one text, in its bytes.
/// assert_eq!(words.places_in("A dark harbour"), [2..6]);
/// // Nothing typed finds everything and marks nothing.
/// assert!(SearchWords::typed("  ").find(["Tides"]));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Value)]
pub struct SearchWords {
    /// Each word, folded, and none of them empty.
    words: Rc<[Vec<char>]>,
}

impl SearchWords {
    /// The words of `typed`: what stands between its spaces.
    pub fn typed(typed: &str) -> Self {
        Self {
            words: typed
                .split_whitespace()
                .map(|word| folded(word).map(|(letter, _)| letter).collect())
                .collect(),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Whether `texts`, taken together, are found: every word is somewhere
    /// in one of them. No words find every text.
    pub fn find<'t>(&self, texts: impl IntoIterator<Item = &'t str>) -> bool {
        if self.is_empty() {
            return true;
        }
        let texts: Vec<Vec<char>> = texts
            .into_iter()
            .map(|text| folded(text).map(|(letter, _)| letter).collect())
            .collect();
        self.words.iter().all(|word| {
            texts
                .iter()
                .any(|text| text.windows(word.len()).any(|here| here == word))
        })
    }

    /// Where the words stand in `text`: ranges of its bytes, in order, that
    /// do not touch. Each is of whole letters.
    pub fn places_in(&self, text: &str) -> Vec<Range<usize>> {
        if self.is_empty() {
            return Vec::new();
        }
        let (letters, from): (Vec<char>, Vec<Range<usize>>) = folded(text).unzip();
        let mut found: Vec<Range<usize>> = self
            .words
            .iter()
            .flat_map(|word| {
                letters
                    .windows(word.len())
                    .zip(from.windows(word.len()))
                    .filter(move |(here, _)| here == word)
                    .filter_map(|(_, from)| Some(from.first()?.start..from.last()?.end))
            })
            .collect();
        found.sort_by_key(|place| place.start);
        let mut places: Vec<Range<usize>> = Vec::with_capacity(found.len());
        for place in found {
            match places.last_mut() {
                Some(last) if place.start <= last.end => last.end = last.end.max(place.end),
                _ => places.push(place),
            }
        }
        places
    }
}

/// The letters of `text`, folded (the module's documentation), each with the
/// bytes of the letter it came from.
fn folded(text: &str) -> impl Iterator<Item = (char, Range<usize>)> + '_ {
    text.char_indices().flat_map(|(at, letter)| {
        let from = at..at + letter.len_utf8();
        letter
            .to_uppercase()
            .flat_map(char::to_lowercase)
            .map(move |folded| (folded, from.clone()))
    })
}

/// How strong a mark is over what is behind the text: the design library's
/// highlight (`colouring/highlight`), of the accent.
const MARK: f32 = 0.32;

/// `text`, which reads `content`, with `words` marked in it.
pub(super) fn marked<'a, Message: 'a>(
    text: widget::Text<'a, Theme, Renderer>,
    content: &str,
    words: &SearchWords,
) -> Element<'a, Message> {
    Element::new(Marked {
        content: text.into(),
        places: by_line(content, &words.places_in(content)),
    })
}

/// `places` in `content` as a paragraph takes them: each with the number of
/// its line, where a line is what stands between two line breaks that are
/// written in the text, and with its bytes counted from the line's start. No
/// word has a break in it, so each place is in one line.
fn by_line(content: &str, places: &[Range<usize>]) -> Vec<(usize, Range<usize>)> {
    let mut start = 0;
    let mut of_lines = Vec::with_capacity(places.len());
    for (number, line) in content.split('\n').enumerate() {
        let end = start + line.len();
        of_lines.extend(
            places
                .iter()
                .filter(|place| place.start >= start && place.end <= end)
                .map(|place| (number, place.start - start..place.end - start)),
        );
        start = end + 1;
    }
    of_lines
}

/// A text with a mark behind some of its letters (the module's
/// documentation). It is the text widget in every other way.
struct Marked<'a, Message> {
    content: Element<'a, Message>,
    /// The marked places, by line.
    places: Vec<(usize, Range<usize>)>,
}

impl<Message> Marked<'_, Message> {
    /// The boxes of the marks, each a full line high, where the text is laid
    /// out in `bounds`; none reaches out of it, where the text is cut. There
    /// are none where `text` does not hold the state of a text widget.
    fn boxes(&self, text: &Tree, bounds: Rectangle) -> Vec<Rectangle> {
        type Paragraph = <Renderer as TextRenderer>::Paragraph;
        let state = match &text.state {
            tree::State::Some(state) => state.downcast_ref::<State<Paragraph>>(),
            tree::State::None => None,
        };
        let Some(state) = state else {
            return Vec::new();
        };
        let paragraph = state.paragraph.raw();
        // Where the text widget draws the paragraph
        let anchor = bounds.anchor(
            paragraph.min_bounds(),
            paragraph.align_x(),
            paragraph.align_y(),
        );
        self.places
            .iter()
            .flat_map(|(line, place)| {
                paragraph.highlight(
                    *line,
                    (place.start, Affinity::After),
                    (place.end, Affinity::Before),
                )
            })
            .filter_map(|mark| (mark + Vector::new(anchor.x, anchor.y)).intersection(&bounds))
            .collect()
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for Marked<'a, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, operate, update, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let (false, Some(text)) = (self.places.is_empty(), tree.children.first()) {
            let mut colour = Color::from(theme.cosmic().accent_color());
            colour.a = MARK;
            for mark in self.boxes(text, layout.bounds()) {
                renderer.fill_quad(
                    Quad {
                        bounds: mark,
                        snap: true,
                        ..Quad::default()
                    },
                    Background::Color(colour),
                );
            }
        }
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}
