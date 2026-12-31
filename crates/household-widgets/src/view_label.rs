// SPDX-License-Identifier: GPL-3.0-only

//! A text label with an optional description under it: a setting row's
//! label. One leaf to the engine.

use super::marks::marked;
use super::{
    Beside, Icon, Leaf, Mistake, SearchWords, TextStyle, TipText, Unmeasured, Value, Width,
};
use crate::layout::Level;
use crate::spacing::{SPACE_XXS, SPACE_XXXS};
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};
use std::borrow::Cow;

/// A label: a text in the Interface style, and under it, when there is
/// one, a description in the Caption style ([`TextStyle`]).
///
/// **It wraps, shrinks to the label floor and grows**
/// ([`Width::wrapping_text`]): beside other parts it takes the room that
/// is left, and where there is too little it is squeezed, no further than
/// [`measures::LABEL`](super::measures::LABEL) and no further than its own
/// width (a floor is never more than what the part prefers, so a label
/// that reads "To" is never squeezed), and its text wraps.
///
/// **A text that must stay on one line says so**, with
/// [`one_line`](Self::one_line): it is fixed at its own width, and where
/// its holder gives it less it is cut and ends in an ellipsis.
///
/// **While it is cut its tip says the whole of it**: its text, its description
/// under that, and then what the view says of it
/// ([`IntoPart::tooltip`](super::IntoPart::tooltip)). A label that is whole
/// has no words of its own to say, so the pointer on it is on whatever else is
/// under it. A label that wraps is never cut.
///
/// **It may have an icon** ([`icon`](Self::icon)), which stands before the first
/// line. What the icon says is the first line of the tip. A count that it marks
/// is cut into it at a lower level ([`Icon`]).
///
/// Its value is its two texts, its icon and whether it is one line. The words
/// marked in it ([`marking`](Self::marking)) are no part of that, as they change
/// no size.
///
/// ```
/// use household_widgets::view::{IntoPart, Extent, Label, Part};
///
/// fn title<'a, Message: 'a>(title: &'a str, description: &'a str) -> Part<'a, Message> {
///     Label::new(title).description(description).into()
/// }
///
/// // A file's name: one line, cut where there is less room than it needs,
/// // down to twelve characters.
/// fn file_name<'a, Message: 'a>(name: &'a str) -> Part<'a, Message> {
///     Label::new(name).one_line().shrinks_to(Extent::characters(12))
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Label<'a> {
    text: Cow<'a, str>,
    description: Option<Cow<'a, str>>,
    icon: Option<Icon>,
    one_line: bool,
    keeps_its_end: bool,
    words: Unmeasured<SearchWords>,
}

impl<'a> Label<'a> {
    /// A label that reads `text`.
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            description: None,
            icon: None,
            one_line: false,
            keeps_its_end: false,
            words: Unmeasured::default(),
        }
    }

    /// With `description` under the text. An empty description is none: it
    /// takes no line and no gap.
    pub fn description(mut self, description: impl Into<Cow<'a, str>>) -> Self {
        let description = description.into();
        self.description = (!description.is_empty()).then_some(description);
        self
    }

    /// With `icon` before the text, letter-sized. An icon that only shows what
    /// the text says is a silent one.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Kept on one line: fixed at its own width, and cut with an ellipsis
    /// where its holder gives it less. A description is one line with it.
    pub fn one_line(mut self) -> Self {
        self.one_line = true;
        self
    }

    /// On one line, as [`one_line`](Self::one_line) has it, and cut at its
    /// start where it is cut: for what is told apart by its end, as paths are.
    pub fn keeps_its_end(mut self) -> Self {
        self.keeps_its_end = true;
        self.one_line()
    }

    /// With `words` marked in its text and its description: the words of the
    /// search that found it. A mark is behind the text and changes nothing of
    /// its size or its lines. No words mark nothing.
    pub fn marking(mut self, words: &SearchWords) -> Self {
        self.words = Unmeasured(words.clone());
        self
    }
}

