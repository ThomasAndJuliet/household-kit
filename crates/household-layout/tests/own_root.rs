// SPDX-License-Identifier: GPL-3.0-only

//! An own root (`Child::own_root`): what it measures, which stage it takes
//! in a width, that it never chooses by height, the level its stages are
//! planned at, what its plan records, and how it behaves where any other
//! part does (hidden, fixed, growing, in a frame or in forms).
//!
//! The list in most tests is a setting row. Its label is 200 × 20 and its
//! control 80 × 30, with a gap of 8:
//!
//! - stage 0, the control beside the label: 288 wide, 30 high;
//! - stage 1, the control below the label: 200 wide, 58 high;
//! - stage 2, the same with a label that can narrow to 120 at 40 high:
//!   120 wide at least, 78 high.

mod common;

use common::{Boxes, Part, fixed, named, part};
use household_layout::{
    AllocationError, Child, Edge, Host, Level, Offer, OwnStage, Problem, Sides, Size, Stage,
    Structure, choose_stage, choose_stage_blaming,
};
use std::cell::Cell;
use std::rc::Rc;

const GAP: f32 = 8.0;

fn row_stages() -> Vec<Part> {
    let label = || fixed(200.0, 20.0);
    let control = || fixed(80.0, 30.0).weight(0.0);
    vec![
        named("beside", Child::row(vec![label(), control()], GAP)),
        named("below", Child::column(vec![label(), control()], GAP)),
        named(
            "wrapped",
            Child::column(vec![part(200.0, 120.0, 40.0), control()], GAP),
        ),
    ]
}

fn setting_row() -> Part {
    let mut stages = row_stages().into_iter().map(OwnStage::given);
    let (first, second, last) = (
        stages.next().unwrap(),
        stages.next().unwrap(),
        stages.next().unwrap(),
    );
    named("setting", Child::own_root(vec![first, second], last))
}

/// The stage an own root's plan records.
fn chosen(plan: &household_layout::Plan) -> usize {
    assert_eq!(plan.children().len(), 1, "one placement: the chosen stage");
    plan.children()[0].index()
}

#[test]
fn it_prefers_its_first_stage_and_can_go_as_narrow_as_its_narrowest() {
    let measured = setting_row().query(Level::Preferred, &());
    assert_eq!(measured.preferred, Size::new(288.0, 30.0));
    // The last stage's least width (the stages' are 288, 200, 120) and
    // the first stage's minimum height (theirs are 30, 58, 78).
    assert_eq!(measured.minimum, Size::new(120.0, 30.0));
}

#[test]
fn it_takes_the_first_stage_that_fits_the_width_and_that_stages_height() {
    let row = setting_row();
    for (width, stage, height) in [
        (400.0, 0, 30.0),
        (288.0, 0, 30.0),
        (287.99, 1, 58.0),
        (200.0, 1, 58.0),
        (199.99, 2, 78.0),
        (120.0, 2, 78.0),
    ] {
        let plan = row
            .query_at(Level::Preferred, &(), Size::new(width, 1000.0))
            .unwrap();
        assert_eq!(chosen(&plan), stage, "at {width}");
        // The part takes the width it is given and the stage's height,
        // which is its floor of height there.
        assert_eq!(plan.size(), Size::new(width, height), "at {width}");
        assert_eq!(plan.minimum_height(), height, "at {width}");
    }
}

#[test]
fn narrower_than_its_last_stage_it_fails_with_what_that_stage_lacked() {
    let row = setting_row();
    let failure = row
        .query_at_blaming(Level::Preferred, &(), Size::new(119.0, 1000.0))
        .unwrap_err();
    assert_eq!(
        failure.error(),
        AllocationError::NoFit {
            required: 120.0,
            available: 119.0
        }
    );
    // The root's own floor is checked before anything is planned.
    assert!(failure.path().is_empty());

    // Planned by a holder that gave it too little, the failure is what the
    // last stage lacked. (`plan_width` gives the error without its path;
    // the path into a stage is the subject of
    // `a_failure_inside_a_stage_is_named_through_the_stages_number`.)
    assert_eq!(
        row.plan_width(Level::Preferred, &(), 119.0, 1000.0)
            .unwrap_err(),
        AllocationError::NoFit {
            required: 120.0,
            available: 119.0
        }
    );
}

#[test]
fn it_never_takes_a_later_stage_because_an_earlier_one_is_too_tall() {
    // The first stage is tall and the last is short; both fit 100 wide.
    let list: Part = Child::own_root(
        vec![OwnStage::given(fixed(100.0, 50.0))],
        OwnStage::given(fixed(100.0, 10.0)),
    );
    let plan = list
        .query_at(Level::Preferred, &(), Size::new(100.0, 50.0))
        .unwrap();
    assert_eq!(chosen(&plan), 0);
    // In a room 20 high the first stage is still the one chosen, and it
    // does not fit: the list does not go on to its short stage.
    assert_eq!(
        list.query_at(Level::Preferred, &(), Size::new(100.0, 20.0)),
        Err(AllocationError::NoFit {
            required: 50.0,
            available: 20.0
        })
    );
}

#[test]
fn a_height_it_does_not_fit_is_for_the_holders_list_to_act_on() {
    let tall_then_short = || -> Part {
        Child::own_root(
            vec![OwnStage::given(fixed(100.0, 50.0))],
            OwnStage::given(fixed(100.0, 10.0)),
        )
    };
    // The holder's first stage shows the list; its second shows a short
    // box in its place.
    let stages = [
        Stage::<Boxes>::new(
            Level::Preferred,
            Child::column(vec![tall_then_short()], 0.0),
        ),
        Stage::new(
            Level::Preferred,
            Child::column(vec![fixed(100.0, 15.0)], 0.0),
        ),
    ];
    let roomy = choose_stage(&stages, &(), Size::new(100.0, 60.0)).unwrap();
    assert_eq!(roomy.stage_index, 0);
    let short = choose_stage(&stages, &(), Size::new(100.0, 20.0)).unwrap();
    assert_eq!(short.stage_index, 1);
    assert_eq!(short.plan.size(), Size::new(100.0, 15.0));
}

