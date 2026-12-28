// SPDX-License-Identifier: GPL-3.0-only

//! A plan that does not match the child rendering it is never a panic, and
//! is refused wherever the plan is not the child's.
//!
//! A plan names the child's parts by position: a composition's placements
//! name its declared children, and a frame's one placement holds its
//! content. Rendering reads each through checked access, and a part whose
//! plan is not its own is not built: its holder records that
//! (`Differs::InShape`), which refuses the stage, so the next declared
//! stage, or the fallback, is taken.
//!
//! Here a plan is given to a composition with fewer children than it has
//! placements, a frame is given a plan without its placement, a rendering
//! is laid out without its content's tree, and `AttachedPlan::commit` is
//! handed a plan prepared from another child and another list of stages:
//! each is refused.
//!
//! And two plans that have lost placements, made with the plan's public
//! fields alone, are not refused, since the placements a plan lacks are
//! not found (`Differs::InShape`): one whose rows still name the
//! placements it lost, which nothing reads, and one with no placement at
//! all. Each is rendered with the parts it still places.

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::Point;

fn ok() -> Child<'static, ()> {
    child(|_| widget::Space::new().width(40).height(20).into())
}

const ROOM: Size = Size::new(300.0, 300.0);

/// Plan `child` at `Preferred` in `room`.
fn planned(child: &Child<'static, ()>, room: Size) -> GeometryPlan {
    child
        .query_at(Level::Preferred, &renderer(), room)
        .expect("the child's own plan")
}

/// Render `child` from `plan` and lay it out, as a stage is committed:
/// whether the stage agrees.
fn agrees(child: &Child<'static, ()>, plan: &GeometryPlan) -> bool {
    let faults = Faults::refusing();
    let mut content = child.render(Level::Preferred, plan, &faults);
    let mut tree = Tree::new(content.as_widget());
    content.as_widget_mut().layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, ROOM),
    );
    faults.is_empty()
}

/// Three leaves shared by the compositions below, so a composition built
/// from some of them binds the same leaves.
fn parts() -> [Child<'static, ()>; 3] {
    [ok(), ok(), ok()]
}

