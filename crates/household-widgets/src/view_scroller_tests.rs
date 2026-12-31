// SPDX-License-Identifier: GPL-3.0-only

//! A view's scroller and strip are scrollers of the engine's tree
//! (`household_layout::Child::scroller`): what they scroll is a part of
//! the stage, planned with it and in its plan, and no widget plans it a
//! second time.

use super::part_tests::{block, named, part_boxes};
use super::*;
use crate::layout as lay;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::widget::{Id, Tree, operation};
use cosmic::iced::advanced::{Layout, layout};
use cosmic::iced::{Point, Rectangle, Size, Vector};

fn none() -> Vec<Part<'static, ()>> {
    Vec::new()
}

/// A node of a plan: its size, and where and how large each part placed
/// in it is.
type Node = (Size, Vec<(Point, Size)>);

/// Every node of `plan`, outermost first.
fn nodes(plan: &lay::GeometryPlan, found: &mut Vec<Node>) {
    found.push((
        plan.size,
        plan.children
            .iter()
            .map(|placed| (placed.position, placed.geometry.size))
            .collect(),
    ));
    for placed in &plan.children {
        nodes(&placed.geometry, found);
    }
}

// What a scroller scrolls is in the plan of its stage: the scroller's node
// holds one placement, its content at the content's own size, which may be
// longer than the scroller along the way it scrolls. A centred content is
// that placement too, set in from the start, with no column round it.
#[test]
fn what_a_scroller_scrolls_is_in_the_plan_of_its_stage() {
    let renderer = renderer();
    let line = Extent::lines(1).pixels();
    let room = Size::new(400.0, 300.0);
    // `part` in a column, in the room: a node of the plan is `scroller`
    // large and holds `content` and nothing else.
    let holds = |what: &str, part: Part<'static, ()>, scroller: Size, content: (Point, Size)| {
        let view = stages(none(), column(Kind::GroupSeparate, [part]));
        let shown = view.shown(&renderer, room);
        assert_eq!(
            (shown.stage(), shown.scrolled()),
            (Some(0), false),
            "{what}"
        );
        let Some(plan) = shown.plan() else {
            panic!("{what}: a stage is shown");
        };
        let mut found = Vec::new();
        nodes(plan, &mut found);
        assert!(
            found
                .iter()
                .any(|(size, parts)| *size == scroller && parts == &[content]),
            "{what}: {found:?}"
        );
    };
    holds(
        "down",
        scroller(block(300.0, 900.0)).named("s"),
        Size::new(300.0, 300.0),
        (Point::ORIGIN, Size::new(300.0, 900.0)),
    );
    holds(
        "up to",
        scroller(block(300.0, 900.0))
            .up_to(Extent::lines(4))
            .named("s"),
        Size::new(300.0, 4.0 * line),
        (Point::ORIGIN, Size::new(300.0, 900.0)),
    );
    holds(
        "sideways",
        sideways(block(900.0, 30.0)).named("s"),
        // With the room of its bar under the content
        Size::new(400.0, 30.0 + 10.0),
        (Point::ORIGIN, Size::new(900.0, 30.0)),
    );
    holds(
        "centred",
        scroller(block(100.0, 50.0).centred()).grows().named("s"),
        Size::new(400.0, 300.0),
        (Point::new(150.0, 0.0), Size::new(100.0, 50.0)),
    );
}

