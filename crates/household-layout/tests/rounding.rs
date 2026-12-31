// SPDX-License-Identifier: GPL-3.0-only

//! No plan is refused by rounding.
//!
//! Sizes on a screen are not whole numbers, and a page can be tens of
//! thousands of pixels long, where one step of an `f32` is more than the
//! engine's tolerance (`FIT_EPSILON`, 0.001). Two rules keep rounding out of
//! every decision, and these tests hold them for parts with fractional
//! sizes, from a few pixels to well past 20,000:
//!
//! 1. **A part fits in the size it says it needs.** A holder's need is one
//!    number, its parts and the gaps between them added in one order
//!    (`Run`), and that number is what is compared with the room. Planned
//!    in exactly its least width, and at that width in exactly its floor of
//!    height, a part is planned.
//! 2. **A room that was shared out is not added up again to refuse the
//!    plan.** A holder decides whether it fits before it shares its room;
//!    the shares, which are rounded, decide nothing. So a part in a room
//!    with more than it needs is planned too, whatever grows or shrinks in
//!    it.

mod common;

use common::{Part, Shape, fixed, part};
use household_layout::{Child, Edge, Level, OwnStage, Padding, Plan, Size};

const LEVEL: Level = Level::Preferred;

/// Numbers in 0..1 from a fixed start, the same on every run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// One of `count` choices.
    fn below(&mut self, count: usize) -> usize {
        ((self.next() * count as f32) as usize).min(count.saturating_sub(1))
    }

    fn chance(&mut self, of: f32) -> bool {
        self.next() < of
    }

    /// A size that is not a whole number, up to `most`: tenths, as text
    /// gives (a line is 19.6 high), or any fraction.
    fn size(&mut self, most: f32) -> f32 {
        if self.chance(0.5) {
            (self.next() * most * 10.0).floor() / 10.0 + 0.1
        } else {
            self.next() * most + 0.01
        }
    }

    /// A gap: one of the theme's steps, or any fraction.
    fn gap(&mut self) -> f32 {
        [0.0, 4.0, 8.0, 12.0, 24.0, self.size(24.0)][self.below(6)]
    }
}

/// A scroller `width` wide with content `height` high, which can be as low
/// as `floor`.
fn scroller(width: f32, height: f32, floor: f32) -> Part {
    Child::ranged_leaf(Shape::Scrolling { width, height }, move |_, _, _| {
        Size::new(width, floor)
    })
}

/// The room a part needs at least: its least width, and at that width its
/// floor of height. This is how a host finds the room to show a last stage
/// in when the window is too small for it.
fn least_room(root: &Part) -> Result<Size, String> {
    let width = root.least_width(LEVEL, &());
    let unbounded = root
        .query_at(LEVEL, &(), Size::new(width, f32::INFINITY))
        .map_err(|error| format!("in its least width {width}, unbounded height: {error:?}"))?;
    Ok(Size::new(width, unbounded.minimum_height()))
}

/// The largest of a plan's two dimensions.
fn extent(plan: &Plan) -> f32 {
    plan.size().width.max(plan.size().height)
}

