// SPDX-License-Identifier: GPL-3.0-only

//! What a list of stages that must show something shows in a room
//! (`choose_shown`): the first of the earlier stages whose plan fits, or
//! else the last, in the room where it fits and otherwise in the room it
//! needs at least. The cases written out, then the sentence against many
//! random lists, and a centred stage against the column of one that a host
//! put round it before a list placed its stage.

mod common;

use common::{Part, Shape, fixed, named, part, stubborn, viewport};
use household_layout::{
    AllocationError, Child, Chosen, Dimension, Failure, Level, Plan, Point, Size, Stage,
    choose_shown, choose_stage, choose_stage_blaming,
};

fn stage(part: Part) -> Stage<'static, common::Boxes> {
    Stage::new(Level::Preferred, part)
}

fn no_fit(required: f32, available: f32) -> AllocationError {
    AllocationError::NoFit {
        required,
        available,
    }
}

/// What a failure says: its error, which length it is of, and its path.
fn said(failure: &Failure) -> (AllocationError, Option<Dimension>, Vec<usize>) {
    (
        failure.error(),
        failure.dimension(),
        failure.path().to_vec(),
    )
}

/// The stages that gave way, each with what its failure says.
fn gave_way(chosen: &Chosen) -> Vec<(usize, AllocationError, Option<Dimension>, Vec<usize>)> {
    chosen
        .gave_way
        .iter()
        .map(|(stage, failure)| {
            let (error, dimension, path) = said(failure);
            (*stage, error, dimension, path)
        })
        .collect()
}