/// A composition's builder: `row_child`, `column_child` or `wrap_child`.
type Compose = fn(Vec<Child<'static, ()>>, f32) -> Child<'static, ()>;

#[test]
fn a_composition_with_fewer_children_than_the_plan_has_placements_refuses_the_stage() {
    let [x, y, z] = parts();
    // The wrap is planned narrow, so its placements fall in several rows.
    let arrangements: [(Compose, Size); 3] = [
        (row_child, ROOM),
        (column_child, ROOM),
        (wrap_child, Size::new(50.0, 300.0)),
    ];
    for (compose, room) in arrangements {
        let three = compose(vec![x.clone(), y.clone(), z.clone()], 4.0);
        let one = compose(vec![x.clone()], 4.0);
        let own = planned(&one, room);
        assert!(agrees(&one, &own), "its own plan agrees");
        // The three-child plan, bound to the one-child composition: its
        // first placement names a child it has, the others do not.
        let mut foreign = planned(&three, room);
        assert_eq!(foreign.children.len(), 3);
        foreign.bindings = own.bindings.clone();
        assert!(!agrees(&one, &foreign));
    }
}

// A composition is rendered from its plan's placements and from nothing
// else: each part the plan places stands at its position, in a box of the
// plan's size. A plan whose placements were dropped through its public
// fields still has rows (which are private) that name the placements that
// are gone, and the rendering does not read them: the composition is its
// plan's size with the one part the plan still places, and nothing
// differs.
#[test]
fn a_plan_that_lost_placements_is_rendered_with_the_parts_it_still_places() {
    let [x, y, z] = parts();
    for (composition, room) in [
        (row_child(vec![x.clone(), y.clone()], 4.0), ROOM),
        (wrap_child(vec![x, y, z], 4.0), Size::new(50.0, 300.0)),
    ] {
        let mut plan = planned(&composition, room);
        assert!(agrees(&composition, &plan), "its own plan agrees");
        plan.children.truncate(1);
        let faults = Faults::refusing();
        let mut content = composition.render(Level::Preferred, &plan, &faults);
        let mut tree = Tree::new(content.as_widget());
        let node = content.as_widget_mut().layout(
            &mut tree,
            &renderer(),
            &layout::Limits::new(Size::ZERO, ROOM),
        );
        assert_eq!(faults.all(), []);
        // The box the rendering stands in, and in it the composition's,
        // which holds one part.
        let [composed] = node.children() else {
            panic!("one composition: {node:?}");
        };
        assert_eq!((node.size(), composed.size()), (plan.size, plan.size));
        assert_eq!(composed.children().len(), 1);
    }
}

#[test]
fn a_frame_given_a_plan_without_its_placement_refuses_the_stage() {
    let frame = framed_child(ok(), 4.0, |content| {
        widget::container(content).padding(4.0).into()
    });
    let mut plan = planned(&frame, ROOM);
    assert!(agrees(&frame, &plan), "its own plan agrees");
    plan.children.clear();
    assert!(!agrees(&frame, &plan));
}

// A rendering laid out with a tree that has no children, which no layout
// through the kit makes: the box the rendering stands in has no tree for
// what it holds. It is its plan's size, as it always is, it lays out
// nothing, and it records that the tree does not match, which refuses the
// stage.
#[test]
fn a_rendering_laid_out_without_its_contents_tree_refuses_the_stage() {
    let leaf = ok();
    let plan = planned(&leaf, ROOM);
    let faults = Faults::refusing();
    let mut content = leaf.render(Level::Preferred, &plan, &faults);
    let node = content.as_widget_mut().layout(
        &mut Tree::empty(),
        &renderer(),
        &layout::Limits::new(Size::ZERO, ROOM),
    );
    assert_eq!((node.size(), node.children().len()), (plan.size, 0));
    assert_eq!(
        faults
            .all()
            .iter()
            .map(|fault| fault.differs)
            .collect::<Vec<_>>(),
        [Differs::InShape]
    );
}

// A widget is laid out as often as what holds it asks, and it finds the
// same difference each time. The list holds an equal fault once, so what
// is reported of a stage does not depend on how often it was laid out.
// Reading the list leaves it as it is: it holds what was found until it
// is cleared for another layout of the same widgets.
#[test]
fn a_difference_found_again_is_recorded_once() {
    let leaf = ok();
    let plan = planned(&leaf, ROOM);
    let faults = Faults::refusing();
    let mut content = leaf.render(Level::Preferred, &plan, &faults);
    // A tree with no children, as above: the wrapper records that its
    // plan cannot be laid out, each time it is asked.
    for _ in 0..3 {
        content.as_widget_mut().layout(
            &mut Tree::empty(),
            &renderer(),
            &layout::Limits::new(Size::ZERO, ROOM),
        );
    }
    let found = faults.all();
    assert_eq!(
        found.iter().map(|fault| fault.differs).collect::<Vec<_>>(),
        [Differs::InShape]
    );
    assert_eq!(faults.all(), found);
    assert!(!faults.is_empty());
    faults.clear();
    assert!(faults.is_empty());
}

// What is done about a fault is said when the list is made, and asked in
// one place: the widgets of a rendering that is refused are operated on
// only while nothing differs, and those of one that is shown always are.
#[test]
fn a_fault_stops_operations_where_it_refuses_and_not_where_it_is_shown() {
    let (refusing, showing) = (Faults::refusing(), Faults::showing());
    assert!(refusing.operated_on() && showing.operated_on());
    refusing.found(&Path::root(), Differs::InShape);
    showing.found(&Path::root(), Differs::InShape);
    assert!(!refusing.operated_on());
    assert!(showing.operated_on());
    assert_eq!(showing.all().len(), 1);
    refusing.clear();
    assert!(refusing.operated_on());
}

#[test]
fn commit_refuses_a_plan_prepared_from_another_child_and_another_list_of_stages() {
    let renderer = renderer();
    let [x, y, z] = parts();
    let window = Rectangle::with_size(ROOM);
    let attachment = Attachment::below(Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0)));
    let three = vec![Stage::new(
        Level::Preferred,
        row_child(vec![x.clone(), y, z], 4.0),
    )];
    let one = vec![Stage::new(Level::Preferred, row_child(vec![x], 4.0))];
    let commit = |plan: &AttachedPlan, stages: &[Stage<'static, ()>]| {
        let mut content = widget::space().into();
        plan.commit(stages, &renderer, &mut content, &mut Tree::empty())
            .map(|node| node.size())
    };
    let from_three =
        choose_attached(&three, &renderer, window, &attachment).expect("the three-child row fits");
    let from_one =
        choose_attached(&one, &renderer, window, &attachment).expect("the one-child row fits");
    assert_eq!(commit(&from_three, &three), Ok(from_three.bounds.size()));
    assert_eq!(commit(&from_one, &one), Ok(from_one.bounds.size()));

    let refused = Err(NoFit { attempted: 1 });
    // Prepared from another child, in another list of stages.
    assert_eq!(commit(&from_three, &one), refused);
    assert_eq!(commit(&from_one, &three), refused);
    // The same, bound to the stage's child, so its placements are read.
    let mut rebound = from_three.clone();
    rebound.stage.geometry.bindings = from_one.stage.geometry.bindings.clone();
    assert_eq!(commit(&rebound, &one), refused);
}

