// SPDX-License-Identifier: GPL-3.0-only

//! The engine's rule for a leaf's measured height, case by case: the rule
//! itself is stated once, on `Child::query`.
//!
//! The host here records every question put to a leaf, so a test can say
//! what was asked as well as what was measured.

use household_layout::{
    AllocationError, Child, Edge, Host, Level, Measured, Offer, OwnStage, Padding, Problem, Ranges,
    Size, Way, validate_measurement,
};
use std::cell::RefCell;
use std::rc::Rc;

/// The questions put to one leaf, in the order they were put.
type Asked = Rc<RefCell<Vec<Offer>>>;

/// What a leaf of the test host answers.
#[derive(Clone, Copy)]
enum Shape {
    /// Text that wraps: one line `width` wide and 20 high in unbounded
    /// room. In a narrower width it is that width, and a line for every
    /// stretch of that width its one line is cut into. In a wider one it
    /// is as on one line.
    Wraps { width: f32 },
    /// A native box whose every part fills its width, round `letters`
    /// letters of 10 by 20 that may break after any letter. In a width it
    /// is that wide, with as many letters on a line as the width holds,
    /// and one where it holds none. In unbounded room it answers no width
    /// at all, and the height it has at none: a line for each letter.
    OnlyFills { letters: f32 },
    /// One size, whatever it is offered.
    Stiff { width: f32, height: f32 },
    /// No size at all in a width, and 10 by 10 in unbounded room.
    Broken,
    /// A view that scrolls: no wider than `width`, and as high as it is
    /// offered up to `height`.
    Scrolls { width: f32, height: f32 },
    /// A native box that fills its width and cannot be narrower than
    /// `least`: 20 high, as wide as it is offered and no narrower than
    /// `least`, and in unbounded room as wide as that.
    FillsFrom { least: f32 },
    /// Text that wraps and has a shorter wording from `Strong`: as
    /// `Wraps`, with one line `width` wide below that level and `short`
    /// wide from it.
    Shortens { width: f32, short: f32 },
    /// A word that cannot be broken, with an abbreviation from `Strong`:
    /// `width` by 20 below that level whatever it is offered, and `short`
    /// by 20 from it.
    Abbreviates { width: f32, short: f32 },
}

/// A leaf of the test host: its shape, and the record of what it is asked.
struct Leaf {
    shape: Shape,
    asked: Asked,
}

struct Shapes;

impl Host for Shapes {
    type Leaf = Leaf;
    type Context = ();
    type Note = ();
    type Chrome = ();

    fn size(leaf: &Leaf, level: Level, _: &(), offer: Offer) -> Size {
        leaf.asked.borrow_mut().push(offer);
        let (Offer::NeededHeight(room) | Offer::OfferedHeight(room)) = offer;
        let wraps = |width: f32| {
            let wide = room.width.min(width);
            Size::new(wide, 20.0 * (width / wide).ceil())
        };
        match leaf.shape {
            Shape::Wraps { width } => wraps(width),
            Shape::Shortens { width, short } => {
                wraps(if level >= Level::Strong { short } else { width })
            }
            Shape::Abbreviates { width, short } => {
                Size::new(if level >= Level::Strong { short } else { width }, 20.0)
            }
            Shape::OnlyFills { letters } => {
                if room.width.is_finite() {
                    let on_a_line = (room.width / 10.0).floor().max(1.0);
                    Size::new(room.width, 20.0 * (letters / on_a_line).ceil())
                } else {
                    Size::new(0.0, 20.0 * letters)
                }
            }
            Shape::Stiff { width, height } => Size::new(width, height),
            Shape::Broken => {
                if room.width.is_finite() {
                    Size::new(f32::NAN, f32::NAN)
                } else {
                    Size::new(10.0, 10.0)
                }
            }
            Shape::Scrolls { width, height } => {
                Size::new(width.min(room.width), height.min(room.height))
            }
            Shape::FillsFrom { least } => Size::new(room.width.max(least), 20.0),
        }
    }
}

type Part = Child<'static, Shapes>;

/// What a test declares of a part.
type Declared = fn(Part) -> Part;

/// A measurement: the size preferred, then the least.
type Sizes = (Size, Size);

/// A leaf of `shape`, and the record of what it is asked.
fn leaf(shape: Shape) -> (Part, Asked) {
    let asked: Asked = Rc::default();
    let leaf = Leaf {
        shape,
        asked: asked.clone(),
    };
    (Child::leaf(leaf), asked)
}

/// A text 100 wide on its one line of 20.
const WRAPS: Shape = Shape::Wraps { width: 100.0 };

/// Twelve letters in a box that only fills: no width, and 240 high at
/// none.
const ONLY_FILLS: Shape = Shape::OnlyFills { letters: 12.0 };

/// What `declared` makes of a leaf of `shape`: the size it prefers, its
/// least size, and the widths it was asked its height in after the first
/// question, which is always the one with no room.
fn measured(shape: Shape, declared: impl Fn(Part) -> Part) -> (Size, Size, Vec<f32>) {
    let (part, asked) = leaf(shape);
    let measured = declared(part).query(Level::Preferred, &());
    let asked = asked.borrow();
    assert_eq!(asked.first(), Some(&Offer::NeededHeight(Size::INFINITE)));
    let widths = asked
        .iter()
        .skip(1)
        .map(|offer| match offer {
            Offer::NeededHeight(room) if room.height == f32::INFINITY => room.width,
            other => panic!("a leaf is measured by the height it needs, and was asked {other:?}"),
        })
        .collect();
    (measured.preferred, measured.minimum, widths)
}

fn size(width: f32, height: f32) -> Size {
    Size::new(width, height)
}

/// Whether `measured` is the engine's one value for a part that has no
/// valid size: none of its four numbers is a number.
fn no_size(measured: Measured) -> bool {
    [
        measured.preferred.width,
        measured.preferred.height,
        measured.minimum.width,
        measured.minimum.height,
    ]
    .into_iter()
    .all(f32::is_nan)
}

// With nothing declared a leaf is what it answered with no room, and is
// asked nothing else: also a leaf that answered no width at all, since
// nothing has said how wide it is. Growth says how it shares room and not
// how wide it is, and a floor is never more than what a leaf prefers, so
// neither gives it a width.
#[test]
fn a_leaf_with_no_width_declared_is_as_it_answered() {
    let none: Vec<f32> = Vec::new();
    assert_eq!(
        measured(WRAPS, |part| part),
        (size(100.0, 20.0), size(100.0, 20.0), none.clone())
    );
    for declared in [
        (|part| part) as fn(Part) -> Part,
        |part| part.grow(1.0),
        |part| part.shrinks_to(|_, _| 60.0),
        |part| part.shrinks_to(|_, _| 60.0).grow(1.0),
    ] {
        assert_eq!(
            measured(ONLY_FILLS, declared),
            (size(0.0, 240.0), size(0.0, 240.0), none.clone())
        );
    }
    // A floor moves the least width of a leaf that has a width, and
    // leaves what it prefers, so its heights are as it answered.
    assert_eq!(
        measured(WRAPS, |part| part.shrinks_to(|_, _| 40.0)),
        (size(100.0, 20.0), size(40.0, 20.0), none)
    );
}