#[test]
fn a_stage_names_its_level_or_takes_the_holders() {
    // 100 wide from Preferred, 50 wide from Mild.
    let family = || -> Part {
        Child::forms(
            (Level::Preferred, fixed(100.0, 10.0)),
            vec![(Level::Mild, fixed(50.0, 10.0))],
        )
    };
    let list: Part = Child::own_root(
        vec![OwnStage::given(family())],
        OwnStage::at(Level::Strong, family()),
    );
    let at = |level, width| chosen(&list.query_at(level, &(), Size::new(width, 100.0)).unwrap());
    // The first stage at the holder's Preferred is 100 wide.
    assert_eq!(at(Level::Preferred, 100.0), 0);
    // At 60 it does not fit; the last stage, at its own Strong, is 50.
    assert_eq!(at(Level::Preferred, 60.0), 1);
    // A holder at Mild gives the first stage Mild, where it is 50 wide.
    assert_eq!(at(Level::Mild, 60.0), 0);
    // Measured at Preferred: prefers the first stage's 100, can go to 50.
    let measured = list.query(Level::Preferred, &());
    assert_eq!(measured.preferred.width, 100.0);
    assert_eq!(measured.minimum.width, 50.0);
}

#[test]
fn a_holder_shares_width_by_the_lists_measured_floor() {
    // Beside a fixed box 50 wide, with no gap. The list prefers 288 and
    // can go to 120, so a row of 300 gives it 250: its second stage.
    let row: Part = Child::row(vec![setting_row(), fixed(50.0, 10.0).weight(0.0)], 0.0);
    let wide = row
        .query_at(Level::Preferred, &(), Size::new(338.0, 1000.0))
        .unwrap();
    assert_eq!(chosen(wide.children()[0].plan()), 0);
    assert_eq!(wide.size().height, 30.0);
    let narrow = row
        .query_at(Level::Preferred, &(), Size::new(300.0, 1000.0))
        .unwrap();
    assert_eq!(chosen(narrow.children()[0].plan()), 1);
    assert_eq!(narrow.children()[0].plan().size(), Size::new(250.0, 58.0));
    assert_eq!(narrow.size().height, 58.0);
    // Below 120 + 50 the row does not fit, and says so as its own floor.
    assert_eq!(
        row.query_at(Level::Preferred, &(), Size::new(169.0, 1000.0)),
        Err(AllocationError::NoFit {
            required: 170.0,
            available: 169.0
        })
    );
}

#[test]
fn a_walk_visits_the_chosen_stage_at_its_level() {
    let list: Part = named(
        "list",
        Child::own_root(
            vec![OwnStage::given(named("first", fixed(100.0, 10.0)))],
            OwnStage::at(Level::Strong, named("last", fixed(50.0, 10.0))),
        ),
    );
    let plan = list
        .query_at(Level::Preferred, &(), Size::new(60.0, 100.0))
        .unwrap();
    let mut visits = Vec::new();
    list.walk(Level::Preferred, &plan, |visit| {
        visits.push((*visit.part.note(), visit.path.to_vec(), visit.level));
    });
    assert_eq!(
        visits,
        [
            ("list", vec![], Level::Preferred),
            ("last", vec![1], Level::Strong),
        ]
    );
}

#[test]
fn an_invalid_stage_makes_the_list_invalid() {
    let list: Part = Child::own_root(
        vec![OwnStage::given(fixed(100.0, 10.0))],
        OwnStage::given(fixed(50.0, 10.0).weight(f32::NAN)),
    );
    assert!(list.query(Level::Preferred, &()).minimum.width.is_nan());
    assert_eq!(
        list.query_at(Level::Preferred, &(), Size::new(200.0, 100.0)),
        Err(AllocationError::InvalidInput)
    );
}

/// Over a range of widths, and just either side of each change of stage:
/// the list takes the stage a stage list over the same parts takes in that
/// width with unbounded height (`choose_stage`), with the same plan; and it
/// fits exactly when the width is at least its measured least width.
#[test]
fn it_chooses_as_a_stage_list_over_the_same_parts_does() {
    let row = setting_row();
    let stages: Vec<_> = row_stages()
        .into_iter()
        .map(|part| Stage::<Boxes>::new(Level::Preferred, part))
        .collect();
    let least = row.query(Level::Preferred, &()).minimum.width;
    let mut widths: Vec<f32> = (0..=700).map(|step| 80.0 + step as f32 * 0.5).collect();
    for change in [120.0_f32, 200.0, 288.0] {
        widths.extend([
            change - 0.01,
            change - 0.0001,
            change,
            change + 0.0001,
            change + 0.01,
        ]);
    }
    for width in widths {
        let ours = row.query_at(Level::Preferred, &(), Size::new(width, 10_000.0));
        let theirs = choose_stage_blaming(&stages, &(), Size::new(width, f32::INFINITY));
        match (ours, theirs) {
            (Ok(ours), Ok(theirs)) => {
                assert_eq!(chosen(&ours), theirs.stage_index, "at {width}");
                assert_eq!(ours.children()[0].plan(), &theirs.plan, "at {width}");
                assert_eq!(ours.size().height, theirs.plan.size().height, "at {width}");
                assert_eq!(ours.size().width, width, "at {width}");
            }
            (Err(_), Err(_)) => {}
            (ours, theirs) => panic!("at {width}: {ours:?} against {theirs:?}"),
        }
        let fits = row
            .query_at(Level::Preferred, &(), Size::new(width, 10_000.0))
            .is_ok();
        // The engine's tolerance: a width within it of the floor fits.
        if (width - least).abs() > 0.001 {
            assert_eq!(fits, width >= least, "at {width}");
        }
    }
}

