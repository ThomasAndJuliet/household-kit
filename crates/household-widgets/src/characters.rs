// SPDX-License-Identifier: GPL-3.0-only

//! The characters of a text as a person counts them: a letter with its marks is one. A caret
//! stands between two of them, so a place in a box is a number of characters.

use cosmic::iced::widget::text_input::Value;

/// The characters of a text. **Each question goes through the text once**, however long it
/// is: a log can be pasted into a name by mistake.
///
/// The toolkit counts them, on a text of the same shape: its copy of a secret is not wiped,
/// and which letter of ASCII a letter is does not matter to the count. The letters that are
/// not ASCII do, and are in that copy. Where there are none, each byte is a character and
/// there is nothing to count.
pub(crate) struct Characters<'t> {
    text: &'t str,
    counted: Option<Value>,
}

impl<'t> Characters<'t> {
    pub(crate) fn of(text: &'t str) -> Self {
        work(text);
        // A new line in the way of Windows is one character of two bytes
        let is_plain = text.is_ascii() && !text.contains('\r');
        let counted = (!is_plain).then(|| {
            let alike: String = (text.chars())
                .map(|c| if c.is_ascii_graphic() { 'x' } else { c })
                .collect();
            Value::new(&alike)
        });
        Self { text, counted }
    }

    pub(crate) fn count(&self) -> usize {
        self.counted.as_ref().map_or(self.text.len(), Value::len)
    }

    /// Where the character `at` begins, or the end of the text
    pub(crate) fn byte_at(&self, at: usize) -> usize {
        work(self.text);
        match &self.counted {
            Some(counted) => counted.byte_index_at_grapheme(at),
            None => at.min(self.text.len()),
        }
    }

    /// How many characters there are up to `byte`. A mark that joins the letter before it is
    /// one character with that
    pub(crate) fn up_to(&self, byte: usize) -> usize {
        work(self.text);
        match &self.counted {
            Some(counted) => counted.grapheme_index_at_byte(byte),
            None => byte.min(self.text.len()),
        }
    }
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

    // By the bytes alone it is what the toolkit counts.
    #[test]
    fn a_place_is_a_number_of_characters() {
        for text in ["", "elm", "e\u{301}lm", "日本 a", "a\r\nb", "x\u{301}"] {
            let characters = Characters::of(text);
            let counted = Value::new(text);
            assert_eq!(characters.count(), counted.len(), "{text:?}");
            for at in 0..=counted.len() + 1 {
                let byte = characters.byte_at(at);
                assert_eq!(byte, counted.byte_index_at_grapheme(at), "{text:?} {at}");
                assert_eq!(characters.up_to(byte), at.min(counted.len()), "{text:?}");
            }
        }
        assert_eq!(Characters::of("e\u{301}l").up_to(1), 1, "with its mark");
    }
}