// The older least width is what a leaf prefers where it is more than the
// leaf answered, and the leaf is asked its height there. This is the
// kit's menu: a card that only fills, 240 high at no width, measures two
// lines at the 60 it is declared to be.
#[test]
fn the_older_least_width_gives_a_leaf_the_height_it_has_there() {
    assert_eq!(
        measured(ONLY_FILLS, |part| part.minimum_width(|_, _| 60.0)),
        (size(60.0, 40.0), size(60.0, 40.0), vec![60.0])
    );
    // A text raised to more than its line is asked there too, and is as
    // high as on its line.
    assert_eq!(
        measured(WRAPS, |part| part.minimum_width(|_, _| 150.0)),
        (size(150.0, 20.0), size(150.0, 20.0), vec![150.0])
    );
    // Below what the leaf prefers it is the least width only: the leaf
    // prefers what it did, and is not asked.
    assert_eq!(
        measured(WRAPS, |part| part.minimum_width(|_, _| 60.0)),
        (size(100.0, 20.0), size(60.0, 20.0), vec![])
    );
}

// A preferred width, which is never below the least width, is asked for
// where it is another width than the leaf preferred before.
#[test]
fn a_preferred_width_gives_a_leaf_the_height_it_has_there() {
    // Twelve letters in 120 are one line. The least height is no more
    // than the preferred one.
    assert_eq!(
        measured(ONLY_FILLS, |part| part.preferred_width(120.0)),
        (size(120.0, 20.0), size(0.0, 20.0), vec![120.0])
    );
    // A text that may be 40 wide and prefers 50 is two lines there.
    assert_eq!(
        measured(WRAPS, |part| part
            .minimum_width(|_, _| 40.0)
            .preferred_width(50.0)),
        (size(50.0, 40.0), size(40.0, 20.0), vec![50.0])
    );
    assert_eq!(
        measured(WRAPS, |part| part.preferred_width(200.0)),
        (size(200.0, 20.0), size(100.0, 20.0), vec![200.0])
    );
    // Below a least width that is the leaf's own it changes nothing.
    assert_eq!(
        measured(WRAPS, |part| part.preferred_width(50.0)),
        (size(100.0, 20.0), size(100.0, 20.0), vec![])
    );
    // Each declaration that gives the leaf another width is asked for:
    // the older least width at 60, and then the preferred width at 120.
    assert_eq!(
        measured(ONLY_FILLS, |part| part
            .minimum_width(|_, _| 60.0)
            .preferred_width(120.0)),
        (size(120.0, 20.0), size(60.0, 20.0), vec![60.0, 120.0])
    );
}

// A cap below what a leaf prefers is what it prefers, and the leaf is
// asked its height there, with a floor or without. A capped leaf is never
// given more width than its cap, so its height there is the least it has:
// its least and its preferred height are the same.
#[test]
fn a_cap_gives_a_leaf_the_height_it_has_there() {
    assert_eq!(
        measured(WRAPS, |part| part.cap_width(50.0)),
        (size(50.0, 40.0), size(50.0, 40.0), vec![50.0])
    );
    // With a floor it may be narrower than its cap, and higher there,
    // which is asked when it is planned; its least height is still the
    // one at its cap.
    assert_eq!(
        measured(WRAPS, |part| part.shrinks_to(|_, _| 40.0).cap_width(50.0)),
        (size(50.0, 40.0), size(40.0, 40.0), vec![50.0])
    );
    // A cap above what the leaf prefers leaves what it prefers. The leaf
    // is asked once, at the cap, for its least height
    // (`a_leafs_least_height_is_its_height_at_the_greatest_width_it_may_be_given`):
    // a text on its line is as high there, and twelve letters that are
    // 240 high at no width are one line at 150.
    assert_eq!(
        measured(WRAPS, |part| part.cap_width(150.0)),
        (size(100.0, 20.0), size(100.0, 20.0), vec![150.0])
    );
    assert_eq!(
        measured(ONLY_FILLS, |part| part.cap_width(150.0)),
        (size(0.0, 240.0), size(0.0, 20.0), vec![150.0])
    );
    // After the older least width: 60 wide and two lines, and under a
    // cap of 40, three lines, least and preferred.
    assert_eq!(
        measured(ONLY_FILLS, |part| part
            .minimum_width(|_, _| 60.0)
            .cap_width(40.0)),
        (size(40.0, 60.0), size(40.0, 60.0), vec![60.0, 40.0])
    );
}

// Rounding a width up to whole pixels gives a leaf another width to
// prefer wherever it moves the width, and the leaf is asked its height
// there, as after every other declaration that does: the height it
// measures is the height it has at the width it measures.
//
// A text 100 wide on its line of 20, which may be 10 wide and prefers
// 49.5, is three lines at 49.5 and two at the 50 that rounding makes of
// it. It is 50 by 40. Under a cap of 50 it prefers exactly its cap, and
// the height it has there, which is its least height too, is the 40. A
// fixed height of 30 round it is raised to that and no further.
#[test]
fn rounding_gives_a_leaf_the_height_it_has_at_the_width_it_has() {
    let text = |part: Part| {
        part.minimum_width(|_, _| 10.0)
            .preferred_width(49.5)
            .round_width_up()
    };
    let fixed = text(leaf(WRAPS).0)
        .cap_width(50.0)
        .fixed_dimensions(None, Some(30.0))
        .query(Level::Preferred, &());
    assert_eq!(
        (
            measured(WRAPS, text),
            measured(WRAPS, |part| text(part).cap_width(50.0)),
            (fixed.preferred.height, fixed.minimum.height),
        ),
        (
            (size(50.0, 40.0), size(10.0, 20.0), vec![49.5, 50.0]),
            (size(50.0, 40.0), size(10.0, 40.0), vec![49.5, 50.0]),
            (40.0, 40.0),
        )
    );
    // A width that rounding moves by less than a pixel is another width
    // all the same: the leaf is asked at the whole one.
    assert_eq!(
        measured(Shape::Wraps { width: 99.5 }, Part::round_width_up),
        (size(100.0, 20.0), size(100.0, 20.0), vec![100.0])
    );
    // A width that is whole already is not moved, and nothing is asked.
    assert_eq!(
        measured(WRAPS, Part::round_width_up),
        (size(100.0, 20.0), size(100.0, 20.0), vec![])
    );
    // A preferred width is never below the least width, which for a leaf
    // with none declared is what it answered: so the same text with no
    // least width prefers its 100, and rounding moves nothing.
    assert_eq!(
        measured(WRAPS, |part| part.preferred_width(49.5).round_width_up()),
        (size(100.0, 20.0), size(100.0, 20.0), vec![])
    );
}

