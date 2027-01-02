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
//! A mark is a box behind a passage of a text that is read, as a selection is one
//! ([`crate::reading`]).

use super::Value;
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
