// SPDX-License-Identifier: GPL-3.0-only

//! A part's floor and cap of width (`Child::shrinks_to`,
//! `Child::cap_width`): two declarations beside each other, resolved by
//! one rule in the last step of measuring, whatever else was declared and
//! in whatever order.
//!
//! With `least` and `preferred` the widths the part measures:
//!
//! - what the part needs is its measured least width where it is made of
//!   parts (measured and adjusted: an older `minimum_width` on such a part
//!   stands as a need), and nothing where it is a leaf;
//! - its floor is the one declared, or its measured least width;
//! - its least width is the larger of what it needs and the smallest of
//!   its floor, what it prefers and its cap;
//! - it prefers the smaller of what it prefers and its cap, and no less
//!   than that least width.

mod common;

use common::{Part, Shape, all_round, fixed, part};
use household_layout::{
    AllocationError, Child, Edge, Level, Measured, OwnStage, Problem, Ranges, Size, Way,
};

/// The least width and the preferred width `part` measures.
fn widths(part: &Part) -> (f32, f32) {
    let measured = part.query(Level::Preferred, &());
    (measured.minimum.width, measured.preferred.width)
}

/// A label 300 wide: a leaf whose own least width is what it prefers,
/// and which is drawn in whatever width it is given.
fn label() -> Part {
    part(300.0, 300.0, 20.0)
}

/// A column that prefers 300 and whose part can be `needs` wide.
fn column(needs: f32) -> Part {
    Child::column(vec![part(300.0, needs, 20.0)], 0.0)
}

// A column that needs 50 and
// prefers 300, with a floor of 200 and a cap of 150. A floor above the cap
// is the cap, and the cap is what the part prefers.
#[test]
fn a_floor_above_the_cap_is_the_cap() {
    let capped = column(50.0).shrinks_to(|_, _| 200.0).cap_width(150.0);
    assert_eq!(widths(&capped), (150.0, 150.0));
}

// The table of the rule, row by row.
#[test]
fn the_floor_and_the_cap_by_the_table() {
    // A label 300 wide is squeezed no further than its floor.
    assert_eq!(widths(&label().shrinks_to(|_, _| 160.0)), (160.0, 300.0));
    // Its cap is what it prefers and the least it can be.
    assert_eq!(widths(&label().cap_width(150.0)), (150.0, 150.0));
    // A floor above the cap is the cap.
    assert_eq!(
        widths(&label().shrinks_to(|_, _| 160.0).cap_width(150.0)),
        (150.0, 150.0)
    );
    // A floor is never more than what the part prefers.
    assert_eq!(widths(&label().shrinks_to(|_, _| 400.0)), (300.0, 300.0));
    // A column that needs 50 and prefers 300.
    assert_eq!(
        widths(&column(50.0).shrinks_to(|_, _| 200.0).cap_width(150.0)),
        (150.0, 150.0)
    );
    // Its parts cannot be narrower than they need, whatever its floor.
    assert_eq!(widths(&column(50.0).shrinks_to(|_, _| 20.0)), (50.0, 300.0));
    // A cap below what its parts need gives way.
    assert_eq!(widths(&column(200.0).cap_width(150.0)), (200.0, 200.0));
}

// With neither declared a part measures as its structure and its
// adjustments say, and a cap that is none (an unbounded one) is neither.
#[test]
fn a_part_with_neither_measures_as_it_did() {
    for build in [
        label as fn() -> Part,
        || column(50.0),
        || part(250.0, 100.0, 20.0),
    ] {
        let plain = build().query(Level::Preferred, &());
        let uncapped = build().cap_width(f32::INFINITY);
        assert_eq!(uncapped.query(Level::Preferred, &()), plain);
    }
    assert_eq!(widths(&label()), (300.0, 300.0));
    assert_eq!(widths(&column(50.0)), (50.0, 300.0));
}