// Content that cannot be as narrow as its scroller is planned fails the
// plan of its stage, at the content: the stage gives way because it has
// no plan, and not because a widget found out when it was laid out. Here
// a row that needs 300 says it can be 50, so the scroller is planned at
// 100 and its content is not. That is a least width that understates:
// the stage's own least width fits the room and the stage still has no
// plan there, so it can never be shown where its author expects it, and
// the view says so by the part's path.
#[test]
fn content_that_cannot_be_as_narrow_as_its_scroller_fails_the_plan_of_its_stage() {
    let renderer = renderer();
    let wide = || {
        let row: lay::Child<'static, ()> =
            row(Kind::GroupRelated, [block(300.0, 900.0).into()]).into();
        part::unconverted(row.minimum_width(|_, _| 50.0)).named("wide")
    };
    let page = || column(Kind::GroupSeparate, [scroller(wide()).named("list")]).named("page");
    let room = Size::new(100.0, 500.0);
    // In a stage before the last: the stage gives way by its plan, which
    // fails for width at a part below the stage's root, and that is
    // reported: the block in the row, which has no name of its own.
    let view = || stages([page()], block(40.0, 20.0).named("small"));
    let shown = view().shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(1), false));
    let [refused] = shown.refused() else {
        panic!("one stage gave way: {:?}", shown.refused());
    };
    assert_eq!(refused.stage, 0);
    let failure = &refused.why;
    assert!(
        matches!(
            failure.error(),
            lay::AllocationError::NoFit {
                required: 300.0,
                available: 100.0
            }
        ),
        "{failure:?}"
    );
    assert!(failure.path().len() >= 2, "{failure:?}");
    assert_eq!(failure.dimension(), Some(Dimension::Width));
    let found = view().problems(&renderer, room);
    assert_eq!(
        found
            .iter()
            .map(|problem| (problem.stage, problem.part.as_str(), problem.mistake))
            .collect::<Vec<_>>(),
        [(
            0,
            "",
            Mistake::LeastWidthUnderstated {
                needs: 300.0,
                given: 100.0
            }
        )]
    );
    assert_eq!(
        found[0].to_string(),
        "stage 0: a part with no name in `page/list/wide` needs 300 of width where its stage had \
         100 for it, though the stage's least width fits the room: a least width or a cap on it \
         or round it is below what it needs, and the stage gave way to the next"
    );
    // In the last stage the view says which part it is, by what holds
    // it, through the scroller. The stage has no plan in the room it says it
    // needs either (its least width is the 50 the row says, which is
    // narrower than the room, so no wider room is tried), and nothing is
    // shown.
    let problems: Vec<_> = stages(none(), page())
        .problems(&renderer, room)
        .into_iter()
        .map(|problem| (problem.part, problem.holder, problem.mistake))
        .collect();
    assert_eq!(
        problems,
        [(
            String::new(),
            "page/list/wide".to_owned(),
            Mistake::DoesNotFit {
                shown: ShownInstead::Nothing
            }
        )]
    );
    // With room for it the first stage is shown, and nothing is wrong.
    let room = Size::new(300.0, 500.0);
    assert_eq!(view().shown(&renderer, room).stage(), Some(0));
    assert_eq!(view().problems(&renderer, room), []);
}

// A strip's least width is its floor and nothing else: a cap below the
// floor does not bring it down, and is reported as a cap that does not
// hold.
#[test]
fn a_strips_least_width_is_its_floor_whatever_its_cap() {
    let renderer = renderer();
    let floor = Extent::characters(40);
    let from = floor.pixels();
    let cap = measure::LABEL.pixels();
    assert!(from > cap, "{from} against {cap}");
    let strip = || {
        sideways(block(900.0, 30.0))
            .ranges_from(floor)
            .caps_at(measure::LABEL)
            .named("strip")
    };
    let child: lay::Child<'static, ()> = strip().into();
    assert_eq!(child.query(Level::Preferred, &renderer).minimum.width, from);
    // In a room narrower than its floor it has no plan, cap or no cap.
    let room = Size::new(from - 1.0, 200.0);
    assert!(part_boxes(&strip(), Level::Preferred, &renderer, room).is_empty());
    let room = Size::new(from + 100.0, 200.0);
    let found = part_boxes(&strip(), Level::Preferred, &renderer, room);
    assert_eq!(named(&found, "strip").width, from);
    let problems: Vec<_> = stages(none(), strip())
        .problems(&renderer, room)
        .into_iter()
        .map(|problem| (problem.part, problem.mistake))
        .collect();
    // The cap stops its growing below its floor, so it is left there with
    // content out of sight, which is the second thing said.
    assert_eq!(
        problems,
        [
            (
                "strip".to_owned(),
                Mistake::CapBelowTheLeastWidth { cap, least: from }
            ),
            ("strip".to_owned(), Mistake::ScrollerAtItsFloor)
        ]
    );
}

/// A slab of one colour
#[derive(Value)]
struct Slab {
    width: LogicalPixels,
}

impl<'a, M: 'a> Leaf<'a, M> for Slab {
    fn view(&self, _: Level) -> Element<'a, M> {
        let look = |_: &cosmic::Theme| cosmic::widget::container::Style {
            background: Some(cosmic::iced::Color::from_rgb8(200, 30, 90).into()),
            ..Default::default()
        };
        let room = cosmic::widget::space().width(self.width.get()).height(40);
        cosmic::widget::container(room)
            .class(cosmic::theme::Container::custom(look))
            .into()
    }
}

