// SPDX-License-Identifier: GPL-3.0-only

//! One answer per question per pass (`layout_answers.rs`): the gates.
//!
//! Two kinds of test, neither of which measures time.
//!
//! **Counts.** Small fixed pages, laid out once, with the number of times
//! each leaf's view is built asserted exactly. These are the performance
//! gate of the layout engine in the widgets: a leaf costs its different
//! questions and the one build that shows it. Each test's comment gives the
//! arithmetic. A count that is wrong fails with the questions that were put
//! to that leaf's view, and a question put twice in one pass is named.
//!
//! **Boxes.** The same pages laid out with answers shared and with every
//! question put to the view (`answers::SHARING` off, a switch that exists
//! only in tests): every box of the laid-out tree must be identical. Sharing
//! may change what is built, never what is decided.

use super::answers::{MEASURED, Question, SHARING};
use super::*;
use crate::button::Button;
use crate::test_renderer::renderer;
use std::cell::RefCell;
use std::collections::HashMap;

const GAP: f32 = 8.0;

/// What a page's leaves are called, and how often each one's view was built.
#[derive(Default)]
struct Leaves {
    /// The name of each build, in order.
    built: RefCell<Vec<&'static str>>,
    /// Each counted leaf's number (`Child::leaf_number`) and its name.
    names: RefCell<HashMap<u64, &'static str>>,
}

/// A leaf `width` × `height` called `name`, whose builds are counted.
fn counted(leaves: &Rc<Leaves>, name: &'static str, width: f32, height: f32) -> Child<'static, ()> {
    let record = leaves.clone();
    let leaf = child(move |_| {
        record.built.borrow_mut().push(name);
        widget::Space::new().width(width).height(height).into()
    });
    if let Some(number) = leaf.leaf_number() {
        leaves.names.borrow_mut().insert(number, name);
    }
    leaf
}

/// One question, in words.
fn in_words(question: &Question) -> String {
    let room = question.room.map(f32::from_bits);
    format!(
        "at {:?}, {} in {} × {}",
        question.level,
        if question.needed_height {
            "the height it needs"
        } else {
            "its size"
        },
        room[0],
        room[1]
    )
}

/// Lay `page` out once in `room`, and check the stage chosen and the number
/// of times each named leaf's view was built. Leaves not named in
/// `expected` must not have been built at all.
fn gate(
    page: impl FnOnce(&Rc<Leaves>) -> ResponsiveLevels<'static, ()>,
    room: Size,
    stage: usize,
    expected: &[(&'static str, usize)],
) {
    let leaves = Rc::new(Leaves::default());
    let mut widget = page(&leaves);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    MEASURED.with(|measured| measured.borrow_mut().clear());
    widget.layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, room),
    );
    let chosen = widget
        .selection()
        .and_then(|selection| selection.as_ref().ok())
        .map(|selected| selected.stage_index);
    assert_eq!(chosen, Some(stage), "the stage chosen in {room:?}");

    let measured = MEASURED.with(|measured| std::mem::take(&mut *measured.borrow_mut()));
    let names = leaves.names.borrow();
    let name_of = |question: &Question| names.get(&question.leaf).copied().unwrap_or("a leaf");
    // No question is put twice in a pass.
    let mut seen = HashMap::new();
    for question in &measured {
        let times = seen.entry(*question).or_insert(0usize);
        *times += 1;
        assert!(
            *times == 1,
            "asked twice in one pass: {} {}",
            name_of(question),
            in_words(question)
        );
    }
    // Each leaf's builds: its questions, and one where it is shown.
    let mut built: HashMap<&str, usize> = HashMap::new();
    for name in leaves.built.borrow().iter() {
        *built.entry(name).or_default() += 1;
    }
    for (name, count) in expected {
        let actual = built.remove(name).unwrap_or(0);
        let questions: Vec<String> = measured
            .iter()
            .filter(|question| name_of(question) == *name)
            .map(in_words)
            .collect();
        assert_eq!(
            actual, *count,
            "{name} was built {actual} times, not {count}, in {room:?}. It was asked: {questions:#?}; \
             the rest of its builds showed it."
        );
    }
    assert!(built.is_empty(), "built and not expected: {built:?}");
}

/// Row `index` of a page: a label 200 × 20 and a control 80 × 30.
const ROWS: [(&str, &str); 3] = [
    ("label 0", "control 0"),
    ("label 1", "control 1"),
    ("label 2", "control 2"),
];

/// Three rows, each a label beside its control, in a column: 288 wide.
fn flat_rows(leaves: &Rc<Leaves>) -> Child<'static, ()> {
    column_child(
        ROWS.iter()
            .map(|(label, control)| {
                row_child(
                    vec![
                        counted(leaves, label, 200.0, 20.0),
                        counted(leaves, control, 80.0, 30.0),
                    ],
                    GAP,
                )
            })
            .collect(),
        GAP,
    )
}

