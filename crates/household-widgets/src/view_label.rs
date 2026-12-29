// SPDX-License-Identifier: GPL-3.0-only

//! A text label with an optional description under it: a setting row's
//! label. One leaf to the engine.

use super::marks::marked;
use super::{Leaf, SearchWords, TextStyle, Unmeasured, Value, Width};
use crate::layout::Level;
use crate::spacing::SPACE_XXXS;
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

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
/// **While it is cut it says the whole of itself**: the pointer resting
/// on it shows its text, and its description under that, on the window's
/// information card, as a part's tip is shown
/// ([`IntoPart::tooltip`](super::IntoPart::tooltip)). The tip is the
/// label's own and inside it: it takes no room, and a label that is whole
/// has none, so the pointer on it is on whatever else is under it. A
/// label that wraps is never cut.
///
/// Its value is its two texts and whether it is one line. The words marked in
/// it ([`marking`](Self::marking)) are no part of that, as they change no size.
/// It has one form.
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

impl<'a, Message: 'a> Leaf<'a, Message> for Label<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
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
        let shown: Element<'a, Message> = match &self.description {
            None => text,
            Some(description) => widget::column::with_capacity(2)
                .push(text)
                .push(line(TextStyle::Caption, description))
                // The two lines belong together: the smallest step.
                .spacing(SPACE_XXXS)
                .into(),
        };
        if !one_line {
            return shown;
        }
        // On one line it may be cut, and while it is, it says the whole
        // of itself. `OneLine` finds out at each layout; the tip asks
        // each time it would show.
        let is_cut = Rc::new(Cell::new(false));
        let whole = match &self.description {
            None => self.text.to_string(),
            Some(description) => format!("{}\n{description}", self.text),
        };
        let lines = [(TextStyle::Interface, self.text.clone())]
            .into_iter()
            .chain((self.description.clone()).map(|description| (TextStyle::Caption, description)))
            .collect();
        let lines = OneLine::new(shown, lines, is_cut.clone()).into();
        crate::hover_card::tip(lines, Some(&whole), Some(Rc::new(move || is_cut.get())))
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

/// Texts that are kept on one line each, under one another (a one-line
/// label's, a navigation entry's words), which say while they are laid out
/// whether they are cut: whether the widest of them, whole, is wider than the
/// room they are given. Nothing else of the content is changed.
///
/// A text widget does not say that it was cut, so this asks the width of
/// each line whole (`TextStyle::width_of`, which is kept once measured)
/// and compares it with the width the layout allows. The flag is read by
/// the tip round it, which shows the texts whole only while it is set.
pub(super) struct OneLine<'a, Message> {
    content: Element<'a, Message>,
    lines: Vec<(TextStyle, Cow<'a, str>)>,
    is_cut: Rc<Cell<bool>>,
}

impl<'a, Message: 'a> OneLine<'a, Message> {
    /// `content`, which draws `lines`, each in its style, and sets `is_cut`.
    pub(super) fn new(
        content: Element<'a, Message>,
        lines: Vec<(TextStyle, Cow<'a, str>)>,
        is_cut: Rc<Cell<bool>>,
    ) -> Self {
        Self {
            content,
            lines,
            is_cut,
        }
    }
}

impl<'a, Message: 'a> From<OneLine<'a, Message>> for Element<'a, Message> {
    fn from(lines: OneLine<'a, Message>) -> Self {
        Element::new(lines)
    }
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for OneLine<'a, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, operate, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let whole = (self.lines.iter())
            .map(|(style, text)| style.width_of(text))
            .fold(0.0, f32::max);
        self.is_cut.set(whole > limits.max().width + CUT_BY);
        crate::forward::InChild::layout_in(
            self.content.as_widget_mut(),
            &mut tree.children,
            renderer,
            limits,
        )
    }
}