fn at(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// A row of two boxes that needs 300 of width and is 20 high.
fn wide_row() -> Part {
    Child::row(
        vec![
            named("a", part(200.0, 150.0, 20.0)),
            named("b", part(200.0, 150.0, 20.0)),
        ],
        0.0,
    )
}

/// A column of two boxes, 60 high each, that needs 100 of width.
fn tall_column() -> Part {
    Child::column(
        vec![
            named("a", part(100.0, 100.0, 60.0)),
            named("b", part(100.0, 100.0, 60.0)),
        ],
        0.0,
    )
}

// The first of the earlier stages that fits is shown, in the room, where
// the room has it; the stages before it gave way, each with what it
// lacked, and the last stage is not planned.
#[test]
fn the_first_earlier_stage_that_fits_is_shown_in_the_room() {
    let earlier = [stage(wide_row()), stage(tall_column())];
    let last = stage(fixed(10.0, 10.0));
    let room = Size::new(250.0, 200.0);
    let chosen = choose_shown(&earlier, &last, &(), room).unwrap();
    assert_eq!(chosen.stage.stage_index, 1);
    assert_eq!(chosen.stage.level, Level::Preferred);
    assert_eq!(chosen.position, at(0.0, 0.0));
    assert_eq!(chosen.planned_in, room);
    assert_eq!(
        gave_way(&chosen),
        [(0, no_fit(300.0, 250.0), Some(Dimension::Width), vec![])]
    );
    // It is the plan `choose_stage` gives the same list.
    let all = [
        stage(wide_row()),
        stage(tall_column()),
        stage(fixed(10.0, 10.0)),
    ];
    assert_eq!(Ok(chosen.stage), choose_stage(&all, &(), room));

    // In a room that has the first, nothing gave way.
    let chosen = choose_shown(&earlier, &last, &(), Size::new(400.0, 200.0)).unwrap();
    assert_eq!(chosen.stage.stage_index, 0);
    assert!(chosen.gave_way.is_empty());
}

// The last stage is shown where no earlier one fits: in the room, where it
// fits there, and it is then not among the stages that gave way.
#[test]
fn the_last_stage_is_shown_in_the_room_where_it_fits() {
    let earlier = [stage(wide_row()), stage(tall_column())];
    let last = stage(fixed(10.0, 10.0));
    let room = Size::new(250.0, 100.0);
    let chosen = choose_shown(&earlier, &last, &(), room).unwrap();
    assert_eq!(chosen.stage.stage_index, 2);
    assert_eq!(chosen.planned_in, room);
    assert_eq!(chosen.position, at(0.0, 0.0));
    assert_eq!(
        gave_way(&chosen),
        [
            (0, no_fit(300.0, 250.0), Some(Dimension::Width), vec![]),
            (1, no_fit(120.0, 100.0), Some(Dimension::Height), vec![]),
        ]
    );
    // A list of one stage: the last is the only one.
    let chosen = choose_shown(&[], &last, &(), room).unwrap();
    assert_eq!(chosen.stage.stage_index, 0);
    assert!(chosen.gave_way.is_empty());
}

// A last stage wider than the room is planned in its least width, and one
// higher than the room in its floor of height: the room it needs at least.
// It is then among the stages that gave way, with the first failure met
// planning it in the room.
#[test]
fn a_last_stage_that_does_not_fit_is_planned_in_the_room_it_needs() {
    // Too wide: 300 in a room of 250.
    let room = Size::new(250.0, 100.0);
    let chosen = choose_shown(&[], &stage(wide_row()), &(), room).unwrap();
    assert_eq!(chosen.planned_in, Size::new(300.0, 100.0));
    assert_eq!(chosen.stage.plan.size(), Size::new(300.0, 20.0));
    assert_eq!(
        gave_way(&chosen),
        [(0, no_fit(300.0, 250.0), Some(Dimension::Width), vec![])]
    );

    // Too high: 120 in a room of 100.
    let chosen = choose_shown(&[], &stage(tall_column()), &(), room).unwrap();
    assert_eq!(chosen.planned_in, Size::new(250.0, 120.0));
    assert_eq!(chosen.stage.plan.size().height, 120.0);
    assert_eq!(
        gave_way(&chosen),
        [(0, no_fit(120.0, 100.0), Some(Dimension::Height), vec![])]
    );

    // Both: the room is made as wide and as high as the stage needs, and
    // the failure kept is the first met, which is the one of width.
    let both = || {
        Child::column(
            vec![named("row", wide_row()), named("column", tall_column())],
            0.0,
        )
    };
    let chosen = choose_shown(&[stage(wide_row())], &stage(both()), &(), room).unwrap();
    assert_eq!(chosen.stage.stage_index, 1);
    assert_eq!(chosen.planned_in, Size::new(300.0, 140.0));
    assert_eq!(chosen.stage.plan.size(), Size::new(300.0, 140.0));
    assert_eq!(
        gave_way(&chosen),
        [
            (0, no_fit(300.0, 250.0), Some(Dimension::Width), vec![]),
            (1, no_fit(300.0, 250.0), Some(Dimension::Width), vec![]),
        ]
    );

    // A part that takes a range of heights is given its floor: the
    // viewport's is 10.
    let chosen = choose_shown(&[], &stage(viewport()), &(), Size::new(250.0, 5.0)).unwrap();
    assert_eq!(chosen.planned_in, Size::new(250.0, 10.0));
    assert_eq!(chosen.stage.plan.size().height, 10.0);
}

// What the room it needs at least is planned from: the plan in that room is
// the plan `query_at_blaming` gives there.
#[test]
fn the_plan_in_the_room_it_needs_is_the_plan_of_that_room() {
    let both = || {
        Child::column(
            vec![named("row", wide_row()), named("column", tall_column())],
            0.0,
        )
    };
    let chosen = choose_shown(&[], &stage(both()), &(), Size::new(250.0, 100.0)).unwrap();
    assert_eq!(
        Ok(chosen.stage.plan),
        both().query_at_blaming(Level::Preferred, &(), chosen.planned_in)
    );
}

// A room unbounded along one way is never made larger along it: a stage
// has all the width, or all the height, there is.
#[test]
fn an_unbounded_room_is_not_made_larger() {
    let room = Size::new(f32::INFINITY, 100.0);
    let chosen = choose_shown(&[], &stage(tall_column()), &(), room).unwrap();
    assert_eq!(chosen.planned_in, Size::new(f32::INFINITY, 120.0));
    let room = Size::new(250.0, f32::INFINITY);
    let chosen = choose_shown(&[], &stage(wide_row()), &(), room).unwrap();
    assert_eq!(chosen.planned_in, Size::new(300.0, f32::INFINITY));
    let room = Size::new(f32::INFINITY, f32::INFINITY);
    let chosen = choose_shown(&[stage(wide_row())], &stage(tall_column()), &(), room).unwrap();
    assert_eq!((chosen.stage.stage_index, chosen.planned_in), (0, room));
}

// A last stage that has no plan in the room it needs at least: an error,
// with every stage's failure in order. The last stage's is the one met in
// the largest room tried, which says why no room shows it.
#[test]
fn a_last_stage_with_no_plan_in_any_room_is_an_error() {
    // A leaf that measures 10 by 10 and has no size at a finite width.
    let broken = || named("broken", Child::leaf(Shape::Broken));
    let failures = choose_shown(
        &[stage(wide_row())],
        &stage(broken()),
        &(),
        Size::new(250.0, 100.0),
    )
    .unwrap_err();
    let each: Vec<_> = failures
        .iter()
        .map(|(stage, failure)| (*stage, said(failure)))
        .collect();
    assert_eq!(
        each,
        [
            (0, (no_fit(300.0, 250.0), Some(Dimension::Width), vec![])),
            (1, (AllocationError::InvalidInput, None, vec![])),
        ]
    );

    // A row whose second part is 120 wide whatever it is given and says it
    // can be 40: the row's least width, 80, fits the room, so no wider
    // room is its least, and the failure is the part's in the room.
    let understated = || {
        Child::row(
            vec![
                named("a", part(40.0, 40.0, 10.0)),
                named("wide", fixed(120.0, 10.0).minimum_width(|_, _| 40.0)),
            ],
            0.0,
        )
    };
    let failures =
        choose_shown(&[], &stage(understated()), &(), Size::new(100.0, 100.0)).unwrap_err();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        said(&failures[0].1),
        (no_fit(120.0, 60.0), Some(Dimension::Width), vec![1])
    );

    // The same in a room narrower than its least width: it is tried in its
    // least width, where the part has 40, and the failure kept is that
    // one, of the largest room tried.
    let failures =
        choose_shown(&[], &stage(understated()), &(), Size::new(60.0, 100.0)).unwrap_err();
    assert_eq!(
        said(&failures[0].1),
        (no_fit(120.0, 40.0), Some(Dimension::Width), vec![1])
    );

    // The same along the height. A leaf that says it can be as low as 10
    // and is 60 high however little it is offered: its floor fits the
    // room, so no higher room is its floor, and the failure is the leaf's
    // in the room.
    let failures = choose_shown(&[], &stage(stubborn()), &(), Size::new(100.0, 40.0)).unwrap_err();
    assert_eq!(
        said(&failures[0].1),
        (no_fit(60.0, 40.0), Some(Dimension::Height), vec![])
    );

    // In a room lower than its floor it is tried in its floor, and the
    // failure kept is the one met there.
    let failures = choose_shown(&[], &stage(stubborn()), &(), Size::new(100.0, 5.0)).unwrap_err();
    assert_eq!(
        said(&failures[0].1),
        (no_fit(60.0, 10.0), Some(Dimension::Height), vec![])
    );

    // A room that is no size shows nothing.
    let failures = choose_shown(
        &[],
        &stage(fixed(10.0, 10.0)),
        &(),
        Size::new(f32::NAN, 10.0),
    )
    .unwrap_err();
    assert_eq!(
        said(&failures[0].1),
        (AllocationError::InvalidInput, None, vec![])
    );
}

