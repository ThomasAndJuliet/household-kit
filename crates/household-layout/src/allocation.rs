// SPDX-License-Identifier: GPL-3.0-only

//! Sharing a length among parts: what each part prefers, what it can work
//! in, and how readily it gives length up.
//!
//! # How a fit is decided
//!
//! Lengths are `f32`, and sums of numbers that are not whole depend on the
//! order they are added in and on the precision they are added at. A part
//! says what it needs as one number; were the engine to add the same
//! lengths up a second way when it decides whether the part fits, the two
//! sums could differ by a rounding step, and a part would be refused the
//! very room it asked for. Three rules prevent that, and everything in the
//! engine that decides a fit follows them.
//!
//! 1. **A need is one number.** What parts set one after another need is
//!    added up in one order, by [`Run`], gaps included: when the holder is
//!    measured, when its plan records its floor, and when its room is
//!    shared (`share`). Equal lengths therefore give the equal sum, bit for
//!    bit, wherever it is made.
//! 2. **That number is compared with the room, once** (`fits`). Nothing is
//!    taken from the room first: a room less its gaps is another number,
//!    rounded another way.
//! 3. **What has been shared out is not added up again to refuse.** Once a
//!    need fits, every part is given at least what it cannot go below, so
//!    each part fits its share by the same rule, all the way down. The
//!    shares are amounts, not a second test: their sum can differ from the
//!    room by rounding, and nothing asks.
//!
//! The tolerance ([`FIT_EPSILON`]) is not part of any of this. It is for
//! two roundings the engine does not make itself. One is a room that comes
//! from outside, which a toolkit added up in its own order. The other is a
//! frame (`Frame::plan_across`, `Frame::plan_along`): its content's room is the frame's room less the
//! padding, a difference, as the toolkit that lays the frame out takes it,
//! and that difference can come out a rounding step below what the content
//! needs although the frame has the room it asked for. With paddings that
//! are whole numbers, as the theme's are, what is lost is at most half a
//! step of the room, which is within the tolerance in rooms under 32,768;
//! beyond that a frame in exactly the room it needs can be refused.

use crate::overhang::{Reach, gap};
use crate::{Size, finite_size};

/// The tolerance within which a size fits its room: a size at most this much
/// larger than its room still fits it.
///
/// It is for a room that comes from outside the engine. A toolkit adds
/// lengths up in its own order, so the room it offers a plan can be a
/// rounding step below the size the engine said the plan needs; an exact
/// comparison would refuse a fit that is exact on screen. Inside the engine
/// one thing needs it, a frame's content, and nothing else: a part is given
/// a room no smaller than it said it needs (the module's "How a fit is
/// decided"). Every check of a fit (`fits` here, and a toolkit's query and
/// commit) uses this one tolerance, so that none is stricter than another.
pub const FIT_EPSILON: f32 = 0.001;

/// Whether a length fits a room: it is no more than the room, or more by no
/// more than [`FIT_EPSILON`].
///
/// This is the engine's one comparison of a need with a room. Every place
/// that decides a fit asks here (sharing, a row's and a wrap's children, a
/// frame's padding, a fixed size, a leaf's size), so no two of them can
/// disagree about the same two numbers. It is monotone: a smaller length
/// fits wherever a larger one does, and a length that fits a room fits
/// every larger room. An unbounded room holds every length; a length that
/// is not a number fits nowhere.
pub(crate) fn fits(needed: f32, room: f32) -> bool {
    f64::from(needed) <= f64::from(room) + f64::from(FIT_EPSILON)
}

/// Lengths set one after another with a gap between them: the one place
/// where a row's widths, a column's heights and a wrap's rows are added up.
///
/// A holder adds the same lengths up more than once: its parts' preferred
/// sizes and their least sizes when it is measured, their planned heights
/// and their floors when it is planned, and their least sizes again when
/// its room is shared (`share`). Sums of numbers that are not whole depend
/// on the order they are added in, so two orders can put one sum a rounding
/// step above the other, and a part would not fit the size it said it
/// needs. Here every sum is made in one order (a gap, then a length, from
/// the first to the last), and adding is monotone in each term. So two
/// things follow with no tolerance anywhere:
///
/// - equal lengths give equal sums, and
/// - lengths that are each no more than another run's give a sum that is
///   no more than that run's.
///
/// ```text
/// lengths 19.6, 19.6, 19.6 with gaps of 24:
///   starts 0, 43.6, 87.2; total 106.8 (as f32 adds them, in this order)
/// ```
#[derive(Clone, Copy)]
pub(crate) struct Run {
    spacing: f32,
    total: f32,
    any: bool,
}