// A leaf's least height is its height at the greatest width it may be
// given (`Child::query`). A text that may be 40 wide and prefers 50 is two
// lines at 50 and one on its line of 100. With no cap it may be given any
// width, and its least height is the one line. Under a cap the greatest
// width is the cap: at 50, where it is not asked again and its least
// height is the two lines it prefers; at 45, where it is asked and is
// three lines; and at 80, more than it prefers, where it is asked once
// more and is two lines, since its one line needs 100.
#[test]
fn a_leafs_least_height_is_its_height_at_the_greatest_width_it_may_be_given() {
    let narrowed = |part: Part| part.minimum_width(|_, _| 40.0).preferred_width(50.0);
    assert_eq!(
        measured(WRAPS, narrowed),
        (size(50.0, 40.0), size(40.0, 20.0), vec![50.0])
    );
    assert_eq!(
        measured(WRAPS, |part| narrowed(part).cap_width(50.0)),
        (size(50.0, 40.0), size(40.0, 40.0), vec![50.0])
    );
    assert_eq!(
        measured(WRAPS, |part| narrowed(part).cap_width(45.0)),
        (size(45.0, 60.0), size(40.0, 60.0), vec![50.0, 45.0])
    );
    assert_eq!(
        measured(WRAPS, |part| narrowed(part).cap_width(80.0)),
        (size(50.0, 40.0), size(40.0, 40.0), vec![50.0, 80.0])
    );
    // It is the height at the cap also where that is lower than the
    // lowest the leaf has answered: twelve letters that only fill are two
    // lines at the 60 they are declared to be, and one line at their cap
    // of 150.
    let filling = |part: Part| part.minimum_width(|_, _| 60.0).cap_width(150.0);
    assert_eq!(
        measured(ONLY_FILLS, filling),
        (size(60.0, 40.0), size(60.0, 20.0), vec![60.0, 150.0])
    );
    // A leaf that has no size at its cap is invalid, though it prefers
    // less than the cap and is as it answered without it.
    let (_, least, asked) = measured(Shape::Broken, |part| part.cap_width(50.0));
    assert!(least.width.is_nan());
    assert_eq!(asked, [50.0]);

    // The one reader of a least height is a fixed height, which is no
    // less than it: round the text capped at what it prefers it is raised
    // to the two lines the text needs, and round the text with no cap it
    // stands.
    let planned = |part: Part, width: f32| {
        part.fixed_dimensions(None, Some(30.0))
            .query_at(Level::Preferred, &(), Size::new(width, 500.0))
            .map(|plan| plan.size())
    };
    assert_eq!(
        planned(leaf(WRAPS).0.cap_width(50.0), 900.0),
        Ok(size(50.0, 40.0))
    );
    assert_eq!(planned(leaf(WRAPS).0, 900.0), Ok(size(100.0, 30.0)));
    // Round the text capped above what it prefers the fixed height is
    // raised to the two lines too, so there is a width it is planned in:
    // the 50 it prefers. With the one line of its height in unbounded
    // room as its least height, the fixed 30 stood and no width held it.
    assert_eq!(
        planned(narrowed(leaf(WRAPS).0).cap_width(80.0), 900.0),
        Ok(size(50.0, 40.0))
    );
    // Round the letters the fixed height stands at 30, and holds them
    // where they are given the 150 of their cap; at the 60 they prefer
    // they are two lines, which it does not hold. A least height says
    // what the leaf can be, not what it is at the width it is given.
    assert_eq!(
        planned(filling(leaf(ONLY_FILLS).0).grow(1.0), 900.0),
        Ok(size(150.0, 30.0))
    );
    assert_eq!(
        planned(filling(leaf(ONLY_FILLS).0), 900.0),
        Err(AllocationError::NoFit {
            required: 40.0,
            available: 30.0
        })
    );
}

/// The measurement that replaces a leaf's in the two tests below: it
/// prefers 60 by 50 and can be 30 by 10.
const REPLACEMENT: Measured = Measured {
    preferred: Size::new(60.0, 50.0),
    minimum: Size::new(30.0, 10.0),
};

/// What `declared` makes of a leaf of `shape` after its measurement is
/// replaced by `REPLACEMENT`, and every question put to its view.
fn replaced(shape: Shape, declared: Declared) -> (Measured, Vec<Offer>) {
    let (part, asked) = leaf(shape);
    let part = declared(part.with_measurement(|_, _| REPLACEMENT));
    let measured = part.query(Level::Preferred, &());
    let asked = asked.borrow().clone();
    (measured, asked)
}

/// The question of a leaf's height in `width`.
fn at(width: f32) -> Offer {
    Offer::NeededHeight(size(width, f32::INFINITY))
}

// A leaf whose measurement its caller replaced is not asked for it: the
// replacement is its measurement whole, and nothing is put to its view,
// not the first question either. Here it is a text 100 wide on its one
// line.
//
// A cap leaves the replacement whole while it gives the leaf no other
// width: a cap above what the replacement prefers, and a cap of exactly
// that width, where a leaf that was asked has one height, least and
// preferred. The least height is the caller's, since no height here is
// the view's.
#[test]
fn a_leaf_whose_measurement_was_replaced_is_not_asked_and_is_whole_under_a_cap() {
    let whole: [(&str, Declared); 5] = [
        ("nothing after", |part| part),
        ("a cap above what it prefers", |part| part.cap_width(80.0)),
        ("a cap of exactly what it prefers", |part| {
            part.cap_width(60.0)
        }),
        ("the width it prefers, declared again", |part| {
            part.preferred_width(60.0).cap_width(60.0)
        }),
        ("growth", |part| part.grow(1.0).cap_width(60.0)),
    ];
    for (name, declared) in whole {
        assert_eq!(
            replaced(WRAPS, declared),
            (REPLACEMENT, Vec::new()),
            "{name}"
        );
    }
    // A floor moves its least width and gives it no other width to
    // prefer, as of any leaf.
    let floored = Measured {
        preferred: size(60.0, 50.0),
        minimum: size(20.0, 10.0),
    };
    assert_eq!(
        replaced(WRAPS, |part| part.shrinks_to(|_, _| 20.0).cap_width(60.0)),
        (floored, Vec::new())
    );
}

// A declaration after the replacement that gives the leaf another width
// asks its view the height there, and from then on it is as any leaf: it
// prefers the height answered, its least height is the lower of the
// replacement's and that, and under a cap its height at the cap, for which
// it is asked where it prefers less.
#[test]
fn a_replaced_leaf_given_another_width_after_is_asked_as_any_leaf() {
    let of = |preferred: Size, minimum: Size| Measured { preferred, minimum };
    // The text is two lines at 50 and at 70.
    assert_eq!(
        replaced(WRAPS, |part| part.preferred_width(50.0)),
        (of(size(50.0, 40.0), size(30.0, 10.0)), vec![at(50.0)])
    );
    assert_eq!(
        replaced(WRAPS, |part| part.minimum_width(|_, _| 70.0)),
        (of(size(70.0, 40.0), size(70.0, 10.0)), vec![at(70.0)])
    );
    // A cap below what the replacement prefers is such a declaration:
    // three lines at 40, its one height there.
    assert_eq!(
        replaced(WRAPS, |part| part.cap_width(40.0)),
        (of(size(40.0, 60.0), size(30.0, 60.0)), vec![at(40.0)])
    );
    // Asked at a width, and then capped: at that width, where its least
    // height is the height it prefers, and above it, where it is asked
    // at the cap as any leaf that prefers less than its cap. The text is
    // two lines at 80 too.
    assert_eq!(
        replaced(WRAPS, |part| part.preferred_width(50.0).cap_width(50.0)),
        (of(size(50.0, 40.0), size(30.0, 40.0)), vec![at(50.0)])
    );
    assert_eq!(
        replaced(WRAPS, |part| part.preferred_width(50.0).cap_width(80.0)),
        (
            of(size(50.0, 40.0), size(30.0, 40.0)),
            vec![at(50.0), at(80.0)]
        )
    );
    // And a view that cannot be the width given after is no size, as of
    // any leaf: a word 100 wide given 50 to prefer.
    let word = Shape::Stiff {
        width: 100.0,
        height: 20.0,
    };
    let (measured, asked) = replaced(word, |part| part.preferred_width(50.0));
    assert!(no_size(measured));
    assert_eq!(asked, [at(50.0)]);
}