/// The stage list of a part that is an own root.
fn list_of(part: &Part) -> &household_layout::OwnRoot<'static, Boxes> {
    let Structure::OwnRoot(own) = part.structure() else {
        panic!("not an own root");
    };
    own
}

#[test]
fn a_well_formed_list_has_no_stage_that_can_never_be_chosen() {
    let row = setting_row();
    let own = list_of(&row);
    // Least widths 288, 200 and 120: each below the ones before it.
    assert!(
        own.never_chosen(Level::Preferred, &(), Sides::NONE)
            .is_empty()
    );
}

/// Stages 300, 100 and 200 wide (10, 20 and 30 high): the last can never be
/// chosen, since the second fits wherever it does.
fn ill_formed() -> (Part, Vec<Part>) {
    let stages = || vec![fixed(300.0, 10.0), fixed(100.0, 20.0), fixed(200.0, 30.0)];
    let mut own = stages().into_iter().map(OwnStage::given);
    let (first, second, last) = (
        own.next().unwrap(),
        own.next().unwrap(),
        own.next().unwrap(),
    );
    (Child::own_root(vec![first, second], last), stages())
}

#[test]
fn an_ill_formed_list_is_reported_and_declares_its_last_stages_floor() {
    let (list, parts) = ill_formed();
    let own = list_of(&list);
    assert_eq!(own.never_chosen(Level::Preferred, &(), Sides::NONE), [2]);
    // Measured, its floor is the last stage's 200, not the least, 100.
    assert_eq!(list.query(Level::Preferred, &()).minimum.width, 200.0);

    // What a stage list over the same parts chooses in each width: what
    // the part chose when measuring took the least over every stage.
    let stages: Vec<_> = parts
        .into_iter()
        .map(|part| Stage::<Boxes>::new(Level::Preferred, part))
        .collect();
    let every_stage = |width: f32| {
        choose_stage(&stages, &(), Size::new(width, f32::INFINITY))
            .ok()
            .map(|chosen| chosen.stage_index)
    };
    // Asked as a root, and held in a column, the part's floor is checked.
    let column: Part = Child::column(vec![ill_formed().0], 0.0);
    let as_root = |width: f32| {
        list.query_at(Level::Preferred, &(), Size::new(width, 1000.0))
            .ok()
            .map(|plan| chosen(&plan))
    };
    let held = |width: f32| {
        column
            .query_at(Level::Preferred, &(), Size::new(width, 1000.0))
            .ok()
            .map(|plan| chosen(plan.children()[0].plan()))
    };
    for (width, before, now) in [
        (90.0, None, None),
        // The one difference: 150 is below the declared floor of 200,
        // though the second stage would fit there.
        (150.0, Some(1), None),
        (250.0, Some(1), Some(1)),
        (350.0, Some(0), Some(0)),
    ] {
        assert_eq!(every_stage(width), before, "every stage, at {width}");
        assert_eq!(as_root(width), now, "as a root, at {width}");
        assert_eq!(held(width), now, "held, at {width}");
    }
    assert_eq!(
        list.query_at(Level::Preferred, &(), Size::new(150.0, 1000.0)),
        Err(AllocationError::NoFit {
            required: 200.0,
            available: 150.0
        })
    );
}

/// A host that counts how often each leaf is asked its size.
struct Counted;

impl Host for Counted {
    type Leaf = (Rc<Cell<usize>>, Size);
    type Context = ();
    type Note = ();
    type Chrome = ();

    fn size(leaf: &Self::Leaf, _: Level, _: &(), _: Offer) -> Size {
        leaf.0.set(leaf.0.get() + 1);
        leaf.1
    }
}

#[test]
fn a_measurement_asks_the_first_and_the_last_stage_only() {
    for length in 1..=5usize {
        let asked: Vec<_> = (0..length).map(|_| Rc::new(Cell::new(0))).collect();
        let mut stages: Vec<_> = asked
            .iter()
            .enumerate()
            .map(|(index, count)| {
                let width = 100.0 * (length - index) as f32;
                OwnStage::given(Child::<Counted>::leaf((
                    count.clone(),
                    Size::new(width, 10.0),
                )))
            })
            .collect();
        let last = stages.pop().unwrap();
        let list = Child::own_root(stages, last);
        let measured = list.query(Level::Preferred, &());
        assert_eq!(measured.preferred.width, 100.0 * length as f32);
        assert_eq!(measured.minimum.width, 100.0);
        let counts: Vec<_> = asked.iter().map(|count| count.get()).collect();
        let mut expected = vec![0; length];
        expected[0] = 1;
        expected[length - 1] = 1;
        assert_eq!(counts, expected, "a list of {length}");
    }
}

#[test]
fn a_list_of_one_stage_is_that_stage_in_the_width_given() {
    let list: Part = Child::own_root(vec![], OwnStage::given(part(200.0, 120.0, 40.0)));
    let measured = list.query(Level::Preferred, &());
    assert_eq!(measured.preferred, Size::new(200.0, 40.0));
    assert_eq!(measured.minimum, Size::new(120.0, 40.0));
    let plan = list
        .query_at(Level::Preferred, &(), Size::new(150.0, 100.0))
        .unwrap();
    assert_eq!(chosen(&plan), 0);
    assert_eq!(plan.size(), Size::new(150.0, 40.0));
}

