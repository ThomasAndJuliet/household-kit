// SPDX-License-Identifier: GPL-3.0-only

//! How a part is measured: its structure's measurement, then the adjustments
//! its builders declared, in order, by one interpreter, and last its floor
//! and its cap of width, by one rule. A leaf to which one of these gives
//! another width to prefer is asked its height there (`Child::query`).

use crate::allocation::fits;
use crate::part::{Child, Leaf, LeafHeight, Structure, is_amount};
use crate::{
    Host, Level, Measured, Offer, Sides, Size, WidthCapacity, finite_size, validate_measurement,
};
use std::rc::Rc;

/// A caller's measurement of a child, in place of its own.
pub(crate) type SizeQuery<'a, H> = Rc<dyn Fn(Level, &<H as Host>::Context) -> Measured + 'a>;
/// A caller's preferred width, given the measurement so far.
pub(crate) type PreferredWidth<'a, H> =
    Rc<dyn Fn(Level, &<H as Host>::Context, Measured) -> f32 + 'a>;
/// A caller's useful width floor, given the preferred size so far.
pub(crate) type MinimumWidth<'a, H> = Rc<dyn Fn(Level, &<H as Host>::Context, Size) -> f32 + 'a>;

/// One change a builder declares to how a child is measured. A child keeps
/// these in `Child::adjustments` in the order the builders were called, and
/// `Child::measure_adjusted` applies them in that order to the measurement
/// its structure gives (`Child::base_measurement`).
///
/// Before these were data, each builder took the child's measuring closure
/// and wrapped it in another, and the list below is exactly those closures,
/// each kept as the values it captured:
///
/// - The constructors built the first closure from the structure: a leaf
///   measured itself with unbounded room (`Child::leaf`); forms asked the
///   form selected at the level (`Child::forms`); a composition summed or
///   stacked its children (`Child::row`, `Child::row_top`,
///   `Child::column`, `Child::wrap`, and the column that `fill_width` and
///   `fixed_dimensions` put a child in); a frame added its padding to its
///   content's measurement (`Child::frame`). That is now
///   `base_measurement`, which is a `match` on the structure and nothing else.
/// - `with_measurement` replaced the closure with the caller's
///   (`Replaced`). household-widgets' `spacer` and its inline and formula
///   content use it.
/// - `round_width_up` wrapped it, capturing nothing (`RoundWidthUp`).
/// - `preferred_width_with` wrapped it, capturing the caller's function;
///   `preferred_width` passes a function that returns its number
///   (`PreferredWidth`).
/// - `minimum_width_with` wrapped it, capturing the caller's function and,
///   when the child was a leaf, the leaf to measure at the floor;
///   `minimum_width` passes a function that ignores the context
///   (`MinimumWidth`). The interpreter now reads the leaf from the structure,
///   which never changes after a child is built.
/// - `fixed_dimensions` wrapped the closure of the column it puts the child
///   in, capturing the width and height (`FixedDimensions`).
/// - `ranged_leaf` (household-widgets' `scroll_child_with_minimum`) wrapped
///   the new leaf's closure, capturing the caller's floor and the leaf to
///   measure at it (`ViewportFloor`); `scroll_child` passes a function that
///   returns its size. The leaf now holds both, as its content and its
///   declared range of heights, and the interpreter reads them from it.
/// - `Child::new` received the first closure and `Child`'s `Clone` shared
///   it; they now start and copy the list.
///
/// Nothing else built, replaced or wrapped it. A typical caller declares a
/// leaf's floors, then rounding, then a preferred width, as a menu row does:
/// `child(view).minimum_width_with(..).round_width_up().preferred_width(..)`.
///
/// Why the order matters: each adjustment acts on the measurement as the
/// ones before it left it. Take a leaf that measures 5 wide, given a
/// minimum width of 7.5, then rounded up, then a preferred width of 3. The
/// minimum width makes the minimum 7.5 and raises the preferred width to
/// 7.5; rounding up makes both 8; the preferred width of 3 is below the
/// minimum it finds, so the preferred width stays 8. Rounding up first
/// would have rounded 5 and left both at 7.5: the fraction the rounding was
/// declared to remove. household-widgets' `layout_measuring_tests.rs`
/// builds every pair of adjustments whose order changes the result both
/// ways round.
pub(crate) enum Adjustment<'a, H: Host> {
    /// The caller's measurement in place of everything before it. The structure's
    /// own measurement and the adjustments declared earlier are not consulted:
    /// `with_measurement` empties the list before recording this, so a
    /// replacement is always the first entry, and the interpreter never looks
    /// behind one. A leaf's view is so not asked for a replacement
    /// (`ViewAsked::NotAsked`). It is asked by what is declared after: an
    /// adjustment, a floor or a cap that gives the leaf another width to
    /// prefer than the replacement's asks the view its height there, as it
    /// does of any leaf (`Child::query`).
    Replaced(SizeQuery<'a, H>),
    /// Round the preferred and the minimum width up to whole pixels.
    RoundWidthUp,
    /// The caller's preferred width, given the measurement so far. Never
    /// below the minimum width; not a finite nonnegative number: invalid.
    PreferredWidth(PreferredWidth<'a, H>),
    /// The caller's useful width floor, given the preferred size so far. A
    /// leaf with no intrinsic width is measured at the floor.
    MinimumWidth(MinimumWidth<'a, H>),
    /// Exact dimensions, each raised to the minimum measured so far.
    FixedDimensions {
        width: Option<f32>,
        height: Option<f32>,
    },
    /// A leaf's floor when it takes a range of heights
    /// (`LeafHeight::Range`), measured by the caller with the same context
    /// and no width given (`MinimumQuery`),
    /// and the leaf to measure at that floor when it has no intrinsic size.
    /// Along an axis in which the leaf is a boundary (`Child::boundary`) the
    /// floor is its measurement and the leaf is not measured for it.
    /// Elsewhere the leaf prefers, in each direction, the larger of its
    /// content's and its floor's: so a floor wider than the content gives
    /// the leaf another width to prefer, with the height its content has
    /// at the content's own width, and nothing is asked. It is the one
    /// entry that moves a preferred width without the question of
    /// `Child::query`.
    /// Both are the leaf's own: this entry holds no copy, only its place in
    /// the list. `ranged_leaf` records it first on the leaf it builds, and
    /// `with_measurement` discards it with the rest of the list while the
    /// leaf still takes a range: its plan is still offered height down to
    /// its floor, but its measurement is the replacement's, and it is a
    /// boundary along neither axis (`Child::boundary`).
    ViewportFloor,
}

// Written by hand: the callbacks are `Rc`s, and a derived `Clone` would ask
// for `H: Clone`.
impl<H: Host> Clone for Adjustment<'_, H> {
    fn clone(&self) -> Self {
        match self {
            Self::Replaced(query) => Self::Replaced(query.clone()),
            Self::RoundWidthUp => Self::RoundWidthUp,
            Self::PreferredWidth(preferred) => Self::PreferredWidth(preferred.clone()),
            Self::MinimumWidth(minimum) => Self::MinimumWidth(minimum.clone()),
            Self::FixedDimensions { width, height } => Self::FixedDimensions {
                width: *width,
                height: *height,
            },
            Self::ViewportFloor => Self::ViewportFloor,
        }
    }
}

/// Whether a leaf's own view has been asked for any of the measurement the
/// leaf has so far.
///
/// A leaf's measurement ordinarily begins with what its view answers with
/// no room (`Child::base_measurement`). A leaf whose measurement its caller
/// replaced (`Child::with_measurement`) begins with the caller's numbers,
/// and its view is not asked for them; it is asked only if a later
/// declaration gives the leaf another width to prefer, since the height at
/// that width is the view's to say (`Child::at_its_width`). The rule for a
/// leaf's least height under a cap reads this
/// (`Child::least_height_at_its_cap`): a measurement no part of which is the
/// view's is the caller's whole, and no question to the view is added to it.
///
/// A part made of parts has no view. Its measurement is its structure's,
/// which is said here as `Asked`, and nothing reads it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewAsked {
    /// The view answered some of the measurement: its first size, or its
    /// height at a width that a declaration gave it.
    Asked,
    /// The measurement is its caller's replacement and what was declared
    /// after it, none of which asked the view; or it is the floor of a
    /// leaf that is a boundary, whose content measuring does not ask
    /// (`Adjustment::ViewportFloor`).
    NotAsked,
}

