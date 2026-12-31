// SPDX-License-Identifier: GPL-3.0-only

//! A part is laid out where its plan says, as large as its plan says.
//!
//! A plan says where each part of a stage stands and how large it is, and
//! the widgets are then built from the plan and laid out by the toolkit.
//! The tests here take random views in which every native thing keeps its
//! word (`random_views`), plan each at every level in several rooms,
//! render it from its own plan as a caller does, and compare what was
//! laid out with the plan: the box each part publishes for its region,
//! the box of each leaf's view, and the list of faults, which should be
//! empty since nothing native differs from what it said.
//!
//! What is compared, and how closely:
//!
//! - **A position** (a part's corner, a leaf's view's corner) with the
//!   plan's, to the last bit: the sum of the positions on the way down to
//!   it, outermost first.
//! - **A size** with the plan's, within the tolerance (`FIT_EPSILON`); a
//!   leaf's view with the sizes its plan allows.
//! - **A fault** of any kind is a find.
//!
//! What they find is written at each test. In short: every part's box
//! is its plan's size to the last bit, in a row of any length; and a few
//! corners inside a frame's chrome, where the toolkit places, are a
//! rounding step from the plan's, never farther than the tolerance. That
//! is no native thing breaking its word, and no fault.

use super::random_views::{Kind, Made, Random, Seen, What, Words, view};
use super::test_fixtures::{placed, sized};
use super::*;
use crate::test_renderer::renderer;
use std::collections::BTreeMap;

/// What laying a part out from a plan gave.
struct Laid {
    faults: Vec<Fault>,
    size: Size,
    met: Vec<What>,
}

/// Render `part` from `plan` and lay it out as a stage is committed (as
/// wide as the plan at most, its height its own), then operate on it once.
/// The rendering is one that is shown whatever differs, so that what it
/// publishes can be read beside its faults.
fn lay_out(
    part: &Child<'static, ()>,
    level: Level,
    plan: &GeometryPlan,
    renderer: &Renderer,
) -> Laid {
    let faults = Faults::showing();
    let mut content = part.render(level, plan, &faults);
    let mut tree = Tree::new(content.as_widget());
    let limits = layout::Limits::with_compression(
        Size::ZERO,
        Size::new(plan.size.width, f32::INFINITY),
        Size::new(true, true),
    );
    let node = content.as_widget_mut().layout(&mut tree, renderer, &limits);
    let mut seen = Seen::default();
    content
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), renderer, &mut seen);
    Laid {
        faults: faults.all(),
        size: node.size(),
        met: seen.met,
    }
}

/// How far `shown` is outside `least` to `most`, the larger of the two
/// axes.
fn outside(least: Size, most: Size, shown: Size) -> f32 {
    let one = |least: f32, most: f32, shown: f32| (least - shown).max(shown - most).max(0.0);
    one(least.width, most.width, shown.width).max(one(least.height, most.height, shown.height))
}

/// Whether two lengths are the same to the last bit.
fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
}

/// Whether two lengths are within the tolerance of each other.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= FIT_EPSILON
}

/// What the comparison of many views found.
#[derive(Default)]
struct Tally {
    views: usize,
    plans: usize,
    /// Rooms a view had no plan in.
    no_plan: usize,
    /// Plans of a view that is hidden as a whole.
    hidden: usize,
    /// Plans made in a room with no bound on its width, and on its height.
    unbounded: (usize, usize),
    parts: usize,
    leaves: usize,
    /// Parts whose box is the plan's size to the last bit, and those whose
    /// box is within the tolerance of it and not to the last bit.
    sizes: (usize, usize),
    /// How many parts of each kind were compared, and with each word.
    kinds: BTreeMap<&'static str, usize>,
    words: BTreeMap<&'static str, usize>,
    /// Corners within the tolerance of the plan's and not the plan's to
    /// the last bit, of parts and of leaves' views: those inside a frame's
    /// chrome, where the toolkit places the content.
    corners_near: (usize, usize),
    /// The farthest such a corner is from the plan's, on either axis.
    farthest: f32,
    /// Where such a corner first appears: the axis, and the kind of the
    /// part that holds a part whose corner is off where its own is not.
    first_off: BTreeMap<String, usize>,
    /// The faults recorded. A generated leaf keeps its word, so there
    /// should be none, and each is also said in `others`.
    faults: usize,
    /// Everything else, each said in one line: a find that is not of
    /// that class.
    others: Vec<String>,
}

