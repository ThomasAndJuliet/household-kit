// SPDX-License-Identifier: GPL-3.0-only

//! Stages: a short list of (level, part) pairs a host declares in order,
//! and the first of them that fits.
//!
//! A host does not ask for one plan at one level. It declares what it
//! would rather show and what it can live with: the same part at
//! successive levels, or different parts (a toolbar, then the toolbar with
//! its labels hidden, then a menu button), each with the level it is
//! planned at. The engine plans them in the declared order and keeps the
//! first that fits ([`choose_stage`]); a stage that does not fit is
//! dropped with nothing kept of it. Nothing is promoted to a level the host
//! did not declare, and when no stage fits the answer says so ([`NoFit`]),
//! so the host shows its own fallback rather than something clipped. A
//! host that tells its reader why asks [`choose_stage_blaming`] instead,
//! which chooses the same stage and, when none fits, gives what each stage
//! lacked and the part it lacked it in.
//!
//! A list that must show something has a last stage that is shown whether
//! it fits or not, and asks [`choose_shown`]: the first of the earlier
//! stages that fits, or else the last, in the room where it fits and
//! otherwise in the room it needs at least, which the host then shows in
//! something that scrolls. It is also what places a stage in the room: a
//! stage that says it is centred stands in the middle of the room's width
//! ([`Chosen::position`]).
//!
//! All three are readings of one loop (`first_fitting`), which tries the
//! stages in order and stops at the first with a plan. The first two plan
//! a stage as a bare root (`first_as_a_root`) and the third places it in
//! the room; they differ besides in what is kept of a stage that has no
//! plan.
//!
//! A popup or a hover card chooses among the same stages, together with
//! where it is attached ([`crate::attach`], [`crate::hover`]).
//!
//! How a list of stages reaches the engine. A host keeps its stages in its
//! own type, with its own handle on each part (household-widgets'
//! `Stage { level, content }` holds the widgets' `Child`, a public struct
//! the apps build). The engine reads a stage through [`AsStage`]: its level
//! and a reference to its part. So it chooses over the host's own slice of
//! stages, with no copy of a part and no list built for the purpose, and it
//! can hand a stage of that slice back to the host as the host's own (a
//! hover card commits each region it tries through the host:
//! [`crate::hover::place_hover`]). [`Stage`] is the engine's own stage,
//! for a host with nothing more to keep on one.

use crate::plan::Alone;
use crate::{Child, Failure, Host, Level, Plan, Point, Sides, Size, valid_available};

/// No declared stage supplied complete fitting geometry. Nothing is implicitly
/// hidden, clipped, scrolled or promoted to a stronger undeclared level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoFit {
    pub attempted: usize,
}

/// A stage as the engine reads it: the level it is planned at and its part.
///
/// The host is a parameter of the trait, so that a host may implement it
/// for its own public stage with a host type it keeps private: an impl
/// whose header names a private type is private itself. Every function
/// over stages infers the host from the one impl the stage has.
pub trait AsStage<'a, H: Host> {
    /// The one level the stage's part is planned at.
    fn level(&self) -> Level;

    /// The stage's part.
    fn part(&self) -> &Child<'a, H>;
}

/// One exact level and part in a host's ordered list of stages.
pub struct Stage<'a, H: Host> {
    pub level: Level,
    pub part: Child<'a, H>,
}

impl<'a, H: Host> Stage<'a, H> {
    pub fn new(level: Level, part: Child<'a, H>) -> Self {
        Self { level, part }
    }
}

impl<'a, H: Host> AsStage<'a, H> for Stage<'a, H> {
    fn level(&self) -> Level {
        self.level
    }

    fn part(&self) -> &Child<'a, H> {
        &self.part
    }
}

/// The stage chosen: its index in the declared list, its level, and its
/// part's plan there.
#[derive(Clone, Debug, PartialEq)]
pub struct StagePlan {
    pub stage_index: usize,
    pub level: Level,
    pub plan: Plan,
}

/// Each of `stages` planned by `plan`, in the declared order, until one has
/// a plan: that stage, its number in the list, and what its planning gave.
/// The failure of each stage tried before it is handed to `gave_way` with
/// the stage's number, as it fails. Nothing where no stage has a plan.
///
/// This is the one loop over a list of stages. How a stage is planned is
/// its caller's: as a bare root (`first_as_a_root`, for `choose_stage`
/// and `choose_stage_blaming`), or placed in the room (`choose_shown`). So is what is kept of a failure:
/// nothing, the failure, or the failure with its stage's number.
fn first_fitting<'s, S, T>(
    stages: &'s [S],
    mut plan: impl FnMut(&'s S) -> Result<T, Failure>,
    mut gave_way: impl FnMut(usize, Failure),
) -> Option<(usize, &'s S, T)> {
    for (index, stage) in stages.iter().enumerate() {
        match plan(stage) {
            Ok(planned) => return Some((index, stage, planned)),
            Err(failure) => gave_way(index, failure),
        }
    }
    None
}