/// A part that grows from 100 to its cap of 160.
fn capped() -> Part {
    part(100.0, 40.0, 20.0).grow(1.0).cap_width(160.0)
}

// A centred stage is planned alone in the room's width and stands in the
// middle of it; a stage that does not say centred stands at the start. The
// plan is the stage's own, with no part round it.
#[test]
fn a_centred_stage_stands_in_the_middle_of_the_room() {
    let room = Size::new(900.0, 100.0);
    let chosen = choose_shown(&[], &stage(capped().centre_width()), &(), room).unwrap();
    assert_eq!(chosen.position, at(370.0, 0.0));
    assert_eq!(chosen.stage.plan.size(), Size::new(160.0, 20.0));
    assert!(chosen.stage.plan.children().is_empty());

    let chosen = choose_shown(&[], &stage(capped()), &(), room).unwrap();
    assert_eq!(chosen.position, at(0.0, 0.0));
    assert_eq!(chosen.stage.plan.size(), Size::new(160.0, 20.0));

    // A centred row with a cap: it is as wide as its cap, where a row at a
    // root takes the room, and its parts are set out in that.
    let row = || {
        Child::row(vec![capped(), capped()], 0.0)
            .grow(1.0)
            .cap_width(300.0)
            .centre_width()
    };
    let chosen = choose_shown(&[stage(wide_row())], &stage(row()), &(), room).unwrap();
    assert_eq!(chosen.stage.stage_index, 0);
    let chosen = choose_shown(&[stage(row())], &stage(wide_row()), &(), room).unwrap();
    assert_eq!(chosen.position, at(300.0, 0.0));
    assert_eq!(chosen.stage.plan.size().width, 300.0);

    // In unbounded width there is no middle.
    let unbounded = Size::new(f32::INFINITY, 100.0);
    let chosen = choose_shown(&[], &stage(capped().centre_width()), &(), unbounded).unwrap();
    assert_eq!(chosen.position, at(0.0, 0.0));

    // A centred last stage in a room too low for it keeps its place across:
    // it is centred in what is planned as it would be in the room.
    let tall = || {
        Child::column(
            vec![part(100.0, 100.0, 60.0), part(100.0, 100.0, 60.0)],
            0.0,
        )
        .centre_width()
    };
    let chosen = choose_shown(&[], &stage(tall()), &(), Size::new(900.0, 100.0)).unwrap();
    assert_eq!(chosen.planned_in, Size::new(900.0, 120.0));
    assert_eq!(chosen.position, at(400.0, 0.0));
}

