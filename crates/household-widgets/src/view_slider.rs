// SPDX-License-Identifier: GPL-3.0-only

//! The slider as a part of a view: the kit's own (`crate::slider`), with the
//! value it has in words beside it.

use super::{IntoPart, Leaf, Part, TextStyle, TipText, Unmeasured, Value, Width, measures, row};
use crate::layout::Level;
use crate::slider::{self, OnValue, Steps};
use crate::spacing::Kind;
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Alignment, Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, theme, widget};
use std::ops::RangeInclusive;
use std::rc::Rc;

/// A value between two ends, chosen by moving a thumb along a rail. The value
/// is shown in words at its right, in the room of the widest of all it can have,
/// so that nothing moves while it is dragged.
///
/// `crate::slider` says what the pointer and each key do. In short: a press
/// anywhere on the rail takes hold and goes there, Escape while it is held puts
/// the value back, and with the keyboard's focus the arrows go a step, Page Up
/// and Page Down a tenth of the way, and Home and End to the ends. The wheel is
/// never the slider's: it scrolls the page.
///
/// **Its values are whole numbers**, each a whole number of steps from the
/// range's start. A setting that is a fraction is counted in the smallest part
/// it has, and [`says`](Self::says) puts it in words.
///
/// **It sends a value as it is chosen**, so also while it is dragged. When to
/// write it to a file is the application's to say.
///
/// **In width** the rail prefers a label's floor
/// ([`measures::LABEL`](super::measures::LABEL)), comes down to half of that
/// ([`measures::RAIL`](super::measures::RAIL)) and grows. In a setting's row it
/// has what it prefers beside the label, and the row's width under it.
///
/// ```
/// use household_widgets::view::{Part, Slider};
///
/// #[derive(Clone)]
/// enum Message {
///     Opacity(i32),
/// }
///
/// fn opacity<'a>(percent: i32, is_opaque: bool) -> Part<'a, Message> {
///     Slider::new(0..=100, 1, percent, Message::Opacity)
///         .says(|percent| format!("{percent}%"))
///         .disabled(is_opaque.then_some("The theme is opaque"))
///         .into()
/// }
/// ```
pub struct Slider<'a, Message> {
    steps: Steps,
    value: i32,
    on_value: OnValue<'a, Message>,
    says: Rc<dyn Fn(i32) -> String + 'a>,
    /// Why it cannot be moved now, where it cannot
    reason: TipText,
}

impl<'a, Message> Slider<'a, Message> {
    /// A slider at `value`, whose values are those of `range` that are whole
    /// `step`s from its start. `message` makes the message for a value that was
    /// chosen.
    pub fn new(
        range: RangeInclusive<i32>,
        step: u32,
        value: i32,
        message: impl Fn(i32) -> Message + 'a,
    ) -> Self {
        Self {
            steps: Steps::new(range, step),
            value,
            on_value: Rc::new(message),
            says: Rc::new(|value| value.to_string()),
            reason: TipText::from(None::<&str>),
        }
    }

    /// With `words` for a value ("80%"), in place of its figures. Every value it
    /// can have is asked, for the widest: it is for hundreds of them, not for
    /// millions.
    pub fn says(mut self, words: impl Fn(i32) -> String + 'a) -> Self {
        self.says = Rc::new(words);
        self
    }

    /// It cannot be moved now, for `reason`, which its tip says, after what the
    /// view says of it. The reason is a text, or an `Option` of one: with `None` nothing is in the way, and it is
    /// as it was.
    pub fn disabled(mut self, reason: impl Into<TipText>) -> Self {
        self.reason = reason.into();
        self
    }
}

impl<'a, Message: 'a> Slider<'a, Message> {
    /// Its rail and its value in words, and why it cannot be moved
    fn leaves(self) -> (Rail<'a, Message>, Said, TipText) {
        let now = (self.says)(self.value);
        let mut all: Vec<_> = self.steps.all().map(|value| (self.says)(value)).collect();
        // A value the application has that is none of them has its room too
        if !all.contains(&now) {
            all.push(now.clone());
        }
        let is_enabled = self.reason.words().is_none();
        let rail = Rail {
            steps: self.steps,
            now: Unmeasured((self.value, now.clone())),
            on_value: Unmeasured(is_enabled.then_some(self.on_value)),
        };
        let said = Said {
            all,
            now: Unmeasured(now),
            is_enabled: Unmeasured(is_enabled),
        };
        (rail, said, self.reason)
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for Slider<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let (rail, said, reason) = self.leaves();
        row(Kind::GroupRelated, [rail.into_part(), said.into_part()]).telling(move |said| {
            let said = said.as_ref().and_then(TipText::words);
            Some(TipText::lines([said, reason.words()]))
        })
    }
}

impl<'a, Message: 'a> From<Slider<'a, Message>> for Part<'a, Message> {
    fn from(slider: Slider<'a, Message>) -> Self {
        slider.into_part()
    }
}

/// The rail and its thumb
#[derive(Value)]
struct Rail<'a, Message> {
    steps: Steps,
    /// The value, and what it is in words
    now: Unmeasured<(i32, String)>,
    on_value: Unmeasured<Option<OnValue<'a, Message>>>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for Rail<'a, Message> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let (value, said) = self.now.0.clone();
        slider::Slider::new(self.steps, value, said, self.on_value.0.clone()).into()
    }

    fn width(&self) -> Width {
        Width::shrinks_to(measures::RAIL).and_grows()
    }
}

/// The value in words, at the right of the room of the widest
#[derive(Value)]
struct Said {
    all: Vec<String>,
    now: Unmeasured<String>,
    is_enabled: Unmeasured<bool>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for Said {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let style = TextStyle::Interface;
        let widest = (self.all.iter())
            .map(|words| style.width_of(words))
            .fold(0.0, f32::max);
        let words = style.text(self.now.0.clone());
        let words = if self.is_enabled.0 {
            words
        } else {
            words.class(theme::Text::Custom(|theme| {
                cosmic::iced::widget::text::Style {
                    color: Some(crate::look::disabled_text(theme)),
                    ..Default::default()
                }
            }))
        };
        let room = widget::container(words)
            .width(widest.ceil())
            .align_x(Alignment::End);
        Element::new(Quiet {
            content: room.into(),
        })
    }
}

/// Something that is drawn, of which assistive technology is told nothing: the
/// slider says its value itself.
struct Quiet<'a, Message> {
    content: Element<'a, Message>,
}

impl<Message> Widget<Message, Theme, Renderer> for Quiet<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, operate, update, draw, mouse_interaction, overlay, drag_destinations);
}

#[cfg(test)]
#[path = "view_slider_tests.rs"]
mod tests;