/// The first of `stages`, in the declared order, whose part has a plan in
/// `available` as a bare root at its level (`Child::query_at_blaming`),
/// with its number and its level; each failure before it goes to
/// `gave_way` as it is met. `choose_stage` and `choose_stage_blaming` are
/// this, and differ only in what they keep of a failure.
fn first_as_a_root<'a, H: Host, S: AsStage<'a, H>>(
    stages: &[S],
    context: &H::Context,
    available: Size,
    mut gave_way: impl FnMut(Failure),
) -> Option<StagePlan> {
    first_fitting(
        stages,
        |stage| {
            stage
                .part()
                .query_at_blaming(stage.level(), context, available)
        },
        |_, failure| gave_way(failure),
    )
    .map(|(stage_index, stage, plan)| StagePlan {
        stage_index,
        level: stage.level(),
        plan,
    })
}

/// The first stage, in the declared order, whose part fits in `available`
/// at its level (`Child::query_at`), with its plan; `NoFit` with the number
/// of stages tried when none does.
pub fn choose_stage<'a, H: Host, S: AsStage<'a, H>>(
    stages: &[S],
    context: &H::Context,
    available: Size,
) -> Result<StagePlan, NoFit> {
    first_as_a_root(stages, context, available, |_| {}).ok_or(NoFit {
        attempted: stages.len(),
    })
}

/// The first stage that fits, as `choose_stage` chooses it; and when none
/// does, what each stage lacked: one [`Failure`] per stage tried, in the
/// declared order (`Child::query_at_blaming`), whose path starts at that
/// stage's part.
///
/// The stages are planned exactly as `choose_stage` plans them
/// (`first_as_a_root`), so the plan chosen is the same, and so is
/// everything asked of the host on the way. The difference is only what is
/// kept of a stage that does not fit: `choose_stage` drops its failure and
/// counts it (`NoFit`); this keeps it, so a host can say which part of
/// each stage could not be fitted (the charts do, in the words they give
/// their reader). The failures are collected as the stages fail, so a
/// stage that fits after some that did not has cost their failures too.
pub fn choose_stage_blaming<'a, H: Host, S: AsStage<'a, H>>(
    stages: &[S],
    context: &H::Context,
    available: Size,
) -> Result<StagePlan, Vec<Failure>> {
    let mut failures = Vec::new();
    first_as_a_root(stages, context, available, |failure| {
        failures.push(failure);
    })
    .ok_or(failures)
}

/// What a list of stages that must show something shows in a room
/// ([`choose_shown`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    /// The stage shown: its index in the list (the last stage's is the
    /// number of earlier ones), its level, and its plan.
    pub stage: StagePlan,
    /// Where the plan stands in `planned_in`: at the start, or, for a stage
    /// that says it is centred (`Child::centre_width`) and came out
    /// narrower than the room, in the middle of the room's width. A plan
    /// has no position of its own, so this is the one place a stage at the
    /// root of a list is placed.
    pub position: Point,
    /// The room the stage was planned in: the room given, or, for a last
    /// stage that does not fit it, the room made as wide and as high as
    /// that stage needs at least.
    pub planned_in: Size,
    /// Every stage that has no plan in the room given, in the declared
    /// order, each once, with the first failure met planning it there. The
    /// stage shown is among them exactly where it is the last and the room
    /// was made larger for it (`Chosen::in_a_larger_room`).
    pub gave_way: Vec<(usize, Failure)>,
}

impl Chosen {
    /// Whether the stage shown is the last one in a room made larger than
    /// the room given, because it has no plan in that: what a host shows
    /// in something that scrolls. Then, and only then, the stage shown is
    /// itself among the stages that gave way, and it is the last of them,
    /// since no stage comes after it.
    ///
    /// This is the one answer to the question. A comparison of
    /// `planned_in` with the room would need the room, which is the
    /// caller's and not kept here.
    pub fn in_a_larger_room(&self) -> bool {
        self.gave_way
            .last()
            .is_some_and(|(index, _)| *index == self.stage.stage_index)
    }
}

/// A stage planned in a room: where it stands there, and its plan.
struct InRoom {
    position: Point,
    plan: Plan,
}

impl InRoom {
    /// What a stage's first step gave (`Child::root_across_alone`), with
    /// the plan its second step made of that step's plan.
    fn new(before: f32, plan: Plan) -> Self {
        Self {
            position: Point::new(before, 0.0),
            plan,
        }
    }
}

/// `stage` planned in `room` and placed in its width. The two steps are a
/// root's (`Child::query_at_blaming`), with one difference: a stage that
/// says it is centred is planned alone in the room's width, as the only
/// child of a column is, and stands in the middle of what it leaves
/// (`Child::root_across_alone`).
fn in_room<'a, H: Host, S: AsStage<'a, H>>(
    stage: &S,
    context: &H::Context,
    room: Size,
) -> Result<InRoom, Failure> {
    if !valid_available(room) {
        return Err(Failure::invalid());
    }
    let (level, part) = (stage.level(), stage.part());
    let Alone { before, plan, .. } =
        part.root_across_alone(level, context, room.width, Sides::NONE)?;
    let plan = part.plan_along(level, context, room.height, 0.0, plan)?;
    Ok(InRoom::new(before, plan))
}