/// The rows beside a side panel 100 wide (396 in all), or else the rows
/// alone (288), the second stage at `second`. Both stages hold the same
/// rows, as clones.
fn flat_page(leaves: &Rc<Leaves>, second: Level) -> ResponsiveLevels<'static, ()> {
    let rows = flat_rows(leaves);
    let side = counted(leaves, "side", 100.0, 50.0);
    stages(vec![
        Stage::new(Level::Preferred, row_child(vec![side, rows.clone()], GAP)),
        Stage::new(second, rows),
    ])
}

/// Every row's label and control, each built `count` times.
fn each_row(count: usize) -> Vec<(&'static str, usize)> {
    ROWS.iter()
        .flat_map(|(label, control)| [(*label, count), (*control, count)])
        .collect()
}

// A flat page in a room that fits its first stage. Every leaf is asked two
// things: its size in unbounded room (by the root's measurement, by its
// row's and by its column's: one question), and the height it needs at the
// width it is allocated (when the stage is planned). Then it is built once
// to be shown. 2 + 1 = 3, for the rows' leaves and for the side panel.
#[test]
fn a_flat_page_builds_each_leaf_three_times() {
    let mut expected = each_row(3);
    expected.push(("side", 3));
    gate(
        |leaves| flat_page(leaves, Level::Preferred),
        Size::new(500.0, 400.0),
        0,
        &expected,
    );
}

// The same page in a room too narrow for its first stage (396) and wide
// enough for its second (288). The first stage is refused on its measured
// width alone, which asks every leaf its size in unbounded room. The second
// stage holds the same rows at the same level, so that question is already
// answered; planning it asks each row's leaf the height it needs at its
// width, and the stage is shown. Still 2 + 1 = 3 for the rows' leaves: a
// stage that is refused costs nothing more. The side panel was asked one
// thing and is not shown: 1.
#[test]
fn a_stage_that_is_refused_adds_no_build_for_the_leaves_the_next_one_shares() {
    let mut expected = each_row(3);
    expected.push(("side", 1));
    gate(
        |leaves| flat_page(leaves, Level::Preferred),
        Size::new(300.0, 400.0),
        1,
        &expected,
    );
}

// The level is part of the question. With the second stage at Mild, each
// row's leaf is asked its size in unbounded room at Preferred (the first
// stage, refused) and again at Mild (the second), then the height it needs
// at its width at Mild, and is shown: 3 + 1 = 4. A leaf may draw another
// form at another level, so nothing is shared between levels.
#[test]
fn a_stage_at_another_level_asks_again() {
    let mut expected = each_row(4);
    expected.push(("side", 1));
    gate(
        |leaves| flat_page(leaves, Level::Mild),
        Size::new(300.0, 400.0),
        1,
        &expected,
    );
}

/// Three rows, each an own root: the control beside the label (288 wide),
/// or else below it (200 wide), the two stages holding the same label and
/// control as clones.
fn own_root_page(leaves: &Rc<Leaves>) -> ResponsiveLevels<'static, ()> {
    let rows = ROWS
        .iter()
        .map(|(label, control)| {
            let label = counted(leaves, label, 200.0, 20.0);
            let control = counted(leaves, control, 80.0, 30.0);
            own_root(
                vec![OwnStage::given(row_child(
                    vec![label.clone(), control.clone()],
                    GAP,
                ))],
                OwnStage::given(column_child(vec![label, control], GAP)),
            )
        })
        .collect();
    stages(vec![Stage::new(Level::Preferred, column_child(rows, GAP))])
}

