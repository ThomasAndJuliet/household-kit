// SPDX-License-Identifier: GPL-3.0-only

//! The plan of a part, and planning a part in a room: where each part goes,
//! and whether it all fits.

use crate::allocation::fits;
use crate::part::{Child, Leaf, LeafHeight, OwnRoot, Structure};
use crate::{
    AllocationError, FIT_EPSILON, Host, Level, Measured, Offer, Point, Sides, Size,
    allocate_one_capped, finite_size, valid_available, validate_measurement,
};

/// Where a part and everything in it goes, at one level and in one room.
///
/// A plan is geometry only. It holds nothing of the host's: a host that
/// keeps more on a plan (household-widgets binds each node to the part
/// that made it, with that part's reports) makes its own plan from this
/// one, the same tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub(crate) size: Size,
    pub(crate) hidden: bool,
    pub(crate) children: Vec<Placed>,
    // Row membership is part of the plan, not recomputed by the host.
    pub(crate) rows: Vec<Vec<usize>>,
    pub(crate) minimum_height: f32,
    pub(crate) leaf_sizes: Option<LeafSizes>,
    pub(crate) over: Sides,
}

/// The sizes a leaf's native view may take when it is shown in a plan
/// (`Plan::leaf_sizes`): on each axis, from `least` to `most`.
///
/// Planning knows what the view was asked, so planning says what it may
/// answer when it is shown:
///
/// - **A view that was asked its size in the room it is planned in** must
///   be that size again: `least` and `most` are the same. Every ordinary
///   leaf, and a leaf that takes a range of heights (a ranged leaf) and
///   does not grow.
/// - **An axis on which the view was given a size and not asked** (a
///   ranged leaf along an axis in which it is a boundary,
///   `Child::boundary`;
///   the height of one given growth in height by the frame or forms round
///   it; the width of one that grows in height only, which is asked its
///   width in unbounded room and not in its box): anything up to the size
///   given. A view smaller than its box leaves the rest of the box empty.
/// - **The height of a ranged leaf that grows in width only**, which
///   planning asks its content for at the width given, in unbounded
///   height. Where the answer is within the box (between the leaf's floor
///   and the room), the box is that high and the view must be exactly
///   that high again. Where the content needs less than the floor, the
///   box is the
///   floor, and the view may be anything from what it needs to the box: a
///   view that shrinks to its content is the first, and one that fills its
///   height is the second. Where it needs more than the room, the box is
///   the room's height, about which the view was not asked: anything up to
///   the box, since a view may take a shorter form in less height (a list
///   of stages inside it) as well as be cut off at the box.
///
/// A host allows its own tolerance at each end. A view larger than `most`
/// on either axis does not fit its box, in every case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafSizes {
    pub least: Size,
    pub most: Size,
}

impl LeafSizes {
    /// Exactly `size`, on both axes.
    pub fn exactly(size: Size) -> Self {
        Self {
            least: size,
            most: size,
        }
    }
}

/// A part's plan, where its parent puts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub(crate) index: usize,
    pub(crate) position: Point,
    pub(crate) plan: Plan,
}

impl Plan {
    pub(crate) fn leaf(size: Size) -> Self {
        Self {
            size,
            hidden: false,
            children: Vec::new(),
            rows: Vec::new(),
            minimum_height: size.height,
            leaf_sizes: None,
            over: Sides::NONE,
        }
    }

    pub(crate) fn hidden() -> Self {
        Self {
            hidden: true,
            ..Self::leaf(Size::ZERO)
        }
    }

    /// The size of the part's box: the room it takes, and with it what hangs
    /// over the room beside it ([`Plan::over`]).
    pub fn size(&self) -> Size {
        self.size
    }

    /// How much of the part's box hangs over the room beside the part, at each
    /// side (`Child::seen_within`).
    pub fn over(&self) -> Sides {
        self.over
    }

    /// The width the part takes of its holder's: its box's, less what hangs
    /// over.
    pub(crate) fn taken(&self) -> f32 {
        self.size.width - self.over.x()
    }

    /// Whether the part is hidden at the level: it takes no room, and
    /// nothing below it was planned.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// The parts placed in this one, in order. Which part of this one
    /// each placement is of is its index ([`Placed::index`], which has the
    /// rule for every structure).
    pub fn children(&self) -> &[Placed] {
        &self.children
    }

    /// A row's or a wrap's rows, each the indices in `children` of its
    /// placements, in order; empty for a column or anything else.
    pub fn rows(&self) -> &[Vec<usize>] {
        &self.rows
    }

    /// Useful minimum height after measuring this form at its offered width.
    /// Divider constraints must use this width-dependent result for wrapped
    /// children rather than an unconstrained preferred height.
    pub fn minimum_height(&self) -> f32 {
        self.minimum_height
    }

    /// For a leaf, the sizes its native view may take when a host shows it
    /// in this plan ([`LeafSizes`]); for any other part, none. Planning
    /// sets it where it decides how the leaf is asked, and a host that
    /// draws the plan checks the view against it and against nothing else.
    pub fn leaf_sizes(&self) -> Option<LeafSizes> {
        self.leaf_sizes
    }
}

impl Placed {
    /// Which part of its parent this placement is of.
    ///
    /// **This is the one rule for a step down a tree of parts.** A plan's
    /// placements are made by it, and a failure's path (`Failure::path`),
    /// a walk of a plan (`Child::walk`), the list of a tree's problems
    /// (`Child::problems`) and `Child::part_at` all go down by it:
    ///
    /// | The parent | Its placements | The index, which is the step |
    /// |---|---|---|
    /// | a composition (a row, a column, a wrap) | one for each child that is not hidden, in order | the child's index among the composition's declared children, hidden or not, so an index may be skipped |
    /// | a frame | one: its content | 0 |
    /// | a scroller | one: its content, where it stands before anything is scrolled | 0 |
    /// | an own root | one: the stage it chose | that stage's number in the list, which is how the plan records the choice (`OwnRoot`); below it the level is that stage's (`OwnStage::level`) |
    /// | forms | none of their own: a family and the form it selects at the level make one node, which the form plans in the family's place | no step |
    /// | a leaf | none | |
    ///
    /// A hidden part's plan has no placements, whatever its structure.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Where the part goes: the top left corner of its box ([`Plan::size`]), from
    /// that of its parent's. What is seen of the part begins further in by what
    /// hangs over ([`Plan::over`]).
    pub fn position(&self) -> Point {
        self.position
    }