// A leaf that answers wider than the width declared for it, or no size
// there, is no size: the part is invalid, and so is whatever is planned
// with it. It is one rule with a leaf that has no width of its own
// (`a_leaf_with_no_width_of_its_own_is_measured_at_its_floor_or_cap`,
// `tests/floor.rs`).
#[test]
fn a_leaf_that_answers_wider_than_the_width_declared_for_it_is_invalid() {
    const STIFF: Shape = Shape::Stiff {
        width: 300.0,
        height: 20.0,
    };
    let invalid = |shape: Shape, declared: fn(Part) -> Part| {
        let (least, room) = (measured(shape, declared).1.width, Size::new(900.0, 500.0));
        let plan = declared(leaf(shape).0).query_at(Level::Preferred, &(), room);
        assert_eq!(plan.err(), Some(AllocationError::InvalidInput));
        least.is_nan()
    };
    assert!(invalid(STIFF, |part| part.cap_width(150.0)));
    assert!(invalid(STIFF, |part| part
        .minimum_width(|_, _| 100.0)
        .preferred_width(200.0)));
    assert!(invalid(Shape::Broken, |part| part.cap_width(5.0)));
    assert!(invalid(Shape::Broken, |part| part.minimum_width(|_, _| 50.0)));
    // In a declared width it can be, it is as any leaf: a cap of its own
    // width leaves it, and under a least width above its own it stands in
    // that width.
    assert_eq!(
        measured(STIFF, |part| part.cap_width(300.0)),
        (size(300.0, 20.0), size(300.0, 20.0), vec![])
    );
    assert_eq!(
        measured(STIFF, |part| part.minimum_width(|_, _| 400.0)),
        (size(400.0, 20.0), size(400.0, 20.0), vec![400.0])
    );
    // A part made of parts is not asked anything: a cap below what its
    // parts need gives way (`tests/floor.rs`), and its leaf is as it
    // answered.
    let (stiff, asked) = leaf(STIFF);
    let column = Child::column(vec![stiff], 0.0).cap_width(150.0);
    let measured = column.query(Level::Preferred, &());
    assert_eq!(measured.preferred, size(300.0, 20.0));
    assert_eq!(asked.borrow().len(), 1);
}

// A leaf that is no size is the one value, `Measured::INVALID`: none of
// its four numbers is a number. So it is no size whichever of them its
// holder reads, and a part that shares no room (weight 0), whose holder
// reads the width it prefers in place of its least, is refused as one
// that shares is. Nothing that holds it has a plan while it is shown:
// here in a room of 900 by 500, far wider than the leaf.
#[test]
fn a_leaf_that_is_no_size_has_no_plan_whatever_its_weight_and_whatever_holds_it() {
    let room = Size::new(900.0, 500.0);
    let padding = Padding {
        left: 5.0,
        right: 5.0,
        top: 5.0,
        bottom: 5.0,
    };
    let small = || {
        let shape = Shape::Stiff {
            width: 40.0,
            height: 20.0,
        };
        leaf(shape).0
    };
    for weight in [0.0, 1.0] {
        // A word 300 wide under a cap of 160.
        let stiff = || {
            let shape = Shape::Stiff {
                width: 300.0,
                height: 20.0,
            };
            leaf(shape).0.weight(weight).cap_width(160.0)
        };
        let scroller = |way: Way| Child::scroller(stiff(), way, Ranges::from(|_, _, _| 10.0));
        let own = |earlier: Part, last: Part| {
            Child::own_root(vec![OwnStage::given(earlier)], OwnStage::given(last))
        };
        // Each holder, and whether its own measurement is no valid size:
        // every one but the last, round which the engine puts a column
        // that is given a height.
        let holders: [(&str, Part, bool); 15] = [
            ("alone", stiff(), true),
            ("a row", Child::row(vec![small(), stiff()], 0.0), true),
            (
                "a row from the top",
                Child::row_top(vec![small(), stiff()], 0.0),
                true,
            ),
            ("a column", Child::column(vec![small(), stiff()], 0.0), true),
            ("a wrap", Child::wrap(vec![small(), stiff()], 0.0), true),
            (
                "a frame",
                Child::frame(stiff(), padding, (), Edge::NotSeen),
                true,
            ),
            (
                "a frame that grows",
                Child::frame(stiff(), padding, (), Edge::NotSeen).grow(1.0),
                true,
            ),
            (
                "a frame round the leaf growing",
                Child::frame(stiff().grow(1.0), padding, (), Edge::NotSeen),
                true,
            ),
            ("a scroller", scroller(Way::Down), true),
            ("a scroller sideways", scroller(Way::Sideways), true),
            (
                "a family of forms",
                Child::forms((Level::Preferred, stiff()), Vec::new()),
                true,
            ),
            ("an own root's first stage", own(stiff(), small()), true),
            ("an own root's last stage", own(small(), stiff()), true),
            ("filling its width", stiff().fill_width(), true),
            (
                "a fixed height",
                stiff().fixed_dimensions(None, Some(30.0)),
                false,
            ),
        ];
        for (name, holder, measures_as_none) in holders {
            let at = format!("{name}, weight {weight}");
            assert_eq!(
                holder.query_at(Level::Preferred, &(), room).err(),
                Some(AllocationError::InvalidInput),
                "{at}"
            );
            if measures_as_none {
                assert!(
                    validate_measurement(holder.query(Level::Preferred, &())).is_err(),
                    "{at}"
                );
            }
        }
        assert!(
            no_size(stiff().query(Level::Preferred, &())),
            "weight {weight}"
        );
        // An own root passes over a stage that is neither its first nor
        // its last: it measures neither, and shows the first that fits.
        let passed_over = Child::own_root(
            vec![OwnStage::given(small()), OwnStage::given(stiff())],
            OwnStage::given(small()),
        );
        assert!(
            passed_over.query_at(Level::Preferred, &(), room).is_ok(),
            "weight {weight}"
        );
    }
}

