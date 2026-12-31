// SPDX-License-Identifier: GPL-3.0-only

//! A ranged leaf (a leaf that takes a range of heights,
//! `Child::ranged_leaf`) is a boundary along each axis in which it grows
//! (`Child::boundary`). Along such an axis its size is its floor and the
//! room, it starts from its floor when spare room is shared, and its
//! content is not asked. Along an axis in which it does not grow it
//! prefers its content's size, up to the room.
//!
//! Its content is one native view that scrolls. A scroller whose content
//! is a part of the tree is another structure (`Child::scroller`,
//! `tests/scroller.rs`).
//!
//! The host here records every question put to a ranged leaf's content,
//! so a test can say what was asked as well as what size came of it.

use household_layout::{
    AllocationError, AtFloor, Boundary, Child, Edge, Host, LeafSizes, Level, Measured, Offer,
    Padding, Size,
};
use std::cell::RefCell;
use std::rc::Rc;

/// The questions put to one leaf, in the order they were put.
type Asked = Rc<RefCell<Vec<Offer>>>;

/// A leaf of the test host: its content's size, and the questions it was
/// asked. With no record it is an ordinary box.
#[derive(Clone)]
struct View {
    content: Size,
    asked: Option<Asked>,
}

/// A host whose leaves take less width or height where the room has less,
/// as a scrolling view does, and remember what they were asked.
struct Views;

impl Host for Views {
    type Leaf = View;
    type Context = ();
    type Note = ();
    type Chrome = ();

    fn size(leaf: &View, _: Level, _: &(), offer: Offer) -> Size {
        if let Some(asked) = &leaf.asked {
            asked.borrow_mut().push(offer);
        }
        let content = leaf.content;
        match offer {
            Offer::NeededHeight(room) => Size::new(content.width.min(room.width), content.height),
            Offer::OfferedHeight(room) => Size::new(
                content.width.min(room.width),
                content.height.min(room.height),
            ),
        }
    }
}

type Part = Child<'static, Views>;

const FLOOR: Size = Size::new(80.0, 40.0);

/// A ranged leaf with a floor of 80 × 40 round `content`, and the record of
/// what its content is asked.
fn ranged(content: Size) -> (Part, Asked) {
    let asked: Asked = Rc::default();
    let view = View {
        content,
        asked: Some(asked.clone()),
    };
    (Child::ranged_leaf(view, |_, _, _| FLOOR), asked)
}

/// A box of one size.
fn fixed(width: f32, height: f32) -> Part {
    Child::leaf(View {
        content: Size::new(width, height),
        asked: None,
    })
}

/// The different questions in `asked`, in the order each was first put.
fn questions(asked: &Asked) -> Vec<Offer> {
    let mut different = Vec::new();
    for offer in asked.borrow().iter() {
        if !different.contains(offer) {
            different.push(*offer);
        }
    }
    different
}

const UNBOUNDED: Offer = Offer::NeededHeight(Size::INFINITE);

/// The question of the height a view needs at `width`.
fn needed_at(width: f32) -> Offer {
    Offer::NeededHeight(Size::new(width, f32::INFINITY))
}

// The four cases, with content of 500 × 500 in a room of 800 × 200.

#[test]
fn growing_in_neither_it_is_asked_its_size_unbounded_and_then_in_its_room() {
    let (part, asked) = ranged(Size::new(500.0, 500.0));
    assert_eq!(part.boundary(), Boundary::default());
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    // As wide as its content, and its content's height up to the room.
    assert_eq!(plan.size(), Size::new(500.0, 200.0));
    // Measured unbounded; then planned across, at the height it would take
    // with no room to limit it; then along, at the height its room has.
    assert_eq!(
        questions(&asked),
        [
            UNBOUNDED,
            Offer::OfferedHeight(Size::new(500.0, 500.0)),
            Offer::OfferedHeight(Size::new(500.0, 200.0))
        ]
    );
}