// The two are declarations and not steps: the order in which they and
// the other words are said changes nothing, and saying one twice leaves
// the later.
#[test]
fn the_order_of_declaring_changes_nothing() {
    let floor_first = column(50.0).shrinks_to(|_, _| 200.0).cap_width(150.0);
    let cap_first = column(50.0).cap_width(150.0).shrinks_to(|_, _| 200.0);
    assert_eq!(widths(&floor_first), widths(&cap_first));
    // A leaf that fills its width, usable down to 100 and preferring 250
    // by the older words, with a floor of 160 said before them and after.
    let before = Child::leaf(Shape::Fill { height: 20.0 })
        .shrinks_to(|_, _| 160.0)
        .cap_width(200.0)
        .minimum_width(|_, _| 100.0)
        .preferred_width(250.0);
    let after = part(250.0, 100.0, 20.0)
        .cap_width(200.0)
        .shrinks_to(|_, _| 160.0);
    assert_eq!(widths(&before), (160.0, 200.0));
    assert_eq!(widths(&after), (160.0, 200.0));
    // Said twice.
    assert_eq!(
        widths(&label().shrinks_to(|_, _| 160.0).shrinks_to(|_, _| 200.0)),
        (200.0, 300.0)
    );
    assert_eq!(
        widths(&label().cap_width(150.0).cap_width(250.0)),
        (250.0, 250.0)
    );
}

// A copy of a part declares what the part declares: its floor and its cap
// are the copy's too.
#[test]
fn a_copy_of_a_part_keeps_its_floor_and_its_cap() {
    let floored = label().shrinks_to(|_, _| 160.0);
    assert_eq!(widths(&floored.clone()), (160.0, 300.0));
    let both = column(50.0).shrinks_to(|_, _| 200.0).cap_width(250.0);
    assert_eq!(widths(&both.clone()), (200.0, 250.0));
    assert_eq!(widths(&both.clone()), widths(&both));
}

