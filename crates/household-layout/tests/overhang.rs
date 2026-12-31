// SPDX-License-Identifier: GPL-3.0-only

//! What of a part's box is not seen, and hangs over the room beside it
//! (`Child::seen_within`): where a word in a box that nobody sees stands in every
//! kind of holder, in numbers, and what is true of it in any tree at all.

use household_layout::{
    AllocationError, Child, Edge, Host, Level, Offer, OwnStage, Padding, Plan, Problem, Ranges,
    Sides, Size, Structure, Way,
};

/// A host of boxes, each as wide as it says and no narrower, whose scrollers keep
/// a lane of 10 for their bar.
struct Boxes;

impl Host for Boxes {
    type Leaf = Size;
    type Context = ();
    type Note = ();
    type Chrome = ();
    const BAR_BESIDE: f32 = 10.0;

    fn size(leaf: &Size, _: Level, _: &(), _: Offer) -> Size {
        ASKED.with(|asked| asked.set(asked.get() + 1));
        *leaf
    }
}

thread_local! {
    /// How many leaves were asked their size
    static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

type Part = Child<'static, Boxes>;

/// A box that is seen, `width` wide.
fn seen(width: f32) -> Part {
    Child::leaf(Size::new(width, 20.0))
}

/// A word `width` wide in a box that is not seen, 16 round it.
fn word(width: f32) -> Part {
    Child::leaf(Size::new(width + 32.0, 32.0)).seen_within(|_| Sides::both(16.0))
}

/// `part` in a card with `room` at its sides.
fn card(room: f32, part: Part) -> Part {
    let padding = Padding {
        left: room,
        right: room,
        ..Padding::default()
    };
    Child::frame(part, padding, (), Edge::Seen)
}

/// `room` at each side of `part`, with nothing painted in it
fn inset(room: f32, part: Part) -> Part {
    let padding = Padding {
        left: room,
        right: room,
        ..Padding::default()
    };
    Child::frame(part, padding, (), Edge::NotSeen)
}

fn planned(part: &Part, width: f32) -> Plan {
    part.query_at(Level::Preferred, &(), Size::new(width, 1000.0))
        .expect("it fits")
}

/// The boxes of the leaves in `plan`, from side to side, in order.
fn leaves(part: &Part, plan: &Plan) -> Vec<(f32, f32)> {
    let mut found = Vec::new();
    part.walk(Level::Preferred, plan, |visit| {
        if matches!(visit.part.structure(), Structure::Leaf(_)) {
            let start = visit.position.x;
            found.push((start, start + visit.plan.size().width));
        }
    });
    found
}

fn boxes(part: &Part, width: f32) -> Vec<(f32, f32)> {
    leaves(part, &planned(part, width))
}

// In a column the word begins where the text does, and its box hangs over the
// room of the card; the card is as wide as what is seen in it.
#[test]
fn a_word_stands_under_the_text_above_it() {
    let part = card(24.0, Child::column(vec![seen(50.0), word(60.0)], 8.0));
    assert_eq!(boxes(&part, 500.0), [(24.0, 74.0), (8.0, 100.0)]);
    let plan = planned(&part, 500.0);
    assert_eq!(plan.over(), Sides::NONE);
    assert_eq!(plan.children()[0].plan().over(), Sides::both(16.0));
    assert_eq!(part.query(Level::Preferred, &()).preferred.width, 108.0);
}

// Where the room is less than the box needs, the box is at the edge and the word
// moves in; the text stays.
#[test]
fn a_box_goes_as_far_as_there_is_room() {
    let part = card(8.0, Child::column(vec![seen(50.0), word(60.0)], 8.0));
    assert_eq!(boxes(&part, 500.0), [(8.0, 58.0), (0.0, 92.0)]);
    // And with none, as at the root of a window, nothing hangs over
    let part = Child::column(vec![seen(50.0), word(60.0)], 8.0);
    assert_eq!(boxes(&part, 500.0), [(0.0, 50.0), (0.0, 92.0)]);
}

#[test]
fn the_ends_of_a_row_hang_over() {
    let part = card(
        24.0,
        Child::row(vec![word(60.0), seen(100.0).grow(1.0), word(40.0)], 24.0),
    );
    // Words from 24 to 84 and from 336 to 376, and 24 from each to what is between
    assert_eq!(
        boxes(&part, 400.0),
        [(8.0, 100.0), (108.0, 312.0), (320.0, 392.0)]
    );
}

// 32 between two words, whatever less the row's gap is, and that gap where it is
// more.
#[test]
fn two_boxes_touch_and_never_overlap() {
    for (gap, between) in [(0.0, 32.0), (12.0, 32.0), (32.0, 32.0), (40.0, 40.0)] {
        let part = card(24.0, Child::row(vec![word(60.0), word(40.0)], gap));
        let [(_, first), (second, _)] = boxes(&part, 500.0)[..] else {
            panic!("two parts");
        };
        assert_eq!(second - first, between - 32.0, "a gap of {gap}");
        assert_eq!(
            part.query(Level::Preferred, &()).preferred.width,
            48.0 + 100.0 + between,
            "a gap of {gap}"
        );
    }
}

// The gap is to the word, and grows where the box would lie over what is beside
// it, at either side.
#[test]
fn a_box_never_lies_over_what_is_beside_it() {
    for (gap, at) in [(4.0, 0.0), (12.0, 0.0), (16.0, 0.0), (24.0, 8.0)] {
        let part = card(
            24.0,
            Child::row(vec![seen(50.0), word(60.0), seen(50.0)], gap),
        );
        let [(_, before), (start, end), (after, _)] = boxes(&part, 500.0)[..] else {
            panic!("three parts");
        };
        assert_eq!((start - before, after - end), (at, at), "a gap of {gap}");
    }
}

// Each line of a wrap begins and ends as a row does. A part that is last on its
// line needs less than one that another comes after.
#[test]
fn each_line_of_a_wrap_hangs_over_at_its_ends() {
    let words = || Child::wrap(vec![word(60.0), word(60.0), word(60.0)], 8.0);
    let part = card(24.0, words());
    // Two on a line: 60 + 32 + 60, and the room of the card
    let two = 48.0 + 152.0;
    assert_eq!(
        boxes(&part, two),
        [(8.0, 100.0), (100.0, 192.0), (8.0, 100.0)]
    );
    assert_eq!(
        boxes(&part, two - 1.0),
        [(8.0, 100.0), (8.0, 100.0), (8.0, 100.0)]
    );
    // As narrow as one word
    assert_eq!(part.query(Level::Preferred, &()).minimum.width, 108.0);
    // A card with less room: the last box ends at the edge of the card
    let part = card(8.0, words());
    let two = 16.0 + 8.0 + 152.0 + 8.0;
    assert_eq!(boxes(&part, two), [(0.0, 92.0), (92.0, 184.0), (0.0, 92.0)]);
    assert_eq!(boxes(&part, two - 1.0).len(), 3);
    assert_eq!(boxes(&part, two - 1.0)[1], (0.0, 92.0));
}

// A stage whose row ends in a word fits where the word does, not its box.
#[test]
fn a_stage_is_chosen_by_what_is_seen() {
    let stages = |room: f32| {
        let beside = Child::row(vec![seen(100.0), word(60.0)], 24.0);
        let under = Child::column(vec![seen(100.0), word(60.0)], 8.0);
        card(
            room,
            Child::own_root(vec![OwnStage::given(beside)], OwnStage::given(under)),
        )
    };
    let stage = |part: &Part, width: f32| {
        let plan = planned(part, width);
        plan.children()[0].plan().children()[0].index()
    };
    let part = stages(24.0);
    assert_eq!(stage(&part, 48.0 + 184.0), 0);
    assert_eq!(stage(&part, 48.0 + 183.0), 1);
    // The row's word ends where the card's room begins, in the list's box
    assert_eq!(boxes(&part, 48.0 + 184.0), [(24.0, 124.0), (132.0, 224.0)]);
    // The other stage begins at the card's room too
    assert_eq!(boxes(&part, 48.0 + 183.0), [(24.0, 124.0), (8.0, 100.0)]);
    let part = stages(8.0);
    assert_eq!(stage(&part, 16.0 + 192.0), 0);
    assert_eq!(stage(&part, 16.0 + 191.0), 1);
}

// The box of a scroller has in it what hangs over, so it is not cut there, and
// what the bar needs is kept free.
#[test]
fn a_scroller_cuts_nothing_and_keeps_its_bar_free() {
    let scroller = |way| {
        let part = Child::column(vec![seen(200.0), word(60.0), seen(20.0)], 0.0);
        let row = Child::row(vec![part, word(40.0)], 32.0);
        Child::scroller(row, way, Ranges::from(|_, _, _| 50.0))
    };
    let part = card(16.0, scroller(Way::Down));
    // The text at 16, a word under it, and one at the end, which has 6 of the 16
    // there and so ends 10 short of where the card's room begins
    let expected = [(16.0, 216.0), (0.0, 92.0), (16.0, 36.0), (232.0, 304.0)];
    assert_eq!(boxes(&part, 500.0), expected);
    let plan = planned(&part, 500.0);
    assert_eq!(plan.size().width, 216.0 + 32.0 + 40.0 + 10.0 + 16.0);
    let held = &plan.children()[0];
    assert_eq!((held.position().x, held.plan().size().width), (0.0, 314.0));
    // What scrolls sideways is cut at its edge, so nothing hangs over there
    let part = card(16.0, scroller(Way::Sideways));
    let expected = [(16.0, 216.0), (16.0, 108.0), (16.0, 36.0), (232.0, 304.0)];
    assert_eq!(boxes(&part, 500.0), expected);
}

// A part whose edge is seen holds its words as a card with no room does, and the
// words in it are beside one another as anywhere.
#[test]
fn nothing_hangs_over_an_edge_that_is_seen() {
    let bar = Child::row(vec![word(60.0), word(40.0)], 0.0).with_a_seen_edge();
    let part = card(24.0, bar);
    assert_eq!(boxes(&part, 500.0), [(24.0, 116.0), (116.0, 188.0)]);
}

// Room that nothing is painted in is no edge: a box goes over it and on over the
// card's, as far as that is.
#[test]
fn a_box_goes_on_over_room_that_is_not_painted() {
    for (within, room, start) in [(4.0, 24.0, 12.0), (4.0, 8.0, 0.0), (24.0, 8.0, 16.0)] {
        let part = card(
            room,
            Child::column(vec![inset(within, word(60.0)), seen(9.0)], 0.0),
        );
        assert_eq!(
            boxes(&part, 500.0)[0],
            (start, start + 92.0),
            "{within} {room}"
        );
        assert_eq!(boxes(&part, 500.0)[1].0, room);
    }
}

// A leaf that grows is a wider box round the same word, which is in line in it. Its
// cap is its box's, so it takes that much less of its holder's width.
#[test]
fn what_grows_is_in_line_too() {
    let held = |part: Part| card(24.0, part).grow(1.0);
    let family = |part| Child::forms((Level::Preferred, part), Vec::new());
    for part in [word(60.0).grow(1.0), family(word(60.0)).grow(1.0)] {
        assert_eq!(boxes(&held(part), 300.0), [(8.0, 292.0)]);
    }
    let capped = || word(60.0).grow(1.0).cap_width(150.0);
    let row = Child::row(vec![capped(), seen(10.0).grow(1.0)], 32.0);
    for (part, count) in [(Child::column(vec![capped()], 0.0), 1), (row, 2)] {
        let boxes = boxes(&held(part), 500.0);
        assert_eq!(boxes[0], (8.0, 158.0));
        assert_eq!(boxes.len(), count);
    }
}

/// `part` in a scroller down, which grows in width
fn scrolled(part: Part) -> Part {
    Child::scroller(part, Way::Down, Ranges::from(|_, _, _| 50.0)).grow(1.0)
}

// Where there is no room for the bar beside a scroller it lies over the end of what
// is scrolled, and the first padding there, whoever paints it, has that much less.
#[test]
fn a_box_is_not_under_a_bar_that_lies_over_the_padding() {
    let card = |room, part| card(room, part).grow(1.0);
    let inset = |room, part| inset(room, part).grow(1.0);
    let line = || Child::row(vec![seen(20.0).grow(1.0), word(60.0)], 32.0);
    let end = |part: Part| boxes(&part.grow(1.0), 300.0).pop().expect("a word").1;
    let list = |part: Part| scrolled(part.grow(1.0));
    assert_eq!(end(list(card(16.0, line()))), 290.0);
    assert_eq!(end(list(inset(16.0, line()))), 290.0);
    assert_eq!(
        end(list(Child::column(vec![card(16.0, line())], 0.0))),
        290.0
    );
    // The first padding is enough for the bar, or gives what it has
    assert_eq!(end(list(inset(24.0, card(16.0, line())))), 276.0);
    assert_eq!(end(list(inset(4.0, card(16.0, line())))), 290.0);
    // Some of the bar stands in the room outside, or all of it
    assert_eq!(end(card(6.0, list(card(16.0, line())))), 290.0);
    assert_eq!(end(card(12.0, list(card(16.0, line())))), 288.0);
    assert_eq!(end(list(list(card(16.0, line())))), 290.0);
    let side = Child::row(vec![list(card(16.0, line())), seen(50.0)], 4.0);
    let boxes = boxes(&side.grow(1.0), 300.0);
    assert_eq!(boxes[1].1, 300.0 - 50.0 - 10.0);
}

// What a scroller shows changes as it scrolls, and nothing beside it moves by that:
// it asks for no more than the gap there is, and what it holds has what is left.
#[test]
fn a_gap_beside_a_scroller_is_the_rows_own() {
    let row = |held: Part, gap| {
        let list = scrolled(Child::column(vec![held], 0.0)).grow(0.0);
        let row = Child::row(vec![seen(50.0), list, seen(40.0)], gap);
        boxes(&row.grow(1.0), 300.0)
    };
    for gap in [0.0, 8.0, 24.0] {
        let (with, without) = (row(word(60.0), gap), row(seen(60.0), gap));
        assert_eq!(without[2].0, 50.0 + gap + 60.0 + gap);
        // What of the word's reach the gap has no room for stays in the list
        let in_the_list = (16.0 - f32::min(gap, 16.0)) + (16.0 - (gap - 10.0).clamp(0.0, 16.0));
        assert_eq!(with[2].0, without[2].0 + in_the_list, "{gap}");
        assert_eq!(with[1].0, 50.0 + gap - f32::min(gap, 16.0), "{gap}");
    }
    // A word beside it has all it asks for, and two of them half of the gap each
    let list = || scrolled(Child::column(vec![word(60.0)], 0.0));
    let boxes_in = |parts, gap| boxes(&Child::row(parts, gap).grow(1.0), 400.0);
    let found = boxes_in(vec![word(60.0), list()], 24.0);
    assert_eq!(found[1].0 - found[0].1, 0.0);
    let found = boxes_in(vec![list().grow(0.0), list()], 24.0);
    assert_eq!(found[1].0, 60.0 + 16.0 + 24.0 - 12.0 + 14.0);
}

// A leaf narrower than what it says keeps its box: nothing of it would be seen.
#[test]
fn a_leaf_narrower_than_its_insets_keeps_its_box() {
    let narrow = || seen(10.0).seen_within(|_| Sides::both(16.0));
    assert_eq!(boxes(&card(24.0, narrow()), 300.0), [(24.0, 34.0)]);
    let part = card(24.0, Child::column(vec![narrow(), seen(90.0)], 0.0));
    assert_eq!(boxes(&part, 300.0)[0], (24.0, 34.0));
    let part = card(24.0, narrow());
    let measured = part.query(Level::Preferred, &()).preferred.width;
    assert_eq!(planned(&part, 300.0).size().width, measured);
}

// The checks of a tree measure each part in the room that it is planned in.
#[test]
fn a_check_measures_with_the_room_there_is() {
    let list = |second| {
        let stages = vec![OwnStage::given(word(168.0))];
        Child::own_root(stages, OwnStage::given(seen(second)))
    };
    let problems = |part: &Part| part.problems_in_any_room(Level::Preferred, &());
    // The word takes 168 in the card and 200 where there is no room
    let never = |list| [Problem::NeverChosen { list, stage: 1 }];
    assert_eq!(problems(&card(16.0, list(190.0))), never(vec![0]));
    assert_eq!(problems(&list(190.0)), []);
    let row = Child::row(vec![seen(9.0), card(16.0, list(190.0))], 0.0);
    assert_eq!(problems(&row), never(vec![1, 0]));
    // A column of a word needs 60 in the card
    let column = Child::column(vec![word(60.0)], 0.0).cap_width(70.0);
    assert_eq!(problems(&card(16.0, column.clone())), []);
    assert_eq!(problems(&column).len(), 1);
}

// In the middle by what is seen, which a box with more at one side is not in the
// middle of.
#[test]
fn it_is_centred_by_what_is_seen() {
    let uneven = || {
        Child::leaf(Size::new(52.0, 32.0)).seen_within(|_| Sides {
            start: 8.0,
            end: 4.0,
        })
    };
    let part = card(24.0, Child::column(vec![uneven().centre_width()], 0.0));
    // 40 are seen, in the 200 that the card leaves: from 24 + 80
    assert_eq!(boxes(&part, 248.0), [(96.0, 148.0)]);
}

// A part of a wrap is measured in up to three rooms, and is asked its size once for
// all of them: as often as a part that hangs over nothing.
#[test]
fn a_wrap_asks_each_of_its_parts_once() {
    let asked = |part: fn(f32) -> Part| {
        let part = card(
            24.0,
            Child::wrap((0..20).map(|_| part(60.0)).collect(), 8.0),
        );
        ASKED.with(|asked| asked.set(0));
        part.query(Level::Preferred, &());
        let measured = ASKED.with(std::cell::Cell::get);
        planned(&part, 500.0);
        (measured, ASKED.with(std::cell::Cell::get))
    };
    assert_eq!(asked(word).0, 20);
    assert_eq!(asked(word), asked(seen));
}

// A width declared for a leaf is its view's, and one for a column is what the
// column takes, so that two columns said to be as wide are.
#[test]
fn a_declared_width_is_a_leafs_box_and_a_columns_share() {
    let part = card(24.0, word(60.0).cap_width(92.0));
    assert_eq!(boxes(&part, 500.0), [(8.0, 100.0)]);
    let column = |part: Part| Child::column(vec![part], 0.0).fixed_dimensions(Some(200.0), None);
    for part in [word(60.0), seen(60.0)] {
        assert_eq!(
            planned(&card(24.0, column(part)), 500.0).size().width,
            248.0
        );
    }
}

// A side that is no length says nothing, and a hidden word is not beside
// anything.
#[test]
fn what_is_no_length_or_hidden_changes_nothing() {
    for side in [f32::NAN, -4.0, f32::INFINITY] {
        let part = seen(60.0).seen_within(move |_| Sides::both(side));
        assert_eq!(boxes(&card(24.0, part), 500.0), [(24.0, 84.0)]);
    }
    let gone = word(60.0).hidden_when(|_| true);
    let part = card(24.0, Child::row(vec![seen(20.0), gone, seen(20.0)], 4.0));
    assert_eq!(boxes(&part, 500.0), [(24.0, 44.0), (48.0, 68.0)]);
    // What holds nothing but it is hidden with it, at the levels where it is
    let gone = word(60.0).hidden_when(|level| level == Level::Strong);
    let part = card(24.0, Child::column(vec![gone], 0.0));
    let hidden = Level::ALL.map(|level| part.is_hidden(level));
    assert_eq!(hidden, [false, false, true, false]);
}

/// Numbers below `n` from a fixed start, the same on every run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }
}