#[test]
fn growing_in_width_only_it_is_asked_the_height_it_needs_at_the_width_given() {
    let (part, asked) = ranged(Size::new(500.0, 500.0));
    let part = part.grow(1.0);
    assert_eq!(
        part.boundary(),
        Boundary {
            width: true,
            height: false
        }
    );
    // Measured, it is its floor: its content is not asked.
    let measured = part.query(Level::Preferred, &());
    assert_eq!((measured.preferred, measured.minimum), (FLOOR, FLOOR));
    assert!(asked.borrow().is_empty());
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    // All the width, and its content's height up to the room.
    assert_eq!(plan.size(), Size::new(800.0, 200.0));
    assert_eq!(
        questions(&asked),
        [Offer::NeededHeight(Size::new(800.0, f32::INFINITY))]
    );
    // Content shorter than the room: the ranged leaf is as high as it.
    let (short, _) = ranged(Size::new(500.0, 100.0));
    let plan = short
        .grow(1.0)
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(800.0, 100.0));
}

#[test]
fn growing_in_height_only_it_is_asked_its_size_unbounded_for_its_width() {
    let (part, asked) = ranged(Size::new(500.0, 500.0));
    let part = part.grow_height(1.0);
    assert_eq!(
        part.boundary(),
        Boundary {
            width: false,
            height: true
        }
    );
    // Measured: its content's width, and in height its floor.
    let measured = part.query(Level::Preferred, &());
    assert_eq!(measured.preferred, Size::new(500.0, 40.0));
    assert_eq!(measured.minimum, FLOOR);
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    // As wide as its content, and all the height.
    assert_eq!(plan.size(), Size::new(500.0, 200.0));
    assert_eq!(questions(&asked), [UNBOUNDED]);
}

#[test]
fn growing_in_both_it_is_asked_nothing() {
    let (part, asked) = ranged(Size::new(500.0, 500.0));
    let part = part.grow(1.0).grow_height(1.0);
    assert_eq!(
        part.boundary(),
        Boundary {
            width: true,
            height: true
        }
    );
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(800.0, 200.0));
    assert_eq!(plan.minimum_height(), 40.0);
    assert!(asked.borrow().is_empty());
}

/// The rule over every way of growing, contents smaller and larger than the
/// floor and the room, and rooms from the floor up: along an axis in which
/// the ranged leaf grows its size is the room, whatever its content; along an
/// axis in which it does not, it is its content's size, raised to its
/// floor and cut to the room; and with no limit on its height, a ranged leaf
/// that grows in height is at its floor.
#[test]
fn its_size_is_the_room_where_it_grows_and_its_content_up_to_the_room_where_it_does_not() {
    let sizes = [20.0, 80.0, 150.0, 400.0, 900.0];
    for grows_wide in [false, true] {
        for grows_high in [false, true] {
            for content_width in sizes {
                for content_height in sizes {
                    for room_width in [80.0, 200.0, 600.0] {
                        for room_height in [40.0, 200.0, 600.0, f32::INFINITY] {
                            let content = Size::new(content_width, content_height);
                            let room = Size::new(room_width, room_height);
                            let (part, _) = ranged(content);
                            let part = part
                                .grow(if grows_wide { 1.0 } else { 0.0 })
                                .grow_height(if grows_high { 1.0 } else { 0.0 });
                            let plan = part.query_at(Level::Preferred, &(), room).unwrap();
                            let case = format!(
                                "grows {grows_wide}/{grows_high}, content {content:?}, room {room:?}"
                            );
                            let width = if grows_wide {
                                room_width
                            } else {
                                content_width.max(FLOOR.width).min(room_width)
                            };
                            let height = if grows_high {
                                if room_height.is_finite() {
                                    room_height
                                } else {
                                    FLOOR.height
                                }
                            } else {
                                // Its content's height at the width it has.
                                content_height.max(FLOOR.height).min(room_height)
                            };
                            assert_eq!(plan.size(), Size::new(width, height), "{case}");
                            assert_eq!(plan.minimum_height(), FLOOR.height, "{case}");
                        }
                    }
                }
            }
        }
    }
}

// The worked example: a label beside a ranged leaf in a row 868 × 500 with a
// gap of 8. The label prefers 360 and can narrow to 160; the ranged leaf's
// floor is 300 × 80 and its content is 900 × 2000.

