// SPDX-License-Identifier: GPL-3.0-only

//! A scroller (`Child::scroller`): one part shown in a box that may be
//! shorter than the part along the way it scrolls. Across that way it is
//! as its content; along it, its length comes from its two ends and the
//! room, and its content is planned once, as a root, whatever length the
//! box is then given.
//!
//! "Down" scrolls in height and "sideways" in width. The host here names
//! its parts, so a test can say which part a failure is about, and records
//! every question put to a leaf that asks for a record, so a test can say
//! how often the content was planned.

use household_layout::{
    AllocationError, AtFloor, Boundary, Child, Edge, Host, Level, Measured, Offer, OwnStage,
    Padding, Plan, Point, Problem, Ranges, Size, Structure, Way, validate_measurement,
};
use std::cell::RefCell;
use std::rc::Rc;

/// The questions put to one leaf, in the order they were put.
type Asked = Rc<RefCell<Vec<Offer>>>;

/// What a leaf of the test host answers.
#[derive(Clone, Copy)]
enum Kind {
    /// Always this size, whatever it is offered.
    Fixed { width: f32, height: f32 },
    /// Text `natural` wide on one line of `line`: in less width it folds
    /// onto as many lines as it needs.
    Text { natural: f32, line: f32 },
    /// A view that scrolls: this wide, and as high as its content up to
    /// the height it is offered.
    Scrolling { width: f32, height: f32 },
}

#[derive(Clone)]
struct View {
    kind: Kind,
    asked: Option<Asked>,
}

struct Views;

impl Host for Views {
    type Leaf = View;
    type Context = ();
    type Note = &'static str;
    type Chrome = ();

    fn size(leaf: &View, _: Level, _: &(), offer: Offer) -> Size {
        if let Some(asked) = &leaf.asked {
            asked.borrow_mut().push(offer);
        }
        let (room, offered) = match offer {
            Offer::NeededHeight(room) => (room, false),
            Offer::OfferedHeight(room) => (room, true),
        };
        match leaf.kind {
            Kind::Fixed { width, height } => Size::new(width, height),
            Kind::Text { natural, line } => {
                let width = natural.min(room.width);
                Size::new(width, line * (natural / width).ceil())
            }
            Kind::Scrolling { width, height } => Size::new(
                width,
                if offered {
                    height.min(room.height)
                } else {
                    height
                },
            ),
        }
    }
}

type Part = Child<'static, Views>;

fn leaf(kind: Kind) -> Part {
    Child::leaf(View { kind, asked: None })
}

/// A box of one size.
fn fixed(width: f32, height: f32) -> Part {
    leaf(Kind::Fixed { width, height })
}

/// A box of one size, and the record of what it is asked.
fn recorded(width: f32, height: f32) -> (Part, Asked) {
    let asked: Asked = Rc::default();
    let view = View {
        kind: Kind::Fixed { width, height },
        asked: Some(asked.clone()),
    };
    (Child::leaf(view), asked)
}

/// Text 300 wide on one line of 20, which can be as narrow as 100.
fn text() -> Part {
    leaf(Kind::Text {
        natural: 300.0,
        line: 20.0,
    })
    .minimum_width(|_, _| 100.0)
}

/// A leaf that takes a range of heights: 80 wide, 60 high, down to 10.
fn viewport() -> Part {
    Child::ranged_leaf(
        View {
            kind: Kind::Scrolling {
                width: 80.0,
                height: 60.0,
            },
            asked: None,
        },
        |_, _, _| Size::new(80.0, 10.0),
    )
}

fn named(name: &'static str, mut part: Part) -> Part {
    *part.note_mut() = name;
    part
}

/// A scroller round `content` that is at least `from` long along `way`.
fn scroller(content: Part, way: Way, from: f32) -> Part {
    Child::scroller(content, way, Ranges::from(move |_, _, _| from))
}

/// A scroller round `content` whose length along `way` is between `from`
/// and `up_to`.
fn between(content: Part, way: Way, from: f32, up_to: f32) -> Part {
    Child::scroller(
        content,
        way,
        Ranges::from(move |_, _, _| from).up_to(move |_, _, _| up_to),
    )
}

/// A scroller down, at least 100 high.
fn down(content: Part) -> Part {
    scroller(content, Way::Down, 100.0)
}

/// A strip, at least 100 wide.
fn strip(content: Part) -> Part {
    scroller(content, Way::Sideways, 100.0)
}

fn measured(part: &Part) -> Measured {
    part.query(Level::Preferred, &())
}

fn sizes(preferred: (f32, f32), minimum: (f32, f32)) -> Measured {
    Measured {
        preferred: Size::new(preferred.0, preferred.1),
        minimum: Size::new(minimum.0, minimum.1),
    }
}

fn planned(part: &Part, width: f32, height: f32) -> Plan {
    part.query_at(Level::Preferred, &(), Size::new(width, height))
        .unwrap()
}

/// A scroller's plan as numbers: its box, its floor of height, and where
/// its content is and how large (`[x, y, width, height]`).
fn shape(plan: &Plan) -> ((f32, f32), f32, [f32; 4]) {
    assert_eq!(plan.children().len(), 1, "a scroller has one placement");
    let content = &plan.children()[0];
    assert_eq!(content.index(), 0);
    (
        (plan.size().width, plan.size().height),
        plan.minimum_height(),
        [
            content.position().x,
            content.position().y,
            content.plan().size().width,
            content.plan().size().height,
        ],
    )
}

fn no_fit(required: f32, available: f32) -> AllocationError {
    AllocationError::NoFit {
        required,
        available,
    }
}

const INVALID: AllocationError = AllocationError::InvalidInput;

/// The failure of `root` in `width` × `height`: its error, its path, and
/// the name of the part at its path.
fn blame(root: &Part, width: f32, height: f32) -> (AllocationError, Vec<usize>, &'static str) {
    let room = Size::new(width, height);
    let failure = root
        .query_at_blaming(Level::Preferred, &(), room)
        .unwrap_err();
    assert_eq!(
        root.query_at(Level::Preferred, &(), room),
        Err(failure.error())
    );
    let part = root.part_at(Level::Preferred, failure.path()).unwrap();
    (failure.error(), failure.path().to_vec(), *part.note())
}

const INF: f32 = f32::INFINITY;

// What a scroller is asked as a structure.

#[test]
fn a_scroller_holds_its_content_one_step_down() {
    let part = named("scroller", down(named("content", fixed(200.0, 500.0))));
    let Structure::Scroller(made) = part.structure() else {
        panic!("not a scroller");
    };
    assert_eq!(made.way(), Way::Down);
    assert_eq!(*made.content().note(), "content");
    assert_eq!(
        part.part_at(Level::Preferred, &[0])
            .map(|part| *part.note()),
        Some("content")
    );
    // Any other step into it names no part, and so does a step past its
    // content, a leaf.
    assert!(part.part_at(Level::Preferred, &[1]).is_none());
    assert!(part.part_at(Level::Preferred, &[0, 0]).is_none());
    // The walk of its plan visits the scroller and then its content, with
    // the content's own plan, which is longer than the box.
    let plan = planned(&part, 400.0, 300.0);
    let mut visited = Vec::new();
    part.walk(Level::Preferred, &plan, |visit| {
        visited.push((
            *visit.part.note(),
            visit.path.to_vec(),
            visit.position,
            visit.plan.size(),
            visit.grow_height,
        ));
    });
    assert_eq!(
        visited,
        [
            (
                "scroller",
                vec![],
                Point::new(0.0, 0.0),
                Size::new(200.0, 300.0),
                0.0
            ),
            (
                "content",
                vec![0],
                Point::new(0.0, 0.0),
                Size::new(200.0, 500.0),
                0.0
            ),
        ]
    );
    // It is no own root, so it shows no stage; and it is hidden where its
    // content is, or where it is declared so.
    assert!(part.stage_shown(Level::Preferred, &plan).is_none());
    assert!(!part.is_hidden(Level::Preferred));
    assert!(down(fixed(200.0, 500.0).hidden_when(|_| true)).is_hidden(Level::Preferred));
    assert!(
        strip(fixed(200.0, 500.0))
            .hidden_when(|_| true)
            .is_hidden(Level::Preferred)
    );
}

