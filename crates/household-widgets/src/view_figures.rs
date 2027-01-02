// SPDX-License-Identifier: GPL-3.0-only

//! Reusable row and heading figures ([`Figures`], [`Tally`]) and meaning lines
//! ([`Outcome`], shared with [`Notice`](super::Notice)).
//!
//! These live in their own module so [`ListRow`](super::ListRow),
//! `GroupHeading`, `ConversationRow` and `RequestCard` can each use them
//! without pulling in the rest of the list row.

use super::label::TextTone;
use super::{
    Extent, Icon, IntoPart, Leaf, Level, Meaning, Mistake, Part, TextStyle, TipText, Value, Width,
};
use crate::forward::untold;
use crate::meaning;
use crate::reading::read;
use crate::spacing::{SPACE_XXS, SPACE_XXXS};
use crate::surface::Ground;
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};
use std::borrow::Cow;

/// One leaf for a [`Meaning`]'s icon beside its words, in any [`TextStyle`]:
/// shared by [`Notice`](super::Notice) (`Interface` / `InterfaceEmphasised`,
/// wrapping) and [`Outcome`] (`Caption`, single ellipsized line).
#[derive(Clone, Debug, Value)]
pub(crate) struct MeaningLine<'a> {
    meaning: Meaning,
    words: Cow<'a, str>,
    style: TextStyle,
    /// When true, [`meaning::tinted`] derives the text and icon tones on what
    /// the line stands on; when false, the enclosing surface (an emphasised
    /// notice banner or a disabled list row) supplies the colours.
    tinted: bool,
    /// Clamp to one ellipsized line with the full text in the tip when cut.
    one_line: bool,
    /// Suppress this leaf's own tooltip when an enclosing row composes one
    /// unified tip for the whole row.
    suppress_tip: bool,
}

impl<'a> MeaningLine<'a> {
    /// A wrapping meaning line in `style`, as used by [`Notice`](super::Notice).
    pub(crate) fn wrapping(
        meaning: Meaning,
        words: impl Into<Cow<'a, str>>,
        style: TextStyle,
    ) -> Self {
        Self {
            meaning,
            words: words.into(),
            style,
            tinted: false,
            one_line: false,
            suppress_tip: false,
        }
    }

    /// A single-line ellipsized meaning line in `style`, as used by [`Outcome`].
    pub(crate) fn one_line(
        meaning: Meaning,
        words: impl Into<Cow<'a, str>>,
        style: TextStyle,
    ) -> Self {
        Self {
            meaning,
            words: words.into(),
            style,
            tinted: false,
            one_line: true,
            suppress_tip: false,
        }
    }

    /// Tint the icon and words with the meaning's tones on what it stands on.
    pub(crate) fn tinted(mut self) -> Self {
        self.tinted = true;
        self
    }

    /// Omit this leaf's own tooltip so an enclosing row can compose one tip.
    pub(crate) fn no_tip(mut self) -> Self {
        self.suppress_tip = true;
        self
    }

    fn gap_for(style: TextStyle) -> f32 {
        if matches!(style, TextStyle::Caption | TextStyle::CaptionEmphasised) {
            SPACE_XXXS
        } else {
            SPACE_XXS
        }
    }

    fn gap(&self) -> f32 {
        Self::gap_for(self.style)
    }

    fn is_cut_in(&self, form: Level, width: f32) -> bool {
        let icon_width = Icon::meaning(self.meaning, meaning::name(self.meaning))
            .width(self.style.letter_sized(), form);
        let text_room = (width - icon_width - self.gap()).max(0.0);
        self.style.is_cut_in(&self.words, text_room, 1)
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for MeaningLine<'a> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        let sign = Icon::meaning(self.meaning, meaning::name(self.meaning));
        let icon = widget::container(sign.draw(self.style.letter_sized(), form))
            .height(Length::Fixed(self.style.line()))
            .align_y(Alignment::Center);
        let text = self.style.text(self.words.clone());
        let text = if self.one_line {
            text.wrapping(Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        } else {
            text
        };
        let content: Element<'a, Message> = widget::row::with_capacity(2)
            .push(icon)
            .push(untold(read(text, self.words.clone())))
            .spacing(self.gap())
            .into();
        if self.tinted {
            meaning::tinted(self.meaning, Ground::here(), content)
        } else {
            content
        }
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        if self.suppress_tip {
            return None;
        }
        if !self.one_line {
            return said;
        }
        let cut = self.is_cut_in(form, width);
        Some(TipText::lines([
            cut.then_some(&*self.words),
            said.as_ref().and_then(TipText::words),
        ]))
    }

    fn width(&self) -> Width {
        if self.one_line {
            Width::Fixed
        } else {
            Width::wrapping_text()
        }
    }
}

/// A row detail with a [`Meaning`] (success, warning or failure): the theme's
/// icon for that meaning beside its caption words in the meaning's tones.
///
/// Meaning is never told by colour alone; its assistive-technology words name
/// the meaning first.
///
/// ```
/// use household_widgets::view::Outcome;
///
/// let ok = Outcome::success("Reading notes.txt");
/// let warn = Outcome::warning("Missing two colours");
/// let err = Outcome::failure("Connection timed out");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome<'a> {
    meaning: Meaning,
    words: Cow<'a, str>,
}

