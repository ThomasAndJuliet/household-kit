// SPDX-License-Identifier: GPL-3.0-only

//! The widget of a list's scroller by itself, laid out as a holder lays it out.

use super::*;
use crate::test_renderer::renderer;
use crate::view::{self, ColumnWidth, Group, IntoPart, Kind, Label, ListState, Reveal, measures};

/// A list of three trees, each 100 high, under a heading 30 high, with
/// its boxes told and not planned.
fn listed(state: &ListState) -> Listed<'static, ()> {
    let hill = Group::new(Kind::SettingsSection, "hill").items(
        ["pine", "elm", "larch"],
        |tree| *tree,
        |tree| Some(Label::new(tree).into_part()),
    );
    let list = view::list(state, |_| ()).groups([hill]);
    let scroller = list.in_one_column(ColumnWidth::up_to(measures::LABEL));
    let child: Child<'static, ()> = scroller.into_part().into();
    let list = child.part.note().list.clone().expect("a list's scroller");
    let mut boxes = Boxes::default();
    boxes.column();
    boxes.group("hill".into(), 0.0..330.0);
    for (tree, top) in [("pine", 30.0), ("elm", 130.0), ("larch", 230.0)] {
        boxes.item(tree.into(), top..top + 100.0);
    }
    let content = cosmic::widget::Space::new().width(100).height(330);
    let scrollable = cosmic::iced::widget::scrollable(content).height(Length::Fill);
    Listed::new(scrollable, list, boxes)
}

/// Lay `listed` out `height` high, and say how far it is scrolled.
fn top(listed: &mut Listed<'_, ()>, tree: &mut Tree, height: f32) -> f32 {
    let limits = layout::Limits::new(Size::ZERO, Size::new(100.0, height));
    let renderer = renderer();
    let node = listed.layout(tree, &renderer, &limits);
    let layout = Layout::new(&node);
    let stands = listed.probe(&mut tree.children, layout, &renderer, None);
    stands.expect("it scrolls").top
}

// One widget is laid out more than once, in rooms of other heights, before it is
// drawn. Each layout has the boxes and the place, and one that only measures
// makes no jump.
#[test]
fn one_widget_can_be_laid_out_again() {
    let mut state = ListState::new();
    let mut listed = listed(&state);
    let mut tree = Tree::new(&listed as &dyn Widget<(), Theme, Renderer>);
    assert_eq!(top(&mut listed, &mut tree, 60.0), 0.0);
    state.reveal("elm", Reveal::Start);
    let measuring = speculate();
    assert_eq!(top(&mut listed, &mut tree, 60.0), 0.0);
    drop(measuring);
    for height in [60.0, 90.0, 250.0, 60.0] {
        let most: f32 = 330.0 - height;
        let expected = most.min(130.0);
        assert_eq!(top(&mut listed, &mut tree, height), expected, "{height}");
    }
}