    /// The part's own plan.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
}

/// Why a plan failed, and which part the failure is about: the engine's
/// error ([`AllocationError`]), with the path from the part that was asked
/// down to that part (`Child::query_at_blaming`).
///
/// **The path.** One step for each placement on the way down, by the one
/// rule for a step ([`Placed::index`]). An empty path is the part that was
/// asked. A host turns a path back into the part with `Child::part_at`.
///
/// **Blame.** Each check that can fail a plan is about one part, and the
/// failure names that part. A check is made by the part being planned, on
/// its own size or on one of its children's: whether a child's measurement
/// is a valid size, or whether a child's floor fits the width of a row, a
/// wrap or a column, is about that child; whether a row's or a column's
/// children together, with the gaps between them, fit the room (`share`)
/// is about the composition itself; whether a leaf fits its offer and its
/// room, a frame its padding, an own root's stage the height, a scroller
/// its floor or its ends, or a part its fixed size, is about that part. A
/// failure arises with an empty path at the part that made the check, and
/// each part that places what it plans (a composition, a frame, a
/// scroller, an own root), on receiving it from the part it was planning,
/// puts that part's step in front. So a failure is blamed where it was found, not where its
/// cause began: a part whose measurement is not a valid size because
/// something inside it is invalid is blamed at the first check that sees
/// the measurement, which for the part asked is its own (`query_at` checks
/// the root's measurement before planning anything). And because a
/// composition's floor of width is made of its children's floors, a room
/// too narrow for a part deep inside is usually found by the first part
/// above it whose floor is checked against that room, often the part asked.
///
/// **Cost.** On success, none: planning carries a `Result<Plan, Failure>`
/// where it carried a `Result<Plan, AllocationError>`, and nothing about a
/// path is made until a check fails. On a failure, the path: an empty path
/// allocates nothing, and each step put in front of it may (the first
/// allocates; the path is as long as the part is deep). A stage that does
/// not fit is the ordinary case in the apps, which try their stages in
/// order, so that is what a stage that does not fit costs beyond what it
/// cost before: a few words of memory for each part it is nested in.
///
/// The public planning entries `Child::query_at` and `Child::plan_width`
/// return this failure's error and nothing else, so what they return, and
/// when, is what it was before failures had paths.
///
/// **An example.** A row of two boxes, no gap between them: an icon that
/// keeps its 40 (weight zero), and a label that prefers 120 and cannot go
/// below 80. Each would fit a room 100 wide on its own; together they need
/// 40 + 80 = 120, which is the row's floor of width. In a room of 100 the
/// row is checked against the room before either child is planned, so the
/// failure is the row's: 120 required, 100 available, and an empty path.
/// It is not the label's, though the label is the part that cannot give
/// way: nothing about the label alone fails. In a room of 130 the row fits
/// in width (the icon 40, the label 90), but the room is only 8 high, and
/// the first child planned in it, the icon, 10 high, is too tall: 10
/// required, 8 available, at path `[0]`.
///
/// ```
/// use household_layout::{AllocationError, Child, Host, Level, Offer, Size};
///
/// /// A box of its own height, as wide as the room it is given, or as wide
/// /// as it would like in unbounded room.
/// struct Boxes;
///
/// impl Host for Boxes {
///     type Leaf = Size;
///     type Context = ();
///     type Note = &'static str;
///     type Chrome = ();
///
///     fn size(leaf: &Size, _: Level, _: &(), offer: Offer) -> Size {
///         let (Offer::NeededHeight(room) | Offer::OfferedHeight(room)) = offer;
///         let width = if room.width.is_finite() { room.width } else { leaf.width };
///         Size::new(width, leaf.height)
///     }
/// }
///
/// let named = |name, mut part: Child<'static, Boxes>| {
///     *part.note_mut() = name;
///     part
/// };
/// let icon = named("icon", Child::leaf(Size::new(40.0, 10.0)).weight(0.0));
/// let label = named(
///     "label",
///     Child::leaf(Size::new(120.0, 10.0)).minimum_width(|_, _| 80.0),
/// );
/// let row = named("row", Child::row(vec![icon, label], 0.0));
///
/// let failure = row
///     .query_at_blaming(Level::Preferred, &(), Size::new(100.0, 50.0))
///     .unwrap_err();
/// assert_eq!(
///     failure.error(),
///     AllocationError::NoFit { required: 120.0, available: 100.0 },
/// );
/// assert!(failure.path().is_empty());
/// let part = row.part_at(Level::Preferred, failure.path()).unwrap();
/// assert_eq!(*part.note(), "row");
/// // `query_at` fails with the same error, without the part.
/// assert_eq!(
///     row.query_at(Level::Preferred, &(), Size::new(100.0, 50.0)),
///     Err(failure.error()),
/// );
///
/// let failure = row
///     .query_at_blaming(Level::Preferred, &(), Size::new(130.0, 8.0))
///     .unwrap_err();
/// assert_eq!(
///     failure.error(),
///     AllocationError::NoFit { required: 10.0, available: 8.0 },
/// );
/// assert_eq!(failure.path(), [0]);
/// let part = row.part_at(Level::Preferred, failure.path()).unwrap();
/// assert_eq!(*part.note(), "icon");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    error: AllocationError,
    /// Which length a failure to fit is of; none for invalid input. Only
    /// `Failure::of` sets it, with the error it belongs to.
    of: Option<Dimension>,
    path: Vec<usize>,
}

/// Which of a room's two lengths a failure to fit is of
/// ([`Failure::dimension`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Width,
    Height,
}

impl Failure {
    /// The engine's error: what was required and what there was, or that
    /// the input was invalid.
    pub fn error(&self) -> AllocationError {
        self.error
    }

    /// Which length a failure to fit is of: the width or the height that
    /// was required and was not there. Nothing for invalid input, which is
    /// of neither.
    ///
    /// The error's two numbers do not say it, and neither does the step of
    /// planning that failed: a part with a fixed height is planned along
    /// that height in the first step (`Child::plan_across`), so what is
    /// too high for it fails there, where everything else that fails is of
    /// width. So each check says which length it compares, where it is
    /// made (`too_wide`, `too_high`), and a host reads it here: a stage
    /// that lacks width at a part inside it has another cause than one
    /// that lacks height (household-widgets' view says the first as a
    /// mistake of the view).
    pub fn dimension(&self) -> Option<Dimension> {
        self.of
    }

