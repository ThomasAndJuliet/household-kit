// SPDX-License-Identifier: GPL-3.0-only

//! Where a part stands in width its holder has left over
//! (`Child::centre_width`): the cases written out, and the properties of
//! the placement over many random rows and columns.

mod common;

use common::{Part, all_round, fixed, part};
use household_layout::{AllocationError, Child, Edge, Level, Measured, OwnStage, Plan, Size};

/// Where each child of `plan` starts, from the left.
fn starts(plan: &Plan) -> Vec<f32> {
    plan.children()
        .iter()
        .map(|placed| placed.position().x)
        .collect()
}

/// How wide each child of `plan` is.
fn widths(plan: &Plan) -> Vec<f32> {
    plan.children()
        .iter()
        .map(|placed| placed.plan().size().width)
        .collect()
}

fn planned(part: &Part, width: f32) -> Plan {
    part.query_at(Level::Preferred, &(), Size::new(width, 5000.0))
        .unwrap_or_else(|error| panic!("{error:?}"))
}

/// A part that grows from 100 to its cap of 160.
fn capped() -> Part {
    part(100.0, 40.0, 20.0).grow(1.0).cap_width(160.0)
}

// Across a column, each part by itself: a centred part narrower than the
// column stands in the middle of the column's width, the others at the
// left, and the column is as wide as it was given.
#[test]
fn a_centred_part_stands_in_the_middle_of_a_column() {
    let column = Child::column(
        vec![
            capped(),
            capped().centre_width(),
            fixed(100.0, 20.0).centre_width(),
            part(100.0, 40.0, 20.0).grow(1.0).centre_width(),
        ],
        8.0,
    )
    .grow(1.0);
    let plan = planned(&column, 900.0);
    assert_eq!(widths(&plan), [160.0, 160.0, 100.0, 900.0]);
    assert_eq!(starts(&plan), [0.0, 370.0, 400.0, 0.0]);
    assert_eq!(plan.size().width, 900.0);
    // Without the word the column is as wide as its widest part, as it
    // was.
    let plain = Child::column(vec![capped(), fixed(100.0, 20.0)], 8.0).grow(1.0);
    let plan = planned(&plain, 900.0);
    assert_eq!(starts(&plan), [0.0, 0.0]);
    assert_eq!(plan.size().width, 160.0);
    // In a column no wider than the part, the word changes nothing.
    let narrow = Child::column(vec![capped().centre_width()], 8.0).grow(1.0);
    let plan = planned(&narrow, 120.0);
    assert_eq!((starts(&plan), plan.size().width), (vec![0.0], 120.0));
}

// Along a row, the parts together: half of the room left over before the
// first centred part and half after the last, the gaps unchanged.
#[test]
fn centred_parts_stand_together_in_the_middle_of_a_row() {
    let gap = 24.0;
    let row = |parts: Vec<Part>| Child::row(parts, gap).grow(1.0);
    let rail = || fixed(12.0, 20.0);
    // Two columns at their caps: together in the middle.
    let plan = planned(
        &row(vec![capped().centre_width(), capped().centre_width()]),
        900.0,
    );
    let before = (900.0 - 160.0 - gap - 160.0) / 2.0;
    assert_eq!(starts(&plan), [before, before + 160.0 + gap]);
    assert_eq!(plan.size().width, 900.0);
    // A column and a rail: the column in the middle of what the rail
    // leaves, the rail at the end.
    let plan = planned(&row(vec![capped().centre_width(), rail()]), 900.0);
    assert_eq!(
        starts(&plan),
        [(900.0 - 160.0 - gap - 12.0) / 2.0, 900.0 - 12.0]
    );
    // Between two fixed parts: they stay at the start and at the end.
    let plan = planned(
        &row(vec![
            fixed(50.0, 20.0),
            capped().centre_width(),
            fixed(70.0, 20.0),
        ]),
        900.0,
    );
    let left_over = 900.0 - 50.0 - 160.0 - 70.0 - 2.0 * gap;
    assert_eq!(
        starts(&plan),
        [0.0, 50.0 + gap + left_over / 2.0, 900.0 - 70.0]
    );
    // Only the first of three is centred: the others follow it to the end.
    let plan = planned(
        &row(vec![
            capped().centre_width(),
            fixed(50.0, 20.0),
            fixed(70.0, 20.0),
        ]),
        900.0,
    );
    assert_eq!(
        starts(&plan),
        [left_over / 2.0, 900.0 - 70.0 - gap - 50.0, 900.0 - 70.0]
    );
    // No centred part: packed from the left, and the row as wide as its
    // parts, as it was.
    let plan = planned(&row(vec![capped(), capped()]), 900.0);
    assert_eq!(starts(&plan), [0.0, 160.0 + gap]);
    assert_eq!(plan.size().width, 160.0 + gap + 160.0);
    // A part that grows and is below its cap takes the room: nothing is
    // left over, and the word changes nothing.
    let grower = || part(100.0, 40.0, 20.0).grow(1.0);
    let with = planned(&row(vec![capped().centre_width(), grower()]), 900.0);
    let without = planned(&row(vec![capped(), grower()]), 900.0);
    assert_eq!(with, without);
    assert_eq!(starts(&with), [0.0, 160.0 + gap]);
    // So does a holder that grows and whose own parts are narrower than
    // the width it took: the room is inside it, and not left over here.
    let holder = || Child::column(vec![fixed(100.0, 20.0)], 0.0).grow(1.0);
    let with = planned(
        &row(vec![holder(), fixed(50.0, 20.0).centre_width()]),
        900.0,
    );
    let without = planned(&row(vec![holder(), fixed(50.0, 20.0)]), 900.0);
    assert_eq!(with, without);
}