// Rows as own roots, in a room where each shows its first stage. Measuring
// a row asks its first and its last stage, which hold the same two leaves:
// each leaf's size in unbounded room, one question however often the page,
// the column and the row itself measure. Planning the row plans its first
// stage, which asks each leaf the height it needs at its width. Then the
// stage is shown. 2 + 1 = 3: an own root costs its leaves nothing.
#[test]
fn rows_as_own_roots_build_each_leaf_three_times() {
    gate(own_root_page, Size::new(400.0, 400.0), 0, &each_row(3));
}

// The same in a room of 250, where each row's first stage (288) does not
// fit and its last does. The first stage is refused on its measured width,
// already known; the last stage is planned, asking each leaf the height it
// needs at its width, and shown. 2 + 1 = 3 again.
#[test]
fn rows_as_own_roots_in_their_last_stage_build_each_leaf_three_times() {
    gate(own_root_page, Size::new(250.0, 400.0), 0, &each_row(3));
}

/// A header above a scroller that grows on both axes, in a page that fills
/// its room.
fn scroller_page(leaves: &Rc<Leaves>) -> ResponsiveLevels<'static, ()> {
    let record = leaves.clone();
    let scroller = scroll_child(
        move |_| {
            record.built.borrow_mut().push("scroller");
            widget::Space::new()
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        },
        Size::new(80.0, 40.0),
    )
    .grow(1.0)
    .grow_height(1.0);
    if let Some(number) = scroller.leaf_number() {
        leaves.names.borrow_mut().insert(number, "scroller");
    }
    let header = counted(leaves, "header", 200.0, 20.0);
    stages(vec![Stage::new(
        Level::Preferred,
        column_child(vec![header, scroller], GAP),
    )])
    .height(Length::Fill)
}

// A scroller that grows on both axes is a boundary on both
// (`household_layout::Child::boundary`): its size is its floor and the
// room, and its view is asked nothing. It is built once, to be shown: 0 + 1
// = 1. The header beside it is an ordinary leaf: 2 + 1 = 3.
#[test]
fn a_scroller_that_grows_on_both_axes_is_built_once() {
    gate(
        scroller_page,
        Size::new(300.0, 400.0),
        0,
        &[("header", 3), ("scroller", 1)],
    );
}

/// Sharing off for as long as this lives.
struct NothingShared;

impl NothingShared {
    fn begin() -> Self {
        SHARING.set(false);
        Self
    }
}

impl Drop for NothingShared {
    fn drop(&mut self) {
        SHARING.set(true);
    }
}

// The gate has something to catch: with nothing shared, the flat page puts
// the same question to a leaf more than once, and builds it more than
// three times.
#[test]
fn without_sharing_the_same_question_is_put_more_than_once() {
    let _off = NothingShared::begin();
    let leaves = Rc::new(Leaves::default());
    let mut widget = flat_page(&leaves, Level::Preferred);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    MEASURED.with(|measured| measured.borrow_mut().clear());
    widget.layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, Size::new(500.0, 400.0)),
    );
    let measured = MEASURED.with(|measured| std::mem::take(&mut *measured.borrow_mut()));
    let mut different = measured.clone();
    different.sort_by_key(|question| (question.leaf, question.needed_height, question.room));
    different.dedup();
    assert!(measured.len() > different.len());
    let label = leaves
        .built
        .borrow()
        .iter()
        .filter(|name| **name == "label 0")
        .count();
    assert!(label > 3, "label 0 was built {label} times");
}

// Boxes: the pages as an app would write them, with text that wraps and
// real buttons, so that heights depend on widths.

fn label(row: usize) -> Child<'static, ()> {
    child(move |_| widget::text(format!("Row {row}: show the reading column here")).into())
        .minimum_width(|_, _| 120.0)
}

fn control() -> Child<'static, ()> {
    child(|_| Button::secondary("Change").on_press(()).into()).weight(0.0)
}

#[derive(Clone, Copy, Debug)]
enum Page {
    /// Rows in the root's own stages: beside a side panel, or else alone
    /// at Mild.
    Flat,
    /// Each row an own root, in a root of two stages.
    OwnRoots,
    /// Each row a list of stages in a leaf of its own, the widget an own
    /// root replaces, whose stages are clones made once.
    NestedLists,
    /// The rows above a scroller that grows on both axes.
    Scroller,
}