impl<'a> Outcome<'a> {
    /// A success detail with `words`.
    pub fn success(words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            meaning: Meaning::Success,
            words: words.into(),
        }
    }

    /// A warning detail with `words`.
    pub fn warning(words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            meaning: Meaning::Warning,
            words: words.into(),
        }
    }

    /// A failure detail with `words`.
    pub fn failure(words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            meaning: Meaning::Failure,
            words: words.into(),
        }
    }

    /// Words for assistive technology, naming the meaning first.
    pub(crate) fn a11y_words(&self) -> String {
        format!("{}: {}", meaning::name(self.meaning), self.words)
    }

    /// Whether the words have nothing in them (reported as
    /// [`Mistake::StatusWithNoWords`]).
    pub(crate) fn is_blank(&self) -> bool {
        self.words.trim().is_empty()
    }

    /// The outcome's words.
    pub(crate) fn words(&self) -> &str {
        &self.words
    }

    /// Text style for this outcome: semibold caption for failures, regular
    /// caption for success and warning.
    pub(crate) fn style(&self) -> TextStyle {
        match self.meaning {
            Meaning::Failure => TextStyle::CaptionEmphasised,
            Meaning::Success | Meaning::Warning => TextStyle::Caption,
        }
    }

    /// Whether this one-line outcome is cut inside `width` at `form`.
    pub(crate) fn is_cut_in(&self, form: Level, width: f32) -> bool {
        let style = self.style();
        let icon_width = Icon::meaning(self.meaning, meaning::name(self.meaning))
            .width(style.letter_sized(), form);
        let text_room = (width - icon_width - MeaningLine::gap_for(style)).max(0.0);
        style.is_cut_in(&self.words, text_room, 1)
    }

    /// The shared [`MeaningLine`] leaf (semibold for failures, regular for
    /// success and warning), untinted when the enclosing row is disabled so
    /// the row's faded ink applies.
    pub(crate) fn into_leaf(self, disabled: bool) -> MeaningLine<'a> {
        let style = self.style();
        let leaf = MeaningLine::one_line(self.meaning, self.words, style);
        if disabled { leaf } else { leaf.tinted() }
    }
}

/// One or two short right-aligned figures at the end of a row (for example,
/// duration above token count on an agent row).
///
/// In the narrow stage of a [`ListRow`](super::ListRow) only the upper figure
/// is shown and the lower figure moves into the row's tooltip. Call
/// [`running`](Self::running) to tint the upper figure with the theme's accent
/// while work is under way.
///
/// ```
/// use household_widgets::view::Figures;
///
/// let agent = Figures::new("1 min 35").under("48.2k").running(true);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figures<'a> {
    upper: Cow<'a, str>,
    lower: Option<Cow<'a, str>>,
    running: bool,
}

impl<'a> Figures<'a> {
    /// A single figure, or the upper of two when followed by [`under`](Self::under).
    pub fn new(upper: impl Into<Cow<'a, str>>) -> Self {
        Self {
            upper: upper.into(),
            lower: None,
            running: false,
        }
    }

    /// A second figure stacked beneath the first in wide rooms and moved to
    /// the row's tooltip in narrow rooms.
    pub fn under(mut self, lower: impl Into<Cow<'a, str>>) -> Self {
        let lower = lower.into();
        self.lower = (!lower.is_empty()).then_some(lower);
        self
    }

