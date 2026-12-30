// SPDX-License-Identifier: GPL-3.0-only

//! Lengths with a meaning: named measures, extents in text units, and a
//! length that can be part of a leaf's value.
//!
//! # A measure has a name
//!
//! A [`Measure`] is a length in logical pixels with a name: `LABEL`, the
//! least width of a setting row's label. A view never writes the number. It
//! writes the name, so that the same thing is the same width in every app,
//! and so that a number can be changed in one place. The kit's measures are
//! in [`measures`], and those of one component alone are in a `measures`
//! module of its own, beside it (the Settings page's, `settings::page`); the
//! names are to become the FigCraft variables' names.
//!
//! **One door.** A measure is made by [`Measure::named`] and by nothing
//! else: its fields are private. The kit's own are made in [`measures`]. An
//! app that needs one of its own makes it in one file, its `measures.rs`,
//! and nowhere else.
//!
//! **The check** is Clippy's `disallowed_methods`, which this crate's
//! `clippy.toml` sets on `Measure::named`, beside the entries that keep
//! frame requests in one module. The same lint holds another rule, that a
//! text is made from a style (`text_style`), so it is not allowed on a
//! whole module, which would let a text written in the module past
//! unseen: each measure in [`measures`] is excepted by itself, with
//! `#[expect(clippy::disallowed_methods, reason = ..)]` on the constant,
//! and the reason says which rule. An app copies the entry and writes the
//! same on each measure of its own measures module. Clippy was
//! chosen over a test that searches the sources because it sees the call
//! and not its spelling (a `use … as`, a call through `Self`), and because
//! every app's CI already refuses a Clippy warning.
//!
//! ```
//! use household_widgets::view::{Extent, Width, measures};
//!
//! // A label: squeezed no further than the label floor, and it grows.
//! let width = Width::shrinks_to(measures::LABEL).and_grows();
//! assert_eq!(measures::LABEL.pixels(), 160.0);
//! assert_eq!(measures::LABEL.name(), "LABEL");
//! assert_eq!(
//!     width,
//!     Width::Shrinks {
//!         floor: Extent::measure(measures::LABEL),
//!         grows: true
//!     }
//! );
//! ```
//!
//! # An extent in text units
//!
//! An [`Extent`] is a length along one axis: a named measure, or a length
//! in text units. What it is the length of is said by the word it is given
//! to: the floor a part `shrinks_to`, the height a scroller `ranges_from`
//! and the height it goes `up_to`. Where a length is about text it is said
//! in text: [`Extent::characters`] for a width, [`Extent::lines`] for a
//! height, and [`Extent::em`] for either. The axis is part of the type.
//!
//! The text is the interface's: a length in text units is counted in the
//! Interface style ([`TextStyle::Interface`]), which is the text of rows,
//! fields and menus.
//!
//! - One character is the advance of the digit `0` in that style (CSS's
//!   `ch`).
//! - One line is the height of one line of it.
//! - One em is its size.
//!
//! An extent is resolved to pixels when the layout asks, from the style as
//! it is then, so it follows the interface size and the interface font: at
//! an interface size of 18, ten characters are wider than at 14, and a line
//! is 24 high where it was 20. A leaf's kept answers do not outlast a
//! change of either (`layout_answers.rs`, "surroundings"), so an answer
//! never outlives the floor it was asked under.
//!
//! **A floor is never more than what the part prefers.** A label that reads
//! "To" and shrinks to `LABEL` has its own width for its floor, not 160:
//! [`leaf`](super::leaf) takes the smaller of the two.

use crate::text_style::TextStyle;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// A length in logical pixels with a name. See the module's documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    name: &'static str,
    pixels: f32,
}

impl Measure {
    /// The one door: a measure called `name`, `pixels` logical pixels long.
    ///
    /// Called in a measures module only (the kit's [`measures`], an app's
    /// `measures.rs`); Clippy's `disallowed_methods` names a call anywhere
    /// else.
    pub const fn named(name: &'static str, pixels: f32) -> Self {
        Self { name, pixels }
    }

    /// Its name, as in the design.
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// Its length in logical pixels.
    pub const fn pixels(self) -> f32 {
        self.pixels
    }
}

/// The kit's named measures. Every one is made here, and each is excepted
/// from the lint by itself, with its reason (the module doc, "The check").
pub mod measures {
    use super::Measure;

    /// The least width of a label that is squeezed and wraps: a setting
    /// row's label.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const LABEL: Measure = Measure::named("LABEL", 160.0);

    /// The least width of a slider's rail: half of what it prefers, which is a
    /// label's floor.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const RAIL: Measure = Measure::named("RAIL", LABEL.pixels() / 2.0);

    /// The most width of what a window says over its view, a dialog or a toast, which is
    /// what it has where the window has it: two labels' floors, as the design library draws it.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub(crate) const SAID_OVER: Measure = Measure::named("SAID_OVER", LABEL.pixels() * 2.0);

    /// The least width of a box that a line is typed into: a label's floor, above or beside
    /// which it stands.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const ENTRY: Measure = Measure::named("ENTRY", LABEL.pixels());