/// Compare `part`, the part of `made` that `plan` was made from, laid out
/// from the plan, with the plan, and add to `tally`.
#[allow(clippy::too_many_arguments)]
fn compare(
    made: &Made,
    part: &Child<'static, ()>,
    seed: u64,
    level: Level,
    room: Size,
    plan: &GeometryPlan,
    renderer: &Renderer,
    tally: &mut Tally,
) {
    let laid = lay_out(part, level, plan, renderer);
    let planned = made.planned(level, plan);
    let whose = format!(
        "view {seed} at {level:?} in {} by {}",
        room.width, room.height
    );
    tally.plans += 1;
    tally.hidden += usize::from(plan.hidden);
    tally.unbounded.0 += usize::from(room.width.is_infinite());
    tally.unbounded.1 += usize::from(room.height.is_infinite());

    tally.faults += laid.faults.len();
    for fault in &laid.faults {
        let at = made.part_at(level, fault.at.steps());
        tally.others.push(format!(
            "{whose}: a fault at {}: {:?}",
            at.map_or("no part", |at| at.kind.name()),
            fault.differs
        ));
    }

    let mut published: BTreeMap<u64, Vec<Rectangle>> = BTreeMap::new();
    let mut views: BTreeMap<u64, Vec<Rectangle>> = BTreeMap::new();
    for met in &laid.met {
        match met {
            What::Part(id, bounds) => published.entry(*id).or_default().push(*bounds),
            What::Leaf(id, bounds) => views.entry(*id).or_default().push(*bounds),
        }
    }

    // Whether each part's corner is the plan's to the last bit, across and
    // down, so that a part held by one whose corner is off is not counted
    // as where it began.
    let mut exact: BTreeMap<u64, (bool, bool)> = BTreeMap::new();
    let kinds: BTreeMap<u64, &'static str> = planned
        .parts
        .iter()
        .map(|part| (part.made.id, part.made.kind.name()))
        .collect();
    for part in &planned.parts {
        let (id, kind, wanted) = (part.made.id, part.made.kind.name(), part.bounds);
        tally.parts += 1;
        *tally.kinds.entry(kind).or_default() += 1;
        for word in part.made.words() {
            *tally.words.entry(word).or_default() += 1;
        }
        let found = published.remove(&id).unwrap_or_default();
        let [shown] = found.as_slice() else {
            tally.others.push(format!(
                "{whose}: {kind} {id} is published {} times",
                found.len()
            ));
            continue;
        };
        let is = (same(shown.x, wanted.x), same(shown.y, wanted.y));
        exact.insert(id, is);
        if !near(shown.x, wanted.x) || !near(shown.y, wanted.y) {
            tally.others.push(format!(
                "{whose}: {kind} {id} is planned at {:?} and laid out at {:?}",
                wanted.position(),
                shown.position()
            ));
        } else if is != (true, true) {
            tally.corners_near.0 += 1;
            tally.farthest = tally
                .farthest
                .max((shown.x - wanted.x).abs())
                .max((shown.y - wanted.y).abs());
            let holders = part
                .holder
                .and_then(|holder| exact.get(&holder).copied())
                .unwrap_or((true, true));
            let held_in = part
                .holder
                .and_then(|holder| kinds.get(&holder).copied())
                .unwrap_or("nothing");
            for (off, way) in [(!is.0 && holders.0, "across"), (!is.1 && holders.1, "down")] {
                if off {
                    *tally
                        .first_off
                        .entry(format!("{way}, in {held_in}"))
                        .or_default() += 1;
                }
            }
        }
        if same(shown.width, wanted.width) && same(shown.height, wanted.height) {
            tally.sizes.0 += 1;
        } else if near(shown.width, wanted.width) && near(shown.height, wanted.height) {
            tally.sizes.1 += 1;
        } else {
            tally.others.push(format!(
                "{whose}: {kind} {id} is planned {:?} and laid out {:?}",
                wanted.size(),
                shown.size()
            ));
        }
    }
    for id in published.keys() {
        tally.others.push(format!(
            "{whose}: part {id} is published and not shown by the plan"
        ));
    }

    for (id, corner, sizes) in &planned.leaves {
        tally.leaves += 1;
        let found = views.remove(id).unwrap_or_default();
        let [shown] = found.as_slice() else {
            tally.others.push(format!(
                "{whose}: the view of leaf {id} is laid out {} times",
                found.len()
            ));
            continue;
        };
        if !near(shown.x, corner.x) || !near(shown.y, corner.y) {
            tally.others.push(format!(
                "{whose}: the view of leaf {id} is planned at {corner:?} and laid out at {:?}",
                shown.position()
            ));
        } else if !same(shown.x, corner.x) || !same(shown.y, corner.y) {
            tally.corners_near.1 += 1;
            tally.farthest = tally
                .farthest
                .max((shown.x - corner.x).abs())
                .max((shown.y - corner.y).abs());
        }
        if outside(sizes.least, sizes.most, shown.size()) > FIT_EPSILON {
            tally.others.push(format!(
                "{whose}: the view of leaf {id} may be {sizes:?} and is laid out {:?}",
                shown.size()
            ));
        }
    }
    for id in views.keys() {
        tally.others.push(format!(
            "{whose}: the view of leaf {id} is laid out and not shown by the plan"
        ));
    }
}

