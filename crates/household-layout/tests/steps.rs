// SPDX-License-Identifier: GPL-3.0-only

//! A part is planned across, then along: its width decides everything it
//! can, and a holder that then gives the part another height plans nothing
//! of it again that the width decided. So a leaf whose height is a floor is
//! asked its size once in a plan, whatever shares height above it, and an
//! own root chooses its stage once.
//!
//! The host here records every question put to a leaf. Measuring asks in
//! unbounded width; the tests count the questions asked in a width, which
//! are planning's.

use household_layout::{
    AllocationError, Child, Edge, Host, Level, Offer, OwnStage, Padding, Plan, Size, Stage,
    choose_shown,
};
use std::cell::RefCell;
use std::rc::Rc;

/// The questions put to one leaf, in the order they were put.
type Asked = Rc<RefCell<Vec<Offer>>>;

/// A leaf of the test host: how it answers, and the questions it was asked.
#[derive(Clone)]
struct View {
    answers: Answers,
    asked: Asked,
}

#[derive(Clone, Copy)]
enum Answers {
    /// This size, no wider than the room.
    Box(Size),
    /// As `Box`, and laid out in a height it takes no more than that.
    Scrolling(Size),
    /// As `Scrolling`, but no size at all where it is offered more height
    /// than `above`.
    Unsound { size: Size, above: f32 },
    /// 10 by 10 in unbounded room, and no size at all in a width: a leaf
    /// that measures but cannot be planned.
    Broken,
}

struct Views;

impl Host for Views {
    type Leaf = View;
    type Context = ();
    type Note = ();
    type Chrome = ();

    fn size(leaf: &View, _: Level, _: &(), offer: Offer) -> Size {
        leaf.asked.borrow_mut().push(offer);
        match (leaf.answers, offer) {
            (Answers::Box(size), Offer::NeededHeight(room) | Offer::OfferedHeight(room))
            | (Answers::Scrolling(size), Offer::NeededHeight(room)) => {
                Size::new(size.width.min(room.width), size.height)
            }
            (Answers::Scrolling(size), Offer::OfferedHeight(room)) => {
                Size::new(size.width.min(room.width), size.height.min(room.height))
            }
            (Answers::Unsound { size, .. }, Offer::NeededHeight(room)) => {
                Size::new(size.width.min(room.width), size.height)
            }
            (Answers::Unsound { size, above }, Offer::OfferedHeight(room)) => {
                if room.height > above {
                    Size::new(f32::NAN, f32::NAN)
                } else {
                    Size::new(size.width.min(room.width), size.height.min(room.height))
                }
            }
            (Answers::Broken, Offer::NeededHeight(room) | Offer::OfferedHeight(room)) => {
                if room.width.is_finite() {
                    Size::new(f32::NAN, f32::NAN)
                } else {
                    Size::new(10.0, 10.0)
                }
            }
        }
    }
}

type Part = Child<'static, Views>;

/// A leaf that answers as `answers`, and the record of what it is asked.
fn leaf(answers: Answers) -> (Part, Asked) {
    let asked = Asked::default();
    let view = View {
        answers,
        asked: asked.clone(),
    };
    (Child::leaf(view), asked)
}

/// A leaf that takes a range of heights down to `floor`, whose view answers
/// as `answers`, and the record of what it is asked.
fn ranged(answers: Answers, floor: Size) -> (Part, Asked) {
    let asked = Asked::default();
    let view = View {
        answers,
        asked: asked.clone(),
    };
    (Child::ranged_leaf(view, move |_, _, _| floor), asked)
}

/// A box of `width` by `height`.
fn boxed(width: f32, height: f32) -> (Part, Asked) {
    leaf(Answers::Box(Size::new(width, height)))
}

/// The questions `asked` holds that were put in a width: planning's.
fn planning(asked: &Asked) -> Vec<Offer> {
    asked
        .borrow()
        .iter()
        .copied()
        .filter(|offer| {
            let (Offer::NeededHeight(room) | Offer::OfferedHeight(room)) = offer;
            room.width.is_finite()
        })
        .collect()
}

const ROOM: Size = Size::new(200.0, 300.0);
const ROOM_WIDE: Size = Size::new(400.0, 300.0);

fn needed(width: f32) -> Offer {
    Offer::NeededHeight(Size::new(width, f32::INFINITY))
}

fn offered(width: f32, height: f32) -> Offer {
    Offer::OfferedHeight(Size::new(width, height))
}

