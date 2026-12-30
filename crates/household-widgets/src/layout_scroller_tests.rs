// SPDX-License-Identifier: GPL-3.0-only

//! A scroller of the tree, drawn (`scroller::held`): what a window lays
//! out is what the plan says, for the scroller's box and for its content,
//! whichever of the two is the longer.
//!
//! Each case plans a part, shows it as the one stage of a list, and reads
//! the boxes of everything that was laid out and what the native
//! scrollable says of itself. The stage must not be refused (every leaf in
//! it came out as planned); the plan's box for the scroller and for its
//! content must each be the box of something laid out, at the plan's
//! place; and the scrollable must have the scroller's box and scroll a
//! content as long as the content's plan.

use super::*;
use crate::test_renderer::renderer;
use household_layout::Way;

/// A native box of one size that keeps within the room it is laid out in,
/// as a real view does: laid out in less than its size, it comes out
/// smaller, and its leaf then disagrees with its plan.
fn sized(width: f32, height: f32) -> Child<'static, ()> {
    child(move |_| widget::Space::new().width(width).height(height).into())
}

/// A scroller of `way` round `content`, at least 100 long along its way.
fn scroller(content: Child<'static, ()>, way: Way) -> Child<'static, ()> {
    Child::scroller(content, way, |_, _, _| 100.0)
}

/// The box of every node of a layout, from the top left of the whole.
fn boxes_of(node: &layout::Node, from: Vector, found: &mut Vec<[f32; 4]>) {
    let bounds = node.bounds() + from;
    found.push([bounds.x, bounds.y, bounds.width, bounds.height]);
    for child in node.children() {
        boxes_of(child, Vector::new(bounds.x, bounds.y), found);
    }
}

/// Every native scrollable in a tree of widgets: the size of its own box,
/// and the size of what it scrolls.
#[derive(Default)]
struct Scrollables(Vec<(Size, Size)>);

impl Operation for Scrollables {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: Vector,
        _: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        self.0.push((bounds.size(), content.size()));
    }
}

/// What was laid out of a part shown as a list's one stage.
struct Drawn {
    /// The box of everything laid out, from the top left of the whole.
    boxes: Vec<[f32; 4]>,
    /// The native scrollables.
    scrollables: Vec<(Size, Size)>,
}

/// `part` planned in `width` × `height` and shown there as a list's one
/// stage: the scroller's planned box, its content's planned box (the
/// scroller is the part itself), and what was laid out.
fn planned_and_drawn(
    part: impl Fn() -> Child<'static, ()>,
    width: f32,
    height: f32,
) -> ([f32; 4], [f32; 4], Drawn) {
    let renderer = renderer();
    let plan = part()
        .query_at(Level::Preferred, &renderer, Size::new(width, height))
        .unwrap();
    let content = plan.children.first().unwrap();
    let planned = [0.0, 0.0, plan.size.width, plan.size.height];
    let inside = [
        content.position.x,
        content.position.y,
        content.geometry.size.width,
        content.geometry.size.height,
    ];
    let mut widget = stages(vec![Stage::new(Level::Preferred, part())]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let node = widget.layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(width, height)),
    );
    assert!(
        widget.selection().unwrap().is_ok(),
        "the stage was refused when it was laid out"
    );
    let mut boxes = Vec::new();
    boxes_of(&node, Vector::ZERO, &mut boxes);
    let mut scrollables = Scrollables::default();
    widget.operate(&mut tree, Layout::new(&node), &renderer, &mut scrollables);
    (
        planned,
        inside,
        Drawn {
            boxes,
            scrollables: scrollables.0,
        },
    )
}

/// Whether something was laid out in `planned`.
fn is_drawn(drawn: &[[f32; 4]], planned: [f32; 4]) -> bool {
    drawn.iter().any(|drawn| {
        drawn
            .iter()
            .zip(planned)
            .all(|(drawn, planned)| (drawn - planned).abs() < 0.01)
    })
}

/// The plan's two boxes are these, and both are laid out.
#[track_caller]
fn check(
    part: impl Fn() -> Child<'static, ()>,
    room: (f32, f32),
    scroller: [f32; 4],
    content: [f32; 4],
) {
    let (planned, inside, drawn) = planned_and_drawn(part, room.0, room.1);
    assert_eq!((planned, inside), (scroller, content));
    assert!(
        is_drawn(&drawn.boxes, planned),
        "nothing is laid out in the scroller's box {planned:?}: {:?}",
        drawn.boxes
    );
    assert!(
        is_drawn(&drawn.boxes, inside),
        "nothing is laid out in the content's box {inside:?}: {:?}",
        drawn.boxes
    );
    // One scrollable, with the scroller's box, and what it scrolls is as
    // large as the content's plan with the room the plan leaves before
    // it.
    assert_eq!(
        drawn.scrollables,
        [(
            Size::new(planned[2], planned[3]),
            Size::new(inside[0] + inside[2], inside[3])
        )]
    );
}