#[test]
fn a_failure_inside_a_stage_is_named_through_the_stages_number() {
    // The last stage's leaf measures 10 wide and has no size at any finite
    // width, so the stage is chosen by its measurement and fails when it
    // is planned: the path is the list's place in the column (0), the
    // stage's number (1), and the leaf's place in the stage's column (0).
    let list: Part = Child::own_root(
        vec![OwnStage::given(fixed(100.0, 10.0))],
        OwnStage::given(Child::column(
            vec![named("broken", Child::leaf(common::Shape::Broken))],
            0.0,
        )),
    );
    let column: Part = Child::column(vec![list], 0.0);
    let failure = column
        .query_at_blaming(Level::Preferred, &(), Size::new(50.0, 100.0))
        .unwrap_err();
    assert_eq!(failure.error(), AllocationError::InvalidInput);
    assert_eq!(failure.path(), [0, 1, 0]);
    let part = column.part_at(Level::Preferred, failure.path()).unwrap();
    assert_eq!(*part.note(), "broken");
}

#[test]
fn a_part_below_a_stage_is_found_at_that_stages_level() {
    // "wide" from Preferred and "narrow" from Mild, in a column so that the
    // family is a step below the stage.
    let family = || -> Part {
        Child::column(
            vec![Child::forms(
                (
                    Level::Preferred,
                    Child::column(vec![named("wide", fixed(100.0, 10.0))], 0.0),
                ),
                vec![(
                    Level::Mild,
                    Child::column(vec![named("narrow", fixed(50.0, 10.0))], 0.0),
                )],
            )],
            0.0,
        )
    };
    let list: Part = Child::own_root(
        vec![OwnStage::given(family())],
        OwnStage::at(Level::Mild, family()),
    );
    let at = |level, path: &[usize]| *list.part_at(level, path).unwrap().note();
    // Stage 0 takes the level given; stage 1 is at Mild whatever is given.
    assert_eq!(at(Level::Preferred, &[0, 0, 0]), "wide");
    assert_eq!(at(Level::Mild, &[0, 0, 0]), "narrow");
    assert_eq!(at(Level::Preferred, &[1, 0, 0]), "narrow");
    // The list has two stages.
    assert!(list.part_at(Level::Preferred, &[2]).is_none());
}

/// A walk and a plan agree, whatever the width: every node the walk visits
/// below the list is in the chosen stage, its path begins with that stage's
/// number, and `part_at` at that path is the part visited.
#[test]
fn a_walk_of_any_plan_visits_only_the_stage_the_plan_records() {
    let row = setting_row();
    for step in 0..=400 {
        let width = 120.0 + step as f32;
        let plan = row
            .query_at(Level::Preferred, &(), Size::new(width, 1000.0))
            .unwrap();
        let stage = chosen(&plan);
        let mut below = 0;
        row.walk(Level::Preferred, &plan, |visit| {
            let found = row.part_at(Level::Preferred, visit.path).unwrap();
            assert!(std::ptr::eq(found, visit.part), "at {width}");
            if let Some(first) = visit.path.first() {
                assert_eq!(*first, stage, "at {width}");
                below += 1;
            }
        });
        // The stage's row or column, and its two leaves.
        assert_eq!(below, 3, "at {width}");
    }
}

#[test]
fn a_last_stage_wider_than_the_first_is_never_reached_and_the_list_is_valid() {
    // The first stage is 100 wide and the last 200. The list prefers 100
    // and its least width is the smaller of the two, 100: a measurement.
    let list: Part = Child::own_root(
        vec![OwnStage::given(fixed(100.0, 10.0))],
        OwnStage::given(fixed(200.0, 10.0)),
    );
    let measured = list.query(Level::Preferred, &());
    assert_eq!(measured.preferred.width, 100.0);
    assert_eq!(measured.minimum.width, 100.0);
    assert_eq!(
        list_of(&list).never_chosen(Level::Preferred, &(), Sides::NONE),
        [1]
    );
    // Wherever anything fits, the first stage does.
    for width in [100.0, 150.0, 300.0] {
        let plan = list
            .query_at(Level::Preferred, &(), Size::new(width, 100.0))
            .unwrap();
        assert_eq!(chosen(&plan), 0, "at {width}");
    }
    // Below its first stage it does not fit, by its own floor.
    assert_eq!(
        list.query_at(Level::Preferred, &(), Size::new(50.0, 100.0)),
        Err(AllocationError::NoFit {
            required: 100.0,
            available: 50.0
        })
    );
}