    /// The path from the part that was asked to the part the failure is
    /// about; empty for the part asked.
    pub fn path(&self) -> &[usize] {
        &self.path
    }

    /// The error alone, as `Child::query_at` returns it.
    pub fn into_error(self) -> AllocationError {
        self.error
    }

    /// This failure, received from the part at `step` ([`Placed::index`]),
    /// as the part planning that one passes it up: its step in front.
    pub(crate) fn in_child(mut self, step: usize) -> Self {
        self.path.insert(0, step);
        self
    }

    /// A failure of the part making the check, of invalid input: a room
    /// or a measurement that is not a size, a plan that is not the part's.
    /// It is of neither length.
    pub(crate) fn invalid() -> Self {
        Self {
            error: AllocationError::InvalidInput,
            of: None,
            path: Vec::new(),
        }
    }

    /// A failure of the part making the check, from a check of width that
    /// gave `error`: the part's own width against its room (`too_wide`),
    /// or the sharing of a width among its parts (`share`,
    /// `allocate_one_capped`). An error of invalid input is of no length,
    /// whichever check gave it.
    pub(crate) fn of_width(error: AllocationError) -> Self {
        Self::of(error, Dimension::Width)
    }

    /// As `of_width`, from a check of height: the part's own height
    /// against its room (`too_high`), or the sharing of a height among its
    /// parts, which a column and a wrap do.
    pub(crate) fn of_height(error: AllocationError) -> Self {
        Self::of(error, Dimension::Height)
    }

    /// A failure of the part making the check, with an empty path. There
    /// is no way from an error to a failure that does not name the length
    /// the check was of: the error's two numbers do not say it, so a check
    /// that did not would be read as of the wrong one.
    fn of(error: AllocationError, dimension: Dimension) -> Self {
        Self {
            error,
            of: match error {
                AllocationError::NoFit { .. } => Some(dimension),
                AllocationError::InvalidInput => None,
            },
            path: Vec::new(),
        }
    }
}

/// A failure of the part making the check: it requires `required` of width
/// and has `available`. A check about one of the part's children gives the
/// child's step to it (`Failure::in_child`).
pub(crate) fn too_wide(required: f32, available: f32) -> Failure {
    Failure::of_width(AllocationError::NoFit {
        required,
        available,
    })
}

/// A failure of the part making the check: it requires `required` of
/// height and has `available`.
pub(crate) fn too_high(required: f32, available: f32) -> Failure {
    Failure::of_height(AllocationError::NoFit {
        required,
        available,
    })
}

/// `measured` as a measurement the engine can plan with
/// (`validate_measurement`); one that is not fails the part that checks it
/// with invalid input.
pub(crate) fn valid_measurement(measured: Measured) -> Result<(), Failure> {
    if validate_measurement(measured).is_ok() {
        Ok(())
    } else {
        Err(Failure::invalid())
    }
}

/// A part planned across a width that is its alone, as a column's width is
/// each child's (`Child::across_alone`): its plan, and where it stands in
/// that width.
pub(crate) struct Alone {
    /// How far from the start of the width the part stands: nothing,
    /// unless it is centred and came out narrower than the width.
    pub(crate) before: f32,
    /// The width the part takes up with the room on either side of it: the
    /// whole width where it was moved, and otherwise its own. Its holder is
    /// that wide for it, whichever it was.
    pub(crate) span: f32,
    /// The part's plan across.
    pub(crate) plan: Plan,
}

impl Alone {
    /// A part that its holder planned by a rule of its own and did not
    /// move: at the start, and as wide as it came out.
    pub(crate) fn at_the_start(plan: Plan) -> Self {
        Self {
            before: 0.0,
            span: plan.taken(),
            plan,
        }
    }

    /// Where the part's box starts, in a holder whose width starts at `from`:
    /// before where the part stands by what hangs over.
    pub(crate) fn box_from(&self, from: f32) -> f32 {
        from + self.before - self.plan.over.start
    }
}

impl<'a, H: Host> OwnRoot<'a, H> {
    /// The list's plan in `width` with unbounded height, given `level`
    /// (`Child::plan_across`): the choice. It is the first stage that fits
    /// the width, each planned across as a root is, or, where the stage's
    /// part is centred, alone in the width, which puts it in the middle
    /// (`Child::root_across_alone`). The room's height takes no part in
    /// the choice ([`OwnRoot`]). The list hangs over by `over`, the most of
    /// any stage, and the stage shown by what it reaches itself, in the same
    /// `room` beside the list.
    pub(crate) fn plan_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        over: Sides,
        room: Sides,
    ) -> Result<Plan, Failure> {
        // A stage does not hide (`OwnRoot`): with one hidden while another
        // shows, no stage is tried, so none is chosen to show nothing.
        if self.is_partly_hidden(level) {
            return Err(Failure::invalid());
        }
        // What the stage tried last lacked. When no stage fits, that stage
        // is the last one, the one meant to fit.
        let mut failure = Failure::invalid();
        for (index, stage) in self.stages().enumerate() {
            let (level, part) = (stage.level(level), stage.part());
            let planned = match part.root_across_alone(level, context, width, room) {
                Ok(planned) => planned,
                Err(lacked) => {
                    failure = lacked.in_child(index);
                    continue;
                }
            };
            let from = planned.box_from(over.start);
            let stage_plan = planned.plan;
            // The part takes the width it was allocated, as a leaf's plan
            // does, and the chosen stage's height. That height, which the
            // stage needs before anything in it grows, is the part's floor
            // (`OwnRoot`, "its height cannot be squeezed").
            let size = Size::new(
                over.x()
                    + if width.is_finite() {
                        width
                    } else {
                        stage_plan.taken()
                    },
                stage_plan.size.height,
            );
            let mut plan = Plan::leaf(size);
            plan.children.push(Placed {
                index,
                position: Point::new(from, 0.0),
                plan: stage_plan,
            });
            return Ok(plan);
        }
        Err(failure)
    }

    /// The list's plan in `height`, from `across`, its plan in the same
    /// width with unbounded height (`Child::plan_along`). The stage is
    /// chosen, and its floor against the room's height is the list's own
    /// fit: a stage higher than the room fails the list, with an empty
    /// path, and no later stage is tried for height.
    ///
    /// A list that grows in height, given more height than its chosen stage
    /// took, plans that stage along the room it has, so that what grows
    /// inside the stage takes the room. What fails in the stage there fails
    /// the list, with the stage's number in front, as what fails in it
    /// across does. The list's minimum height is its floor, whether or not
    /// the stage then grew: a holder cannot squeeze it below that, and a
    /// divider reading the plan can still make it shorter than the room it
    /// grew into.
    pub(crate) fn plan_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        grow_height: f32,
        mut across: Plan,
    ) -> Result<Plan, Failure> {
        let floor = across.minimum_height;
        if !fits(floor, height) {
            return Err(too_high(floor, height));
        }
        if grow_height > 0.0 && floor + FIT_EPSILON < height {
            // A plan whose placement names no stage of this list is not
            // this list's: invalid input.
            let Placed {
                index,
                position,
                plan: stage_plan,
            } = across.children.pop().ok_or_else(Failure::invalid)?;
            let stage = self.stage(index).ok_or_else(Failure::invalid)?;
            let grown = stage
                .part()
                .plan_along(stage.level(level), context, height, 0.0, stage_plan)
                .map_err(|failure| failure.in_child(index))?;
            across.size.height = grown.size.height;
            across.children.push(Placed {
                index,
                position,
                plan: grown,
            });
        }
        Ok(across)
    }
}