// The bar of a strip is drawn in the room under what the strip holds, and nothing
// of it over that. A strip that shows all it holds has none.
#[test]
fn the_bar_of_a_strip_is_under_what_it_holds() {
    for (width, scrolls) in [(600.0, true), (150.0, false)] {
        let view = move || {
            let slab = Slab {
                width: LogicalPixels::new(width),
            };
            stages(none(), column(Kind::RowList, [sideways(slab).into_part()])).into()
        };
        let mut window = crate::window::fixture::Mounted::new(Size::new(200.0, 80.0));
        window.frame(&view, std::time::Instant::now());
        window.point(&view, Point::new(20.0, 45.0));
        let drawn = window.drawn(&view);
        let pixels: Vec<&[u8]> = drawn.chunks(4).collect();
        let row = |y: usize| &pixels[y * 200..(y + 1) * 200];
        let shown = if scrolls { 200 } else { 150 };
        for y in 0..40 {
            let slab = &row(y)[..shown];
            assert!(slab.iter().all(|pixel| pixel[..3] == [200, 30, 90]), "{y}");
        }
        let ground = pixels[199 + 79 * 200];
        let is_drawn = |y: usize| row(y).iter().any(|pixel| *pixel != ground);
        assert_eq!((40..50).any(is_drawn), scrolls);
        assert!(!(50..80).any(is_drawn));
    }
}

/// The box of each scroller that a view lays out, and of what that scrolls
#[derive(Default)]
struct Scrolled(Vec<(Rectangle, Rectangle)>);
crate::focus::leaves_the_focus!(Scrolled);
impl crate::focus::LeavesTheFocus for Scrolled {
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.0.push((bounds, content));
    }
}

/// The one scroller of `part` as a view 300 wide lays it out, and what it scrolls
fn scrolled(part: Part<'static, ()>) -> (Rectangle, Rectangle) {
    let renderer = renderer();
    let mut view = Element::from(stages(none(), part));
    let mut tree = Tree::new(&view);
    tree.diff(&mut view);
    let limits = layout::Limits::new(Size::ZERO, Size::new(300.0, 400.0));
    let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let mut found = Scrolled::default();
    let content = view.as_widget_mut();
    content.operate(&mut tree, Layout::new(&node), &renderer, &mut found);
    assert_eq!(found.0.len(), 1);
    found.0[0]
}

/// The bar stands beside what is scrolled, in the room that the surface keeps there, and
/// what is scrolled is as wide where it needs no bar
#[test]
fn the_bar_of_a_scroller_is_in_the_room_of_its_surface() {
    let words = |high| {
        let words = scroller(block(100.0, high).grows());
        words.up_to(Extent::lines(4)).grows()
    };
    let kinds = [
        Kind::Page,
        Kind::Card,
        Kind::InputCard,
        Kind::InformationCard,
        Kind::Dialog,
        Kind::LowDialog,
        Kind::Toast,
        Kind::Panel,
    ];
    for kind in kinds {
        // It is as deep in the surface as a view may write it
        let inner = |high| column(Kind::GroupRelated, [words(high)]).grows();
        let surface = |high| column(kind, [inner(high)]).grows();
        let (bounds, content) = scrolled(surface(900.0));
        let bar = bounds.x + bounds.width - crate::scroll::SCROLLBAR_WIDTH;
        assert!(content.x + content.width <= bar, "{kind:?} {bounds:?}");
        assert_eq!(bounds.x + bounds.width, 300.0, "{kind:?}: to its edge");
        assert_eq!(content.width, 300.0 - kind.inset().x(), "{kind:?}");
        assert_eq!(scrolled(surface(20.0)).1.width, content.width, "{kind:?}");
    }
    // With a button after it the bar is in the gap between the two
    let button = block(32.0, 32.0).named("button");
    let beside = row(Kind::GroupRelated, [words(900.0), button]).grows();
    let (bounds, content) = scrolled(column(Kind::Card, [beside]).grows());
    let end = bounds.x + bounds.width;
    assert!(content.x + content.width <= end - crate::scroll::SCROLLBAR_WIDTH);
    assert!(end <= 300.0 - Kind::Card.inset().right - 32.0, "{bounds:?}");
    // One that ends short of what is over it has the rest of that line, and the room
    // of the card after it
    let list = scroller(block(265.0, 900.0)).up_to(Extent::lines(4));
    let title = block(268.0, 20.0);
    let card = frame(
        Kind::Card,
        column(Kind::GroupRelated, [Part::from(title), list.into()]),
    );
    let (bounds, content) = scrolled(card.grows());
    assert_eq!(content.width, 265.0);
    let lane = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    assert_eq!(bounds.x + bounds.width, content.x + content.width + lane);
}
