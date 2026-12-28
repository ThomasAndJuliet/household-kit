// SPDX-License-Identifier: GPL-3.0-only

//! A text label with an optional description under it: a setting row's
//! label. One leaf to the engine.

use super::{Leaf, TextStyle, Value, Width};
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
/// Its value is its two texts and whether it is one line. It has one form.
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
}

impl<'a> Label<'a> {
    /// A label that reads `text`.
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            description: None,
            one_line: false,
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
}

impl<'a, Message: 'a> Leaf<'a, Message> for Label<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let one_line = self.one_line;
        let line = move |text: widget::Text<'a, cosmic::Theme, cosmic::Renderer>| {
            if one_line {
                text.wrapping(Wrapping::None)
                    .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
            } else {
                text
            }
        };
        let text = line(TextStyle::Interface.text(self.text.clone()));
        let shown: Element<'a, Message> = match &self.description {
            None => text.into(),
            Some(description) => widget::column::with_capacity(2)
                .push(text)
                .push(line(TextStyle::Caption.text(description.clone())))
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
        let lines = Element::new(OneLine {
            content: shown,
            text: self.text.clone(),
            description: self.description.clone(),
            is_cut: is_cut.clone(),
        });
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

/// How much wider than its room a line must be to count as cut: less is
/// the arithmetic of the layout, and the text widget draws the line whole.
const CUT_BY: f32 = 0.01;

/// A one-line label's lines, which say while they are laid out whether
/// they are cut: whether the widest of them, whole, is wider than the
/// room they are given. Nothing else of the content is changed.
///
/// A text widget does not say that it was cut, so this asks the width of
/// each line whole (`TextStyle::width_of`, which is kept once measured)
/// and compares it with the width the layout allows. The flag is read by
/// the label's tip, which shows only while it is set.
struct OneLine<'a, Message> {
    content: Element<'a, Message>,
    text: Cow<'a, str>,
    description: Option<Cow<'a, str>>,
    is_cut: Rc<Cell<bool>>,
}

impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for OneLine<'a, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, operate, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let description = self
            .description
            .as_deref()
            .map_or(0.0, |description| TextStyle::Caption.width_of(description));
        let whole = TextStyle::Interface.width_of(&self.text).max(description);
        self.is_cut.set(whole > limits.max().width + CUT_BY);
        crate::forward::InChild::layout_in(
            self.content.as_widget_mut(),
            &mut tree.children,
            renderer,
            limits,
        )
    }
}
