// SPDX-License-Identifier: GPL-3.0-only

//! The characters of a text as a person counts them: a letter with its marks is one. A caret
//! stands between two of them, so a place in a box is a number of characters.

use unicode_segmentation::UnicodeSegmentation;

/// The characters of a text, counted as Iced's field counts them. **Each question goes
/// through the text once**, however long it is: a log can be pasted into a name by mistake.
///
/// It is counted where it is and not copied, so nothing of a secret stays behind.
pub(crate) struct Characters<'t>(&'t str);

impl<'t> Characters<'t> {
    pub(crate) fn of(text: &'t str) -> Self {
        Self(text)
    }

    /// Where each begins
    fn starts(&self) -> impl Iterator<Item = usize> {
        work(self.0);
        self.0.grapheme_indices(true).map(|(byte, _)| byte)
    }

    pub(crate) fn count(&self) -> usize {
        self.starts().count()
    }

    /// Where the character `at` begins, or the end of the text
    pub(crate) fn byte_at(&self, at: usize) -> usize {
        self.starts().nth(at).unwrap_or(self.0.len())
    }

    /// How many characters there are up to `byte`. A mark that joins the letter before it is
    /// one character with that
    pub(crate) fn up_to(&self, byte: usize) -> usize {
        self.starts().take_while(|start| *start < byte).count()
    }

    /// Where the word before the character `at` begins, past the spaces between
    pub(crate) fn word_before(&self, at: usize) -> usize {
        let before = self.0.get(..self.byte_at(at)).unwrap_or_default();
        let word = words_of(before).next_back();
        word.map_or(0, |(start, _)| self.up_to(start))
    }

    /// Where the word after the character `at` ends, past the spaces between
    pub(crate) fn word_after(&self, at: usize) -> usize {
        let from = self.byte_at(at);
        let after = self.0.get(from..).unwrap_or_default();
        let word = words_of(after).next();
        self.up_to(word.map_or(self.0.len(), |(start, word)| from + start + word.len()))
    }
}

/// The words of `text`, each with where it begins. A mark such as a comma is one too, and
/// spaces are none
fn words_of(text: &str) -> impl DoubleEndedIterator<Item = (usize, &str)> {
    work(text);
    text.split_word_bound_indices()
        .filter(|(_, word)| !word.trim_start().is_empty())
}

/// How many characters `text` has
pub(crate) fn count_of(text: &str) -> usize {
    Characters::of(text).count()
}

#[cfg(not(test))]
fn work(_: &str) {}

#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `text` is gone through once more
#[cfg(test)]
fn work(text: &str) {
    WORK.set(WORK.get() + text.len());
}

/// How many bytes were gone through in `does`
#[cfg(test)]
pub(crate) fn work_of(does: impl FnOnce()) -> usize {
    let before = WORK.get();
    does();
    WORK.get() - before
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::widget::text_input::Value;

    // The field moves the caret by its own count, and the box edits by this one.
    #[test]
    fn a_place_is_the_one_that_the_field_counts() {
        for text in [
            "",
            "elm",
            "e\u{301}lm",
            "日本 a",
            "a\r\nb",
            "x\u{301}",
            " pine,  élm 👩\u{200d}🌾 willow ",
            "🇳🇴🇸🇪 👍🏽",
        ] {
            let characters = Characters::of(text);
            let counted = Value::new(text);
            assert_eq!(characters.count(), counted.len(), "{text:?}");
            for at in 0..=counted.len() + 1 {
                let byte = characters.byte_at(at);
                assert_eq!(byte, counted.byte_index_at_grapheme(at), "{text:?} {at}");
                assert_eq!(characters.up_to(byte), at.min(counted.len()), "{text:?}");
            }
            for at in 0..=counted.len() {
                let words = (characters.word_before(at), characters.word_after(at));
                let field = (
                    counted.previous_start_of_word(at),
                    counted.next_end_of_word(at),
                );
                assert_eq!(words, field, "{text:?} {at}");
            }
        }
        assert_eq!(Characters::of("e\u{301}l").up_to(1), 1, "with its mark");
    }
}
