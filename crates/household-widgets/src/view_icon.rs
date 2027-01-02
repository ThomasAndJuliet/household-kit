// SPDX-License-Identifier: GPL-3.0-only

//! An icon: a picture with its words, or said to be silent, and what it marks
//! ([`Mark`]). Every part of a view that shows an icon takes one of these; alone
//! it is one leaf to the engine.

use super::{Beside, Leaf, Mistake, TextStyle, TipText, Value};
use crate::forward::untold;
use crate::layout::Level;
use crate::mark::{self, Mark, Sign};
use crate::reading::read;
use crate::spacing::HAIRLINE;
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, ContentFit, Length};
use cosmic::widget::{self, icon};
use cosmic::{Element, Theme};
use household_tones::Meaning;

/// An icon, and what it says.
///
/// **It has words, or is said to be silent.** The words of an icon are its tip and
/// what assistive technology is told ([`new`](Self::new)). An icon beside words
/// that say the same is silent ([`silent`](Self::silent)): it would be read out
/// twice. There is no icon of which neither was said.
///
/// **It can carry a mark** ([`Mark`]), which adds its own words to the tip and to
/// what is read out, silent or not.
///
/// - *That a thing finished or waits* is cut into the icon, always.
/// - *A count* stands beside the icon, as "×3", where there is room. From
///   [`Level::Mild`] on, and in a button that is an icon alone, it is cut in.
/// - *An icon that cannot be cut* has its mark beside it: one that is no symbolic
///   SVG, and one that is known by its name or path, as the kit reads no file.
///
/// **So an application hands over its own icons as bytes**
/// (`cosmic::widget::icon::from_svg_bytes(…).symbolic(true)`): then what finished
/// or waits is cut in, as it is to be.
///
/// The words are the application's, in its language, the mark's and a meaning's
/// too. Where they have nothing in them a test of the view sees it
/// ([`Mistake::IconWithNoWords`]).
///
/// Alone in a view it is as large as an icon beside a text of the interface.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::{Icon, Label, Mark, Part};
///
/// fn server<'a, Message: 'a>(picture: &icon::Handle, waits: bool) -> Part<'a, Message> {
///     Icon::new(picture.clone(), "Build server").mark(waits.then(|| Mark::waiting("needs an answer"))).into()
/// }
///
/// // The words beside it say what it is
/// fn named_server<'a, Message: 'a>(picture: &icon::Handle) -> Part<'a, Message> {
///     Label::new("Build server").icon(Icon::silent(picture.clone())).into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Icon {
    picture: icon::Handle,
    words: Option<String>,
    mark: Option<Mark>,
}

impl Icon {
    /// The icon `picture`, which says `words`.
    pub fn new(picture: impl Into<icon::Handle>, words: impl Into<String>) -> Self {
        Self {
            picture: picture.into(),
            words: Some(words.into()),
            mark: None,
        }
    }

    /// The icon `picture` beside words that already say what it says.
    pub fn silent(picture: impl Into<icon::Handle>) -> Self {
        Self {
            picture: picture.into(),
            words: None,
            mark: None,
        }
    }

    /// The sign of `meaning`, which says `words`, as "Warning": nothing tells a
    /// success, a warning or a failure by its colour alone.
    pub fn meaning(meaning: Meaning, words: impl Into<String>) -> Self {
        let name = match meaning {
            Meaning::Success => "emblem-ok-symbolic",
            Meaning::Warning => "dialog-warning-symbolic",
            Meaning::Failure => "dialog-error-symbolic",
        };
        Self::new(icon::from_name(name), words)
    }

    /// With `mark`, or with none.
    pub fn mark(mut self, mark: impl Into<Option<Mark>>) -> Self {
        self.mark = mark.into();
        self
    }

    /// Another picture with other words, and the mark it has.
    pub(crate) fn replaced_by(self, icon: Self) -> Self {
        Self {
            mark: self.mark,
            ..icon
        }
    }

    /// What it says: its words, and its mark's.
    pub(crate) fn says(&self) -> Option<String> {
        let said: Vec<&str> = self.texts().filter(|words| !is_blank(words)).collect();
        (!said.is_empty()).then(|| said.join(", "))
    }

    /// The words it was given: its own, and its mark's
    fn texts(&self) -> impl Iterator<Item = &str> {
        let mark = self.mark.as_ref().map(Mark::words);
        self.words.as_deref().into_iter().chain(mark)
    }

    /// What is wrong with it: that it was given words, or its mark was, with
    /// nothing in them.
    pub(crate) fn mistake(&self) -> Option<Mistake> {
        self.texts()
            .any(is_blank)
            .then_some(Mistake::IconWithNoWords)
    }

    /// What is drawn of its mark
    fn sign(&self) -> Option<Sign> {
        self.mark.as_ref().map(Mark::sign)
    }

    /// The name of a control that is called `name` and shows this icon.
    pub(crate) fn names(&self, name: &str) -> String {
        match self.says() {
            Some(says) => format!("{name}, {says}"),
            None => name.to_owned(),
        }
    }