/// The rooms a view is planned in at one level, from what it measures
/// there: the size it prefers; its least width with all the height there
/// is; a width between the two; more than it prefers both ways, so that
/// what grows does; all the width there is; and a room of any size near
/// what it prefers, often too short or too narrow.
fn rooms(measured: MeasuredSize, random: &mut Random) -> [Size; 6] {
    let (preferred, minimum) = (measured.preferred, measured.minimum);
    let between = minimum.width + (preferred.width - minimum.width) * random.length(0.0, 1.0);
    [
        preferred,
        Size::new(minimum.width, f32::INFINITY),
        Size::new(between, 4000.0),
        Size::new(
            preferred.width + random.length(0.0, 300.0),
            preferred.height + random.length(0.0, 300.0),
        ),
        Size::new(f32::INFINITY, preferred.height + random.length(0.0, 100.0)),
        Size::new(
            preferred.width * random.length(0.5, 1.5),
            preferred.height * random.length(0.3, 1.5),
        ),
    ]
}

/// Compare the views numbered `seeds`, each at every level in its rooms.
fn compared(seeds: std::ops::Range<u64>) -> Tally {
    let renderer = renderer();
    let mut tally = Tally::default();
    for seed in seeds {
        let made = view(seed);
        let part = made.child();
        // The rooms' own numbers, apart from the view's.
        let mut random = Random::new(!seed);
        tally.views += 1;
        for level in Level::ALL {
            let measured = part.query(level, &renderer);
            for room in rooms(measured, &mut random) {
                match part.query_at(level, &renderer, room) {
                    Ok(plan) => {
                        compare(
                            &made, &part, seed, level, room, &plan, &renderer, &mut tally,
                        );
                    }
                    Err(_) => tally.no_plan += 1,
                }
            }
        }
    }
    tally
}