// A hidden stage shows nothing, at the start of the room, whether or not it
// says it is centred, and nothing is asked of it: the part here would fit
// no room. It has a plan (the hidden one), so it is the stage shown, and
// as an earlier stage it is shown before any after it.
#[test]
fn a_hidden_stage_shows_nothing_at_the_start_centred_or_not() {
    let hidden = || part(5000.0, 5000.0, 5000.0).hidden_when(|level| level == Level::Preferred);
    let room = Size::new(400.0, 100.0);
    for part in [hidden(), hidden().centre_width()] {
        let chosen = choose_shown(&[], &stage(part), &(), room).unwrap();
        assert!(chosen.stage.plan.is_hidden());
        assert_eq!(chosen.stage.plan.size(), Size::ZERO);
        assert_eq!(chosen.position, at(0.0, 0.0));
        assert_eq!(chosen.planned_in, room);
        assert!(chosen.gave_way.is_empty());
        assert!(!chosen.in_a_larger_room());
    }
    for part in [hidden(), hidden().centre_width()] {
        let chosen = choose_shown(&[stage(part)], &stage(tall_column()), &(), room).unwrap();
        assert_eq!(chosen.stage.stage_index, 0);
        assert!(chosen.stage.plan.is_hidden());
        assert_eq!(chosen.position, at(0.0, 0.0));
    }
}

// Whether the stage shown is the last in a room made larger
// (`Chosen::in_a_larger_room`): not for an earlier stage, whatever gave way
// before it; not for a last stage that fits the room; and for a last stage
// too wide, too high, or both.
#[test]
fn a_last_stage_that_does_not_fit_is_in_a_larger_room_and_no_other_is() {
    let room = Size::new(250.0, 100.0);
    let larger = |earlier: Vec<Part>, last: Part| {
        let earlier: Vec<_> = earlier.into_iter().map(stage).collect();
        choose_shown(&earlier, &stage(last), &(), room)
            .unwrap()
            .in_a_larger_room()
    };
    assert!(!larger(vec![], part(100.0, 100.0, 20.0)));
    assert!(!larger(vec![wide_row()], part(100.0, 100.0, 20.0)));
    assert!(!larger(
        vec![wide_row(), part(100.0, 100.0, 20.0)],
        tall_column()
    ));
    assert!(larger(vec![], wide_row()));
    assert!(larger(vec![], tall_column()));
    assert!(larger(vec![wide_row()], tall_column()));
}

/// Numbers in 0..1 from a fixed start, the same on every run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, limit: f32) -> f32 {
        (self.next() * limit).floor()
    }
}

/// A random box: what it prefers, what it can go down to, how high, and
/// whether it grows.
#[derive(Clone, Copy)]
struct Declared {
    preferred: f32,
    minimum: f32,
    height: f32,
    grow: f32,
    cap: f32,
}

impl Declared {
    fn random(numbers: &mut Numbers) -> Self {
        let minimum = numbers.below(200.0);
        Self {
            minimum,
            preferred: minimum + numbers.below(200.0),
            height: 1.0 + numbers.below(120.0),
            grow: if numbers.next() < 0.5 { 0.0 } else { 1.0 },
            cap: if numbers.next() < 0.6 {
                f32::INFINITY
            } else {
                numbers.below(600.0)
            },
        }
    }

    fn part(self) -> Part {
        part(self.preferred, self.minimum, self.height)
            .grow(self.grow)
            .cap_width(self.cap)
    }
}