// What holds a part that is no size is no size, and what holds that
// holder need not be (`Child::query`). A row adds its parts' widths and
// takes the largest of their heights, and a column does the reverse, where
// a number that is none is passed over. So a column round the leaf has
// widths and no heights, and a row round that column has every number: it
// adds the column's widths and takes the largest of heights. A row in a
// column is the same turned round. Such a part measures as a size and is
// refused when its parts are planned.
//
// An own root is therefore not refused with such a stage, as it is with a
// stage that is no size: as its first stage the own root passes it over
// to the stage after, and as its last it is not come to while an earlier
// stage fits.
#[test]
fn what_holds_the_holder_of_a_leaf_that_is_no_size_may_measure_as_a_size() {
    let room = Size::new(900.0, 500.0);
    let small = || {
        let shape = Shape::Stiff {
            width: 40.0,
            height: 20.0,
        };
        leaf(shape).0
    };
    // A word 300 wide under a cap of 160.
    let stiff = || {
        let shape = Shape::Stiff {
            width: 300.0,
            height: 20.0,
        };
        leaf(shape).0.cap_width(160.0)
    };
    let own = |earlier: Part, last: Part| {
        Child::own_root(vec![OwnStage::given(earlier)], OwnStage::given(last))
    };
    let column_in_a_row = || {
        let column = Child::column(vec![small(), stiff()], 0.0);
        Child::row(vec![small(), column], 0.0)
    };
    let row_in_a_column = || {
        let row = Child::row(vec![small(), stiff()], 0.0);
        Child::column(vec![small(), row], 0.0)
    };
    let nested: [(&str, &dyn Fn() -> Part); 2] = [
        ("a column in a row", &column_in_a_row),
        ("a row in a column", &row_in_a_column),
    ];
    for (name, part) in nested {
        let measured = part().query(Level::Preferred, &());
        assert!(
            validate_measurement(measured).is_ok(),
            "{name}: {measured:?}"
        );
        assert_eq!(
            part().query_at(Level::Preferred, &(), room).err(),
            Some(AllocationError::InvalidInput),
            "{name}"
        );
        // The own root shows the stage of the one small box, 40 by 20.
        for (place, own_root) in [
            ("first", own(part(), small())),
            ("last", own(small(), part())),
        ] {
            let plan = own_root.query_at(Level::Preferred, &(), room);
            assert!(plan.is_ok(), "{name} as an own root's {place} stage");
        }
    }
    // One holder in, the same leaf makes the stage no size, and the own
    // root is refused with it wherever the stage is
    // (`a_leaf_that_is_no_size_has_no_plan_whatever_its_weight_and_whatever_holds_it`
    // holds it for the leaf alone).
    let row = || Child::row(vec![small(), stiff()], 0.0);
    for (place, own_root) in [
        ("first", own(row(), small())),
        ("last", own(small(), row())),
    ] {
        assert_eq!(
            own_root.query_at(Level::Preferred, &(), room).err(),
            Some(AllocationError::InvalidInput),
            "a row as an own root's {place} stage"
        );
    }
}

// A leaf that is no size stays none whatever is declared after: a
// declaration changes a size and makes none. Were the mark one number of
// the four, a later declaration that wrote that number would make the
// leaf a size again.
#[test]
fn a_leaf_that_is_no_size_stays_none_whatever_is_declared_after() {
    const STIFF: Shape = Shape::Stiff {
        width: 300.0,
        height: 20.0,
    };
    // Three ways to no size by something declared: a width the view
    // cannot be (200, where it is 300); a preferred width that is no
    // length; an older least width that is none.
    let starts: [(&str, Declared); 3] = [
        ("a width it cannot be", |part| {
            part.minimum_width(|_, _| 100.0).preferred_width(200.0)
        }),
        ("a preferred width that is none", |part| {
            part.preferred_width(f32::NAN)
        }),
        ("a least width that is none", |part| {
            part.minimum_width(|_, _| f32::NAN)
        }),
    ];
    // What is declared after, and whether the part is still the one
    // value: all but the last, where the engine puts a column round the
    // part and gives the column its lengths.
    let laters: [(&str, Declared, bool); 8] = [
        (
            "an older least width",
            |part| part.minimum_width(|_, _| 50.0),
            true,
        ),
        (
            "a preferred width",
            |part| part.preferred_width(400.0),
            true,
        ),
        ("rounding", |part| part.round_width_up(), true),
        ("a floor", |part| part.shrinks_to(|_, _| 50.0), true),
        ("a cap", |part| part.cap_width(500.0), true),
        ("a cap it is wider than", |part| part.cap_width(100.0), true),
        ("growth", |part| part.grow(1.0), true),
        (
            "fixed lengths",
            |part| part.fixed_dimensions(Some(400.0), Some(30.0)),
            false,
        ),
    ];
    for (start, started) in starts {
        for (later, declared, one_value) in laters {
            let at = format!("{start}, then {later}");
            let part = || declared(started(leaf(STIFF).0));
            assert_eq!(
                part()
                    .query_at(Level::Preferred, &(), Size::new(900.0, 500.0))
                    .err(),
                Some(AllocationError::InvalidInput),
                "{at}"
            );
            if one_value {
                assert!(no_size(part().query(Level::Preferred, &())), "{at}");
            }
        }
        assert!(
            no_size(started(leaf(STIFF).0).query(Level::Preferred, &())),
            "{start}"
        );
    }
    // A replacement is not a declaration after: it is the measurement, in
    // place of everything before it (`Child::with_measurement`).
    let replaced = starts[0].1(leaf(STIFF).0).with_measurement(|_, _| Measured {
        preferred: size(300.0, 20.0),
        minimum: size(300.0, 20.0),
    });
    assert_eq!(
        replaced.query(Level::Preferred, &()).preferred,
        size(300.0, 20.0)
    );
}

// A leaf's answer is made one value where it enters. A view that answers
// a number that is no number, or a negative one, in its width or in its
// height, has no size, and neither has a part whose caller replaced its
// measurement with such numbers in any of the four: it is the one value,
// and not the numbers it answered with one of them wrong, so no
// declaration after makes a size of it.
//
// The view here answers no width and a height of 20. A width preferred of
// 50 and then a least width of 30 each write a width, and between them
// they made a part 50 by 20 that can be 30 wide; a replacement of the
// same numbers likewise; and a column round the leaf alone, which takes
// the largest of its parts' widths and passes a number that is none over,
// measured 0 by 20.
#[test]
fn a_leafs_answer_with_a_number_that_is_none_is_no_size() {
    let none = || {
        leaf(Shape::Stiff {
            width: f32::NAN,
            height: 20.0,
        })
        .0
    };
    let measured = |part: Part| part.query(Level::Preferred, &());
    let declared = |part: Part| part.preferred_width(50.0).minimum_width(|_, _| 30.0);
    // Every case is run, and those that are a size are listed together.
    let mut sizes_found = Vec::new();
    let mut check = |what: String, part: Part| {
        let measured = measured(part);
        if !no_size(measured) {
            sizes_found.push((what, measured));
        }
    };
    check("the view answers no width".into(), none());
    check(
        "the view answers no width, with widths declared after".into(),
        declared(none()),
    );
    // A replacement of the same numbers, and then of each of the four
    // numbers wrong in turn, not a number and negative.
    let replaced = |sizes: [f32; 4]| {
        leaf(Shape::Stiff {
            width: 100.0,
            height: 20.0,
        })
        .0
        .with_measurement(move |_, _| Measured {
            preferred: size(sizes[0], sizes[1]),
            minimum: size(sizes[2], sizes[3]),
        })
    };
    check(
        "a replacement of no width, with widths declared after".into(),
        declared(replaced([f32::NAN, 20.0, f32::NAN, 20.0])),
    );
    for wrong in [f32::NAN, -1.0] {
        for at in 0..4 {
            let mut sizes = [100.0, 20.0, 100.0, 20.0];
            sizes[at] = wrong;
            check(
                format!("a replacement with {wrong} at {at}"),
                replaced(sizes),
            );
            check(
                format!("a replacement with {wrong} at {at}, with widths declared after"),
                declared(replaced(sizes)),
            );
        }
        // The view's own answer, wrong in its width and in its height.
        for (width, height) in [(wrong, 20.0), (100.0, wrong)] {
            let part = || leaf(Shape::Stiff { width, height }).0;
            check(format!("the view answers {width} by {height}"), part());
            check(
                format!("the view answers {width} by {height}, with widths declared after"),
                declared(part()),
            );
        }
    }
    // A leaf that takes a range of heights, whose view answers no width:
    // no size too, and not its floor beside the view's numbers.
    let ranged: Part = Child::ranged_leaf(
        Leaf {
            shape: Shape::Stiff {
                width: f32::NAN,
                height: 20.0,
            },
            asked: Rc::default(),
        },
        |_, _, _| Size::new(80.0, 10.0),
    );
    check(
        "a leaf that ranges, whose view answers no width".into(),
        ranged,
    );
    // A column round the leaf alone is no valid size: its height, which
    // it adds up, is none.
    let column = measured(Child::column(vec![none()], 0.0));
    assert!(validate_measurement(column).is_err(), "{column:?}");
    assert!(column.preferred.height.is_nan(), "{column:?}");
    assert_eq!(sizes_found, Vec::new());
    // An unbounded number is not one of these: it says that the part
    // fills, and it stays as it was said.
    let fills = measured(replaced([f32::INFINITY, 20.0, 0.0, 20.0]));
    assert_eq!(fills.preferred, size(f32::INFINITY, 20.0));
    let unbounded = leaf(Shape::Stiff {
        width: f32::INFINITY,
        height: 20.0,
    })
    .0;
    assert_eq!(measured(unbounded).preferred, size(f32::INFINITY, 20.0));
}