fn text_page(page: Page) -> ResponsiveLevels<'static, ()> {
    let side = || child(|_| widget::Space::new().width(100).height(50).into());
    let beside = |row| row_child(vec![label(row), control()], GAP);
    let below = |row| column_child(vec![label(row), control()], GAP);
    let two_stages = |rows: Child<'static, ()>| {
        stages(vec![
            Stage::new(Level::Preferred, row_child(vec![side(), rows.clone()], GAP)),
            Stage::new(Level::Mild, rows),
        ])
    };
    match page {
        Page::Flat => two_stages(column_child((0..3).map(beside).collect(), GAP)),
        Page::OwnRoots => {
            let row = |row| {
                let (label, control) = (label(row), control());
                own_root(
                    vec![OwnStage::given(row_child(
                        vec![label.clone(), control.clone()],
                        GAP,
                    ))],
                    OwnStage::given(column_child(vec![label, control], GAP)),
                )
            };
            two_stages(column_child((0..3).map(row).collect(), GAP))
        }
        Page::NestedLists => {
            let row = |row| {
                let (first, last) = (beside(row), below(row));
                child(move |_| {
                    stages(vec![
                        Stage::new(Level::Preferred, first.clone()),
                        Stage::new(Level::Preferred, last.clone()),
                    ])
                    .into()
                })
                .minimum_width(|_, _| 120.0)
            };
            two_stages(column_child((0..3).map(row).collect(), GAP))
        }
        Page::Scroller => {
            let scroller = scroll_child(
                |_| {
                    cosmic::iced::widget::scrollable(widget::Space::new().width(500).height(500))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                },
                Size::new(80.0, 40.0),
            )
            .grow(1.0)
            .grow_height(1.0);
            stages(vec![Stage::new(
                Level::Preferred,
                column_child(vec![beside(0), below(1), scroller], GAP),
            )])
            .height(Length::Fill)
        }
    }
}

/// Every box of a laid-out tree, from the root's corner, in order.
fn boxes(node: &layout::Node, origin: Vector, all: &mut Vec<Rectangle>) {
    let bounds = node.bounds() + origin;
    all.push(bounds);
    for child in node.children() {
        boxes(child, Vector::new(bounds.x, bounds.y), all);
    }
}

/// The stage chosen (none when no stage fits) and every box, for `page` laid
/// out in `room`.
fn decided(page: Page, room: Size, renderer: &Renderer) -> (Option<usize>, Vec<Rectangle>) {
    let mut widget = text_page(page);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let node = widget.layout(&mut tree, renderer, &layout::Limits::new(Size::ZERO, room));
    let stage = widget
        .selection()
        .and_then(|selection| selection.as_ref().ok())
        .map(|selected| selected.stage_index);
    let mut all = Vec::new();
    boxes(&node, Vector::new(0.0, 0.0), &mut all);
    (stage, all)
}

/// Sharing changes no decision and no box: on every page, at widths from
/// too narrow for any stage to wide enough for the first, and in a tall and
/// a short room, the stage chosen and every box of the tree are the same
/// with answers shared as with every question put to the view.
#[test]
fn shared_answers_change_no_box() {
    let renderer = renderer();
    let mut compared = 0;
    let mut stages_seen = std::collections::BTreeSet::new();
    // Printed for the curious, and asserted nowhere: times are not a gate.
    let mut time = [std::time::Duration::ZERO; 2];
    for page in [
        Page::Flat,
        Page::OwnRoots,
        Page::NestedLists,
        Page::Scroller,
    ] {
        for height in [2000.0, 150.0] {
            for step in 0..=30 {
                let room = Size::new(60.0 + 16.0 * step as f32, height);
                let started = std::time::Instant::now();
                let shared = decided(page, room, &renderer);
                time[0] += started.elapsed();
                let started = std::time::Instant::now();
                let unshared = {
                    let _off = NothingShared::begin();
                    decided(page, room, &renderer)
                };
                time[1] += started.elapsed();
                assert_eq!(shared, unshared, "{page:?} in {room:?}");
                compared += 1;
                stages_seen.insert((format!("{page:?}"), shared.0));
            }
        }
    }
    println!(
        "compared {compared} rooms (shared {:?}, not shared {:?}); pages and stages reached: {stages_seen:?}",
        time[0], time[1]
    );
    // Both stages of the two-stage pages were reached, and no stage at all.
    for page in ["Flat", "OwnRoots", "NestedLists"] {
        for stage in [None, Some(0), Some(1)] {
            assert!(
                stages_seen.contains(&(page.to_string(), stage)),
                "{page} never reached {stage:?}"
            );
        }
    }
}

