// SPDX-License-Identifier: GPL-3.0-only

//! The cap on growth in width (`Child::cap_width`,
//! `allocate_with_growth_capped`): where it holds in a tree, and the
//! properties of the allocation over many random cases.

mod common;

use common::{Part, Shape, part};
use household_layout::{
    AllocationError, AtFloor, Child, Level, Problem, Size, WidthCapacity, allocate_width,
    allocate_with_growth, allocate_with_growth_capped,
};

/// A column of one part that prefers 100 and grows, the column growing
/// and capped at 160.
fn capped() -> Part {
    Child::column(vec![part(100.0, 40.0, 20.0).grow(1.0)], 0.0)
        .grow(1.0)
        .cap_width(160.0)
}

// A capped part is as wide at the root of a plan as it is in a column: no
// wider than its cap, in a room of 900.
#[test]
fn a_cap_holds_at_the_root_as_in_a_column() {
    let room = Size::new(900.0, 500.0);
    let at_the_root = capped().query_at(Level::Preferred, &(), room);
    assert_eq!(at_the_root.map(|plan| plan.size().width), Ok(160.0));
    let holder = Child::column(vec![capped()], 0.0).grow(1.0);
    let plan = holder.query_at(Level::Preferred, &(), room);
    let mut widths = Vec::new();
    if let Ok(plan) = &plan {
        holder.walk(Level::Preferred, plan, |visit| {
            widths.push(visit.plan.size().width);
        });
    }
    // The capped column in its holder, and the part in it.
    assert_eq!(widths.get(1..), Some(&[160.0, 160.0][..]));
    // With no cap the root takes the room, as before.
    let free = Child::column(vec![part(100.0, 40.0, 20.0).grow(1.0)], 0.0).grow(1.0);
    assert_eq!(
        free.query_at(Level::Preferred, &(), room)
            .map(|plan| plan.size().width),
        Ok(900.0)
    );
    // A room narrower than the cap is the width.
    assert_eq!(
        capped()
            .query_at(Level::Preferred, &(), Size::new(120.0, 500.0))
            .map(|plan| plan.size().width),
        Ok(120.0)
    );
}

/// The allocation before caps existed, written out again: the widths
/// without growth, and the surplus shared by growth.
fn without_caps(
    available: f32,
    capacities: &[WidthCapacity],
    grows: &[f32],
) -> Result<Vec<f32>, AllocationError> {
    let mut widths = if available.is_infinite() {
        capacities
            .iter()
            .map(|capacity| capacity.preferred)
            .collect()
    } else {
        allocate_width(available, capacities)?
    };
    let total: f64 = grows.iter().map(|grow| f64::from(*grow)).sum();
    if available.is_finite() && total > 0.0 {
        let used: f64 = widths.iter().map(|width| f64::from(*width)).sum();
        let surplus = (f64::from(available) - used).max(0.0);
        for (width, grow) in widths.iter_mut().zip(grows) {
            *width += (surplus * f64::from(*grow) / total) as f32;
        }
    }
    Ok(widths)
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

// Over 100,000 random rows of 1 to 6 parts:
// - with no caps, the answer is the old one bit for bit;
// - no part is narrower than it is without growth;
// - a part that does not grow is exactly as without growth;
// - no part that grows is wider than its cap, unless it was already;
// - the parts below their caps share by their growth, at one rate, and a
//   part at its cap would have passed it at that rate;
// - where a part is below its cap, the room is filled.
#[test]
fn the_capped_allocation_keeps_its_properties() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    let mut capped_cases = 0;
    for _ in 0..100_000 {
        let count = 1 + (numbers.next() * 6.0) as usize;
        let capacities: Vec<_> = (0..count)
            .map(|_| {
                let minimum = numbers.next() * 200.0;
                WidthCapacity {
                    minimum,
                    preferred: minimum + numbers.next() * 200.0,
                    weight: if numbers.next() < 0.3 {
                        0.0
                    } else {
                        numbers.next() * 3.0
                    },
                }
            })
            .collect();
        let grows: Vec<f32> = (0..count)
            .map(|_| {
                if numbers.next() < 0.4 {
                    0.0
                } else {
                    numbers.next() * 3.0
                }
            })
            .collect();
        let caps: Vec<f32> = (0..count)
            .map(|_| {
                if numbers.next() < 0.3 {
                    f32::INFINITY
                } else {
                    numbers.next() * 600.0
                }
            })
            .collect();
        let available = if numbers.next() < 0.02 {
            f32::INFINITY
        } else {
            numbers.next() * 2500.0
        };

        let old = without_caps(available, &capacities, &grows);
        assert_eq!(old, allocate_with_growth(available, &capacities, &grows));
        assert_eq!(
            old,
            allocate_with_growth_capped(
                available,
                &capacities,
                &grows,
                &vec![f32::INFINITY; count]
            )
        );

        let (Ok(base), Ok(got)) = (
            without_caps(available, &capacities, &vec![0.0; count]),
            allocate_with_growth_capped(available, &capacities, &grows, &caps),
        ) else {
            continue;
        };
        if available.is_infinite() {
            assert_eq!(base, got);
            continue;
        }
        // The rate at which the parts below their caps grew, per unit of
        // growth.
        let mut rate: Option<f64> = None;
        let (mut below_a_cap, mut at_a_cap) = (false, false);
        for at in 0..count {
            assert!(got[at] >= base[at]);
            if grows[at] == 0.0 {
                assert_eq!(got[at], base[at]);
                continue;
            }
            assert!(
                got[at] <= caps[at].max(base[at]) + 0.001,
                "{got:?} {caps:?}"
            );
            if got[at] < caps[at] - 0.01 {
                below_a_cap = true;
                let this = f64::from(got[at] - base[at]) / f64::from(grows[at]);
                match rate {
                    Some(rate) => assert!(
                        (rate - this).abs() * f64::from(grows[at]) < 0.02,
                        "{rate} {this}"
                    ),
                    None if grows[at] > 0.1 => rate = Some(this),
                    None => {}
                }
            } else {
                at_a_cap = true;
            }
        }
        if let Some(rate) = rate {
            for at in 0..count {
                if grows[at] > 0.0 && got[at] >= caps[at] && base[at] < caps[at] {
                    assert!(
                        f64::from(base[at]) + rate * f64::from(grows[at])
                            > f64::from(caps[at]) - 0.05
                    );
                }
            }
        }
        if at_a_cap {
            capped_cases += 1;
        }
        let needed: f64 = base.iter().map(|width| f64::from(*width)).sum();
        let given: f64 = got.iter().map(|width| f64::from(*width)).sum();
        if below_a_cap && needed < f64::from(available) {
            assert!(
                (given - f64::from(available)).abs() < 0.001,
                "{given} {available}"
            );
        }
    }
    // The cases are not all of one sort.
    assert!(capped_cases > 10_000, "{capped_cases}");
}