    /// The width of a label beside its control in a form ([`fields`](crate::view::fields)),
    /// the same for every field. With an entry's least width and the gap between them it is
    /// what a dialog has inside its edge, so that a dialog's fields have their labels beside
    /// them. A longer label is on two lines.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const FIELD_LABEL: Measure = Measure::named("FIELD_LABEL", 112.0);

    /// The least width of a search box.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const SEARCH: Measure = Measure::named("SEARCH", 240.0);
}
// So that a view reads `measure::LABEL`, as the design writes it.
pub use measures::*;

/// The axis of a width: what a part is squeezed to beside its neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wide {}

/// The axis of a height: what a part that ranges in height comes down to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum High {}

/// A length along the axis `Axis` ([`Wide`] or [`High`]): a named measure,
/// or a length in text units, resolved from the Interface style when the
/// layout asks. The word it is given to says what it is the length of
/// (`shrinks_to`, `ranges_from`, `up_to`).
///
/// **The axis is part of the type.** Characters are a width and lines are a
/// height, so [`Extent::characters`] makes an `Extent<Wide>` and
/// [`Extent::lines`] an `Extent<High>`, and each is accepted only where its
/// axis is asked: lines where a width is asked do not compile. A measure
/// and an em are lengths with no axis of their own and make either.
///
/// ```compile_fail,E0277
/// use household_widgets::view::{Extent, Width};
///
/// // A width in lines.
/// let width = Width::shrinks_to(Extent::lines(2));
/// ```
///
/// ```compile_fail,E0277
/// use household_widgets::view::{Extent, Label, leaf, scroller};
///
/// // A height in characters.
/// let text = scroller::<()>(leaf(Label::new("Notes"))).ranges_from(Extent::characters(40));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent<Axis> {
    unit: Unit,
    axis: PhantomData<Axis>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Measure(Measure),
    Characters(u16),
    Lines(u16),
    Em(f32),
}

impl Extent<Wide> {
    /// The width of `count` characters of text in the Interface style.
    pub const fn characters(count: u16) -> Self {
        Self::of(Unit::Characters(count))
    }
}

impl Extent<High> {
    /// The height of `count` lines of text in the Interface style.
    pub const fn lines(count: u16) -> Self {
        Self::of(Unit::Lines(count))
    }
}

impl<Axis> Extent<Axis> {
    const fn of(unit: Unit) -> Self {
        Self {
            unit,
            axis: PhantomData,
        }
    }

    /// A named measure.
    pub const fn measure(measure: Measure) -> Self {
        Self::of(Unit::Measure(measure))
    }

    /// `count` times the size of the Interface style. A count that is
    /// negative or not a number is none.
    pub const fn em(count: f32) -> Self {
        Self::of(Unit::Em(count))
    }

    /// The named measure this extent is; none for a length in text units.
    /// It is how a reader of a part's words has a floor by the measure's
    /// name.
    pub const fn as_measure(self) -> Option<Measure> {
        match self.unit {
            Unit::Measure(measure) => Some(measure),
            Unit::Characters(_) | Unit::Lines(_) | Unit::Em(_) => None,
        }
    }

    /// This extent in logical pixels. A length in text units is counted in
    /// the Interface style as it is when this is asked: its size, its line,
    /// and the width of its `0`, which the style measures once and keeps
    /// for as long as it holds (`TextStyle::width_of`). No renderer is
    /// asked.
    pub fn pixels(self) -> f32 {
        let text = TextStyle::Interface;
        let pixels = match self.unit {
            Unit::Measure(measure) => measure.pixels(),
            Unit::Characters(count) => f32::from(count) * text.width_of("0"),
            Unit::Lines(count) => f32::from(count) * text.line(),
            Unit::Em(count) => count * text.size(),
        };
        // Never negative and never not a number: no length.
        if pixels > 0.0 { pixels } else { 0.0 }
    }
}

impl<Axis> From<Measure> for Extent<Axis> {
    fn from(measure: Measure) -> Self {
        Self::measure(measure)
    }
}

/// A length in logical pixels as part of a leaf's value: an `f32` is not
/// hashable, and a value must be. It hashes and compares by its bits, with
/// the two zeros as one. This is the one meaning it has; a number that is
/// not a length in logical pixels gets a type of its own.
///
/// ```
/// use household_widgets::view::{LogicalPixels, Value};
///
/// #[derive(Value)]
/// struct Swatch {
///     side: LogicalPixels,
/// }
///
/// let swatch = Swatch { side: 24.0.into() };
/// assert_eq!(swatch.side.get(), 24.0);
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct LogicalPixels(f32);

impl LogicalPixels {
    /// `pixels` logical pixels.
    pub const fn new(pixels: f32) -> Self {
        Self(pixels)
    }

    /// The length.
    pub const fn get(self) -> f32 {
        self.0
    }

    /// The bits it is hashed and compared by: minus zero is zero.
    fn bits(self) -> u32 {
        (self.0 + 0.0).to_bits()
    }
}

impl From<f32> for LogicalPixels {
    fn from(pixels: f32) -> Self {
        Self(pixels)
    }
}

impl PartialEq for LogicalPixels {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for LogicalPixels {}

impl Hash for LogicalPixels {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bits().hash(state);
    }
}