/// A measurement on its way through the adjustments, with whether the
/// part's view has been asked for any of it.
#[derive(Clone, Copy)]
struct Adjusted {
    measured: Measured,
    view: ViewAsked,
}

impl Adjusted {
    /// A measurement that the part's view, or its structure, answered.
    fn asked(measured: Measured) -> Self {
        Self {
            measured,
            view: ViewAsked::Asked,
        }
    }

    /// Another measurement of the same part, for which nothing more was
    /// asked.
    fn with(self, measured: Measured) -> Self {
        Self { measured, ..self }
    }

    /// The same part as no size (`Measured::INVALID`).
    fn none(self) -> Self {
        self.with(Measured::INVALID)
    }
}

/// A part to be measured at a level, in one room or in several
/// (`Child::asked`): a leaf is asked its size once, whatever the rooms.
pub(crate) struct Asked<'c, 'a, H: Host> {
    part: &'c Child<'a, H>,
    level: Level,
    context: &'c H::Context,
    /// The measurement of its whole box, where the room beside it has no say in
    /// that: of a leaf, and of a part that is hidden or invalid.
    whole: Option<Measured>,
}

impl<H: Host> Asked<'_, '_, H> {
    /// What the part takes of its holder's width with `room` beside it
    /// (`Child::measured_in`).
    ///
    /// A leaf that prefers to be narrower than what would hang over hangs over
    /// nothing: nothing of it would be seen, and its box would have to be wider
    /// than it is.
    pub(crate) fn in_room(&self, room: Sides) -> Measured {
        let (part, level) = (self.part, self.level);
        let Some(mut measured) = self.whole else {
            let room = part.room_it_uses(level, room);
            return part.measured_whole(level, self.context, room).measured;
        };
        let over = part.reach(level).sides().within(room).x();
        let is_wider = measured.preferred.width >= over;
        if over > 0.0 && is_wider && validate_measurement(measured).is_ok() {
            measured.preferred.width -= over;
            measured.minimum.width = (measured.minimum.width - over).max(0.0);
        }
        measured
    }
}