impl<'a, H: Host> Child<'a, H> {
    /// Allocate first, then measure leaves at their allocated width with
    /// unbounded height. Thus a clipped height can never certify a fit. A
    /// useful minimum narrower than intrinsic width must be explicitly
    /// declared.
    ///
    /// The error is the one `query_at_blaming` finds, without the part it
    /// is about.
    // Planning makes the plan; a host that binds it to the parts it came
    // from does so once it is finished, on the plan this returns.
    pub fn query_at(
        &self,
        level: Level,
        context: &H::Context,
        available: Size,
    ) -> Result<Plan, AllocationError> {
        self.query_at_blaming(level, context, available)
            .map_err(Failure::into_error)
    }

    /// Plan this child at `level` in `available`, as `query_at` does, and
    /// when it does not fit, say which part the failure is about
    /// ([`Failure`]): the same plan, or the same error with its path.
    ///
    /// The room, the root's measurement and the root's floor of width are
    /// checked here, before anything is planned, and each is about the
    /// part asked: a room that is not a size, a measurement that is not a
    /// valid size, a floor wider than the room.
    pub fn query_at_blaming(
        &self,
        level: Level,
        context: &H::Context,
        available: Size,
    ) -> Result<Plan, Failure> {
        if !valid_available(available) {
            return Err(Failure::invalid());
        }
        let across = self.root_across(level, context, available.width, Sides::NONE)?;
        self.plan_along(level, context, available.height, 0.0, across)
    }

    /// The first step of planning this child as a root, in a room `width`
    /// wide (`plan_across`): the root's measurement is checked, the root is
    /// allocated its width in the room as a column allocates a child's, and
    /// it is planned across in that width. Each check is about the part
    /// asked, so each fails with an empty path. The second step is
    /// `plan_along` in the room's height. `room` is the room beside the part,
    /// where it is the one part of a holder that has any.
    pub(crate) fn root_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> Result<Plan, Failure> {
        if !valid_available(Size::new(width, f32::INFINITY)) {
            return Err(Failure::invalid());
        }
        if self.is_hidden(level) {
            return Ok(Plan::hidden());
        }
        let measured = self.measured_in(level, context, room);
        valid_measurement(measured)?;
        let allocated = allocate_one_capped(
            width,
            self.width_capacity(measured),
            self.sharing.grow,
            self.cap_in(level, context, measured.preferred.width, room),
        )
        .map_err(Failure::of_width)?;
        // A part with something to set out or to place in the room takes
        // it (`takes_the_whole_width`), but no more than its cap: a capped
        // part is as wide at the root of a stage as it is in a column.
        let width = if self.takes_the_whole_width(level) && width.is_finite() {
            width.min(self.sharing.cap.max(allocated))
        } else {
            allocated
        };
        self.plan_across(level, context, width, room)
    }

    /// This part's plan across a `width` that is its alone, as a column's
    /// width is each child's, with where it stands in that width
    /// ([`Alone`]). `measured` is its measurement, which the holder has
    /// checked, with the same `room` beside it.
    ///
    /// The part takes of the width what its capacity, its growth and its
    /// cap give it (`allocate_one_capped`) and is planned across in that.
    /// Where it says so (`Child::centre_width`) and came out narrower than
    /// the width, it stands in the middle of the width and spans all of
    /// it; otherwise it is at the start and spans its own width.
    ///
    /// A column plans every child so. A holder of one part (a frame, an
    /// own root for a stage, a scroller down) plans a centred part so,
    /// through `measured_across_alone`: where any other part is planned as
    /// a root is, and has its holder's whole width where it has something
    /// to set out in it (`root_across_alone`), a centred one takes only
    /// what its capacity, its growth and its cap give it, and so has room
    /// to stand in the middle of.
    pub(crate) fn across_alone(
        &self,
        level: Level,
        context: &H::Context,
        measured: Measured,
        width: f32,
        room: Sides,
    ) -> Result<Alone, Failure> {
        let allocated = allocate_one_capped(
            width,
            self.width_capacity(measured),
            self.sharing.grow,
            self.cap_in(level, context, measured.preferred.width, room),
        )
        .map_err(Failure::of_width)?;
        let plan = self.plan_across(level, context, allocated, room)?;
        let before = if self.sharing.centred && width.is_finite() {
            ((width - plan.taken()) / 2.0).max(0.0)
        } else {
            0.0
        };
        let span = if before > 0.0 { width } else { plan.taken() };
        Ok(Alone { before, span, plan })
    }