/// How a random stage is put together from its boxes.
#[derive(Clone, Copy)]
enum Holder {
    Alone,
    Row,
    Column,
    Wrap,
    /// A column with a part that takes a range of heights and grows in
    /// height; the column says that it grows in height too, as a view's
    /// column does for what is inside it.
    Ranged,
}

/// A random stage, which can be built any number of times.
#[derive(Clone)]
struct Recipe {
    boxes: Vec<Declared>,
    holder: Holder,
    gap: f32,
    centred: bool,
}

impl Recipe {
    fn random(numbers: &mut Numbers) -> Self {
        let count = 1 + numbers.below(3.0) as usize;
        Self {
            boxes: (0..count).map(|_| Declared::random(numbers)).collect(),
            holder: match numbers.below(5.0) as u32 {
                0 => Holder::Alone,
                1 => Holder::Row,
                2 => Holder::Column,
                3 => Holder::Wrap,
                _ => Holder::Ranged,
            },
            gap: numbers.below(12.0),
            centred: numbers.next() < 0.3,
        }
    }

    /// The stage's part, with the word centred or without it.
    fn part(&self, with_the_word: bool) -> Part {
        let parts = || self.boxes.iter().map(|declared| declared.part()).collect();
        let first = self.boxes[0];
        let part = match self.holder {
            Holder::Alone => first.part(),
            Holder::Row => Child::row(parts(), self.gap).grow(first.grow),
            Holder::Column => Child::column(parts(), self.gap).grow(first.grow),
            Holder::Wrap => Child::wrap(parts(), self.gap).grow(first.grow),
            Holder::Ranged => {
                let mut parts: Vec<Part> = parts();
                parts.push(viewport().grow_height(1.0));
                Child::column(parts, self.gap)
                    .grow(first.grow)
                    .grow_height(1.0)
            }
        };
        if with_the_word && self.centred {
            part.centre_width()
        } else {
            part
        }
    }
}

fn random_room(numbers: &mut Numbers) -> Size {
    let length = |numbers: &mut Numbers, limit: f32| {
        if numbers.next() < 0.05 {
            f32::INFINITY
        } else {
            numbers.below(limit)
        }
    };
    Size::new(length(numbers, 700.0), length(numbers, 300.0))
}