#[test]
fn a_scroller_passes_no_growth_in_height_to_its_content() {
    // A frame passes its growth in height to its content; a scroller does
    // not, either way: its content is planned as a root is.
    for way in [Way::Down, Way::Sideways] {
        let part = scroller(fixed(200.0, 50.0), way, 100.0).grow_height(1.0);
        let plan = planned(&part, 400.0, 300.0);
        let mut growth = Vec::new();
        part.walk(Level::Preferred, &plan, |visit| {
            growth.push(visit.grow_height)
        });
        assert_eq!(growth, [1.0, 0.0], "{way:?}");
        assert_eq!(plan.children()[0].plan().size().height, 50.0, "{way:?}");
    }
}

#[test]
fn a_scroller_is_a_boundary_along_its_way_where_it_grows_that_way() {
    let height = Boundary {
        width: false,
        height: true,
    };
    let width = Boundary {
        width: true,
        height: false,
    };
    let none = Boundary::default();
    let content = || fixed(200.0, 500.0);
    assert_eq!(down(content()).boundary(), none);
    assert_eq!(down(content()).grow_height(1.0).boundary(), height);
    // Never across its way: there it is as its content.
    assert_eq!(down(content()).grow(1.0).boundary(), none);
    assert_eq!(
        down(content()).grow(1.0).grow_height(1.0).boundary(),
        height
    );
    assert_eq!(strip(content()).boundary(), none);
    assert_eq!(strip(content()).grow(1.0).boundary(), width);
    assert_eq!(strip(content()).grow_height(1.0).boundary(), none);
    // A replaced measurement is the measurement, as for a leaf that takes
    // a range of heights.
    let replaced = down(content())
        .grow_height(1.0)
        .with_measurement(|_, _| sizes((200.0, 300.0), (200.0, 300.0)));
    assert_eq!(replaced.boundary(), none);
}

// How it is measured: in unbounded room, with its ends asked an unbounded
// length across.

#[test]
fn a_scroller_down_is_measured_as_its_content_across_and_by_its_ends_along() {
    let content = || fixed(200.0, 500.0);
    // It prefers its content's height, and can be as low as its floor.
    assert_eq!(
        measured(&down(content())),
        sizes((200.0, 500.0), (200.0, 100.0))
    );
    // No more than its upper end.
    assert_eq!(
        measured(&between(content(), Way::Down, 100.0, 300.0)),
        sizes((200.0, 300.0), (200.0, 100.0))
    );
    // No less than its floor, where its content is shorter.
    assert_eq!(
        measured(&down(fixed(200.0, 50.0))),
        sizes((200.0, 100.0), (200.0, 100.0))
    );
    // Where it grows in height it starts from its floor.
    assert_eq!(
        measured(&down(content()).grow_height(1.0)),
        sizes((200.0, 100.0), (200.0, 100.0))
    );
    // Growth in width is growth across its way, and changes nothing here.
    assert_eq!(
        measured(&down(content()).grow(1.0)),
        sizes((200.0, 500.0), (200.0, 100.0))
    );
    // Across, its least width is the width its content cannot go below:
    // the content's minimum, or its preferred width where its weight is
    // zero.
    assert_eq!(
        measured(&down(text())),
        sizes((300.0, 100.0), (100.0, 100.0))
    );
    assert_eq!(
        measured(&down(text().weight(0.0))),
        sizes((300.0, 100.0), (300.0, 100.0))
    );
}

#[test]
fn a_strip_is_measured_as_its_content_across_and_by_its_ends_along() {
    let content = || fixed(500.0, 40.0);
    assert_eq!(
        measured(&strip(content())),
        sizes((500.0, 40.0), (100.0, 40.0))
    );
    assert_eq!(
        measured(&between(content(), Way::Sideways, 100.0, 300.0)),
        sizes((300.0, 40.0), (100.0, 40.0))
    );
    assert_eq!(
        measured(&strip(fixed(60.0, 40.0))),
        sizes((100.0, 40.0), (100.0, 40.0))
    );
    assert_eq!(
        measured(&strip(content()).grow(1.0)),
        sizes((100.0, 40.0), (100.0, 40.0))
    );
    assert_eq!(
        measured(&strip(content()).grow_height(1.0)),
        sizes((500.0, 40.0), (100.0, 40.0))
    );
    // Across, its least height is its content's minimum height.
    assert_eq!(
        measured(&strip(viewport())),
        sizes((100.0, 60.0), (100.0, 10.0))
    );
}

/// The ways a range is no range, each as a scroller of `way` round a box.
fn not_ranges(way: Way) -> Vec<(&'static str, Part)> {
    let content = || fixed(200.0, 200.0);
    let grows = |part: Part| match way {
        Way::Down => part.grow_height(1.0),
        Way::Sideways => part.grow(1.0),
    };
    vec![
        ("ends below its floor", between(content(), way, 100.0, 50.0)),
        (
            "a floor that is no number",
            scroller(content(), way, f32::NAN),
        ),
        ("a floor below nothing", scroller(content(), way, -1.0)),
        ("a floor without end", scroller(content(), way, INF)),
        (
            "an upper end that is no number",
            between(content(), way, 100.0, f32::NAN),
        ),
        (
            "grows along its way and has an upper end",
            grows(between(content(), way, 100.0, 300.0)),
        ),
    ]
}

#[test]
fn a_range_that_is_none_is_invalid_measured_and_planned() {
    for way in [Way::Down, Way::Sideways] {
        for (what, part) in not_ranges(way) {
            let part = named("scroller", part);
            assert!(
                validate_measurement(measured(&part)).is_err(),
                "{way:?}, {what}: {:?}",
                measured(&part)
            );
            assert_eq!(
                blame(&part, 400.0, 300.0),
                (INVALID, vec![], "scroller"),
                "{way:?}, {what}"
            );
            // Planned by a holder that does not check its measurement (a
            // frame whose own measurement is replaced), it is the scroller
            // itself that fails.
            let frame = named(
                "frame",
                Child::frame(part, Padding::default(), (), Edge::NotSeen)
                    .with_measurement(|_, _| sizes((200.0, 200.0), (200.0, 200.0))),
            );
            assert_eq!(
                blame(&frame, 400.0, 300.0),
                (INVALID, vec![0], "scroller"),
                "{way:?}, {what}"
            );
        }
        // A content that measures as no size makes its scroller no size,
        // also where the scroller's own length does not come from it.
        let grows = |part: Part| match way {
            Way::Down => part.grow_height(1.0),
            Way::Sideways => part.grow(1.0),
        };
        for no_size in [(f32::NAN, 200.0), (200.0, f32::NAN)] {
            let content =
                fixed(200.0, 200.0).with_measurement(move |_, _| sizes(no_size, (0.0, 0.0)));
            let part = grows(scroller(content, way, 100.0));
            assert!(
                validate_measurement(measured(&part)).is_err(),
                "{way:?}, content {no_size:?}: {:?}",
                measured(&part)
            );
        }
        // A growth across the way with an upper end is a range.
        let across = match way {
            Way::Down => between(fixed(200.0, 200.0), way, 100.0, 300.0).grow(1.0),
            Way::Sideways => between(fixed(200.0, 200.0), way, 100.0, 300.0).grow_height(1.0),
        };
        assert!(validate_measurement(measured(&across)).is_ok());
        assert!(
            across
                .query_at(Level::Preferred, &(), Size::new(400.0, 300.0))
                .is_ok()
        );
    }
}

// How a scroller down is planned.