#[test]
fn a_leaf_given_more_height_by_its_column_is_asked_once() {
    let (grows, asked_grows) = boxed(120.0, 20.0);
    let (keeps, asked_keeps) = boxed(120.0, 20.0);
    let column = Child::column(vec![grows.grow_height(1.0), keeps], 0.0);
    let plan = column.query_at(Level::Preferred, &(), ROOM).unwrap();
    // The first takes the height to spare; its box grew, its view did not.
    assert_eq!(plan.children()[0].plan().size(), Size::new(120.0, 280.0));
    assert_eq!(plan.children()[1].position().y, 280.0);
    assert_eq!(planning(&asked_grows), [needed(120.0)]);
    assert_eq!(planning(&asked_keeps), [needed(120.0)]);
}

#[test]
fn a_row_given_another_height_by_its_column_asks_its_leaves_once() {
    let (label, asked_label) = boxed(80.0, 20.0);
    let (control, asked_control) = boxed(60.0, 30.0);
    let row = Child::row(vec![label, control], 0.0).grow_height(1.0);
    let column = Child::column(vec![row], 0.0);
    let plan = column.query_at(Level::Preferred, &(), ROOM).unwrap();
    // The row's box has the room's height. Its leaves stay on the row's
    // own line, which is as high as the taller of them: the shorter is
    // centred on those 30.
    let row = plan.children()[0].plan();
    assert_eq!(row.size().height, 300.0);
    assert_eq!(row.children()[0].position().y, 5.0);
    assert_eq!(row.children()[1].position().y, 0.0);
    assert_eq!(planning(&asked_label), [needed(80.0)]);
    assert_eq!(planning(&asked_control), [needed(60.0)]);
}

#[test]
fn a_frame_given_another_height_by_its_column_asks_its_content_once() {
    let (content, asked) = boxed(80.0, 20.0);
    let padding = Padding {
        top: 4.0,
        right: 6.0,
        bottom: 4.0,
        left: 6.0,
    };
    let frame = Child::frame(content, padding, (), Edge::NotSeen).grow_height(1.0);
    let column = Child::column(vec![frame], 0.0);
    let plan = column.query_at(Level::Preferred, &(), ROOM).unwrap();
    // The frame has the room's height and its content what the padding
    // leaves of it.
    let frame = plan.children()[0].plan();
    assert_eq!(frame.size(), Size::new(92.0, 300.0));
    assert_eq!(frame.children()[0].plan().size(), Size::new(80.0, 292.0));
    assert_eq!(planning(&asked), [needed(80.0)]);
}

// A part that grows in height is as high as the height it is given
// (`Child::plan_along`). The two that pass their growth on have no height
// of their own to raise: a frame is as high as its content and its padding
// and nothing else, and a family of forms is its form. So where what the
// growth reaches does not take the height, which is a part with a fixed
// height, the frame and the family are as high as that part makes them,
// and the height they were given and did not take is left to their holder.
#[test]
fn a_frame_and_a_family_are_as_high_as_what_their_growth_reaches() {
    let padding = Padding {
        top: 4.0,
        right: 6.0,
        bottom: 4.0,
        left: 6.0,
    };
    let fixed = || boxed(80.0, 20.0).0.fixed_dimensions(None, Some(30.0));
    let framed = || Child::frame(fixed(), padding, (), Edge::NotSeen);
    let size_in_the_room = |part: Part| {
        let plan = part.query_at(Level::Preferred, &(), ROOM).unwrap();
        (plan.size(), plan.minimum_height())
    };
    // A fixed part that grows in height is its fixed height, as it was.
    assert_eq!(
        size_in_the_room(fixed().grow_height(1.0)),
        (Size::new(80.0, 30.0), 30.0)
    );
    // A frame round it, and a frame round that frame.
    assert_eq!(
        size_in_the_room(framed().grow_height(1.0)),
        (Size::new(92.0, 38.0), 38.0)
    );
    assert_eq!(
        size_in_the_room(Child::frame(framed(), padding, (), Edge::NotSeen).grow_height(1.0)),
        (Size::new(104.0, 46.0), 46.0)
    );
    // A family whose form it is, and a family whose form is the frame: the
    // family's plan is its form's.
    let family = |form: Part| Child::forms((Level::Preferred, form), vec![]).grow_height(1.0);
    assert_eq!(
        size_in_the_room(family(fixed())),
        (Size::new(80.0, 30.0), 30.0)
    );
    assert_eq!(
        size_in_the_room(family(framed())),
        (Size::new(92.0, 38.0), 38.0)
    );
    // In a column the frame is given the height the column has spare and
    // takes none of it: the next part stands right below it, and the
    // column is as high as its parts.
    let column: Part = Child::column(vec![framed().grow_height(1.0), boxed(80.0, 20.0).0], 0.0);
    let plan = column.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan.children()[0].plan().size(), Size::new(92.0, 38.0));
    assert_eq!(plan.children()[1].position().y, 38.0);
    assert_eq!(plan.size().height, 58.0);
    // In a row it stands in the middle of the row's height, as any part
    // lower than its row.
    let row: Part = Child::row(vec![framed().grow_height(1.0), boxed(80.0, 60.0).0], 0.0);
    let plan = row.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan.children()[0].plan().size(), Size::new(92.0, 38.0));
    assert_eq!(plan.children()[0].position().y, 11.0);
    // Content that takes the height: the frame is the room's height
    // because its content is (the test above this one).
}