// A view that keeps state between layouts, and a stage refused after it was
// laid out live.

/// A native view that keeps its extent outside its tree, as a virtualised
/// list keeps its items' extents: it answers with the extent it has, and a
/// live layout (not a disposable measurement) finds the real one, 240, and
/// records it.
struct Remembering(Rc<Cell<f32>>);

impl Widget<(), Theme, Renderer> for Remembering {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        if !is_speculative() {
            self.0.set(240.0);
        }
        layout::Node::new(Size::new(100.0, self.0.get()))
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}

/// Two stages at one level holding clones of one remembering view, whose
/// extent is `estimated` before it is first laid out live. Returns the
/// stage chosen, the height of the chosen stage, and how often the view was
/// asked its size in unbounded room.
fn remembering_page(estimated: f32) -> (Option<usize>, Option<f32>, usize) {
    let extent = Rc::new(Cell::new(estimated));
    let view = child(move |_| Element::new(Remembering(extent.clone())));
    let number = view.leaf_number();
    let mut widget = stages(vec![
        Stage::new(Level::Preferred, view.clone()),
        Stage::new(Level::Preferred, view),
    ]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    MEASURED.with(|measured| measured.borrow_mut().clear());
    widget.layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 500.0)),
    );
    let selected = widget
        .selection()
        .and_then(|selection| selection.as_ref().ok());
    let unbounded = [f32::INFINITY.to_bits(); 2];
    let asked = MEASURED.with(|measured| {
        std::mem::take(&mut *measured.borrow_mut())
            .iter()
            .filter(|question| Some(question.leaf) == number && question.room == unbounded)
            .count()
    });
    (
        selected.map(|selected| selected.stage_index),
        selected.map(|selected| selected.geometry.size.height),
        asked,
    )
}

// The view estimates 300 and is really 240. The first stage is planned 300
// high from the estimate, laid out live at 240, where the view records 240,
// and refused, because 240 is not 300. The second stage holds the same
// leaf and asks the same question: it must be put to the view again, which
// now answers 240, so the stage is planned 240 high and accepted. Given
// the answer kept from before the refusal, it would be planned 300 high
// and refused too, and nothing would show.
#[test]
fn a_stage_refused_after_a_live_layout_makes_the_next_one_ask_again() {
    let (stage, height, asked) = remembering_page(300.0);
    assert_eq!(stage, Some(1));
    assert_eq!(height, Some(240.0));
    assert_eq!(
        asked, 2,
        "once for the first stage, once more after it was refused"
    );
}

// The ordinary case: the view's estimate is right, the first stage is
// accepted, nothing is forgotten, and the question is put once.
#[test]
fn with_no_refusal_the_question_is_put_once() {
    let (stage, height, asked) = remembering_page(240.0);
    assert_eq!(stage, Some(0));
    assert_eq!(height, Some(240.0));
    assert_eq!(asked, 1);
}