// The sentence, over 40,000 random lists of one to four stages, none
// centred, each in a random room: the stage shown is the first of the
// earlier ones that `query_at_blaming` plans in the room, with that plan;
// or else the last, with its plan in the room where it has one, and
// otherwise in the room made as wide as its least width and as high as its
// floor of height there, with the plan of that room. The stages that gave
// way are exactly those before the one shown, and the last where its room
// was made larger, each with the failure `query_at_blaming` gives in the
// room, or for the last the first met by its two steps.
#[test]
fn the_stage_shown_is_the_first_that_fits_or_the_last_in_the_room_it_needs() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let (mut earlier_shown, mut last_in_room, mut widened, mut raised, mut nothing) =
        (0, 0, 0, 0, 0);
    for _ in 0..40_000 {
        let recipes: Vec<Recipe> = (0..1 + numbers.below(4.0) as usize)
            .map(|_| Recipe::random(&mut numbers))
            .collect();
        let room = random_room(&mut numbers);
        let stages: Vec<_> = recipes
            .iter()
            .map(|recipe| stage(recipe.part(false)))
            .collect();
        let (last, earlier) = stages.split_last().unwrap();
        let in_the_room = |stage: &Stage<'static, common::Boxes>| {
            stage.part.query_at_blaming(stage.level, &(), room)
        };
        let shown = choose_shown(earlier, last, &(), room);

        // The first of the earlier stages with a plan in the room.
        let first = earlier.iter().position(|stage| in_the_room(stage).is_ok());
        if let Some(index) = first {
            let chosen = shown.unwrap();
            assert_eq!(chosen.stage.stage_index, index);
            assert!(!chosen.in_a_larger_room());
            assert_eq!(Ok(chosen.stage.plan), in_the_room(&earlier[index]));
            assert_eq!((chosen.planned_in, chosen.position), (room, at(0.0, 0.0)));
            let expected: Vec<_> = earlier[..index]
                .iter()
                .enumerate()
                .map(|(stage_index, stage)| (stage_index, in_the_room(stage).unwrap_err()))
                .collect();
            assert_eq!(chosen.gave_way, expected);
            earlier_shown += 1;
            continue;
        }
        let mut expected: Vec<_> = earlier
            .iter()
            .enumerate()
            .map(|(stage_index, stage)| (stage_index, in_the_room(stage).unwrap_err()))
            .collect();
        let index = earlier.len();

        // The last stage in the room.
        if let Ok(plan) = in_the_room(last) {
            let chosen = shown.unwrap();
            assert_eq!((chosen.stage.stage_index, chosen.planned_in), (index, room));
            assert_eq!(chosen.stage.plan, plan);
            assert_eq!(chosen.gave_way, expected);
            assert!(!chosen.in_a_larger_room());
            last_in_room += 1;
            continue;
        }

        // The room it needs at least: as wide as its least width where
        // that is more than the room's, and as high as the floor of height
        // of its plan in that width where that is more than the room's.
        let in_room = in_the_room(last).unwrap_err();
        let least = last.part.least_width(last.level, &());
        let width = if least > room.width {
            least
        } else {
            room.width
        };
        let across = last
            .part
            .query_at_blaming(last.level, &(), Size::new(width, f32::INFINITY));
        let needed = across.as_ref().ok().map(|plan| {
            let floor = plan.minimum_height();
            Size::new(
                width,
                if floor > room.height {
                    floor
                } else {
                    room.height
                },
            )
        });
        let plan = needed
            .filter(|needed| *needed != room)
            .and_then(|needed| last.part.query_at_blaming(last.level, &(), needed).ok());
        match (shown, plan, needed) {
            (Ok(chosen), Some(plan), Some(needed)) => {
                assert_eq!(
                    (chosen.stage.stage_index, chosen.planned_in),
                    (index, needed)
                );
                assert_eq!(chosen.stage.plan, plan);
                assert_eq!(chosen.position, at(0.0, 0.0));
                // The first failure met: the one of the first step in the
                // room's width where there is one, which is the room's own
                // failure, since width is checked before height.
                expected.push((index, in_room));
                assert_eq!(chosen.gave_way, expected);
                assert!(chosen.in_a_larger_room());
                if needed.width > room.width {
                    widened += 1;
                }
                if needed.height > room.height {
                    raised += 1;
                }
            }
            (Err(failures), None, _) => {
                assert_eq!(failures.len(), index + 1);
                assert_eq!(failures[..index], expected[..]);
                nothing += 1;
            }
            (shown, plan, needed) => panic!(
                "{shown:?} where the room it needs is {needed:?} and its plan there {plan:?}"
            ),
        }
    }
    assert!(earlier_shown > 5_000, "{earlier_shown}");
    assert!(last_in_room > 2_000, "{last_in_room}");
    assert!(widened > 2_000, "{widened}");
    assert!(raised > 2_000, "{raised}");
    // Nothing shown: only a room with no length at all along a way, which
    // these honest stages never make.
    assert_eq!(nothing, 0);
}

/// Every box of `plan`, made by `part`: where it is, from `origin`, and its
/// size, as bits, in the order a walk visits them.
fn every_box(part: &Part, plan: &Plan, origin: Point) -> Vec<[u32; 4]> {
    let mut boxes = Vec::new();
    part.walk(Level::Preferred, plan, |visit| {
        let size = visit.plan.size();
        boxes.push(
            [
                origin.x + visit.position.x,
                origin.y + visit.position.y,
                size.width,
                size.height,
            ]
            .map(f32::to_bits),
        );
    });
    boxes
}

/// The failures of a list's stages against those of the same list with
/// each centred stage in a column of one: the same stages, in the same
/// order. A stage that is not centred is the same part in both, and its
/// failure is equal. A centred stage's failure is of the same length, and:
///
/// - of width, or of invalid input, it is the same error about the same
///   part: found by the stage itself in both (its floor against the room,
///   an empty path in both), or found inside the stage, where the column's
///   path has its child's step, 0, in front;
/// - of height, the column's is its own, with an empty path: a column
///   shares the room's height among its children by their floors before
///   any is planned along, so it finds the shortage itself, with its
///   child's whole floor as what is required, where the stage alone names
///   the first part inside it that is too high.
///
/// It adds to `met` how many centred failures of each of the three kinds
/// it saw: found by the stage itself, found inside it, of height.
fn same_failures(
    recipes: &[Recipe],
    now: &[(usize, Failure)],
    before: &[(usize, Failure)],
    met: &mut [usize; 3],
) {
    assert_eq!(now.len(), before.len());
    for ((stage, now), (in_a_column, before)) in now.iter().zip(before) {
        assert_eq!(stage, in_a_column);
        if !recipes[*stage].centred {
            assert_eq!(now, before);
            continue;
        }
        assert_eq!(now.dimension(), before.dimension(), "{now:?} {before:?}");
        if now.dimension() == Some(Dimension::Height) {
            assert!(before.path().is_empty(), "{now:?} {before:?}");
            met[2] += 1;
            continue;
        }
        assert_eq!(now.error(), before.error(), "{now:?} {before:?}");
        if before.path().is_empty() {
            assert!(now.path().is_empty(), "{now:?} {before:?}");
            met[0] += 1;
        } else {
            assert_eq!(before.path(), [&[0][..], now.path()].concat());
            met[1] += 1;
        }
    }
}