    /// Whether the upper figure represents work currently running (tinted with
    /// the theme's accent colour).
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// The lower figure, if any (put into the row's tooltip when dropped in
    /// the narrow stage).
    pub(crate) fn lower_words(&self) -> Option<&str> {
        self.lower.as_deref()
    }

    /// Words for assistive technology.
    pub(crate) fn a11y_words(&self) -> String {
        match &self.lower {
            Some(lower) => format!("{}, {lower}", self.upper),
            None => self.upper.to_string(),
        }
    }

    /// Renders as one line (`single_line = true`) or stacked two lines.
    pub(crate) fn into_part<Message: 'a>(
        self,
        single_line: bool,
        disabled: bool,
    ) -> Part<'a, Message> {
        FiguresLeaf {
            upper: self.upper,
            lower: if single_line { None } else { self.lower },
            running: self.running,
            disabled,
        }
        .into()
    }
}

#[derive(Clone, Debug, Value)]
struct FiguresLeaf<'a> {
    upper: Cow<'a, str>,
    lower: Option<Cow<'a, str>>,
    running: bool,
    disabled: bool,
}

impl<'a, Message: 'a> Leaf<'a, Message> for FiguresLeaf<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let upper_tone = if self.disabled {
            TextTone::Inherit
        } else if self.running {
            TextTone::Accent
        } else {
            TextTone::Muted
        };
        let upper_text = TextStyle::Caption
            .text(self.upper.clone())
            .wrapping(Wrapping::None)
            .class(upper_tone.class());
        let upper: Element<'a, Message> = untold(read(upper_text, self.upper.clone()));
        match &self.lower {
            None => upper,
            Some(lower) => {
                let lower_tone = if self.disabled {
                    TextTone::Inherit
                } else {
                    TextTone::Muted
                };
                let lower_text = TextStyle::Caption
                    .text(lower.clone())
                    .wrapping(Wrapping::None)
                    .class(lower_tone.class());
                widget::column::with_capacity(2)
                    .push(upper)
                    .push(untold(read(lower_text, lower.clone())))
                    .align_x(Alignment::End)
                    .into()
            }
        }
    }

    fn width(&self) -> Width {
        Width::Fixed
    }
}

/// A count with an optional failure count in the failure tone.
///
/// At the end of a small disclosure row (`ListRow::expands`) the failures come
/// first, `"1 failed  8"`, so that the counts of several rows stand under one
/// another. Beside a group heading the count follows the words it belongs to,
/// `"8  1 failed"`.
///
/// ```
/// use household_widgets::view::Tally;
///
/// let finished = Tally::new(8).failed(1);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tally {
    count: usize,
    failed: usize,
}

impl Tally {
    /// A count of `count` items with no failures.
    pub fn new(count: usize) -> Self {
        Self { count, failed: 0 }
    }

    /// With `failed` of those items having failed (shown in the failure tone
    /// when non-zero).
    pub fn failed(mut self, failed: usize) -> Self {
        self.failed = failed;
        self
    }

    /// Words for assistive technology.
    pub(crate) fn a11y_words(self) -> String {
        if self.failed > 0 {
            format!("{}, {} failed", self.count, self.failed)
        } else {
            self.count.to_string()
        }
    }

    /// Renders as a single fixed-width part.
    pub(crate) fn into_part<'a, Message: 'a>(self, disabled: bool) -> Part<'a, Message> {
        TallyLeaf {
            tally: self,
            look: if disabled {
                TallyLook::Disabled
            } else {
                TallyLook::Caption
            },
        }
        .into()
    }

    /// The count beside a full-size heading uses the weight of the words.
    pub(super) fn beside_heading<'a, Message: 'a>(self) -> Part<'a, Message> {
        TallyLeaf {
            tally: self,
            look: TallyLook::Heading,
        }
        .into()
    }
}

#[derive(Clone, Copy, Debug, Hash)]
enum TallyLook {
    Caption,
    Heading,
    Disabled,
}

#[derive(Clone, Copy, Debug, Value)]
struct TallyLeaf {
    tally: Tally,
    look: TallyLook,
}

