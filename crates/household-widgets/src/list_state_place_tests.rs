// SPDX-License-Identifier: GPL-3.0-only

//! The place by itself: boxes told, and where the view must begin.

use super::*;

/// Every tree there is, hidden or not, in the list's order.
const TREES: [&str; 5] = ["pine", "elm", "willow", "cedar", "alder"];

/// `names` as items, of which these are shown.
fn items(names: &[&'static str], shown: &[&'static str]) -> Rc<Items> {
    let item = |name: &&'static str| ((*name).into(), shown.contains(name));
    Rc::new(Items::for_test("wood", names.iter().map(item).collect()))
}

/// Tell `boxes` of the tree `name`.
fn tell(boxes: &mut Boxes, name: &'static str, reach: Range<f32>) {
    let number = boxes.items.number(&name.into()).expect("it is in the list");
    boxes.item(number, reach.start, reach.end - reach.start);
}

/// One column of two groups, `hill` and `shore`, each with a heading 30 high:
/// `shown` of the trees, each `height` high, the first three on the hill.
fn boxes(shown: &[&'static str], height: f32) -> Boxes {
    boxes_under(0.0, shown, height)
}

/// The same under something `head` high.
fn boxes_under(head: f32, shown: &[&'static str], height: f32) -> Boxes {
    boxes_of(&TREES, head, shown, height)
}

/// The same in a list that has only the trees `all`.
fn boxes_of(all: &[&'static str], head: f32, shown: &[&'static str], height: f32) -> Boxes {
    let mut boxes = Boxes::of(items(all, shown));
    boxes.column(0.0..100.0);
    let mut top = head;
    for (id, trees) in [("hill", &TREES[..3]), ("shore", &TREES[3..])] {
        let trees: Vec<_> = trees.iter().filter(|tree| shown.contains(tree)).collect();
        if trees.is_empty() {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let end = top + 30.0 + height * trees.len() as f32;
        boxes.group(id.into(), top..end);
        top += 30.0;
        for tree in trees {
            tell(&mut boxes, tree, top..top + height);
            top += height;
        }
    }
    boxes
}

/// Lay `reader` out with `shown` of the trees, in a view 100 high that can begin
/// anywhere.
fn laid_out(reader: &mut Reader, shown: &[&'static str], height: f32) -> f32 {
    reader.laid_out(boxes(shown, height).into(), 100.0, 10_000.0)
}

// The item at the top stays there, the same pixels into it, whatever the
// heights are.
#[test]
fn the_item_at_the_top_stays_when_every_height_changes() {
    let mut reader = Reader::default();
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 0.0);
    // 30 to 130 is pine, 130 to 230 elm.
    reader.moved_to(150.0);
    assert_eq!(laid_out(&mut reader, &TREES, 40.0), 30.0 + 40.0 + 20.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 150.0);
    // At the very top it stays at the top, also where the first tree goes.
    reader.moved_to(0.0);
    assert_eq!(laid_out(&mut reader, &TREES[1..], 100.0), 0.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 0.0);
}

// The place outlives a layout that cannot show it: the view is at its end
// there, and is where it was once there is room again.
#[test]
fn a_view_that_cannot_begin_at_the_place_keeps_it() {
    let mut reader = Reader::default();
    laid_out(&mut reader, &TREES, 100.0);
    reader.moved_to(350.0);
    let short = reader.laid_out(boxes(&TREES, 100.0).into(), 500.0, 60.0);
    assert_eq!(short, 60.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 350.0);
}

// While the item being read is hidden the next one shown stands at the top, or
// the last where none comes after; shown again, it is where it was.
#[test]
fn the_next_item_shown_stands_for_a_hidden_one() {
    let mut reader = Reader::default();
    laid_out(&mut reader, &TREES, 100.0);
    reader.moved_to(150.0);
    let hidden = ["pine", "willow", "cedar", "alder"];
    assert_eq!(laid_out(&mut reader, &hidden, 100.0), 130.0);
    assert_eq!(laid_out(&mut reader, &["pine"], 100.0), 30.0);
    assert_eq!(laid_out(&mut reader, &[], 100.0), 0.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 150.0);
}

// An item that is gone from the list is followed by the one after it, or
// before it where it was the last.
#[test]
fn the_next_item_takes_the_place_of_one_that_went() {
    let without = |reader: &mut Reader, trees: &[&'static str]| {
        reader.laid_out(boxes_of(trees, 0.0, trees, 100.0).into(), 100.0, 10_000.0)
    };
    let mut reader = Reader::default();
    laid_out(&mut reader, &TREES, 100.0);
    reader.moved_to(150.0);
    assert_eq!(without(&mut reader, &["pine", "willow", "cedar"]), 130.0);
    // Willow is the place now, and stays so when elm comes back.
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 230.0);
    let mut reader = Reader::default();
    laid_out(&mut reader, &TREES, 100.0);
    reader.moved_to(480.0);
    assert_eq!(without(&mut reader, &["pine", "elm"]), 130.0);
}

/// Lay `reader` out with these trees in this order, each 40 high, under no heading.
fn in_order(reader: &mut Reader, trees: &[&'static str]) -> f32 {
    let mut boxes = Boxes::of(items(trees, trees));
    boxes.column(0.0..100.0);
    boxes.group("wood".into(), 0.0..f32::INFINITY);
    let mut top = 0.0;
    for tree in trees {
        tell(&mut boxes, tree, top..top + 40.0);
        top += 40.0;
    }
    reader.laid_out(boxes.into(), 100.0, 10_000.0)
}

// The view begins 20 into willow, with cedar and alder under it. A tree that moves
// does not take the reader with it, and those that stay are seen where they were. A tree
// that is put in or taken out is no move, and neither is a whole new order: the reader
// stays with willow.
#[test]
fn an_item_that_moves_gives_the_place_on() {
    let begun = ["pine", "elm", "willow", "cedar", "alder", "beech", "larch"];
    for (what, now, top) in [
        (
            "willow to the front",
            &["willow", "pine", "elm", "cedar", "alder", "beech", "larch"][..],
            100.0,
        ),
        (
            "willow to the end",
            &["pine", "elm", "cedar", "alder", "beech", "larch", "willow"],
            60.0,
        ),
        (
            "elm to the front",
            &["elm", "pine", "willow", "cedar", "alder", "beech", "larch"],
            100.0,
        ),
        (
            "elm to the end",
            &["pine", "willow", "cedar", "alder", "beech", "larch", "elm"],
            60.0,
        ),
        (
            "cedar to the end: it is alder that stays",
            &["pine", "elm", "willow", "alder", "beech", "larch", "cedar"],
            100.0,
        ),
        (
            "one put in on either side",
            &[
                "pine", "elm", "yew", "willow", "oak", "cedar", "alder", "beech", "larch",
            ],
            140.0,
        ),
        (
            "one taken out on either side",
            &["pine", "willow", "alder", "beech", "larch"],
            60.0,
        ),
        (
            "the order turned round",
            &["larch", "beech", "alder", "cedar", "willow", "elm", "pine"],
            180.0,
        ),
    ] {
        let mut reader = Reader::default();
        in_order(&mut reader, &begun);
        reader.moved_to(100.0);
        assert_eq!(in_order(&mut reader, now), top, "{what}");
        // The view after it has the same order, and nothing moves in it.
        assert_eq!(in_order(&mut reader, now), top, "{what}, and again");
    }
}

// A link brings its item to the top and is what is being read after; the
// nearest way moves no more than it must; a group comes with its heading; and
// what is not shown moves nothing, and is not gone to later.
#[test]
fn a_jump_is_made_by_the_next_layout_alone() {
    let mut reader = Reader::default();
    reader.go_to(Jump::Item("willow".into(), Reveal::Start));
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 230.0);
    assert_eq!(laid_out(&mut reader, &TREES, 40.0), 110.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 230.0);

    reader.go_to(Jump::Group("shore".into()));
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 330.0);
    // Cedar, 360 to 460, ends 30 below a view that begins at 330.
    reader.go_to(Jump::Item("cedar".into(), Reveal::Nearest));
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 360.0);
    reader.go_to(Jump::Item("cedar".into(), Reveal::Nearest));
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 360.0);

    reader.go_to(Jump::Item("elm".into(), Reveal::Start));
    assert_eq!(laid_out(&mut reader, &["cedar", "alder"], 100.0), 30.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 360.0);
}