// Over 40,000 random lists with centred stages among them, against the
// same lists with each centred stage in a column of one and the word on
// its part, which is how a host centred a stage before the list placed it:
// the same stage is shown, in the same room, and every box of it is in the
// same place with the same size, bit for bit, the column's own box apart;
// the stages that gave way are the same, each with the same failure as far
// as a column of one can have it (`same_failures`); and where nothing has a
// plan, neither has.
#[test]
fn a_centred_stage_stands_where_a_column_of_one_put_it() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    let (mut moved, mut scrolled, mut centred_shown) = (0, 0, 0);
    let mut met = [0; 3];
    for _ in 0..40_000 {
        let recipes: Vec<Recipe> = (0..1 + numbers.below(4.0) as usize)
            .map(|_| Recipe::random(&mut numbers))
            .collect();
        let room = random_room(&mut numbers);
        let direct: Vec<_> = recipes
            .iter()
            .map(|recipe| stage(recipe.part(true)))
            .collect();
        let in_a_column: Vec<_> = recipes
            .iter()
            .map(|recipe| {
                stage(if recipe.centred {
                    Child::column(vec![recipe.part(true)], 0.0)
                } else {
                    recipe.part(false)
                })
            })
            .collect();
        let shown = |stages: &[Stage<'static, common::Boxes>]| {
            let (last, earlier) = stages.split_last().unwrap();
            choose_shown(earlier, last, &(), room)
        };
        match (shown(&direct), shown(&in_a_column)) {
            (Ok(chosen), Ok(before)) => {
                let index = chosen.stage.stage_index;
                assert_eq!(index, before.stage.stage_index);
                assert_eq!(chosen.planned_in, before.planned_in);
                let boxes = every_box(&direct[index].part, &chosen.stage.plan, chosen.position);
                let mut expected = every_box(
                    &in_a_column[index].part,
                    &before.stage.plan,
                    before.position,
                );
                if recipes[index].centred {
                    // The column of one is the first box a walk visits.
                    expected.remove(0);
                    centred_shown += 1;
                    if chosen.position.x > 0.0 {
                        moved += 1;
                    }
                    if chosen.planned_in != room {
                        scrolled += 1;
                    }
                }
                assert_eq!(boxes, expected);
                assert_eq!(chosen.in_a_larger_room(), before.in_a_larger_room());
                assert_eq!(chosen.in_a_larger_room(), chosen.planned_in != room);
                same_failures(&recipes, &chosen.gave_way, &before.gave_way, &mut met);
            }
            (Err(failures), Err(before)) => same_failures(&recipes, &failures, &before, &mut met),
            (now, before) => panic!("{now:?} where a column of one gave {before:?}"),
        }
    }
    assert!(centred_shown > 5_000, "{centred_shown}");
    assert!(moved > 3_000, "{moved}");
    assert!(scrolled > 500, "{scrolled}");
    // A stage's floor of width is made of its parts' floors, so a
    // shortage of width in these stages, whose parts say what they need,
    // is found by the stage itself. One found inside is the next test.
    assert!(met[0] > 3_000 && met[2] > 3_000, "{met:?}");
    assert_eq!(met[1], 0);
}