// A column of equal lines, planned in exactly the height it says it needs
// at least. Lines of text are 19.6 high and the theme's gaps are whole, so
// the sums are not whole numbers; 900 lines of 58.8 with gaps of 24 are
// 74,496 high.
#[test]
fn a_column_fits_the_height_it_says_it_needs() {
    let mut refused = Vec::new();
    let mut highest: f32 = 0.0;
    for height in [19.6_f32, 20.0, 14.3, 33.3, 58.8] {
        for gap in [0.0_f32, 4.0, 8.0, 12.0, 24.0] {
            for count in 1..=900 {
                let column = Child::column((0..count).map(|_| fixed(100.0, height)).collect(), gap);
                let room = least_room(&column).unwrap();
                highest = highest.max(room.height);
                match column.query_at(LEVEL, &(), room) {
                    Ok(plan) => assert_eq!(plan.size().height, room.height),
                    Err(error) => refused.push((height, gap, count, room, error)),
                }
            }
        }
    }
    assert!(highest > 20_000.0, "{highest}");
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

// A row of unequal labels, planned in exactly the width it says it needs at
// least; the longest rows are past 20,000 wide.
#[test]
fn a_row_fits_the_width_it_says_it_needs() {
    let mut numbers = Numbers(0x1234_5678_9abc_def1);
    let mut refused = Vec::new();
    let mut widest: f32 = 0.0;
    for count in [2, 4, 8, 12, 20, 40, 80, 160] {
        for _ in 0..1500 {
            let gap = numbers.gap();
            let row = Child::row(
                (0..count)
                    .map(|_| {
                        if numbers.chance(0.5) {
                            fixed(20.0 + numbers.size(150.0), 19.6)
                        } else {
                            // A label that wraps: squeezed to its floor.
                            let floor = 20.0 + numbers.size(150.0);
                            part(floor + numbers.size(150.0), floor, 19.6)
                        }
                    })
                    .collect(),
                gap,
            );
            let room = least_room(&row).unwrap();
            widest = widest.max(room.width);
            if let Err(error) = row.query_at(LEVEL, &(), room) {
                refused.push((count, gap, room, error));
            }
        }
    }
    assert!(widest > 20_000.0, "{widest}");
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

// A row with room to spare, of parts that grow and parts that are squeezed:
// the widths it shares out are rounded, and their sum is not the room to
// the bit. It is planned all the same, in rooms up to 30,000 wide.
#[test]
fn a_row_with_room_to_spare_is_planned_whatever_it_shares_out() {
    let mut numbers = Numbers(0x0009_0009_0009_0009);
    let mut refused = Vec::new();
    let (mut planned, mut widest) = (0, 0.0_f32);
    for _ in 0..60_000 {
        let count = 2 + numbers.below(30);
        let gap = numbers.gap();
        let mut need = 0.0_f64;
        let parts: Vec<Part> = (0..count)
            .map(|_| {
                let floor = 10.0 + numbers.size(90.0);
                need += f64::from(floor) + f64::from(gap);
                let leaf = part(floor + numbers.size(200.0), floor, 19.6);
                match numbers.below(3) {
                    0 => leaf,
                    1 => leaf.grow(1.0),
                    _ => leaf.grow(1.0 + numbers.below(3) as f32),
                }
            })
            .collect();
        // Whole widths, as windows have, and fractional ones, as a part of
        // a window has.
        let room = if numbers.chance(0.5) {
            (300.0 + numbers.next() * 29_700.0).floor()
        } else {
            300.0 + numbers.size(29_700.0)
        };
        if need + 1.0 > f64::from(room) {
            continue;
        }
        planned += 1;
        widest = widest.max(room);
        if let Err(error) = Child::row(parts, gap).query_at(LEVEL, &(), Size::new(room, 100.0)) {
            refused.push((room, count, gap, error));
        }
    }
    assert!(planned > 30_000 && widest > 20_000.0, "{planned} {widest}");
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

// A column of lines and of one to four scrollers that share the height
// that is left, in window heights and far beyond: planned whenever the
// room holds the lines and the scrollers' floors.
#[test]
fn a_column_whose_scrollers_share_the_rest_is_planned() {
    let mut numbers = Numbers(0x000a_000a_000a_000a);
    let mut refused = Vec::new();
    let (mut planned, mut highest) = (0, 0.0_f32);
    for _ in 0..60_000 {
        let count = 1 + numbers.below(400);
        let gap = numbers.gap();
        let mut need = 0.0_f64;
        let mut parts: Vec<Part> = (0..count)
            .map(|_| {
                let height = [19.6_f32, 39.2, 32.0, 14.3, 58.8][numbers.below(5)];
                need += f64::from(height) + f64::from(gap);
                fixed(50.0, height)
            })
            .collect();
        for _ in 0..1 + numbers.below(4) {
            need += 40.0 + f64::from(gap);
            parts.push(scroller(50.0, 50_000.0, 40.0).grow_height(1.0));
        }
        let room = if numbers.chance(0.5) {
            (200.0 + numbers.next() * 29_800.0).floor()
        } else {
            200.0 + numbers.size(29_800.0)
        };
        if need + 1.0 > f64::from(room) {
            continue;
        }
        planned += 1;
        highest = highest.max(room);
        if let Err(error) = Child::column(parts, gap).query_at(LEVEL, &(), Size::new(100.0, room)) {
            refused.push((room, count, gap, error));
        }
    }
    assert!(
        planned > 20_000 && highest > 20_000.0,
        "{planned} {highest}"
    );
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

/// A random tree of rows, columns, wraps and own roots, and of frames
/// where `frames` says so, `depth` deep at most, of parts with fractional
/// sizes up to `most`: boxes of one size, labels that are squeezed to a
/// floor, and scrollers. A frame's paddings are whole numbers, as the
/// theme's are.
fn tree(numbers: &mut Numbers, depth: u32, most: f32, frames: bool) -> Part {
    if depth == 0 || numbers.chance(0.2) {
        let height = numbers.size(most);
        return match numbers.below(4) {
            0 => {
                let floor = height * numbers.next();
                let scroller = scroller(numbers.size(most), height, floor);
                if numbers.chance(0.5) {
                    scroller.grow_height(1.0)
                } else {
                    scroller
                }
            }
            1 | 2 => fixed(numbers.size(most), height),
            _ => {
                let minimum = numbers.size(most);
                part(minimum + numbers.size(most), minimum, height)
            }
        };
    }
    let holds = |numbers: &mut Numbers| -> Vec<Part> {
        let count = 1 + numbers.below(12);
        (0..count)
            .map(|_| {
                let child = tree(numbers, depth - 1, most, frames);
                match numbers.below(4) {
                    0 => child.weight(0.0),
                    1 => child.grow(1.0),
                    _ => child,
                }
            })
            .collect()
    };
    match numbers.below(8) {
        0..=2 => Child::column(holds(numbers), numbers.gap()),
        3 | 4 => Child::row(holds(numbers), numbers.gap()),
        5 => Child::wrap(holds(numbers), numbers.gap()),
        6 if frames => {
            let padding = Padding {
                top: numbers.below(25) as f32,
                right: numbers.below(25) as f32,
                bottom: numbers.below(25) as f32,
                left: numbers.below(25) as f32,
            };
            Child::frame(
                tree(numbers, depth - 1, most, frames),
                padding,
                (),
                Edge::NotSeen,
            )
        }
        _ => Child::own_root(
            vec![OwnStage::given(Child::row(holds(numbers), numbers.gap()))],
            OwnStage::given(Child::column(holds(numbers), numbers.gap())),
        ),
    }
}

/// The size from which a frame whose paddings are whole numbers may not
/// fit the room it says it needs
/// (`a_frame_fits_the_room_it_says_it_needs_while_a_step_is_within_the_tolerance`).
const FRAMES_UP_TO: f32 = 32_768.0;

// Any tree, planned in exactly the room it says it needs at least: its
// least width, and its floor of height at that width. The trees are of
// every size from a few pixels to far past 20,000; those with frames in
// them are held to it as far as a frame is.
#[test]
fn a_tree_fits_the_room_it_says_it_needs() {
    let mut numbers = Numbers(0x2026_1223_0003_000a);
    let mut refused = Vec::new();
    let (mut largest, mut largest_framed): (f32, f32) = (0.0, 0.0);
    for case in 0..8000 {
        let most = [30.0, 300.0, 3000.0][numbers.below(3)];
        let frames = numbers.chance(0.5);
        let root = tree(&mut numbers, 3, most, frames);
        let width = root.least_width(LEVEL, &());
        if frames && width >= FRAMES_UP_TO {
            continue;
        }
        let room = match least_room(&root) {
            Ok(room) => room,
            Err(error) => {
                refused.push((case, most, error));
                continue;
            }
        };
        if frames && room.height >= FRAMES_UP_TO {
            continue;
        }
        match root.query_at(LEVEL, &(), room) {
            Ok(plan) if frames => largest_framed = largest_framed.max(extent(&plan)),
            Ok(plan) => largest = largest.max(extent(&plan)),
            Err(error) => refused.push((case, most, format!("in {room:?}: {error:?}"))),
        }
    }
    assert!(
        largest > 20_000.0 && largest_framed > 20_000.0,
        "{largest} {largest_framed}"
    );
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

// Any tree, in a room with more than it needs, by any amount: whatever it
// shares out inside, it is planned.
#[test]
fn a_tree_in_a_room_with_more_than_it_needs_is_planned() {
    let mut numbers = Numbers(0x2026_1223_0003_000b);
    let mut refused = Vec::new();
    let (mut largest, mut largest_framed): (f32, f32) = (0.0, 0.0);
    for case in 0..8000 {
        let most = [30.0, 300.0, 3000.0][numbers.below(3)];
        let frames = numbers.chance(0.5);
        let root = tree(&mut numbers, 3, most, frames);
        let more = |numbers: &mut Numbers| match numbers.below(4) {
            0 => 0.0,
            1 => numbers.size(2.0),
            2 => numbers.size(400.0),
            _ => (numbers.next() * 20_000.0).floor(),
        };
        let width = root.least_width(LEVEL, &()) + more(&mut numbers);
        let floor = match root.query_at(LEVEL, &(), Size::new(width, f32::INFINITY)) {
            Ok(plan) => plan.minimum_height(),
            Err(error) => {
                refused.push((case, format!("{width} wide, unbounded height: {error:?}")));
                continue;
            }
        };
        let room = Size::new(width, floor + more(&mut numbers));
        if frames && room.width.max(room.height) >= FRAMES_UP_TO {
            continue;
        }
        match root.query_at(LEVEL, &(), room) {
            Ok(plan) if frames => largest_framed = largest_framed.max(extent(&plan)),
            Ok(plan) => largest = largest.max(extent(&plan)),
            Err(error) => refused.push((case, format!("in {room:?}: {error:?}"))),
        }
    }
    assert!(
        largest > 20_000.0 && largest_framed > 10_000.0,
        "{largest} {largest_framed}"
    );
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

// A frame's content is planned in the frame's room less its padding. That
// is a difference, and it is rounded; the frame's own size is its
// content's plus the padding, rounded too. Both are the arithmetic of the
// toolkit that lays the frame out, and the plan has to be the numbers the
// toolkit will find. So a frame in exactly the room it says it needs can
// leave its content a rounding step less than the content needs, and it is
// the tolerance that lets that fit, while the step is within it:
//
// - With paddings that are whole numbers, as the theme's are, the
//   difference is exact, and what is lost is the one rounding of the sum:
//   at most half a step of the room, which is within the tolerance in
//   rooms under 32,768, however the frames are nested.
// - With any padding, one frame loses at most a step of its content's
//   size, within the tolerance under 16,384.
//
// Above those sizes about one frame in a thousand is refused the room it
// asked for.
#[test]
fn a_frame_fits_the_room_it_says_it_needs_while_a_step_is_within_the_tolerance() {
    let mut numbers = Numbers(0x2026_1223_0003_000d);
    let mut refused = Vec::new();
    let mut widest: [f32; 2] = [0.0, 0.0];
    for case in 0..60_000 {
        let whole = case % 2 == 0;
        let (limit, frames) = if whole {
            (FRAMES_UP_TO, 1 + numbers.below(4))
        } else {
            (16_384.0, 1)
        };
        let count = 1 + numbers.below(40);
        let most = [50.0, 500.0, 3000.0][numbers.below(3)];
        let mut part = Child::row(
            (0..count)
                .map(|_| fixed(numbers.size(most), 19.6))
                .collect(),
            8.0,
        );
        for _ in 0..frames {
            let mut side = || {
                if whole {
                    numbers.below(25) as f32
                } else {
                    numbers.next() * 24.0
                }
            };
            let padding = Padding {
                top: side(),
                right: side(),
                bottom: side(),
                left: side(),
            };
            part = Child::frame(part, padding, (), Edge::NotSeen);
        }
        let width = part.least_width(LEVEL, &());
        if width >= limit {
            continue;
        }
        widest[usize::from(whole)] = widest[usize::from(whole)].max(width);
        if let Err(error) = part.query_at(LEVEL, &(), Size::new(width, f32::INFINITY)) {
            refused.push((case, width, error));
        }
    }
    assert!(widest[0] > 16_000.0 && widest[1] > 32_000.0, "{widest:?}");
    assert_eq!(refused.len(), 0, "first of them: {:?}", refused.first());
}

// A row given exactly the width it prefers gives every part the width that
// part prefers, to the bit: what a part prefers is one number too, and a
// row that has it is not short by a rounding step. (A label squeezed by a
// millionth of a pixel is asked its height at a width it does not fit on
// one line.)
#[test]
fn a_row_in_the_width_it_prefers_gives_each_part_what_it_prefers() {
    let mut numbers = Numbers(0x2026_1223_0003_000c);
    let mut squeezed = Vec::new();
    for case in 0..20_000 {
        let count = 2 + numbers.below(40);
        let gap = numbers.gap();
        let preferred: Vec<f32> = (0..count).map(|_| 20.0 + numbers.size(600.0)).collect();
        let row = Child::row(
            preferred
                .iter()
                .map(|preferred| part(*preferred, 10.0, 19.6))
                .collect(),
            gap,
        );
        let width = row.query(LEVEL, &()).preferred.width;
        let plan = row.query_at(LEVEL, &(), Size::new(width, 100.0)).unwrap();
        let given: Vec<f32> = plan
            .children()
            .iter()
            .map(|placed| placed.plan().size().width)
            .collect();
        if given != preferred {
            squeezed.push((case, width));
        }
    }
    assert_eq!(
        squeezed.len(),
        0,
        "of 20000 rows; first of them: {:?}",
        squeezed.first()
    );
}