// Halves are not rounded: an odd pixel is split in two, as a row splits it
// when it centres a part on its height.
#[test]
fn an_odd_pixel_is_split_in_halves() {
    let column = Child::column(vec![fixed(100.0, 20.0).centre_width()], 0.0);
    assert_eq!(starts(&planned(&column, 901.0)), [400.5]);
    let row = Child::row(
        vec![fixed(100.0, 20.0).centre_width(), fixed(100.0, 20.0)],
        0.0,
    );
    assert_eq!(starts(&planned(&row, 901.0)), [350.5, 801.0]);
}

// Each row of a wrap is a row; and a column of one in a frame centres its
// part in what the frame's padding leaves.
#[test]
fn a_wrap_centres_by_rows_and_a_frame_by_a_column_of_one() {
    let wrap = Child::wrap(
        vec![
            fixed(300.0, 20.0).centre_width(),
            fixed(300.0, 20.0).centre_width(),
            fixed(300.0, 20.0).centre_width(),
        ],
        0.0,
    );
    // Two on the first row and one on the second, each row by itself.
    assert_eq!(starts(&planned(&wrap, 700.0)), [50.0, 350.0, 200.0]);
    let framed = Child::frame(
        Child::column(vec![capped().centre_width()], 0.0).grow(1.0),
        all_round(10.0),
        (),
        Edge::NotSeen,
    )
    .grow(1.0);
    let plan = planned(&framed, 900.0);
    assert_eq!(plan.size().width, 900.0);
    let mut boxes = Vec::new();
    framed.walk(Level::Preferred, &plan, |visit| {
        boxes.push((visit.position.x, visit.plan.size().width));
    });
    // The frame, the column in its padding, the part in the middle.
    assert_eq!(boxes, [(0.0, 900.0), (10.0, 880.0), (370.0, 160.0)]);
}

/// Where each part of `plan`, made by `part`, stands from the left and how
/// wide it is, in the order a walk visits them.
fn boxes(part: &Part, plan: &Plan) -> Vec<(f32, f32)> {
    let mut boxes = Vec::new();
    part.walk(Level::Preferred, plan, |visit| {
        boxes.push((visit.position.x, visit.plan.size().width));
    });
    boxes
}

