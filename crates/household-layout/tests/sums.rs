// SPDX-License-Identifier: GPL-3.0-only

//! A holder's sums: its parts' sizes and the gaps between them, added up
//! for its preferred size, its least size, its planned height and its
//! floor of height. Sizes on a screen are not whole numbers (a line of
//! text is 19.6 high), and a sum of such numbers depends on the order they
//! are added in. So every such sum is made in one order, in one place
//! (`Run` in `allocation.rs`), and these tests hold the two things that
//! follow: equal parts give equal sums, and a holder's least is never
//! above its preferred size. That a holder fits the room these sums say
//! it needs, at any size, is in `rounding.rs`.

mod common;

use common::{Part, Shape, fixed, part};
use household_layout::{Child, LeafHeight, LeafSizes, Level, Plan, Size, Structure};

// A column of labels in a column, in a room far larger than it: every one
// is planned. Before the sums had one order, 105 of these 720 were refused
// in every room, because the inner column's floor of height came out one
// rounding step above its height.
#[test]
fn a_column_of_fractional_heights_in_a_column_is_planned() {
    let mut refused = Vec::new();
    for height in [19.6_f32, 20.3, 14.0, 24.5, 33.3] {
        for gap in [4.0_f32, 8.0, 12.0, 24.0] {
            for count in 1..=12 {
                for before in 0..=2 {
                    let leaf = || fixed(100.0, height);
                    let inner = Child::column((0..count).map(|_| leaf()).collect(), gap);
                    let mut parts: Vec<Part> = (0..before).map(|_| leaf()).collect();
                    parts.push(inner);
                    let page = Child::column(parts, 12.0);
                    if let Err(error) =
                        page.query_at(Level::Preferred, &(), Size::new(1000.0, 5000.0))
                    {
                        refused.push((height, gap, count, before, error));
                    }
                }
            }
        }
    }
    assert_eq!(refused, []);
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

    /// A size that is not a whole number: tenths, as text gives, or any
    /// fraction.
    fn size(&mut self, most: f32) -> f32 {
        if self.next() < 0.5 {
            (self.next() * most * 10.0).floor() / 10.0 + 0.1
        } else {
            self.next() * most + 0.01
        }
    }
}

/// The room the random trees are planned in. The largest of them is under
/// 3,500 each way (four parts of 30 and three gaps of 24, three deep), so
/// this is room enough: these tests are about the sums, and a tree always
/// has room to spare here. Trees in the room they need, and in rooms of
/// tens of thousands, are in `rounding.rs`.
const ROOM: Size = Size::new(4000.0, 4000.0);

/// A random tree of rows and columns, `depth` deep at most, of parts whose
/// least size is at most their preferred size. `ranges` says whether it
/// may hold a part that takes a range of heights. Every holder made on the
/// way is checked by `holder`.
fn tree(numbers: &mut Numbers, depth: u32, ranges: bool, holder: &mut dyn FnMut(&Part)) -> Part {
    if depth == 0 || numbers.next() < 0.25 {
        let height = numbers.size(30.0);
        return if ranges && numbers.next() < 0.2 {
            // Content `height` high in a scroller that can be as low as
            // `floor`.
            let floor = height * numbers.next();
            let width = numbers.size(30.0);
            Child::ranged_leaf(Shape::Scrolling { width, height }, move |_, _, _| {
                Size::new(width, floor)
            })
        } else if numbers.next() < 0.5 {
            fixed(numbers.size(30.0), height)
        } else {
            let minimum = numbers.size(20.0);
            part(minimum + numbers.next() * 20.0, minimum, height)
        };
    }
    let count = 1 + (numbers.next() * 4.0) as usize;
    let parts: Vec<Part> = (0..count)
        .map(|_| {
            let child = tree(numbers, depth - 1, ranges, holder);
            if numbers.next() < 0.3 {
                child.weight(0.0)
            } else if numbers.next() < 0.3 {
                child.grow(1.0)
            } else {
                child
            }
        })
        .collect();
    let gap = [0.0, 4.0, 8.0, 12.0, 24.0, numbers.size(24.0)][(numbers.next() * 6.0) as usize % 6];
    let made = if numbers.next() < 0.5 {
        Child::column(parts, gap)
    } else {
        Child::row(parts, gap)
    };
    holder(&made);
    made
}

