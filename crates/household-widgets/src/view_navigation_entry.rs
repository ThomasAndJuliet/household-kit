// SPDX-License-Identifier: GPL-3.0-only

//! An entry of a navigation as a part of a view: the kit's own navigation
//! button (`crate::navigation_style`) with its words and its icon. One leaf
//! to the engine.

use super::label::is_cut;
use super::{
    Beside, Icon, Leaf, Mistake, On, Reason, TextStyle, TipText, Value, Width, measures, unnamed,
};
use crate::layout::Level;
use crate::navigation_style::{NavigationButton, Prominence};
use crate::spacing::{SPACE_XS, SPACE_XXS, control_height, toggle_height};
use crate::surface::Corners;
use cosmic::Element;
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::widget;
use std::borrow::Cow;

/// An entry of a navigation: it goes to a fixed place of the page, a section
/// of the Settings. It is not a choice (which filters a list) and not an
/// action: it has a look of its own, the kit's `navigation_style`, with no
/// fill at rest, and a light wash while the place it goes to is the current
/// one.
///
/// **It has two shapes.** Made with [`new`](Self::new) it is an entry of a
/// list, one under another: a control high, and as wide as the list gives
/// it. Told [`in_a_row`](Self::in_a_row) it is an entry of a row that wraps or
/// scrolls: a toggle high, and as wide as its words. They differ in nothing
/// else.
///
/// **Being current changes no box.** The words are semibold whether the
/// entry is current or not, so nothing moves as the reader goes from one
/// place to the next.
///
/// **An entry that cannot be pressed says why.** Told
/// [`disabled`](Self::disabled) it is faded, sends nothing, and gives the
/// reason in its tip.
///
/// Its words are on one line. Where a list is narrower than an entry's words
/// they end in an ellipsis, and the entry's tip says them whole, as a
/// [`Label`](super::Label) of one line does, before what its icon says, what the
/// view says of it and the reason. A count that the icon marks is cut into the
/// icon where a view has a stage for less room ([`Icon`]).
///
/// ```
/// use household_widgets::view::{Kind, NavigationEntry, Part, column, wrap};
///
/// #[derive(Clone)]
/// enum Message {
///     Read(&'static str),
/// }
///
/// fn entries(current: &str) -> [NavigationEntry<'static, Message>; 3] {
///     [
///         NavigationEntry::new("Tides", Message::Read("tides")).current(current == "tides"),
///         NavigationEntry::new("Harbour", Message::Read("harbour")).current(current == "harbour"),
///         NavigationEntry::new("Willow", Message::Read("willow")).disabled("Nothing here is changed"),
///     ]
/// }
///
/// fn beside<'a>(current: &str) -> Part<'a, Message> {
///     column(Kind::RowList, entries(current).map(Part::from))
/// }
///
/// fn above<'a>(current: &str) -> Part<'a, Message> {
///     wrap(Kind::RowList, entries(current).map(|entry| entry.in_a_row().into()))
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct NavigationEntry<'a, Message> {
    words: Cow<'a, str>,
    icon: Option<Icon>,
    current: bool,
    press: On<Message>,
    /// Why it cannot be pressed, where it cannot.
    reason: Reason,
    in_a_row: bool,
}

impl<'a, Message> NavigationEntry<'a, Message> {
    /// An entry that reads `words` and sends `message` when it is pressed.
    pub fn new(words: impl Into<Cow<'a, str>>, message: Message) -> Self {
        Self {
            words: words.into(),
            icon: None,
            current: false,
            press: On::message(message),
            reason: Reason::default(),
            in_a_row: false,
        }
    }

    /// It cannot be pressed now, for `reason`, as an
    /// [`ActionButton`](super::ActionButton)
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// With `icon` before the words, letter-sized. The words say where the entry
    /// goes, so the icon is a silent one unless it says more than that.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether the place it goes to is the one being read.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// In the shape of a row that wraps or scrolls: a toggle high, and as
    /// wide as its words.
    pub fn in_a_row(mut self) -> Self {
        self.in_a_row = true;
        self
    }
}

/// The style of the words, current or not.
const STYLE: TextStyle = TextStyle::InterfaceEmphasised;

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for NavigationEntry<'a, Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, form: Level, beside: &Beside) -> Element<'a, Message> {
        let words = STYLE
            .text(self.words.clone())
            .wrapping(Wrapping::None)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        // The button gives it the colour of the words.
        let icon = self.icon.as_ref();
        let name = icon.map_or_else(|| self.words.to_string(), |icon| icon.names(&self.words));
        let icon = icon.map(|icon| icon.draw(STYLE.letter_sized(), form));
        let content = widget::row::with_capacity(2)
            .push_maybe(icon)
            .push(words)
            .spacing(SPACE_XXS)
            .align_y(Alignment::Center);
        let (width, height) = if self.in_a_row {
            (Length::Shrink, toggle_height())
        } else {
            (Length::Fill, control_height())
        };
        let entry = NavigationButton::new(content, Prominence::NonProminent, self.current)
            .padding([0.0, SPACE_XS])
            .width(width)
            .height(height)
            .on_press_maybe(self.press.get().filter(|_| !self.reason.disables()))
            .name(name);
        match beside.unsaid(self.reason.words()) {
            Some(reason) => entry.reason(reason),
            None => entry,
        }
        .into()
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        let icon = self.icon.as_ref();
        let icon = icon.map_or(0.0, |icon| {
            icon.width(STYLE.letter_sized(), form) + SPACE_XXS
        });
        let needs = SPACE_XS + icon + STYLE.width_of(&self.words) + SPACE_XS;
        Some(TipText::lines([
            is_cut(needs, width).then_some(&*self.words),
            self.icon.as_ref().and_then(Icon::says).as_deref(),
            said.as_ref().and_then(TipText::words),
            self.reason.words(),
        ]))
    }

    fn corners(&self) -> Option<Corners> {
        Some(crate::navigation_style::CORNERS)
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(Some(&self.words));
        mistakes.extend(self.reason.mistake());
        mistakes.extend(self.icon.as_ref().and_then(Icon::mistake));
        mistakes
    }

    fn forms(&self) -> &'static [Level] {
        self.icon.as_ref().map_or(&[Level::Preferred], Icon::forms)
    }

    fn width(&self) -> Width {
        if self.in_a_row {
            Width::Fixed
        } else {
            // Its words are one line and may be cut, no further than a
            // label is squeezed.
            Width::shrinks_to(measures::LABEL).and_grows()
        }
    }
}