#[test]
fn stages_measured_at_different_levels_never_measure_a_floor_above_the_preferred_width() {
    // One family in both stages: 100 wide at Preferred, 70 at Mild, 50 at
    // Strong, 30 at AllPermitted. The first stage takes the level given,
    // the last names Strong.
    let family = || -> Part {
        Child::forms(
            (Level::Preferred, fixed(100.0, 10.0)),
            vec![
                (Level::Mild, fixed(70.0, 10.0)),
                (Level::Strong, fixed(50.0, 10.0)),
                (Level::AllPermitted, fixed(30.0, 10.0)),
            ],
        )
    };
    let list: Part = Child::own_root(
        vec![OwnStage::given(family())],
        OwnStage::at(Level::Strong, family()),
    );
    // Holder's level; the first stage's width there; the list's least
    // width, min(first, 50); the stages that can never be chosen.
    for (level, first, least, unreachable) in [
        (Level::Preferred, 100.0, 50.0, vec![]),
        (Level::Mild, 70.0, 50.0, vec![]),
        // The same form in both stages: the last adds nothing.
        (Level::Strong, 50.0, 50.0, vec![1]),
        // The first stage is the narrower: 30, below the last stage's 50.
        (Level::AllPermitted, 30.0, 30.0, vec![1]),
    ] {
        let measured = list.query(level, &());
        assert_eq!(measured.preferred.width, first, "{level:?}");
        assert_eq!(measured.minimum.width, least, "{level:?}");
        assert_eq!(
            list_of(&list).never_chosen(level, &(), Sides::NONE),
            unreachable,
            "{level:?}"
        );
        // In a wide room, and in a holder, the first stage fits.
        let plan = list.query_at(level, &(), Size::new(1000.0, 100.0)).unwrap();
        assert_eq!(chosen(&plan), 0, "{level:?}");
        let column: Part = Child::column(vec![fixed(10.0, 10.0), list.clone()], GAP);
        let plan = column
            .query_at(level, &(), Size::new(1000.0, 100.0))
            .unwrap();
        assert_eq!(chosen(plan.children()[1].plan()), 0, "{level:?}");
        // At its least width it fits: the first stage where that is the
        // narrower or the same, and else the last.
        let plan = list.query_at(level, &(), Size::new(least, 100.0)).unwrap();
        assert_eq!(chosen(&plan), usize::from(first > least), "{level:?}");
    }
}

// Hidden stages. A hidden part measures nothing and plans as a hidden
// node, in a stage as anywhere.

/// 100 wide, then 50 wide; each hidden from Mild when its flag says so.
fn two_stages(first_hidden: bool, last_hidden: bool) -> Part {
    let stage = |width, hidden: bool| {
        OwnStage::given(fixed(width, 10.0).hidden_when(move |level| hidden && level >= Level::Mild))
    };
    Child::own_root(vec![stage(100.0, first_hidden)], stage(50.0, last_hidden))
}

#[test]
fn a_list_is_hidden_only_when_every_stage_is() {
    assert!(two_stages(true, true).is_hidden(Level::Mild));
    assert!(!two_stages(true, true).is_hidden(Level::Preferred));
    assert!(!two_stages(true, false).is_hidden(Level::Mild));
    assert!(!two_stages(false, true).is_hidden(Level::Mild));
    // Hidden, it takes no slot and no gap in its holder.
    let column: Part = Child::column(
        vec![
            fixed(100.0, 10.0),
            two_stages(true, true),
            fixed(100.0, 10.0),
        ],
        GAP,
    );
    let plan = column
        .query_at(Level::Mild, &(), Size::new(100.0, 100.0))
        .unwrap();
    assert_eq!(plan.size().height, 28.0);
    assert_eq!(plan.children().len(), 2);
}

/// 100, 70 and 50 wide; each hidden from Mild when its flag says so. Each
/// stage's leaf counts the times it is asked its size.
fn three_stages(hidden: [bool; 3], asked: &Rc<Cell<usize>>) -> Child<'static, Counted> {
    let stage = |width, hidden: bool| {
        OwnStage::given(
            Child::<Counted>::leaf((asked.clone(), Size::new(width, 10.0)))
                .hidden_when(move |level| hidden && level >= Level::Mild),
        )
    };
    Child::own_root(
        vec![stage(100.0, hidden[0]), stage(70.0, hidden[1])],
        stage(50.0, hidden[2]),
    )
}

#[test]
fn a_stage_hidden_while_another_shows_is_invalid_input_whichever_stage_it_is() {
    // Every way of hiding some of three stages and not all of them: the
    // first, the one between, the last, and each pair.
    for hidden in [
        [true, false, false],
        [false, true, false],
        [false, false, true],
        [true, true, false],
        [true, false, true],
        [false, true, true],
    ] {
        let asked = Rc::new(Cell::new(0));
        let list = three_stages(hidden, &asked);
        // No valid measurement, and no leaf was asked for it: a stage is
        // hidden by what it declares.
        let measured = list.query(Level::Mild, &());
        assert!(measured.preferred.width.is_nan(), "{hidden:?}");
        assert!(measured.minimum.width.is_nan(), "{hidden:?}");
        // Invalid in a room where the first stage would fit, in one where
        // only the last would, and in one where none would: no stage is
        // chosen to show nothing.
        for width in [200.0, 80.0, 60.0, 20.0] {
            assert_eq!(
                list.query_at(Level::Mild, &(), Size::new(width, 100.0)),
                Err(AllocationError::InvalidInput),
                "{hidden:?} in {width}"
            );
        }
        // And so is whatever holds it.
        let column = Child::column(vec![list.clone()], GAP);
        assert_eq!(
            column.query_at(Level::Mild, &(), Size::new(200.0, 100.0)),
            Err(AllocationError::InvalidInput),
            "{hidden:?}"
        );
        assert_eq!(asked.get(), 0, "{hidden:?}: a leaf was asked its size");
        // At Preferred nothing is hidden and the list is an ordinary one.
        let plan = list
            .query_at(Level::Preferred, &(), Size::new(80.0, 100.0))
            .unwrap();
        assert_eq!(chosen(&plan), 1);
    }
}

#[test]
fn every_stage_hidden_hides_the_list_and_asks_no_leaf() {
    let asked = Rc::new(Cell::new(0));
    let list = three_stages([true, true, true], &asked);
    assert!(list.is_hidden(Level::Mild));
    assert!(
        list.query_at(Level::Mild, &(), Size::new(20.0, 100.0))
            .unwrap()
            .is_hidden()
    );
    assert_eq!(asked.get(), 0);
}