fn label_beside(ranged: Part) -> (f32, Size) {
    let label = fixed(360.0, 20.0).minimum_width(|_, _| 160.0);
    let row = Child::row(vec![label, ranged], 8.0);
    let plan = row
        .query_at(Level::Preferred, &(), Size::new(868.0, 500.0))
        .unwrap();
    (
        plan.children()[0].plan().size().width,
        plan.children()[1].plan().size(),
    )
}

fn wide_ranged_leaf() -> Part {
    Child::ranged_leaf(
        View {
            content: Size::new(900.0, 2000.0),
            asked: None,
        },
        |_, _, _| Size::new(300.0, 80.0),
    )
}

#[test]
fn a_ranged_leaf_that_does_not_grow_squeezes_the_label_beside_it() {
    // It prefers its content's 900: 360 + 8 + 900 is 400 too many, shared
    // by how far each can narrow, 200 and 600.
    assert_eq!(
        label_beside(wide_ranged_leaf()),
        (260.0, Size::new(600.0, 500.0))
    );
}

#[test]
fn a_ranged_leaf_that_grows_in_width_leaves_the_label_its_width() {
    // It starts from its floor of 300: 360 + 8 + 300 leaves 200 to spare,
    // which it takes. It does not grow in height, so it has its content's
    // height up to the room.
    assert_eq!(
        label_beside(wide_ranged_leaf().grow(1.0)),
        (360.0, Size::new(500.0, 500.0))
    );
}

// Sharing spare height: a header 20 high above the ranged leaf in a column
// 300 high, with a second ranged leaf or a box beside it in the sharing.

#[test]
fn spare_height_is_shared_from_the_floor_not_from_the_content() {
    // Two ranged leaves growing 1 and 3, with contents 500 and 60 high. Each
    // starts from its floor of 40: 300 less 80 leaves 220, shared 55 and
    // 165. Their contents take no part.
    let (first, _) = ranged(Size::new(80.0, 500.0));
    let (second, _) = ranged(Size::new(80.0, 60.0));
    let column = Child::column(vec![first.grow_height(1.0), second.grow_height(3.0)], 0.0);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(80.0, 300.0))
        .unwrap();
    assert_eq!(plan.children()[0].plan().size().height, 95.0);
    assert_eq!(plan.children()[1].plan().size().height, 205.0);
}

#[test]
fn with_no_room_to_grow_into_it_stays_at_its_floor() {
    // A column with no limit on its height has no spare height to share.
    let (part, asked) = ranged(Size::new(80.0, 500.0));
    let column = Child::column(vec![fixed(80.0, 20.0), part.grow_height(1.0)], 10.0);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(80.0, f32::INFINITY))
        .unwrap();
    assert_eq!(plan.children()[1].plan().size().height, 40.0);
    assert_eq!(plan.size().height, 70.0);
    assert_eq!(questions(&asked), [UNBOUNDED]);
}

#[test]
fn only_its_own_growth_makes_it_a_boundary() {
    // A frame that grows passes its growth in height to the ranged leaf in
    // it, which declares none: the ranged leaf is not a boundary, so it is
    // measured by its content (60 high) and still given the room.
    let padding = Padding {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
    let (part, asked) = ranged(Size::new(80.0, 60.0));
    assert!(!part.boundary().any());
    let frame = Child::frame(part, padding, (), Edge::NotSeen).grow_height(1.0);
    assert_eq!(frame.query(Level::Preferred, &()).preferred.height, 60.0);
    let column = Child::column(vec![frame], 0.0);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(80.0, 300.0))
        .unwrap();
    assert_eq!(plan.children()[0].plan().size().height, 300.0);
    assert!(questions(&asked).contains(&UNBOUNDED));
}

// The check for ranged leaves that grow and were given no room to grow into
// (`Child::boundaries_at_floor`).

