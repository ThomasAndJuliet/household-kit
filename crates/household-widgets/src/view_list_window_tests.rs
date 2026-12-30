// SPDX-License-Identifier: GPL-3.0-only

//! Which items are chosen, by itself: no view, and lengths that are told.

use super::super::place::Boxes;
use super::*;
use std::rc::Rc;

/// `count` items in one group, with these hidden.
fn items(count: usize, hidden: &[usize]) -> Items {
    let item = |at: usize| {
        let key = Name::from(format!("tree-{at}"));
        Item::built(key, "wood".into(), !hidden.contains(&at))
    };
    Items((0..count).map(item).collect())
}

/// The numbers of the items that are built.
fn built(items: &Items) -> Vec<usize> {
    let built = items.0.iter().enumerate().filter(|(_, item)| item.built);
    built.map(|(at, _)| at).collect()
}

/// Lay `items` out in a view 100 high, every item that is built `length` long.
fn lay_out(reader: &mut Reader, items: &Items, length: f32) -> f32 {
    let mut boxes = Boxes::of(Rc::new(items.clone()));
    boxes.column(0.0..100.0);
    boxes.group("wood".into(), 0.0..f32::MAX);
    let mut top = 0.0;
    for (at, item) in items.0.iter().enumerate().filter(|(_, item)| item.shown) {
        let length = if item.built { length } else { item.length };
        if item.built {
            boxes.item(at, top, length);
        } else {
            boxes.left_out(at..at + 1, 0.0, top, length);
        }
        top += length;
    }
    let most = (top - 100.0).max(0.0);
    reader.laid_out(Rc::new(boxes), 100.0, most)
}

/// Choose and lay out until enough is built, and say how many views it took.
fn settle(reader: &mut Reader, items: &mut Items, length: f32) -> usize {
    for views in 1..100 {
        reader.choose(items);
        let top = lay_out(reader, items, length);
        if !reader.is_short(top) {
            return views;
        }
    }
    panic!("a list goes on asking for views");
}

/// All that a view 100 high which begins at `top` shows is built, each item `length`
/// long, and no more than a few such views have room for.
fn assert_built_round(items: &Items, top: f32, length: f32) {
    let built = built(items);
    let seen = |at: &usize| {
        let start = *at as f32 * length;
        start < top + 100.0 && start + length > top
    };
    let mut seen = (0..items.0.len()).filter(seen);
    assert!(seen.all(|at| built.contains(&at)), "{top}: {built:?}");
    let room = 5.0 * 100.0 / length + 5.0;
    assert!(built.len() as f32 <= room, "{top}: {built:?}");
}

// At the top, in the middle and at the end, where the view begins above the item
// that was gone to.
#[test]
fn what_is_seen_is_built_and_little_more() {
    for length in [10.0, 35.0] {
        let mut reader = Reader::default();
        let mut all = items(1000, &[]);
        for (to, at) in [("tree-0", 0.0), ("tree-500", 500.0), ("tree-999", 999.0)] {
            reader.go_to(Jump::Item(to.into(), Reveal::Start));
            settle(&mut reader, &mut all, length);
            reader.choose(&mut all);
            let top = (at * length).min(1000.0 * length - 100.0);
            assert_built_round(&all, top, length);
        }
    }
}

// Lengths that are far from what they were taken to be, either way, bring no
// endless asking, and then no more is built than the rest asks for.
#[test]
fn wrong_estimates_come_to_an_end() {
    for length in [0.5, 3.0, 40.0, 900.0] {
        let mut reader = Reader::default();
        let mut all = items(5000, &[]);
        let views = settle(&mut reader, &mut all, length);
        assert!(views < 12, "{views} views for {length}");
        reader.go_to(Jump::Item("tree-2500".into(), Reveal::Nearest));
        let views = settle(&mut reader, &mut all, length);
        assert!(views <= 2, "{views} views for {length}");
    }
}

// The item that has the focus is built when the reader is far away, and no other
// that was built beside it. The hidden are never counted: with all but every tenth
// hidden, ten times as many are gone through.
#[test]
fn the_focus_is_built_and_the_hidden_have_no_length() {
    let hidden: Vec<_> = (0..1000).filter(|at| at % 10 != 0).collect();
    let mut reader = Reader::default();
    let mut all = items(1000, &hidden);
    reader.go_to(Jump::Item("tree-700".into(), Reveal::Start));
    settle(&mut reader, &mut all, 10.0);
    // It is at the top.
    let top = lay_out(&mut reader, &all, 10.0);
    let control = Rectangle::new((10.0, top + 2.0).into(), (50.0, 6.0).into());
    assert!(reader.focus_moved(&Controls {
        boxes: vec![control],
        focused: Some(0),
    }));
    reader.go_to(Jump::Top);
    settle(&mut reader, &mut all, 10.0);
    reader.choose(&mut all);
    let mut built = built(&all);
    built.retain(|at| at % 10 == 0);
    assert_eq!(built.pop(), Some(700));
    let shown: Vec<_> = all.0.into_iter().step_by(10).collect();
    assert!(built.iter().all(|at| *at < 500), "{built:?}");
    assert!((0..10).all(|at| shown[at].built), "what is seen");
}

// The next stop is an item that is left out where one may have a control before
// the next control there is. One in which the search has looked is passed over, and
// the next search looks in it again.
#[test]
fn the_next_stop_passes_over_items_with_no_control() {
    let mut reader = Reader::default();
    let mut all = items(6, &[]);
    let leave_out = |all: &mut Items, is_left_out: bool| {
        for item in &mut all.0[2..4] {
            (item.built, item.length) = (!is_left_out, 10.0);
        }
    };
    leave_out(&mut all, true);
    lay_out(&mut reader, &all, 10.0);
    // One in tree 1, one in tree 4.
    let at = |focused| Controls {
        boxes: [12.0, 42.0]
            .map(|top| Rectangle::new((10.0, top).into(), (50.0, 6.0).into()))
            .into(),
        focused: Some(focused),
    };
    assert!(reader.focus_moved(&at(0)));
    assert!(!reader.focus_moved(&at(0)), "it is where it was");
    let first = Stop::LeftOut("tree-2".into());
    assert_eq!(reader.next_stop(&at(0), true), first);
    let last = Stop::LeftOut("tree-3".into());
    assert_eq!(reader.next_stop(&at(1), false), last);
    assert_eq!(reader.next_stop(&at(0), false), Stop::End);
    assert_eq!(reader.next_stop(&at(1), true), Stop::End);
    // They are built for the search, and have none.
    reader.seek("tree-2".into(), true);
    leave_out(&mut all, false);
    lay_out(&mut reader, &all, 10.0);
    reader.looked(&at(0));
    leave_out(&mut all, true);
    lay_out(&mut reader, &all, 10.0);
    assert_eq!(reader.next_stop(&at(0), true), Stop::Control(1));
    reader.seek_no_more();
    assert_eq!(reader.next_stop(&at(0), true), first);
}