#[test]
fn an_own_root_given_more_height_chooses_its_stage_once() {
    // The first stage measures, and has no size in any width: it is tried,
    // and gives way to the second.
    let (broken, tried) = leaf(Answers::Broken);
    let (shown, asked) = boxed(120.0, 20.0);
    let own = Child::own_root(vec![OwnStage::given(broken)], OwnStage::given(shown));
    // It grows in width as well: measured, it prefers its first stage's 10.
    let column = Child::column(vec![own.grow(1.0).grow_height(1.0)], 0.0);
    let plan = column.query_at(Level::Preferred, &(), ROOM).unwrap();
    let own = plan.children()[0].plan();
    assert_eq!(own.size(), Size::new(200.0, 300.0));
    assert_eq!(own.children()[0].index(), 1);
    // One try of the first stage, and one question to the stage chosen.
    assert_eq!(planning(&tried).len(), 1);
    assert_eq!(planning(&asked), [needed(120.0)]);
}

#[test]
fn an_own_root_under_two_holders_that_share_height_chooses_its_stage_once() {
    let (broken, tried) = leaf(Answers::Broken);
    let (shown, asked) = boxed(120.0, 20.0);
    let own = Child::own_root(vec![OwnStage::given(broken)], OwnStage::given(shown));
    let inner = Child::column(vec![own.grow(1.0).grow_height(1.0)], 0.0).grow_height(1.0);
    let (beside, _) = boxed(40.0, 20.0);
    let row = Child::row(vec![inner.grow(1.0), beside], 0.0)
        .grow(1.0)
        .grow_height(1.0);
    let outer = Child::column(vec![row], 0.0);
    let plan = outer.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan.size().height, 300.0);
    assert_eq!(planning(&tried).len(), 1);
    assert_eq!(planning(&asked).len(), 1);
}

#[test]
fn a_scroller_that_grows_in_width_is_asked_the_height_it_needs_once() {
    let asked = Asked::default();
    let view = View {
        answers: Answers::Scrolling(Size::new(400.0, 900.0)),
        asked: asked.clone(),
    };
    let scroller = Child::ranged_leaf(view, |_, _, _| Size::new(80.0, 40.0)).grow(1.0);
    let (below, _) = boxed(100.0, 50.0);
    // The column is short of height: the scroller is given what the box
    // below leaves, and is not asked again for that.
    let column = Child::column(vec![scroller, below], 0.0);
    let plan = column.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan.children()[0].plan().size(), Size::new(200.0, 250.0));
    assert_eq!(planning(&asked), [needed(200.0)]);
}

/// Each placement of `plan`: where it is and its size.
fn placed(plan: &Plan) -> Vec<[f32; 4]> {
    plan.children()
        .iter()
        .map(|placed| {
            let (at, size) = (placed.position(), placed.plan().size());
            [at.x, at.y, size.width, size.height]
        })
        .collect()
}