// What 5,000 random views come out as, each at the four levels in six
// rooms. Nothing native differs from what it said, so nothing differs
// from the plan: no fault is recorded, each part is published once, each
// leaf's view is laid out once at a size its plan allows, and each part's
// box is the plan's size to the last bit, also where a length is not
// exact in binary.
//
// Every corner is the plan's to the last bit where the kit places, which
// is everywhere but inside a frame's chrome. There the toolkit's
// container places the frame's content by its own padding, and a corner
// can be a rounding step from the plan's: 195 parts and 139 leaves' views
// of the 657,939 parts, the farthest 0.000061 away, each beginning
// across, in a frame. The numbers are held, so that a change in what
// places a part is seen here.
#[test]
fn a_random_view_is_laid_out_where_its_plan_says() {
    let tally = compared(0..5000);
    println!(
        "{} views, {} plans ({} of a hidden view; {} in a room with no bound on its width and {} \
         on its height), {} rooms with no plan",
        tally.views, tally.plans, tally.hidden, tally.unbounded.0, tally.unbounded.1, tally.no_plan
    );
    println!(
        "{} parts, {} boxes the plan's size to the last bit and {} within the tolerance; {} \
         leaves' views",
        tally.parts, tally.sizes.0, tally.sizes.1, tally.leaves
    );
    println!("parts of each kind: {:?}", tally.kinds);
    println!("parts with each word: {:?}", tally.words);
    println!(
        "corners within the tolerance and not to the last bit: {} of parts, {} of leaves' views, \
         the farthest {} from the plan's; where they begin: {:?}",
        tally.corners_near.0, tally.corners_near.1, tally.farthest, tally.first_off
    );
    println!("faults: {}", tally.faults);
    assert_eq!(tally.faults, 0);
    assert!(
        tally.others.is_empty(),
        "{} finds that are neither, the first of them:\n{}",
        tally.others.len(),
        tally
            .others
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    // The views are of every kind and say every word, in rooms of every
    // sort, and some have no plan or show nothing.
    for kind in [
        "a leaf of one size",
        "a filling leaf",
        "a wrapping leaf",
        "a ranging leaf",
        "a row",
        "a top-aligned row",
        "a column",
        "a wrap",
        "a frame",
        "a scroller",
        "an own root",
        "forms",
        "fixed lengths",
        "a fill of the width",
    ] {
        assert!(
            tally.kinds.get(kind).is_some_and(|parts| *parts > 1000),
            "{kind}"
        );
    }
    for word in [
        "grow",
        "weight",
        "grow_height",
        "cap_width",
        "centre_width",
        "hidden_when",
        "map_view",
        "seen_within",
    ] {
        assert!(
            tally.words.get(word).is_some_and(|parts| *parts > 1000),
            "{word}"
        );
    }
    assert!(tally.unbounded.0 > 1000 && tally.unbounded.1 > 1000);
    assert!(tally.no_plan > 1000 && tally.hidden > 1000);
    // Every box is the plan's size to the last bit.
    assert_eq!((tally.parts, tally.sizes), (658_159, (658_159, 0)));
    assert_eq!(tally.leaves, 383_225);
    // The corners a rounding step off are inside a frame's chrome, across.
    assert_eq!(tally.corners_near, (240, 166));
    assert_eq!(tally.farthest, 0.000_061_035_156);
    assert_eq!(
        tally.first_off,
        BTreeMap::from([("across, in a frame".to_owned(), 105)])
    );
}

/// What becomes, at one level, of a view that holds a leaf of one size
/// capped below its width (`Made::wider_than_their_cap`). Such a leaf is
/// invalid when it is measured, and so has no plan; the three cases are
/// how far up that is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum IllMade {
    /// The view's measurement is not a size: the leaf's was carried up
    /// to the view's root. It has no plan in any room.
    NoSize,
    /// The view measures as a size, and in a room it is refused as
    /// invalid at a part that holds such a leaf. What holds the leaf is
    /// no size, and that was lost further up, in a part that takes the
    /// largest of a number where the one below it has none: the view is
    /// measured as if that part were not there, and is refused when its
    /// parts are planned.
    Refused,
    /// The view measures as a size and is refused so in no room: the
    /// leaf is not reached at the level (it is hidden, or in a form or a
    /// stage that is not asked), or every room fails before it is.
    PassedOver,
}