// With two columns the place is in the first, until that has ended above the
// view, and a group is read in each column that reaches into it.
#[test]
fn the_first_column_that_reaches_the_view_has_the_place() {
    let four = ["pine", "elm", "willow", "cedar"];
    let mut boxes = Boxes::of(items(&four, &four));
    boxes.column(0.0..100.0);
    boxes.group("hill".into(), 0.0..230.0);
    tell(&mut boxes, "pine", 30.0..130.0);
    tell(&mut boxes, "elm", 130.0..230.0);
    boxes.column(120.0..220.0);
    boxes.group("shore".into(), 0.0..330.0);
    tell(&mut boxes, "willow", 30.0..330.0);
    boxes.group("bank".into(), 354.0..484.0);
    tell(&mut boxes, "cedar", 384.0..484.0);
    let at = |item: &'static str, into| Place::At {
        item: item.into(),
        into,
    };
    assert_eq!(boxes.place_at(200.0), at("elm", 70.0));
    assert_eq!(boxes.place_at(240.0), at("willow", 210.0));
    assert_eq!(boxes.place_at(340.0), at("cedar", -44.0));
    let mut reader = Reader::default();
    reader.laid_out(boxes.into(), 100.0, 384.0);
    let mut read = |top| {
        reader.moved_to(top);
        reader.groups_read(top)
    };
    assert_eq!(read(0.0), ["hill".into(), "shore".into()]);
    assert_eq!(read(240.0), ["shore".into()]);
    assert_eq!(read(340.0), ["bank".into()]);
    // Gone to, each group is read in its own column, whatever is at the top.
    for (id, read) in [("bank", ["hill", "bank"]), ("hill", ["hill", "shore"])] {
        reader.moved_to(100.0);
        reader.go_to(Jump::Group(id.into()));
        let boxes = reader.boxes.clone();
        let top = reader.laid_out(boxes, 400.0, 84.0);
        assert_eq!(reader.groups_read(top), read.map(Name::from), "{id}");
    }
}

