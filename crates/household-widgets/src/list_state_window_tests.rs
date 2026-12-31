// SPDX-License-Identifier: GPL-3.0-only

//! Which items are chosen, by itself: no view, and lengths that are told.

use super::super::place::Boxes;
use super::*;
use std::rc::Rc;

/// A list's items, and which of them the last view built.
struct All {
    items: Rc<Items>,
    built: Built,
}

/// `count` items in one group, with these hidden.
fn items(count: usize, hidden: &[usize]) -> All {
    let item = |at: usize| (Name::from(format!("tree-{at}")), !hidden.contains(&at));
    All {
        items: Rc::new(Items::for_test("wood", (0..count).map(item).collect())),
        built: Built::default(),
    }
}

/// The numbers of the items that are built.
fn built(all: &All) -> Vec<usize> {
    let parts = all.built.cut(0..all.items.len()).into_iter();
    parts
        .filter(|part| part.1)
        .flat_map(|part| part.0)
        .collect()
}

/// Lay `all` out in a view 100 high, every item that is built `length` long.
fn lay_out(reader: &mut Reader, all: &All, length: f32) -> f32 {
    let mut boxes = Boxes::of(all.items.clone());
    boxes.column(0.0..100.0);
    boxes.group("wood".into(), 0.0..f32::MAX);
    let mut top = 0.0;
    for (run, is_built) in all.built.cut(0..all.items.len()) {
        if is_built {
            for at in run.filter(|at| all.items.is_shown(*at)) {
                boxes.item(at, top, length);
                top += length;
            }
        } else {
            let length = all.items.length_of(run.clone(), 0.0).length;
            boxes.left_out(run, 0.0, top, length);
            top += length;
        }
    }
    let most = (top - 100.0).max(0.0);
    reader.laid_out(Rc::new(boxes), 100.0, most)
}

/// The next view of `all`.
fn choose(reader: &Reader, all: &mut All) {
    all.items = Rc::new(all.items.again());
    all.built = reader.choose(&all.items, Vec::new());
}

/// Choose and lay out until enough is built, and say how many views it took.
fn settle(reader: &mut Reader, all: &mut All, length: f32) -> usize {
    for views in 1..100 {
        choose(reader, all);
        let top = lay_out(reader, all, length);
        if !reader.is_short(top) {
            return views;
        }
    }
    panic!("a list goes on asking for views");
}

/// All that a view 100 high which begins at `top` shows is built, each item `length`
/// long, and no more than a few such views have room for.
fn assert_built_round(all: &All, top: f32, length: f32) {
    let built = built(all);
    let seen = |at: &usize| {
        let start = *at as f32 * length;
        start < top + 100.0 && start + length > top
    };
    let mut seen = (0..all.items.len()).filter(seen);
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
            choose(&reader, &mut all);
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
    assert!(reader.focus_moved(
        &Controls {
            boxes: vec![control],
            focused: Some(0),
        },
        false
    ));
    reader.go_to(Jump::Top);
    settle(&mut reader, &mut all, 10.0);
    choose(&reader, &mut all);
    let mut built = built(&all);
    built.retain(|at| at % 10 == 0);
    assert_eq!(built.pop(), Some(700));
    assert!(built.iter().all(|at| *at < 500), "{built:?}");
    assert!((0..10).all(|at| built.contains(&(at * 10))), "what is seen");
}

// The next stop is an item that is left out where one may have a control before
// the next control there is. One in which the search has looked is passed over, and
// the next search looks in it again.
#[test]
fn the_next_stop_passes_over_items_with_no_control() {
    let mut reader = Reader::default();
    let mut all = items(6, &[]);
    let leave_out = |all: &mut All, is_left_out: bool| {
        all.built = if is_left_out {
            Built::of(vec![4..6, 0..2])
        } else {
            Built::of(vec![0..2, 2..6])
        };
    };
    // So that the length of each is known.
    leave_out(&mut all, false);
    lay_out(&mut reader, &all, 10.0);
    leave_out(&mut all, true);
    lay_out(&mut reader, &all, 10.0);
    // One in tree 1, one in tree 4.
    let at = |focused| Controls {
        boxes: [12.0, 42.0]
            .map(|top| Rectangle::new((10.0, top).into(), (50.0, 6.0).into()))
            .into(),
        focused: Some(focused),
    };
    assert!(reader.focus_moved(&at(0), false));
    assert!(!reader.focus_moved(&at(0), false), "it is where it was");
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
    reader.looked();
    leave_out(&mut all, true);
    lay_out(&mut reader, &all, 10.0);
    assert_eq!(reader.next_stop(&at(0), true), Stop::Control(1));
    reader.seek_no_more();
    assert_eq!(reader.next_stop(&at(0), true), first);
}