impl<'a, H: Host> Child<'a, H> {
    /// This child's preferred and useful minimum size at `level`: zero when
    /// it is hidden there, NaN when it is invalid, and otherwise its structure's
    /// measurement with its adjustments applied in order, and then its
    /// floor and its cap of width (`between_floor_and_cap`).
    ///
    /// **A leaf's measured height is its height at its measured width.**
    /// A leaf is first asked its size with no room, and answers the width
    /// it prefers and its height at that width. A declaration can then
    /// give it another width to prefer: the older least width where that
    /// is more than the leaf prefers (`Child::minimum_width`), a preferred
    /// width (`Child::preferred_width`), rounding up to whole pixels
    /// where the width was not whole (`Child::round_width_up`), and a cap
    /// below what it prefers (`Child::cap_width`); a floor
    /// (`Child::shrinks_to`) is never more than what a leaf prefers, so
    /// it does only together with one of these, or on a leaf that
    /// answered an unbounded width. A view whose height depends on its
    /// width, as a text that wraps and anything that holds one, has
    /// another height there. So after each such
    /// declaration the leaf is asked once more, its size in the width it
    /// now prefers with no bound on its height, and the height it answers
    /// is the height it measures (`at_its_width`). The width of one
    /// question is never paired with the height of another.
    ///
    /// That is said of an ordinary leaf. A leaf that takes a range of
    /// heights (`Child::ranged_leaf`) has besides a floor of its own, a
    /// size its caller measured, and that floor does move the width the
    /// leaf prefers: where the floor is wider than the content, the leaf
    /// prefers the floor's width (`Adjustment::ViewportFloor`). It is not
    /// asked its height there. It prefers the higher of its content's
    /// height, which is the content's at the content's own width, and
    /// its floor's; a width is paired there with the height of another,
    /// and the height is never less than the leaf can be. The
    /// declarations above ask such a leaf as they ask any other
    /// (`asked_at_its_width`).
    ///
    /// **Its least height is its height at the greatest width it may be
    /// given.** The engine takes a leaf's height not to rise with its
    /// width: a text that wraps is lowest where it is widest, and a box
    /// of one height is the same everywhere. Under a cap the greatest
    /// width is the cap, and the least height is the height there: for a
    /// leaf that prefers its cap that is the height it prefers, so it has
    /// one height, least and preferred; a leaf that prefers less than its
    /// cap is asked once more, its size at the cap
    /// (`least_height_at_its_cap`). A leaf with no cap may be given any
    /// width, and its least height is the lowest it has answered
    /// (`asked_at_its_width`): its height in unbounded room, which is the
    /// first thing it was asked, or lower where a width it was asked in
    /// since gave a lower one. The least height says nothing of the
    /// height a leaf has at the width it is given, which is asked when it
    /// is planned.
    ///
    /// **A leaf that answers wider than the width declared for it, or no
    /// size there, is invalid** (`asked_at_its_width`), as a part is that
    /// was declared so (`Child::invalid_unless`) or was given a length
    /// that is none.
    ///
    /// **No size is one value**, `Measured::INVALID`: none of its four
    /// numbers is a number. It is not one number of the four marked,
    /// since a holder reads of a part only the numbers it needs (of a
    /// part of weight 0 never the least width, `WidthCapacity::least`),
    /// and none of them may be one to plan with. A part that is no size
    /// stays none whatever is declared after (`changed`).
    ///
    /// **It is made that value where it enters** (`Measured::entered`).
    /// What comes from outside the engine is a leaf's answer to its first
    /// question and a measurement a caller gave in place of one
    /// (`Child::with_measurement`). Either with a number that is not a
    /// number, or is negative, is the one value from there on, and not
    /// the numbers it came as with one of them wrong: so a width declared
    /// after for a leaf that answered no width does not make a size of
    /// it, and a column round such a leaf adds up a height that is none.
    /// An unbounded number is not one of these. It says that the part
    /// fills (`leaf_without_width`).
    ///
    /// **What holds a part that is no size is no size**, by its own
    /// arithmetic or by its own check. A row adds its parts' widths, a
    /// column their heights and a wrap the widths they prefer, so each
    /// has a number that is none; a frame and a scroller check their one
    /// part's measurement and are the one value round a part that is not
    /// a valid size (`Frame::measure`, `Scroller::measure`); a family of
    /// forms is the form it shows; an own root is none where its first
    /// or its last stage is. Whoever plans a part checks the whole of its
    /// measurement first (`validate_measurement`), so nothing is planned
    /// with such a part shown in it, and the failure names what holds
    /// the part.
    ///
    /// That is of the part that holds it, and not of everything further
    /// out. A row, a column and a wrap are none in the numbers they add
    /// and not in those of which they take the largest, where a number
    /// that is none is passed over (`f32::max`). So a column in a row,
    /// which has no heights, and a row in a column, which has no widths,
    /// leave what holds them a size, and so does a length given to a
    /// part in the direction it had none (`Child::fixed_dimensions`).
    /// Such a part measures as a size and is refused when its parts are
    /// planned. An own root does not measure the stages between its
    /// first and its last, and passes over a stage that is refused, to
    /// the stages after it.
    ///
    /// A leaf for which no width is declared is as it answered. That
    /// includes a leaf whose view only fills its width, which answers no
    /// width at all and the height it has at none: nothing has said how
    /// wide it is. A part made of parts is not asked anything; its parts
    /// were each measured so, and its own height at another width than
    /// the one it prefers is asked when it is planned.
    ///
    /// **A leaf whose measurement its caller replaced is not asked for
    /// it** (`Child::with_measurement`): the replacement is the leaf's
    /// measurement whole, its least height with it, under a cap too,
    /// also a cap of exactly the width it prefers. Its view is asked
    /// when a declaration after the replacement gives the leaf another
    /// width to prefer, and from there on everything above is true of
    /// it as of any other leaf: its preferred height is the one its view
    /// answers at that width, its least height the lower of the
    /// replacement's and that, and under a cap its height at the cap.
    ///
    /// It is the whole of the part's box, as nothing is said here of a room
    /// beside it (`measured_in`).
    pub fn query(&self, level: Level, context: &H::Context) -> Measured {
        self.measured_in(level, context, Sides::NONE)
    }

    /// The part's measurement to a holder that has `room` beside it
    /// (`crate::overhang`): `query`'s, less what hangs over that room. Its
    /// widths are the ones the holder shares out and adds up, and
    /// `plan_across` is given one of them with the same room.
    ///
    /// **A width that was declared** for a leaf is of its box, since it is its
    /// view that is laid out in it. One declared for a part made of parts is of
    /// what the part takes of its holder: a column that was said to be 200 wide
    /// is as wide as one beside it that was, whatever hangs over in either.
    pub fn measured_in(&self, level: Level, context: &H::Context, room: Sides) -> Measured {
        self.asked(level, context).in_room(room)
    }