// In two columns what stands side by side is told apart, a heading from its
// items, and what a page has above and below the list from them all.
#[test]
fn a_room_is_found_in_its_own_column() {
    let four = ["pine", "elm", "willow", "cedar"];
    let mut boxes = Boxes::of(items(&four, &four));
    boxes.column(0.0..100.0);
    boxes.group("hill".into(), 50.0..230.0);
    tell(&mut boxes, "pine", 80.0..230.0);
    boxes.column(120.0..220.0);
    boxes.group("shore".into(), 50.0..330.0);
    tell(&mut boxes, "willow", 80.0..130.0);
    tell(&mut boxes, "cedar", 130.0..330.0);
    let room = |x, y| boxes.room_at(Point::new(x, y)).of;
    assert_eq!(room(50.0, 140.0), RoomOf::Item("pine".into()));
    assert_eq!(room(150.0, 100.0), RoomOf::Item("willow".into()));
    assert_eq!(room(150.0, 140.0), RoomOf::Item("cedar".into()));
    assert_eq!(room(50.0, 60.0), RoomOf::Heading("hill".into()));
    assert_eq!(room(150.0, 60.0), RoomOf::Heading("shore".into()));
    assert_eq!(room(50.0, 20.0), RoomOf::Head);
    assert_eq!(room(150.0, 340.0), RoomOf::Foot);
}

// An item that became shorter than what was read of it is read to its end, and
// no further into what comes after; long again, it is where it was.
#[test]
fn no_more_is_read_of_an_item_than_there_is() {
    let mut reader = Reader::default();
    laid_out(&mut reader, &TREES, 100.0);
    // Elm is 130 to 230, and 70 to 110 where each is 40.
    reader.moved_to(210.0);
    assert_eq!(laid_out(&mut reader, &TREES, 40.0), 110.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 210.0);
}

// Above the list the reader stays so far down the page, whatever comes above or
// below; where nothing is above the list the view begins at its top. In the
// first group's heading they are at the list.
#[test]
fn a_reader_above_the_list_stays_there() {
    let lay = |reader: &mut Reader, head| {
        let boxes = boxes_under(head, &TREES, 100.0);
        reader.laid_out(boxes.into(), 100.0, 10_000.0)
    };
    let mut reader = Reader::default();
    lay(&mut reader, 100.0);
    reader.moved_to(60.0);
    assert_eq!(lay(&mut reader, 200.0), 60.0);
    assert_eq!(lay(&mut reader, 0.0), 0.0);
    assert_eq!(lay(&mut reader, 100.0), 60.0);
    // A filter that hides every item leaves the page above the list.
    let nothing = Boxes::of(items(&TREES, &[]));
    assert_eq!(reader.laid_out(nothing.into(), 100.0, 80.0), 60.0);
    lay(&mut reader, 100.0);
    reader.moved_to(110.0);
    assert_eq!(lay(&mut reader, 200.0), 210.0);
    reader.go_to(Jump::Top);
    assert_eq!(lay(&mut reader, 200.0), 0.0);
    assert_eq!(lay(&mut reader, 300.0), 0.0);
}

// To where the list begins the reader goes from below it, and from above it
// nowhere: also where the first items are hidden, or there is nothing to go to.
#[test]
fn a_jump_to_the_start_goes_only_up() {
    let mut reader = Reader::default();
    let mut lay = |moved: f32, shown: &[&'static str]| {
        let boxes = Rc::new(boxes_under(200.0, shown, 100.0));
        reader.laid_out(boxes.clone(), 100.0, 10_000.0);
        reader.moved_to(moved);
        reader.go_to(Jump::Start);
        reader.laid_out(boxes, 100.0, 10_000.0)
    };
    for shown in [&TREES[..], &TREES[2..]] {
        for (moved, to) in [(0.0, 0.0), (60.0, 60.0), (200.0, 200.0), (450.0, 200.0)] {
            assert_eq!(lay(moved, shown), to, "{moved}");
        }
    }
    assert_eq!(lay(60.0, &[]), 60.0);
}