// The second step by its numbers: a row and a frame, each holding a leaf
// that takes a range of heights, planned in a height below, equal to and
// above the height the part takes with no room to limit it. The leaf's
// content is 60 by 400 and its floor is 30. Each plan is written out as
// its boxes; no two plannings are compared here (a plan in a height is
// compared with the plan in none over random trees in `tests/sums.rs`,
// `a_finite_height_changes_no_width_and_no_place_across`).
#[test]
fn a_row_and_a_frame_round_a_ranged_leaf_have_these_boxes_in_each_height() {
    let scroller = |grows: f32| {
        let (part, _) = ranged(
            Answers::Scrolling(Size::new(60.0, 400.0)),
            Size::new(60.0, 30.0),
        );
        part.grow_height(grows)
    };
    let plan = |part: &Part, height: f32| {
        part.query_at_blaming(Level::Preferred, &(), Size::new(200.0, height))
            .map(|plan| (plan.size(), plan.minimum_height(), placed(&plan)))
            .map_err(|failure| (failure.error(), failure.path().to_vec()))
    };
    let short = |required: f32, available: f32, step: usize| {
        Err((
            AllocationError::NoFit {
                required,
                available,
            },
            vec![step],
        ))
    };

    // A row of a label 80 by 20 and the leaf, 4 apart. The leaf takes its
    // content's 400 where nothing limits it, so that is the row's height;
    // the label is centred on the row's height, and the row's floor is its
    // highest floor, the leaf's.
    let row = |grows: f32| {
        let (label, _) = boxed(80.0, 20.0);
        Child::row(vec![label, scroller(grows)], 4.0)
    };
    let in_a_row = |label_y: f32, leaf: f32| {
        Ok((
            Size::new(144.0, leaf),
            30.0,
            vec![[0.0, label_y, 80.0, 20.0], [84.0, 0.0, 60.0, leaf]],
        ))
    };
    assert_eq!(plan(&row(0.0), 300.0), in_a_row(140.0, 300.0));
    assert_eq!(plan(&row(0.0), 400.0), in_a_row(190.0, 400.0));
    assert_eq!(plan(&row(0.0), 500.0), in_a_row(190.0, 400.0));
    assert_eq!(plan(&row(0.0), f32::INFINITY), in_a_row(190.0, 400.0));
    // The leaf grows in height: it starts from its floor of 30, which is
    // then what the row takes, and has the room where there is one.
    assert_eq!(plan(&row(1.0), 20.0), short(30.0, 20.0, 1));
    assert_eq!(plan(&row(1.0), 30.0), in_a_row(5.0, 30.0));
    assert_eq!(plan(&row(1.0), 300.0), in_a_row(140.0, 300.0));
    assert_eq!(plan(&row(1.0), f32::INFINITY), in_a_row(5.0, 30.0));

    // A frame with a padding of 5 round the leaf: the leaf has what the
    // padding leaves of the height, and the frame is the leaf's height and
    // the padding.
    let frame = |grows: f32| {
        let padding = Padding {
            top: 5.0,
            right: 5.0,
            bottom: 5.0,
            left: 5.0,
        };
        Child::frame(scroller(grows), padding, (), Edge::NotSeen)
    };
    let in_a_frame = |leaf: f32| {
        Ok((
            Size::new(70.0, leaf + 10.0),
            40.0,
            vec![[5.0, 5.0, 60.0, leaf]],
        ))
    };
    assert_eq!(plan(&frame(0.0), 300.0), in_a_frame(290.0));
    assert_eq!(plan(&frame(0.0), 410.0), in_a_frame(400.0));
    assert_eq!(plan(&frame(0.0), 500.0), in_a_frame(400.0));
    assert_eq!(plan(&frame(0.0), f32::INFINITY), in_a_frame(400.0));
    assert_eq!(plan(&frame(1.0), 30.0), short(30.0, 20.0, 0));
    assert_eq!(plan(&frame(1.0), 40.0), in_a_frame(30.0));
    assert_eq!(plan(&frame(1.0), 300.0), in_a_frame(290.0));
    assert_eq!(plan(&frame(1.0), f32::INFINITY), in_a_frame(30.0));
}

#[test]
fn a_leaf_that_takes_a_range_of_heights_is_asked_again_only_at_another_height() {
    let scroller = || {
        ranged(
            Answers::Scrolling(Size::new(60.0, 100.0)),
            Size::new(60.0, 30.0),
        )
    };
    // Across, it is asked its size at the height it would take with no room
    // to limit it. The room is taller than that: it is not asked again.
    let (part, asked) = scroller();
    let plan = part.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan.size(), Size::new(60.0, 100.0));
    assert_eq!(planning(&asked), [offered(60.0, 100.0)]);
    // A room lower than that: asked once more, at the height it gets.
    let (part, asked) = scroller();
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(200.0, 50.0))
        .unwrap();
    assert_eq!(plan.size(), Size::new(60.0, 50.0));
    assert_eq!(
        planning(&asked),
        [offered(60.0, 100.0), offered(60.0, 50.0)]
    );
}