// A frame holds one part. A centred part in it is planned as the only
// child of a column is: it takes of the frame's width what its capacity,
// its growth and its cap give it, stands in the middle of the rest, and
// the frame spans the width.
#[test]
fn a_frame_centres_its_content() {
    let framed =
        Child::frame(capped().centre_width(), all_round(10.0), (), Edge::NotSeen).grow(1.0);
    let plan = planned(&framed, 900.0);
    assert_eq!(plan.size(), Size::new(900.0, 40.0));
    // The frame, and the part in the middle of what its padding leaves.
    assert_eq!(boxes(&framed, &plan), [(0.0, 900.0), (370.0, 160.0)]);
    assert_eq!(plan.children()[0].position().y, 10.0);
    // A box that does not grow, and an odd pixel split in halves.
    let framed = Child::frame(
        fixed(100.0, 20.0).centre_width(),
        all_round(10.0),
        (),
        Edge::NotSeen,
    )
    .grow(1.0);
    let plan = planned(&framed, 901.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 901.0), (400.5, 100.0)]);
    // In a frame with no width to spare the word changes nothing.
    let framed =
        Child::frame(capped().centre_width(), all_round(10.0), (), Edge::NotSeen).grow(1.0);
    let plan = planned(&framed, 140.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 140.0), (10.0, 120.0)]);
    // A frame that does not grow, where its holder allocates it the width
    // it prefers (a column does): as wide as its content and its padding,
    // with nothing to stand in the middle of.
    let framed = || Child::frame(capped().centre_width(), all_round(10.0), (), Edge::NotSeen);
    let column = Child::column(vec![framed()], 0.0);
    let plan = planned(&column, 900.0);
    assert_eq!(
        boxes(&column, &plan),
        [(0.0, 120.0), (0.0, 120.0), (10.0, 100.0)]
    );
    // At a root the same frame takes the room, as a column would: there is
    // a part to place in it (`a_frame_at_a_root_takes_the_room_its_centred_content_stands_in`).
    let framed = framed();
    let plan = planned(&framed, 900.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 900.0), (370.0, 160.0)]);
    // Without the word the content stands where the padding ends, and is
    // as wide there as its cap lets it grow, as it is in a column: a frame
    // gives its part no more than the part may have.
    let framed = Child::frame(capped(), all_round(10.0), (), Edge::NotSeen).grow(1.0);
    let plan = planned(&framed, 900.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 900.0), (10.0, 160.0)]);
}

// A part planned as a root takes the whole room where it has parts to set
// out in it, and otherwise only the width it prefers. A holder of one part
// whose part is centred has something to place in the room, so it takes
// the room too: the word does not silently do nothing because the holder
// does not grow. It is as wide, and its part stands where it stood, as
// with a column of one round the part, which is how a host centred a lone
// part before these holders did it.
#[test]
fn a_frame_at_a_root_takes_the_room_its_centred_content_stands_in() {
    let block = || fixed(100.0, 20.0).centre_width();
    let framed = Child::frame(block(), all_round(10.0), (), Edge::NotSeen);
    let plan = planned(&framed, 900.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 900.0), (400.0, 100.0)]);
    let in_a_column = Child::frame(
        Child::column(vec![block()], 0.0),
        all_round(10.0),
        (),
        Edge::NotSeen,
    );
    let before = planned(&in_a_column, 900.0);
    assert_eq!(
        boxes(&in_a_column, &before),
        [(0.0, 900.0), (10.0, 880.0), (400.0, 100.0)]
    );
    // Through a frame round the frame, and through forms.
    let nested = Child::frame(
        Child::frame(block(), all_round(10.0), (), Edge::NotSeen),
        all_round(5.0),
        (),
        Edge::NotSeen,
    );
    let plan = planned(&nested, 900.0);
    assert_eq!(
        boxes(&nested, &plan),
        [(0.0, 900.0), (5.0, 890.0), (400.0, 100.0)]
    );
    let family = Child::forms(
        (
            Level::Preferred,
            Child::frame(block(), all_round(10.0), (), Edge::NotSeen),
        ),
        vec![],
    );
    let plan = planned(&family, 900.0);
    assert_eq!(plan.size().width, 900.0);
    assert_eq!(plan.children()[0].position().x, 400.0);
    // As a stage of an own root, which plans its stage as a root.
    let own = Child::own_root(
        vec![],
        OwnStage::given(Child::frame(block(), all_round(10.0), (), Edge::NotSeen)),
    );
    let plan = planned(&own, 900.0);
    assert_eq!(
        boxes(&own, &plan),
        [(0.0, 900.0), (0.0, 900.0), (400.0, 100.0)]
    );
    // Its cap still holds, as a column's does at a root.
    let framed = Child::frame(block(), all_round(10.0), (), Edge::NotSeen).cap_width(500.0);
    let plan = planned(&framed, 900.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 500.0), (200.0, 100.0)]);
    // Without the word a frame round a box is as wide as the box and its
    // padding, as it was.
    let framed = Child::frame(fixed(100.0, 20.0), all_round(10.0), (), Edge::NotSeen);
    let plan = planned(&framed, 900.0);
    assert_eq!(boxes(&framed, &plan), [(0.0, 120.0), (10.0, 100.0)]);
}