// Gone to what is at the very top, the reader stays at the very top when
// something comes above it.
#[test]
fn a_jump_to_the_very_top_leaves_the_reader_there() {
    let mut reader = Reader::default();
    reader.go_to(Jump::Group("hill".into()));
    assert_eq!(laid_out(&mut reader, &TREES[1..], 100.0), 0.0);
    assert_eq!(laid_out(&mut reader, &TREES, 100.0), 0.0);
}

// Every item is in view, so the view cannot begin anywhere else. The group that
// was gone to is being read all the same, until the reader moves.
#[test]
fn a_group_that_cannot_come_to_the_top_is_being_read() {
    let mut reader = Reader::default();
    reader.go_to(Jump::Group("shore".into()));
    let all = boxes(&TREES, 20.0);
    let top = reader.laid_out(all.into(), 500.0, 0.0);
    assert_eq!(top, 0.0);
    assert_eq!(reader.groups_read(top), ["shore".into()]);
    reader.moved_to(0.0);
    assert_eq!(reader.groups_read(0.0), ["hill".into()]);
}

// Far down a list a tree's two ends are large numbers, and their difference is not quite
// its length. The one that is remembered is the length.
#[test]
fn a_length_is_remembered_as_it_was_far_down() {
    let mut boxes = Boxes::of(items(&TREES, &TREES));
    boxes.column(0.0..100.0);
    boxes.group("hill".into(), 0.0..200_000.0);
    boxes.item(3, 100_000.0, 10.3);
    assert_ne!(100_000.0_f32 + 10.3 - 100_000.0, 10.3);
    let mut reader = Reader::default();
    reader.laid_out(boxes.into(), 100.0, 10_000.0);
    assert_eq!(reader.boxes.items.length(3), 10.3);
}

// A Jump::Item to an item that is still LeftOut waits for the build that has
// it, snaps to its real box once built, ends at once if the item disappears,
// and stops waiting after MAX_JUMP_WAITS layouts if it is never built.
#[test]
fn a_jump_to_a_left_out_item_waits_with_a_limit_and_ends_if_removed() {
    let make_left_out = |all: &[&'static str]| {
        let mut boxes = Boxes::of(items(all, all));
        boxes.column(0.0..100.0);
        boxes.group("wood".into(), 0.0..1000.0);
        boxes.item(0, 0.0, 40.0);
        boxes.left_out(1..all.len(), 0.0, 40.0, (all.len() - 1) as f32 * 40.0);
        Rc::new(boxes)
    };
    // Waits while LeftOut, then resolves on the real height once built.
    let mut reader = Reader::default();
    reader.go_to(Jump::Item("alder".into(), Reveal::Nearest));
    let _ = reader.laid_out(make_left_out(&TREES), 100.0, 1000.0);
    assert!(reader.has_pending_jump(), "still waiting while LeftOut");
    let mut built = Boxes::of(items(&TREES, &TREES));
    built.column(0.0..100.0);
    built.group("wood".into(), 0.0..800.0);
    for (i, name) in TREES.iter().enumerate() {
        let h = if i == 4 { 80.0 } else { 100.0 };
        tell(&mut built, name, (i as f32 * 100.0)..(i as f32 * 100.0 + h));
    }
    let top = reader.laid_out(Rc::new(built), 100.0, 1000.0);
    assert!(!reader.has_pending_jump(), "resolved once built");
    assert_eq!(top, 380.0, "aligned to real bottom 480 - page 100");

    // Removed while waiting: jump ends immediately.
    let mut reader = Reader::default();
    reader.go_to(Jump::Item("alder".into(), Reveal::Nearest));
    let _ = reader.laid_out(make_left_out(&TREES), 100.0, 1000.0);
    assert!(reader.has_pending_jump());
    let _ = reader.laid_out(make_left_out(&TREES[..4]), 100.0, 1000.0);
    assert!(!reader.has_pending_jump(), "ended when row was removed");

    // Never built: waiting ends within a small number of layouts (without
    // pinning the exact layout count).
    let mut reader = Reader::default();
    reader.go_to(Jump::Item("alder".into(), Reveal::Nearest));
    let _ = reader.laid_out(make_left_out(&TREES), 100.0, 1000.0);
    assert!(
        reader.has_pending_jump(),
        "waits at least once while LeftOut"
    );
    for _ in 0..20 {
        if !reader.has_pending_jump() {
            break;
        }
        let _ = reader.laid_out(make_left_out(&TREES), 100.0, 1000.0);
    }
    assert!(
        !reader.has_pending_jump(),
        "waiting ends for an unbuilt item"
    );
}