// The stage's own plan with its placements removed through the plan's
// public fields is still the stage's plan, and places nothing. Placements
// that a plan lacks are not found (`Differs::InShape`): the plan is
// committed, and what is shown is a panel of the plan's size with no part
// in it. The engine makes no such plan.
#[test]
fn commit_accepts_the_stages_own_plan_with_its_placements_removed_and_shows_an_empty_panel() {
    let renderer = renderer();
    let [x, _, _] = parts();
    let window = Rectangle::with_size(ROOM);
    let attachment = Attachment::below(Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0)));
    let one = vec![Stage::new(Level::Preferred, row_child(vec![x], 4.0))];
    let made = choose_attached(&one, &renderer, window, &attachment).expect("the row fits");
    // The node that is committed, and how many things the row's own
    // placing widget holds in it: the root holds the row, and the row
    // holds its parts.
    let commit = |plan: &AttachedPlan| {
        let mut content = widget::space().into();
        plan.commit(&one, &renderer, &mut content, &mut Tree::empty())
            .map(|node| {
                let parts = node.children().first().map(|row| row.children().len());
                (node.size(), parts)
            })
    };
    assert_eq!(commit(&made), Ok((made.bounds.size(), Some(1))));
    let mut emptied = made.clone();
    emptied.stage.geometry.children.clear();
    assert_eq!(commit(&emptied), Ok((made.bounds.size(), Some(0))));
}

// A fault says where it is by the way to its node from the root of the
// plan that is rendered: a step for each placement on the way, each the
// number of the part among its holder's, and no step for a family of
// forms, whose form has the family's own node. Here the part whose
// decorator pads it is the second part of a row, which is the one form of
// a family, which a scroller scrolls, which is the second stage of an own
// root (its first does not fit), which is a frame's content, which is the
// second part of a column.
#[test]
fn a_fault_says_the_way_to_its_part() {
    let padded = ok().map_view(|content| widget::container(content).padding(4.0).into());
    let row = row_child(vec![ok(), padded], 4.0);
    let family = forms(vec![(Level::Preferred, row)]);
    let scrolled = Child::scroller(family, household_layout::Way::Down, |_, _, _| 10.0);
    let too_wide = child(|_| widget::Space::new().width(1000).height(20).into());
    let own = own_root(vec![OwnStage::given(too_wide)], OwnStage::given(scrolled));
    let frame = framed_child(own, 4.0, |content| {
        widget::container(content).padding(4.0).into()
    });
    let column = column_child(vec![ok(), frame], 4.0);
    let plan = planned(&column, ROOM);
    let faults = Faults::showing();
    let mut content = column.render(Level::Preferred, &plan, &faults);
    let mut tree = Tree::new(content.as_widget());
    content.as_widget_mut().layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, ROOM),
    );
    let found = faults.all();
    assert!(!found.is_empty());
    for fault in &found {
        assert_eq!(fault.at.steps(), [1, 0, 1, 0, 1], "{fault:?}");
    }
    // The root's own path is empty.
    assert_eq!(Path::root().steps(), [0usize; 0]);
    assert_eq!(Path::root().below(2).below(0).steps(), [2, 0]);
}