#[test]
fn a_list_with_a_stage_hidden_while_another_shows_is_reported() {
    for (first, last, at_mild) in [
        (false, false, vec![]),
        (true, false, vec![0]),
        (false, true, vec![1]),
        // Every stage hidden hides the list: nothing to report.
        (true, true, vec![]),
    ] {
        let list = two_stages(first, last);
        let own = list_of(&list);
        assert_eq!(own.partly_hidden(Level::Mild), at_mild, "{first}, {last}");
        // Nothing is hidden at Preferred.
        assert!(own.partly_hidden(Level::Preferred).is_empty());
    }
    // Hiding the own root is how a list is hidden: nothing to report, and
    // the part takes no part at that level.
    let hidden = two_stages(false, false).hidden_when(|level| level >= Level::Mild);
    assert!(hidden.is_hidden(Level::Mild));
    assert!(list_of(&hidden).partly_hidden(Level::Mild).is_empty());
    assert!(
        hidden
            .query_at(Level::Mild, &(), Size::new(10.0, 10.0))
            .unwrap()
            .is_hidden()
    );
}

// Fixed dimensions (`Child::fixed_dimensions` puts the list in a column of
// its own, whose width or height is fixed).

#[test]
fn a_fixed_width_chooses_the_stage_whatever_the_room() {
    // Fixed at 250, the row shows its second stage in any room that has
    // 250, and does not fit a narrower one.
    let fixed_row = setting_row().fixed_dimensions(Some(250.0), None);
    for width in [250.0, 400.0, 1000.0] {
        let plan = fixed_row
            .query_at(Level::Preferred, &(), Size::new(width, 1000.0))
            .unwrap();
        assert_eq!(plan.size(), Size::new(250.0, 58.0), "at {width}");
        assert_eq!(chosen(plan.children()[0].plan()), 1, "at {width}");
    }
    assert_eq!(
        fixed_row.query_at(Level::Preferred, &(), Size::new(249.0, 1000.0)),
        Err(AllocationError::NoFit {
            required: 250.0,
            available: 249.0
        })
    );
}

#[test]
fn a_fixed_height_below_the_chosen_stages_height_does_not_fit() {
    // Fixed 40 high. 300 wide, the first stage (30 high) is chosen and has
    // the 40. 250 wide, the second stage is 58 high and does not fit: the
    // list does not take another stage for it.
    let fixed_row = setting_row().fixed_dimensions(None, Some(40.0));
    let plan = fixed_row
        .query_at(Level::Preferred, &(), Size::new(300.0, 1000.0))
        .unwrap();
    // (As wide as the row prefers: a column that does not grow in width
    // gives its child the width it prefers.)
    assert_eq!(plan.size(), Size::new(288.0, 40.0));
    assert_eq!(chosen(plan.children()[0].plan()), 0);
    assert_eq!(
        fixed_row.query_at(Level::Preferred, &(), Size::new(250.0, 1000.0)),
        Err(AllocationError::NoFit {
            required: 58.0,
            available: 40.0
        })
    );
}

// Growing in height. The stage is a header 20 high above a scroller that
// grows in height, with a gap of 8.

fn header_over_a_scroller() -> Part {
    named(
        "list",
        Child::own_root(
            vec![],
            OwnStage::given(Child::column(
                vec![fixed(80.0, 20.0), common::viewport().grow_height(1.0)],
                GAP,
            )),
        ),
    )
}

/// The height of the scroller in the list's chosen stage.
fn scroller_height(list: &household_layout::Plan) -> f32 {
    assert_eq!(chosen(list), 0);
    list.children()[0].plan().children()[1].plan().size().height
}

#[test]
fn a_growing_scroller_in_a_stage_stays_at_its_floor_when_the_list_does_not_grow() {
    // The stage is chosen and planned with unbounded height, where a
    // scroller that grows in height has no room to grow into and stays at
    // its floor (10; its content is 60): the stage is 20 + 8 + 10 high, in
    // a room of 300.
    let plan = header_over_a_scroller()
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(100.0, 38.0));
    assert_eq!(scroller_height(&plan), 10.0);
}

#[test]
fn a_list_that_grows_in_height_gives_its_stage_the_room_and_the_scroller_takes_it() {
    // In a column 300 high the list grows to it; its stage is planned along
    // 300, in the 100 it has, and the scroller takes 300 - 20 - 8 = 272.
    let column = Child::column(vec![header_over_a_scroller().grow_height(1.0)], GAP);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    let list = plan.children()[0].plan();
    assert_eq!(list.size().height, 300.0);
    assert_eq!(scroller_height(list), 272.0);
    // The choice is still by width alone: too little height is the
    // holder's to act on.
    assert!(
        column
            .query_at(Level::Preferred, &(), Size::new(100.0, 20.0))
            .is_err()
    );
}

#[test]
fn a_frame_that_grows_passes_its_growth_to_the_list_in_it() {
    // A frame with 5 of padding all round, growing in a column 300 high:
    // the list has 290, and the scroller 290 - 28 = 262.
    let frame = Child::frame(
        header_over_a_scroller(),
        common::all_round(5.0),
        (),
        Edge::NotSeen,
    );
    let column: Part = Child::column(vec![frame.grow_height(1.0)], GAP);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    let frame = plan.children()[0].plan();
    assert_eq!(frame.size().height, 300.0);
    let list = frame.children()[0].plan();
    assert_eq!(list.size().height, 290.0);
    assert_eq!(scroller_height(list), 262.0);
    // A walk reports the growth the list was planned with.
    let mut growth = None;
    column.walk(Level::Preferred, &plan, |visit| {
        if *visit.part.note() == "list" {
            growth = Some(visit.grow_height);
        }
    });
    assert_eq!(growth, Some(1.0));
}