impl Run {
    pub(crate) fn new(spacing: f32) -> Self {
        Self {
            spacing,
            total: 0.0,
            any: false,
        }
    }

    /// Where the next length starts: after a gap, unless it is the first.
    pub(crate) fn begin(&mut self) -> f32 {
        self.begin_after(self.spacing)
    }

    /// Where the next length starts: after `gap`, unless it is the first.
    fn begin_after(&mut self, gap: f32) -> f32 {
        if self.any {
            self.total += gap;
        }
        self.any = true;
        self.total
    }

    /// The length that starts where `begin` said.
    pub(crate) fn end(&mut self, length: f32) {
        self.total += length;
    }

    /// The next length, after a gap unless it is the first: where it
    /// starts.
    pub(crate) fn push(&mut self, length: f32) -> f32 {
        let start = self.begin();
        self.end(length);
        start
    }

    /// The next length, after `gap` unless it is the first: where it starts.
    pub(crate) fn push_after(&mut self, gap: f32, length: f32) -> f32 {
        let start = self.begin_after(gap);
        self.end(length);
        start
    }

    pub(crate) fn total(&self) -> f32 {
        self.total
    }
}

/// The gaps between lengths set one after another: one for all, or, for a row
/// in which some part's box reaches past what is seen of it, one before each
/// (`crate::overhang`).
#[derive(Clone, Copy)]
pub(crate) struct Gaps<'g> {
    spacing: f32,
    /// How far the part of each length reaches past it, in their order. Empty
    /// where every gap is `spacing`.
    reaches: &'g [Reach],
}

impl From<f32> for Gaps<'_> {
    fn from(spacing: f32) -> Self {
        Self {
            spacing,
            reaches: &[],
        }
    }
}

impl<'g> Gaps<'g> {
    pub(crate) fn new(spacing: f32, reaches: &'g [Reach]) -> Self {
        Self { spacing, reaches }
    }

    /// The gap before the length numbered `index`.
    pub(crate) fn before(self, index: usize) -> f32 {
        let before = index.checked_sub(1).and_then(|at| self.reaches.get(at));
        match before.zip(self.reaches.get(index)) {
            Some((before, after)) => gap(self.spacing, before.end, after.start),
            None => self.spacing,
        }
    }

    /// The gaps among `count` lengths, together.
    fn among(self, count: usize) -> f32 {
        if self.reaches.is_empty() {
            self.spacing * count.saturating_sub(1) as f32
        } else {
            (1..count).map(|index| self.before(index)).sum()
        }
    }
}

/// Width a child prefers, its lower bound, and its willingness to shrink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidthCapacity {
    pub preferred: f32,
    pub minimum: f32,
    /// Higher weights shrink faster; zero protects the preferred width.
    pub weight: f32,
}

