// SPDX-License-Identifier: GPL-3.0-only

//! Unbounded width: a leaf with no intrinsic width, through each path that
//! probes it, and arrangements queried with no width limit.
//!
//! A native Fill control offered unbounded width reports an infinite width.
//! Such a leaf has a size only where its declaration gives it a finite width
//! to be probed at: a minimum width (`minimum_width`), or a viewport's floor
//! (`scroll_child`). The probe must fit the width it is given, within the
//! tolerance, and give a size; a leaf measured with no valid height, and any
//! arrangement, is not probed. A caller with no width limit (`query_at` at an
//! infinite width) gets every part at its preferred width, with no surplus to
//! grow into; a column is then as wide as its widest part, and a part that
//! grows fills that.

use super::test_fixtures::*;
use super::*;
use crate::test_renderer::renderer;

/// The paragraph, as a control with no intrinsic width: one line, 10 high,
/// when unbounded.
fn unbounded_paragraph() -> Child<'static, ()> {
    unbounded(paragraph)
}

#[test]
fn a_leaf_without_intrinsic_width_measures_an_infinite_width_and_fits_nowhere() {
    let leaf = unbounded_paragraph();
    assert_eq!(measure(&leaf).preferred, Size::new(f32::INFINITY, 10.0));
    assert_eq!(
        query_at(&leaf, 100.0, 100.0),
        Err(AllocationError::InvalidInput)
    );
    assert_eq!(
        query_at(&leaf, f32::INFINITY, f32::INFINITY),
        Err(AllocationError::InvalidInput)
    );
}

// Probed at its floor of 40 the paragraph needs three lines: that is its
// preferred size, and its floor of height stays the one line it measured
// unbounded. It is allocated its preferred 40, or, growing, the whole 100,
// where it needs two lines.
#[test]
fn a_minimum_width_probes_a_leaf_without_intrinsic_width_at_the_floor() {
    let leaf = unbounded_paragraph().minimum_width(|_, _| 40.0);
    assert_eq!(
        measure(&leaf),
        MeasuredSize {
            preferred: Size::new(40.0, 30.0),
            minimum: Size::new(40.0, 10.0),
        }
    );
    assert_eq!(
        query_at(&leaf, 100.0, 100.0).map(|plan| plan.size),
        Ok(Size::new(40.0, 30.0))
    );
    assert_eq!(
        query_at(&leaf.grow(1.0), 100.0, 100.0).map(|plan| plan.size),
        Ok(Size::new(100.0, 20.0))
    );
}

#[test]
fn a_leaf_without_intrinsic_width_wider_than_its_floor_when_probed_is_invalid() {
    let leaf = unbounded(|width| Size::new(width + 5.0, 10.0)).minimum_width(|_, _| 40.0);
    assert!(measure(&leaf).minimum.width.is_nan());
    assert_eq!(
        query_at(&leaf, 100.0, 100.0),
        Err(AllocationError::InvalidInput)
    );
}

#[test]
fn a_leaf_without_intrinsic_width_that_probes_to_no_size_is_invalid() {
    for probed in [
        Size::new(40.0, f32::INFINITY),
        Size::new(40.0, f32::NAN),
        Size::new(f32::NAN, 10.0),
        Size::new(40.0, -1.0),
    ] {
        let leaf = unbounded(move |width| {
            if width.is_finite() {
                probed
            } else {
                Size::new(0.0, 10.0)
            }
        })
        .minimum_width(|_, _| 40.0);
        assert!(measure(&leaf).minimum.width.is_nan(), "{probed:?}");
        assert_eq!(
            query_at(&leaf, 100.0, 100.0),
            Err(AllocationError::InvalidInput),
            "{probed:?}"
        );
    }
}

// Unbounded in both dimensions, the leaf has no line height to keep, and is
// not probed, though at the floor it would take 40 × 10.
#[test]
fn a_leaf_without_intrinsic_width_or_height_is_not_probed() {
    let leaf = shaped(|offer| {
        if offer.width.is_infinite() {
            Size::INFINITE
        } else {
            Size::new(offer.width, 10.0)
        }
    })
    .minimum_width(|_, _| 40.0);
    assert!(measure(&leaf).minimum.width.is_nan());
    assert_eq!(
        query_at(&leaf, 100.0, 100.0),
        Err(AllocationError::InvalidInput)
    );
}

