// SPDX-License-Identifier: GPL-3.0-only

//! The slider as a part of a view: the kit's own (`crate::slider`), with the
//! value it has in words beside it.

use super::{
    Beside, IntoPart, Leaf, Mistake, Part, Reason, TextStyle, TipText, Unmeasured, Value, Width,
    measures, row, unnamed,
};
use crate::forward::untold;
use crate::layout::Level;
use crate::reading::read;
use crate::slider::{self, OnValue, Steps};
use crate::spacing::Kind;
use cosmic::Element;
use cosmic::iced::Length;
use cosmic::iced::alignment::Horizontal::Right;
use cosmic::iced::widget::text::{self, Wrapping};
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
/// **It has no more steps than its rail prefers to be long** in pixels (160).
/// With more, two values fall on one place of the rail and some cannot be
/// chosen by pointing: give it a larger step, or the setting a box for a
/// number. It is a mistake that [`View::problems`](super::View::problems)
/// reports ([`Mistake::MoreStepsThanTheRail`]).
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
    reason: Reason,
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
            reason: Reason::default(),
        }
    }

    /// With `words` for a value ("80%"), in place of its figures. Every value it
    /// can have is asked, for the widest. (One with too many steps asks for its
    /// two ends and the value now, so its rail can be another length after a
    /// change.)
    pub fn says(mut self, words: impl Fn(i32) -> String + 'a) -> Self {
        self.says = Rc::new(words);
        self
    }

    /// It cannot be moved now, for `reason`, which its tip says, after what the
    /// view says of it. The reason is as an
    /// [`ActionButton`](super::ActionButton)'s
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }
}

impl<'a, Message: 'a> Slider<'a, Message> {
    /// Its rail and its value in words, and why it cannot be moved
    fn leaves(self) -> (Rail<'a, Message>, Said, Reason) {
        let now = (self.says)(self.value);
        let says = |value| (self.says)(value);
        let mut all: Vec<_> = if self.steps.outnumber_the_rail() {
            self.steps.ends().map(says).into()
        } else {
            self.steps.all().map(says).collect()
        };
        // A value the application has that is none of them has its room too
        if !all.contains(&now) {
            all.push(now.clone());
        }
        let is_enabled = !self.reason.disables();
        let rail = Rail {
            steps: self.steps,
            now: Unmeasured((self.value, now.clone())),
            on_value: Unmeasured(is_enabled.then_some(self.on_value)),
            reason: Unmeasured(self.reason.clone()),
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
        let mistake = (self.steps.outnumber_the_rail()).then(|| Mistake::MoreStepsThanTheRail {
            steps: self.steps.count(),
            rail: slider::PREFERRED_RAIL.pixels(),
        });
        let (rail, said, reason) = self.leaves();
        row(Kind::GroupRelated, [rail.into_part(), said.into_part()])
            .telling(move |said| {
                let said = said.as_ref().and_then(TipText::words);
                Some(TipText::lines([said, reason.words()]))
            })
            .mistaken(mistake)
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
    reason: Unmeasured<Reason>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for Rail<'a, Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        let (value, said) = self.now.0.clone();
        slider::Slider::new(self.steps, value, said, self.on_value.0.clone())
            .called(beside.name())
            .described(beside.description(self.reason.0.words()))
            .into()
    }

    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(beside.name().as_deref());
        mistakes.extend(self.reason.0.mistake());
        mistakes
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
        let said = self.now.0.clone();
        // At the right of its room, so that nothing moves as the value changes
        let text = style.text(said.clone()).wrapping(Wrapping::None);
        let text = text.width(Length::Fixed(widest.ceil())).align_x(Right);
        let text = match self.is_enabled.0 {
            true => text,
            false => text.class(cosmic::theme::Text::Custom(|theme| text::Style {
                color: Some(crate::look::disabled_text(theme)),
                ..text::Style::default()
            })),
        };
        // The words are the value of the slider's own node, and would be told twice
        untold(read(text, said))
    }
}

#[cfg(test)]
#[path = "view_slider_tests.rs"]
mod tests;