/// How the leaves of a random tree say how far they reach.
#[derive(Clone, Copy, PartialEq)]
enum Say {
    /// Not at all: as if there were no such thing.
    Nothing,
    /// That they do, but at a level that nobody asks for.
    AtAnotherLevel,
    /// As the tree has it.
    Theirs,
}

/// The random tree of the number `seed`, whose leaves say `say`. The tree is the
/// same whatever they say.
fn tree(seed: u64, say: Say) -> Part {
    let mut numbers = Numbers(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let room = [0.0, 8.0, 16.0, 24.0][numbers.below(4) as usize];
    card(room, any(&mut numbers, 4, say))
}

fn any(numbers: &mut Numbers, depth: u32, say: Say) -> Part {
    let kind = if depth == 0 { 0 } else { numbers.below(12) };
    let gap = [0.0, 4.0, 8.0, 12.0, 24.0, 40.0][numbers.below(6) as usize];
    let some = |numbers: &mut Numbers| -> Vec<Part> {
        let count = 1 + numbers.below(4);
        (0..count).map(|_| any(numbers, depth - 1, say)).collect()
    };
    let part = match kind {
        0..=2 => {
            let sides = Sides {
                start: [0.0, 8.0, 16.0][numbers.below(3) as usize],
                end: [0.0, 4.0, 8.0, 16.0][numbers.below(4) as usize],
            };
            let width = 40.0 + numbers.below(900) as f32 / 10.0;
            let leaf = seen(width);
            match say {
                Say::Nothing => leaf,
                Say::AtAnotherLevel => leaf.seen_within(|level| match level {
                    Level::AllPermitted => Sides::both(16.0),
                    _ => Sides::NONE,
                }),
                Say::Theirs => leaf.seen_within(move |_| sides),
            }
        }
        3 | 4 => Child::row(some(numbers), gap),
        5 | 6 => Child::column(some(numbers), gap),
        7 | 8 => Child::wrap(some(numbers), gap),
        9 => {
            let room = [0.0, 8.0, 16.0][numbers.below(3) as usize];
            let part = any(numbers, depth - 1, say);
            match numbers.below(2) {
                0 => card(room, part),
                _ => inset(room, part),
            }
        }
        10 => Child::scroller(
            any(numbers, depth - 1, say),
            Way::Down,
            Ranges::from(|_, _, _| 20.0),
        ),
        _ => {
            let first = any(numbers, depth - 1, say);
            let last = Child::column(some(numbers), gap);
            Child::own_root(vec![OwnStage::given(first)], OwnStage::given(last))
        }
    };
    let part = match numbers.below(8) {
        0 => part.grow(1.0),
        1 => part.centre_width(),
        2 => part.with_a_seen_edge(),
        _ => part,
    };
    if numbers.below(12) == 0 {
        part.hidden_when(|_| true)
    } else {
        part
    }
}

const TREES: u64 = 20_000;

/// The rooms a tree is planned in: what it needs, what it prefers, and others.
fn rooms(part: &Part) -> [f32; 4] {
    let measured = part.query(Level::Preferred, &());
    let (least, most) = (measured.minimum.width, measured.preferred.width);
    [least, (least + most) / 2.0, most, most + 100.0]
}

// Where no part says that it reaches past what is seen, a tree is planned to the
// same numbers as where the parts could but do not at the level that is asked:
// the first goes through nothing that is here for what hangs over, and the second
// through all of it.
#[test]
fn with_nothing_hanging_over_every_plan_is_what_it_was() {
    for seed in 0..TREES {
        let (before, after) = (tree(seed, Say::Nothing), tree(seed, Say::AtAnotherLevel));
        let level = Level::Preferred;
        // As text, since a tree that is no size measures numbers that equal nothing
        let measured = [&before, &after].map(|part| format!("{:?}", part.query(level, &())));
        assert_eq!(measured[0], measured[1], "{seed}");
        for width in rooms(&before) {
            let room = Size::new(width, 5000.0);
            assert_eq!(
                before.query_at_blaming(level, &(), room),
                after.query_at_blaming(level, &(), room),
                "{seed} at {width}"
            );
        }
    }
}

/// Everything wrong with `plan`, a plan of `part`: what is true of any plan in
/// which something hangs over.
fn wrong(part: &Part, plan: &Plan) -> Vec<String> {
    const STEP: f32 = 0.01;
    let mut wrong = Vec::new();
    part.walk(Level::Preferred, plan, |visit| {
        let (node, width) = (visit.plan, visit.plan.size().width);
        let hangs = node.over();
        if hangs.start < 0.0 || hangs.end < 0.0 || hangs.x() > width + STEP {
            wrong.push(format!("{:?} hangs over by {hangs:?}", visit.path));
        }
        let sides = |placed: &household_layout::Placed| {
            let start = placed.position().x;
            (start, start + placed.plan().size().width)
        };
        let shown = || {
            let children = node.children().iter();
            children.filter(|placed| !placed.plan().is_hidden())
        };
        for placed in shown() {
            let (start, end) = sides(placed);
            // Inside its holder's box, and no further over its room than that is
            if start < -STEP || end > width + STEP {
                wrong.push(format!("{:?} has a part past its box", visit.path));
            }
            let over = placed.plan().over();
            let room = match visit.part.structure() {
                Structure::Frame(frame) => Sides {
                    start: frame.padding().left + hangs.start,
                    end: frame.padding().right + hangs.end,
                },
                _ => Sides::both(16.0),
            };
            if over.start > room.start || over.end > room.end {
                wrong.push(format!("{:?} has a part over its edge", visit.path));
            }
        }
        let Structure::Composition(composition) = visit.part.structure() else {
            return;
        };
        // In a line no two boxes overlap, and what is seen is a gap apart
        for line in node.rows() {
            let line: Vec<_> = line.iter().map(|at| &node.children()[*at]).collect();
            for pair in line.windows(2) {
                let ((_, before), (after, _)) = (sides(pair[0]), sides(pair[1]));
                let between = pair[0].plan().over().end + pair[1].plan().over().start;
                if after < before - STEP {
                    wrong.push(format!("{:?} has boxes that overlap", visit.path));
                }
                if after - before + between < composition.spacing() - STEP {
                    wrong.push(format!("{:?} has too small a gap", visit.path));
                }
            }
        }
        // In a column what is seen of each begins where the others do, as far as
        // its box has the room
        if node.rows().is_empty() {
            for placed in shown() {
                let from = sides(placed).0 + placed.plan().over().start;
                let child = &composition.children()[placed.index()];
                if !child.sharing().centred && (from - hangs.start).abs() > STEP {
                    wrong.push(format!("{:?} is not in line", visit.path));
                }
            }
        }
    });
    wrong
}

/// Where the bars stand that what is planned as `plan` is in: the start of each,
/// from the root's.
struct Bars {
    starts: Vec<f32>,
    under: usize,
    clear: usize,
}

impl Bars {
    /// Look at every leaf in `part`, whose box starts at `x` and has so much room
    /// `beside` it at its end that nothing stands in. The bar of a scroller stands
    /// in that room, or in the padding of the frame that holds the scroller, and
    /// where that is less than its lane it lies over the end of the scroller.
    fn look(&mut self, part: &Part, plan: &Plan, x: f32, beside: f32) {
        const LANE: f32 = 10.0;
        const STEP: f32 = 0.01;
        let end = x + plan.size().width;
        if plan.is_hidden() {
            return;
        }
        let below = |bars: &mut Self, part: &Part, at: usize, beside: f32| {
            let placed = &plan.children()[at];
            bars.look(part, placed.plan(), x + placed.position().x, beside);
        };
        let further = |at: usize| {
            let placed = &plan.children()[at];
            (plan.over().end - placed.plan().over().end).max(0.0)
        };
        match part.structure() {
            Structure::Leaf(_) if plan.over().end > 0.0 => {
                for bar in &self.starts {
                    if end > bar + STEP {
                        self.under += 1;
                    } else {
                        self.clear += 1;
                    }
                }
            }
            Structure::Leaf(_) => {}
            Structure::Frame(frame) if frame.padding().right > 0.0 => {
                below(self, frame.content(), 0, frame.padding().right + further(0));
            }
            Structure::Frame(frame) => below(self, frame.content(), 0, beside + further(0)),
            Structure::OwnRoot(own) => {
                let stage = plan.children()[0].index();
                let stage = own.stages().nth(stage).expect("the stage shown");
                below(self, stage.part(), 0, beside + further(0));
            }
            Structure::Scroller(scroller) => {
                self.starts.push(end + beside.min(LANE) - LANE);
                below(self, scroller.content(), 0, 0.0);
                self.starts.pop();
            }
            Structure::Composition(composition) => {
                for (at, placed) in plan.children().iter().enumerate() {
                    let line = plan.rows().iter().find(|line| line.contains(&at));
                    let next = line.and_then(|line| line.iter().find(|other| **other > at));
                    let ends = placed.position().x + placed.plan().size().width;
                    let beside = match next {
                        Some(next) => plan.children()[*next].position().x - ends,
                        None if plan.size().width - further(at) - ends < STEP => {
                            beside + further(at)
                        }
                        None => beside + plan.size().width - ends,
                    };
                    below(self, &composition.children()[placed.index()], at, beside);
                }
            }
            Structure::Forms(_) => unreachable!("no tree here has a family"),
        }
    }
}

#[test]
fn what_hangs_over_is_always_in_the_room_beside_it() {
    let (mut hanging, mut refused_alike, mut clear) = (0, 0, 0);
    for seed in 0..TREES {
        let part = tree(seed, Say::Theirs);
        if part.is_hidden(Level::Preferred) {
            continue;
        }
        for width in rooms(&part) {
            let room = Size::new(width, 5000.0);
            let plan = match part.query_at(Level::Preferred, &(), room) {
                Ok(plan) => plan,
                // A list with a stage that is hidden and one that is not
                Err(AllocationError::InvalidInput) => continue,
                // What needs more than it says: a list of stages in the least
                // width of its last, whose last holds such a list in turn. It
                // is so with nothing hanging over, in a width of its own
                Err(failure) => {
                    let part = tree(seed, Say::Nothing);
                    let [least, .., most] = rooms(&part);
                    let refused = (0..=(most - least) as u16).any(|more| {
                        let room = Size::new(least + f32::from(more), 5000.0);
                        part.query_at(Level::Preferred, &(), room).is_err()
                    });
                    assert!(refused, "{seed} at {width}: {failure:?}");
                    refused_alike += 1;
                    continue;
                }
            };
            assert_eq!(wrong(&part, &plan), [] as [String; 0], "{seed} at {width}");
            assert!(plan.size().width <= width + 0.01, "{seed} at {width}");
            let (starts, under) = (Vec::new(), 0);
            let mut bars = Bars {
                starts,
                under,
                clear,
            };
            bars.look(&part, &plan, 0.0, 0.0);
            assert_eq!(bars.under, 0, "{seed} at {width}: under a bar");
            clear = bars.clear;
            part.walk(Level::Preferred, &plan, |visit| {
                hanging += usize::from(!visit.plan.over().is_none());
            });
        }
    }
    assert!(hanging > 50_000, "{hanging} parts hang over");
    assert!(clear > 5_000, "{clear} are clear of a bar");
    assert!(refused_alike < 50, "{refused_alike} were refused");
}
