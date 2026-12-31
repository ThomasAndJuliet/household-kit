// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::Pixels;

#[test]
fn decorator_preserves_structured_ranges_and_runs_once_at_the_selected_boundary() {
    let renderer = renderer();
    let calls = Rc::new(Cell::new(0));
    let observed = calls.clone();
    let component: Child<'_, ()> = forms(vec![(
        Level::Preferred,
        row_child(
            vec![
                child(|_| widget::Space::new().width(100).height(20).into())
                    .minimum_width(|_, _| 40.0),
                child(|_| widget::Space::new().width(20).height(20).into()),
            ],
            0.0,
        ),
    )]);
    let before = component.query(Level::Mild, &renderer);
    let plain = component
        .query_at(Level::Mild, &renderer, Size::new(80.0, 40.0))
        .unwrap();
    let component = component.map_view(move |content| {
        observed.set(observed.get() + 1);
        widget::container(content).into()
    });
    assert_eq!(component.query(Level::Mild, &renderer), before);
    assert_eq!(before.minimum.width, 60.0);
    assert_eq!(
        component
            .query_at(Level::Mild, &renderer, Size::new(80.0, 40.0))
            .unwrap(),
        plain
    );
    assert_eq!(calls.get(), 0);
    let mut root = stages(vec![Stage::new(Level::Mild, component)]);
    let node = root.layout(
        &mut Tree::empty(),
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 40.0)),
    );
    assert!(root.selection().unwrap().is_ok());
    assert_eq!(root.selection().unwrap().as_ref().unwrap().geometry, plain);
    assert_eq!(node.children()[0].size(), plain.size);
    assert_eq!(calls.get(), 1);
}

// What decorates a box may paint it, so its edge is seen: it stands by its box.
#[test]
fn a_decorated_box_hangs_over_nothing() {
    let word = || {
        let word: Child<'_, ()> = child(|_| widget::Space::new().width(100).height(20).into());
        word.seen_within(|_| Sides::both(16.0))
    };
    let starts_at = |word: Child<'static, ()>| {
        let frame = inset_child(word, 24.0, None, None);
        let room = Size::new(300.0, 300.0);
        let plan = frame.query_at(Level::Preferred, &renderer(), room);
        plan.expect("it fits").children[0].position.x
    };
    assert_eq!(starts_at(word()), 8.0);
    let decorated = word().map_view(|content| widget::container(content).into());
    assert_eq!(starts_at(decorated), 24.0);
}

#[test]
fn padding_decorator_is_rejected_even_inside_a_fixed_parent_slot() {
    let renderer = renderer();
    for horizontal_only in [false, true] {
        let invalid: Child<'_, ()> = row_child(
            vec![child(|_| widget::Space::new().width(40).height(20).into())],
            0.0,
        )
        .map_view(move |content| {
            let padding = if horizontal_only {
                cosmic::iced::Padding::new(0.0).left(4).right(4)
            } else {
                cosmic::iced::Padding::new(4.0)
            };
            widget::container(content).padding(padding).into()
        });
        let component = row_child(vec![invalid], 0.0);
        let mut root = stages(vec![Stage::new(Level::Preferred, component)]);
        let node = root.layout(
            &mut Tree::empty(),
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(100.0, 100.0)),
        );
        assert!(
            root.selection().unwrap().is_err(),
            "horizontal_only={horizontal_only}"
        );
        assert_eq!(node.children()[0].size(), Size::ZERO);
    }
}

#[test]
fn direct_decorated_leaf_view_also_rejects_changed_geometry() {
    let renderer = renderer();
    let leaf: Child<'_, ()> = child(|_| widget::Space::new().width(40).height(20).into())
        .map_view(|content| widget::container(content).padding(4).into());
    assert_eq!(
        leaf.query(Level::Preferred, &renderer).preferred,
        Size::new(40.0, 20.0)
    );
    let mut view = leaf.view(Level::Preferred);
    let mut tree = Tree::new(view.as_widget());
    tree.diff(view.as_widget_mut());
    let node = view.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(80.0, 80.0)),
    );
    assert_eq!(node.size(), Size::ZERO);
}

/// A name over a longer description, both filling the width they are
/// given: the label half of a settings row, as a native column.
#[expect(
    clippy::disallowed_methods,
    reason = "the toolkit's settings row in the toolkit's own type, 14 on 21 and 12 on 17, which no style is"
)]
fn label_column() -> Element<'static, ()> {
    widget::column::with_children(vec![
        widget::row::with_children(vec![
            widget::text("Label")
                .size(14)
                .line_height(cosmic::iced::widget::text::LineHeight::Absolute(Pixels(21.0)))
                .into(),
        ])
        .width(Length::Fill)
        .into(),
        widget::text("A longer description with several words that wraps onto many caption lines at the offered width.")
            .size(12)
            .line_height(cosmic::iced::widget::text::LineHeight::Absolute(Pixels(17.0)))
            .width(Length::Fill)
            .into(),
    ])
    .spacing(3)
    .width(Length::Fill)
    .into()
}

/// The control half: a button in a box 90 by 32.
fn control_box() -> Element<'static, ()> {
    widget::container(widget::button::text("Action").on_press(()))
        .width(90)
        .height(32)
        .into()
}

/// The label half of a settings row as a part of a layout.
fn settings_label() -> Child<'static, ()> {
    child(|_| label_column())
        .minimum_width(|_, _| 40.0)
        .grow(1.0)
}