    /// This part, to be measured in one room or in several
    /// (`Asked::in_room`).
    pub(crate) fn asked<'c>(&'c self, level: Level, context: &'c H::Context) -> Asked<'c, 'a, H> {
        let is_a_leaf = matches!(self.structure, Structure::Leaf(_));
        let whole = if self.is_hidden(level) {
            Some(Measured {
                preferred: Size::ZERO,
                minimum: Size::ZERO,
            })
        } else if self.invalid {
            // An invalid child has no valid size (`invalid_unless`).
            Some(Measured::INVALID)
        } else if is_a_leaf {
            Some(self.measured_whole(level, context, Sides::NONE).measured)
        } else {
            None
        };
        Asked {
            part: self,
            level,
            context,
            whole,
        }
    }

    /// How far this part's box hangs over at `level`, where there is `room`
    /// beside it: as far as it reaches, and no further than the room.
    ///
    /// A leaf that prefers to be narrower than that hangs over nothing
    /// (`Asked::in_room`). `width` is what it is given of its holder's width: only
    /// one that is given less than that can be such a leaf, and is asked.
    pub(crate) fn over(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> Sides {
        let over = self.reach(level).sides().within(room);
        let may_be_narrower = width < over.x() && matches!(self.structure, Structure::Leaf(_));
        if may_be_narrower && self.query(level, context).preferred.width < over.x() {
            Sides::NONE
        } else {
            over
        }
    }

    /// The most that this part takes of its holder's width by its own wish, where
    /// it is given `width` and there is `room` beside it: its cap, which for a leaf
    /// is its box's, less what hangs over.
    pub(crate) fn cap_in(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> f32 {
        let cap = self.sharing.cap;
        if cap.is_finite() && matches!(self.structure, Structure::Leaf(_)) {
            (cap - self.over(level, context, width, room).x()).max(0.0)
        } else {
            cap
        }
    }

    /// The `room` beside this part as far as it is of use to it and to what is in
    /// it: none where nothing in it reaches anywhere.
    pub(crate) fn room_it_uses(&self, level: Level, room: Sides) -> Sides {
        if self.may_reach() {
            self.reach(level).used(room)
        } else {
            Sides::NONE
        }
    }

    /// The room beside the part that is `step` in this one (`Placed::index`), or
    /// beside the form that a family has at `level`, where this one has `room`
    /// beside it: what planning hands down, for a check that measures the parts of
    /// a tree by themselves (`measured_in`). A part of a wrap has all of the
    /// wrap's, as it has where it is alone in its line. The length at the end is
    /// less than nothing where a bar lies over the part.
    pub fn room_inside(&self, level: Level, step: usize, room: Sides) -> Sides {
        let room = self.room_it_uses(level, room);
        match &self.structure {
            Structure::Leaf(_) => Sides::NONE,
            Structure::Composition(composition) => composition.room_inside(level, step, room),
            Structure::Frame(frame) => frame.room_inside(level, room),
            Structure::Forms(_) | Structure::OwnRoot(_) => room,
            Structure::Scroller(scroller) => scroller.room_inside(level, room),
        }
    }

    /// The measurement of a part that is neither hidden nor declared
    /// invalid, as `Child::query` returns it, with whether its view was
    /// asked for any of it (`ViewAsked`): after its adjustments, and after
    /// its floor and its cap. `room` is the room beside a part made of parts,
    /// for those of its parts that hang over it.
    fn measured_whole(&self, level: Level, context: &H::Context, room: Sides) -> Adjusted {
        let adjusted = self.measure_adjusted(&self.adjustments, level, context, room);
        self.between_floor_and_cap(adjusted, level, context)
    }

    /// The last step of measuring: the part's floor and its cap of width
    /// (`Child::shrinks_to`, `Child::cap_width`), resolved together on
    /// `measured`, which is its measurement after every adjustment
    /// (`adjusted`, which has with it whether the part's view has been
    /// asked, `ViewAsked`). A part that declares neither is measured as
    /// `measured`, and so is one whose measurement is none: neither
    /// declaration makes a width of what is not one.
    ///
    /// The two are declarations and not adjustments, so that the order in
    /// which they and the adjustments are said does not matter, and so that
    /// one rule says how they meet. With `least` and `preferred` the widths
    /// of `measured`:
    ///
    /// - what the part *needs* is `least` where it is made of parts (a
    ///   composition, a frame, forms, an own root, a scroller): its least
    ///   width as measured and adjusted, which neither declaration here
    ///   goes below. With no adjustment that is what its parts need. The
    ///   older declaration of a least width (`Child::minimum_width`) is an
    ///   adjustment, so on such a part it has already replaced that
    ///   number, up or down, and the number it left stands as the need. A
    ///   leaf needs nothing, since its `least` is only what it said of
    ///   itself, by that older declaration or by none, which a floor and a
    ///   cap are declared to replace;
    /// - its *floor* is the one declared, or `least` where none is;
    /// - its least width is the larger of what it needs and the smallest of
    ///   its floor, `preferred` and its cap: a floor is never more than
    ///   what the part prefers, and a floor above the cap is the cap;
    /// - it prefers the smaller of `preferred` and its cap, and no less
    ///   than that least width.
    ///
    /// So a label 300 wide with a floor of 160 can be 160 and prefers 300;
    /// capped at 150 it is 150 and no other width; a column that needs 50
    /// and prefers 300, with a floor of 200 and a cap of 150, is 150; and
    /// a column that needs 200 keeps 200 under a cap of 150, which
    /// `Problem::CapBelowLeast` reports, and so does a column that needs
    /// 50 and was given an older least width of 200. The heights of a
    /// part made of parts are as measured: the height it has at another
    /// width is asked when it is planned. A leaf that the cap gives
    /// another width to prefer is asked its height there (`Child::query`,
    /// `at_its_width`), and last, a leaf with a cap has its least height
    /// from the cap (`least_height_at_its_cap`).
    ///
    /// A leaf with no width of its own (`leaf_without_width`) has the
    /// smaller of its floor and its cap as its width, and is asked its
    /// height there (`measured_at_width`), as the older declaration of a
    /// least width does (`Adjustment::MinimumWidth`).
    ///
    /// A declared floor that is no length makes the part no size
    /// (`Measured::INVALID`).
    ///
    /// What is returned says, with the measurement, whether the part's
    /// view has been asked for any of it by now: as `adjusted` said, or
    /// asked here where the cap or the floor gave a leaf another width.
    fn between_floor_and_cap(
        &self,
        adjusted: Adjusted,
        level: Level,
        context: &H::Context,
    ) -> Adjusted {
        let mut measured = adjusted.measured;
        let cap = self.sharing.cap;
        if self.floor.is_none() && cap == f32::INFINITY {
            return adjusted;
        }
        // A width that is no number, or is negative, is no width; an
        // unbounded one is a leaf's that has no width of its own.
        let is_width = |width: f32| width >= 0.0;
        if !is_width(measured.minimum.width) || !is_width(measured.preferred.width) {
            return adjusted;
        }
        let declared = match &self.floor {
            None => None,
            Some(floor) => {
                let floor = floor(level, context);
                if !is_amount(floor) {
                    return adjusted.none();
                }
                Some(floor)
            }
        };
        if let Some(native) = self.leaf_without_width(measured) {
            // One of the two is declared, so this is a length.
            let width = declared.map_or(cap, |floor| floor.min(cap));
            let asked = Self::measured_at_width(native, level, context, measured, width);
            return asked.with(self.least_height_at_its_cap(asked, level, context));
        }
        let needs = match &self.structure {
            Structure::Leaf(_) => 0.0,
            Structure::Composition(_)
            | Structure::Frame(_)
            | Structure::Forms(_)
            | Structure::OwnRoot(_)
            | Structure::Scroller(_) => measured.minimum.width,
        };
        let floor = declared.unwrap_or(measured.minimum.width);
        let least = needs.max(floor.min(measured.preferred.width).min(cap));
        let preferred = measured.preferred.width;
        measured.minimum.width = least;
        measured.preferred.width = preferred.min(cap).max(least);
        let adjusted = self.at_its_width(preferred, adjusted.with(measured), level, context);
        adjusted.with(self.least_height_at_its_cap(adjusted, level, context))
    }

    /// `adjusted`, this part's measurement between its floor and its cap,
    /// with the least height a leaf has under a cap, which is its height
    /// at the cap (`Child::query` has the rule and its reason). The two
    /// cases, as they are done here:
    ///
    /// - A leaf measured at its cap (it prefers exactly the cap) has
    ///   there the height it prefers, and that is its least height.
    ///   Nothing is asked.
    /// - A leaf that prefers less than its cap is asked its size at the
    ///   cap, with no bound on its height, and the height it answers is
    ///   its least height; never more than the height it prefers, which
    ///   a view whose height does not rise with its width does not
    ///   answer. A leaf that answers wider than its cap there, or no
    ///   size, is invalid, as wherever a leaf is asked in a width
    ///   (`asked_at_its_width`).
    ///
    /// It is one question more for each capped leaf that prefers less
    /// than its cap, each time the leaf is measured. What reads the
    /// least height is a fixed height, which is no less than it
    /// (`Child::fixed_dimensions`): round a capped text it is raised to
    /// what the text needs at its cap.
    ///
    /// Left as measured: a part made of parts, which has no view to ask;
    /// a part with no cap; a leaf that takes a range of heights
    /// (`LeafHeight::Range`), whose least height is its floor and no
    /// height of its content; and a measurement with a number that is no
    /// length, for whoever reads it to refuse.
    ///
    /// Left as measured too: a leaf whose view has not been asked for any
    /// of `adjusted` (`ViewAsked::NotAsked`). Its measurement is its
    /// caller's whole (`Child::with_measurement`), both heights with it,
    /// and neither is a height its view answered: so the least height is
    /// not set to the preferred one where the leaf prefers exactly its
    /// cap, and its view is not asked at the cap where it prefers less.
    /// The caller said what the leaf's least height is. A replaced leaf
    /// that a declaration has since given another width was asked its
    /// height there, so its heights are its view's, and it comes under
    /// the two cases above like any other leaf.
    fn least_height_at_its_cap(
        &self,
        adjusted: Adjusted,
        level: Level,
        context: &H::Context,
    ) -> Measured {
        let mut measured = adjusted.measured;
        let cap = self.sharing.cap;
        let Structure::Leaf(Leaf {
            content,
            height: LeafHeight::Floor,
        }) = &self.structure
        else {
            return measured;
        };
        if !cap.is_finite() || !finite_size(measured.preferred) || !finite_size(measured.minimum) {
            return measured;
        }
        if adjusted.view == ViewAsked::NotAsked {
            return measured;
        }
        if measured.preferred.width == cap {
            measured.minimum.height = measured.preferred.height;
            return measured;
        }
        let answered = H::size(
            content,
            level,
            context,
            Offer::NeededHeight(Size::new(cap, f32::INFINITY)),
        );
        if !finite_size(answered) || !fits(answered.width, cap) {
            return Measured::INVALID;
        }
        measured.minimum.height = answered.height.min(measured.preferred.height);
        measured
    }

    /// This part's leaf, where it is a leaf that `measured` shows to have
    /// no width of its own: it prefers an unbounded width, as a native box
    /// that fills its width does, and its heights are lengths. Such a leaf
    /// is given a width by a declaration (a floor, a cap, the older least
    /// width) and asked its height there (`measured_at_width`). Only a
    /// leaf can be asked.
    fn leaf_without_width(&self, measured: Measured) -> Option<&Leaf<'a, H>> {
        let native = match &self.structure {
            Structure::Leaf(leaf) => Some(leaf),
            Structure::Composition(_)
            | Structure::Frame(_)
            | Structure::Forms(_)
            | Structure::OwnRoot(_)
            | Structure::Scroller(_) => None,
        };
        native.filter(|_| {
            measured.preferred.width == f32::INFINITY
                && is_amount(measured.preferred.height)
                && is_amount(measured.minimum.height)
        })
    }

    /// The measurement of a leaf with no width of its own
    /// (`leaf_without_width`) when a declaration gives it `width`: `width`
    /// is what it prefers and the least it can be, and it is asked its
    /// height there (`asked_at_its_width`). The declared width is the only
    /// finite offer there is: never an arbitrary window or probe width.
    fn measured_at_width(
        leaf: &Leaf<'a, H>,
        level: Level,
        context: &H::Context,
        mut measured: Measured,
        width: f32,
    ) -> Adjusted {
        measured.preferred.width = width;
        measured.minimum.width = width;
        Self::asked_at_its_width(leaf, level, context, measured)
    }

    /// `adjusted`, the measurement of this part after a declaration that
    /// may have given it another width to prefer than `preferred_before`,
    /// with its heights those it has at that width: the rule of
    /// `Child::query` for one declaration. Where the part is a leaf and
    /// the width it prefers is no longer `preferred_before`, the leaf is
    /// asked (`asked_at_its_width`), and the measurement is from then on
    /// one its view was asked for. Otherwise `adjusted` is returned as it
    /// is.
    ///
    /// Three kinds of part are not asked. A part made of parts has no
    /// view to ask. A leaf that is a boundary (`Child::boundary`) measures
    /// as its floor along the axes it grows in, and its content is not
    /// asked while it is measured: what its content needs in a width is
    /// asked when it is planned. And a measurement with a width or a
    /// height that is no length is left as it is, for whoever reads it to
    /// refuse.
    fn at_its_width(
        &self,
        preferred_before: f32,
        adjusted: Adjusted,
        level: Level,
        context: &H::Context,
    ) -> Adjusted {
        let Structure::Leaf(leaf) = &self.structure else {
            return adjusted;
        };
        let measured = adjusted.measured;
        let lengths = [
            measured.preferred.width,
            measured.preferred.height,
            measured.minimum.width,
            measured.minimum.height,
        ];
        if !lengths.into_iter().all(is_amount) || self.boundary().any() {
            return adjusted;
        }
        if measured.preferred.width != preferred_before {
            return Self::asked_at_its_width(leaf, level, context, measured);
        }
        adjusted
    }

    /// `measured` with its heights from what `leaf` answers when it is
    /// asked its size in the width `measured` prefers, with no bound on
    /// the height: the question of `Child::query`, which has the rule and
    /// its reasons. What is done with the answer is said here.
    ///
    /// An ordinary leaf (`LeafHeight::Floor`) prefers the height it
    /// answers, and its least height is the lower of that and the least
    /// height it had. Under a cap that is set once more, when the floor
    /// and the cap are resolved (`least_height_at_its_cap`).
    ///
    /// A leaf that takes a range of heights (`LeafHeight::Range`) keeps
    /// its least height: that is its floor, which its caller measured and
    /// which is no height of its content. It prefers what its content
    /// needs in that width where that is more than the floor. A view that
    /// fills whatever height it is given needs none of its own, and such
    /// a leaf prefers its floor.
    ///
    /// A leaf that answers wider than the width it was asked in, or a
    /// size that is no size, is no size (`Measured::INVALID`): a width
    /// was declared for it that its view cannot be. It is one rule for a
    /// leaf that answered an unbounded width (`measured_at_width`) and
    /// for one that answered a width of its own.
    ///
    /// What is returned is a measurement the leaf's view was asked for
    /// (`ViewAsked::Asked`).
    fn asked_at_its_width(
        leaf: &Leaf<'a, H>,
        level: Level,
        context: &H::Context,
        mut measured: Measured,
    ) -> Adjusted {
        let width = measured.preferred.width;
        let answered = H::size(
            &leaf.content,
            level,
            context,
            Offer::NeededHeight(Size::new(width, f32::INFINITY)),
        );
        let floor = measured.minimum.height;
        let ranged = matches!(leaf.height, LeafHeight::Range { .. });
        let needed = if ranged && answered.height == f32::INFINITY {
            floor
        } else {
            answered.height
        };
        if !finite_size(Size::new(answered.width, needed)) || !fits(answered.width, width) {
            return Adjusted::asked(Measured::INVALID);
        }
        if ranged {
            measured.preferred.height = needed.max(floor);
        } else {
            measured.preferred.height = needed;
            measured.minimum.height = floor.min(needed);
        }
        Adjusted::asked(measured)
    }

    /// For a leaf with a cap whose measurement at `level` is no size: the
    /// width it answers at its cap, where that is wider than the cap. It
    /// is the question the rule puts to a leaf that its cap gives a width
    /// (`asked_at_its_width`), put for the number, which a measurement
    /// that is no size does not keep.
    ///
    /// None for a part made of parts and for a part with no cap; for a
    /// part declared invalid (`Child::invalid_unless`) and for a boundary
    /// (`Child::boundary`), whose views measuring asks nothing; and for a
    /// leaf that answers within its cap there, or no width at all. What
    /// is wrong with such a leaf is something else. A leaf can be no size
    /// for another reason and wider than its cap as well (a floor that is
    /// no length, a width below its cap that its view cannot be): it has
    /// this answer too, since its cap is below what it can be whatever
    /// else is wrong with it.
    ///
    /// None, too, for a leaf whose view measuring did not ask
    /// (`ViewAsked::NotAsked`): one whose measurement its caller replaced
    /// (`Child::with_measurement`) and that no declaration has given
    /// another width since. Its caller said what it measures, no size
    /// here, and the view was kept out of it. A replaced leaf whose cap
    /// is below what the replacement prefers was asked at the cap when it
    /// was measured, and has this answer like any other leaf. The leaf is
    /// measured once more here for that fact, which a measurement does
    /// not keep.
    ///
    /// So this asks no view that measuring did not ask. The question it
    /// puts, the leaf's size at its cap, is not always one that measuring
    /// put to that view. Measuring asks a leaf at its cap where the cap
    /// gives the leaf its width (`at_its_width`, `measured_at_width`) or
    /// where the leaf, measured as a size, prefers less than its cap
    /// (`least_height_at_its_cap`), and it comes to neither with a leaf
    /// that is no size by then. An ordinary leaf that prefers less than
    /// its cap and has a floor that is no length was asked its size with
    /// no room, was made no size at its floor, and was not asked at its
    /// cap; here it is, for the first time. That is meant: the report is
    /// of the cap, and whether a view is wider than its cap is a fact of
    /// the view, which a measurement that is no size for another reason
    /// does not hold.
    pub(crate) fn wider_than_its_cap(&self, level: Level, context: &H::Context) -> Option<f32> {
        let Structure::Leaf(leaf) = &self.structure else {
            return None;
        };
        let cap = self.sharing.cap;
        if !cap.is_finite() || self.invalid || self.boundary().any() {
            return None;
        }
        if self.measured_whole(level, context, Sides::NONE).view == ViewAsked::NotAsked {
            return None;
        }
        let answered = H::size(
            &leaf.content,
            level,
            context,
            Offer::NeededHeight(Size::new(cap, f32::INFINITY)),
        );
        Some(answered.width).filter(|width| is_amount(*width) && !fits(*width, cap))
    }

    /// What the child's structure measures at a level, before any adjustment. A
    /// leaf is measured by the host with unbounded room and offers that size
    /// as both its preferred and its minimum; forms measure the form selected
    /// at the level (zero if that form is hidden); a composition combines its
    /// visible children (`Composition::measure`); a frame adds its padding to
    /// its content's measurement (`Frame::measure`); an own root asks its
    /// first and its last stage (`OwnRoot`); a scroller is as its content
    /// across its way and has its ends along it (`Scroller::measure`).
    fn base_measurement(&self, level: Level, context: &H::Context, room: Sides) -> Measured {
        match &self.structure {
            Structure::Leaf(leaf) => {
                let size = H::size(
                    &leaf.content,
                    level,
                    context,
                    Offer::NeededHeight(Size::INFINITE),
                );
                // The answer enters here, and is one value where it is
                // no size (`Measured::entered`).
                Measured {
                    preferred: size,
                    minimum: size,
                }
                .entered()
            }
            Structure::Composition(composition) => composition.measure(level, context, room),
            Structure::Frame(frame) => frame.measure(level, context, room),
            Structure::Forms(forms) => forms.select(level).measured_in(level, context, room),
            Structure::OwnRoot(own) => own.measure(level, context, room),
            Structure::Scroller(scroller) => scroller.measure(level, context, self.sharing, room),
        }
    }

    /// The one interpreter of a child's measuring adjustments: the
    /// measurement after `adjustments` (a prefix of `self.adjustments`) have
    /// been applied, in order, to the structure's base measurement.
    ///
    /// The measurement after a list is its last adjustment applied to the
    /// measurement after the entries before it, and with no entries it is the
    /// base measurement. It is written from the last entry back, rather than
    /// as a loop from the base forward, so that each adjustment takes the
    /// earlier measurement at the moment it needs it and not before: a
    /// replacement does not take it at all, so the leaf's view is not asked
    /// for it, and a leaf that takes a range of heights asks the caller for
    /// its floor before the leaf is measured. Every arm does the arithmetic
    /// and the validity checks of the builder that declared it, in the
    /// order that builder's documentation gives.
    ///
    /// With the measurement it returns whether the part's view has been
    /// asked for any of it (`ViewAsked`). The base measurement is asked. A
    /// replacement is not: it is the caller's. An adjustment after it that
    /// gives the leaf another width to prefer asks the view its height
    /// there (`at_its_width`, `measured_at_width`), and from then on the
    /// measurement is in part the view's, like any other leaf's. An
    /// adjustment that asks nothing leaves the fact as it found it.
    fn measure_adjusted(
        &self,
        adjustments: &[Adjustment<'a, H>],
        level: Level,
        context: &H::Context,
        room: Sides,
    ) -> Adjusted {
        let Some((adjustment, earlier)) = adjustments.split_last() else {
            return Adjusted::asked(self.base_measurement(level, context, room));
        };
        match adjustment {
            // The caller's measurement enters here, and is one value
            // where it is no size (`Measured::entered`).
            Adjustment::Replaced(query) => Adjusted {
                measured: query(level, context).entered(),
                view: ViewAsked::NotAsked,
            },
            Adjustment::RoundWidthUp => self.changed(earlier, level, context, room, |adjusted| {
                let mut measured = adjusted.measured;
                let before = measured.preferred.width;
                measured.preferred.width = before.ceil();
                measured.minimum.width = measured.minimum.width.ceil();
                self.at_its_width(before, adjusted.with(measured), level, context)
            }),
            Adjustment::PreferredWidth(preferred) => {
                self.changed(earlier, level, context, room, |adjusted| {
                    let mut measured = adjusted.measured;
                    let width = preferred(level, context, measured);
                    if !is_amount(width) {
                        return adjusted.none();
                    }
                    let before = measured.preferred.width;
                    measured.preferred.width = width.max(measured.minimum.width);
                    self.at_its_width(before, adjusted.with(measured), level, context)
                })
            }
            Adjustment::MinimumWidth(minimum) => {
                self.changed(earlier, level, context, room, |adjusted| {
                    let mut measured = adjusted.measured;
                    // The leaf to measure at the floor, when it has no
                    // width of its own.
                    let without_width = self.leaf_without_width(measured);
                    if !is_amount(measured.preferred.width) && without_width.is_none() {
                        return adjusted.none();
                    }
                    let floor = minimum(level, context, measured.preferred);
                    if !is_amount(floor) {
                        return adjusted.none();
                    }
                    if let Some(native) = without_width {
                        return Self::measured_at_width(native, level, context, measured, floor);
                    }
                    // A leaf whose view only fills its width answers no
                    // width at all. The floor is then the width it
                    // prefers, and it is asked its height there
                    // (`at_its_width`), as any leaf is whose preferred
                    // width the floor raises.
                    let before = measured.preferred.width;
                    measured.minimum.width = floor;
                    measured.preferred.width = before.max(floor);
                    self.at_its_width(before, adjusted.with(measured), level, context)
                })
            }
            Adjustment::FixedDimensions { width, height } => {
                self.changed(earlier, level, context, room, |adjusted| {
                    let mut measured = adjusted.measured;
                    if let Some(width) = *width {
                        let width = width.max(measured.minimum.width);
                        measured.minimum.width = width;
                        measured.preferred.width = width;
                    }
                    if let Some(height) = *height {
                        let height = height.max(measured.minimum.height);
                        measured.minimum.height = height;
                        measured.preferred.height = height;
                    }
                    adjusted.with(measured)
                })
            }
            Adjustment::ViewportFloor => {
                // The floor and the leaf are the leaf's declaration. Only
                // `ranged_leaf` records this entry, on the leaf it builds,
                // and a child's structure never changes, so the entry is always
                // on such a leaf; were it on anything else, there would be
                // no floor to apply.
                let measure_earlier = || self.measure_adjusted(earlier, level, context, room);
                let Structure::Leaf(Leaf {
                    content,
                    height: LeafHeight::Range { minimum },
                }) = &self.structure
                else {
                    return measure_earlier();
                };
                let minimum = minimum(level, context, f32::INFINITY);
                let boundary = self.boundary();
                if boundary.width && finite_size(minimum) {
                    // A boundary along its width: its floor is all that is
                    // known here, and its content is not asked. Where it
                    // does not grow in height, the height its content needs
                    // depends on the width it will be given, so planning
                    // asks for it there (`Child::plan_across`).
                    return Adjusted {
                        measured: Measured {
                            preferred: minimum,
                            minimum,
                        },
                        view: ViewAsked::NotAsked,
                    };
                }
                let adjusted = measure_earlier();
                let measured = adjusted.measured;
                if !finite_size(minimum) {
                    return adjusted.none();
                }
                // A leaf whose view answered no size is no size, whatever
                // its floor: the answer was made the one value where it
                // entered (`Measured::entered`), and it is not given the
                // floor beside it.
                if measured.is_invalid() {
                    return adjusted;
                }
                let mut preferred = measured.preferred;
                if boundary.height {
                    // A boundary along its height only: of its content's
                    // size the width counts, and in height it starts from
                    // its floor.
                    let width = if preferred.width.is_infinite() {
                        minimum.width
                    } else {
                        preferred.width.max(minimum.width)
                    };
                    return adjusted.with(Measured {
                        preferred: Size::new(width, minimum.height),
                        minimum,
                    });
                }
                if preferred.width.is_infinite() || preferred.height.is_infinite() {
                    // This component explicitly declares a range of heights
                    // (a native scrolling viewport). Validate its whole
                    // leaf, including controls, at that finite minimum.
                    let bounded = H::size(content, level, context, Offer::OfferedHeight(minimum));
                    if !finite_size(bounded)
                        || !fits(bounded.width, minimum.width)
                        || !fits(bounded.height, minimum.height)
                    {
                        return adjusted.none();
                    }
                    if preferred.width.is_infinite() {
                        preferred.width = minimum.width;
                    }
                    if preferred.height.is_infinite() {
                        preferred.height = minimum.height;
                    }
                }
                adjusted.with(Measured {
                    preferred: Size::new(
                        preferred.width.max(minimum.width),
                        preferred.height.max(minimum.height),
                    ),
                    minimum,
                })
            }
        }
    }

    /// The measurement after `earlier` as `change` leaves it: how the
    /// interpreter applies an adjustment that changes the measurement
    /// before it (rounding, a preferred width, the older least width,
    /// fixed dimensions).
    ///
    /// **A measurement that is no size stays none**
    /// (`Measured::INVALID`), and `change` is not called for it: such an
    /// adjustment changes a size and makes none, so a part that is
    /// invalid is invalid whatever is declared after it. It is said here,
    /// once for the four. A replacement (`Adjustment::Replaced`) is not
    /// one of them: it does not look at what was before it.
    fn changed(
        &self,
        earlier: &[Adjustment<'a, H>],
        level: Level,
        context: &H::Context,
        room: Sides,
        change: impl FnOnce(Adjusted) -> Adjusted,
    ) -> Adjusted {
        let adjusted = self.measure_adjusted(earlier, level, context, room);
        if adjusted.measured.is_invalid() {
            adjusted
        } else {
            change(adjusted)
        }
    }

    /// The least width this child can be planned in at `level`: its
    /// measured minimum, or its preferred width where its weight is zero,
    /// since it then keeps that (`WidthCapacity::least`). A room narrower
    /// than this does not hold it; whether a room this wide does is for a
    /// plan to say.
    pub fn least_width(&self, level: Level, context: &H::Context) -> f32 {
        self.width_capacity(self.query(level, context)).least()
    }

    /// Whether this child's least width at `level` fits a room `width`
    /// wide, by the engine's one rule for a fit (`fits`): what the first
    /// step of planning it as a root asks before anything is planned
    /// (`root_across`). A part that passes this and still has no plan in
    /// the room for want of width has something in it, or is itself
    /// something, that needs more width than is said for it; a host that
    /// reports that asks here (household-widgets' view does).
    pub fn least_width_fits(&self, level: Level, context: &H::Context, width: f32) -> bool {
        fits(self.least_width(level, context), width)
    }

    /// This child's capacity for width, from its measurement at a level: its
    /// preferred and minimum widths, and its weight.
    pub(crate) fn width_capacity(&self, measured: Measured) -> WidthCapacity {
        WidthCapacity {
            preferred: measured.preferred.width,
            minimum: measured.minimum.width,
            weight: self.sharing.weight,
        }
    }
}