#[test]
fn a_ranged_leaf_given_no_room_to_grow_into_is_reported_with_its_path_and_axis() {
    let page = || {
        let (grows, _) = ranged(Size::new(80.0, 500.0));
        let (steady, _) = ranged(Size::new(80.0, 60.0));
        // A header, a ranged leaf that grows in height, and one that does not.
        Child::column(vec![fixed(80.0, 20.0), grows.grow_height(1.0), steady], 0.0)
    };
    let reported = |room: Size| {
        let page = page();
        let plan = page.query_at(Level::Preferred, &(), room).unwrap();
        page.boundaries_at_floor(Level::Preferred, &(), &plan)
    };
    // No limit on the height: nothing to share, the ranged leaf is at its 40.
    assert_eq!(
        reported(Size::new(80.0, f32::INFINITY)),
        [AtFloor {
            path: vec![1],
            width: false,
            height: true
        }]
    );
    // A room with height to spare: it grows, and nothing is reported. The
    // ranged leaf that declares no growth is never reported.
    assert!(reported(Size::new(80.0, 400.0)).is_empty());
    // A room with exactly the floors' height: reported, though no mistake.
    assert_eq!(reported(Size::new(80.0, 120.0)).len(), 1);
}

#[test]
fn a_ranged_leaf_in_a_holder_that_does_not_grow_is_reported_through_the_holder() {
    // The inner column does not grow, so it is as high as its content and
    // has nothing to share with the ranged leaf in it, whatever the room.
    let (part, _) = ranged(Size::new(80.0, 500.0));
    let inner = Child::column(
        vec![fixed(80.0, 20.0), part.grow(1.0).grow_height(1.0)],
        0.0,
    );
    let page = Child::column(vec![fixed(80.0, 20.0), inner], 0.0);
    let plan = page
        .query_at(Level::Preferred, &(), Size::new(300.0, 400.0))
        .unwrap();
    assert_eq!(
        page.boundaries_at_floor(Level::Preferred, &(), &plan),
        [AtFloor {
            path: vec![1, 1],
            width: true,
            height: true
        }]
    );
    // The same with the inner column growing on both axes: nothing.
    let (part, _) = ranged(Size::new(80.0, 500.0));
    let inner = Child::column(
        vec![fixed(80.0, 20.0), part.grow(1.0).grow_height(1.0)],
        0.0,
    )
    .grow(1.0)
    .grow_height(1.0);
    let page = Child::column(vec![fixed(80.0, 20.0), inner], 0.0);
    let plan = page
        .query_at(Level::Preferred, &(), Size::new(300.0, 400.0))
        .unwrap();
    assert!(
        page.boundaries_at_floor(Level::Preferred, &(), &plan)
            .is_empty()
    );
}

// The floor's question is given the width (`MinimumQuery`): unbounded when
// the ranged leaf is measured, the width it is given when it is planned.

/// The widths a floor was asked at, in the order it was asked.
type Widths = Rc<RefCell<Vec<f32>>>;

/// A ranged leaf round content of 80 × 500 whose floor is 168 high where it
/// is no wider than 312 and 100 high where it is wider, as a part that
/// folds onto more lines in less width, and the widths its floor is asked
/// at.
fn ranged_leaf_with_a_floor_by_width() -> (Part, Widths) {
    let widths: Widths = Rc::default();
    let record = widths.clone();
    let view = View {
        content: Size::new(80.0, 500.0),
        asked: None,
    };
    let part = Child::ranged_leaf(view, move |_, _, width| {
        record.borrow_mut().push(width);
        Size::new(80.0, if width <= 312.0 { 168.0 } else { 100.0 })
    });
    (part, widths)
}

/// The widths in `widths` that are a width given, not the unbounded width
/// of a measurement.
fn given(widths: &Widths) -> Vec<f32> {
    widths
        .borrow()
        .iter()
        .copied()
        .filter(|width| width.is_finite())
        .collect()
}