#[test]
fn forms_that_grow_pass_their_growth_to_the_list_they_select() {
    let family = Child::forms((Level::Preferred, header_over_a_scroller()), vec![]);
    let column: Part = Child::column(vec![family.grow_height(1.0)], GAP);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    // The family's node is the list's.
    let list = plan.children()[0].plan();
    assert_eq!(list.size().height, 300.0);
    assert_eq!(scroller_height(list), 272.0);
}

#[test]
fn a_list_that_grows_with_nothing_growing_in_its_stage_is_taller_than_the_stage() {
    // The stage is 30 high whatever its room; the list grows to 100 round
    // it, as any part that grows does round what it holds.
    let column: Part = Child::column(vec![setting_row().grow_height(1.0)], GAP);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(300.0, 100.0))
        .unwrap();
    let list = plan.children()[0].plan();
    assert_eq!(list.size().height, 100.0);
    assert_eq!(list.children()[0].plan().size().height, 30.0);
}

// The minimum height a plan records (`Plan::minimum_height`), which a pane
// divider reads to know how short the part can be made: the chosen stage's
// height before anything in it grew.

#[test]
fn a_list_that_grew_records_its_stages_height_before_growth_as_its_minimum() {
    // The stage is 20 + 8 + 10 = 38 high before its scroller grows.
    let column = Child::column(vec![header_over_a_scroller().grow_height(1.0)], GAP);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    let list = plan.children()[0].plan();
    assert_eq!(list.size().height, 300.0);
    assert_eq!(list.minimum_height(), 38.0);
    // As the same column records without an own root round it.
    let bare: Part = Child::column(
        vec![
            Child::column(
                vec![fixed(80.0, 20.0), common::viewport().grow_height(1.0)],
                GAP,
            )
            .grow_height(1.0),
        ],
        GAP,
    );
    let bare = bare
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    assert_eq!(bare.children()[0].plan().size().height, 300.0);
    assert_eq!(bare.children()[0].plan().minimum_height(), 38.0);
    // And the holder's minimum is made of it.
    assert_eq!(plan.minimum_height(), 38.0);
}

#[test]
fn a_list_that_did_not_grow_records_its_stages_height_as_its_minimum() {
    // The list does not grow: 38 high in a room of 300.
    let plan = header_over_a_scroller()
        .query_at(Level::Preferred, &(), Size::new(100.0, 300.0))
        .unwrap();
    assert_eq!(plan.size().height, 38.0);
    assert_eq!(plan.minimum_height(), 38.0);
    // It grows, and nothing in its stage does: the stage's 30, in 100.
    let column: Part = Child::column(vec![setting_row().grow_height(1.0)], GAP);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(300.0, 100.0))
        .unwrap();
    let list = plan.children()[0].plan();
    assert_eq!(list.size().height, 100.0);
    assert_eq!(list.minimum_height(), 30.0);
}

// The one check over a whole tree (`Child::problems`).

#[test]
fn problems_finds_every_list_and_scroller_wherever_it_is() {
    // A page: a well-formed setting row; a frame round an ill-formed list
    // (its last stage can never be chosen); and a list whose second stage
    // holds another ill-formed list, which no plan in a wide room visits.
    let page = || -> Part {
        Child::column(
            vec![
                setting_row(),
                Child::frame(ill_formed().0, common::all_round(2.0), (), Edge::NotSeen),
                Child::own_root(
                    vec![OwnStage::given(fixed(400.0, 10.0))],
                    OwnStage::given(Child::column(vec![fixed(10.0, 10.0), ill_formed().0], GAP)),
                ),
            ],
            GAP,
        )
    };
    let room = Size::new(1000.0, 1000.0);
    assert_eq!(
        page().problems(Level::Preferred, &(), room),
        [
            Problem::NeverChosen {
                list: vec![1, 0],
                stage: 2
            },
            Problem::NeverChosen {
                list: vec![2, 1, 1],
                stage: 2
            },
        ]
    );
    // The paths are the tree's: the part at each is that own root.
    for path in [&[1, 0][..], &[2, 1, 1]] {
        let part = page();
        let list = part.part_at(Level::Preferred, path).unwrap();
        assert!(
            matches!(list.structure(), Structure::OwnRoot(_)),
            "{path:?}"
        );
    }
    // A well-formed tree with room to spare has none.
    assert!(
        setting_row()
            .problems(Level::Preferred, &(), room)
            .is_empty()
    );
    // Hidden, a part is not looked into.
    assert!(
        page()
            .hidden_when(|_| true)
            .problems(Level::Preferred, &(), room)
            .is_empty()
    );
}