#[test]
fn a_scroller_down_is_as_wide_as_its_content_and_as_high_as_its_ends_and_the_room_allow() {
    let content = || fixed(200.0, 500.0);
    // In a room lower than its content it has the room's height, and its
    // content keeps its own, which is what scrolls.
    assert_eq!(
        shape(&planned(&down(content()), 400.0, 300.0)),
        ((200.0, 300.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // With no height to limit it, it is as high as its content.
    assert_eq!(
        shape(&planned(&down(content()), 400.0, INF)),
        ((200.0, 500.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // No higher than its upper end, in a room with more; and as high as a
    // room with less.
    let capped = || between(content(), Way::Down, 100.0, 250.0);
    assert_eq!(
        shape(&planned(&capped(), 400.0, 300.0)),
        ((200.0, 250.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    assert_eq!(
        shape(&planned(&capped(), 400.0, INF)),
        ((200.0, 250.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    assert_eq!(
        shape(&planned(&capped(), 400.0, 200.0)),
        ((200.0, 200.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // No lower than its floor, where its content is shorter.
    assert_eq!(
        shape(&planned(&down(fixed(200.0, 50.0)), 400.0, 300.0)),
        ((200.0, 100.0), 100.0, [0.0, 0.0, 200.0, 50.0])
    );
    // A room lower than its floor does not hold it: its own failure.
    assert_eq!(
        blame(&named("scroller", down(content())), 400.0, 80.0),
        (no_fit(100.0, 80.0), vec![], "scroller")
    );
}

#[test]
fn a_scroller_down_that_grows_in_height_takes_the_room_from_its_floor() {
    let grows = |content: Part| down(content).grow_height(1.0);
    // With no height to grow into it is at its floor.
    assert_eq!(
        shape(&planned(&grows(fixed(200.0, 500.0)), 400.0, INF)),
        ((200.0, 100.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // It takes the room it is given, whatever its content's height.
    assert_eq!(
        shape(&planned(&grows(fixed(200.0, 500.0)), 400.0, 300.0)),
        ((200.0, 300.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    assert_eq!(
        shape(&planned(&grows(fixed(200.0, 50.0)), 400.0, 300.0)),
        ((200.0, 300.0), 100.0, [0.0, 0.0, 200.0, 50.0])
    );
    // A room that holds its floor only by the tolerance of a fit: it is
    // as high as its floor, and no shorter.
    assert_eq!(
        planned(&grows(fixed(200.0, 500.0)), 400.0, 99.9995)
            .size()
            .height,
        100.0
    );
    // In a column it shares the spare height from its floor: 300 less the
    // box's 20 and its 100 leaves 180.
    let column = Child::column(vec![fixed(200.0, 20.0), grows(fixed(200.0, 500.0))], 0.0);
    let plan = planned(&column, 400.0, 300.0);
    assert_eq!(
        shape(plan.children()[1].plan()),
        ((200.0, 280.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // A frame that grows passes its growth to the scroller in it, which
    // declares none: it prefers its content's height and takes the room.
    let frame = Child::frame(
        down(fixed(200.0, 150.0)),
        Padding::default(),
        (),
        Edge::NotSeen,
    )
    .grow_height(1.0);
    assert_eq!(measured(&frame).preferred.height, 150.0);
    let plan = planned(&frame, 400.0, 300.0);
    assert_eq!(
        shape(plan.children()[0].plan()),
        ((200.0, 300.0), 100.0, [0.0, 0.0, 200.0, 150.0])
    );
}

#[test]
fn a_scroller_down_takes_the_width_it_is_given_where_it_grows_or_its_content_is_centred() {
    // It grows in width: the box has the room's width, and its content is
    // planned in that width as a root is, where a box that does not grow
    // keeps its own.
    let part = down(fixed(200.0, 500.0)).grow(1.0);
    assert_eq!(
        shape(&planned(&part, 400.0, 300.0)),
        ((400.0, 300.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // Given more width than its content takes and not growing, as the
    // content of a frame that grows is, it is as wide as its content. The
    // frame grows, and has the width it was given, as a scroller that
    // grows has.
    let frame = Child::frame(
        down(fixed(200.0, 500.0)),
        Padding::default(),
        (),
        Edge::NotSeen,
    )
    .grow(1.0);
    let plan = planned(&frame, 400.0, 300.0);
    assert_eq!(plan.size().width, 400.0);
    assert_eq!(
        shape(plan.children()[0].plan()),
        ((200.0, 300.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // A content that grows fills it.
    let part = down(fixed(200.0, 500.0).grow(1.0)).grow(1.0);
    assert_eq!(
        shape(&planned(&part, 400.0, 300.0)).2,
        [0.0, 0.0, 400.0, 500.0]
    );
    // A centred content stands in the middle of the width the scroller is
    // given, and the scroller takes that width at a root, as a frame round
    // a centred part does.
    let part = down(fixed(200.0, 500.0).centre_width());
    assert_eq!(
        shape(&planned(&part, 400.0, 300.0)),
        ((400.0, 300.0), 100.0, [100.0, 0.0, 200.0, 500.0])
    );
    // So does a scroller whose content is not centred but itself takes
    // the width at a root: a frame round a centred part. The scroller is
    // as wide as the room, the frame in it too, and the part stands in
    // the middle of the frame.
    let framed = Child::frame(
        fixed(100.0, 20.0).centre_width(),
        Padding::default(),
        (),
        Edge::NotSeen,
    );
    let plan = planned(&down(framed), 900.0, 300.0);
    assert_eq!(
        shape(&plan),
        ((900.0, 100.0), 100.0, [0.0, 0.0, 900.0, 20.0])
    );
    let frame = plan.children()[0].plan();
    assert_eq!(
        (
            frame.children()[0].position().x,
            frame.children()[0].plan().size()
        ),
        (400.0, Size::new(100.0, 20.0))
    );
    // A frame round a part that is not centred takes its own width, and
    // the scroller with it.
    let plain = Child::frame(fixed(100.0, 20.0), Padding::default(), (), Edge::NotSeen);
    assert_eq!(
        shape(&planned(&down(plain), 900.0, 300.0)),
        ((100.0, 100.0), 100.0, [0.0, 0.0, 100.0, 20.0])
    );
    // In a column, which gives it its own width only, nothing is left to
    // stand in the middle of.
    let column = Child::column(vec![down(fixed(200.0, 500.0).centre_width())], 0.0);
    let plan = planned(&column, 400.0, 300.0);
    assert_eq!(
        shape(plan.children()[0].plan()),
        ((200.0, 300.0), 100.0, [0.0, 0.0, 200.0, 500.0])
    );
    // And where the scroller grows in the column, the room is there again.
    let column = Child::column(
        vec![down(fixed(200.0, 500.0).centre_width()).grow(1.0)],
        0.0,
    );
    let plan = planned(&column, 400.0, 300.0);
    assert_eq!(
        shape(plan.children()[0].plan()),
        ((400.0, 300.0), 100.0, [100.0, 0.0, 200.0, 500.0])
    );
    // A content with a cap that grows stands in the middle of what its cap
    // leaves.
    let part = down(
        fixed(200.0, 500.0)
            .grow(1.0)
            .cap_width(300.0)
            .centre_width(),
    );
    assert_eq!(
        shape(&planned(&part, 400.0, 300.0)).2,
        [50.0, 0.0, 300.0, 500.0]
    );
}

#[test]
fn the_content_of_a_scroller_down_is_planned_in_the_width_the_scroller_is_given() {
    // Text 300 wide on one line, in a scroller given 150: two lines, and
    // the box is as high as they are.
    let part = scroller(text(), Way::Down, 30.0);
    assert_eq!(
        shape(&planned(&part, 150.0, INF)),
        ((150.0, 40.0), 30.0, [0.0, 0.0, 150.0, 40.0])
    );
    assert_eq!(
        shape(&planned(&part, 300.0, INF)),
        ((300.0, 30.0), 30.0, [0.0, 0.0, 300.0, 20.0])
    );
    // An own root in it is asked what it is asked anywhere: the first of
    // its stages that fits the width.
    let stages = || {
        Child::own_root(
            vec![OwnStage::given(fixed(300.0, 20.0))],
            OwnStage::given(fixed(120.0, 60.0)),
        )
    };
    let part = scroller(stages(), Way::Down, 30.0);
    assert_eq!(
        planned(&part, 400.0, INF).children()[0].plan().children()[0].index(),
        0
    );
    assert_eq!(
        planned(&part, 200.0, INF).children()[0].plan().children()[0].index(),
        1
    );
}

/// The lengths across an end was asked with, in the order it was asked.
type Lengths = Rc<RefCell<Vec<f32>>>;

/// A range from half the length across (10 where that is unbounded), and
/// the record of the lengths across it was asked with.
fn from_half_the_length_across() -> (Ranges<'static, Views>, Lengths) {
    let lengths: Lengths = Rc::default();
    let record = lengths.clone();
    let range = Ranges::from(move |_, _, across: f32| {
        record.borrow_mut().push(across);
        if across.is_finite() {
            across / 2.0
        } else {
            10.0
        }
    });
    (range, lengths)
}

fn finite(lengths: &Lengths) -> Vec<f32> {
    lengths
        .borrow()
        .iter()
        .copied()
        .filter(|length| length.is_finite())
        .collect()
}

#[test]
fn an_end_is_asked_once_in_a_plan_with_the_length_the_scroller_has_across() {
    // Down: measured with no width, its floor is 10; planned 200 wide, its
    // floor is 100, asked once though the plan has two steps.
    let (range, lengths) = from_half_the_length_across();
    let part = Child::scroller(fixed(200.0, 50.0), Way::Down, range);
    assert_eq!(measured(&part).minimum.height, 10.0);
    assert!(finite(&lengths).is_empty());
    assert_eq!(
        shape(&planned(&part, 400.0, 300.0)),
        ((200.0, 100.0), 100.0, [0.0, 0.0, 200.0, 50.0])
    );
    assert_eq!(finite(&lengths), [200.0]);
    // Sideways: the length across is its content's height in unbounded
    // width, 40, so it is at least 20 wide.
    let (range, lengths) = from_half_the_length_across();
    let part = Child::scroller(fixed(500.0, 40.0), Way::Sideways, range);
    assert_eq!(measured(&part).minimum.width, 10.0);
    assert_eq!(
        shape(&planned(&part, 300.0, 200.0)),
        ((300.0, 40.0), 40.0, [0.0, 0.0, 500.0, 40.0])
    );
    assert_eq!(finite(&lengths), [40.0]);
    // A floor that is wider at that height than the width given is the
    // strip's own failure.
    let (range, _) = from_half_the_length_across();
    let part = named(
        "strip",
        Child::scroller(fixed(500.0, 40.0), Way::Sideways, range),
    );
    assert_eq!(
        blame(&part, 15.0, 200.0),
        (no_fit(20.0, 15.0), vec![], "strip")
    );
}

// How a strip is planned.

#[test]
fn a_strip_is_as_wide_as_it_is_given_and_as_high_as_its_content() {
    // Squeezed to the room, down to its floor; its content keeps its own
    // width, which is what scrolls.
    assert_eq!(
        shape(&planned(&strip(fixed(500.0, 40.0)), 300.0, 200.0)),
        ((300.0, 40.0), 40.0, [0.0, 0.0, 500.0, 40.0])
    );
    // A room narrower than its floor does not hold it.
    assert_eq!(
        blame(&named("strip", strip(fixed(500.0, 40.0))), 80.0, 200.0),
        (no_fit(100.0, 80.0), vec![], "strip")
    );
    // The same from the strip itself, planned in a width its holder did
    // not check.
    assert_eq!(
        strip(fixed(500.0, 40.0)).plan_width(Level::Preferred, &(), 80.0, 200.0),
        Err(no_fit(100.0, 80.0))
    );
    // In room to spare it is as wide as it prefers: its content, no less
    // than its floor and no more than its upper end.
    assert_eq!(
        shape(&planned(&strip(fixed(500.0, 40.0)), 800.0, 200.0)),
        ((500.0, 40.0), 40.0, [0.0, 0.0, 500.0, 40.0])
    );
    assert_eq!(
        shape(&planned(&strip(fixed(60.0, 40.0)), 800.0, 200.0)),
        ((100.0, 40.0), 40.0, [0.0, 0.0, 60.0, 40.0])
    );
    assert_eq!(
        shape(&planned(
            &between(fixed(500.0, 40.0), Way::Sideways, 100.0, 300.0),
            800.0,
            200.0
        )),
        ((300.0, 40.0), 40.0, [0.0, 0.0, 500.0, 40.0])
    );
    // Where it grows in width it takes the room from its floor.
    assert_eq!(
        shape(&planned(&strip(fixed(60.0, 40.0)).grow(1.0), 800.0, 200.0)),
        ((800.0, 40.0), 40.0, [0.0, 0.0, 60.0, 40.0])
    );
    // What scrolls sideways has no width left over, so a centred content
    // stands at the start.
    assert_eq!(
        shape(&planned(
            &strip(fixed(60.0, 40.0).centre_width()).grow(1.0),
            800.0,
            200.0
        )),
        ((800.0, 40.0), 40.0, [0.0, 0.0, 60.0, 40.0])
    );
}

#[test]
fn a_strip_planned_in_unbounded_width_is_as_wide_as_it_prefers() {
    let in_no_width =
        |part: Part| shape(&part.plan_width(Level::Preferred, &(), INF, 200.0).unwrap()).0;
    assert_eq!(in_no_width(strip(fixed(500.0, 40.0))), (500.0, 40.0));
    assert_eq!(in_no_width(strip(fixed(60.0, 40.0))), (100.0, 40.0));
    assert_eq!(
        in_no_width(between(fixed(500.0, 40.0), Way::Sideways, 100.0, 300.0)),
        (300.0, 40.0)
    );
    // One that grows has nothing to grow into there, and is at its floor.
    assert_eq!(
        in_no_width(strip(fixed(500.0, 40.0)).grow(1.0)),
        (100.0, 40.0)
    );
}

#[test]
fn a_strip_that_does_not_grow_is_no_wider_than_it_prefers_whatever_it_is_given() {
    // A frame gives its content all the width it has. A strip that does
    // not grow keeps to its ends there, as a scroller down keeps to its
    // ends in a room higher than it needs: it is as wide as its content,
    // no more than its upper end, and the frame is as wide as it came out.
    let framed = |part: Part| {
        let frame = Child::frame(part, Padding::default(), (), Edge::NotSeen).grow(1.0);
        shape(planned(&frame, 800.0, 200.0).children()[0].plan()).0
    };
    assert_eq!(framed(strip(fixed(500.0, 40.0))), (500.0, 40.0));
    assert_eq!(
        framed(between(fixed(500.0, 40.0), Way::Sideways, 100.0, 300.0)),
        (300.0, 40.0)
    );
    assert_eq!(framed(strip(fixed(60.0, 40.0))), (100.0, 40.0));
    assert_eq!(framed(strip(fixed(60.0, 40.0)).grow(1.0)), (800.0, 40.0));
}

#[test]
fn the_content_of_a_strip_is_planned_in_unbounded_width_and_the_strips_height() {
    // Text that would fold in the strip's 150 is on its one line: the
    // strip is one line high, and the text keeps its 300.
    assert_eq!(
        shape(&planned(&strip(text()), 150.0, 200.0)),
        ((150.0, 20.0), 20.0, [0.0, 0.0, 300.0, 20.0])
    );
    // An own root in it shows its first stage, whatever the strip's width.
    let stages = Child::own_root(
        vec![OwnStage::given(fixed(500.0, 40.0))],
        OwnStage::given(fixed(50.0, 90.0)),
    );
    let plan = planned(&strip(stages), 120.0, 200.0);
    assert_eq!(plan.size(), Size::new(120.0, 40.0));
    assert_eq!(plan.children()[0].plan().children()[0].index(), 0);
    // Its content is planned along the height the strip is given: a leaf
    // that takes a range of heights is as high as its content up to the
    // room, down to its floor, and the strip is as high as it comes out.
    assert_eq!(
        shape(&planned(&strip(viewport()), 300.0, 200.0)),
        ((100.0, 60.0), 10.0, [0.0, 0.0, 80.0, 60.0])
    );
    assert_eq!(
        shape(&planned(&strip(viewport()), 300.0, 30.0)),
        ((100.0, 30.0), 10.0, [0.0, 0.0, 80.0, 30.0])
    );
    // With no height to limit it, its floor of height is its content's
    // too, and not its own height.
    assert_eq!(
        shape(&planned(&strip(viewport()), 300.0, INF)),
        ((100.0, 60.0), 10.0, [0.0, 0.0, 80.0, 60.0])
    );
}

// A strip's content is planned along the height the strip is given, so a
// content that grows in height takes that height, and the strip is as
// high as it comes out. Which height a strip is given is its holder's
// rule, by what the strip itself declares: a root and a row hand on the
// room's, and a column shares its height by each part's own growth, so a
// strip that declares none is given the height it took. A strip round a
// content that grows in height therefore declares that growth itself, as
// any holder of one part does, and is then the same under every holder.
#[test]
fn a_strip_round_a_content_that_grows_in_height_is_given_height_by_its_own_declaration() {
    let content = || fixed(60.0, 40.0).grow_height(1.0);
    let heights = |strip: fn(Part) -> Part| {
        let alone = planned(&strip(content()), 300.0, 200.0);
        let row = planned(
            &Child::row(vec![strip(content()), fixed(10.0, 10.0)], 0.0),
            300.0,
            200.0,
        );
        let column = planned(&Child::column(vec![strip(content())], 0.0), 300.0, 200.0);
        // The strip's box, and its content's, under each holder.
        [
            &alone,
            row.children()[0].plan(),
            column.children()[0].plan(),
        ]
        .map(|strip| (strip.size().height, shape(strip).2[3]))
    };
    // Declared on the content alone, the holder decides.
    assert_eq!(
        heights(strip),
        [(200.0, 200.0), (200.0, 200.0), (40.0, 40.0)]
    );
    // Declared on the strip too, every holder gives it the height.
    assert_eq!(
        heights(|content| strip(content).grow_height(1.0)),
        [(200.0, 200.0); 3]
    );
    // A content that does not grow in height is as high as it is under
    // every holder, and so is its strip unless the strip itself grows.
    let plain = |strip: Part| {
        let column = planned(&Child::column(vec![strip], 0.0), 300.0, 200.0);
        let strip = column.children()[0].plan();
        (strip.size().height, shape(strip).2[3])
    };
    assert_eq!(plain(strip(fixed(60.0, 40.0))), (40.0, 40.0));
    assert_eq!(
        plain(strip(fixed(60.0, 40.0)).grow_height(1.0)),
        (200.0, 40.0)
    );
}

// A failure that comes through a scroller has the content's step, 0, in
// front, as a frame's has.

#[test]
fn a_failure_in_a_scrollers_content_is_named_through_the_scroller() {
    // Down: a leaf in the content answers wider than it is given.
    let wide = || named("wide", fixed(120.0, 5.0).minimum_width(|_, _| 50.0));
    let content = || Child::column(vec![named("first", fixed(50.0, 20.0)), wide()], 0.0);
    let part = named("scroller", down(content()));
    assert_eq!(
        blame(&part, 100.0, 300.0),
        (no_fit(120.0, 100.0), vec![0, 1], "wide")
    );
    let page = Child::column(vec![named("header", fixed(50.0, 20.0)), part], 0.0);
    assert_eq!(
        blame(&page, 100.0, 300.0),
        (no_fit(120.0, 100.0), vec![1, 0, 1], "wide")
    );
    // Sideways: the content is taller than the strip is given.
    let part = named("strip", strip(named("viewport", viewport())));
    assert_eq!(
        blame(&part, 300.0, 5.0),
        (no_fit(10.0, 5.0), vec![0], "viewport")
    );
    // Sideways: the content has no plan in unbounded width.
    let broken = named(
        "broken",
        fixed(50.0, 20.0).with_measurement(|_, _| sizes((f32::NAN, 20.0), (50.0, 20.0))),
    );
    let part =
        named("strip", strip(broken)).with_measurement(|_, _| sizes((200.0, 20.0), (100.0, 20.0)));
    assert_eq!(blame(&part, 300.0, 200.0), (INVALID, vec![0], "broken"));
}

// What measuring finds, in any room.

#[test]
fn a_range_that_is_none_is_reported_by_measuring_with_its_ends() {
    let page = Child::column(
        vec![
            fixed(50.0, 20.0),
            between(fixed(200.0, 200.0), Way::Down, 100.0, 50.0),
            Child::frame(
                between(fixed(200.0, 200.0), Way::Sideways, 80.0, 60.0),
                Padding::default(),
                (),
                Edge::NotSeen,
            ),
            // A range, and so not reported; what it holds is looked at.
            between(
                Child::column(
                    vec![
                        fixed(50.0, 20.0),
                        between(fixed(200.0, 200.0), Way::Sideways, 70.0, 30.0),
                    ],
                    0.0,
                ),
                Way::Down,
                100.0,
                100.0,
            ),
        ],
        0.0,
    );
    assert_eq!(
        page.problems_in_any_room(Level::Preferred, &()),
        [
            Problem::NotARange {
                scroller: vec![1],
                from: 100.0,
                up_to: 50.0
            },
            Problem::NotARange {
                scroller: vec![2, 0],
                from: 80.0,
                up_to: 60.0
            },
            Problem::NotARange {
                scroller: vec![3, 0, 1],
                from: 70.0,
                up_to: 30.0
            },
        ]
    );
    // An end that is no length is a number the engine cannot use, as a
    // weight that is no number is: invalid input wherever the part is
    // measured or planned, and no problem of this kind.
    let found = scroller(fixed(200.0, 200.0), Way::Down, f32::NAN)
        .problems_in_any_room(Level::Preferred, &());
    assert_eq!(found, []);
}

#[test]
fn a_scroller_that_grows_along_its_way_and_has_an_upper_end_is_reported() {
    let ranged = |way| between(fixed(200.0, 200.0), way, 100.0, 300.0);
    let padding = Padding::default();
    let page = Child::column(
        vec![
            ranged(Way::Down).grow_height(1.0),
            ranged(Way::Sideways).grow(1.0),
            // Growth across the way is no growth past an end.
            ranged(Way::Down).grow(1.0),
            ranged(Way::Sideways).grow_height(1.0),
            // Growth in height passed by the frame or the forms round a
            // scroller down is growth it has, as planning has it.
            Child::frame(ranged(Way::Down), padding, (), Edge::NotSeen).grow_height(1.0),
            Child::forms((Level::Preferred, ranged(Way::Down)), Vec::new()).grow_height(1.0),
            // A column passes none.
            Child::column(vec![ranged(Way::Down)], 0.0).grow_height(1.0),
        ],
        0.0,
    );
    assert_eq!(
        page.problems_in_any_room(Level::Preferred, &()),
        [
            Problem::GrowsPastItsEnd { scroller: vec![0] },
            Problem::GrowsPastItsEnd { scroller: vec![1] },
            Problem::GrowsPastItsEnd {
                scroller: vec![4, 0]
            },
            Problem::GrowsPastItsEnd { scroller: vec![5] },
        ]
    );
    // Growth that is passed is no part of the scroller's measurement, so
    // such a scroller is planned where nothing grows, in unbounded height,
    // and is invalid input where it would be given the growth.
    let frame = named(
        "frame",
        Child::frame(
            named("scroller", ranged(Way::Down)),
            padding,
            (),
            Edge::NotSeen,
        )
        .grow_height(1.0),
    );
    assert!(
        frame
            .query_at(Level::Preferred, &(), Size::new(400.0, INF))
            .is_ok()
    );
    assert_eq!(blame(&frame, 400.0, 600.0), (INVALID, vec![0], "scroller"));
}

// A cap is reported as below a least width only where that least width
// is a length. A capped scroller whose range is none measures as no size,
// and the one thing wrong with it is its range.
#[test]
fn a_cap_on_a_scroller_whose_range_is_none_is_not_reported_as_too_low() {
    let part = between(fixed(200.0, 200.0), Way::Down, 100.0, 50.0).cap_width(300.0);
    assert!(part.query(Level::Preferred, &()).minimum.width.is_nan());
    assert_eq!(
        part.problems_in_any_room(Level::Preferred, &()),
        [Problem::NotARange {
            scroller: vec![],
            from: 100.0,
            up_to: 50.0
        }]
    );
    // An end that is no length has no problem of its own, capped or not.
    let part = scroller(fixed(200.0, 200.0), Way::Down, f32::NAN).cap_width(300.0);
    assert_eq!(part.problems_in_any_room(Level::Preferred, &()), []);
    // A cap that is below what a scroller's content needs is reported, as
    // for any part made of parts.
    let part = down(fixed(200.0, 200.0)).cap_width(150.0);
    assert_eq!(
        part.problems_in_any_room(Level::Preferred, &()),
        [Problem::CapBelowLeast {
            part: vec![],
            cap: 150.0,
            least: 200.0
        }]
    );
}

// A scroller that grows along its way and is given no room to grow into
// is reported only where that hides something.

#[test]
fn a_scroller_at_its_floor_is_reported_only_where_its_content_is_longer_than_its_box() {
    let reported = |page: &Part, width: f32, height: f32| {
        let plan = planned(page, width, height);
        page.boundaries_at_floor(Level::Preferred, &(), &plan)
    };
    let height = |path: &[usize]| AtFloor {
        path: path.to_vec(),
        width: false,
        height: true,
    };
    let width = |path: &[usize]| AtFloor {
        path: path.to_vec(),
        width: true,
        height: false,
    };
    // Down, in a column with no height to share: at its floor of 100.
    let page = |content_height: f32| {
        Child::column(
            vec![
                fixed(200.0, 20.0),
                down(fixed(200.0, content_height)).grow_height(1.0),
            ],
            0.0,
        )
    };
    assert_eq!(reported(&page(500.0), 400.0, INF), [height(&[1])]);
    // Content a little longer than the box is hidden too.
    assert_eq!(reported(&page(101.0), 400.0, INF), [height(&[1])]);
    // Content that the box shows whole hides nothing: not reported.
    assert_eq!(reported(&page(100.0), 400.0, INF), []);
    assert_eq!(reported(&page(50.0), 400.0, INF), []);
    // With room to grow into, it is above its floor: not reported, though
    // its content is still longer than its box.
    assert_eq!(reported(&page(500.0), 400.0, 300.0), []);
    // A room that holds the floors and no more: reported.
    assert_eq!(reported(&page(500.0), 400.0, 120.0), [height(&[1])]);
    // One that does not grow is never reported, at its floor or not.
    let steady = Child::column(vec![down(fixed(200.0, 500.0))], 0.0);
    assert_eq!(reported(&steady, 400.0, 100.0), []);
    // A hidden one is not looked at.
    let hidden = Child::column(
        vec![
            fixed(200.0, 20.0),
            down(fixed(200.0, 500.0))
                .grow_height(1.0)
                .hidden_when(|_| true),
        ],
        0.0,
    );
    assert_eq!(reported(&hidden, 400.0, INF), []);

    // Sideways, in a row that gives it its floor of 100 and no more.
    let row = |content_width: f32| {
        Child::row(
            vec![
                fixed(300.0, 20.0).weight(0.0),
                strip(fixed(content_width, 40.0)).grow(1.0),
            ],
            0.0,
        )
    };
    assert_eq!(reported(&row(500.0), 400.0, 200.0), [width(&[1])]);
    assert_eq!(reported(&row(101.0), 400.0, 200.0), [width(&[1])]);
    assert_eq!(reported(&row(100.0), 400.0, 200.0), []);
    assert_eq!(reported(&row(60.0), 400.0, 200.0), []);
    // With width to grow into: not reported.
    assert_eq!(reported(&row(500.0), 700.0, 200.0), []);
    // One scroller in another: each is reported for itself.
    let nested = Child::column(
        vec![
            down(Child::column(
                vec![
                    fixed(200.0, 300.0),
                    down(fixed(200.0, 500.0)).grow_height(1.0),
                ],
                0.0,
            ))
            .grow_height(1.0),
        ],
        0.0,
    );
    assert_eq!(
        reported(&nested, 400.0, INF),
        [height(&[0]), height(&[0, 0, 1])]
    );
    // `problems` reports the same, as a problem.
    assert_eq!(
        page(500.0).problems(Level::Preferred, &(), Size::new(400.0, INF)),
        [Problem::AtFloor {
            scroller: vec![1],
            width: false,
            height: true
        }]
    );
}

// A strip's floor may depend on its length across, which is its content's
// height. The floor that counts for "at its floor" is the one its plan
// was made with, asked with that height, and not the one it measures with
// no length across.
#[test]
fn a_strip_at_its_floor_is_judged_by_the_floor_its_plan_was_made_with() {
    // Half the length across: 10 measured, and 20 with a content 40 high.
    let strip = || {
        let (range, _) = from_half_the_length_across();
        Child::scroller(fixed(500.0, 40.0), Way::Sideways, range).grow(1.0)
    };
    assert_eq!(measured(&strip()).minimum.width, 10.0);
    let reported = |width: f32| {
        let part = strip();
        let plan = planned(&part, width, 200.0);
        assert_eq!(plan.size().width, width);
        part.boundaries_at_floor(Level::Preferred, &(), &plan)
    };
    // 20 wide it is at its floor, with 480 of its content out of sight.
    assert_eq!(
        reported(20.0),
        [AtFloor {
            path: vec![],
            width: true,
            height: false
        }]
    );
    // Wider it is above its floor.
    assert_eq!(reported(21.0), []);
    assert_eq!(reported(300.0), []);
}

// The content is planned once, whatever its scroller's holders do with
// the height.

/// The questions in `asked` that were put in a width: planning's.
fn planning(asked: &Asked) -> usize {
    asked
        .borrow()
        .iter()
        .filter(|offer| {
            let (Offer::NeededHeight(room) | Offer::OfferedHeight(room)) = offer;
            room.width.is_finite()
        })
        .count()
}

#[test]
fn the_content_of_a_scroller_under_two_columns_that_share_height_is_planned_once() {
    for way in [Way::Down, Way::Sideways] {
        let (content, asked) = recorded(200.0, 500.0);
        let grows = scroller(content, way, 100.0).grow_height(1.0);
        let inner = Child::column(vec![fixed(200.0, 20.0), grows], 0.0).grow_height(1.0);
        let page = Child::column(vec![fixed(200.0, 20.0), inner], 0.0);
        let plan = planned(&page, 400.0, 600.0);
        assert_eq!(plan.size().height, 600.0, "{way:?}");
        assert_eq!(planning(&asked), 1, "{way:?}");
    }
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

    fn below(&mut self, most: usize) -> usize {
        ((self.next() * most as f32) as usize).min(most - 1)
    }

    fn chance(&mut self, of: f32) -> bool {
        self.next() < of
    }
}

/// What a random scroller declares, kept to check its plan against.
#[derive(Clone, Copy, Debug)]
struct Declared {
    way: Way,
    from: f32,
    up_to: Option<f32>,
    grows_along: bool,
    /// The size of its content, where that is one box.
    content: Option<Size>,
}

/// One scroller of a random tree: the name it has there, what it
/// declares, and, where its content is one box, the record of what that
/// box was asked.
struct Made {
    name: &'static str,
    declared: Declared,
    asked: Option<Asked>,
}

/// The names of the scrollers of one random tree, in the order they are
/// made.
const NAMES: [&str; 6] = ["s0", "s1", "s2", "s3", "s4", "s5"];

/// A scroller round `content` with random ends and growth, added to
/// `made` under the next name. `content_size` is the content's size where
/// it is one box.
fn a_scroller(
    numbers: &mut Numbers,
    made: &mut Vec<Made>,
    content: Part,
    content_size: Option<Size>,
    asked: Option<Asked>,
) -> Part {
    let way = if numbers.chance(0.5) {
        Way::Down
    } else {
        Way::Sideways
    };
    let from = 10.0 + numbers.next() * 150.0;
    let grows_along = numbers.chance(0.5);
    let up_to = (!grows_along && numbers.chance(0.5)).then(|| from + numbers.next() * 200.0);
    let mut part = match up_to {
        Some(up_to) => between(content, way, from, up_to),
        None => scroller(content, way, from),
    };
    if grows_along {
        part = match way {
            Way::Down => part.grow_height(1.0),
            Way::Sideways => part.grow(1.0),
        };
    }
    if numbers.chance(0.3) {
        // Growth across its way.
        part = match way {
            Way::Down => part.grow(1.0),
            Way::Sideways => part.grow_height(1.0),
        };
    }
    let name = NAMES[made.len()];
    made.push(Made {
        name,
        declared: Declared {
            way,
            from,
            up_to,
            grows_along,
            content: content_size,
        },
        asked,
    });
    named(name, part)
}

/// A scroller round one recorded box.
fn a_scroller_round_a_box(numbers: &mut Numbers, made: &mut Vec<Made>) -> Part {
    let content = Size::new(20.0 + numbers.next() * 300.0, 20.0 + numbers.next() * 300.0);
    let (leaf, asked) = recorded(content.width, content.height);
    a_scroller(numbers, made, leaf, Some(content), Some(asked))
}

/// A random tree with scrollers in it, and whether it has a wrap.
///
/// It starts from a scroller round one recorded box and puts `depth`
/// random holders round it: a column, a row or a wrap, with boxes,
/// viewports that grow and further scrollers beside it; a frame; or
/// another scroller, whose content is then the tree so far. Any holder but
/// a scroller may grow in height or in width.
fn under_holders(numbers: &mut Numbers, depth: usize) -> (Part, Vec<Made>, bool) {
    let mut made = Vec::new();
    let mut has_a_wrap = false;
    let mut part = a_scroller_round_a_box(numbers, &mut made);
    for _ in 0..depth {
        let gap = [0.0, 4.0, 12.0][numbers.below(3)];
        // The part with up to two others beside it, in a random order.
        let with_others = |numbers: &mut Numbers, made: &mut Vec<Made>, part: Part| {
            let mut parts = vec![part];
            for _ in 0..numbers.below(3) {
                let other = if numbers.chance(0.3) {
                    viewport().grow_height(1.0)
                } else if numbers.chance(0.3) && made.len() < NAMES.len() {
                    a_scroller_round_a_box(numbers, made)
                } else {
                    fixed(10.0 + numbers.next() * 60.0, 10.0 + numbers.next() * 60.0)
                };
                let at = numbers.below(parts.len() + 1);
                parts.insert(at, other);
            }
            parts
        };
        let kind = numbers.below(5);
        part = match kind {
            0 => Child::column(with_others(numbers, &mut made, part), gap),
            1 => Child::row(with_others(numbers, &mut made, part), gap),
            2 => {
                has_a_wrap = true;
                Child::wrap(with_others(numbers, &mut made, part), gap)
            }
            3 => {
                let padding = Padding {
                    top: gap,
                    right: 4.0,
                    bottom: gap,
                    left: 8.0,
                };
                Child::frame(part, padding, (), Edge::NotSeen)
            }
            _ if made.len() < NAMES.len() => a_scroller(numbers, &mut made, part, None, None),
            _ => part,
        };
        // A scroller's growth is its own declaration, made above.
        if kind < 4 {
            if numbers.chance(0.5) {
                part = part.grow_height(1.0);
            }
            if numbers.chance(0.3) {
                part = part.grow(1.0);
            }
        }
    }
    (part, made, has_a_wrap)
}

/// The node of each named part in `plan`, which `root` made, with the
/// growth in height in effect for it there.
fn named_nodes(root: &Part, plan: &Plan) -> Vec<(&'static str, Plan, f32)> {
    let mut found = Vec::new();
    root.walk(Level::Preferred, plan, |visit| {
        if !visit.part.note().is_empty() {
            found.push((*visit.part.note(), visit.plan.clone(), visit.grow_height));
        }
    });
    found
}

#[test]
fn under_any_holders_a_scrollers_content_is_planned_once_and_its_box_is_within_its_ends() {
    let mut numbers = Numbers(0x2026_1223_0003);
    let (mut plans, mut failures) = (0, 0);
    // Plans of a tree with a wrap, with more than one scroller, and with
    // one scroller inside another.
    let (mut with_a_wrap, mut with_several, mut with_one_in_another) = (0, 0, 0);
    for case in 0..8000 {
        let (root, made, has_a_wrap) = under_holders(&mut numbers, 1 + case % 4);
        let room = Size::new(
            40.0 + numbers.next() * 900.0,
            if numbers.chance(0.2) {
                INF
            } else {
                20.0 + numbers.next() * 900.0
            },
        );
        let recorded = || made.iter().filter_map(|made| made.asked.as_ref());
        for asked in recorded() {
            asked.borrow_mut().clear();
        }
        let outcome = root.query_at_blaming(Level::Preferred, &(), room);
        let says =
            |made: &Made| format!("case {case}: {} {:?} in {room:?}", made.name, made.declared);
        // Planned once, where its planning was reached at all, and never
        // again for the height.
        for made in &made {
            if let Some(asked) = &made.asked {
                assert!(
                    planning(asked) <= 1,
                    "{} asked {:?}",
                    says(made),
                    asked.borrow()
                );
            }
        }
        let plan = match outcome {
            Err(failure) => {
                failures += 1;
                // The path names a part of the tree.
                assert!(
                    root.part_at(Level::Preferred, failure.path()).is_some(),
                    "case {case}: {failure:?}"
                );
                continue;
            }
            Ok(plan) => plan,
        };
        plans += 1;
        with_a_wrap += usize::from(has_a_wrap);
        with_several += usize::from(made.len() > 1);
        with_one_in_another += usize::from(made.iter().any(|made| made.asked.is_none()));
        let nodes = named_nodes(&root, &plan);
        for made in &made {
            let declared = made.declared;
            let found: Vec<_> = nodes.iter().filter(|node| node.0 == made.name).collect();
            assert_eq!(found.len(), 1, "{}", says(made));
            let (_, node, grow_height) = found[0];
            if let Some(asked) = &made.asked {
                assert_eq!(planning(asked), 1, "{}", says(made));
            }
            // Growth in height may be passed to a scroller down by a
            // frame round it.
            let grows_along = match declared.way {
                Way::Down => *grow_height > 0.0,
                Way::Sideways => declared.grows_along,
            };
            // The content is one placement, and one box keeps its size.
            assert_eq!(node.children().len(), 1, "{}", says(made));
            let content = node.children()[0].plan().size();
            if let Some(size) = declared.content {
                assert_eq!(content, size, "{}", says(made));
            }
            let (along, across, content_along, content_across) = match declared.way {
                Way::Down => (
                    node.size().height,
                    node.size().width,
                    content.height,
                    content.width,
                ),
                Way::Sideways => (
                    node.size().width,
                    node.size().height,
                    content.width,
                    content.height,
                ),
            };
            // The box is no shorter than its floor.
            assert!(along >= declared.from - 0.001, "{}: {along}", says(made));
            if !grows_along {
                // It does not grow: no longer than its content needs (or
                // its floor), and no longer than its upper end.
                let most = declared
                    .up_to
                    .map_or(content_along, |up_to| content_along.min(up_to))
                    .max(declared.from);
                assert!(
                    along <= most + 0.001,
                    "{}: {along} above {most}",
                    says(made)
                );
            }
            // Across, the box holds the content.
            assert!(across >= content_across - 0.001, "{}: {across}", says(made));
            if declared.way == Way::Down {
                assert_eq!(node.minimum_height(), declared.from, "{}", says(made));
            }
        }
    }
    // The cases are of every kind.
    assert!(
        plans > 1000 && failures > 100,
        "{plans} plans, {failures} failures"
    );
    assert!(
        with_a_wrap > 200 && with_several > 400 && with_one_in_another > 200,
        "{with_a_wrap} with a wrap, {with_several} with several scrollers, \
         {with_one_in_another} with one in another"
    );
}

/// A host of plain boxes whose strips have a bar 10 high, with the room round it,
/// under what they hold.
struct WithABar;

impl Host for WithABar {
    type Leaf = Size;
    type Context = ();
    type Note = ();
    type Chrome = ();
    const BAR: f32 = 10.0;

    fn size(leaf: &Size, _: Level, _: &(), _: Offer) -> Size {
        *leaf
    }
}

/// A box 300 by 40 in a scroller of `way`, at least 100 long along it
fn barred(way: Way) -> Child<'static, WithABar> {
    let content = Child::leaf(Size::new(300.0, 40.0));
    Child::scroller(content, way, Ranges::from(|_, _, _| 100.0))
}

/// The size of `part` and its floor of height in a room of `width` by `height`
fn in_a_room(part: &Child<'static, WithABar>, width: f32, height: f32) -> (Size, f32) {
    let plan = part
        .query_at(Level::Preferred, &(), Size::new(width, height))
        .expect("there is room for it");
    (plan.size(), plan.minimum_height())
}

// A strip has the room of the host's bar under what it holds where it scrolls,
// and none where it does not: its height follows from its width, as a text's
// does. The room is in its floor too, so a holder that shares height keeps it.
#[test]
fn a_strip_has_room_for_the_bar_where_it_scrolls() {
    let strip = barred(Way::Sideways);
    assert_eq!(
        in_a_room(&strip, 300.0, 900.0),
        (Size::new(300.0, 40.0), 40.0)
    );
    assert_eq!(
        in_a_room(&strip, 299.0, 900.0),
        (Size::new(299.0, 50.0), 50.0)
    );
    assert_eq!(
        in_a_room(&strip, 100.0, 50.0),
        (Size::new(100.0, 50.0), 50.0)
    );
    let too_low = strip.query_at(Level::Preferred, &(), Size::new(100.0, 49.0));
    assert!(too_low.is_err(), "the bar would lie over it");
    // What it holds is not moved, nor made higher.
    let plan = strip
        .query_at(Level::Preferred, &(), Size::new(200.0, 900.0))
        .expect("there is room for it");
    let held = &plan.children()[0];
    assert_eq!(held.position(), Point::new(0.0, 0.0));
    assert_eq!(held.plan().size(), Size::new(300.0, 40.0));
    // As wide as it likes, it does not scroll.
    let measured = strip.query(Level::Preferred, &());
    assert_eq!(measured.preferred, Size::new(300.0, 40.0));
}

// A strip that grows has nothing to grow into where it is measured: it is at its
// floor there, and scrolls. So it measures as it is planned in unbounded width,
// with the room of its bar; and a height it is fixed at holds the bar in a room
// that shows a part of it.
#[test]
fn a_strip_that_grows_is_measured_as_it_is_planned_in_no_width() {
    let strip = || barred(Way::Sideways).grow(1.0);
    let measured = strip().query(Level::Preferred, &());
    let planned = strip()
        .plan_width(Level::Preferred, &(), INF, 900.0)
        .expect("there is room for it");
    assert_eq!(planned.size(), Size::new(100.0, 50.0));
    assert_eq!(measured.preferred, planned.size());
    assert_eq!(measured.minimum.height, planned.minimum_height());
    assert_eq!(in_a_room(&strip(), 300.0, 900.0).0.height, 40.0);
    let fixed = strip().fixed_dimensions(None, Some(20.0));
    assert_eq!(in_a_room(&fixed, 200.0, 900.0).0.height, 50.0);
}

// In a column, what is under it stands under the bar.
#[test]
fn what_is_under_a_strip_stands_under_its_bar() {
    let under = |width| {
        let line = Child::leaf(Size::new(80.0, 20.0));
        let column = Child::column(vec![barred(Way::Sideways), line], 0.0);
        let plan = column
            .query_at(Level::Preferred, &(), Size::new(width, 900.0))
            .expect("there is room for it");
        plan.children()[1].position().y
    };
    assert_eq!((under(300.0), under(200.0)), (40.0, 50.0));
}

// A scroller down has none: its bar lies over the end of its lines, and room
// beside them would wrap them anew.
#[test]
fn a_scroller_down_has_no_room_for_its_bar() {
    let down = barred(Way::Down);
    assert_eq!(in_a_room(&down, 900.0, 100.0).0, Size::new(300.0, 100.0));
}

// A non-growing scroller built with `Ranges::down_to` is never longer than its
// content: its floor is only what it may shrink down to when room is tight.
#[test]
fn a_down_to_scroller_is_never_longer_than_its_content() {
    let short = Child::scroller(
        fixed(200.0, 20.0),
        Way::Down,
        Ranges::down_to(|_, _, _| 60.0).up_to(|_, _, _| 220.0),
    );
    assert_eq!(measured(&short), sizes((200.0, 20.0), (200.0, 20.0)));
    assert_eq!(
        shape(&planned(&short, 400.0, 300.0)),
        ((200.0, 20.0), 20.0, [0.0, 0.0, 200.0, 20.0])
    );
    assert_eq!(
        blame(&named("short", short), 400.0, 15.0),
        (no_fit(20.0, 15.0), vec![], "short")
    );

    let tall = Child::scroller(
        fixed(200.0, 500.0),
        Way::Down,
        Ranges::down_to(|_, _, _| 60.0).up_to(|_, _, _| 220.0),
    );
    assert_eq!(measured(&tall), sizes((200.0, 220.0), (200.0, 60.0)));
    assert_eq!(
        shape(&planned(&tall, 400.0, 300.0)),
        ((200.0, 220.0), 60.0, [0.0, 0.0, 200.0, 500.0])
    );
    assert_eq!(
        shape(&planned(&tall, 400.0, 80.0)),
        ((200.0, 80.0), 60.0, [0.0, 0.0, 200.0, 500.0])
    );
    assert_eq!(
        blame(&named("tall", tall), 400.0, 50.0),
        (no_fit(60.0, 50.0), vec![], "tall")
    );

    // Sideways follows the same rule.
    let narrow = Child::scroller(
        fixed(40.0, 30.0),
        Way::Sideways,
        Ranges::down_to(|_, _, _| 100.0).up_to(|_, _, _| 250.0),
    );
    assert_eq!(measured(&narrow), sizes((40.0, 30.0), (40.0, 30.0)));
    assert_eq!(
        shape(&planned(&narrow, 300.0, 200.0)),
        ((40.0, 30.0), 30.0, [0.0, 0.0, 40.0, 30.0])
    );
}