// A cap below what a part's own parts need does not hold, and the check
// of a view reports it with the part's path: here the second child of a
// column, a column itself whose part can be no narrower than 40, capped at
// 30. A leaf so capped is not reported where its view can be that narrow:
// a cap brings a leaf's own least width down (`tests/floor.rs`), so it is
// not below it. A leaf whose view answers wider at its cap is invalid and
// is reported (`tests/leaf_height.rs`).
#[test]
fn a_cap_below_the_least_width_is_a_problem() {
    let room = Size::new(900.0, 500.0);
    let page = |capped: Part| Child::column(vec![part(100.0, 40.0, 20.0), capped], 0.0);
    let made_of_parts = |cap: f32| {
        Child::column(vec![part(100.0, 40.0, 20.0)], 0.0)
            .grow(1.0)
            .cap_width(cap)
    };
    assert_eq!(
        page(made_of_parts(30.0)).problems(Level::Preferred, &(), room),
        [Problem::CapBelowLeast {
            part: vec![1],
            cap: 30.0,
            least: 40.0
        }]
    );
    assert_eq!(
        page(made_of_parts(40.0)).problems(Level::Preferred, &(), room),
        []
    );
    let leaf = part(100.0, 40.0, 20.0).grow(1.0).cap_width(30.0);
    assert_eq!(page(leaf).problems(Level::Preferred, &(), room), []);
    // A part with no least width (here, a floor that is no length) has
    // none for a cap to be below: it is invalid input, and its cap is not
    // what is wrong with it.
    let no_floor = made_of_parts(30.0).shrinks_to(|_, _| f32::NAN);
    assert!(no_floor.query(Level::Preferred, &()).minimum.width.is_nan());
    assert_eq!(no_floor.problems_in_any_room(Level::Preferred, &()), []);
}

// A boundary that its cap holds at or below the floor it says of itself
// is at its floor: it has the least width it can have, and its own floor
// says it needs more, so it may hide what it holds. It is reported so in
// any room, though the room has width to spare.
#[test]
fn a_boundary_held_at_its_cap_is_at_its_floor() {
    let ranged = || {
        Child::ranged_leaf(
            // Its view is 100 wide in any box, and scrolls 2000 of height.
            Shape::Scrolling {
                width: 100.0,
                height: 2000.0,
            },
            |_, _, _| Size::new(300.0, 80.0),
        )
        .grow(1.0)
    };
    let at_floor = |part: &Part| {
        let plan = part
            .query_at(Level::Preferred, &(), Size::new(900.0, 500.0))
            .unwrap();
        (
            plan.size().width,
            part.boundaries_at_floor(Level::Preferred, &(), &plan),
        )
    };
    let reported = AtFloor {
        path: Vec::new(),
        width: true,
        height: false,
    };
    // Capped below its floor of 300, it is as wide as its cap.
    assert_eq!(
        at_floor(&ranged().cap_width(150.0)),
        (150.0, vec![reported.clone()])
    );
    // Capped at its floor: the same.
    assert_eq!(
        at_floor(&ranged().cap_width(300.0)),
        (300.0, vec![reported])
    );
    // Capped above it, it grows to its cap and is above its floor; and
    // with no cap it takes the room.
    assert_eq!(at_floor(&ranged().cap_width(400.0)), (400.0, vec![]));
    assert_eq!(at_floor(&ranged()), (900.0, vec![]));
}