// A measurement with an infinite width is probed only when its preferred
// height and its floor of height are sizes, though the view here would take
// a size at the floor.
#[test]
fn a_leaf_without_intrinsic_width_is_probed_only_with_a_valid_height() {
    let heights = [f32::NAN, f32::INFINITY, -1.0];
    let measured = heights
        .iter()
        .map(|height| {
            (
                Size::new(f32::INFINITY, *height),
                Size::new(f32::INFINITY, 10.0),
            )
        })
        .chain(heights.iter().map(|height| {
            (
                Size::new(f32::INFINITY, 10.0),
                Size::new(f32::INFINITY, *height),
            )
        }));
    for (preferred, minimum) in measured {
        let leaf = unbounded_paragraph()
            .with_measurement(move |_, _| MeasuredSize { preferred, minimum })
            .minimum_width(|_, _| 40.0);
        assert!(
            measure(&leaf).minimum.width.is_nan(),
            "{preferred:?}, {minimum:?}"
        );
    }
}

// Only a leaf has a view to probe: a row holding the unbounded paragraph
// measures an infinite width, and a minimum width on the row gives no floor.
#[test]
fn an_arrangement_without_intrinsic_width_is_not_probed() {
    let row = row_child(vec![unbounded_paragraph()], 0.0).minimum_width(|_, _| 40.0);
    assert!(measure(&row).minimum.width.is_nan());
    assert_eq!(
        query_at(&row, 100.0, 100.0),
        Err(AllocationError::InvalidInput)
    );
}

// The view fills what it is offered, with nothing to show beyond 60 high;
// unbounded, it reports an infinite width. Probed at its floor of 40 × 10 it
// fits, so it prefers the floor's width and the 60 it measured.
#[test]
fn a_viewport_without_intrinsic_width_is_probed_at_its_floor() {
    let viewport = shaped_viewport(
        |offer| Size::new(offer.width, offer.height.min(60.0)),
        Size::new(40.0, 10.0),
    );
    assert_eq!(
        measure(&viewport),
        MeasuredSize {
            preferred: Size::new(40.0, 60.0),
            minimum: Size::new(40.0, 10.0),
        }
    );
    let plan = query_at(&viewport, 100.0, 30.0).unwrap();
    assert_eq!(plan.size, Size::new(40.0, 30.0));
    assert_eq!(plan.minimum_height(), 10.0);
}

// Unbounded in both dimensions, the viewport prefers its floor.
#[test]
fn a_viewport_without_intrinsic_size_prefers_its_floor() {
    let viewport = shaped_viewport(|offer| offer, Size::new(40.0, 10.0));
    assert_eq!(
        measure(&viewport),
        MeasuredSize {
            preferred: Size::new(40.0, 10.0),
            minimum: Size::new(40.0, 10.0),
        }
    );
}

#[test]
fn a_viewport_without_intrinsic_size_that_probes_to_more_than_its_floor_is_invalid() {
    for probed in [
        Size::new(45.0, 10.0),
        Size::new(40.0, 15.0),
        Size::new(f32::NAN, 10.0),
        Size::new(40.0, f32::INFINITY),
    ] {
        let viewport = shaped_viewport(
            move |offer| {
                if offer.width.is_infinite() {
                    offer
                } else {
                    probed
                }
            },
            Size::new(40.0, 10.0),
        );
        let measured = measure(&viewport);
        assert!(
            measured.preferred.width.is_nan() && measured.preferred.height.is_nan(),
            "{probed:?}"
        );
        assert_eq!(
            query_at(&viewport, 100.0, 100.0),
            Err(AllocationError::InvalidInput),
            "{probed:?}"
        );
    }
}

// The part that would grow does not: there is no surplus.
#[test]
fn a_row_with_no_width_limit_plans_each_part_at_its_preferred_width() {
    let row = row_child(
        vec![part(100.0, 40.0, 20.0), part(50.0, 50.0, 20.0).grow(1.0)],
        10.0,
    );
    let plan = query_at(&row, f32::INFINITY, 100.0).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 0.0], [100.0, 20.0]),
            (1, [110.0, 0.0], [50.0, 20.0]),
        ]
    );
    assert_eq!(plan.size, Size::new(160.0, 20.0));
}

// The column is planned at its preferred width, its widest part's 80, and
// the part that grows fills that.
#[test]
fn a_column_with_no_width_limit_is_planned_at_its_preferred_width() {
    let column = column_child(
        vec![part(80.0, 80.0, 20.0), part(40.0, 40.0, 20.0).grow(1.0)],
        0.0,
    );
    let plan = query_at(&column, f32::INFINITY, 100.0).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 0.0], [80.0, 20.0]),
            (1, [0.0, 20.0], [80.0, 20.0]),
        ]
    );
    assert_eq!(plan.size, Size::new(80.0, 40.0));
}