// The same for a list that joined the pass: the two stages are in a list
// laid out inside a leaf's view, in the live tree of the list that owns
// the pass. The inner list refuses its first stage and must ask again.
#[test]
fn a_nested_list_that_refuses_a_stage_forgets_the_answers_of_the_pass_it_joined() {
    let extent = Rc::new(Cell::new(300.0));
    let view = child(move |_| Element::new(Remembering(extent.clone())));
    let number = view.leaf_number();
    let chosen_inside = Rc::new(Cell::new(None));
    let record = chosen_inside.clone();
    let inner = child(move |_| {
        let record = record.clone();
        Element::new(Reporting {
            list: stages(vec![
                Stage::new(Level::Preferred, view.clone()),
                Stage::new(Level::Preferred, view.clone()),
            ]),
            chosen: record,
        })
    });
    let mut widget = stages(vec![Stage::new(Level::Preferred, inner)]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    MEASURED.with(|measured| measured.borrow_mut().clear());
    widget.layout(
        &mut tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, Size::new(400.0, 500.0)),
    );
    let measured = MEASURED.with(|measured| std::mem::take(&mut *measured.borrow_mut()));
    // Laid out live, the inner list refused its first stage (planned 300,
    // laid out 240) and took its second, planned from a fresh answer. (The
    // outer list had planned its one stage 300 high from the measurement
    // of the inner one, so it then refuses that stage; what is tested here
    // is the inner list's choice.)
    assert_eq!(chosen_inside.get(), Some((1, 240.0)));
    // The view's unbounded question was put more than once in the pass.
    let unbounded = [f32::INFINITY.to_bits(); 2];
    let asked = measured
        .iter()
        .filter(|question| Some(question.leaf) == number && question.room == unbounded)
        .count();
    assert!(asked >= 2, "asked {asked} times");
}

/// A list of stages as a native view, which reports the stage it chose and
/// that stage's height each time it is laid out live.
struct Reporting {
    list: ResponsiveLevels<'static, ()>,
    chosen: Rc<Cell<Option<(usize, f32)>>>,
}

impl Widget<(), Theme, Renderer> for Reporting {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // The list's node in the tree, made the first time it is needed.
        if tree.children.is_empty() {
            tree.children
                .push(Tree::new(&self.list as &dyn Widget<(), Theme, Renderer>));
        }
        let Some(tree) = tree.children.first_mut() else {
            return layout::Node::new(Size::ZERO);
        };
        let node = self.list.layout(tree, renderer, limits);
        if !is_speculative() {
            self.chosen.set(
                self.list
                    .selection()
                    .and_then(|selection| selection.as_ref().ok())
                    .map(|selected| (selected.stage_index, selected.geometry.size.height)),
            );
        }
        let size = node.size();
        layout::Node::with_children(size, vec![node])
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}

// The end of a pass.

/// The questions put when `widget` is laid out once in 500 × 400.
fn questions_of(widget: &mut ResponsiveLevels<'static, ()>, tree: &mut Tree) -> Vec<Question> {
    MEASURED.with(|measured| measured.borrow_mut().clear());
    widget.layout(
        tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, Size::new(500.0, 400.0)),
    );
    MEASURED.with(|measured| std::mem::take(&mut *measured.borrow_mut()))
}

// Nothing is kept between passes: the same widget, with the same leaves
// and so the same numbers, laid out twice, puts every question both times.
// Were the answers still there when the first pass ended, the second
// would put none.
#[test]
fn the_answers_are_gone_when_the_pass_ends() {
    let leaves = Rc::new(Leaves::default());
    let mut widget = flat_page(&leaves, Level::Preferred);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let first = questions_of(&mut widget, &mut tree);
    assert!(!first.is_empty());
    let second = questions_of(&mut widget, &mut tree);
    assert_eq!(first, second);
}

// A view that panics while it is measured ends the pass as the panic
// unwinds: the answers given before it are not there for the next layout
// on this thread, and that layout opens a pass of its own.
#[test]
fn the_answers_are_gone_after_a_panic_unwinds_through_the_pass() {
    let leaves = Rc::new(Leaves::default());
    let steady = counted(&leaves, "steady", 100.0, 20.0);
    let panicking = child(|_| -> Element<'static, ()> { panic!("a view that cannot be built") });
    let mut doomed = stages(vec![Stage::new(
        Level::Preferred,
        column_child(vec![steady.clone(), panicking], GAP),
    )]);
    let mut tree = Tree::new(&doomed as &dyn Widget<(), Theme, Renderer>);
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        questions_of(&mut doomed, &mut tree)
    }));
    assert!(unwound.is_err());
    // The steady leaf was asked before the panic.
    assert_eq!(leaves.built.borrow().len(), 1);

    // The same leaf in another list: asked again, its two questions and
    // the build that shows it, each question once.
    let mut after = stages(vec![Stage::new(Level::Preferred, steady)]);
    let mut tree = Tree::new(&after as &dyn Widget<(), Theme, Renderer>);
    let asked = questions_of(&mut after, &mut tree);
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(leaves.built.borrow().len(), 1 + 3);
    // And that pass ended too: laid out again, it asks again.
    assert_eq!(questions_of(&mut after, &mut tree).len(), 2);
}