/// A view that holds such a leaf: the view's number, how many such leaves
/// it holds, and at each of the four levels what becomes of it, with how
/// many of its six rooms are refused as invalid at such a leaf or at a
/// part that holds one, have a plan, and have no plan for another reason.
type IllMadeView = (u64, usize, [(IllMade, [usize; 3]); 4]);

/// The views numbered `seeds` that hold such a leaf, each at every level
/// in its rooms (the rooms of `compared`).
fn ill_made(seeds: std::ops::Range<u64>) -> Vec<IllMadeView> {
    let renderer = renderer();
    let a_size = |measured: MeasuredSize| {
        [
            measured.preferred.width,
            measured.preferred.height,
            measured.minimum.width,
            measured.minimum.height,
        ]
        .iter()
        .all(|length| length.is_finite())
    };
    let mut found = Vec::new();
    for seed in seeds {
        let made = view(seed);
        let leaves = made.wider_than_their_cap().len();
        if leaves == 0 {
            continue;
        }
        let part = made.child();
        let mut random = Random::new(!seed);
        let levels = Level::ALL.map(|level| {
            let measured = part.query(level, &renderer);
            let mut sorts = [0; 3];
            for room in rooms(measured, &mut random) {
                // The engine's own answer, which says where a plan was
                // refused (`household_layout::Failure`).
                let planned = part
                    .part
                    .query_at_blaming(level, &renderer, core_size(room));
                let sort = match planned {
                    Ok(_) => 1,
                    Err(failure)
                        if failure.error() == AllocationError::InvalidInput
                            && made
                                .part_at(level, failure.path())
                                .is_some_and(|at| !at.wider_than_their_cap().is_empty()) =>
                    {
                        0
                    }
                    Err(_) => 2,
                };
                sorts[sort] += 1;
            }
            let becomes = if !a_size(measured) {
                IllMade::NoSize
            } else if sorts[0] > 0 {
                IllMade::Refused
            } else {
                IllMade::PassedOver
            };
            (becomes, sorts)
        });
        found.push((seed, leaves, levels));
    }
    found
}