// A leaf that takes a range of heights keeps the floor its caller
// measured, and wants what its content needs in the width declared, where
// that is more than the floor. Where it grows it is a boundary, which
// measures as its floor and whose content is not asked.
#[test]
fn a_leaf_that_takes_a_range_of_heights_keeps_its_floor() {
    let ranged = |shape: Shape| {
        let asked: Asked = Rc::default();
        let leaf = Leaf {
            shape,
            asked: asked.clone(),
        };
        let part: Part = Child::ranged_leaf(leaf, |_, _, _| Size::new(80.0, 40.0));
        (part, asked)
    };
    let scrolls = Shape::Scrolls {
        width: 300.0,
        height: 500.0,
    };
    // Its content is 300 by 500. Capped at 120 it is asked there, and
    // answers as wide as it was asked and all of its height.
    let (part, asked) = ranged(scrolls);
    let measured = part.cap_width(120.0).query(Level::Preferred, &());
    assert_eq!(measured.preferred, size(120.0, 500.0));
    assert_eq!(measured.minimum, size(80.0, 40.0));
    assert_eq!(
        asked.borrow().last(),
        Some(&Offer::NeededHeight(Size::new(120.0, f32::INFINITY)))
    );
    // Content that has no size in a width makes it invalid there, as it
    // does a leaf of one height.
    let (part, _) = ranged(Shape::Broken);
    let measured = part.preferred_width(120.0).query(Level::Preferred, &());
    assert!(measured.minimum.width.is_nan());
    // Growing in height it is a boundary: it measures as its floor in
    // height, and the same content is not asked in the width declared.
    let (part, asked) = ranged(Shape::Broken);
    let measured = part
        .grow_height(1.0)
        .preferred_width(120.0)
        .query(Level::Preferred, &());
    assert_eq!(measured.preferred, size(120.0, 40.0));
    assert_eq!(measured.minimum, size(80.0, 40.0));
    assert!(
        asked
            .borrow()
            .iter()
            .all(|offer| *offer == Offer::NeededHeight(Size::INFINITE))
    );
}

// The same leaf, where its view fills whatever height it is given: it
// needs no height of its own, so it prefers its floor's, at the width it
// answers and at every width declared for it. The 80 by 40 of its floor is
// first tried on its view, since its view has no height to measure.
#[test]
fn a_leaf_that_takes_a_range_of_heights_and_fills_its_height_prefers_its_floor() {
    let fills = || {
        let asked: Asked = Rc::default();
        let leaf = Leaf {
            shape: Shape::Scrolls {
                width: 300.0,
                height: f32::INFINITY,
            },
            asked: asked.clone(),
        };
        let part: Part = Child::ranged_leaf(leaf, |_, _, _| Size::new(80.0, 40.0));
        (part, asked)
    };
    let unbounded = |width: f32| Offer::NeededHeight(Size::new(width, f32::INFINITY));
    // With nothing declared: as wide as its view answers, as high as its
    // floor.
    let (part, asked) = fills();
    let measured = part.query(Level::Preferred, &());
    assert_eq!(
        (measured.preferred, measured.minimum),
        (size(300.0, 40.0), size(80.0, 40.0))
    );
    assert_eq!(
        *asked.borrow(),
        [
            unbounded(f32::INFINITY),
            Offer::OfferedHeight(size(80.0, 40.0))
        ]
    );
    // Under a cap, and with a preferred width, it is asked in that width,
    // answers no height there either, and prefers its floor's.
    let declared: [(Declared, f32); 2] = [
        (|part| part.cap_width(120.0), 120.0),
        (|part| part.preferred_width(200.0), 200.0),
    ];
    for (declare, width) in declared {
        let (part, asked) = fills();
        let measured = declare(part).query(Level::Preferred, &());
        assert_eq!(
            (measured.preferred, measured.minimum),
            (size(width, 40.0), size(80.0, 40.0)),
            "{width}"
        );
        assert_eq!(asked.borrow().last(), Some(&unbounded(width)), "{width}");
    }
    // Planned where it does not grow it is that: its floor's height in a
    // room of 300. Growing in height it takes the room's.
    let planned = |part: Part| {
        part.query_at(Level::Preferred, &(), Size::new(500.0, 300.0))
            .map(|plan| plan.size())
    };
    assert_eq!(planned(fills().0), Ok(size(300.0, 40.0)));
    assert_eq!(planned(fills().0.grow_height(1.0)), Ok(size(300.0, 300.0)));
}