// A scroller that grows on one axis is asked one question
// (`household_layout::Child::boundary`).

/// A header above a scroller whose content is 120 × 500, growing as
/// `grow` makes it, in a page that fills its room.
fn one_axis_page(
    leaves: &Rc<Leaves>,
    grow: fn(Child<'static, ()>) -> Child<'static, ()>,
) -> ResponsiveLevels<'static, ()> {
    let record = leaves.clone();
    let scroller = grow(scroll_child(
        move |_| {
            record.built.borrow_mut().push("scroller");
            widget::Space::new().width(120).height(500).into()
        },
        Size::new(80.0, 40.0),
    ));
    if let Some(number) = scroller.leaf_number() {
        leaves.names.borrow_mut().insert(number, "scroller");
    }
    let header = counted(leaves, "header", 200.0, 20.0);
    stages(vec![Stage::new(
        Level::Preferred,
        column_child(vec![header, scroller], GAP),
    )])
    .height(Length::Fill)
}

// Growing in width only, its width is its floor and the room, and it is
// asked one thing: the height its content needs at the width it is given.
// One question and the build that shows it: 1 + 1 = 2. The header: 2 + 1.
#[test]
fn a_scroller_that_grows_in_width_only_is_built_twice() {
    gate(
        |leaves| one_axis_page(leaves, |scroller| scroller.grow(1.0)),
        Size::new(300.0, 400.0),
        0,
        &[("header", 3), ("scroller", 2)],
    );
}

// Growing in height only, its height is its floor and the room, and it is
// asked one thing: its size in unbounded room, for its width. One question
// and the build that shows it: 1 + 1 = 2. The header: 2 + 1.
#[test]
fn a_scroller_that_grows_in_height_only_is_built_twice() {
    gate(
        |leaves| one_axis_page(leaves, |scroller| scroller.grow_height(1.0)),
        Size::new(300.0, 400.0),
        0,
        &[("header", 3), ("scroller", 2)],
    );
}

// A list that refuses a stage while it is being measured.

// The page is a header above a leaf whose view is a list of two stages.
// The inner list's first stage is a frame declared with a padding of 2
// whose decorator pads 5: wherever it is laid out it disagrees with its
// plan, and the inner list refuses it and takes its second stage. That
// happens each time the outer list measures the inner one, in a disposable
// measurement, where no view records anything (`is_speculative`); so
// nothing is forgotten there, and the header, an ordinary leaf, is still
// built 2 + 1 = 3 times: unbounded, at its width, and shown. Only the
// refusal in the live layout, at the end, drops the pass's answers.
#[test]
fn a_nested_list_that_refuses_a_stage_while_it_is_measured_costs_the_other_leaves_nothing() {
    let leaves = Rc::new(Leaves::default());
    let header = counted(&leaves, "header", 200.0, 20.0);
    let number = header.leaf_number();
    let inner = child(|_| {
        stages(vec![
            Stage::new(
                Level::Preferred,
                framed_child(
                    child(|_| widget::Space::new().width(100).height(30).into()),
                    2.0,
                    |content| widget::container(content).padding(5.0).into(),
                ),
            ),
            Stage::new(
                Level::Preferred,
                child(|_| widget::Space::new().width(100).height(40).into()),
            ),
        ])
        .into()
    });
    let mut widget = stages(vec![Stage::new(
        Level::Preferred,
        column_child(vec![header, inner], GAP),
    )]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let asked: Vec<Question> = questions_of(&mut widget, &mut tree)
        .into_iter()
        .filter(|question| Some(question.leaf) == number)
        .collect();
    let chosen = widget
        .selection()
        .and_then(|selection| selection.as_ref().ok())
        .map(|selected| selected.stage_index);
    assert_eq!(chosen, Some(0));
    let words: Vec<String> = asked.iter().map(in_words).collect();
    assert_eq!(
        asked.len(),
        2,
        "the header was asked {} times, not 2: {words:#?}",
        asked.len()
    );
    assert_eq!(leaves.built.borrow().len(), 3, "{words:#?}");
}