#[test]
fn a_leaf_that_takes_a_range_of_heights_does_not_fit_a_room_below_its_floor() {
    let scroller = || {
        ranged(
            Answers::Scrolling(Size::new(60.0, 100.0)),
            Size::new(60.0, 30.0),
        )
    };
    let short = Err(AllocationError::NoFit {
        required: 30.0,
        available: 20.0,
    });
    // It is offered no less than its floor, and that is more than the room.
    let (part, _) = scroller();
    assert_eq!(
        part.query_at(Level::Preferred, &(), Size::new(200.0, 20.0)),
        short
    );
    // Given all the room, the same.
    let (part, _) = scroller();
    assert_eq!(
        part.grow_height(1.0)
            .query_at(Level::Preferred, &(), Size::new(200.0, 20.0)),
        short
    );
}

#[test]
fn a_wrap_short_of_height_asks_its_leaves_once() {
    let (label, asked_label) = boxed(100.0, 20.0);
    let (scroller, asked_scroller) = ranged(
        Answers::Scrolling(Size::new(100.0, 400.0)),
        Size::new(100.0, 30.0),
    );
    let (beside, asked_beside) = boxed(100.0, 40.0);
    let wrap = Child::wrap(vec![Child::column(vec![label, scroller], 0.0), beside], 0.0);
    // One row, 420 high with no room to limit it, in a room of 300: the
    // column is planned along the row's 300, in the width it has, and its
    // scroller takes what the label leaves.
    let plan = wrap.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan.size().height, 300.0);
    let column = plan.children()[0].plan();
    assert_eq!(column.size(), Size::new(100.0, 300.0));
    assert_eq!(column.children()[1].plan().size(), Size::new(100.0, 280.0));
    assert_eq!(planning(&asked_label), [needed(100.0)]);
    assert_eq!(planning(&asked_beside), [needed(100.0)]);
    assert_eq!(
        planning(&asked_scroller),
        [offered(100.0, 400.0), offered(100.0, 280.0)]
    );
}

#[test]
fn a_stage_that_fails_in_the_height_its_own_root_grows_into_fails_the_own_root() {
    // The view is sound up to 100 of height. Across, it is offered the 60
    // it would take; the own root then grows into the column's 300, its
    // stage's frame passes the growth on, and the view is offered 300.
    let (scroller, _) = ranged(
        Answers::Unsound {
            size: Size::new(80.0, 60.0),
            above: 100.0,
        },
        Size::new(80.0, 10.0),
    );
    let stage = Child::frame(scroller, Padding::default(), (), Edge::NotSeen).grow_height(1.0);
    let own = Child::own_root(vec![], OwnStage::given(stage));
    let column = Child::column(vec![own.grow_height(1.0)], 0.0);
    let failure = column
        .query_at_blaming(Level::Preferred, &(), ROOM)
        .unwrap_err();
    assert_eq!(failure.error(), AllocationError::InvalidInput);
    // The column's child, the own root's stage, the frame's content.
    assert_eq!(failure.path(), [0, 0, 0]);
    // With no room to grow into, the stage is as it was planned across.
    let plan = column
        .query_at(Level::Preferred, &(), Size::new(200.0, f32::INFINITY))
        .unwrap();
    assert_eq!(plan.size().height, 60.0);
}

#[test]
fn a_part_with_a_fixed_height_is_asked_nothing_for_a_room_that_holds_it() {
    let (content, asked) = boxed(80.0, 20.0);
    let part = content.fixed_dimensions(None, Some(50.0));
    let unbounded = part
        .query_at(Level::Preferred, &(), Size::new(200.0, f32::INFINITY))
        .unwrap();
    let across = asked.borrow().len();
    asked.borrow_mut().clear();
    // The room holds the 50: the same plan, and nothing asked that the
    // plan in unbounded height did not ask, measuring included.
    let plan = part.query_at(Level::Preferred, &(), ROOM).unwrap();
    assert_eq!(plan, unbounded);
    assert_eq!(plan.size().height, 50.0);
    assert_eq!(asked.borrow().len(), across);
    // A room that does not hold it fails with the fixed height.
    assert_eq!(
        part.query_at(Level::Preferred, &(), Size::new(200.0, 40.0)),
        Err(AllocationError::NoFit {
            required: 50.0,
            available: 40.0
        })
    );
}