// A leaf is asked at the level it is measured at, every time it is asked:
// with no room, in a width declared for it, and at its cap. The text here
// is 100 wide on its line and has a wording 60 wide from `Strong`, so each
// number below is another at `Strong` than below it, and a question put
// at another level than the one measured would show in it.
#[test]
fn a_leaf_is_asked_at_the_level_it_is_measured_at() {
    let shortens = Shape::Shortens {
        width: 100.0,
        short: 60.0,
    };
    let at = |level: Level, declared: Declared| -> Sizes {
        let measured = declared(leaf(shortens).0).query(level, &());
        (measured.preferred, measured.minimum)
    };
    fn narrowed(part: Part) -> Part {
        part.minimum_width(|_, _| 20.0).preferred_width(30.0)
    }
    let cases: [(Declared, [Sizes; 2]); 5] = [
        // With no room: its one line.
        (
            |part| part,
            [
                (size(100.0, 20.0), size(100.0, 20.0)),
                (size(60.0, 20.0), size(60.0, 20.0)),
            ],
        ),
        // In a width declared for it: 30, where the longer wording is
        // four lines and the shorter two.
        (
            narrowed,
            [
                (size(30.0, 80.0), size(20.0, 20.0)),
                (size(30.0, 40.0), size(20.0, 20.0)),
            ],
        ),
        // At a cap above that, for its least height: 60, where the longer
        // wording is two lines and the shorter one.
        (
            |part| narrowed(part).cap_width(60.0),
            [
                (size(30.0, 80.0), size(20.0, 40.0)),
                (size(30.0, 40.0), size(20.0, 20.0)),
            ],
        ),
        // At a cap below what it prefers: 40, three lines and two.
        (
            |part| part.cap_width(40.0),
            [
                (size(40.0, 60.0), size(40.0, 60.0)),
                (size(40.0, 40.0), size(40.0, 40.0)),
            ],
        ),
        // A declaration is asked at the level too: a preferred width of
        // 50 below `Strong` and of 30 from it.
        (
            |part| {
                part.minimum_width(|_, _| 20.0)
                    .preferred_width_with(
                        |level, _, _| {
                            if level >= Level::Strong { 30.0 } else { 50.0 }
                        },
                    )
            },
            [
                (size(50.0, 40.0), size(20.0, 20.0)),
                (size(30.0, 40.0), size(20.0, 20.0)),
            ],
        ),
    ];
    for (number, (declared, [below, from_strong])) in cases.into_iter().enumerate() {
        for level in [Level::Preferred, Level::Mild] {
            assert_eq!(at(level, declared), below, "case {number} at {level:?}");
        }
        for level in [Level::Strong, Level::AllPermitted] {
            assert_eq!(
                at(level, declared),
                from_strong,
                "case {number} at {level:?}"
            );
        }
    }
    // The check that looks at no room asks at its level as well. A word
    // 300 wide under a cap of 160 is wider than its cap, and reported,
    // below `Strong`; from there an abbreviation 40 wide fits, and nothing
    // is reported, while one 200 wide is reported with its own width.
    let word = |short: f32| {
        let shape = Shape::Abbreviates {
            width: 300.0,
            short,
        };
        leaf(shape).0.cap_width(160.0)
    };
    let told = |least: f32| {
        vec![Problem::CapBelowLeast {
            part: Vec::new(),
            cap: 160.0,
            least,
        }]
    };
    for level in Level::ALL {
        let found = |short: f32| word(short).problems_in_any_room(level, &());
        let least = |short: f32| word(short).query(level, &()).minimum;
        if level < Level::Strong {
            assert_eq!(found(40.0), told(300.0), "{level:?}");
            assert_eq!(found(200.0), told(300.0), "{level:?}");
            assert!(least(40.0).width.is_nan(), "{level:?}");
        } else {
            assert_eq!(found(40.0), [], "{level:?}");
            assert_eq!(found(200.0), told(200.0), "{level:?}");
            assert_eq!(least(40.0), size(40.0, 20.0), "{level:?}");
        }
        assert!(least(200.0).width.is_nan(), "{level:?}");
    }
}

// The report of a cap asks a leaf's view only where measuring asked it. A
// leaf whose measurement its caller replaced is not asked for it
// (`a_leaf_whose_measurement_was_replaced_is_not_asked_and_is_whole_under_a_cap`),
// and where that leaf is no size the report does not ask its view either:
// the caller said what the leaf measures, and what is wrong with it is not
// its cap. Here the view is a word 300 wide under a cap of 160, which an
// ordinary leaf is reported for.
//
// Not asked: a replacement that is itself no size, and a replacement
// within the cap whose floor is no length. Asked, and reported as any
// leaf: a replacement that prefers more than the cap, which measuring
// asks at the cap; every question put to it is that one, and never the
// one with no room.
//
// The view the report asks is one measuring asked; the question is not
// always one measuring put. A text that prefers less than its cap, with a
// floor that is no length, is asked its size with no room when it is
// measured, is no size at its floor, and is not asked at its cap; the
// report asks it there, once, and finds it within its cap.
#[test]
fn the_report_of_a_cap_asks_only_a_leaf_whose_view_measuring_asked() {
    let word = Shape::Stiff {
        width: 300.0,
        height: 20.0,
    };
    let reported = |replacement: Measured, declared: Declared| {
        let (part, asked) = leaf(word);
        let part = declared(
            part.with_measurement(move |_, _| replacement)
                .cap_width(160.0),
        );
        assert!(no_size(part.query(Level::Preferred, &())));
        asked.borrow_mut().clear();
        let found = part.problems_in_any_room(Level::Preferred, &());
        let asked = asked.borrow().clone();
        (found, asked)
    };
    let none = Measured {
        preferred: size(f32::NAN, f32::NAN),
        minimum: size(f32::NAN, f32::NAN),
    };
    assert_eq!(reported(none, |part| part), (vec![], vec![]));
    assert_eq!(
        reported(REPLACEMENT, |part| part.shrinks_to(|_, _| f32::NAN)),
        (vec![], vec![])
    );
    let wide = Measured {
        preferred: size(200.0, 50.0),
        minimum: size(30.0, 10.0),
    };
    let (found, asked) = reported(wide, |part| part);
    assert_eq!(
        found,
        [Problem::CapBelowLeast {
            part: vec![],
            cap: 160.0,
            least: 300.0,
        }]
    );
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|offer| *offer == at(160.0)), "{asked:?}");
    // An ordinary leaf with the same floor that is no length is asked, as
    // before: its view was asked when it was measured.
    let (part, _) = leaf(word);
    let part = part.cap_width(160.0).shrinks_to(|_, _| f32::NAN);
    assert!(no_size(part.query(Level::Preferred, &())));
    assert_eq!(
        part.problems_in_any_room(Level::Preferred, &()),
        [Problem::CapBelowLeast {
            part: vec![],
            cap: 160.0,
            least: 300.0,
        }]
    );
    // A text of 100 under the same cap, with the same floor: measuring
    // asks it with no room and nothing else; the report asks it at its
    // cap, which measuring did not.
    let (part, asked) = leaf(WRAPS);
    let part = part.cap_width(160.0).shrinks_to(|_, _| f32::NAN);
    assert!(no_size(part.query(Level::Preferred, &())));
    assert_eq!(*asked.borrow(), [Offer::NeededHeight(Size::INFINITE)]);
    asked.borrow_mut().clear();
    assert_eq!(part.problems_in_any_room(Level::Preferred, &()), []);
    let asked = asked.borrow();
    assert_eq!(
        asked.iter().filter(|offer| **offer == at(160.0)).count(),
        1,
        "{asked:?}"
    );
}