// The random views that hold an ill-made leaf: a leaf of one size with a
// cap below its width. The generator says any word on any part and makes
// 61 of them in 5,000 views, one such leaf in each. The leaf answers its
// one size whatever it is offered, so at the width declared for it (its
// cap) it answers wider, and its measurement is not a size
// (`household_layout::Child::query`): it has no plan, and neither has
// anything that is planned with it in it.
//
// What that makes of the view that holds it is held here by its name, at
// each of the four levels, 244 in all:
//
// - **No size** (91): the view's own measurement is not a size, and no
//   room has a plan. The leaf is the view, or every part between it and
//   the view's root is no size with it: the leaf is no size in all four
//   of its numbers, and a row adds its parts' widths, a column their
//   heights and a wrap the widths they prefer; a frame and a scroller
//   round a part that is no size are none; a family of forms is the form
//   it shows.
// - **Refused** (63): the view measures as a size and is refused at a
//   part that holds the leaf when its parts are planned: in 359 rooms of
//   these 63 times six, where 11 have a plan and 8 have none for another
//   reason. A row takes the highest of its parts and a column the widest,
//   and the largest of a number and none is the number: so a column in a
//   row, which has no heights, and a row in a column, which has no
//   widths, are passed over, and so is a part given a length of its own
//   in the direction it had none. An own root measures its first and its
//   last stage only. So the view's measurement says a room it has no
//   plan in.
// - **Passed over** (90): the leaf is hidden at the level, or in a form
//   or a stage that is not asked, or every room fails before the leaf is
//   reached.
//
// Nine views are named: those in which the leaf's cap is the only thing
// amiss, so that it is this rule that decides what becomes of them. In
// seven the leaf is alone or under parts that are no size with it, and
// the view is no size; in two of those the leaf is the form that a
// family of forms which grows shows (views 382 and 4917), and would be
// given all the family's width, never its cap. In two an own root shows
// another stage than the leaf's (views 1757 and 3829), and the view is
// refused in every room. A rule that did not ask the leaf would plan
// those four and lay them out with no fault. An ill-made leaf is refused
// wherever it is, and nothing is rendered round it.
#[test]
fn a_view_that_holds_a_leaf_capped_below_its_one_width_has_no_plan_where_the_leaf_is_reached() {
    let found = ill_made(0..5000);
    for (seed, leaves, levels) in &found {
        println!("CLASS view {seed} ({leaves}): {levels:?}");
    }
    let count = |which: IllMade| {
        found
            .iter()
            .flat_map(|(_, _, levels)| levels)
            .filter(|(becomes, _)| *becomes == which)
            .count()
    };
    let leaves: usize = found.iter().map(|(_, leaves, _)| leaves).sum();
    assert_eq!((found.len(), leaves), (61, 61));
    assert_eq!(
        [IllMade::NoSize, IllMade::Refused, IllMade::PassedOver].map(count),
        [91, 63, 90]
    );
    // The rooms of the views that measure as a size and are refused.
    let mut refused = [0; 3];
    for (becomes, sorts) in found.iter().flat_map(|(_, _, levels)| levels) {
        match becomes {
            // A view that is no size has a plan in no room.
            IllMade::NoSize => assert_eq!(sorts[1], 0),
            IllMade::Refused => {
                for (sum, sort) in refused.iter_mut().zip(sorts) {
                    *sum += sort;
                }
            }
            IllMade::PassedOver => {}
        }
    }
    assert_eq!(refused, [359, 11, 8]);
    // The nine views, each at the levels where its leaf is reached:
    // Preferred, Mild, Strong, AllPermitted.
    let at = |seed: u64| -> Vec<(IllMade, [usize; 3])> {
        found
            .iter()
            .find(|(view, _, _)| *view == seed)
            .map(|(_, _, levels)| levels.to_vec())
            .unwrap_or_default()
    };
    let every = [true; 4];
    for (seed, levels) in [
        (77, every),
        (605, [true, false, false, false]),
        (2149, every),
        (2661, every),
        (3995, every),
        (382, [false, false, true, true]),
        (4917, [true, false, false, false]),
    ] {
        for (reached, (becomes, _)) in levels.into_iter().zip(at(seed)) {
            assert_eq!(becomes == IllMade::NoSize, reached, "view {seed}");
        }
    }
    for (seed, levels) in [(1757, every), (3829, every)] {
        for (reached, found) in levels.into_iter().zip(at(seed)) {
            // Refused in all six rooms, or not at all.
            let expected = if reached {
                (IllMade::Refused, 6)
            } else {
                (IllMade::PassedOver, 0)
            };
            assert_eq!((found.0, found.1[0]), expected, "view {seed}");
        }
    }
}