fn settings_row() -> Child<'static, ()> {
    let label = settings_label();
    let control = child(|_| control_box()).weight(0.0);
    row_child(vec![label, control], 8.0)
}

// A part of a layout stands where its plan puts it, whatever decorates
// the part that holds it. A decoration is given the decorated part as one
// element, a box of the part's size, and what it does with its own node
// does not re-place the parts inside that box. Here a settings row is
// decorated with `Level`, which moves the last child of the node it is
// given: under it the row's control stands at the place its plan gives
// it, the middle of the row's height, as in the same row undecorated. A
// part of a layout is levelled by its plan (a top-aligned row), and
// `Level` is for a native row.
//
// The decoration changes nothing of the plan either: the row is measured
// and planned the same with it and without.
#[test]
fn a_control_in_a_decorated_row_of_a_layout_stands_at_its_plans_place() {
    let renderer = renderer();
    let available = Size::new(240.0, 400.0);
    let plain = settings_row();
    let decorated =
        settings_row().map_view(|content| crate::Level::new(content).text_first().into());
    let expected = plain
        .query_at(Level::Preferred, &renderer, available)
        .unwrap();
    assert!(expected.size.height > 41.0);
    assert_eq!(
        decorated
            .query_at(Level::Preferred, &renderer, available)
            .unwrap(),
        expected
    );
    // The control's box in the plan: 90 by 32, in the middle of the row's
    // height.
    let [_, control] = &expected.children[..] else {
        panic!("a label and a control: {expected:?}");
    };
    let planned = Rectangle::new(control.position, control.geometry.size);
    assert_eq!(planned.size(), Size::new(90.0, 32.0));
    assert_eq!(planned.y, (expected.size.height - 32.0) / 2.0);

    let mut plain_root = stages(vec![Stage::new(Level::Preferred, plain)]);
    let mut decorated_root = stages(vec![Stage::new(Level::Preferred, decorated)]);
    let limits = layout::Limits::new(Size::ZERO, available);
    let mut plain_tree = Tree::empty();
    let mut decorated_tree = Tree::empty();
    let plain_node = plain_root.layout(&mut plain_tree, &renderer, &limits);
    let decorated_node = decorated_root.layout(&mut decorated_tree, &renderer, &limits);
    assert!(plain_root.selection().unwrap().is_ok());
    assert!(decorated_root.selection().unwrap().is_ok());
    assert_eq!(decorated_node.size(), plain_node.size());
    // The list's one child is the box the rendering stands in. Undecorated,
    // the row is that box's child and the control the row's second.
    // Decorated, the decoration stands between, with the node of the box
    // it was given as its own.
    let stands_in = |node: &layout::Node| node.children()[0].clone();
    assert_eq!(stands_in(&plain_node).size(), expected.size);
    assert_eq!(stands_in(&decorated_node).size(), expected.size);
    let plain_row = stands_in(&plain_node).children()[0].clone();
    let decorated_row = stands_in(&decorated_node).children()[0].children()[0].clone();
    assert_eq!(plain_row.children()[1].bounds(), planned);
    assert_eq!(decorated_row.children()[1].bounds(), planned);
    assert_eq!(decorated_row.bounds(), Rectangle::with_size(expected.size));
    #[cfg(feature = "a11y")]
    {
        let plain_nodes = plain_root.a11y_nodes(
            Layout::new(&plain_node),
            &plain_tree,
            mouse::Cursor::Unavailable,
        );
        let decorated_nodes = decorated_root.a11y_nodes(
            Layout::new(&decorated_node),
            &decorated_tree,
            mouse::Cursor::Unavailable,
        );
        assert!(!plain_nodes.root().is_empty());
        assert_eq!(decorated_nodes.root().len(), plain_nodes.root().len());
    }
}

#[test]
fn allocated_fill_label_occupies_its_width_and_keeps_the_declared_useful_floor() {
    let renderer = renderer();
    let label = settings_label();
    let floor = label.clone().minimum_width(|_, _| 160.0);
    let offer = floor.query(Level::Preferred, &renderer);
    assert_eq!(offer.minimum.width, 160.0);
    assert!(offer.preferred.width >= 160.0);
    assert!(
        floor
            .query_at(Level::Preferred, &renderer, Size::new(159.0, 400.0))
            .is_err()
    );

    let geometry = label
        .query_at(Level::Preferred, &renderer, Size::new(142.0, 400.0))
        .unwrap();
    assert_eq!(geometry.size.width, 142.0);
    assert_eq!(geometry.native_size.unwrap().most.width, 142.0);
    let mut view = label.view(Level::Preferred);
    let mut tree = Tree::new(view.as_widget());
    tree.diff(view.as_widget_mut());
    let node = view.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::with_compression(
            Size::ZERO,
            Size::new(142.0, f32::INFINITY),
            Size::new(false, true),
        ),
    );
    assert_eq!(Some(ViewSizes::exactly(node.size())), geometry.native_size);
    let [native_label_row, native_description] = node.children() else {
        panic!("native setting label and description must remain a column");
    };
    assert_eq!(native_label_row.size().width, 142.0);
    assert_eq!(native_description.size().width, 142.0);
    assert!(
        native_label_row.children()[0].size().width > 0.0,
        "native label text must have usable shaped width"
    );
    assert!(
        native_description.size().height > 17.0,
        "caption must wrap at allocated width"
    );
    // The same text requires less height when the parent supplies more width.
    let wider = label
        .query_at(Level::Preferred, &renderer, Size::new(300.0, 400.0))
        .unwrap();
    assert!(geometry.size.height > wider.size.height);
}