// One row, at the parts' preferred widths and the gaps: 240.
#[test]
fn a_wrap_with_no_width_limit_is_one_row() {
    let wrap = wrap_child(
        vec![
            part(80.0, 80.0, 10.0),
            part(80.0, 40.0, 20.0),
            part(60.0, 60.0, 10.0).grow(1.0),
        ],
        10.0,
    );
    let plan = query_at(&wrap, f32::INFINITY, 100.0).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 5.0], [80.0, 10.0]),
            (1, [90.0, 0.0], [80.0, 20.0]),
            (2, [180.0, 5.0], [60.0, 10.0]),
        ]
    );
    assert_eq!(plan.rows, vec![vec![0, 1, 2]]);
    assert_eq!(plan.size, Size::new(240.0, 20.0));
}

#[test]
fn a_growing_leaf_with_no_width_limit_keeps_its_preferred_width() {
    let leaf = part(50.0, 50.0, 20.0).grow(1.0);
    assert_eq!(
        query_at(&leaf, f32::INFINITY, f32::INFINITY).map(|plan| plan.size),
        Ok(Size::new(50.0, 20.0))
    );
}

// A part that grows in height fills a room's height, but with no height
// limit keeps its own.
#[test]
fn a_part_growing_in_height_with_no_height_limit_keeps_its_height() {
    let leaf = part(50.0, 50.0, 20.0).grow_height(1.0);
    assert_eq!(
        query_at(&leaf, 100.0, 80.0).map(|plan| plan.size),
        Ok(Size::new(50.0, 80.0))
    );
    assert_eq!(
        query_at(&leaf, 100.0, f32::INFINITY).map(|plan| plan.size),
        Ok(Size::new(50.0, 20.0))
    );
}

// With no height limit there is no surplus of height either: the viewport
// that grows starts from its floor of 10 (its content is 60) and has nothing
// to grow into, so the column is 20 + 10 + 10 = 40.
#[test]
fn a_column_with_no_height_limit_leaves_a_growing_viewport_at_its_floor() {
    let viewport = shaped_viewport(
        |offer| Size::new(offer.width.min(80.0), offer.height.min(60.0)),
        Size::new(80.0, 10.0),
    )
    .grow_height(1.0);
    let column = column_child(vec![part(80.0, 80.0, 20.0), viewport], 10.0);
    let plan = query_at(&column, 80.0, f32::INFINITY).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 0.0], [80.0, 20.0]),
            (1, [0.0, 30.0], [80.0, 10.0]),
        ]
    );
    assert_eq!(plan.size, Size::new(80.0, 40.0));
}

/// Render `child` from `plan` and lay it out in `room`, as a stage is
/// committed: whether the stage agrees.
fn commits(child: &Child<'static, ()>, plan: &GeometryPlan, room: Size) -> bool {
    let faults = Faults::refusing();
    let mut content = child.render(Level::Preferred, plan, &faults);
    let mut tree = Tree::new(content.as_widget());
    content.as_widget_mut().layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, room),
    );
    faults.is_empty()
}

// A viewport that grows on both axes is a boundary on both
// (`household_layout::Child::boundary`): it is planned at the room it is
// given, 200 × 100, and its view is not asked. A view smaller than that box
// (80 × 60) leaves the rest of the box empty, and the stage is committed. A
// view larger than the box (300 wide) is found when it is shown, and the
// stage is refused there.
#[test]
fn a_viewport_that_is_a_boundary_may_show_less_than_its_box_and_never_more() {
    let room = Size::new(200.0, 100.0);
    let growing = |width: f32| {
        shaped_viewport(move |_| Size::new(width, 60.0), Size::new(40.0, 10.0))
            .grow(1.0)
            .grow_height(1.0)
    };
    for (width, agrees) in [(80.0, true), (200.0, true), (300.0, false)] {
        let viewport = growing(width);
        let plan = query_at(&viewport, room.width, room.height).unwrap();
        assert_eq!(plan.size, room, "a view {width} wide");
        // Anything up to the room: the view was asked nothing.
        assert_eq!(
            plan.native_size,
            Some(ViewSizes {
                least: Size::ZERO,
                most: room
            })
        );
        assert_eq!(
            commits(&viewport, &plan, room),
            agrees,
            "a view {width} wide"
        );
    }
    // One that does not grow is still held to the size its view measured:
    // planned 80 × 60, a view that then lays out otherwise is refused.
    let steady = shaped_viewport(|_| Size::new(80.0, 60.0), Size::new(40.0, 10.0));
    let plan = query_at(&steady, room.width, room.height).unwrap();
    assert_eq!(plan.size, Size::new(80.0, 60.0));
    assert!(commits(&steady, &plan, room));
    let narrower = shaped_viewport(|_| Size::new(70.0, 60.0), Size::new(40.0, 10.0));
    assert!(!commits(&narrower, &plan, room));
}