#[test]
fn problems_reports_a_partly_hidden_list_as_measuring_and_planning_refuse_it() {
    // Whatever stage is hidden while another shows, the check names it,
    // and says that the tree has no plan: the same list that measuring
    // and planning refuse (`OwnRoot::partly_hidden`), and no other.
    for (first, last) in [(false, false), (true, false), (false, true), (true, true)] {
        let page: Part = Child::column(vec![fixed(10.0, 10.0), two_stages(first, last)], GAP);
        let found = page.problems(Level::Mild, &(), Size::new(500.0, 500.0));
        let refused = page
            .query_at(Level::Mild, &(), Size::new(500.0, 500.0))
            .is_err();
        let hidden: Vec<_> = found
            .iter()
            .filter_map(|problem| match problem {
                Problem::PartlyHidden { list, stage } => Some((list.clone(), *stage)),
                Problem::NeverChosen { .. }
                | Problem::AtFloor { .. }
                | Problem::CapBelowLeast { .. }
                | Problem::NotARange { .. }
                | Problem::GrowsPastItsEnd { .. }
                | Problem::NoPlan { .. } => None,
            })
            .collect();
        let expected = match (first, last) {
            (true, false) => vec![(vec![1], 0)],
            (false, true) => vec![(vec![1], 1)],
            (false, false) | (true, true) => vec![],
        };
        assert_eq!(hidden, expected, "{first}, {last}");
        assert_eq!(refused, first != last, "{first}, {last}");
        // A partly hidden list is reported as that and as no plan, and not
        // as a stage that can never be chosen: its widths mean nothing.
        let no_plan = found.iter().any(|problem| {
            matches!(
                problem,
                Problem::NoPlan {
                    error: AllocationError::InvalidInput,
                    ..
                }
            )
        });
        assert_eq!(no_plan, first != last, "{first}, {last}: {found:?}");
        assert_eq!(found.len(), if first == last { 0 } else { 2 }, "{found:?}");
        // At Preferred nothing is hidden and nothing is found.
        assert!(
            page.problems(Level::Preferred, &(), Size::new(500.0, 500.0))
                .is_empty()
        );
    }
}

#[test]
fn problems_reports_a_scroller_at_its_floor_and_a_tree_that_does_not_fit() {
    // The list does not grow, so the scroller in its stage stays at its
    // floor of 10 in a room of 300: path, the list's stage 0, then the
    // column's second child.
    let page = header_over_a_scroller();
    assert_eq!(
        page.problems(Level::Preferred, &(), Size::new(100.0, 300.0)),
        [Problem::AtFloor {
            scroller: vec![0, 1],
            width: false,
            height: true
        }]
    );
    // Growing, the list gives its stage the room: nothing to report.
    let column: Part = Child::column(vec![header_over_a_scroller().grow_height(1.0)], GAP);
    assert!(
        column
            .problems(Level::Preferred, &(), Size::new(100.0, 300.0))
            .is_empty()
    );
    // In a room too narrow there is no plan, and that is what is said.
    assert_eq!(
        setting_row().problems(Level::Preferred, &(), Size::new(100.0, 300.0)),
        [Problem::NoPlan {
            part: vec![],
            error: AllocationError::NoFit {
                required: 120.0,
                available: 100.0
            }
        }]
    );
}

#[test]
fn problems_reports_a_partly_hidden_list_in_a_stage_that_measuring_does_not_ask() {
    // 400 wide; then a partly hidden list; then 100 wide. In a room of 1000
    // the first stage fits and the stage between is never asked. In a room
    // of 300 the first does not fit, the stage between is reached, fails as
    // invalid input and is passed over, and the last is chosen. Either way
    // the tree has a plan. The check still names the hidden stage, and the
    // stage that holds it, which has no least width.
    let outer: Part = Child::own_root(
        vec![
            OwnStage::given(fixed(400.0, 10.0)),
            OwnStage::given(two_stages(true, false)),
        ],
        OwnStage::given(fixed(100.0, 10.0)),
    );
    for (width, stage) in [(1000.0, 0), (300.0, 2)] {
        let room = Size::new(width, 100.0);
        assert_eq!(
            chosen(&outer.query_at(Level::Mild, &(), room).unwrap()),
            stage,
            "in {width}"
        );
        assert_eq!(
            outer.problems(Level::Mild, &(), room),
            [
                Problem::NeverChosen {
                    list: vec![],
                    stage: 1
                },
                Problem::PartlyHidden {
                    list: vec![1],
                    stage: 0
                },
            ],
            "in {width}"
        );
    }
}

#[test]
fn problems_is_what_measuring_finds_and_then_what_the_plan_shows() {
    // The check is two, and each can be asked by itself: what measuring
    // finds, in no room, and what an outcome of planning shows, with
    // nothing planned to find it. The page holds a list whose last stage
    // can never be chosen, which measuring finds, and a scroller left at
    // its floor, which a plan shows.
    let page: Part = Child::column(vec![ill_formed().0, header_over_a_scroller()], GAP);
    let measured = [Problem::NeverChosen {
        list: vec![0],
        stage: 2,
    }];
    assert_eq!(page.problems_in_any_room(Level::Preferred, &()), measured);
    for room in [Size::new(1000.0, 300.0), Size::new(5.0, 300.0)] {
        let planned = page.query_at_blaming(Level::Preferred, &(), room);
        let shown = page.problems_planned(Level::Preferred, &(), planned.as_ref());
        match &planned {
            // A plan: the scroller at its floor, and nothing of measuring.
            Ok(_) => assert_eq!(
                shown,
                [Problem::AtFloor {
                    scroller: vec![1, 0, 1],
                    width: false,
                    height: true
                }],
                "{room:?}"
            ),
            // No plan: that, with the failure's own path and error.
            Err(failure) => assert_eq!(
                shown,
                [Problem::NoPlan {
                    part: failure.path().to_vec(),
                    error: failure.error()
                }],
                "{room:?}"
            ),
        }
        // Together, in that order, they are the one check.
        let together: Vec<_> = measured.iter().cloned().chain(shown).collect();
        assert_eq!(
            page.problems(Level::Preferred, &(), room),
            together,
            "{room:?}"
        );
    }
    // Both outcomes were seen.
    assert!(
        page.query_at(Level::Preferred, &(), Size::new(1000.0, 300.0))
            .is_ok()
    );
    assert!(
        page.query_at(Level::Preferred, &(), Size::new(5.0, 300.0))
            .is_err()
    );
}