#[test]
fn a_scroller_down_is_drawn_in_its_box_with_its_content_at_its_own_height() {
    // The box is higher than its content: the content is not stretched to
    // the box.
    check(
        || scroller(sized(200.0, 50.0), Way::Down).grow_height(1.0),
        (400.0, 300.0),
        [0.0, 0.0, 200.0, 300.0],
        [0.0, 0.0, 200.0, 50.0],
    );
    // The box is lower than its content: the content keeps its height, of
    // which the box shows a part.
    check(
        || scroller(sized(200.0, 500.0), Way::Down),
        (400.0, 300.0),
        [0.0, 0.0, 200.0, 300.0],
        [0.0, 0.0, 200.0, 500.0],
    );
    // The box is wider than its content, which does not grow: the content
    // keeps its width.
    check(
        || scroller(sized(200.0, 500.0), Way::Down).grow(1.0),
        (400.0, 300.0),
        [0.0, 0.0, 400.0, 300.0],
        [0.0, 0.0, 200.0, 500.0],
    );
}

#[test]
fn a_centred_content_is_drawn_in_the_middle_of_its_scroller() {
    check(
        || scroller(sized(200.0, 500.0).centre_width(), Way::Down),
        (400.0, 300.0),
        [0.0, 0.0, 400.0, 300.0],
        [100.0, 0.0, 200.0, 500.0],
    );
}

#[test]
fn a_strip_is_drawn_in_its_box_with_its_content_at_its_own_width() {
    // The strip is wider than its content.
    check(
        || scroller(sized(60.0, 40.0), Way::Sideways).grow(1.0),
        (400.0, 300.0),
        [0.0, 0.0, 400.0, 40.0],
        [0.0, 0.0, 60.0, 40.0],
    );
    // The strip is narrower than its content, and has its bar's room under it.
    check(
        || scroller(sized(500.0, 40.0), Way::Sideways),
        (300.0, 200.0),
        [0.0, 0.0, 300.0, 50.0],
        [0.0, 0.0, 500.0, 40.0],
    );
}

#[test]
fn what_is_inside_a_scroller_is_drawn_where_its_plan_puts_it() {
    // A column of three boxes in a scroller in a column: the plan of the
    // content is walked as any plan is, and each box is laid out at its
    // place in the content, which starts where the scroller's box does.
    let page = || {
        column_child(
            vec![
                sized(200.0, 20.0),
                scroller(
                    column_child(
                        vec![
                            sized(200.0, 200.0),
                            sized(120.0, 200.0),
                            sized(200.0, 200.0),
                        ],
                        10.0,
                    ),
                    Way::Down,
                )
                .grow_height(1.0),
            ],
            0.0,
        )
    };
    let renderer = renderer();
    let plan = page()
        .query_at(Level::Preferred, &renderer, Size::new(400.0, 300.0))
        .unwrap();
    let scroller_at = &plan.children[1];
    assert_eq!(
        (scroller_at.position.y, scroller_at.geometry.size),
        (20.0, Size::new(200.0, 280.0))
    );
    let content = &scroller_at.geometry.children[0].geometry;
    assert_eq!(content.size, Size::new(200.0, 620.0));
    let mut widget = stages(vec![Stage::new(Level::Preferred, page())]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let node = widget.layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 300.0)),
    );
    assert!(widget.selection().unwrap().is_ok());
    let mut drawn = Vec::new();
    boxes_of(&node, Vector::ZERO, &mut drawn);
    for placed in &content.children {
        let planned = [
            placed.position.x,
            20.0 + placed.position.y,
            placed.geometry.size.width,
            placed.geometry.size.height,
        ];
        assert!(is_drawn(&drawn, planned), "{planned:?}: {drawn:?}");
    }
    // The last box begins below the scroller's box, where the plan has it.
    assert!(is_drawn(&drawn, [0.0, 440.0, 200.0, 200.0]));
}

#[test]
fn a_named_scroller_is_drawn_as_an_unnamed_one_is() {
    // The wrapper that keeps a named scroller's reading position adds no
    // box of another size.
    check(
        || {
            scroller(sized(200.0, 500.0), Way::Down)
                .named(crate::view::Name::from("list"))
                .grow_height(1.0)
        },
        (400.0, 300.0),
        [0.0, 0.0, 200.0, 300.0],
        [0.0, 0.0, 200.0, 500.0],
    );
}
