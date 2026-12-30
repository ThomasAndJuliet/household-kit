// SPDX-License-Identifier: GPL-3.0-only

//! The choices of a control: which is chosen, what is sent, and what a test of a
//! view is told of values that are not right.

use super::super::part_tests::{mistakes_in, named};
use super::super::*;
use super::Offers;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::mouse;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Tree {
    Oak,
    Pine,
    /// One of the application's own, by its name
    Own(String),
}

fn trees() -> [Choice<Tree>; 3] {
    [
        Choice::new(Tree::Oak, "Oak"),
        Choice::new(Tree::Own("larch".into()), "Larch"),
        Choice::new(Tree::Pine, "Pine"),
    ]
}

/// The two controls that take choices, each with these.
fn controls(choices: &[Choice<Tree>], chosen: Option<&Tree>) -> [Part<'static, Tree>; 2] {
    [
        Dropdown::new(choices.to_vec(), chosen, |tree| tree).called("Tree"),
        Segments::new(choices.to_vec(), chosen, |tree| tree).called("Tree"),
    ]
    .map(|control| control.named("tree"))
}

// The chosen one is found by its value, wherever it stands, and the message is
// for a value.
#[test]
fn a_choice_is_known_by_its_value() {
    let mut turned = trees();
    turned.reverse();
    for choices in [trees(), turned] {
        for choice in &choices {
            let offers = Offers::new(choices.to_vec(), Some(&choice.value), |tree| tree);
            let chosen = offers.chosen.and_then(|at| offers.all.get(at));
            assert_eq!(chosen.map(|offer| &offer.message), Some(&choice.value));
            assert_eq!(chosen.map(|offer| &offer.words), Some(&choice.words));
        }
    }
    let view = || stages(Vec::<Part<'static, Tree>>::new(), side()).into();
    fn side() -> Part<'static, Tree> {
        Segments::new(trees(), &Tree::Oak, |tree| tree)
            .called("Tree")
            .named("tree")
            .fixed()
    }
    let room = Size::new(400.0, 60.0);
    let boxes = stages(Vec::<Part<'static, Tree>>::new(), side());
    let mut at = named(&boxes.shown(&renderer(), room).boxes(), "tree").center();
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());
    let sent = window.press(&view, at, mouse::Button::Left);
    assert_eq!(sent, [Tree::Own("larch".into())]);
    at.x = 1.0;
    let sent = window.press(&view, at, mouse::Button::Left);
    assert_eq!(sent, [Tree::Oak]);
}

// A chosen value that no choice has, and a value that two choices have, are
// mistakes of the view, in either control; nothing chosen is none.
#[test]
fn values_that_are_not_right_are_mistakes() {
    let elm = Tree::Own("elm".into());
    for chosen in [None, Some(&Tree::Pine)] {
        for control in controls(&trees(), chosen) {
            assert_eq!(mistakes_in(control), []);
        }
    }
    for control in controls(&trees(), Some(&elm)) {
        let found: Vec<_> = mistakes_in(control).into_iter().map(|(_, it)| it).collect();
        assert_eq!(found, [Mistake::ChosenIsNoChoice]);
    }
    let mut twice = trees().to_vec();
    twice.push(Choice::new(Tree::Oak, "Holm oak"));
    for control in controls(&twice, Some(&Tree::Oak)) {
        let found: Vec<_> = mistakes_in(control).into_iter().map(|(_, it)| it).collect();
        let (first, second) = (0, 3);
        assert_eq!(found, [Mistake::TwoChoicesOfOneValue { first, second }]);
    }
    let offers = Offers::new(twice, Some(&Tree::Oak), |tree| tree);
    assert_eq!(offers.chosen, Some(0));
}

// A choice needs its words also where it shows an icon.
#[test]
fn a_choice_with_no_words_is_a_mistake() {
    let icon = || cosmic::widget::icon::from_name("view-pin-symbolic");
    for words in ["", " "] {
        let mut wordless = trees().to_vec();
        wordless[1] = Choice::new(Tree::Own("larch".into()), words).icon(icon());
        for control in controls(&wordless, Some(&Tree::Oak)) {
            let found: Vec<_> = mistakes_in(control).into_iter().map(|(_, it)| it).collect();
            assert_eq!(found, [Mistake::ChoiceWithNoWords { at: 1 }]);
        }
    }
}

// A segment has its icon where its choice has one, and room for it; and one that
// is disabled sends nothing.
#[test]
fn a_segment_has_its_icon_and_can_be_disabled() {
    let room = Size::new(500.0, 60.0);
    let icon = || cosmic::widget::icon::from_name("view-pin-symbolic");
    let trees = |has_icon: bool, reason: Option<&'static str>| {
        let [oak, larch, pine] = trees();
        let larch = larch.disabled(reason);
        let larch = if has_icon { larch.icon(icon()) } else { larch };
        Segments::new([oak, larch, pine], &Tree::Oak, |tree| tree)
    };
    let width = |has_icon| {
        let segments = trees(has_icon, None);
        assert_eq!(check::<Tree, _>(&segments, &renderer()), []);
        let view = stages(
            Vec::<Part<'static, Tree>>::new(),
            row(Kind::GroupRelated, [segments.called("Tree").named("tree")]),
        );
        named(&view.shown(&renderer(), room).boxes(), "tree")
    };
    let (plain, with_icon) = (width(false), width(true));
    // Each of the three has the room of an icon and its gap: 16 and 8
    assert!((with_icon.width - plain.width - 3.0 * 24.0).abs() <= 1.0);
    for (reason, count) in [(None, 1), (Some("It is too young"), 0)] {
        let view = || {
            stages(
                Vec::<Part<'static, Tree>>::new(),
                trees(false, reason).called("Tree").fixed(),
            )
            .into()
        };
        let mut window = Mounted::new(room);
        window.frame(&view, Instant::now());
        let sent = window.press(&view, plain.center(), mouse::Button::Left);
        assert_eq!(sent.len(), count);
    }
}