// Stepping over 5,000 rows of varying heights with Up, Down, Home, End, PageUp
// and PageDown skips hidden rows and rows with no stop, clamps at ends, and
// keeps the row in hand built wherever the viewport stands.
#[test]
fn stepping_in_hand_moves_across_rows_of_varying_heights() {
    use super::super::keyboard::{FocusedRow, KeyboardInput, StepCandidate, StepDirection};
    let hidden = [1usize, 2, 4998];
    let mut all = items(5000, &hidden);
    let mut reader = Reader::default();
    reader.reconcile_in_hand(&Items::default(), &all.items);
    assert_eq!(reader.in_hand(), Some(&Name::from("tree-0")));
    settle(&mut reader, &mut all, 25.0);
    let effects = reader.apply_keyboard(KeyboardInput::FocusOperation(Some(FocusedRow {
        row: "tree-0".into(),
        is_text_input: false,
    })));
    assert!(!effects.unfocus_rows);
    let step = |reader: &mut Reader, step: ListStep, has_stop: fn(&Name) -> bool| {
        let cand = reader.step_candidate(step, has_stop);
        let effects = reader.apply_keyboard(KeyboardInput::Step(cand.clone()));
        assert!(effects.capture_event);
        cand
    };
    let all_have_stops = |_: &Name| true;

    // Down from 0 skips hidden 1 and 2, landing on 3.
    assert_eq!(
        step(
            &mut reader,
            ListStep::Direction(Direction::Next),
            all_have_stops
        ),
        StepCandidate::BuiltWithStop("tree-3".into())
    );
    // Up from 3 skips hidden 2 and 1, back to 0.
    assert_eq!(
        step(
            &mut reader,
            ListStep::Direction(Direction::Previous),
            all_have_stops
        ),
        StepCandidate::BuiltWithStop("tree-0".into())
    );
    // Down skipping a built row with no stop ("tree-3") lands on "tree-4".
    assert_eq!(
        step(&mut reader, ListStep::Direction(Direction::Next), |k| {
            k.as_str() != "tree-3"
        }),
        StepCandidate::BuiltWithStop("tree-4".into())
    );
    // Up from 4 skipping "tree-3" returns to "tree-0".
    assert_eq!(
        step(&mut reader, ListStep::Direction(Direction::Previous), |k| {
            k.as_str() != "tree-3"
        }),
        StepCandidate::BuiltWithStop("tree-0".into())
    );
    // Up at 0 clamps without moving and still queues a reveal jump.
    assert_eq!(
        step(
            &mut reader,
            ListStep::Direction(Direction::Previous),
            all_have_stops
        ),
        StepCandidate::NoneInDirection
    );
    assert!(reader.has_pending_jump());

    // End targets unbuilt 4999; once settled, Up skips hidden 4998 to 4997.
    assert_eq!(
        step(
            &mut reader,
            ListStep::Direction(Direction::Last),
            all_have_stops
        ),
        StepCandidate::Unbuilt {
            key: "tree-4999".into(),
            direction: StepDirection::Backward,
        }
    );
    settle(&mut reader, &mut all, 25.0);
    assert!(reader.in_hand_is_built());
    assert_eq!(
        step(
            &mut reader,
            ListStep::Direction(Direction::Previous),
            all_have_stops
        ),
        StepCandidate::BuiltWithStop("tree-4997".into())
    );

    // Home returns to 0; PageDown moves ~1 page (100px / 25px = 4 rows),
    // skipping hidden 1 and 2.
    assert_eq!(
        step(
            &mut reader,
            ListStep::Direction(Direction::First),
            all_have_stops
        ),
        StepCandidate::Unbuilt {
            key: "tree-0".into(),
            direction: StepDirection::Forward,
        }
    );
    settle(&mut reader, &mut all, 25.0);
    let after_page = match step(&mut reader, ListStep::PageDown, all_have_stops) {
        StepCandidate::BuiltWithStop(k) | StepCandidate::Unbuilt { key: k, .. } => k,
        StepCandidate::NoneInDirection => panic!("expected page down target"),
    };
    assert_ne!(after_page, Name::from("tree-0"));
    assert_ne!(after_page, Name::from("tree-1"));
    assert_ne!(after_page, Name::from("tree-2"));
    assert_eq!(
        step(&mut reader, ListStep::PageUp, all_have_stops),
        StepCandidate::BuiltWithStop("tree-0".into())
    );

    // Scroll far away: in_hand ("tree-0") is still built by choose().
    reader.go_to(Jump::Item("tree-4000".into(), Reveal::Start));
    settle(&mut reader, &mut all, 25.0);
    choose(&reader, &mut all);
    assert!(built(&all).contains(&0), "row in hand stays built");
}