#[test]
fn a_hidden_part_takes_no_part_in_any_height() {
    // A hidden part's plan holds nothing, whatever the part is made of, so
    // the second step has nothing of it to plan: a frame or an own root
    // that is hidden plans as hidden in a room with a height, as it does
    // with none, and no view in it is asked anything.
    let hidden = |part: Part| part.hidden_when(|_| true);
    let (content, in_frame) = boxed(80.0, 20.0);
    let (stage, in_own_root) = boxed(80.0, 20.0);
    let (grows, growing) = ranged(Answers::Box(Size::new(80.0, 20.0)), Size::new(10.0, 10.0));
    let parts = [
        hidden(Child::frame(content, Padding::default(), (), Edge::NotSeen)),
        hidden(Child::own_root(vec![], OwnStage::given(stage))),
        hidden(grows.grow_height(1.0)),
    ];
    for part in parts {
        let plan = part.query_at(Level::Preferred, &(), ROOM).unwrap();
        assert!(plan.is_hidden());
        assert_eq!(plan.size(), Size::ZERO);
        assert_eq!(
            Ok(plan),
            part.query_at(Level::Preferred, &(), Size::new(200.0, f32::INFINITY))
        );
    }
    for asked in [in_frame, in_own_root, growing] {
        assert!(asked.borrow().is_empty());
    }
}

#[test]
fn a_part_planned_in_a_width_has_its_room_checked() {
    // `plan_width` is given a room by a caller outside the engine, as
    // `query_at` is, and a room that is no size is invalid input: without
    // the check a height that is not a number would be compared with what
    // the part needs and come back as a failure of fit.
    let (part, _) = boxed(80.0, 20.0);
    for (width, height) in [
        (200.0, f32::NAN),
        (200.0, -1.0),
        (f32::NAN, 300.0),
        (-1.0, 300.0),
    ] {
        assert_eq!(
            part.plan_width(Level::Preferred, &(), width, height),
            Err(AllocationError::InvalidInput),
            "{width} by {height}"
        );
    }
    assert!(part.plan_width(Level::Preferred, &(), 200.0, 300.0).is_ok());
}

#[test]
fn a_wrap_short_of_height_keeps_the_widths_its_rows_were_planned_in() {
    let (label, _) = boxed(100.0, 20.0);
    let (scroller, _) = ranged(
        Answers::Scrolling(Size::new(60.0, 400.0)),
        Size::new(60.0, 30.0),
    );
    // A part allocated more width than its plan comes out at: it prefers
    // 120 and its content is 40 wide, so the row's plan is 80 narrower
    // than the 280 the row was allocated.
    let (narrow, _) = boxed(40.0, 20.0);
    let roomy = Child::column(vec![narrow], 0.0).preferred_width(120.0);
    let row = Child::row(vec![label.minimum_width(|_, _| 40.0), scroller, roomy], 0.0);
    let wrap = Child::wrap(vec![row], 0.0);
    // The row is 400 high with no room to limit it, and the room has 300.
    // The row is planned along the 300 in the widths it has: nothing is
    // shared again, so the label keeps its 100.
    let plan = wrap.query_at(Level::Preferred, &(), ROOM_WIDE).unwrap();
    let row = plan.children()[0].plan();
    assert_eq!(row.size(), Size::new(200.0, 300.0));
    assert_eq!(row.children()[0].plan().size(), Size::new(100.0, 20.0));
    assert_eq!(row.children()[1].plan().size(), Size::new(60.0, 300.0));
    assert_eq!(row.children()[2].position().x, 160.0);
}

// What a list's last stage costs (`choose_shown`): one that fits is planned
// once, as any stage is. One too high for the room has its first step
// taken a second time, for the plan its second step is given the floor of
// height of; one too wide for the room is refused before any leaf is asked
// in a width, and planned once in its least width; one that is both takes
// its first step twice in its least width.
#[test]
fn a_last_stage_that_does_not_fit_takes_its_first_step_once_more() {
    let asked_in = |room: Size| {
        let (label, asked) = boxed(100.0, 60.0);
        let column = Child::column(vec![label.minimum_width(|_, _| 100.0)], 0.0);
        let chosen = choose_shown(&[], &Stage::new(Level::Preferred, column), &(), room).unwrap();
        (chosen.planned_in, planning(&asked).len())
    };
    assert_eq!(
        asked_in(Size::new(200.0, 80.0)),
        (Size::new(200.0, 80.0), 1)
    );
    assert_eq!(
        asked_in(Size::new(200.0, 40.0)),
        (Size::new(200.0, 60.0), 2)
    );
    assert_eq!(asked_in(Size::new(80.0, 80.0)), (Size::new(100.0, 80.0), 1));
    assert_eq!(asked_in(Size::new(80.0, 40.0)), (Size::new(100.0, 60.0), 2));
}