/// A list's last stage as it is shown: in the room where it fits, and
/// otherwise in the room it needs at least.
struct Last {
    shown: InRoom,
    /// The room it was planned in.
    planned_in: Size,
    /// The first failure met planning it in the room given, where it does
    /// not fit there.
    gave_way: Option<Failure>,
}

/// `last` planned in `room` where it fits, and otherwise in the room it
/// needs at least, which is `room` made wider, higher, or both:
///
/// 1. Its first step in the room's width. Where that fails and the stage's
///    least width (`Child::least_width`) is more than the room's, the step
///    is taken again in the least width.
/// 2. Its second step in the room's height. Where that fails and the floor
///    of height of the first step's plan (`Plan::minimum_height`) is more
///    than the room's, the first step is taken once more, since the second
///    used its plan up, and the second in that floor.
///
/// So a last stage that fits is planned once, with no copy of its plan,
/// and one too high for the room costs a second first step. The other
/// shape, a copy of the first plan kept in case the second step fails,
/// would cost every layout a copy to save the failing case a step.
///
/// A failure in a room that cannot be made larger is the error: the stage
/// has no plan in any room this function would try. That is a failure in
/// the room it needs at least, and one in the room given where the stage's
/// least width or its floor of height says the room is enough, so that
/// there is no larger room to try: such a stage needs more than it says.
fn last_in_the_room_it_needs<'a, H: Host, S: AsStage<'a, H>>(
    last: &S,
    context: &H::Context,
    room: Size,
) -> Result<Last, Failure> {
    if !valid_available(room) {
        return Err(Failure::invalid());
    }
    let (level, part) = (last.level(), last.part());
    let across = |width: f32| part.root_across_alone(level, context, width, Sides::NONE);
    let (mut planned_in, mut gave_way) = (room, None);
    let first = match across(room.width) {
        Ok(first) => first,
        Err(failure) => {
            let least = part.least_width(level, context);
            if least > room.width {
                planned_in.width = least;
                gave_way = Some(failure);
                across(least)?
            } else {
                return Err(failure);
            }
        }
    };
    let (before, floor) = (first.before, first.plan.minimum_height);
    let shown = match part.plan_along(level, context, room.height, 0.0, first.plan) {
        Ok(plan) => InRoom::new(before, plan),
        Err(failure) => {
            if floor > room.height {
                planned_in.height = floor;
                gave_way.get_or_insert(failure);
                let Alone { before, plan, .. } = across(planned_in.width)?;
                InRoom::new(before, part.plan_along(level, context, floor, 0.0, plan)?)
            } else {
                return Err(failure);
            }
        }
    };
    Ok(Last {
        shown,
        planned_in,
        gave_way,
    })
}

/// What a list of stages that must show something shows in `room`: the
/// first of `earlier` whose plan fits, in the declared order, or else
/// `last`, in `room` where it fits, and otherwise in the room it needs at
/// least ([`Chosen`]).
///
/// The last stage is an argument of its own, so a list with no stage
/// cannot be asked. Its index is the number of earlier stages.
///
/// A stage is placed as well as planned: one that says it is centred
/// stands in the middle of the room's width ([`Chosen::position`]), and
/// its plan is its own, with no part round it.
///
/// A room unbounded along a way is the engine's own unbounded room there:
/// the stages are planned in it, and it is never made larger along that
/// way.
///
/// An error only where the last stage has no plan in the room it needs at
/// least (`InvalidInput` somewhere in it, a room that is not a size, or a
/// part that needs more than it says): then nothing has a plan, and the
/// error is every stage's failure, in order, each with its stage's index.
/// The last stage's is the one met in the largest room tried, which is the
/// one that says why no room shows it.
pub fn choose_shown<'a, H: Host, S: AsStage<'a, H>>(
    earlier: &[S],
    last: &S,
    context: &H::Context,
    room: Size,
) -> Result<Chosen, Vec<(usize, Failure)>> {
    let mut gave_way = Vec::new();
    let fitting = first_fitting(
        earlier,
        |stage| in_room(stage, context, room),
        |index, failure| gave_way.push((index, failure)),
    );
    if let Some((stage_index, stage, InRoom { position, plan })) = fitting {
        return Ok(Chosen {
            stage: StagePlan {
                stage_index,
                level: stage.level(),
                plan,
            },
            position,
            planned_in: room,
            gave_way,
        });
    }
    let stage_index = earlier.len();
    match last_in_the_room_it_needs(last, context, room) {
        Ok(Last {
            shown: InRoom { position, plan },
            planned_in,
            gave_way: in_the_room,
        }) => {
            gave_way.extend(in_the_room.map(|failure| (stage_index, failure)));
            Ok(Chosen {
                stage: StagePlan {
                    stage_index,
                    level: last.level(),
                    plan,
                },
                position,
                planned_in,
                gave_way,
            })
        }
        Err(failure) => {
            gave_way.push((stage_index, failure));
            Err(gave_way)
        }
    }
}