/// The style that a label's icon stands beside
const ICON_BESIDE: TextStyle = TextStyle::Interface;

impl<'a, Message: 'a> Leaf<'a, Message> for Label<'a> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        let one_line = self.one_line;
        let at = EllipsizeHeightLimit::Lines(1);
        let cut = if self.keeps_its_end {
            Ellipsize::Start(at)
        } else {
            Ellipsize::End(at)
        };
        let line = |style: TextStyle, content: &Cow<'a, str>| {
            let text = style.text(content.clone());
            let text = if one_line {
                text.wrapping(Wrapping::None).ellipsize(cut)
            } else {
                text
            };
            marked(text, content, &self.words.0)
        };
        let text = line(TextStyle::Interface, &self.text);
        let texts = match &self.description {
            None => text,
            Some(description) => widget::column::with_capacity(2)
                .push(text)
                .push(line(TextStyle::Caption, description))
                // The two lines belong together: the smallest step.
                .spacing(SPACE_XXXS)
                .into(),
        };
        let Some(icon) = &self.icon else {
            return texts;
        };
        // In the middle of the first line, whatever comes under that
        let icon = icon.draw_and_say(ICON_BESIDE.letter_sized(), form);
        let icon = widget::container(icon)
            .height(Length::Fixed(ICON_BESIDE.line()))
            .align_y(Alignment::Center);
        widget::row::with_capacity(2)
            .push(icon)
            .push(texts)
            .spacing(SPACE_XXS)
            .into()
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let icon = self.icon.as_ref();
        icon.and_then(Icon::mistake).into_iter().collect()
    }

    fn forms(&self) -> &'static [Level] {
        self.icon.as_ref().map_or(&[Level::Preferred], Icon::forms)
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        if !self.one_line && self.icon.is_none() {
            return said;
        }
        let icon = self.icon.as_ref();
        let before = icon.map_or(0.0, |icon| {
            icon.width(ICON_BESIDE.letter_sized(), form) + SPACE_XXS
        });
        let description = self.description.as_deref();
        let needs = TextStyle::Interface
            .width_of(&self.text)
            .max(description.map_or(0.0, |words| TextStyle::Caption.width_of(words)));
        // A label that wraps is never cut
        let whole = self.one_line && is_cut(before + needs, width);
        Some(TipText::lines([
            icon.and_then(Icon::says).as_deref(),
            whole.then_some(&*self.text),
            description.filter(|_| whole),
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

/// One text in a style, which wraps, shrinks and grows as a [`Label`] does
/// ([`Width::wrapping_text`]): a section's heading, a page's title. It is the
/// kit's own, for a component that has such a text; an application writes the
/// component.
#[derive(Clone, Debug, Value)]
pub(crate) struct Text<'a> {
    style: TextStyle,
    text: Cow<'a, str>,
    words: Unmeasured<SearchWords>,
}

impl<'a> Text<'a> {
    /// `text` in `style`.
    pub(crate) fn new(style: TextStyle, text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            style,
            text: text.into(),
            words: Unmeasured::default(),
        }
    }

    /// With `words` marked in it ([`Label::marking`]).
    pub(crate) fn marking(mut self, words: &SearchWords) -> Self {
        self.words = Unmeasured(words.clone());
        self
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for Text<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let text = self.style.text(self.text.clone());
        marked(text, &self.text, &self.words.0)
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// How much wider than its room a line must be to count as cut: less is
/// the arithmetic of the layout, and the text widget draws the line whole.
const CUT_BY: f32 = 0.01;

/// Whether a line that `needs` this width is cut in a box `width` wide. A text
/// widget does not say that it was cut, so a one-line text's component works it
/// out from the width of the line whole (`TextStyle::width_of`).
pub(super) fn is_cut(needs: f32, width: f32) -> bool {
    needs > width + CUT_BY
}