/// Chrome that keeps its word: exactly `padding` round its content.
fn framed(content: Child<'static, ()>, padding: f32) -> Child<'static, ()> {
    framed_child(content, padding, move |content| {
        widget::container(content).padding(padding).into()
    })
}

// A frame is as high as its content and its padding and nothing else,
// also where it grows in height (`household_layout::Child::plan_along`). A
// frame passes its growth to its content. Where the content takes it, the
// frame is the height it was given because its content is. Content with a
// fixed height does not take it, and then the frame takes none either: its
// plan is the height that chrome which adds exactly its padding comes out
// at, so nothing differs and a list of the layout module shows the stage.
// (Before this rule the frame was planned as high as the room, its chrome
// came out lower, and the stage was refused: 62 faults in the random
// views above.)
#[test]
fn a_frame_that_grows_in_height_round_content_that_does_not_is_as_high_as_its_chrome() {
    let renderer = renderer();
    let room = Size::new(100.0, 200.0);
    let fixed = || sized(20.0, 30.0).fixed_dimensions(None, Some(30.0));
    let chosen = |stage: Child<'static, ()>| {
        let mut list = stages(vec![Stage::new(Level::Preferred, stage)]);
        list.layout(
            &mut Tree::empty(),
            &renderer,
            &layout::Limits::new(Size::ZERO, room),
        );
        list.selection().is_some_and(|selection| selection.is_ok())
    };
    let frame = framed(fixed(), 4.0).grow_height(1.0);
    let plan = frame.query_at(Level::Preferred, &renderer, room).unwrap();
    assert_eq!(plan.size, Size::new(28.0, 38.0));
    assert_eq!(placed(&plan), [(0, [4.0, 4.0], [20.0, 30.0])]);
    let laid = lay_out(&frame, Level::Preferred, &plan, &renderer);
    assert_eq!((laid.size, laid.faults.len()), (Size::new(28.0, 38.0), 0));
    assert!(chosen(framed(fixed(), 4.0).grow_height(1.0)));
    // A frame round that frame, and a family whose form the frame is: each
    // is as high as what its growth reaches makes it.
    for part in [
        framed(framed(fixed(), 4.0), 5.0).grow_height(1.0),
        forms(vec![(Level::Preferred, framed(fixed(), 4.0))]).grow_height(1.0),
    ] {
        let plan = part.query_at(Level::Preferred, &renderer, room).unwrap();
        let laid = lay_out(&part, Level::Preferred, &plan, &renderer);
        assert!(plan.size.height < 50.0, "{:?}", plan.size);
        assert_eq!((laid.size, laid.faults.len()), (plan.size, 0));
    }
    // Content that takes the height: the frame is its content and its
    // padding, which is the room's height.
    let taken = framed(sized(20.0, 30.0), 4.0).grow_height(1.0);
    let plan = taken.query_at(Level::Preferred, &renderer, room).unwrap();
    assert_eq!(plan.size, Size::new(28.0, 200.0));
    assert_eq!(placed(&plan), [(0, [4.0, 4.0], [20.0, 192.0])]);
    let laid = lay_out(&taken, Level::Preferred, &plan, &renderer);
    assert_eq!((laid.size, laid.faults.len()), (Size::new(28.0, 200.0), 0));
    assert!(chosen(framed(sized(20.0, 30.0), 4.0).grow_height(1.0)));
    // Without the growth the frame is its content and its padding too.
    assert!(chosen(framed(fixed(), 4.0)));
}

/// A row of `count` leaves, each `width` by 10, with `spacing` between them.
fn row_of(count: u64, width: f32, spacing: f32) -> Made {
    let leaf = |id| Made {
        id,
        kind: Kind::Sized {
            width,
            height: 10.0,
        },
        words: Words::default(),
    };
    Made {
        id: 0,
        kind: Kind::Row {
            top: false,
            spacing,
            parts: (1..=count).map(leaf).collect(),
        },
        words: Words::default(),
    }
}

/// A row of `count` leaves, each 23.7 by 10, with 3.3 between them: 700 of
/// them are 18,896.7 long.
fn long_row(count: u64) -> Made {
    row_of(count, 23.7, 3.3)
}

/// All the room there is.
const UNBOUNDED: Size = Size::new(f32::INFINITY, f32::INFINITY);