// For random nested rows and columns of parts with fractional sizes whose
// least is at most their preferred size: no holder reports a least above
// its preferred size, a room large enough always gives a plan, and in
// that plan no node's floor of height is above its height.
#[test]
fn no_holders_least_is_above_its_preferred_size() {
    let mut numbers = Numbers(0x2026_1223);
    let mut holders = 0;
    for case in 0..4000 {
        let mut check = |made: &Part| {
            holders += 1;
            let measured = made.query(Level::Preferred, &());
            assert!(
                measured.minimum.width <= measured.preferred.width
                    && measured.minimum.height <= measured.preferred.height,
                "case {case}: {measured:?}"
            );
        };
        let root = tree(&mut numbers, 3, true, &mut check);
        let plan = root
            .query_at(Level::Preferred, &(), ROOM)
            .unwrap_or_else(|error| panic!("case {case}: {error:?}"));
        root.walk(Level::Preferred, &plan, |visit| {
            assert!(
                visit.plan.minimum_height() <= visit.plan.size().height,
                "case {case} at {:?}: floor {} above height {}",
                visit.path,
                visit.plan.minimum_height(),
                visit.plan.size().height
            );
        });
    }
    assert!(holders > 3000, "{holders}");
}

/// What the width decided for each node of `plan`, made by `root`, in the
/// order a walk visits them: where it stands across, how wide it is, and,
/// for a leaf whose height is a floor, the size its view has.
fn decided_by_width(root: &Part, plan: &Plan) -> Vec<(f32, f32, Option<LeafSizes>)> {
    let mut decided = Vec::new();
    root.walk(Level::Preferred, plan, |visit| {
        let view = match visit.part.structure() {
            Structure::Leaf(leaf) => match leaf.height() {
                LeafHeight::Floor => visit.plan.leaf_sizes(),
                LeafHeight::Range { .. } => None,
            },
            Structure::Composition(_)
            | Structure::Frame(_)
            | Structure::Forms(_)
            | Structure::OwnRoot(_)
            | Structure::Scroller(_) => None,
        };
        decided.push((visit.position.x, visit.plan.size().width, view));
    });
    decided
}

// What a part's width decides, its height does not change. Each random
// tree is planned with no height to limit it, which is its plan across
// alone, and then in three finite heights: one between its floor and the
// height it took, the height it took, and one above. In each it has a
// plan, no node stands elsewhere across or has another width, and every
// leaf whose height is a floor has the view size it had. In the first of
// the three the plan is lower than the one with no limit wherever a part
// in it takes a range of heights, so the heights did change.
#[test]
fn a_finite_height_changes_no_width_and_no_place_across() {
    let mut numbers = Numbers(0x1223_4C4C);
    let mut lower = 0;
    for case in 0..3000 {
        let root = tree(&mut numbers, 3, true, &mut |_| {});
        let planned = |height: f32| {
            root.query_at(Level::Preferred, &(), Size::new(ROOM.width, height))
                .unwrap_or_else(|error| panic!("case {case} in {height}: {error:?}"))
        };
        let unbounded = planned(f32::INFINITY);
        let across = decided_by_width(&root, &unbounded);
        let (floor, taken) = (unbounded.minimum_height(), unbounded.size().height);
        let between = floor + (taken - floor) * numbers.next();
        for height in [between, taken, taken + 1.0 + 100.0 * numbers.next()] {
            let plan = planned(height);
            assert_eq!(
                decided_by_width(&root, &plan),
                across,
                "case {case} in {height}"
            );
            if plan.size().height < taken {
                lower += 1;
            }
        }
    }
    assert!(lower > 500, "{lower}");
}

// Equal parts give equal sums. Where no part takes a range of heights, a
// part's floor of height is its height; so every holder's floor is its
// height too, to the bit, however deep.
#[test]
fn a_holders_floor_is_its_height_where_no_part_ranges() {
    let mut numbers = Numbers(0x1223_2026);
    for case in 0..2000 {
        let root = tree(&mut numbers, 3, false, &mut |_| {});
        let plan = root
            .query_at(Level::Preferred, &(), ROOM)
            .unwrap_or_else(|error| panic!("case {case}: {error:?}"));
        root.walk(Level::Preferred, &plan, |visit| {
            assert_eq!(
                visit.plan.minimum_height(),
                visit.plan.size().height,
                "case {case} at {:?}",
                visit.path
            );
        });
    }
}