// A viewport that grows in width only is a boundary along its width: its
// box is the width it is given, 200, and its view may be narrower. Its
// height is not a boundary: planning asked its view the height it needs at
// that width (60) and planned that, so a view that then lays out shorter
// or taller disagrees, and the stage is refused, as for any leaf.
#[test]
fn a_viewport_that_grows_in_width_only_is_held_to_the_height_its_view_was_asked() {
    let room = Size::new(200.0, 100.0);
    // One viewport, whose view is as large as the cell says: the same
    // child is planned and then shown, so only the view's size differs.
    let size = Rc::new(Cell::new(Size::new(80.0, 60.0)));
    let shown = size.clone();
    let viewport = shaped_viewport(move |_| shown.get(), Size::new(40.0, 10.0)).grow(1.0);
    let plan = query_at(&viewport, room.width, room.height).unwrap();
    assert_eq!(plan.size, Size::new(200.0, 60.0));
    // Any width up to 200, and exactly the 60 it answered.
    assert_eq!(
        plan.native_size,
        Some(ViewSizes {
            least: Size::new(0.0, 60.0),
            most: Size::new(200.0, 60.0)
        })
    );
    for (view, agrees) in [
        // As it was asked: narrower than its box, as high as planned.
        (Size::new(80.0, 60.0), true),
        // Narrower still: its width is a boundary.
        (Size::new(50.0, 60.0), true),
        // Shorter when it is shown than when it was asked, and taller.
        (Size::new(80.0, 50.0), false),
        (Size::new(80.0, 70.0), false),
        // Wider than the box is refused, as ever.
        (Size::new(300.0, 60.0), false),
    ] {
        size.set(view);
        assert_eq!(
            commits(&viewport, &plan, room),
            agrees,
            "a view of {view:?}"
        );
    }

    let growing = |shape: fn(Size) -> Size| shaped_viewport(shape, Size::new(40.0, 10.0)).grow(1.0);
    // Content shorter than the floor: the box is the floor, 200 × 10, and
    // the view may be anything from the 6 it said it needs to the box's 10:
    // one that shrinks is the first, one that fills its height the second.
    let short = growing(|_| Size::new(80.0, 6.0));
    let plan = query_at(&short, room.width, room.height).unwrap();
    assert_eq!(plan.size, Size::new(200.0, 10.0));
    assert_eq!(
        plan.native_size,
        Some(ViewSizes {
            least: Size::new(0.0, 6.0),
            most: Size::new(200.0, 10.0)
        })
    );
    assert!(commits(&short, &plan, room));
}

// A viewport that grows in height only is asked its width once, in
// unbounded room (80), and nothing in the box it is then given, 80 × 100:
// its view may be smaller than that box on both axes, and not larger.
#[test]
fn a_viewport_that_grows_in_height_only_may_show_less_on_both_axes() {
    let room = Size::new(200.0, 100.0);
    let size = Rc::new(Cell::new(Size::new(80.0, 60.0)));
    let shown = size.clone();
    let viewport = shaped_viewport(move |_| shown.get(), Size::new(40.0, 10.0)).grow_height(1.0);
    let plan = query_at(&viewport, room.width, room.height).unwrap();
    assert_eq!(plan.size, Size::new(80.0, 100.0));
    assert_eq!(
        plan.native_size,
        Some(ViewSizes {
            least: Size::ZERO,
            most: Size::new(80.0, 100.0)
        })
    );
    for (view, agrees) in [
        (Size::new(80.0, 60.0), true),
        (Size::new(60.0, 60.0), true),
        (Size::new(80.0, 100.0), true),
        (Size::new(90.0, 60.0), false),
        (Size::new(80.0, 110.0), false),
    ] {
        size.set(view);
        assert_eq!(
            commits(&viewport, &plan, room),
            agrees,
            "a view of {view:?}"
        );
    }
}

// Scrollers as apps write them, laid out through a list of stages: what
// planning records for the view is what the view may be when it is shown.

/// Whether `page`, as the one stage of a list that fills its room, is
/// committed in `room`.
fn shows(page: Child<'static, ()>, room: Size) -> bool {
    let mut widget = stages(vec![Stage::new(Level::Preferred, page)]).height(Length::Fill);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    widget.layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, room),
    );
    widget.selection().is_some_and(Result::is_ok)
}

