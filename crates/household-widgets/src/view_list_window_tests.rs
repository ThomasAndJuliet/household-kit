// SPDX-License-Identifier: GPL-3.0-only

//! Which items are chosen, by itself: no view, and lengths that are told.

use super::super::place::{Boxes, RoomOf};
use super::*;
use std::rc::Rc;

/// `count` items in one group, with these hidden.
fn items(count: usize, hidden: &[usize]) -> Vec<Item> {
    let item = |at: usize| {
        let key = Name::from(format!("tree-{at}"));
        Item::built(key, "wood".into(), !hidden.contains(&at))
    };
    (0..count).map(item).collect()
}

/// The first control in the item of this key.
fn first_in(key: &'static str) -> Control {
    Control {
        room: RoomOf::Item(key.into()),
        number: 0,
    }
}

/// The numbers of the items that are built.
fn built(items: &[Item]) -> Vec<usize> {
    let built = items.iter().enumerate().filter(|(_, item)| item.built);
    built.map(|(at, _)| at).collect()
}

/// Lay `items` out in a view 100 high, every item that is built `length` long.
fn lay_out(reader: &mut Reader, items: &[Item], length: f32) -> f32 {
    let mut boxes = Boxes::default();
    boxes.column(0.0..100.0);
    boxes.group("wood".into(), 0.0..f32::MAX);
    let mut top = 0.0;
    for item in items.iter().filter(|item| item.shown) {
        if item.built {
            boxes.item(item.key.clone(), top..top + length);
            top += length;
        } else {
            boxes.left_out(item.key.clone(), top..top + item.length);
            top += item.length;
        }
    }
    let most = (top - 100.0).max(0.0);
    reader.laid_out(items.into(), Rc::new(boxes), 100.0, most)
}

/// Choose and lay out until enough is built, and say how many views it took.
fn settle(reader: &mut Reader, items: &mut [Item], length: f32) -> usize {
    for views in 1..100 {
        reader.choose(items);
        let top = lay_out(reader, items, length);
        if !reader.is_short(top) {
            return views;
        }
    }
    panic!("a list goes on asking for views");
}

// A view of 100 and items of 10: ten are seen, ten are built before and ten after.
#[test]
fn a_views_height_is_built_either_side() {
    let mut reader = Reader::default();
    let mut all = items(1000, &[]);
    settle(&mut reader, &mut all, 10.0);
    reader.choose(&mut all);
    assert_eq!(built(&all), Vec::from_iter(0..20), "at the top");
    reader.go_to(Jump::Item("tree-500".into(), Reveal::Start));
    settle(&mut reader, &mut all, 10.0);
    reader.choose(&mut all);
    assert_eq!(built(&all), Vec::from_iter(490..520));
    // At the end the view begins above the item that was gone to.
    reader.go_to(Jump::Item("tree-999".into(), Reveal::Start));
    settle(&mut reader, &mut all, 10.0);
    reader.choose(&mut all);
    assert_eq!(built(&all), Vec::from_iter(970..1000), "at the end");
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

// The item that has the focus is built wherever it is. The hidden are never
// counted: with all but every tenth hidden, ten times as many are gone through.
#[test]
fn the_focus_is_built_and_the_hidden_have_no_length() {
    let hidden: Vec<_> = (0..1000).filter(|at| at % 10 != 0).collect();
    let mut reader = Reader::default();
    let mut all = items(1000, &hidden);
    settle(&mut reader, &mut all, 10.0);
    reader.focused = Some(first_in("tree-700"));
    reader.choose(&mut all);
    let shown: Vec<_> = built(&all).into_iter().filter(|at| at % 10 == 0).collect();
    let expected = (0..20).map(|at| at * 10).chain([700]);
    assert_eq!(shown, Vec::from_iter(expected));
}

// The next stop is an item that is left out where one may have a control before
// the next control there is. One in which the search has looked is passed over, and
// the next search looks in it again.
#[test]
fn the_next_stop_passes_over_items_with_no_control() {
    let mut reader = Reader::default();
    let mut all = items(6, &[]);
    let leave_out = |all: &mut [Item], is_left_out: bool| {
        for item in &mut all[2..4] {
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