/// A kind of part made of parts: what it is called, how it is built, and
/// the least width its parts need.
type Made = (&'static str, fn() -> Part, f32);

// What a part made of parts needs stands, whichever kind it is: a
// column, a frame, a family of forms, an own root, a scroller down (as
// narrow as its content can be) and a strip (as narrow as its `from`).
// A floor or a cap below that gives way, and the cap is reported.
#[test]
fn what_a_part_made_of_parts_needs_stands() {
    let made: [Made; 6] = [
        ("column", || column(50.0), 50.0),
        (
            "frame",
            || Child::frame(column(50.0), all_round(10.0), (), Edge::NotSeen),
            70.0,
        ),
        (
            "forms",
            || Child::forms((Level::Preferred, column(50.0)), Vec::new()),
            50.0,
        ),
        (
            "own root",
            || Child::own_root(Vec::new(), OwnStage::given(column(50.0))),
            50.0,
        ),
        (
            "scroller down",
            || Child::scroller(column(50.0), Way::Down, Ranges::from(|_, _, _| 30.0)),
            50.0,
        ),
        (
            "strip",
            || {
                Child::scroller(
                    fixed(500.0, 20.0),
                    Way::Sideways,
                    Ranges::from(|_, _, _| 120.0),
                )
            },
            120.0,
        ),
    ];
    for (what, build, needs) in made {
        let plain = build().query(Level::Preferred, &());
        assert_eq!(plain.minimum.width, needs, "{what}");
        let floored = build().shrinks_to(|_, _| 20.0);
        assert_eq!(
            widths(&floored),
            (needs, plain.preferred.width),
            "{what} with a floor below"
        );
        let capped = build().cap_width(20.0);
        assert_eq!(widths(&capped), (needs, needs), "{what} with a cap below");
        assert_eq!(
            capped.problems(Level::Preferred, &(), Size::new(900.0, 500.0)),
            [Problem::CapBelowLeast {
                part: Vec::new(),
                cap: 20.0,
                least: needs
            }],
            "{what}"
        );
    }
    // A leaf's cap is never below its least width, since it brings that
    // down: nothing to report.
    assert_eq!(
        label()
            .cap_width(20.0)
            .problems(Level::Preferred, &(), Size::new(900.0, 500.0)),
        []
    );
}

// What a part made of parts needs is its least width as measured and
// adjusted. The older declaration of a least width (`minimum_width`) is
// an adjustment, so on such a part it replaces what its parts need, up or
// down, and the number it leaves stands as a need: a floor does not go
// below it and a cap below it gives way. On a leaf it is the leaf's own
// word for its least width, which a floor and a cap replace. A column
// that needs 50 and prefers 300:
#[test]
fn an_older_least_width_on_a_part_made_of_parts_stands_as_a_need() {
    let older = |least: f32| column(50.0).minimum_width(move |_, _| least);
    // Below what its parts need: the older word stands, and a floor below
    // it does nothing.
    assert_eq!(widths(&older(20.0).shrinks_to(|_, _| 10.0)), (20.0, 300.0));
    // Above what its parts need: the same.
    assert_eq!(
        widths(&older(200.0).shrinks_to(|_, _| 100.0)),
        (200.0, 300.0)
    );
    // A cap below it gives way, and is reported.
    let capped = older(200.0).cap_width(150.0);
    assert_eq!(widths(&capped), (200.0, 200.0));
    assert_eq!(
        capped.problems_in_any_room(Level::Preferred, &()),
        [Problem::CapBelowLeast {
            part: Vec::new(),
            cap: 150.0,
            least: 200.0
        }]
    );
    // The floor of this file is a declaration, and gives way to the cap.
    let floored = column(50.0).shrinks_to(|_, _| 200.0).cap_width(150.0);
    assert_eq!(widths(&floored), (150.0, 150.0));
    assert_eq!(floored.problems_in_any_room(Level::Preferred, &()), []);
    // On a leaf the older word is what the leaf says of itself: a floor
    // takes its place, either way, and a cap brings it down.
    let leaf = |least: f32| part(300.0, least, 20.0);
    assert_eq!(
        widths(&leaf(200.0).shrinks_to(|_, _| 100.0)),
        (100.0, 300.0)
    );
    assert_eq!(widths(&leaf(20.0).shrinks_to(|_, _| 100.0)), (100.0, 300.0));
    assert_eq!(widths(&leaf(200.0).cap_width(150.0)), (150.0, 150.0));
}

// A leaf with no width of its own (text that flows, a native box that
// fills) has the smaller of its floor and its cap as its width: it is
// asked its height there, and that width is what it prefers and the
// least it can be. Its least height is as `Child::query` says of any
// leaf: under a cap, the height at the cap, which is asked for where a
// floor below the cap is the width it is measured at; with a floor and no
// cap, the lower of its height there and its height on an unbounded line.
#[test]
fn a_leaf_with_no_width_of_its_own_is_measured_at_its_floor_or_cap() {
    let flowing = || Child::leaf(Shape::Flowing { area: 6000.0 });
    let alone = flowing().query(Level::Preferred, &());
    assert_eq!(alone.preferred, Size::new(f32::INFINITY, 20.0));
    let at = |part: Part| part.query(Level::Preferred, &());
    let floored = at(flowing().shrinks_to(|_, _| 200.0));
    assert_eq!(floored.preferred, Size::new(200.0, 30.0));
    assert_eq!(floored.minimum, Size::new(200.0, 20.0));
    let capped = at(flowing().cap_width(150.0));
    assert_eq!(capped.preferred, Size::new(150.0, 40.0));
    assert_eq!(capped.minimum, Size::new(150.0, 40.0));
    let both = at(flowing().shrinks_to(|_, _| 200.0).cap_width(150.0));
    assert_eq!(both, capped);
    let both = at(flowing().shrinks_to(|_, _| 100.0).cap_width(150.0));
    assert_eq!(both.preferred, Size::new(100.0, 60.0));
    assert_eq!(both.minimum, Size::new(100.0, 40.0));
    // Where it is lower at its width than on one line, that is its least
    // height.
    let wide = at(flowing().shrinks_to(|_, _| 400.0));
    assert_eq!(wide.preferred, Size::new(400.0, 15.0));
    assert_eq!(wide.minimum, Size::new(400.0, 15.0));
    // One that answers no size in a width, or a wider one than it was
    // given, has no least width there.
    let broken = Child::leaf(Shape::Broken)
        .with_measurement(|_, _| Measured {
            preferred: Size::new(f32::INFINITY, 10.0),
            minimum: Size::new(0.0, 10.0),
        })
        .cap_width(150.0);
    assert!(at(broken).minimum.width.is_nan());
    let stiff = || {
        Child::leaf(Shape::Fixed {
            width: 300.0,
            height: 20.0,
        })
        .with_measurement(|_, _| Measured {
            preferred: Size::new(f32::INFINITY, 20.0),
            minimum: Size::new(0.0, 20.0),
        })
    };
    assert!(at(stiff().cap_width(150.0)).minimum.width.is_nan());
    assert_eq!(at(stiff().cap_width(300.0)).minimum.width, 300.0);
    // And it is planned so: 150 wide and 40 high in a room of 900.
    let plan = flowing()
        .cap_width(150.0)
        .query_at(Level::Preferred, &(), Size::new(900.0, 500.0));
    assert_eq!(
        plan.map(|plan| (plan.size().width, plan.size().height)),
        Ok((150.0, 40.0))
    );
}

// A floor that is no length makes the part's measurement none, as a
// least width that is no length does; and neither declaration makes a
// measurement that is none into one.
#[test]
fn a_floor_that_is_no_length_is_invalid() {
    let room = Size::new(900.0, 500.0);
    for floor in [f32::NAN, f32::INFINITY, -1.0] {
        for build in [label as fn() -> Part, || column(50.0)] {
            let floored = build().shrinks_to(move |_, _| floor);
            assert!(widths(&floored).0.is_nan(), "floor {floor}");
            assert_eq!(
                floored
                    .query_at(Level::Preferred, &(), room)
                    .map(|plan| plan.size()),
                Err(AllocationError::InvalidInput),
                "floor {floor}"
            );
        }
    }
    let none = || {
        label().with_measurement(|_, _| Measured {
            preferred: Size::new(f32::NAN, f32::NAN),
            minimum: Size::new(f32::NAN, f32::NAN),
        })
    };
    for declared in [
        none().cap_width(100.0),
        none().shrinks_to(|_, _| 100.0),
        none().shrinks_to(|_, _| 100.0).cap_width(50.0),
    ] {
        let (least, preferred) = widths(&declared);
        assert!(least.is_nan() && preferred.is_nan());
    }
}

// The floor is asked with the level the part is measured at.
#[test]
fn the_floor_is_asked_at_the_level() {
    let floored = label().shrinks_to(|level, _| match level {
        Level::Preferred => 160.0,
        Level::Mild | Level::Strong | Level::AllPermitted => 100.0,
    });
    assert_eq!(floored.query(Level::Preferred, &()).minimum.width, 160.0);
    assert_eq!(floored.query(Level::Strong, &()).minimum.width, 100.0);
}

// Planned: a capped label is as wide as its cap in any room that holds
// it, alone and in a column, and does not grow past it; a label with a
// floor is squeezed down to it beside a part that keeps its width, and no
// further.
#[test]
fn a_plan_keeps_the_floor_and_the_cap() {
    let width_in = |part: &Part, room: f32| {
        part.query_at(Level::Preferred, &(), Size::new(room, 500.0))
            .map(|plan| plan.size().width)
    };
    let capped = label().grow(1.0).cap_width(150.0);
    assert_eq!(width_in(&capped, 900.0), Ok(150.0));
    assert_eq!(
        width_in(&capped, 100.0),
        Err(AllocationError::NoFit {
            required: 150.0,
            available: 100.0
        })
    );
    let row = |room: f32| {
        let row = Child::row(
            vec![
                label().weight(1.0).shrinks_to(|_, _| 160.0),
                fixed(100.0, 20.0).weight(0.0),
            ],
            0.0,
        );
        let mut found = Vec::new();
        let plan = row.query_at(Level::Preferred, &(), Size::new(room, 500.0));
        if let Ok(plan) = &plan {
            row.walk(Level::Preferred, plan, |visit| {
                found.push(visit.plan.size().width);
            });
        }
        (plan.map(|_| ()), found)
    };
    assert_eq!(row(900.0), (Ok(()), vec![400.0, 300.0, 100.0]));
    assert_eq!(row(300.0), (Ok(()), vec![300.0, 200.0, 100.0]));
    assert_eq!(row(260.0), (Ok(()), vec![260.0, 160.0, 100.0]));
    assert_eq!(
        row(250.0).0,
        Err(AllocationError::NoFit {
            required: 260.0,
            available: 250.0
        })
    );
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

// Over 80,000 random parts of every kind (a leaf, and each kind of part
// made of parts), each with a floor, a cap, both or neither, the widths
// are the rule's, written out here again from the plain part's
// measurement, and:
// - the heights are the plain part's;
// - the least width is never more than the preferred;
// - a part made of parts is never narrower than they need;
// - a part prefers no more than its cap, unless its least width is more;
// - a leaf's least width is no more than its floor and its cap;
// - with neither declared, the measurement is the plain part's to the bit.
#[test]
fn the_rule_over_random_parts() {
    let mut numbers = Numbers(0x2545_F491_4F6C_DD1D);
    let mut declared = [0usize; 4];
    let mut kinds = [0usize; 8];
    for case in 0..80_000 {
        let needs = (numbers.next() * 300.0).floor();
        let preferred = needs + (numbers.next() * 300.0).floor();
        let kind = (numbers.next() * 8.0) as usize % 8;
        let floor = (numbers.next() < 0.6).then(|| (numbers.next() * 700.0).floor());
        let cap = (numbers.next() < 0.6).then(|| (numbers.next() * 700.0).floor());
        let build = || {
            let leaf = part(preferred, needs, 20.0);
            match kind {
                0 => leaf,
                1 => Child::column(vec![leaf], 0.0),
                2 => Child::row(vec![leaf, fixed(30.0, 10.0)], 5.0),
                3 => Child::frame(leaf, all_round(7.0), (), Edge::NotSeen),
                4 => Child::forms((Level::Preferred, leaf), Vec::new()),
                5 => Child::own_root(Vec::new(), OwnStage::given(leaf)),
                6 => Child::scroller(leaf, Way::Down, Ranges::from(|_, _, _| 30.0)),
                _ => Child::scroller(
                    fixed(preferred, 20.0),
                    Way::Sideways,
                    Ranges::from(move |_, _, _| needs),
                ),
            }
        };
        kinds[kind] += 1;
        let made_of_parts = kind != 0;
        let plain = build().query(Level::Preferred, &());
        let (plain_least, plain_preferred) = (plain.minimum.width, plain.preferred.width);
        assert!(plain_least <= plain_preferred, "case {case}: {plain:?}");
        let mut part = build();
        if let Some(floor) = floor {
            part = part.shrinks_to(move |_, _| floor);
        }
        if let Some(cap) = cap {
            part = part.cap_width(cap);
        }
        declared[usize::from(floor.is_some()) + 2 * usize::from(cap.is_some())] += 1;
        let measured = part.query(Level::Preferred, &());
        let said = format!(
            "case {case}: kind {kind}, least {plain_least}, prefers {plain_preferred}, \
             floor {floor:?}, cap {cap:?}"
        );
        if floor.is_none() && cap.is_none() {
            assert_eq!(measured, plain, "{said}");
            continue;
        }
        let structure = if made_of_parts { plain_least } else { 0.0 };
        let limit = cap.unwrap_or(f32::INFINITY);
        let least = structure.max(floor.unwrap_or(plain_least).min(plain_preferred).min(limit));
        let wanted = plain_preferred.min(limit).max(least);
        assert_eq!(
            (measured.minimum.width, measured.preferred.width),
            (least, wanted),
            "{said}"
        );
        assert_eq!(measured.minimum.height, plain.minimum.height, "{said}");
        assert_eq!(measured.preferred.height, plain.preferred.height, "{said}");
        assert!(least <= wanted, "{said}");
        if made_of_parts {
            assert!(least >= plain_least, "{said}");
        } else {
            assert!(
                least <= floor.unwrap_or(plain_least) && least <= limit,
                "{said}"
            );
        }
        assert!(wanted <= limit.max(least), "{said}");
    }
    assert!(declared.iter().all(|count| *count > 5_000), "{declared:?}");
    assert!(kinds.iter().all(|count| *count > 5_000), "{kinds:?}");
}
