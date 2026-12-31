// SPDX-License-Identifier: GPL-3.0-only

//! What is said of a part: its name ([`Name`]), its tip ([`TipText`]), what
//! stands beside the control in it ([`Beside`]), and all else as one value
//! ([`Words`]).
//!
//! A view says it (`crate::view`), and the layout keeps it in the part's note and
//! reads it where the part is rendered and where the view's mistakes are looked
//! for (`crate::layout`). So it stands below both. An application has these types
//! from `view`.
//!
//! The lengths in it are `view::measure`'s. That file stands on nothing of `view`
//! either, and stays where it is because Clippy knows `Measure::named` by the path
//! it is declared at, and an application gives it that path.

// For the links of the documentation alone
use crate::spacing::Kind;
use crate::view::measure::{Extent, High, Measure, Wide, measures};
#[cfg(doc)]
use crate::view::{
    IntoPart, Label, Leaf, Scroller, Shown, column, frame, levels, own_root, row, row_top_aligned,
    scroller, sideways, wrap,
};
use household_layout::Way;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

/// A part's name ([`IntoPart::named`]). Made from a string written in the
/// code, which is stored as it is, or from a `String`, for a name that is
/// worked out (`column-1`).
///
/// A name is its text: two of one text are equal, however each was made. It
/// can be in a message, which an application may send from another thread.
#[derive(Clone, Debug)]
pub struct Name(Text);

#[derive(Clone, Debug)]
enum Text {
    Written(&'static str),
    Made(Arc<str>),
}

impl Name {
    /// The name.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Text::Written(name) => name,
            Text::Made(name) => name,
        }
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Name {}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl From<&'static str> for Name {
    fn from(name: &'static str) -> Self {
        Self(Text::Written(name))
    }
}

impl From<String> for Name {
    fn from(name: String) -> Self {
        Self(Text::Made(name.into()))
    }
}

/// What a part's tip says now ([`IntoPart::tooltip`]): words, or nothing.
///
/// It is made from a text (`&str`, `String`, `Cow<str>`) or from an
/// `Option` of one, and `None` is "nothing now", as a text with nothing in it
/// is. Nothing now is a tip all the same: the part was told a tip and is
/// rendered as a part with one, whatever the tip says at the moment, so the
/// tree of widgets has one shape whether the words are there or not, and what
/// is inside the part keeps its state as they come and go. A part that was told
/// no tip has no value of this type at all.
///
/// The words are plain text: the card shows them wrapped, in the
/// interface's style, and nothing in them is read as markup.
#[derive(Clone, Debug, PartialEq)]
pub struct TipText(Option<Rc<str>>);

impl TipText {
    /// These words, or nothing now where there are none in the text.
    fn of(words: &str) -> Self {
        Self((!words.is_empty()).then(|| Rc::from(words)))
    }

    /// These words, each on a line of its own, without those that are not there:
    /// nothing now where none is. It is for a component that has something to
    /// say beside what the view says ([`Leaf::tip`]).
    pub fn lines<'w>(words: impl IntoIterator<Item = Option<&'w str>>) -> Self {
        let there = words.into_iter().flatten().filter(|line| !line.is_empty());
        let lines: Vec<&str> = there.collect();
        Self::of(&lines.join("\n"))
    }

    /// These words without what `beside` says, where they end in it: a reason is
    /// said last. What is read beside a control is not said once more by its
    /// tip.
    pub(crate) fn without(self, beside: &str) -> Self {
        let Some(words) = self.words() else {
            return self;
        };
        if words == beside {
            return Self(None);
        }
        let before = words.strip_suffix(beside);
        match before.and_then(|before| before.strip_suffix('\n')) {
            Some(before) => Self::of(before),
            None => self,
        }
    }

    /// The words it says now.
    pub fn words(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl From<&str> for TipText {
    fn from(words: &str) -> Self {
        Self::of(words)
    }
}

impl From<String> for TipText {
    fn from(words: String) -> Self {
        Self::of(&words)
    }
}

impl From<std::borrow::Cow<'_, str>> for TipText {
    fn from(words: std::borrow::Cow<'_, str>) -> Self {
        Self::of(&words)
    }
}

impl<T: Into<TipText>> From<Option<T>> for TipText {
    fn from(words: Option<T>) -> Self {
        words.map_or(Self(None), Into::into)
    }
}

/// What stands beside a control on the screen, which assistive technology is
/// told as the control's own: the words that name it
/// ([`IntoPart::called`]), as the title of a setting's row does; and what else is
/// said there, the row's description, so that the control does not say it once
/// more; and what the field of a form says that the control is in. The default is
/// a control that nothing was said of.
#[derive(Clone, Debug, Default)]
pub struct Beside {
    called: Option<Rc<str>>,
    says: Option<Rc<str>>,
    field: InAField,
}

/// What the field of a form says of the control in it (`view::Field`): the line under
/// the control, if it has one, and whether that is a problem
#[derive(Clone, Debug, Default)]
pub(crate) struct InAField {
    pub(crate) line: Option<Rc<str>>,
    pub(crate) is_a_problem: bool,
}