    /// The levels at which its form changes ([`Leaf::forms`]): a count is cut in
    /// from the second.
    pub(crate) fn forms(&self) -> &'static [Level] {
        match self.sign() {
            Some(Sign::Count(_)) => &[Level::Preferred, Level::Mild],
            _ => &[Level::Preferred],
        }
    }

    /// The picture, and what stands beside it, in `form`
    fn shown(&self, form: Level) -> (icon::Handle, Option<MarkBeside>) {
        let Some(sign) = self.sign() else {
            return (self.picture.clone(), None);
        };
        if let (Sign::Count(count), true) = (sign, form < Level::Mild) {
            let times = MarkBeside::Times(format!("×{count}"));
            return (self.picture.clone(), Some(times));
        }
        match mark::cut_into(&self.picture, sign) {
            Some(marked) => (marked, None),
            None => (self.picture.clone(), Some(MarkBeside::Mark(sign.alone()))),
        }
    }

    /// Its picture `size` large with its mark, for a control that says its words
    /// itself ([`names`](Self::names)): nothing of it is told. It has the colour of
    /// its holder's icons.
    pub(crate) fn draw<'a, Message: 'a>(&self, size: u16, form: Level) -> Element<'a, Message> {
        let (picture, beside) = self.shown(form);
        with_beside(untold(icon::icon(picture).size(size)), beside, size)
    }

    /// The same for what is no control: assistive technology is told its words.
    pub(crate) fn draw_and_say<'a, Message: 'a>(
        &self,
        size: u16,
        form: Level,
    ) -> Element<'a, Message> {
        let Some(says) = self.says() else {
            return self.draw(size, form);
        };
        let (picture, beside) = self.shown(form);
        with_beside(saying(picture, size, says), beside, size)
    }

    /// How wide [`draw`](Self::draw) makes it.
    pub(crate) fn width(&self, size: u16, form: Level) -> f32 {
        let beside = match self.shown(form).1 {
            None => 0.0,
            Some(MarkBeside::Times(times)) => HAIRLINE + TIMES.width_of(&times),
            Some(MarkBeside::Mark(_)) => HAIRLINE + mark::width_beside(size),
        };
        f32::from(size) + beside
    }
}

/// Whether there is nothing in `words`
fn is_blank(words: &str) -> bool {
    words.trim().is_empty()
}

/// What stands beside an icon
enum MarkBeside {
    /// How many, as "×3"
    Times(String),
    /// The mark's own drawing
    Mark(icon::Handle),
}

/// The style of a count beside an icon
const TIMES: TextStyle = TextStyle::Caption;

/// `picture`, `size` large, and what is `beside` it, which the picture says or its
/// holder does: it is not told once more
fn with_beside<'a, Message: 'a>(
    picture: Element<'a, Message>,
    beside: Option<MarkBeside>,
    size: u16,
) -> Element<'a, Message> {
    let beside: Element<'a, Message> = match beside {
        None => return picture,
        Some(MarkBeside::Times(times)) => untold(read(
            TIMES.text(times.clone()).wrapping(Wrapping::None),
            times,
        )),
        Some(MarkBeside::Mark(mark)) => untold(
            icon::icon(mark)
                .width(Length::Fixed(mark::width_beside(size)))
                .height(Length::Fixed(f32::from(size))),
        ),
    };
    widget::row::with_capacity(2)
        .push(picture)
        .push(beside)
        .spacing(HAIRLINE)
        .align_y(Alignment::Center)
        .into()
}

/// `picture`, `size` large, called `says` by assistive technology. It is drawn as
/// the toolkit's icon is, which has no word for a name.
fn saying<'a, Message: 'a>(picture: icon::Handle, size: u16, says: String) -> Element<'a, Message> {
    let side = Length::Fixed(f32::from(size));
    match picture.data {
        icon::Data::Image(image) => {
            let image = widget::image(image).width(side).height(side);
            let image = image.content_fit(ContentFit::Fill);
            #[cfg(feature = "a11y")]
            let image = image.name(says);
            #[cfg(not(feature = "a11y"))]
            let _ = says;
            image.into()
        }
        icon::Data::Svg(svg) => {
            let svg = widget::svg::Svg::<Theme>::new(svg).width(side).height(side);
            let svg = svg.content_fit(ContentFit::Fill).symbolic(picture.symbolic);
            #[cfg(feature = "a11y")]
            let svg = svg.name(says);
            #[cfg(not(feature = "a11y"))]
            let _ = says;
            svg.into()
        }
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for Icon {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.draw_and_say(TextStyle::Interface.letter_sized(), form)
    }

    fn forms(&self) -> &'static [Level] {
        Icon::forms(self)
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        Some(TipText::lines([
            self.says().as_deref(),
            said.as_ref().and_then(TipText::words),
        ]))
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        self.mistake().into_iter().collect()
    }
}

/// An [`Icon`] drawn at letter size (`TextStyle::Interface.letter_sized()`),
/// untold to assistive technology and with no tooltip of its own, for a row or
/// disclosure control that speaks the icon's words itself and owns its tip.
#[derive(Clone, Debug, Value)]
pub(crate) struct UntoldIcon(pub(crate) Icon);

impl<'a, Message: 'a> Leaf<'a, Message> for UntoldIcon {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.0.draw(TextStyle::Interface.letter_sized(), form)
    }

    fn forms(&self) -> &'static [Level] {
        self.0.forms()
    }

    fn tip(&self, _: Level, _: f32, _: Option<TipText>) -> Option<TipText> {
        None
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        self.0.mistake().into_iter().collect()
    }
}