#[test]
fn a_floor_that_depends_on_the_width_is_the_floor_at_the_width_given() {
    // Measured, the ranged leaf is as wide as it likes: the floor of 100.
    let (part, _) = ranged_leaf_with_a_floor_by_width();
    assert_eq!(part.query(Level::Preferred, &()).minimum.height, 100.0);
    // A header of 50 above the ranged leaf, which takes the room's width and
    // what the header leaves of its height.
    let page = || {
        let (part, _) = ranged_leaf_with_a_floor_by_width();
        Child::column(
            vec![fixed(80.0, 50.0), part.grow(1.0).grow_height(1.0)],
            0.0,
        )
    };
    // 520 wide: its floor is 100, and 200 of height hold the two.
    let plan = page()
        .query_at(Level::Preferred, &(), Size::new(520.0, 200.0))
        .unwrap();
    let ranged = plan.children()[1].plan();
    assert_eq!(ranged.size(), Size::new(520.0, 150.0));
    assert_eq!(ranged.minimum_height(), 100.0);
    // 312 wide: its floor is 168, and the same 200 do not.
    assert_eq!(
        page().query_at(Level::Preferred, &(), Size::new(312.0, 200.0)),
        Err(AllocationError::NoFit {
            required: 218.0,
            available: 200.0
        })
    );
    // With no limit on the height it is at the floor its width gives it.
    let plan = page()
        .query_at(Level::Preferred, &(), Size::new(312.0, f32::INFINITY))
        .unwrap();
    assert_eq!(plan.children()[1].plan().size(), Size::new(312.0, 168.0));
}

#[test]
fn a_floor_is_asked_once_in_a_plan_at_the_width_the_ranged_leaf_is_given() {
    // Beside a box of 80 in a row of 400, the ranged leaf is given 320.
    let (part, widths) = ranged_leaf_with_a_floor_by_width();
    let row = Child::row(vec![part.grow(1.0), fixed(80.0, 20.0)], 0.0);
    row.query_at(Level::Preferred, &(), Size::new(400.0, 300.0))
        .unwrap();
    assert_eq!(given(&widths), [320.0]);
    // Given another height by its column, it is not asked again.
    let (part, widths) = ranged_leaf_with_a_floor_by_width();
    let column = Child::column(
        vec![fixed(80.0, 50.0), part.grow(1.0).grow_height(1.0)],
        0.0,
    );
    column
        .query_at(Level::Preferred, &(), Size::new(520.0, 400.0))
        .unwrap();
    assert_eq!(given(&widths), [520.0]);
    // One that grows in neither is as wide as its content, and is asked at
    // that width.
    let (part, widths) = ranged_leaf_with_a_floor_by_width();
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(520.0, 400.0))
        .unwrap();
    assert_eq!(given(&widths), [80.0]);
    assert_eq!(plan.minimum_height(), 168.0);
}

#[test]
fn a_floor_that_is_no_size_at_the_width_given_is_invalid_input() {
    let part = || -> Part {
        let view = View {
            content: Size::new(80.0, 500.0),
            asked: None,
        };
        Child::ranged_leaf(view, |_, _, width| {
            Size::new(80.0, if width <= 312.0 { f32::NAN } else { 100.0 })
        })
        .grow(1.0)
    };
    assert_eq!(
        part().query_at(Level::Preferred, &(), Size::new(312.0, 400.0)),
        Err(AllocationError::InvalidInput)
    );
    assert!(
        part()
            .query_at(Level::Preferred, &(), Size::new(520.0, 400.0))
            .is_ok()
    );
}

#[test]
fn a_ranged_leaf_at_the_floor_its_width_gives_it_is_reported_from_its_plan() {
    let page = |part: Part| Child::column(vec![fixed(80.0, 50.0), part], 0.0);
    // No limit on the height: the ranged leaf is at its 168, the floor at 312
    // wide, which is more than the floor it measures with.
    let (part, widths) = ranged_leaf_with_a_floor_by_width();
    let page_both = page(part.grow(1.0).grow_height(1.0));
    let plan = page_both
        .query_at(Level::Preferred, &(), Size::new(312.0, f32::INFINITY))
        .unwrap();
    widths.borrow_mut().clear();
    assert_eq!(
        page_both.boundaries_at_floor(Level::Preferred, &(), &plan),
        [AtFloor {
            path: vec![1],
            width: false,
            height: true
        }]
    );
    // The height's floor is read from the plan. The width the ranged leaf
    // starts from is the one it measures with: asked once, unbounded.
    assert_eq!(*widths.borrow(), [f32::INFINITY]);
    // One that grows in height only is asked nothing.
    let (part, widths) = ranged_leaf_with_a_floor_by_width();
    let page_height = page(part.grow_height(1.0));
    let plan = page_height
        .query_at(Level::Preferred, &(), Size::new(312.0, f32::INFINITY))
        .unwrap();
    widths.borrow_mut().clear();
    assert_eq!(
        page_height
            .boundaries_at_floor(Level::Preferred, &(), &plan)
            .len(),
        1
    );
    assert!(widths.borrow().is_empty());
}