// A scroller that grows in width only, whose content (20 high) is shorter
// than its floor (44). Asked the height it needs, the view answers 20; its
// box is the floor, 44. A view that fills its height is 44 high when it is
// shown, and one that shrinks is 20: both are what was planned.
#[test]
fn a_width_only_scroller_with_content_shorter_than_its_floor_shows_filling_or_shrinking() {
    let room = Size::new(300.0, 200.0);
    let scroller = |height: Length| {
        scroll_child(
            move |_| {
                cosmic::iced::widget::scrollable(widget::Space::new().width(100).height(20))
                    .height(height)
                    .into()
            },
            Size::new(180.0, 44.0),
        )
        .grow(1.0)
    };
    assert!(shows(scroller(Length::Fill), room), "filling its height");
    assert!(shows(scroller(Length::Shrink), room), "shrinking");
}

// The same for the kit's own list, which always fills its height: a short
// list of one row 20 high, growing in width only, over a floor of 44.
#[test]
fn a_short_scroll_list_growing_in_width_only_is_shown() {
    use crate::scroll_list::{
        Estimate, EstimateClass, ItemSpec, ListChild, ListState, scroll_list,
    };
    // The list borrows its retained state; a test keeps it for good.
    let state: &'static ListState<u64> = Box::leak(Box::new(ListState::new()));
    let list = scroll_child(
        move |_| {
            scroll_list(state)
                .items(
                    1,
                    1,
                    |index| ItemSpec {
                        key: index as u64,
                        revision: 1,
                        class: EstimateClass(0),
                        gap: 0.0,
                        shown: true,
                        navigable: false,
                    },
                    |_| Estimate::Fixed { ems: 20.0 / 15.0 },
                    |_| ListChild::new(widget::Space::new().width(Length::Fill).height(20)),
                )
                .into()
        },
        Size::new(180.0, 44.0),
    )
    .grow(1.0);
    assert!(shows(list, Size::new(300.0, 200.0)));
}

// A scroller that grows in width, inside a frame or forms that grow in
// height and pass it that growth: it is offered the room's height and its
// content is not asked. Its view, which shrinks to its content's 60, is
// smaller than the box, and that is what was planned.
#[test]
fn a_width_only_scroller_given_growth_in_height_by_a_frame_or_forms_may_show_less() {
    let room = Size::new(300.0, 300.0);
    let scroller = || {
        scroll_child(
            |_| cosmic::iced::widget::scrollable(widget::Space::new().width(80).height(60)).into(),
            Size::new(80.0, 40.0),
        )
        .grow(1.0)
    };
    let framed = framed_child(scroller(), 0.0, |content| content).grow_height(1.0);
    assert!(shows(column_child(vec![framed], 0.0), room), "in a frame");
    let family = forms(vec![(Level::Preferred, scroller())]).grow_height(1.0);
    assert!(shows(column_child(vec![family], 0.0), room), "in forms");
    // A view that fills its height is the box, in either.
    let filling = scroll_child(
        |_| {
            cosmic::iced::widget::scrollable(widget::Space::new().width(80).height(60))
                .height(Length::Fill)
                .into()
        },
        Size::new(80.0, 40.0),
    )
    .grow(1.0);
    let framed = framed_child(filling, 0.0, |content| content).grow_height(1.0);
    assert!(shows(column_child(vec![framed], 0.0), room), "filling");
}

// A scroller that grows in width only, whose view takes a shorter form in
// less height: a list of two stages, 60 high and 30 high, over a floor of
// 80 × 40, in a room 300 × 50. Asked the height it needs, in unbounded
// height, the view answers 60. Its box is the room's 50. That question was
// not about the box, so the view is not held to 50: shown there, the list
// finds its first stage too high and shows its second, 30 high, which fits.
#[test]
fn a_width_only_scroller_whose_view_takes_a_shorter_form_in_its_box_is_shown() {
    let scroller = scroll_child(
        |_| {
            stages(vec![
                Stage::new(Level::Preferred, sized(80.0, 60.0)),
                Stage::new(Level::Preferred, sized(80.0, 30.0)),
            ])
            .into()
        },
        Size::new(80.0, 40.0),
    )
    .grow(1.0);
    let room = Size::new(300.0, 50.0);
    assert!(shows(scroller.clone(), room), "the stage is committed");
    // Planned 300 × 50, with any height up to 50 allowed.
    let plan = query_at(&scroller, room.width, room.height).unwrap();
    assert_eq!(plan.size, room);
    assert_eq!(
        plan.native_size,
        Some(ViewSizes {
            least: Size::ZERO,
            most: room
        })
    );
}