    /// This part's plan across `width` as the one part of a holder that
    /// plans what it holds as a root is planned: a stage of a list
    /// (`choose_shown`), a stage of an own root, the content of a scroller
    /// down, and the content of a frame in what its padding leaves (which
    /// comes here through `frame_content_across`).
    ///
    /// A hidden part has the hidden plan, at the start, and nothing is
    /// asked of it: that is said here once, before the two ways of
    /// planning part, so a hidden part stands at the start whether or not
    /// it says it is centred. A part that shows is planned as a root
    /// (`root_across`) and stands at the start, unless it is centred
    /// (`Child::centre_width`): then it is planned alone in the width, as
    /// the only child of a column is, and stands in the middle of what it
    /// leaves (`measured_across_alone`).
    ///
    /// The two differ in who takes the width. A root that sets parts out
    /// takes all of it (`takes_the_whole_width`); a centred part takes
    /// only what its capacity, its growth and its cap give it, so that
    /// there is width left to stand in the middle of.
    pub(crate) fn root_across_alone(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> Result<Alone, Failure> {
        if self.is_hidden(level) {
            return Ok(Alone::at_the_start(Plan::hidden()));
        }
        if self.sharing.centred {
            self.measured_across_alone(level, context, width, room)
        } else {
            self.root_across(level, context, width, room)
                .map(Alone::at_the_start)
        }
    }

    /// This part's plan across `width` as the content of a frame, in what
    /// the frame's padding leaves: as the one part of any holder is
    /// planned (`root_across_alone`), less the questions a root is asked
    /// where their answers would change nothing.
    ///
    /// A root is measured before it is planned, so that its measurement is
    /// checked and what of the width is its is found (`root_across`). A
    /// frame's content is no root: its measurement is part of the frame's
    /// (`Frame::measure`), and is checked with it by whoever holds the
    /// frame. And a part with something to set out in the width
    /// (`takes_the_whole_width`), in a width that is finite and not past
    /// its cap, has all of the width whatever it measures. Such a part is
    /// planned across at once and asked nothing first. A width too narrow
    /// for it then fails where its own parts are shared out, with their
    /// path. The row inside every row of a card is such a part, and each
    /// would otherwise be measured once more at every layout of its page.
    ///
    /// One thing is not checked for such a part: a least width declared on
    /// it above what its own parts need (`Child::minimum_width`). The
    /// frame's measurement has that width in it, so the frame is refused
    /// where it does not fit, unless the frame's measurement was itself
    /// replaced by a smaller one (`Child::with_measurement`). Then a column
    /// whose parts need 50 and that declares 200, in a frame that says 50,
    /// is planned at 60, where a root of its own would be refused.
    ///
    /// Any other part is asked, since its width is its measurement's to
    /// say: one that keeps its width, one whose cap is below the width, a
    /// centred one. A hidden part is asked nothing by either way.
    pub(crate) fn frame_content_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> Result<Alone, Failure> {
        let has_the_width_whatever_it_measures = !self.sharing.centred
            && width.is_finite()
            && self.sharing.cap >= width
            && !self.is_hidden(level)
            && self.takes_the_whole_width(level);
        if has_the_width_whatever_it_measures {
            self.plan_across(level, context, width, room)
                .map(Alone::at_the_start)
        } else {
            self.root_across_alone(level, context, width, room)
        }
    }

    /// `across_alone` for a holder that has not measured the part: the
    /// part is measured, its measurement is checked (one that is not a
    /// valid size is invalid input, as it is for a child of a column), and
    /// it is planned across the `width`, which is its alone.
    ///
    /// The part is not hidden, and its holder sees to that: a frame whose
    /// content is hidden is hidden itself and is not planned
    /// (`Child::is_hidden`), and a holder of a part planned as a root asks
    /// before it comes here (`root_across_alone`).
    pub(crate) fn measured_across_alone(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> Result<Alone, Failure> {
        let measured = self.measured_in(level, context, room);
        valid_measurement(measured)?;
        self.across_alone(level, context, measured, width, room)
    }

    /// Plan this child in `width` × `height` by the two steps alone
    /// (`plan_across`, then `plan_along`), with none of what a root is
    /// given first (`query_at` checks the root's measurement and allocates
    /// it its width in the room): the child is as wide as `width` lets it
    /// be, as it is under a holder that gives it that width. It is passed
    /// no growth in height. The room is checked as `query_at` checks its
    /// own: one that is not a size is invalid input.
    pub fn plan_width(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        height: f32,
    ) -> Result<Plan, AllocationError> {
        if !valid_available(Size::new(width, height)) {
            return Err(AllocationError::InvalidInput);
        }
        self.plan_across(level, context, width, Sides::NONE)
            .and_then(|across| self.plan_along(level, context, height, 0.0, across))
            .map_err(Failure::into_error)
    }

    /// The part at `path` below this one at `level`: the part a failure's
    /// path names (`Failure::path`), or a node's in a walk of a plan
    /// (`Child::walk`). An empty path is this part; a step that names no
    /// part (an index past a composition's children, a step other than 0
    /// into a frame or a scroller, a number past an own root's stages, any
    /// step into a leaf) gives none.
    ///
    /// Descending is by the one rule for a step ([`Placed::index`]). A
    /// step into forms is taken in the form selected at the level (through
    /// forms of forms, to the first that is not), since the family adds
    /// no step of its own. Nothing here asks whether a part is hidden: a
    /// path from a failure or a walk never passes through a hidden part.
    ///
    /// The part at the end of the path is the one its parent placed there.
    /// Where that is a family, it is the family, not its form: the two make
    /// one node, and the family's form is one step of reading away
    /// (`Structure::Forms`, `Forms::select`), while from the form there is no
    /// way back to the family. A host whose note is on a family finds it
    /// here; one whose note is on the form looks inside.
    ///
    /// When the part named carries no note of use to the host, the nearest
    /// part that does is the one to name: inside it first, through the
    /// forms it holds to the form selected, which made the same node; then
    /// up the path, the part at the path one step shorter and the forms
    /// it holds, and so on to this part (an empty path). The charts name
    /// the nearest part that has an identity, and with none at all the
    /// failure is the whole tree's.
    pub fn part_at(&self, level: Level, path: &[usize]) -> Option<&Self> {
        let mut part = self;
        let mut level = level;
        for &step in path {
            let mut holder = part;
            while let Structure::Forms(forms) = &holder.structure {
                holder = forms.select(level);
            }
            part = match &holder.structure {
                Structure::Composition(composition) => composition.children.get(step)?,
                Structure::Frame(frame) if step == 0 => &frame.content,
                Structure::Scroller(scroller) if step == 0 => &scroller.content,
                // A step into an own root is its stage of that number, and
                // from there down the level is that stage's.
                Structure::OwnRoot(own) => {
                    let stage = own.stage(step)?;
                    level = stage.level(level);
                    stage.part()
                }
                Structure::Frame(_)
                | Structure::Scroller(_)
                | Structure::Leaf(_)
                | Structure::Forms(_) => return None,
            };
        }
        Some(part)
    }

    /// The growth in height in effect for this child, when the forms or the
    /// frame round it pass it `inherited`: the inherited growth when it is
    /// above zero, else the child's own. Planning (`plan_along`) and a host
    /// drawing the plan both read it here, so they agree.
    ///
    /// How far an inherited growth reaches. Forms pass the growth in effect
    /// for the family to the form they select, and a frame passes its own to
    /// its content; a form or content that is itself forms or a frame passes
    /// on the growth in effect for it in turn, so a family's or a frame's
    /// growth above zero reaches through any chain of forms and frames to
    /// the first child that is neither. A composition does not pass it on:
    /// it plans each child along with no growth passed, and a column
    /// shares its height among its children by each one's own
    /// `grow_height` (`Composition::plan_along`). Nor does an own root or
    /// a scroller, whose stage or content is planned as a root is. An
    /// inherited growth of zero leaves the child its own.
    ///
    /// (Before this was an argument, forms and frames planned and rendered
    /// a clone of the form or the content with its `grow_height` overwritten
    /// when theirs was above zero. The clone shared the child's note, so
    /// household-widgets bound its plans as the child's, as it does now.)
    pub fn grow_height_in_effect(&self, inherited: f32) -> f32 {
        if inherited > 0.0 {
            inherited
        } else {
            self.sharing.grow_height
        }
    }

    /// This child's plan in `width` with unbounded height: the first of
    /// the two steps a part is planned in, which is everything its width
    /// decides. The second, `plan_along`, is what its height decides.
    ///
    /// **Why two steps.** A holder settles its parts' widths before it
    /// knows their heights: a column and a wrap share height among parts
    /// they have already given widths, and a row, a frame and an own root
    /// are given their height by such a holder. So every holder takes the
    /// first step for each of its parts when it has their widths and the
    /// second when it has their heights, and the inside of a part is
    /// planned once, however its height is then shared. Whatever the width
    /// decides is checked before anything the height decides, anywhere in
    /// the tree: where a plan fails for a reason of width and one of
    /// height, the one of width is reported.
    ///
    /// **What this step settles.** Every width in the part, every position
    /// across, the height each part needs at its width and each part's
    /// floor of height; and every leaf whose height is a floor has been
    /// asked its one question.
    ///
    /// **Failures** (`Failure`). Every check made here and in `plan_along`
    /// on this child itself fails with an empty path: its mark of invalid,
    /// its fixed size, and a leaf's size against its offer and its room.
    /// What fails below comes up with its path as it was made, each part
    /// that places what it plans putting its step in front
    /// ([`Placed::index`]).
    ///
    /// **A fixed height** is the child's room in height whatever its
    /// holder has, so a child with one is planned along it here, and is
    /// whole after this step.
    ///
    /// **No growth in height** is passed to this step
    /// (`grow_height_in_effect` is the second step's): with no height
    /// given there is none to grow into.
    ///
    /// **What hangs over** (`crate::overhang`). `width` is what the part takes
    /// of its holder's. Where it hangs over the `room` beside it, its box, and
    /// so its plan's size, is wider by that, and the plan says by how much
    /// (`Plan::over`).
    pub(crate) fn plan_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        room: Sides,
    ) -> Result<Plan, Failure> {
        if self.is_hidden(level) {
            return Ok(Plan::hidden());
        }
        if self.invalid {
            // An invalid child has no plan (`invalid_unless`).
            return Err(Failure::invalid());
        }
        let room = self.room_it_uses(level, room);
        let fixed = self
            .sharing
            .fixed
            .sizes(|| self.measured_in(level, context, room));
        let width = match fixed.width {
            Some(requested) => {
                if !fits(requested, width) {
                    return Err(too_wide(requested, width));
                }
                requested
            }
            None => width,
        };
        let over = self.over(level, context, width, room);
        let mut plan = self.structure_across(level, context, width, over, room)?;
        plan.over = over;
        // For forms, `plan` is the node their form made, and nothing below
        // changes it. A forms child never has a fixed dimension or a reserved
        // width: `fixed_dimensions` and `fill_width` put the child they are
        // given in a column, whose node is another. That is why a host that
        // binds the finished plan (household-widgets' `bind_geometry`) can
        // give the form's report the node it would have been given here.
        if fixed.width.is_some() || self.sharing.reserve_width {
            plan.size.width = width + over.x();
        }
        if let Some(requested) = fixed.height {
            // The part with a fixed height is the column `fixed_dimensions`
            // made, and a composition is passed no growth.
            plan = self.structure_along(level, context, requested, 0.0, plan)?;
            if requested.is_finite() {
                plan.size.height = plan.size.height.max(requested);
            }
            plan.minimum_height = plan.minimum_height.max(requested);
        }
        Ok(plan)
    }

    /// This child's plan in `height`, where `across` is its plan in the
    /// same width with unbounded height (`plan_across`): the second of the
    /// two steps. Nothing its width decided is asked again, and no width
    /// or position across changes: the heights are shared, each part that
    /// takes a range of heights or grows in height is given its own, and
    /// the parts are set down the page. A leaf whose height is a floor is
    /// only compared with its room; a leaf that takes a range of heights
    /// is asked again only where it is offered another height and its view
    /// is asked at all (`Child::boundary`).
    ///
    /// `inherited_growth` is the growth in height the forms or the frame
    /// round the child pass it (`grow_height_in_effect`); a composition
    /// and an own root pass none.
    ///
    /// Unbounded height is what `across` was planned in, so `across` is
    /// the plan there; and a hidden part's plan, which the first step
    /// made, says that it is hidden. A child with a fixed height was
    /// planned along it across, so here its floor, which is no less than
    /// its fixed height, is only compared with the room.
    pub(crate) fn plan_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        inherited_growth: f32,
        across: Plan,
    ) -> Result<Plan, Failure> {
        if height == f32::INFINITY || across.hidden {
            return Ok(across);
        }
        if self.sharing.fixed.height {
            if !fits(across.minimum_height, height) {
                return Err(too_high(across.minimum_height, height));
            }
            return Ok(across);
        }
        let grow_height = self.grow_height_in_effect(inherited_growth);
        let over = across.over;
        let mut plan = self.structure_along(level, context, height, grow_height, across)?;
        plan.over = over;
        // A part that grows in height is as high as the height it is
        // given. The two structures that pass their growth on
        // (`grow_height_in_effect`) have no height of their own to raise.
        // A family of forms is its form: the form was planned along this
        // same height with the family's growth, and its plan is the
        // family's. A frame is as high as its content and its padding, or
        // as its least height where it says one that is more, and nothing
        // else (`Frame::plan_along`): its content was planned along what
        // the padding leaves with the frame's growth. So where
        // what the growth reaches does not take the height, which is a
        // part with a fixed height (above), the frames and the families
        // round it are as high as it makes them, and the height they were
        // given and did not take is left to their holder: a column sets
        // the next part right below, and a row centres the part on its
        // line.
        let passes_its_growth_on =
            matches!(self.structure, Structure::Forms(_) | Structure::Frame(_));
        if grow_height > 0.0 && !passes_its_growth_on {
            plan.size.height = plan.size.height.max(height);
        }
        // The plan is not compared with the room here. Each structure
        // decided whether its need fits, on the one number that is its
        // need; the plan's size is that need shared out and added up
        // again, which can differ from the room by rounding (`allocation`,
        // "How a fit is decided").
        Ok(plan)
    }