// The long case. A row is laid out by the kit's placing widget, which puts
// each part at the position its plan gives it and is its plan's size, so
// how long a row is changes nothing: 700 parts over 18,896.7 come out at
// their plan's boxes to the last bit, and so does the row.
//
// That is not so of the toolkit's own row, and it is one reason no part of
// a layout is rendered as one. Given the plan's width as the most it may
// have, the toolkit's row takes all the spacing off that width at once and
// then each part's width in turn, and gives each part at most what is
// left. The plan added the same numbers in another order, so the two sums
// end a few rounding steps apart, and in a long row the last part is left
// less than its width by more than the tolerance: 0.089 for these 700
// parts, 0.019 for 300 over 8,096.7, and 0.004 for the 49 parts of the
// last case below, 3,062 wide.
#[test]
fn a_long_row_is_its_plans_size_and_so_is_each_of_its_parts() {
    let renderer = renderer();
    for (count, planned) in [(700, 18896.7), (300, 8096.7)] {
        let made = long_row(count);
        let part = made.child();
        let plan = part
            .query_at(Level::Preferred, &renderer, UNBOUNDED)
            .unwrap();
        assert_eq!(plan.size, Size::new(planned, 10.0));
        let laid = lay_out(&part, Level::Preferred, &plan, &renderer);
        assert_eq!(laid.faults, []);
        assert_eq!(laid.size, plan.size);
        let mut boxes = BTreeMap::new();
        let mut views = BTreeMap::new();
        for met in &laid.met {
            match met {
                What::Part(id, bounds) => boxes.insert(*id, *bounds),
                What::Leaf(id, bounds) => views.insert(*id, *bounds),
            };
        }
        let planned = made.planned(Level::Preferred, &plan);
        assert_eq!(planned.parts.len() as u64, count + 1);
        for part in &planned.parts {
            let (id, wanted) = (part.made.id, part.bounds);
            assert_eq!(boxes[&id], wanted, "part {id}");
            // The row is part 0; every other part is a leaf, whose view
            // is the size it said, at its place.
            if id != 0 {
                assert_eq!(views[&id], wanted, "the view of part {id}");
            }
        }
    }
    // A row of ordinary length.
    let made = row_of(49, 55.055_054, 7.591_091);
    let part = made.child();
    let plan = part
        .query_at(Level::Preferred, &renderer, UNBOUNDED)
        .unwrap();
    let laid = lay_out(&part, Level::Preferred, &plan, &renderer);
    assert_eq!(laid.faults, []);
    assert_eq!(
        (plan.size, laid.size),
        (Size::new(3062.067, 10.0), Size::new(3062.067, 10.0))
    );

    // A column as long is its plan's size, to the last bit.
    let leaf = || sized(10.0, 23.7);
    let column = column_child((0..700).map(|_| leaf()).collect(), 3.3);
    let plan = column
        .query_at(Level::Preferred, &renderer, UNBOUNDED)
        .unwrap();
    assert_eq!(plan.size, Size::new(10.0, 18896.7));
    let laid = lay_out(&column, Level::Preferred, &plan, &renderer);
    assert_eq!((laid.size, laid.faults.len()), (plan.size, 0));
}

// What each caller does with the long row: it is its plan's size, so a
// list of the layout module shows it, a pop-up opens with it, and a frame
// round it has no fault, at its content or at its own box. (A view's stage
// is in the view layer's tests,
// `a_long_row_as_a_views_stage_is_as_planned`.)
#[test]
fn a_long_row_is_shown_by_a_list_and_a_pop_up_and_has_no_fault_in_a_frame() {
    let renderer = renderer();
    let chosen = |stage: Child<'static, ()>| {
        let mut list = stages(vec![Stage::new(Level::Preferred, stage)]);
        list.layout(
            &mut Tree::empty(),
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(20_000.0, 100.0)),
        );
        list.selection().is_some_and(|selection| selection.is_ok())
    };
    assert!(chosen(long_row(30).child()));
    assert!(chosen(long_row(700).child()));

    let opened = |stage: Child<'static, ()>| {
        let window = Rectangle::with_size(Size::new(20_000.0, 300.0));
        let attachment = Attachment::below(Rectangle::new(
            cosmic::iced::Point::new(0.0, 20.0),
            Size::new(20.0, 10.0),
        ));
        let mut content = widget::space().into();
        commit_attached(
            &[Stage::new(Level::Preferred, stage)],
            &renderer,
            window,
            &attachment,
            &mut content,
            &mut Tree::empty(),
        )
        .is_ok()
    };
    assert!(opened(long_row(30).child()));
    assert!(opened(long_row(700).child()));

    let frame = framed(long_row(700).child(), 4.0);
    let plan = frame
        .query_at(Level::Preferred, &renderer, UNBOUNDED)
        .unwrap();
    assert_eq!(plan.size, Size::new(18904.7, 18.0));
    let laid = lay_out(&frame, Level::Preferred, &plan, &renderer);
    assert_eq!(laid.faults, []);
    assert_eq!(laid.size, plan.size);
}