// A leaf that answers wider than its cap is invalid, and no room is the
// cause, so the check of a tree that looks at no room reports it
// (`Problem::CapBelowLeast`, `Child::problems_in_any_room`): the path to
// the leaf, its cap, and the width it answers at its cap, which is the
// least it showed it can be. It is found by walking the parts and not
// from a failure, so it names the leaf whatever holds it: a row, a column
// and a wrap are themselves no size with it in them, and it is they that
// a failure names.
#[test]
fn a_leaf_that_answers_wider_than_its_cap_is_reported_wherever_it_is() {
    let stiff = || {
        let shape = Shape::Stiff {
            width: 300.0,
            height: 20.0,
        };
        leaf(shape).0.cap_width(160.0)
    };
    let small = || {
        let shape = Shape::Stiff {
            width: 40.0,
            height: 20.0,
        };
        leaf(shape).0
    };
    let found = |part: Part| part.problems_in_any_room(Level::Preferred, &());
    let told = |part: &[usize]| {
        vec![Problem::CapBelowLeast {
            part: part.to_vec(),
            cap: 160.0,
            least: 300.0,
        }]
    };
    let none: Vec<Problem> = Vec::new();
    let padding = Padding {
        left: 5.0,
        right: 5.0,
        top: 5.0,
        bottom: 5.0,
    };
    assert_eq!(found(stiff()), told(&[]));
    // In each arrangement, the second part.
    let holders: [fn(Vec<Part>, f32) -> Part; 4] =
        [Child::column, Child::row, Child::row_top, Child::wrap];
    for holder in holders {
        assert_eq!(found(holder(vec![small(), stiff()], 0.0)), told(&[1]));
    }
    // In what holds one part: a frame, a scroller either way, the column
    // that fixes a length and the one that fills the width.
    assert_eq!(
        found(Child::frame(stiff(), padding, (), Edge::NotSeen)),
        told(&[0])
    );
    for way in [Way::Down, Way::Sideways] {
        let scroller = Child::scroller(stiff(), way, Ranges::from(|_, _, _| 10.0));
        assert_eq!(found(scroller), told(&[0]));
    }
    assert_eq!(
        found(stiff().fixed_dimensions(None, Some(30.0))),
        told(&[0])
    );
    assert_eq!(found(stiff().fill_width()), told(&[0]));
    // In the form a family shows at the level, and not in another.
    let shown = Child::forms((Level::Preferred, stiff()), vec![(Level::Strong, small())]);
    assert_eq!(found(shown), told(&[]));
    let not_shown = Child::forms((Level::Preferred, small()), vec![(Level::Strong, stiff())]);
    assert_eq!(found(not_shown), none);
    // Not where it is hidden.
    let hidden = Child::column(vec![small(), stiff().hidden_when(|_| true)], 0.0);
    assert_eq!(found(hidden), none);
    // In any stage of an own root, by the stage's number: also the
    // middle one, which measuring does not ask and planning passes over.
    // The stage is reported besides as one that can never be chosen,
    // which it cannot (`Problem::NeverChosen`), and with it the stages
    // after an own root's first where that is the one.
    let three = || Child::row(vec![small(), small(), small()], 0.0);
    let own = |stages: [Part; 3]| {
        let [first, second, last] = stages.map(OwnStage::given);
        found(Child::own_root(vec![first, second], last))
    };
    let caps = |problems: Vec<Problem>| -> Vec<Problem> {
        problems
            .into_iter()
            .filter(|problem| matches!(problem, Problem::CapBelowLeast { .. }))
            .collect()
    };
    assert_eq!(caps(own([stiff(), three(), small()])), told(&[0]));
    assert_eq!(caps(own([three(), stiff(), small()])), told(&[1]));
    assert_eq!(caps(own([three(), small(), stiff()])), told(&[2]));
    assert_eq!(
        own([three(), stiff(), small()]),
        [
            Problem::NeverChosen {
                list: vec![],
                stage: 1
            },
            Problem::CapBelowLeast {
                part: vec![1],
                cap: 160.0,
                least: 300.0
            }
        ]
    );

    // Whatever else is declared on the leaf, where its cap is the width
    // it is measured at.
    assert_eq!(found(stiff().minimum_width(|_, _| 400.0)), told(&[]));
    assert_eq!(found(stiff().preferred_width(200.0)), told(&[]));
    // A leaf with no width of its own is measured at its cap where no
    // floor below the cap gives it a width, and is reported likewise.
    let fills = || leaf(Shape::FillsFrom { least: 300.0 }).0;
    assert_eq!(found(fills().cap_width(160.0)), told(&[]));
    assert_eq!(
        found(fills().shrinks_to(|_, _| 200.0).cap_width(160.0)),
        told(&[])
    );

    // What is not reported. A leaf that can be as narrow as its cap, and
    // one that prefers exactly its cap: nothing is wrong.
    assert_eq!(found(leaf(WRAPS).0.cap_width(50.0)), none);
    let exactly = Shape::Stiff {
        width: 160.0,
        height: 20.0,
    };
    assert_eq!(found(leaf(exactly).0.cap_width(160.0)), none);
    assert_eq!(found(fills().cap_width(400.0)), none);
    // A leaf that answers no size at all at its cap: it is invalid, and
    // it has shown no width that its cap is below.
    let broken = || leaf(Shape::Broken).0.cap_width(5.0);
    assert!(no_size(broken().query(Level::Preferred, &())));
    assert_eq!(found(broken()), none);

    // A leaf that is invalid for another reason and is wider than its cap
    // as well is reported like any other: its floor or its older least
    // width is no length; or its floor, below its cap, is the width it is
    // measured at, and its view cannot be that either. Each is 300 wide
    // under a cap of 160, which is so whatever else is wrong with it. A
    // measurement that is no size keeps no number to tell these from the
    // leaf that is only too wide, so the leaf is asked at its cap.
    for other in [
        stiff().shrinks_to(|_, _| f32::NAN),
        stiff().minimum_width(|_, _| f32::NAN),
        fills().shrinks_to(|_, _| 100.0).cap_width(160.0),
    ] {
        assert!(no_size(other.query(Level::Preferred, &())), "it is invalid");
        assert_eq!(found(other), told(&[]));
    }
}

// A frame asks its content nothing that the content's own planning does
// not ask, where the content has all of what the padding leaves whatever
// it measures: a row, a column or an own root, with no cap. Such a part is
// as wide as the width, so there is nothing to find out by measuring it
// first, and its measurement was checked with the frame's by whoever holds
// the frame. A page of settings has a frame round every row and plans them
// all at each layout, so a question here is asked once for every row.
//
// Each content holds a text that grows and a box of 40, and is planned in
// 300 bare and in a frame with 12 at each side that is given 324, told to
// grow or not: its leaves are put the same questions in the same order.
#[test]
fn a_frame_asks_nothing_of_content_that_has_the_width_whatever_it_measures() {
    let padding = Padding {
        top: 0.0,
        right: 12.0,
        bottom: 0.0,
        left: 12.0,
    };
    /// A content made of the two leaves.
    type Made = fn(Part, Part) -> Part;
    let contents: [(&str, Made); 3] = [
        ("a row", |text, stiff| Child::row(vec![text, stiff], 0.0)),
        ("a column", |text, stiff| {
            Child::column(vec![text, stiff], 0.0)
        }),
        ("an own root", |text, stiff| {
            Child::own_root(
                Vec::new(),
                OwnStage::given(Child::row(vec![text, stiff], 0.0)),
            )
        }),
    ];
    for (what, content) in contents {
        // The questions put to the two leaves while the content is
        // planned: bare for no frame, or in a frame that grows or does
        // not.
        let questions = |framed: Option<bool>| {
            let (text, asked_text) = leaf(WRAPS);
            let (stiff, asked_stiff) = leaf(Shape::Stiff {
                width: 40.0,
                height: 20.0,
            });
            let content = content(text.grow(1.0), stiff);
            let plan = match framed {
                None => content.plan_width(Level::Preferred, &(), 300.0, 200.0),
                Some(grows) => {
                    let frame = Child::frame(content, padding, (), Edge::NotSeen);
                    let frame = if grows { frame.grow(1.0) } else { frame };
                    frame.plan_width(Level::Preferred, &(), 324.0, 200.0)
                }
            };
            assert!(plan.is_ok(), "{what}");
            (asked_text.take(), asked_stiff.take())
        };
        let bare = questions(None);
        assert!(!bare.0.is_empty() && !bare.1.is_empty(), "{what}");
        assert_eq!(questions(Some(true)), bare, "{what}, in a frame that grows");
        assert_eq!(questions(Some(false)), bare, "{what}, in a frame");
    }
}