    /// What this child's structure plans across, in `width`
    /// (`plan_across`), where it hangs over by `over` in the `room` beside it.
    fn structure_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
        over: Sides,
        room: Sides,
    ) -> Result<Plan, Failure> {
        match &self.structure {
            Structure::Forms(forms) => forms.select(level).plan_across(level, context, width, room),
            Structure::Composition(composition) => {
                composition.plan_across(level, context, width, over, room)
            }
            Structure::Frame(frame) => {
                frame.plan_across(level, context, self.sharing.grow > 0.0, width, over, room)
            }
            Structure::OwnRoot(own) => own.plan_across(level, context, width, over, room),
            Structure::Scroller(scroller) => {
                scroller.plan_across(level, context, self.sharing, width, over, room)
            }
            Structure::Leaf(leaf) => self.leaf_across(leaf, level, context, width + over.x()),
        }
    }

    /// What this child's structure plans along, in `height`
    /// (`plan_along`), from its plan across, with the growth in height in
    /// effect for it.
    fn structure_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        grow_height: f32,
        across: Plan,
    ) -> Result<Plan, Failure> {
        match &self.structure {
            Structure::Forms(forms) => {
                forms
                    .select(level)
                    .plan_along(level, context, height, grow_height, across)
            }
            Structure::Composition(composition) => {
                composition.plan_along(level, context, height, across)
            }
            Structure::Frame(frame) => {
                frame.plan_along(level, context, height, grow_height, across)
            }
            Structure::OwnRoot(own) => own.plan_along(level, context, height, grow_height, across),
            Structure::Scroller(scroller) => {
                scroller.plan_along(level, context, self.sharing, height, grow_height, across)
            }
            Structure::Leaf(leaf) => {
                self.leaf_along(leaf, level, context, height, grow_height, across)
            }
        }
    }

    /// A leaf's plan in `width` with unbounded height.
    ///
    /// An ordinary leaf is offered unbounded height and takes the height it
    /// needs, which its plan keeps as both its height and its floor. A
    /// leaf that takes a range of heights is offered, where there is no
    /// room to limit it, the height it would take: its content's, and no
    /// less than its floor, which its plan records as its floor.
    ///
    /// Along an axis in which such a leaf is a boundary (`Child::boundary`)
    /// its content is not asked: it is planned at the width it was
    /// allocated and the height it is offered.
    fn leaf_across(
        &self,
        leaf: &Leaf<'a, H>,
        level: Level,
        context: &H::Context,
        width: f32,
    ) -> Result<Plan, Failure> {
        let floor = match &leaf.height {
            LeafHeight::Floor => {
                let size = H::size(
                    &leaf.content,
                    level,
                    context,
                    Offer::NeededHeight(Size::new(width, f32::INFINITY)),
                );
                return leaf_plan(width, f32::INFINITY, size, LeafSizes::exactly(size));
            }
            LeafHeight::Range { minimum } => minimum,
        };
        let boundary = self.boundary();
        // The floor in this width: asked here, once in a plan, and recorded
        // as the plan's floor. Measuring asked it with no width given, and
        // checked that answer; this one is another answer, checked here.
        let minimum = floor(level, context, width);
        if !finite_size(minimum) {
            return Err(Failure::invalid());
        }
        // The least height the view of a boundary may have when it is
        // shown (`LeafSizes`): none at all where its content is not asked
        // its height, and what the content said it needs where planning
        // asks it, below.
        let mut least_height = 0.0;
        let offered = if boundary.width && !boundary.height {
            // It does not grow in height, so it takes its content's height
            // up to the room; and its measurement, made without its
            // content, does not hold that height. The one question put to
            // its content: the height it needs at this width.
            let needed = H::size(
                &leaf.content,
                level,
                context,
                Offer::NeededHeight(Size::new(width, f32::INFINITY)),
            );
            if !fits(needed.width, width) {
                return Err(too_wide(needed.width, width));
            }
            // A view that fills its height needs none of its own: its
            // floor.
            let needed_height = if needed.height == f32::INFINITY {
                minimum.height
            } else {
                needed.height
            };
            if !finite_size(Size::new(needed.width, needed_height)) {
                return Err(Failure::invalid());
            }
            least_height = needed_height;
            ranged_length(false, minimum.height, needed_height, f32::INFINITY)
        } else {
            // What it measures: its content's height, or, for a boundary
            // along its height, its floor, since measuring has no room to
            // grow into either. So what it wanted is already settled, and
            // is only held to the floor it has in this width.
            let measured = self.query(level, context);
            ranged_length(
                false,
                minimum.height,
                measured.preferred.height,
                f32::INFINITY,
            )
        };
        self.ranged_leaf_at(
            leaf,
            level,
            context,
            Size::new(width, offered),
            minimum.height,
            least_height,
        )
    }

    /// The plan of a leaf that takes a range of heights in the box it is
    /// `offered`, which both steps make: the first at the height the leaf
    /// would take with no room to limit it, the second at the height it is
    /// given.
    ///
    /// A boundary (`Child::boundary`) fills the box, and its view is not
    /// asked in it: the view may be anything up to the box, and no lower
    /// than `least_height`, which is what its content said it needs where
    /// planning asked. Any other is asked its size in the box, and must be
    /// that size again when it is shown. The plan is as high as the box,
    /// and `floor` is its floor of height.
    fn ranged_leaf_at(
        &self,
        leaf: &Leaf<'a, H>,
        level: Level,
        context: &H::Context,
        offered: Size,
        floor: f32,
        least_height: f32,
    ) -> Result<Plan, Failure> {
        let (sizes, size) = if self.boundary().any() {
            let sizes = LeafSizes {
                least: Size::new(0.0, least_height),
                most: offered,
            };
            (sizes, offered)
        } else {
            let size = H::size(&leaf.content, level, context, Offer::OfferedHeight(offered));
            (LeafSizes::exactly(size), size)
        };
        let mut plan = leaf_plan(offered.width, offered.height, size, sizes)?;
        plan.size.height = offered.height;
        plan.minimum_height = floor;
        Ok(plan)
    }

    /// A leaf's plan in `height`, from its plan across.
    ///
    /// An ordinary leaf took the height it needs, whatever the room, and
    /// that height may be more than the room has. A leaf that takes a range
    /// of heights is offered a height between its floor and the room (all
    /// of the room when it grows in height) and must fit in it as offered:
    /// what it would take is its height across, and its floor is the one
    /// that plan records (`ranged_length`). Its view is asked its size at
    /// that height only where the height differs from the one it was asked
    /// at across and it is not a boundary, whose view is not asked in its
    /// box.
    fn leaf_along(
        &self,
        leaf: &Leaf<'a, H>,
        level: Level,
        context: &H::Context,
        height: f32,
        grow_height: f32,
        across: Plan,
    ) -> Result<Plan, Failure> {
        let ranged = match &leaf.height {
            LeafHeight::Floor => false,
            LeafHeight::Range { .. } => true,
        };
        if !ranged {
            if !fits(across.size.height, height) {
                return Err(too_high(across.size.height, height));
            }
            return Ok(across);
        }
        let (width, floor) = (across.size.width, across.minimum_height);
        let grows = grow_height > 0.0;
        let offered = ranged_length(grows, floor, across.size.height, height);
        let boundary = self.boundary().any();
        let plan = if !boundary && offered == across.size.height {
            // The height it was asked at across: its plan is that one.
            across
        } else {
            // What the content of a boundary said it needs, where it was
            // asked (it grows in width only, and its plan across records
            // the answer) and that is within the box. Where it needs more
            // than the box, or is given all the room, it was not asked
            // about the box at all: no least height.
            let needed = across.leaf_sizes.map_or(0.0, |sizes| sizes.least.height);
            let least_height = if grows || needed > offered {
                0.0
            } else {
                needed
            };
            self.ranged_leaf_at(
                leaf,
                level,
                context,
                Size::new(width, offered),
                floor,
                least_height,
            )?
        };
        // The leaf was offered no less than its floor, which may be more
        // than the room has.
        if !fits(offered, height) {
            return Err(too_high(offered, height));
        }
        Ok(plan)
    }
}