// A replaced measurement is the measurement, and the leaf's view is not
// asked for it (`Child::with_measurement`). Nothing below declares a width
// after the replacement; a declaration that gives the leaf another width
// to prefer would ask the view its height there (`Child::query`), which
// `tests/leaf_height.rs` holds for a leaf.

#[test]
fn a_ranged_leaf_whose_measurement_was_replaced_is_no_boundary_and_starts_from_the_replacement() {
    // Content of 500 × 2000, a floor of 80 × 40, a measurement replaced by
    // 200 × 90, growing in width, in a room of 800 × 500.
    let replaced = |part: Part| {
        part.with_measurement(|_, _| Measured {
            preferred: Size::new(200.0, 90.0),
            minimum: Size::new(200.0, 90.0),
        })
    };
    let (part, asked) = ranged(Size::new(500.0, 2000.0));
    let part = replaced(part).grow(1.0);
    assert_eq!(part.boundary(), Boundary::default());
    let measured = part.query(Level::Preferred, &());
    assert_eq!(measured.preferred, Size::new(200.0, 90.0));
    assert!(asked.borrow().is_empty());
    // It takes the width, and its replacement's 90 of height: its content
    // is not asked the 2000 it needs, only laid out in what it is offered.
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(800.0, 500.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(800.0, 90.0));
    assert_eq!(
        questions(&asked),
        [Offer::OfferedHeight(Size::new(800.0, 90.0))]
    );

    // Growing in height too, it takes the room, starting from its
    // replacement: beside a box 100 high in a column 500 high with no gap,
    // it has 400. Nothing is asked of its content but to lay out in what
    // it is offered: first its replacement's 90, when the column plans its
    // children before sharing its spare height, then its share.
    let (part, asked) = ranged(Size::new(500.0, 2000.0));
    let part = replaced(part).grow(1.0).grow_height(1.0);
    assert_eq!(part.boundary(), Boundary::default());
    let column: Part = Child::column(vec![fixed(100.0, 100.0), part], 0.0);
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(800.0, 500.0))
        .unwrap();
    assert_eq!(plan.children()[1].plan().size(), Size::new(800.0, 400.0));
    assert_eq!(
        questions(&asked),
        [
            Offer::OfferedHeight(Size::new(800.0, 90.0)),
            Offer::OfferedHeight(Size::new(800.0, 400.0))
        ]
    );

    // The same ranged leaf without the replacement is a boundary and is 500
    // high here: its content's height, up to the room.
    let (part, _) = ranged(Size::new(500.0, 2000.0));
    let plan = part
        .grow(1.0)
        .query_at(Level::Preferred, &(), Size::new(800.0, 500.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(800.0, 500.0));
}