impl<'a, Message: 'a> Leaf<'a, Message> for TallyLeaf {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let (style, count_tone) = match self.look {
            TallyLook::Caption => (TextStyle::Caption, TextTone::Muted),
            TallyLook::Heading => (TextStyle::InterfaceEmphasised, TextTone::Inherit),
            TallyLook::Disabled => (TextStyle::Caption, TextTone::Inherit),
        };
        let count = self.tally.count.to_string();
        let count_text = style
            .text(count.clone())
            .wrapping(Wrapping::None)
            .class(count_tone.class());
        let count: Element<'a, Message> = untold(read(count_text, count));
        if self.tally.failed == 0 {
            return count;
        }
        let failed = format!("{} failed", self.tally.failed);
        let failed_text = untold(read(
            style.text(failed.clone()).wrapping(Wrapping::None),
            failed,
        ));
        let failed = if matches!(self.look, TallyLook::Disabled) {
            failed_text
        } else {
            meaning::tinted(Meaning::Failure, Ground::here(), failed_text)
        };
        let in_order = match self.look {
            TallyLook::Heading => [count, failed],
            TallyLook::Caption | TallyLook::Disabled => [failed, count],
        };
        widget::row::with_children(in_order)
            .spacing(SPACE_XXS)
            .align_y(Alignment::Center)
            .into()
    }

    fn width(&self) -> Width {
        Width::Fixed
    }
}

/// Allows an [`Outcome`] leaf to shrink down to one character and ellipsize
/// when placed inside a narrow row. Suppresses its own tooltip so the row
/// composes one unified tip, and reports [`Mistake::StatusWithNoWords`] if
/// its words are blank.
pub(crate) fn outcome_part<'a, Message: 'a>(
    outcome: Outcome<'a>,
    disabled: bool,
    shrinks: bool,
) -> Part<'a, Message> {
    let mistake = outcome.is_blank().then_some(Mistake::StatusWithNoWords);
    let part: Part<'a, Message> = outcome.into_leaf(disabled).no_tip().into();
    let part = part.mistaken(mistake);
    if shrinks {
        part.shrinks_to(Extent::characters(1)).grows()
    } else {
        part
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;
    use crate::view::check;

    // MeaningLine, FiguresLeaf and TallyLeaf all pass view::check so their
    // measurements are pure functions of their values.
    #[test]
    fn figures_tally_and_meaning_line_pass_leaf_check() {
        let renderer = renderer();
        let notice_body = MeaningLine::wrapping(
            Meaning::Warning,
            "Missing two colours",
            TextStyle::Interface,
        )
        .tinted();
        assert_eq!(check::<(), _>(&notice_body, &renderer), []);

        let outcome = Outcome::failure("Reading notes.txt").into_leaf(false);
        assert_eq!(check::<(), _>(&outcome, &renderer), []);
        assert_eq!(
            Outcome::failure("Reading notes.txt").a11y_words(),
            "Failed: Reading notes.txt"
        );

        let figures = FiguresLeaf {
            upper: Cow::Borrowed("1 min 35"),
            lower: Some(Cow::Borrowed("48.2k")),
            running: true,
            disabled: false,
        };
        assert_eq!(check::<(), _>(&figures, &renderer), []);
        assert_eq!(
            Figures::new("1 min 35").under("48.2k").a11y_words(),
            "1 min 35, 48.2k"
        );

        let tally = TallyLeaf {
            tally: Tally::new(8).failed(1),
            look: TallyLook::Caption,
        };
        assert_eq!(check::<(), _>(&tally, &renderer), []);
        assert_eq!(Tally::new(8).failed(1).a11y_words(), "8, 1 failed");
        assert_eq!(Tally::new(4).a11y_words(), "4");
    }

    // One-line Outcome reports its full words in the tip only when cut, and
    // failure outcomes use semibold caption while success/warning use regular.
    #[test]
    fn outcome_tip_says_words_only_when_cut() {
        let ok = Outcome::success("Reading src/sidebar.rs");
        let err = Outcome::failure("Connection timed out");
        assert_eq!(ok.style(), TextStyle::Caption);
        assert_eq!(err.style(), TextStyle::CaptionEmphasised);
        let leaf = ok.into_leaf(false);
        assert_eq!(
            Leaf::<()>::tip(&leaf, Level::Preferred, 400.0, None),
            Some(TipText::from(None::<&str>))
        );
        assert_eq!(
            Leaf::<()>::tip(&leaf, Level::Preferred, 60.0, None),
            Some(TipText::from("Reading src/sidebar.rs"))
        );
    }
}