/// The one rule for the length of something that ranges: the box of a
/// scroller along its way, and the height of a leaf that takes a range of
/// heights.
///
/// One that grows that way has the room, and where there is no room to
/// grow into (the room is unbounded) it is at its floor, `from`: it starts
/// from its floor, and what it holds says nothing about its own length.
/// One that does not grow is as long as it `wanted` (what it holds, up to
/// an upper end where it has one), and no longer than the room. Either is
/// never shorter than `from`; a room shorter than that does not hold the
/// part, which its planning checks for itself.
pub(crate) fn ranged_length(grows: bool, from: f32, wanted: f32, room: f32) -> f32 {
    if grows {
        if room.is_finite() {
            room.max(from)
        } else {
            from
        }
    } else {
        wanted.min(room).max(from)
    }
}

/// A leaf's plan from what its view answered: `size`, asked in `width` and
/// in the height `offered`, with the sizes the view may take when it is
/// shown. A size that is not one is invalid input, and one wider than the
/// width or higher than the offer does not fit: the leaf's own failures.
/// The parent reserves the allocated width even for shrink content, so the
/// plan is `width` wide.
fn leaf_plan(width: f32, offered: f32, size: Size, sizes: LeafSizes) -> Result<Plan, Failure> {
    if !finite_size(size) {
        return Err(Failure::invalid());
    }
    if !fits(size.width, width) {
        return Err(too_wide(size.width, width));
    }
    // Never true for an ordinary leaf: its size is finite here and its
    // offer unbounded.
    if !fits(size.height, offered) {
        return Err(too_high(size.height, offered));
    }
    let mut plan = Plan::leaf(Size::new(width, size.height));
    plan.leaf_sizes = Some(sizes);
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Invalid input is of neither length, whichever check gave it: a
    // sharing of a width or of a height that answers `InvalidInput` could
    // not use its numbers, and says nothing of a length that is short. A
    // failure to fit keeps the length of its check.
    #[test]
    fn invalid_input_is_of_no_length_whichever_check_gave_it() {
        for failure in [
            Failure::of_width(AllocationError::InvalidInput),
            Failure::of_height(AllocationError::InvalidInput),
            Failure::invalid(),
        ] {
            assert_eq!(failure.error(), AllocationError::InvalidInput);
            assert_eq!(failure.dimension(), None);
            assert!(failure.path().is_empty());
        }
        let short = AllocationError::NoFit {
            required: 2.0,
            available: 1.0,
        };
        assert_eq!(Failure::of_width(short).dimension(), Some(Dimension::Width));
        assert_eq!(
            Failure::of_height(short).dimension(),
            Some(Dimension::Height)
        );
    }
}