#[test]
fn growing_in_width_only_its_view_is_as_high_as_its_content_within_what_it_is_offered() {
    // Content 100 high in a room of 200: box and view 100 high.
    let (part, _) = ranged(Size::new(500.0, 100.0));
    let plan = part
        .grow(1.0)
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(800.0, 100.0));
    assert_eq!(plan.leaf_sizes(), Some(sizes(100.0, 100.0)));
    // Content 20 high, below the floor of 40: the box is the floor, and
    // the view may be from the 20 its content said it needs (a view that
    // shrinks) to the box's 40 (a view that fills its height).
    let (part, _) = ranged(Size::new(500.0, 20.0));
    let plan = part
        .grow(1.0)
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(800.0, 40.0));
    assert_eq!(plan.leaf_sizes(), Some(sizes(20.0, 40.0)));
    // Content taller than the room: the box is the room's 200.
    let (part, _) = ranged(Size::new(500.0, 500.0));
    let plan = part
        .grow(1.0)
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    // The view was asked in unbounded height, not in this box: any height
    // up to it.
    assert_eq!(plan.leaf_sizes(), Some(sizes(0.0, 200.0)));
    // Content exactly as tall as the room: asked, and held to it.
    let (part, _) = ranged(Size::new(500.0, 200.0));
    let plan = part
        .grow(1.0)
        .query_at(Level::Preferred, &(), Size::new(800.0, 200.0))
        .unwrap();
    assert_eq!(plan.leaf_sizes(), Some(sizes(200.0, 200.0)));
}

// What the view may be when it is shown (`Plan::leaf_sizes`), decided
// where planning decides how the leaf is asked.

/// Any width up to 800, and a height from `least` to `most`.
fn sizes(least: f32, most: f32) -> LeafSizes {
    LeafSizes {
        least: Size::new(0.0, least),
        most: Size::new(800.0, most),
    }
}

#[test]
fn a_view_that_was_not_asked_its_height_may_be_any_height_up_to_its_box() {
    let room = Size::new(800.0, 300.0);
    let content = Size::new(500.0, 60.0);
    // Growing on both axes: asked nothing.
    let (part, _) = ranged(content);
    let plan = part
        .grow(1.0)
        .grow_height(1.0)
        .query_at(Level::Preferred, &(), room)
        .unwrap();
    assert_eq!(plan.leaf_sizes(), Some(sizes(0.0, 300.0)));

    // Growing in width only, and given growth in height by the frame round
    // it: offered the room's height. Its content was asked the height it
    // needs at its width, across, and nothing about the box.
    let (part, asked) = ranged(content);
    let frame: Part =
        Child::frame(part.grow(1.0), Padding::default(), (), Edge::NotSeen).grow_height(1.0);
    let plan = frame.query_at(Level::Preferred, &(), room).unwrap();
    let leaf = plan.children()[0].plan();
    // (The frame gives its content the width it prefers, its floor's 80.)
    assert_eq!(leaf.size(), Size::new(80.0, 300.0));
    assert_eq!(
        leaf.leaf_sizes(),
        Some(LeafSizes {
            least: Size::new(0.0, 0.0),
            most: Size::new(80.0, 300.0)
        })
    );
    assert_eq!(questions(&asked), [needed_at(80.0)]);

    // The same through forms, whose node is the leaf's.
    let (part, asked) = ranged(content);
    let family: Part = Child::forms((Level::Preferred, part.grow(1.0)), vec![]).grow_height(1.0);
    let plan = family.query_at(Level::Preferred, &(), room).unwrap();
    // (The family does not grow in width, so it has its form's floor, 80.)
    assert_eq!(plan.size(), Size::new(80.0, 300.0));
    assert_eq!(
        plan.leaf_sizes(),
        Some(LeafSizes {
            least: Size::new(0.0, 0.0),
            most: Size::new(80.0, 300.0)
        })
    );
    assert_eq!(questions(&asked), [needed_at(80.0)]);

    // Growing in height only: its width was asked in unbounded room, not
    // in its box, so any width up to the box's 500.
    let (part, _) = ranged(content);
    let plan = part
        .grow_height(1.0)
        .query_at(Level::Preferred, &(), room)
        .unwrap();
    assert_eq!(
        plan.leaf_sizes(),
        Some(LeafSizes {
            least: Size::new(0.0, 0.0),
            most: Size::new(500.0, 300.0)
        })
    );

    // Not growing at all: asked in its room, and held to its answer.
    let (part, _) = ranged(content);
    let plan = part.query_at(Level::Preferred, &(), room).unwrap();
    assert_eq!(
        plan.leaf_sizes(),
        Some(LeafSizes::exactly(Size::new(500.0, 60.0)))
    );
}