impl Beside {
    /// Beside a control that is `called` something, where `says` is read.
    pub(crate) fn new(called: Option<Rc<str>>, says: Option<Rc<str>>) -> Self {
        Self {
            called,
            says,
            field: InAField::default(),
        }
    }

    /// This, in the field that says `field`, where it is in one.
    pub(crate) fn within(self, field: Option<InAField>) -> Self {
        Self {
            field: field.unwrap_or_default(),
            ..self
        }
    }

    /// What the view called the control.
    pub fn name(&self) -> Option<Rc<str>> {
        self.called.clone()
    }

    /// `reason`, why the control cannot be used, unless it is read beside the
    /// control already.
    pub fn unsaid(&self, reason: Option<&str>) -> Option<String> {
        reason
            .filter(|reason| self.says.as_deref() != Some(*reason))
            .map(str::to_owned)
    }

    /// What assistive technology says of a control that is called by what stands beside
    /// it, after its name: why it cannot be used ([`unsaid`](Self::unsaid)), and the line
    /// under it in a form. A control with words of its own, a button, is called by those,
    /// and what is said of a field is not said of it.
    pub fn description(&self, reason: Option<&str>) -> Option<String> {
        self.with_the_line([self.unsaid(reason)])
    }

    /// `words` and the line under the control in its field, each on a line.
    pub(crate) fn with_the_line<const N: usize>(
        &self,
        words: [Option<String>; N],
    ) -> Option<String> {
        let line = self.field.line.as_deref().map(str::to_owned);
        let said: Vec<String> = words.into_iter().flatten().chain(line).collect();
        (!said.is_empty()).then(|| said.join("\n"))
    }

    /// Whether the form says that something is wrong with what the control has.
    pub fn is_a_problem(&self) -> bool {
        self.field.is_a_problem
    }
}

/// What a view says about one part, as one value: what the part was made
/// as, and the words said on it.
///
/// It is kept in the part's note, where a word said later changes it, and
/// it is the one thing the lowering reads (`Part::into_child`): what the
/// engine is told about a part is worked out from this value and from
/// nothing else. What a view showed gives it for every named part
/// ([`Shown::parts`]), so that a test can compare it with a specification.
///
/// **What was written, and what the part does.** The fields are what was
/// written: [`Words::width`] is `None` for a container the view told
/// nothing. Such a container follows its parts, of which [`Words::inside`]
/// says what matters, and the methods say what the part does:
/// [`Words::grows`] and [`Words::takes_height`]. So a row that grows
/// because a label in it does has `width: None` and `grows()` true, and the
/// same row told `.grows()` has `width: Some(Width::Grows)`.
///
/// ```ignore
/// let row = row(Kind::DenseRow, [Label::new("Name").into()]).named("row");
/// let shown = stages(Vec::<Part<()>>::new(), row).shown(&renderer, room);
/// let words = shown.parts()[0].words;
/// assert_eq!(words.made.kind(), Some(Kind::DenseRow));
/// assert_eq!((words.width, words.grows()), (None, true));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Words {
    /// What the part was made as, and with it the kind of its space, or
    /// the range it scrolls in.
    pub made: Made,
    /// What was said about its width: a component's own answer
    /// ([`Leaf::width`]), or the view's word in its place. None where
    /// nothing was said: a container, which follows its parts.
    pub width: Option<Width>,
    /// The cap, where one was said ([`IntoPart::caps_at`]).
    pub cap: Option<Measure>,
    /// Whether it stands in the middle of width left over round it
    /// ([`IntoPart::centred`]).
    pub centred: bool,
    /// Whether it prefers to be as wide as its cap, whatever is in it: a
    /// column of a list is ([`ColumnWidth`](crate::view::ColumnWidth)). Any other part prefers
    /// what is in it, no wider than its cap.
    pub prefers_its_cap: bool,
    /// How wide it is whatever is in it, where that was said
    /// ([`IntoPart::wide`]).
    pub wide: Option<Measure>,
    /// What the parts in it do that it follows.
    pub inside: Inside,
}

impl Words {
    /// Whether the part grows in width: it was told to, or it was told
    /// nothing and holds a part that does.
    pub fn grows(&self) -> bool {
        match self.width {
            Some(Width::Grows | Width::FixedAndGrows | Width::Shrinks { grows: true, .. }) => true,
            Some(Width::Fixed | Width::Shrinks { grows: false, .. }) => false,
            None => self.inside.grows,
        }
    }

    /// Whether the part takes the height it is given, and not the height
    /// it needs at its width.
    ///
    /// A scroller that was told no upper end does: that is what ranging
    /// is. One that was told an upper end is as high as its content
    /// between its two ends. A row, a column, a frame, an own root and a
    /// strip that scrolls sideways do where a part in them does, so that
    /// the part has room to range in: each is given the height by its own
    /// holder only if it says so itself, whatever is in it. A wrap does
    /// not: it gives each line the height its parts need and no more, so
    /// it has no height to pass on.
    pub fn takes_height(&self) -> bool {
        match self.made {
            Made::Scroller { up_to, .. } => up_to.is_none(),
            Made::Container {
                arranged: Arranged::Row | Arranged::RowTopAligned | Arranged::Column,
                ..
            }
            | Made::Frame(_)
            | Made::OwnRoot
            | Made::Sideways { .. } => self.inside.ranges,
            Made::Container {
                arranged: Arranged::Wrap,
                ..
            }
            | Made::Component
            | Made::Unconverted => false,
        }
    }
}