impl WidthCapacity {
    /// The width this capacity cannot be given less than: its minimum, or
    /// its preferred width when its weight is zero.
    ///
    /// This is the one statement of the rule "a weight of zero protects the
    /// preferred width". A weight says how fast a part gives width up in a
    /// shortage, and a part that gives none up offers its preferred width as
    /// its minimum. Every place that needs that width asks here: what
    /// `allocate_width` requires, and, in planning, the
    /// minimum width a composition and a frame measure
    /// (`Composition::measure`, `Frame::measure`), and the floor by which a
    /// row and a wrap check and pack their children
    /// (`Composition::plan_across`).
    ///
    /// The name says width because the apps' interface does
    /// (`WidthCapacity`, `allocate_width`), but nothing here is particular
    /// to width: a column shares height with the same capacities, so there
    /// it protects a preferred height (`Composition::plan_along`), and a
    /// wrap shares height between its rows with them.
    ///
    /// Two parts that prefer 100 and can work in 40: the one of weight 1
    /// can be given 40, the one of weight 0 no less than its 100. Together
    /// they need 140, which is what `allocate_width` requires of the room.
    ///
    /// ```
    /// use household_layout::{AllocationError, WidthCapacity, allocate_width};
    ///
    /// let yielding = WidthCapacity { preferred: 100.0, minimum: 40.0, weight: 1.0 };
    /// let protected = WidthCapacity { weight: 0.0, ..yielding };
    /// assert_eq!(yielding.least(), 40.0);
    /// assert_eq!(protected.least(), 100.0);
    ///
    /// assert_eq!(
    ///     allocate_width(130.0, &[yielding, protected]),
    ///     Err(AllocationError::NoFit { required: 140.0, available: 130.0 }),
    /// );
    /// ```
    pub fn least(self) -> f32 {
        if self.weight == 0.0 {
            self.preferred
        } else {
            self.minimum
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AllocationError {
    InvalidInput,
    /// What the parts need does not fit the room. `required` is the need:
    /// what each part cannot go below (`WidthCapacity::least`), added up
    /// with the gaps between the parts. `available` is the room it was
    /// compared with, whole.
    NoFit {
        required: f32,
        available: f32,
    },
}

/// Share a shortage using each child's original `weight * (preferred-minimum)`
/// rate, clamping minima and redistributing at the remaining original rates.
/// Surplus space is left unallocated. No representation levels are scheduled.
///
/// This is how parts set side by side share a room too narrow for all of
/// them at their preferred widths: a row's children, and a column's
/// children in height (see `WidthCapacity::least`). It returns one width per
/// capacity, in their order. Each part starts at its preferred width, and
/// the shortage (their total less the room) is taken from them in
/// proportion to their rates, `weight × (preferred − minimum)`: a part
/// gives width up faster the higher its weight and the more it has to give.
/// A part that would be taken below its minimum stops there, and what it
/// could not give is shared again among the rest at their own rates. A
/// part of weight zero has a rate of zero and keeps its preferred width.
/// The room must hold every part's `least`, within `FIT_EPSILON`, or the
/// answer is `NoFit` with what was required; a room or a capacity that is
/// not a usable number is `InvalidInput`. With room to spare, every part
/// has its preferred width and the rest of the room is left over:
/// `allocate_with_growth` shares it.
///
/// A shortage shared by rate. Two parts prefer 100; the first can work in
/// 40 at weight 1 (rate 60), the second in 80 at weight 2 (rate 40). In
/// 160 the shortage is 40, which they give up as 60 : 40, that is 24 and
/// 16:
///
/// ```
/// use household_layout::{WidthCapacity, allocate_width};
///
/// let capacities = [
///     WidthCapacity { preferred: 100.0, minimum: 40.0, weight: 1.0 },
///     WidthCapacity { preferred: 100.0, minimum: 80.0, weight: 2.0 },
/// ];
/// assert_eq!(allocate_width(160.0, &capacities), Ok(vec![76.0, 84.0]));
/// ```
///
/// A part clamped at its minimum, and the rest shared again. The first part
/// can give 20 at weight 3 (rate 60), the second 100 at weight 1 (rate
/// 100). In 120 the shortage is 80, of which the first part's share is
/// 30: more than its 20, so it stops at its minimum of 80 and the second
/// gives 50. The 10 the first part could not give is shared again among the
/// parts still above their minimum, here the second alone, which ends at 40:
///
/// ```
/// use household_layout::{WidthCapacity, allocate_width};
///
/// let capacities = [
///     WidthCapacity { preferred: 100.0, minimum: 80.0, weight: 3.0 },
///     WidthCapacity { preferred: 100.0, minimum: 0.0, weight: 1.0 },
/// ];
/// assert_eq!(allocate_width(120.0, &capacities), Ok(vec![80.0, 40.0]));
/// ```
///
/// A weight of zero protects the preferred width. Of two parts that prefer
/// 100 and can work in 40, the one of weight 0 keeps its 100 and the other
/// gives up the whole shortage of 50:
///
/// ```
/// use household_layout::{WidthCapacity, allocate_width};
///
/// let capacities = [
///     WidthCapacity { preferred: 100.0, minimum: 40.0, weight: 0.0 },
///     WidthCapacity { preferred: 100.0, minimum: 40.0, weight: 1.0 },
/// ];
/// assert_eq!(allocate_width(150.0, &capacities), Ok(vec![100.0, 50.0]));
/// ```
pub fn allocate_width(
    available: f32,
    capacities: &[WidthCapacity],
) -> Result<Vec<f32>, AllocationError> {
    // Unbounded room is a question `allocate_with_growth` answers.
    if available.is_infinite() {
        return Err(AllocationError::InvalidInput);
    }
    share(available, 0.0, capacities, &[], &[])
}

/// Share `room` among parts set one after another with `gaps` between
/// them: one length per capacity, in their order. This is the engine's one
/// sharing of a length: a row's widths, a column's heights, the heights of
/// a wrap's rows, and one part's width alone.
///
/// Three numbers are made first, each by a [`Run`], gaps included: what the
/// parts need (each part's `least`), what they prefer, and the room they
/// are given, which is not touched. Then:
///
/// - the need does not fit the room (`fits`): `NoFit`, with the need and
///   the room;
/// - what they prefer is no more than the room: every part has its
///   preferred length, exactly, and what is left over goes to the parts
///   that grow, by their growth and up to their caps (`grows` and `caps`
///   hold one number per capacity, in their order; a part past the end of
///   either does not grow, or has no cap);
/// - otherwise the parts are squeezed: the shortage is taken from them by
///   their rates, none below its minimum (`allocate_width` says how).
///
/// The need here is the same number the holder gave when it was measured
/// and when it was planned in unbounded room, since a `Run` made them all,
/// so a holder is never refused the room it said it needs, and in the room
/// it said it prefers every part has what it prefers. Every length returned
/// is at least the part's `least`, also where the need fits only by the
/// tolerance, so each part fits its share in turn. The lengths are amounts:
/// their sum with the gaps can differ from the room by rounding, and it is
/// not compared with it again (the module's "How a fit is decided").
///
/// Unbounded room (infinite) is how parts are asked what they would take
/// without a limit: every part is given its preferred length and nothing
/// grows, as there is no surplus to share.
///
/// ```text
/// three parts that prefer 100 and can work in 40, at weight 1, gaps of 10:
///   need 40 + 10 + 40 + 10 + 40 = 140; prefer 320
///   room 139: NoFit { required: 140, available: 139 }
///   room 200: squeezed to 60 each (60 + 10 + 60 + 10 + 60)
///   room 320: 100 each
///   room 350, the last growing: 100, 100, 130
/// ```
pub(crate) fn share<'g>(
    room: f32,
    gaps: impl Into<Gaps<'g>>,
    capacities: &[WidthCapacity],
    grows: &[f32],
    caps: &[f32],
) -> Result<Vec<f32>, AllocationError> {
    let gaps = gaps.into();
    if room.is_infinite() {
        if capacities
            .iter()
            .any(|capacity| !finite_size(Size::new(capacity.preferred, capacity.minimum)))
        {
            return Err(AllocationError::InvalidInput);
        }
        return Ok(capacities
            .iter()
            .map(|capacity| capacity.preferred)
            .collect());
    }
    if !room.is_finite()
        || room < 0.0
        || capacities.iter().any(|capacity| {
            !capacity.preferred.is_finite()
                || !capacity.minimum.is_finite()
                || !capacity.weight.is_finite()
                || capacity.minimum < 0.0
                || capacity.preferred < capacity.minimum
                || capacity.weight < 0.0
        })
    {
        return Err(AllocationError::InvalidInput);
    }
    let (mut need, mut preferred) = (Run::new(gaps.spacing), Run::new(gaps.spacing));
    for (index, capacity) in capacities.iter().enumerate() {
        need.push_after(gaps.before(index), capacity.least());
        preferred.push_after(gaps.before(index), capacity.preferred);
    }
    if !fits(need.total(), room) {
        return Err(AllocationError::NoFit {
            required: need.total(),
            available: room,
        });
    }
    // What the gaps leave of the room: the amount there is to share. It
    // decides how much each part gets, never whether the parts fit.
    let among = (room - gaps.among(capacities.len())).max(0.0);
    let mut lengths = if preferred.total() <= room {
        capacities
            .iter()
            .map(|capacity| capacity.preferred)
            .collect()
    } else {
        squeeze(among, capacities)
    };
    grow(among, &mut lengths, grows, caps);
    Ok(lengths)
}

/// The parts' lengths in a shortage: `among` is less than they prefer
/// together. Each starts at its preferred length, and the shortage is taken
/// from them by their rates, none below its minimum, as `allocate_width`
/// describes. A part of weight zero has a rate of zero and keeps its
/// preferred length, so no length here is below the part's `least`. When
/// every part is at its minimum the rest of the shortage is nobody's: the
/// parts' need fits the room by the tolerance alone (`share`).
fn squeeze(among: f32, capacities: &[WidthCapacity]) -> Vec<f32> {
    let mut widths: Vec<f64> = capacities
        .iter()
        .map(|capacity| f64::from(capacity.preferred))
        .collect();
    let rates: Vec<f64> = capacities
        .iter()
        .map(|capacity| {
            f64::from(capacity.weight) * f64::from(capacity.preferred - capacity.minimum)
        })
        .collect();
    let mut shortage = (widths.iter().sum::<f64>() - f64::from(among)).max(0.0);
    // `widths` and `rates` hold one entry per capacity, in its order: each
    // pass walks the three together.
    while shortage > 0.0 {
        let total_rate: f64 = widths
            .iter()
            .zip(&rates)
            .zip(capacities)
            .filter(|((width, _), capacity)| **width > f64::from(capacity.minimum))
            .map(|((_, rate), _)| *rate)
            .sum();
        if total_rate == 0.0 {
            break;
        }
        let mut removed = 0.0;
        let mut clamped = false;
        for ((width, rate), capacity) in widths.iter_mut().zip(&rates).zip(capacities) {
            let room = *width - f64::from(capacity.minimum);
            if room <= 0.0 || *rate == 0.0 {
                continue;
            }
            let share = shortage * rate / total_rate;
            let reduction = share.min(room);
            *width -= reduction;
            removed += reduction;
            clamped |= share >= room;
        }
        if !clamped || removed == 0.0 {
            break;
        }
        shortage = (shortage - removed).max(0.0);
    }
    widths.into_iter().map(|width| width as f32).collect()
}

/// Give what `among` has beyond `widths` to the parts that grow, by their
/// growth and up to their caps (`allocate_with_growth_capped` says how).
/// With nothing beyond them, or no part growing below its cap, the widths
/// stay as they are.
fn grow(among: f32, widths: &mut [f32], grows: &[f32], caps: &[f32]) {
    let cap = |index: usize| caps.get(index).copied().unwrap_or(f32::INFINITY);
    let mut surplus =
        (f64::from(among) - widths.iter().map(|width| f64::from(*width)).sum::<f64>()).max(0.0);
    // The parts still growing: those that grow and are below their cap.
    let mut growing: Vec<(usize, f64)> = grows
        .iter()
        .enumerate()
        .filter(|(index, grow)| {
            **grow > 0.0 && widths.get(*index).is_some_and(|width| cap(*index) > *width)
        })
        .map(|(index, grow)| (index, f64::from(*grow)))
        .collect();
    // Each turn either shares what is left among the parts still growing,
    // or brings at least one of them to its cap and takes it out: no more
    // turns than parts.
    while !growing.is_empty() && surplus > 0.0 {
        let total: f64 = growing.iter().map(|(_, grow)| grow).sum();
        let share = |grow: f64| surplus * grow / total;
        let reaches_cap = |(index, grow): &(usize, f64)| {
            widths
                .get(*index)
                .is_some_and(|width| f64::from(*width) + share(*grow) > f64::from(cap(*index)))
        };
        let (capped, free): (Vec<_>, Vec<_>) = growing.iter().copied().partition(reaches_cap);
        if capped.is_empty() {
            for (index, grow) in free {
                if let Some(width) = widths.get_mut(index) {
                    *width += share(grow) as f32;
                }
            }
            break;
        }
        for (index, _) in capped {
            if let Some(width) = widths.get_mut(index) {
                surplus -= f64::from(cap(index)) - f64::from(*width);
                *width = cap(index);
            }
        }
        growing = free;
    }
}

/// Share a length as `allocate_width` does, then share any surplus by
/// growth; in unbounded room, give every part its preferred width.
///
/// This is the engine's sharing (`share`) for parts with no gap between
/// them. `grows` holds one growth factor per capacity, in their order. In a shortage the answer is `allocate_width`'s, since
/// there is nothing left over to grow into. With room to spare, the
/// surplus (the room less the widths allocated) is shared among the parts
/// in proportion to their growth; when no part grows, it stays unallocated.
/// Unbounded room (infinite) is how a part is asked what it would take
/// without a limit: every part is given its preferred width and nothing
/// grows, as there is no surplus to share; a capacity whose preferred or
/// minimum width is not finite and not negative is `InvalidInput` there.
///
/// A surplus shared by growth. Two parts that prefer 60 and 40, growing
/// 1 : 3, in 200: the surplus of 100 goes 25 to the first and 75 to the
/// second:
///
/// ```
/// use household_layout::{WidthCapacity, allocate_with_growth};
///
/// let capacities = [
///     WidthCapacity { preferred: 60.0, minimum: 20.0, weight: 1.0 },
///     WidthCapacity { preferred: 40.0, minimum: 20.0, weight: 1.0 },
/// ];
/// assert_eq!(
///     allocate_with_growth(200.0, &capacities, &[1.0, 3.0]),
///     Ok(vec![85.0, 115.0]),
/// );
/// ```
///
/// Unbounded room gives the preferred widths, whatever the growth:
///
/// ```
/// use household_layout::{WidthCapacity, allocate_with_growth};
///
/// let capacities = [
///     WidthCapacity { preferred: 60.0, minimum: 20.0, weight: 1.0 },
///     WidthCapacity { preferred: 40.0, minimum: 20.0, weight: 1.0 },
/// ];
/// assert_eq!(
///     allocate_with_growth(f32::INFINITY, &capacities, &[1.0, 3.0]),
///     Ok(vec![60.0, 40.0]),
/// );
/// ```
pub fn allocate_with_growth(
    available: f32,
    capacities: &[WidthCapacity],
    grows: &[f32],
) -> Result<Vec<f32>, AllocationError> {
    allocate_with_growth_capped(available, capacities, grows, &[])
}

/// As [`allocate_with_growth`], where a part may have a cap on what growth
/// gives it: `caps` holds one width per capacity, in their order, and a
/// part with none has an infinite cap (so has every part after the end of
/// `caps`).
///
/// In the sharing of width a cap stops growth and does nothing else (that
/// a capped part prefers no more than its cap is its measurement's doing,
/// `Child::cap_width`, before any width is shared). A part that grows is given no
/// more than its cap, and what it leaves is shared among the other parts
/// that grow, by their growth, as if the capped part were not growing. When
/// every part that grows is at its cap, the rest of the surplus stays
/// unallocated, as when no part grows. A part whose width without growth is
/// already at or above its cap does not grow and is not made narrower: a
/// shortage is shared by weight and floors alone.
///
/// Two parts that prefer 60 and 40 and grow equally, in 300. Without a cap
/// each takes 100 of the surplus of 200. With the first capped at 100 it
/// takes 40, and the second takes the other 160:
///
/// ```
/// use household_layout::{WidthCapacity, allocate_with_growth_capped};
///
/// let capacities = [
///     WidthCapacity { preferred: 60.0, minimum: 20.0, weight: 1.0 },
///     WidthCapacity { preferred: 40.0, minimum: 20.0, weight: 1.0 },
/// ];
/// assert_eq!(
///     allocate_with_growth_capped(300.0, &capacities, &[1.0, 1.0], &[100.0]),
///     Ok(vec![100.0, 200.0]),
/// );
/// // Both capped: 40 of the room is nobody's.
/// assert_eq!(
///     allocate_with_growth_capped(300.0, &capacities, &[1.0, 1.0], &[100.0, 160.0]),
///     Ok(vec![100.0, 160.0]),
/// );
/// // A cap below what the part has without growth does not narrow it.
/// assert_eq!(
///     allocate_with_growth_capped(300.0, &capacities, &[1.0, 0.0], &[50.0]),
///     Ok(vec![60.0, 40.0]),
/// );
/// ```
pub fn allocate_with_growth_capped(
    available: f32,
    capacities: &[WidthCapacity],
    grows: &[f32],
    caps: &[f32],
) -> Result<Vec<f32>, AllocationError> {
    share(available, 0.0, capacities, grows, caps)
}

/// The width allocated to one child alone, by the same rule as to several
/// (`allocate_with_growth`), which returns one width per capacity. Were it
/// to return none, the child would have no width, and its plan fails as for
/// invalid input rather than laying out at a width nobody allocated.
pub fn allocate_one(
    available: f32,
    capacity: WidthCapacity,
    grow: f32,
) -> Result<f32, AllocationError> {
    allocate_one_capped(available, capacity, grow, f32::INFINITY)
}

/// As [`allocate_one`], with a cap on what growth gives the child
/// (`allocate_with_growth_capped`).
pub fn allocate_one_capped(
    available: f32,
    capacity: WidthCapacity,
    grow: f32,
    cap: f32,
) -> Result<f32, AllocationError> {
    allocate_with_growth_capped(available, &[capacity], &[grow], &[cap])?
        .first()
        .copied()
        .ok_or(AllocationError::InvalidInput)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capacity(preferred: f32, minimum: f32, weight: f32) -> WidthCapacity {
        WidthCapacity {
            preferred,
            minimum,
            weight,
        }
    }

    const GOOD: WidthCapacity = WidthCapacity {
        preferred: 100.0,
        minimum: 40.0,
        weight: 1.0,
    };

    #[test]
    fn every_kind_of_bad_room_is_invalid_input() {
        for room in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
            assert_eq!(
                allocate_width(room, &[GOOD]),
                Err(AllocationError::InvalidInput),
                "room {room}"
            );
        }
        // Unbounded room is a question allocate_with_growth answers; a room
        // that is not a number is not.
        assert_eq!(
            allocate_with_growth(f32::NAN, &[GOOD], &[0.0]),
            Err(AllocationError::InvalidInput)
        );
        assert_eq!(
            allocate_with_growth(-1.0, &[GOOD], &[0.0]),
            Err(AllocationError::InvalidInput)
        );
    }

    #[test]
    fn every_kind_of_bad_capacity_is_invalid_input() {
        let bad = [
            ("preferred NaN", capacity(f32::NAN, 40.0, 1.0)),
            ("preferred infinite", capacity(f32::INFINITY, 40.0, 1.0)),
            ("minimum NaN", capacity(100.0, f32::NAN, 1.0)),
            ("minimum infinite", capacity(100.0, f32::INFINITY, 1.0)),
            ("minimum negative", capacity(100.0, -1.0, 1.0)),
            ("preferred below minimum", capacity(30.0, 40.0, 1.0)),
            ("weight NaN", capacity(100.0, 40.0, f32::NAN)),
            ("weight infinite", capacity(100.0, 40.0, f32::INFINITY)),
            ("weight negative", capacity(100.0, 40.0, -1.0)),
        ];
        for (what, bad) in bad {
            // A bad capacity spoils the allocation wherever it stands.
            assert_eq!(
                allocate_width(1000.0, &[GOOD, bad]),
                Err(AllocationError::InvalidInput),
                "{what}"
            );
            assert_eq!(
                allocate_with_growth(1000.0, &[GOOD, bad], &[0.0, 0.0]),
                Err(AllocationError::InvalidInput),
                "{what}"
            );
            assert_eq!(
                allocate_one(1000.0, bad, 0.0),
                Err(AllocationError::InvalidInput),
                "{what}"
            );
        }
        // In unbounded room only the widths are checked, finite and not
        // negative.
        for bad in [
            capacity(f32::NAN, 40.0, 1.0),
            capacity(f32::INFINITY, 40.0, 1.0),
            capacity(100.0, f32::NAN, 1.0),
            capacity(100.0, -1.0, 1.0),
        ] {
            assert_eq!(
                allocate_with_growth(f32::INFINITY, &[GOOD, bad], &[0.0, 0.0]),
                Err(AllocationError::InvalidInput)
            );
        }
    }

    #[test]
    fn no_fit_says_what_was_required_and_what_there_was() {
        // Each part's least: 40 for weight 1, 100 for weight 0.
        let capacities = [GOOD, capacity(100.0, 40.0, 0.0), GOOD];
        let expected = Err(AllocationError::NoFit {
            required: 180.0,
            available: 179.0,
        });
        assert_eq!(allocate_width(179.0, &capacities), expected);
        assert_eq!(
            allocate_with_growth(179.0, &capacities, &[1.0, 1.0, 1.0]),
            expected
        );
        assert_eq!(
            allocate_one(39.0, GOOD, 0.0),
            Err(AllocationError::NoFit {
                required: 40.0,
                available: 39.0,
            })
        );
        // Exactly the least fits, each part at its least.
        assert_eq!(
            allocate_width(180.0, &capacities),
            Ok(vec![40.0, 100.0, 40.0])
        );
    }

    #[test]
    fn a_requirement_fits_within_the_tolerance_and_not_beyond_it() {
        let available = 100.0;
        let inside = available + FIT_EPSILON / 2.0;
        let outside = available + 2.0 * FIT_EPSILON;
        let fixed = |width: f32| capacity(width, width, 1.0);
        // Just inside: it fits, and the part keeps its width, as it cannot
        // give any up.
        assert_eq!(
            allocate_width(available, &[fixed(inside)]),
            Ok(vec![inside])
        );
        // Just outside: it does not.
        assert_eq!(
            allocate_width(available, &[fixed(outside)]),
            Err(AllocationError::NoFit {
                required: outside,
                available,
            })
        );
    }

    #[test]
    fn a_room_is_shared_with_its_gaps() {
        // Three parts that prefer 100 and can work in 40, gaps of 10: they
        // need 140 and prefer 320.
        let parts = [GOOD, GOOD, GOOD];
        assert_eq!(
            share(139.0, 10.0, &parts, &[], &[]),
            Err(AllocationError::NoFit {
                required: 140.0,
                available: 139.0,
            })
        );
        assert_eq!(
            share(140.0, 10.0, &parts, &[], &[]),
            Ok(vec![40.0, 40.0, 40.0])
        );
        assert_eq!(
            share(200.0, 10.0, &parts, &[], &[]),
            Ok(vec![60.0, 60.0, 60.0])
        );
        assert_eq!(
            share(320.0, 10.0, &parts, &[], &[]),
            Ok(vec![100.0, 100.0, 100.0])
        );
        assert_eq!(
            share(350.0, 10.0, &parts, &[0.0, 0.0, 1.0], &[]),
            Ok(vec![100.0, 100.0, 130.0])
        );
        // The gaps alone are a need like any other.
        let nothing = capacity(0.0, 0.0, 1.0);
        assert_eq!(
            share(19.0, 10.0, &[nothing, nothing, nothing], &[], &[]),
            Err(AllocationError::NoFit {
                required: 20.0,
                available: 19.0,
            })
        );
        assert_eq!(
            share(20.0, 10.0, &[nothing, nothing, nothing], &[], &[]),
            Ok(vec![0.0, 0.0, 0.0])
        );
    }

    #[test]
    fn a_need_that_fits_by_the_tolerance_gives_every_part_its_least() {
        let parts = [GOOD, capacity(100.0, 40.0, 0.0)];
        let room = 150.0 - FIT_EPSILON / 2.0;
        assert_eq!(share(room, 10.0, &parts, &[], &[]), Ok(vec![40.0, 100.0]));
    }

    #[test]
    fn a_length_fits_its_room_within_the_tolerance() {
        assert!(fits(100.0, 100.0));
        assert!(fits(100.0 + FIT_EPSILON / 2.0, 100.0));
        assert!(!fits(100.0 + 2.0 * FIT_EPSILON, 100.0));
        assert!(fits(1.0e30, f32::INFINITY));
        assert!(!fits(f32::NAN, 100.0));
        assert!(!fits(100.0, f32::NAN));
    }

    #[test]
    fn nothing_to_share_is_an_empty_allocation() {
        assert_eq!(allocate_width(0.0, &[]), Ok(vec![]));
        assert_eq!(allocate_with_growth(f32::INFINITY, &[], &[]), Ok(vec![]));
    }
}