// The failure inside a centred stage that the random lists never make: a
// part that is wider than it says it can be. The stage alone names the
// part; the column of one names it with its own step in front.
#[test]
fn a_failure_inside_a_centred_stage_has_the_columns_step_in_front() {
    let understated = || {
        Child::row(
            vec![
                part(40.0, 40.0, 10.0),
                fixed(120.0, 10.0).minimum_width(|_, _| 40.0),
            ],
            0.0,
        )
        .centre_width()
    };
    let room = Size::new(100.0, 100.0);
    let alone = choose_shown(&[], &stage(understated()), &(), room).unwrap_err();
    let in_a_column = choose_shown(
        &[],
        &stage(Child::column(vec![understated()], 0.0)),
        &(),
        room,
    )
    .unwrap_err();
    let lacked = (no_fit(120.0, 60.0), Some(Dimension::Width));
    assert_eq!(said(&alone[0].1), (lacked.0, lacked.1, vec![1]));
    assert_eq!(said(&in_a_column[0].1), (lacked.0, lacked.1, vec![0, 1]));
    let mut met = [0; 3];
    let recipe = Recipe {
        boxes: Vec::new(),
        holder: Holder::Row,
        gap: 0.0,
        centred: true,
    };
    same_failures(&[recipe], &alone, &in_a_column, &mut met);
    assert_eq!(met, [0, 1, 0]);
}

// Whether a part's least width fits a room (`Child::least_width_fits`) is
// what the first step of planning it as a root asks. Over 20,000 random
// stages, each in a random room: where it does not fit, the part has no
// plan there and the failure is its own, of width, with its least width
// as what is required; where it fits, these stages, whose parts say what
// they need, have no failure of width. And the written case of a part
// that needs more than it says: its least width fits and it fails for
// width all the same.
#[test]
fn a_least_width_that_fits_is_what_admits_a_root() {
    let mut numbers = Numbers(0xA076_1D64_78BD_642F);
    let (mut too_wide, mut admitted) = (0, 0);
    for _ in 0..20_000 {
        let part = Recipe::random(&mut numbers).part(false);
        let room = random_room(&mut numbers);
        let planned = part.query_at_blaming(Level::Preferred, &(), room);
        let least = part.least_width(Level::Preferred, &());
        if part.least_width_fits(Level::Preferred, &(), room.width) {
            admitted += 1;
            if let Err(failure) = planned {
                assert_ne!(failure.dimension(), Some(Dimension::Width), "{failure:?}");
            }
        } else {
            too_wide += 1;
            assert_eq!(
                said(&planned.unwrap_err()),
                (
                    no_fit(least, room.width),
                    Some(Dimension::Width),
                    Vec::new()
                )
            );
        }
    }
    assert!(
        too_wide > 3_000 && admitted > 3_000,
        "{too_wide} {admitted}"
    );

    let understated = fixed(120.0, 10.0).minimum_width(|_, _| 40.0);
    assert!(understated.least_width_fits(Level::Preferred, &(), 100.0));
    assert!(!understated.least_width_fits(Level::Preferred, &(), 39.0));
    let failure = understated
        .query_at_blaming(Level::Preferred, &(), Size::new(100.0, 50.0))
        .unwrap_err();
    assert_eq!(
        said(&failure),
        (no_fit(120.0, 100.0), Some(Dimension::Width), Vec::new())
    );
}

// `choose_stage` and `choose_stage_blaming` over the same random lists:
// the first stage `query_at_blaming` plans in the room, with that plan, or
// the number tried, or each stage's failure in order.
#[test]
fn the_two_older_choices_are_the_first_stage_with_a_plan() {
    let mut numbers = Numbers(0xD1B5_4A32_D192_ED03);
    let (mut chosen_count, mut none) = (0, 0);
    for _ in 0..20_000 {
        let stages: Vec<_> = (0..1 + numbers.below(4.0) as usize)
            .map(|_| stage(Recipe::random(&mut numbers).part(true)))
            .collect();
        let room = random_room(&mut numbers);
        let plans: Vec<_> = stages
            .iter()
            .map(|stage| stage.part.query_at_blaming(stage.level, &(), room))
            .collect();
        let first = plans.iter().position(Result::is_ok);
        let blaming = choose_stage_blaming(&stages, &(), room);
        let plain = choose_stage(&stages, &(), room);
        match first {
            Some(index) => {
                let chosen = blaming.unwrap();
                assert_eq!(chosen.stage_index, index);
                assert_eq!(Ok(&chosen.plan), plans[index].as_ref());
                assert_eq!(Ok(chosen), plain);
                chosen_count += 1;
            }
            None => {
                let failures: Vec<_> = plans.into_iter().map(Result::unwrap_err).collect();
                assert_eq!(blaming, Err(failures));
                assert_eq!(plain.unwrap_err().attempted, stages.len());
                none += 1;
            }
        }
    }
    assert!(chosen_count > 10_000, "{chosen_count}");
    assert!(none > 1_000, "{none}");
}