/// What a part was made as: the word of this module that made it, with the
/// kind or the range that word was given ([`Words::made`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Made {
    /// By no word of this module: a part written with the layout module's
    /// constructors, as the kit's own widgets are until they are
    /// converted. A view says no kind and no range of it, and it shares
    /// room as it was declared where it was made, which its words do not
    /// say: they say only what the view said on it since.
    #[default]
    Unconverted,
    /// One component ([`Leaf`]).
    Component,
    /// A container of parts ([`row`], [`row_top_aligned`], [`column`],
    /// [`wrap`]).
    Container {
        /// How it puts its parts.
        arranged: Arranged,
        /// The kind whose space it has: its inset round the parts and its
        /// gap between them. (One line inside a component's container of
        /// the kind has the gap alone: the container has the inset.)
        kind: Kind,
    },
    /// [`frame`], with this kind's inset.
    Frame(Kind),
    /// [`scroller`]: it scrolls down, and ranges in height.
    Scroller {
        /// The least height it takes ([`Scroller::ranges_from`]; one line
        /// where the view said none).
        from: Extent<High>,
        /// The most height it takes, where it was told one
        /// ([`Scroller::up_to`]).
        up_to: Option<Extent<High>>,
    },
    /// [`sideways`]: it scrolls across.
    Sideways {
        /// The least width it takes ([`Scroller::ranges_from`]; two ems
        /// where the view said none).
        from: Extent<Wide>,
    },
    /// [`own_root`] or [`levels`].
    OwnRoot,
}

/// How a container puts its parts ([`Made::Container`]): the word that
/// made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arranged {
    /// [`row`].
    Row,
    /// [`row_top_aligned`].
    RowTopAligned,
    /// [`column`].
    Column,
    /// [`wrap`].
    Wrap,
}

impl Made {
    /// The kind whose space the part has: of a row, a column, a wrap or a
    /// frame. None for a part that is none of these.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Container { kind, .. } | Self::Frame(kind) => Some(kind),
            Self::Unconverted
            | Self::Component
            | Self::Scroller { .. }
            | Self::Sideways { .. }
            | Self::OwnRoot => None,
        }
    }

    /// Which way the part scrolls, where it is a scroller: the layout's
    /// own word for it.
    pub fn scrolls(self) -> Option<Way> {
        match self {
            Self::Scroller { .. } => Some(Way::Down),
            Self::Sideways { .. } => Some(Way::Sideways),
            Self::Unconverted
            | Self::Component
            | Self::Container { .. }
            | Self::Frame(_)
            | Self::OwnRoot => None,
        }
    }
}

/// What a container follows of the parts it holds ([`Words::inside`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inside {
    /// One of them takes the height it is given ([`Words::takes_height`]).
    pub ranges: bool,
    /// One of them grows in width ([`Words::grows`]).
    pub grows: bool,
}

/// How a part takes width beside its neighbours (the model's "sharing").
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    /// Never squeezed and never widened: its own width.
    Fixed,
    /// Never squeezed, and it grows into the room that is left.
    FixedAndGrows,
    /// Grows into the room that is left, and is squeezed as far as it can
    /// be where there is too little: a component that says only this has
    /// its own width for its least, and a container what its parts allow.
    Grows,
    /// Squeezed, when there is less room than the parts prefer, but no
    /// further than `floor`, and never further than its own width: a floor
    /// is never more than what the part prefers. With `grows` it also grows
    /// into the room that is left. Made by [`Width::shrinks_to`].
    Shrinks { floor: Extent<Wide>, grows: bool },
}

impl Width {
    /// Squeezed no further than `floor`: a named measure, or an [`Extent`] in
    /// text units.
    pub fn shrinks_to(floor: impl Into<Extent<Wide>>) -> Self {
        Self::Shrinks {
            floor: floor.into(),
            grows: false,
        }
    }

    /// How a text that wraps takes width: it grows into the room that is
    /// left, and where there is too little it is squeezed, no further than
    /// the label floor ([`measures::LABEL`]) and no further than its own
    /// width, and its lines wrap.
    ///
    /// This is the one statement of that rule. A [`Label`] says it, and
    /// so does every other component of the kit that is a text which
    /// wraps (a section's heading), so they are squeezed alike beside
    /// what stands with them. A component of an application that is such
    /// a text says it too.
    pub fn wrapping_text() -> Self {
        Self::shrinks_to(measures::LABEL).and_grows()
    }

    /// And grows into the room that is left. Whether and how far it is
    /// squeezed is as it was.
    pub fn and_grows(self) -> Self {
        match self {
            Self::Fixed | Self::FixedAndGrows => Self::FixedAndGrows,
            Self::Grows => Self::Grows,
            Self::Shrinks { floor, grows: _ } => Self::Shrinks { floor, grows: true },
        }
    }
}