// A centred part in a frame inside a fixed height, where the frame is
// planned along that height inside the first step of the part that holds
// the fixed height: it stands where it was planned across.
#[test]
fn a_centred_content_keeps_its_place_in_a_frame_of_a_fixed_height() {
    let framed = Child::frame(
        capped().centre_width().grow_height(1.0),
        all_round(10.0),
        (),
        Edge::NotSeen,
    )
    .grow(1.0)
    .grow_height(1.0)
    .fixed_dimensions(None, Some(200.0));
    let plan = planned(&framed, 900.0);
    assert_eq!(plan.size(), Size::new(900.0, 200.0));
    let frame = &plan.children()[0];
    assert_eq!(frame.plan().size(), Size::new(900.0, 200.0));
    let content = &frame.plan().children()[0];
    assert_eq!((content.position().x, content.position().y), (370.0, 10.0));
    assert_eq!(content.plan().size(), Size::new(160.0, 180.0));
}

// The height a frame is given goes to a centred content as to any other:
// the content keeps where it stands across.
#[test]
fn a_centred_content_keeps_its_place_when_its_frame_is_given_height() {
    let framed = Child::frame(
        capped().centre_width().grow_height(1.0),
        all_round(10.0),
        (),
        Edge::NotSeen,
    )
    .grow(1.0)
    .grow_height(1.0);
    let plan = framed
        .query_at(Level::Preferred, &(), Size::new(900.0, 300.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(900.0, 300.0));
    let content = &plan.children()[0];
    assert_eq!((content.position().x, content.position().y), (370.0, 10.0));
    assert_eq!(content.plan().size(), Size::new(160.0, 280.0));
}

// A centred content is measured by its holder, and a measurement that is
// not a size is invalid input, as it is for a child of a column. Here the
// height is negative, which the frame's own measurement hides under its
// padding, and which no allocation of width reads.
#[test]
fn a_centred_content_that_does_not_measure_is_invalid_input() {
    let unmeasured = || {
        fixed(100.0, 20.0)
            .with_measurement(|_, _| Measured {
                preferred: Size::new(100.0, -5.0),
                minimum: Size::new(100.0, -5.0),
            })
            .centre_width()
    };
    let room = Size::new(900.0, 5000.0);
    let framed = Child::frame(unmeasured(), all_round(10.0), (), Edge::NotSeen).grow(1.0);
    assert_eq!(
        framed.plan_width(Level::Preferred, &(), room.width, room.height),
        Err(AllocationError::InvalidInput)
    );
    let own = Child::own_root(vec![], OwnStage::given(unmeasured())).grow(1.0);
    assert_eq!(
        own.plan_width(Level::Preferred, &(), room.width, room.height),
        Err(AllocationError::InvalidInput)
    );
}

// A stage of an own root is one part too, and a centred one is planned the
// same way: by its capacity, in the middle, the own root as wide as it was
// given.
#[test]
fn an_own_root_centres_its_stage() {
    let own = Child::own_root(vec![], OwnStage::given(capped().centre_width())).grow(1.0);
    let plan = planned(&own, 900.0);
    assert_eq!(boxes(&own, &plan), [(0.0, 900.0), (370.0, 160.0)]);
    // A centred stage made of parts is as wide as it prefers, where a
    // stage that is not centred takes the room for its parts to be set out
    // in: the part that grows has 100, not 900.
    let stage = || {
        Child::column(
            vec![fixed(100.0, 20.0), part(60.0, 40.0, 20.0).grow(1.0)],
            0.0,
        )
    };
    let own = Child::own_root(vec![], OwnStage::given(stage().centre_width())).grow(1.0);
    let plan = planned(&own, 900.0);
    assert_eq!(
        boxes(&own, &plan),
        [(0.0, 900.0), (400.0, 100.0), (400.0, 100.0), (400.0, 100.0)]
    );
    let own = Child::own_root(vec![], OwnStage::given(stage())).grow(1.0);
    let plan = planned(&own, 900.0);
    assert_eq!(
        boxes(&own, &plan),
        [(0.0, 900.0), (0.0, 900.0), (0.0, 100.0), (0.0, 900.0)]
    );
    // A stage too wide for the room is passed over, centred or not.
    let own = Child::own_root(
        vec![OwnStage::given(fixed(300.0, 20.0).centre_width())],
        OwnStage::given(fixed(100.0, 20.0).centre_width()),
    )
    .grow(1.0);
    let plan = planned(&own, 200.0);
    assert_eq!(plan.children()[0].index(), 1);
    assert_eq!(boxes(&own, &plan), [(0.0, 200.0), (50.0, 100.0)]);
}

// An own root that grows in height, given more than its stage took, plans
// the stage along the room it has: a centred stage keeps where it stands
// across.
#[test]
fn a_centred_stage_keeps_its_place_when_its_own_root_is_given_height() {
    let own = Child::own_root(
        vec![],
        OwnStage::given(fixed(100.0, 20.0).centre_width().grow_height(1.0)),
    )
    .grow(1.0)
    .grow_height(1.0);
    let plan = own
        .query_at(Level::Preferred, &(), Size::new(900.0, 300.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(900.0, 300.0));
    let stage = &plan.children()[0];
    assert_eq!((stage.position().x, stage.position().y), (400.0, 0.0));
    assert_eq!(stage.plan().size(), Size::new(100.0, 300.0));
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
}

/// What a random part declares.
#[derive(Clone, Copy)]
struct Declared {
    preferred: f32,
    minimum: f32,
    grow: f32,
    cap: f32,
    centred: bool,
}

impl Declared {
    fn random(numbers: &mut Numbers) -> Self {
        let minimum = (numbers.next() * 150.0).floor();
        Self {
            minimum,
            preferred: minimum + (numbers.next() * 150.0).floor(),
            grow: if numbers.next() < 0.4 {
                0.0
            } else {
                1.0 + (numbers.next() * 3.0).floor()
            },
            cap: if numbers.next() < 0.3 {
                f32::INFINITY
            } else {
                (numbers.next() * 500.0).floor()
            },
            centred: numbers.next() < 0.4,
        }
    }

    /// The part, with the word or without it.
    fn part(self, with_the_word: bool) -> Part {
        let part = part(self.preferred, self.minimum, 20.0)
            .grow(self.grow)
            .cap_width(self.cap);
        if with_the_word && self.centred {
            part.centre_width()
        } else {
            part
        }
    }
}

// Over 50,000 random rows and as many columns, of 1 to 6 parts, none of
// which says centred: every part stands where it stood before the word
// existed, bit for bit. A row's parts are packed from the left (each
// starts where the one before ends, and the gap), and the row is as wide
// as they are; a column's parts are at the left, and it is as wide as its
// widest.
#[test]
fn without_the_word_every_part_stands_where_it_did() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let mut planned_cases = 0;
    for _ in 0..50_000 {
        let count = 1 + (numbers.next() * 6.0) as usize;
        let declared: Vec<_> = (0..count).map(|_| Declared::random(&mut numbers)).collect();
        let gap = (numbers.next() * 30.0).floor();
        let room = Size::new((numbers.next() * 2500.0).floor(), 5000.0);
        let parts = || declared.iter().map(|part| part.part(false)).collect();

        let row = Child::row(parts(), gap).grow(1.0);
        if let Ok(plan) = row.query_at(Level::Preferred, &(), room) {
            planned_cases += 1;
            // The sum the row made before, in its order.
            let mut along = 0.0_f32;
            for (at, (start, width)) in starts(&plan).into_iter().zip(widths(&plan)).enumerate() {
                if at > 0 {
                    along += gap;
                }
                assert_eq!(start.to_bits(), along.to_bits());
                along += width;
            }
            assert_eq!(plan.size().width.to_bits(), along.to_bits());
        }

        let column = Child::column(parts(), gap).grow(1.0);
        if let Ok(plan) = column.query_at(Level::Preferred, &(), room) {
            assert!(starts(&plan).iter().all(|start| start.to_bits() == 0));
            let widest = widths(&plan).into_iter().fold(0.0_f32, f32::max);
            assert_eq!(plan.size().width.to_bits(), widest.to_bits());
        }
    }
    assert!(planned_cases > 20_000, "{planned_cases}");
}

// Over 50,000 random rows of 1 to 6 parts, some of which say centred,
// against the same row without the word:
// - no part's width changes;
// - where a part that grows is below its cap, or no room is left over, or
//   no part says centred, the plan is the same, bit for bit;
// - otherwise the parts before the first centred one stay, those from the
//   first to the last move by half of the room left over, and those after
//   the last by all of it: so the halves are equal, the gaps between parts
//   are unchanged, nothing overlaps and nothing leaves the row, which is
//   as wide as its room.
#[test]
fn a_rows_left_over_room_is_split_round_its_centred_parts() {
    let mut numbers = Numbers(0xD1B5_4A32_D192_ED03);
    let (mut moved_cases, mut still_cases) = (0, 0);
    for _ in 0..50_000 {
        let count = 1 + (numbers.next() * 6.0) as usize;
        let declared: Vec<_> = (0..count).map(|_| Declared::random(&mut numbers)).collect();
        let gap = (numbers.next() * 30.0).floor();
        let room = Size::new((numbers.next() * 2500.0).floor(), 5000.0);
        let row = |with_the_word: bool| {
            let parts = declared
                .iter()
                .map(|part| part.part(with_the_word))
                .collect();
            Child::row(parts, gap)
                .grow(1.0)
                .query_at(Level::Preferred, &(), room)
        };
        let (Ok(without), Ok(with)) = (row(false), row(true)) else {
            assert_eq!(row(false).is_ok(), row(true).is_ok());
            continue;
        };
        let (was, now, wide) = (starts(&without), starts(&with), widths(&with));
        assert_eq!(wide, widths(&without));
        let below_its_cap = declared
            .iter()
            .zip(&wide)
            .any(|(part, width)| part.grow > 0.0 && *width < part.cap);
        let left_over = room.width - without.size().width;
        let first = declared.iter().position(|part| part.centred);
        let last = declared.iter().rposition(|part| part.centred);
        let (Some(first), Some(last)) = (first, last) else {
            assert_eq!(with, without);
            continue;
        };
        if below_its_cap || left_over <= 0.0 {
            assert_eq!(with, without);
            still_cases += 1;
            continue;
        }
        moved_cases += 1;
        assert_eq!(with.size().width, room.width);
        assert_eq!(with.size().height, without.size().height);
        for at in 0..count {
            let by = if at < first {
                0.0
            } else if at <= last {
                left_over / 2.0
            } else {
                left_over
            };
            assert_eq!(now[at].to_bits(), (was[at] + by).to_bits());
            // In the row, and after the part before it by the gap at least.
            assert!(now[at] >= 0.0 && now[at] + wide[at] <= room.width + 0.01);
            if at > 0 {
                let between = now[at] - (now[at - 1] + wide[at - 1]);
                assert!(between >= gap - 0.01, "{between} {gap}");
                // The gaps are the row's, but the two that take the halves.
                if at != first && at != last + 1 {
                    assert!((between - gap).abs() < 0.01, "{between} {gap}");
                }
            }
        }
        // The halves: before the first centred part, and after the last.
        let gap_before = if first > 0 { gap } else { 0.0 };
        let before = now[first]
            - gap_before
            - if first > 0 {
                now[first - 1] + wide[first - 1]
            } else {
                0.0
            };
        let end_of_last = now[last] + wide[last];
        let after = if last + 1 < count {
            now[last + 1] - gap - end_of_last
        } else {
            room.width - end_of_last
        };
        assert!((before - left_over / 2.0).abs() < 0.01, "{before}");
        assert!((after - left_over / 2.0).abs() < 0.01, "{after}");
    }
    // The cases are of both sorts.
    assert!(moved_cases > 3_000, "{moved_cases}");
    assert!(still_cases > 3_000, "{still_cases}");
}

// Over 50,000 random columns of 1 to 6 parts, some of which say centred:
// each centred part narrower than the column is in the middle of its
// width, every other part at the left, none leaves the column, no width
// or height changes, and the column is as wide as its room where a part
// moved and as it was where none did.
#[test]
fn a_columns_centred_parts_stand_in_the_middle_each_by_itself() {
    let mut numbers = Numbers(0x94D0_49BB_1331_11EB);
    let mut moved_cases = 0;
    for _ in 0..50_000 {
        let count = 1 + (numbers.next() * 6.0) as usize;
        let declared: Vec<_> = (0..count).map(|_| Declared::random(&mut numbers)).collect();
        let gap = (numbers.next() * 30.0).floor();
        let room = Size::new((numbers.next() * 2500.0).floor(), 5000.0);
        let column = |with_the_word: bool| {
            let parts = declared
                .iter()
                .map(|part| part.part(with_the_word))
                .collect();
            Child::column(parts, gap)
                .grow(1.0)
                .query_at(Level::Preferred, &(), room)
        };
        let (Ok(without), Ok(with)) = (column(false), column(true)) else {
            assert_eq!(column(false).is_ok(), column(true).is_ok());
            continue;
        };
        let wide = widths(&with);
        assert_eq!(wide, widths(&without));
        assert_eq!(with.size().height, without.size().height);
        let mut moved = false;
        for ((part, start), width) in declared.iter().zip(starts(&with)).zip(&wide) {
            if part.centred && *width < room.width {
                assert_eq!(start.to_bits(), ((room.width - width) / 2.0).to_bits());
                assert!(start + width <= room.width);
                moved = true;
            } else {
                assert_eq!(start.to_bits(), 0);
            }
        }
        if moved {
            moved_cases += 1;
            assert_eq!(with.size().width, room.width);
        } else {
            assert_eq!(with, without);
        }
    }
    assert!(moved_cases > 10_000, "{moved_cases}");
}

/// Every box of `plan`, made by `part`: where it is and its size, as bits,
/// in the order a walk visits them.
fn every_box(part: &Part, plan: &Plan) -> Vec<[u32; 4]> {
    let mut boxes = Vec::new();
    part.walk(Level::Preferred, plan, |visit| {
        let size = visit.plan.size();
        boxes.push([visit.position.x, visit.position.y, size.width, size.height].map(f32::to_bits));
    });
    boxes
}

// Over 20,000 random centred parts, a box or a row of two boxes, each as
// the content of a frame and as the one stage of an own root, the holder
// growing or not, planned as a root, against the
// same part in a column of one in that holder, which is how a host centred
// a lone part before these holders did it: the holder and every part are
// in the same place with the same size, bit for bit, the column's own box
// apart; and where one does not fit, the other fails with the same error.
#[test]
fn a_centred_lone_part_stands_where_a_column_of_one_put_it() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    let (mut moved, mut failed) = (0, 0);
    for _ in 0..20_000 {
        let first = Declared::random(&mut numbers);
        let second = Declared::random(&mut numbers);
        let in_a_row = numbers.next() < 0.4;
        let gap = (numbers.next() * 30.0).floor();
        let lone = || {
            if in_a_row {
                Child::row(vec![first.part(false), second.part(false)], gap)
                    .grow(first.grow)
                    .cap_width(second.cap)
                    .centre_width()
            } else {
                first.part(false).centre_width()
            }
        };
        let padding = all_round((numbers.next() * 20.0).floor());
        let room = Size::new((numbers.next() * 2500.0).floor(), 5000.0);
        // Half of the holders grow, and half do not: at a root the second
        // half is as wide as the room only because it has a part to place.
        let grow = if numbers.next() < 0.5 { 1.0 } else { 0.0 };
        let holders: [(Part, Part); 2] = [
            (
                Child::frame(lone(), padding, (), Edge::NotSeen).grow(grow),
                Child::frame(Child::column(vec![lone()], 0.0), padding, (), Edge::NotSeen)
                    .grow(grow),
            ),
            (
                Child::own_root(vec![], OwnStage::given(lone())).grow(grow),
                Child::own_root(vec![], OwnStage::given(Child::column(vec![lone()], 0.0)))
                    .grow(grow),
            ),
        ];
        for (direct, in_a_column) in holders {
            let planned = |part: &Part| part.query_at(Level::Preferred, &(), room);
            match (planned(&direct), planned(&in_a_column)) {
                (Ok(plan), Ok(before)) => {
                    let boxes = every_box(&direct, &plan);
                    // The column of one is the second box a walk visits.
                    let mut expected = every_box(&in_a_column, &before);
                    expected.remove(1);
                    assert_eq!(boxes, expected);
                    if plan.children()[0].position().x > before.children()[0].position().x {
                        moved += 1;
                    }
                }
                (Err(error), Err(before)) => {
                    assert_eq!(error, before);
                    failed += 1;
                }
                (now, before) => panic!("{now:?} where a column of one gave {before:?}"),
            }
        }
    }
    assert!(moved > 10_000, "{moved}");
    assert!(failed > 1_000, "{failed}");
}
