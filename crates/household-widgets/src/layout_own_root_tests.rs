// SPDX-License-Identifier: GPL-3.0-only

//! An own root (`own_root`) in the widgets: beside what it replaces, and
//! where it meets the widgets' own bookkeeping.
//!
//! What it replaces is a second `stages(..)` widget placed as a leaf, with
//! its least width written by hand. Over a range of widths, and just either
//! side of each change of stage, the two must choose the same stage and lay
//! out at the same sizes when the hand-written width is the part's measured
//! least width (`the_part_decides_as_the_nested_widget_with_its_measured_floor`).
//!
//! The rest pins what is the widgets' own: that the stage rendered is the
//! stage the plan records, that reports and regions declared inside a stage
//! are those of the chosen stage at its level, that native state is kept
//! across a change of stage as the nested widget keeps it, that a stage
//! whose native view disagrees with its plan refuses the holder's stage,
//! and that the part renders as planned where it is fixed, framed, in forms,
//! growing, shown through `Child::view`, or the content of a pop-up or a
//! hover card.

use super::test_fixtures::{shaped_viewport, sized};
use super::*;
use crate::button::Button;
use crate::test_renderer::renderer;
use cosmic::iced::Point;
use std::cell::RefCell;

const GAP: f32 = 8.0;
const HEIGHT: f32 = 100_000.0;
/// The useful width of the label that may wrap.
const WRAPPED: f32 = 120.0;

/// The stage whose label was built last: the one committed.
type Shown = Rc<Cell<usize>>;

fn label(shown: &Shown, stage: usize) -> Child<'static, ()> {
    let shown = shown.clone();
    child(move |_| {
        shown.set(stage);
        widget::text("Row 000: show the reading column here").into()
    })
}

fn control() -> Child<'static, ()> {
    child(|_| Button::secondary("Change").on_press(()).into()).weight(0.0)
}

/// A setting row's three arrangements: control beside the label, below it,
/// and below a label that wraps.
fn arrangements(shown: &Shown) -> [Child<'static, ()>; 3] {
    [
        row_child(vec![label(shown, 0), control()], GAP),
        column_child(vec![label(shown, 1), control()], GAP),
        column_child(
            vec![label(shown, 2).minimum_width(|_, _| WRAPPED), control()],
            GAP,
        ),
    ]
}

fn as_part(shown: &Shown) -> Child<'static, ()> {
    let [beside, below, wrapped] = arrangements(shown);
    own_root(
        vec![
            OwnStage::at(Level::Preferred, beside),
            OwnStage::at(Level::Preferred, below),
        ],
        OwnStage::at(Level::Preferred, wrapped),
    )
}

fn as_widget(shown: &Shown, floor: f32) -> Child<'static, ()> {
    let shown = shown.clone();
    child(move |_| {
        stages(
            arrangements(&shown)
                .into_iter()
                .map(|content| Stage::new(Level::Preferred, content))
                .collect(),
        )
        .into()
    })
    .minimum_width(move |_, _| floor)
}

#[derive(Clone, Copy, Debug)]
enum Holder {
    /// The part alone in the holder's column.
    Column,
    /// The part beside a fixed control in a row, so the holder shares
    /// width between them by the part's measured floor.
    Row,
    /// The part in a frame-less column of two: the same part twice.
    Twice,
}

fn held(holder: Holder, part: impl Fn() -> Child<'static, ()>) -> ResponsiveLevels<'static, ()> {
    let content = match holder {
        Holder::Column => column_child(vec![part()], GAP),
        Holder::Row => row_child(vec![part(), control()], GAP),
        Holder::Twice => column_child(vec![part(), part()], GAP),
    };
    stages(vec![Stage::new(Level::Preferred, content)])
}

/// What a layout decided: whether the holder's stage fitted, the holder's
/// size, the row's own stage, and the bounds of every innermost native
/// node (the texts and the buttons' contents), from the root's corner.
#[derive(Debug, PartialEq)]
struct Decided {
    fits: bool,
    size: Size,
    stage: usize,
    boxes: Vec<Rectangle>,
}

fn innermost(node: &layout::Node, origin: Vector, boxes: &mut Vec<Rectangle>) {
    let bounds = node.bounds() + origin;
    if node.children().is_empty() {
        boxes.push(bounds);
    }
    for child in node.children() {
        innermost(child, Vector::new(bounds.x, bounds.y), boxes);
    }
}

fn decide(mut widget: ResponsiveLevels<'static, ()>, shown: &Shown, width: f32) -> Decided {
    let renderer = renderer();
    shown.set(usize::MAX);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let node = widget.layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, Size::new(width, HEIGHT)),
    );
    let fits = widget.selection().unwrap().is_ok();
    let mut boxes = Vec::new();
    innermost(&node, Vector::new(0.0, 0.0), &mut boxes);
    Decided {
        fits,
        size: node.size(),
        stage: if fits { shown.get() } else { usize::MAX },
        boxes,
    }
}

#[test]
fn the_part_decides_as_the_nested_widget_with_its_measured_floor() {
    let renderer = renderer();
    let shown: Shown = Rc::new(Cell::new(usize::MAX));
    let measured = as_part(&shown).query(Level::Preferred, &renderer);
    let floor = measured.minimum.width;
    // Each arrangement's own least width: where the stage changes.
    let changes: Vec<f32> = arrangements(&shown)
        .iter()
        .map(|stage| stage.query(Level::Preferred, &renderer).minimum.width)
        .collect();
    println!(
        "part measures preferred {:?}, minimum {:?}; stages' least widths {changes:?}",
        measured.preferred, measured.minimum
    );
    assert_eq!(floor, changes[2], "the least over the stages is the last's");
    assert!(changes[0] > changes[1] && changes[1] > changes[2]);
    // The list is well formed: no stage that can never be chosen.
    let part = as_part(&shown);
    let Structure::OwnRoot(list) = part.structure() else {
        panic!("not an own root");
    };
    assert!(
        list.never_chosen(Level::Preferred, &renderer, household_layout::Sides::NONE)
            .is_empty()
    );

    let control_width = control().query(Level::Preferred, &renderer).preferred.width;
    let started = std::time::Instant::now();
    let mut differences = Vec::new();
    let mut compared = 0;
    let mut seen = [0usize; 3];
    for holder in [Holder::Column, Holder::Row, Holder::Twice] {
        // In the row the part has the room less the control and the gap.
        let beside = match holder {
            Holder::Row => control_width + GAP,
            Holder::Column | Holder::Twice => 0.0,
        };
        let mut widths: Vec<f32> = (0..=440).map(|step| 60.0 + step as f32).collect();
        for change in &changes {
            for nudge in [-1.0, -0.5, -0.01, -0.002, 0.0, 0.002, 0.01, 0.5, 1.0] {
                widths.push(change + beside + nudge);
            }
        }
        for width in widths {
            let part = decide(held(holder, || as_part(&shown)), &shown, width);
            let nested = decide(held(holder, || as_widget(&shown, floor)), &shown, width);
            compared += 1;
            if part.fits && part.stage < 3 {
                seen[part.stage] += 1;
            }
            if part != nested {
                differences.push(format!(
                    "{holder:?} at {width}: part fits {} stage {} size {:?}; nested fits {} stage {} size {:?}; boxes equal {}",
                    part.fits,
                    part.stage,
                    part.size,
                    nested.fits,
                    nested.stage,
                    nested.size,
                    part.boxes == nested.boxes
                ));
            }
        }
    }
    println!(
        "compared {compared} layouts in {:?}; part's stage taken {seen:?} times; {} differ",
        started.elapsed(),
        differences.len()
    );
    for difference in &differences {
        println!("{difference}");
    }
    assert!(
        seen.iter().all(|count| *count > 0),
        "every stage was reached"
    );
    assert!(
        differences.is_empty(),
        "{} widths differ",
        differences.len()
    );
}

/// The plan records the stage chosen, and rendering shows that stage: a
/// plan whose record names a stage the list does not have is refused.
#[test]
fn rendering_uses_the_stage_the_plan_records_and_refuses_another_plans() {
    let renderer = renderer();
    let shown: Shown = Rc::new(Cell::new(usize::MAX));
    let part = as_part(&shown);
    let narrow = part.query(Level::Preferred, &renderer).minimum.width + 1.0;
    let plan = part
        .query_at(Level::Preferred, &renderer, Size::new(narrow, HEIGHT))
        .unwrap();
    assert_eq!(plan.children.len(), 1);
    assert_eq!(plan.children[0].index, 2, "the wrapped stage, at {narrow}");

    let lay_out = |plan: &GeometryPlan| {
        let faults = Faults::refusing();
        let mut content = part.render(Level::Preferred, plan, &faults);
        let mut tree = Tree::empty();
        let limits = layout::Limits::with_compression(
            Size::ZERO,
            Size::new(plan.size.width, f32::INFINITY),
            Size::new(true, true),
        );
        let node = layout_content(&mut tree, &mut content, &renderer, &limits).unwrap();
        (faults.is_empty(), node.size())
    };
    shown.set(usize::MAX);
    let (agrees, size) = lay_out(&plan);
    assert!(agrees);
    assert_eq!(size, plan.size);
    assert_eq!(shown.get(), 2, "the stage rendered is the stage planned");

    // The same plan, saying it was made by a stage that does not exist.
    let mut forged = plan.clone();
    forged.children[0].index = 7;
    assert!(!lay_out(&forged).0);
    // And saying it was made by another stage: that stage's parts are not
    // the ones the plan is bound to, so it is refused too.
    let mut other = plan.clone();
    other.children[0].index = 1;
    assert!(!lay_out(&other).0);
}

/// A native widget with state of its own: a count of the layouts its tree
/// node has been through, reported to `seen`. A measurement lays it out
/// over a fresh tree, so it reports 1 there; the committed layout is the
/// last of a pass, so after a pass `seen` holds the committed node's count,
/// which is above 1 only when the node's state was kept from the pass
/// before. It stands for a text field's focus and the text being edited,
/// which are kept in the same place.
struct Probe {
    seen: Rc<Cell<u32>>,
}

impl Widget<(), Theme, Renderer> for Probe {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Cell<u32>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Cell::new(0u32))
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        let count = tree.state.downcast_ref::<Cell<u32>>();
        count.set(count.get() + 1);
        self.seen.set(count.get());
        layout::Node::new(Size::new(200.0, 20.0))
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

/// The committed probe's count after a pass at 400 wide, a second pass at
/// 400, and a pass at 250, where the list goes from its first stage (probe
/// beside a box) to its last (a column). `probe_first` says whether the
/// column has the probe first, as the row has, or after the box.
fn state_across_a_change(as_part: bool, probe_first: bool) -> [u32; 3] {
    let renderer = renderer();
    let seen = Rc::new(Cell::new(0));
    let probe = || {
        let seen = seen.clone();
        child(move |_| Element::new(Probe { seen: seen.clone() }))
    };
    let filler = || child(|_| widget::Space::new().width(100).height(30).into());
    let beside = row_child(vec![probe(), filler()], GAP);
    let below = column_child(
        if probe_first {
            vec![probe(), filler()]
        } else {
            vec![filler(), probe()]
        },
        GAP,
    );
    let list = if as_part {
        own_root(
            vec![OwnStage::at(Level::Preferred, beside)],
            OwnStage::at(Level::Preferred, below),
        )
    } else {
        child(move |_| {
            stages(vec![
                Stage::new(Level::Preferred, beside.clone()),
                Stage::new(Level::Preferred, below.clone()),
            ])
            .into()
        })
        .minimum_width(|_, _| 200.0)
    };
    let mut widget = stages(vec![Stage::new(
        Level::Preferred,
        column_child(vec![list], GAP),
    )]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    [400.0, 400.0, 250.0].map(|width| {
        let limits = layout::Limits::new(Size::ZERO, Size::new(width, HEIGHT));
        let node = widget.layout(&mut tree, &renderer, &limits);
        assert!(widget.selection().unwrap().is_ok(), "at {width}");
        // 30 high beside, 58 high below: the stage did change.
        assert_eq!(node.size().height, if width > 300.0 { 30.0 } else { 58.0 });
        seen.get()
    })
}

#[test]
fn native_state_across_a_change_of_stage_is_kept_as_the_nested_widget_keeps_it() {
    for probe_first in [true, false] {
        let part = state_across_a_change(true, probe_first);
        let nested = state_across_a_change(false, probe_first);
        println!(
            "state probe, probe first in the column {probe_first}: part {part:?}, nested {nested:?}"
        );
        // Kept from one pass to the next while the stage stays.
        assert_eq!(part[..2], [1, 2]);
        assert_eq!(nested[..2], [1, 2]);
        assert_eq!(part, nested);
    }
}

// The widgets' bookkeeping inside a stage.

/// Two stages of plain boxes: 200 × 20, then 100 × 40.
fn boxes(first: Child<'static, ()>, last: Child<'static, ()>) -> Child<'static, ()> {
    own_root(
        vec![OwnStage::given(first)],
        OwnStage::at(Level::Strong, last),
    )
}

/// Lay `widget` out in `width` × `height` over `tree`.
fn lay_out(
    widget: &mut ResponsiveLevels<'static, ()>,
    tree: &mut Tree,
    width: f32,
    height: f32,
) -> layout::Node {
    widget.layout(
        tree,
        &renderer(),
        &layout::Limits::new(Size::ZERO, Size::new(width, height)),
    )
}

/// A report is made for the stage chosen and for no other, at that stage's
/// level, on the node the stage's part made; and it is published when the
/// plan is committed.
#[test]
fn a_report_inside_a_stage_is_the_chosen_stages_at_its_level() {
    let renderer = renderer();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let reporting = |source: u64, content: Child<'static, ()>| {
        let calls = calls.clone();
        content.report_information(SourceId(source), 1, move |level, plan| {
            calls.borrow_mut().push((source, level, plan.size));
            Vec::new()
        })
    };
    let list = || {
        boxes(
            reporting(1, sized(200.0, 20.0)),
            reporting(2, sized(100.0, 40.0)),
        )
    };
    for (width, source, level, size) in [
        (300.0, 1, Level::Preferred, Size::new(200.0, 20.0)),
        (150.0, 2, Level::Strong, Size::new(100.0, 40.0)),
    ] {
        calls.borrow_mut().clear();
        let plan = list()
            .query_at(Level::Preferred, &renderer, Size::new(width, HEIGHT))
            .unwrap();
        assert_eq!(*calls.borrow(), [(source, level, size)], "at {width}");
        let reports = plan.reports();
        assert_eq!(reports.len(), 1);
        assert_eq!(
            (reports[0].source, reports[0].level),
            (SourceId(source), level)
        );

        let mut widget = stages(vec![Stage::new(Level::Preferred, list())]);
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        let node = lay_out(&mut widget, &mut tree, width, HEIGHT);
        assert!(widget.selection().unwrap().is_ok(), "at {width}");
        let mut accepted = SourceReports::default();
        widget.operate(&mut tree, Layout::new(&node), &renderer, &mut accepted);
        let accepted = accepted.into_reports();
        assert_eq!(accepted.len(), 1, "at {width}");
        assert_eq!(accepted[0].report.source, SourceId(source));
        assert_eq!(accepted[0].report.level, level);
        assert_eq!(accepted[0].bounds.size(), size);
    }
}

/// A region named inside a stage is published with the chosen stage's box,
/// and the regions of the stages not chosen are not.
#[test]
fn a_region_inside_a_stage_is_published_for_the_chosen_stage_only() {
    let renderer = renderer();
    let region = |id| Region {
        id: RegionId(id),
        role: RegionRole::Section,
        revision: 1,
        section: None,
        column: None,
        order: None,
        viewport: None,
        clips: vec![],
    };
    for (width, id, size) in [
        (300.0, 1, Size::new(200.0, 20.0)),
        (150.0, 2, Size::new(100.0, 40.0)),
    ] {
        let list = boxes(
            sized(200.0, 20.0).report_region(region(1)),
            sized(100.0, 40.0).report_region(region(2)),
        );
        let mut widget = stages(vec![Stage::new(Level::Preferred, list)]);
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        let node = lay_out(&mut widget, &mut tree, width, HEIGHT);
        assert!(widget.selection().unwrap().is_ok(), "at {width}");
        let mut regions = RegionReports::default();
        widget.operate(&mut tree, Layout::new(&node), &renderer, &mut regions);
        let regions = regions.reports();
        assert_eq!(regions.len(), 1, "at {width}");
        assert_eq!(regions[0].region.id, RegionId(id));
        assert_eq!(regions[0].bounds.size(), size);
    }
}

/// A native widget that is 20 high the first time its tree node is laid
/// out and 30 high after: its measurement (over a fresh tree) and its
/// first commit agree, and its second commit disagrees with its plan.
struct Unsteady;

impl Widget<(), Theme, Renderer> for Unsteady {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Cell<u32>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Cell::new(0u32))
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        let count = tree.state.downcast_ref::<Cell<u32>>();
        count.set(count.get() + 1);
        layout::Node::new(Size::new(200.0, if count.get() == 1 { 20.0 } else { 30.0 }))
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

/// When the chosen stage's native view disagrees with its plan, the
/// holder's stage is refused and the holder's list goes on. The own root
/// does not go on to a later stage of its own: its choice was by width, and
/// the width has not changed.
#[test]
fn a_stage_that_disagrees_at_commit_refuses_the_holders_stage() {
    let list = own_root(
        vec![OwnStage::given(child(|_| Element::new(Unsteady)))],
        OwnStage::given(sized(100.0, 40.0)),
    );
    let mut widget = stages(vec![
        Stage::new(Level::Preferred, column_child(vec![list], GAP)),
        Stage::new(Level::Preferred, sized(50.0, 15.0)),
    ]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let chosen = |widget: &ResponsiveLevels<'static, ()>| {
        widget
            .selection()
            .unwrap()
            .as_ref()
            .map(|selected| selected.stage_index)
            .ok()
    };
    lay_out(&mut widget, &mut tree, 300.0, HEIGHT);
    assert_eq!(chosen(&widget), Some(0));
    // The same room again: the list's first stage still fits its width and
    // is planned 20 high, but its view is now 30.
    let node = lay_out(&mut widget, &mut tree, 300.0, HEIGHT);
    assert_eq!(chosen(&widget), Some(1));
    assert_eq!(node.size().height, 15.0);
}

/// A viewport 80 wide that takes all the height it is offered, and 60 when
/// unbounded, with a floor of 10.
fn viewport() -> Child<'static, ()> {
    shaped_viewport(
        |offer| {
            Size::new(
                80.0,
                if offer.height.is_finite() {
                    offer.height
                } else {
                    60.0
                },
            )
        },
        Size::new(80.0, 10.0),
    )
}

/// A list whose one stage is a header 20 high above a scroller that grows
/// in height, with a gap of 8.
fn header_over_a_scroller() -> Child<'static, ()> {
    own_root(
        vec![],
        OwnStage::given(column_child(
            vec![sized(80.0, 20.0), viewport().grow_height(1.0)],
            GAP,
        )),
    )
}

/// The planned height of the scroller in the first own root found below
/// `plan`, going down by first placements.
fn scroller_height(plan: &GeometryPlan) -> f32 {
    let mut node = plan;
    // The scroller's node is the only one with a floor of 10.
    loop {
        if let Some(scroller) = node
            .children
            .iter()
            .find(|placed| placed.geometry.minimum_height == 10.0)
        {
            return scroller.geometry.size.height;
        }
        node = &node.children.first().expect("a scroller below").geometry;
    }
}

/// A list that grows in height, by its own declaration or by growth a
/// frame or forms round it pass it, gives its stage the room it has, and
/// the plan is committed as it was made. In a room 300 high: the scroller
/// has 300 - 20 - 8 = 272, or 4 less inside a frame of 2.
#[test]
fn a_growing_list_gives_its_stage_the_room_however_it_came_to_grow() {
    let framed = |content| {
        framed_child(content, 2.0, |content| {
            widget::container(content).padding(2.0).into()
        })
    };
    let cases: [(&str, Child<'static, ()>, f32); 3] = [
        ("its own", header_over_a_scroller().grow_height(1.0), 272.0),
        (
            "a frame's",
            framed(header_over_a_scroller()).grow_height(1.0),
            268.0,
        ),
        (
            "forms'",
            forms(vec![(Level::Preferred, header_over_a_scroller())]).grow_height(1.0),
            272.0,
        ),
    ];
    for (whose, list, expected) in cases {
        let mut widget = stages(vec![Stage::new(
            Level::Preferred,
            column_child(vec![list], GAP),
        )])
        .height(Length::Fill);
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        let node = lay_out(&mut widget, &mut tree, 100.0, 300.0);
        let selected = widget.selection().unwrap().as_ref().expect(whose);
        assert_eq!(scroller_height(&selected.geometry), expected, "{whose}");
        assert_eq!(node.size().height, 300.0, "{whose}");
    }
}

/// The part renders as it was planned, and the stage agrees, where it is
/// fixed in width or in height, framed, or in forms, at widths on both
/// sides of its changes of stage.
#[test]
fn the_part_commits_as_planned_fixed_framed_and_in_forms() {
    let list = || boxes(sized(200.0, 20.0), sized(100.0, 40.0));
    type Wrap = fn(Child<'static, ()>) -> Child<'static, ()>;
    let wrappers: [(&str, Wrap); 5] = [
        ("plain", |list| list),
        ("fixed width", |list| {
            list.fixed_dimensions(Some(150.0), None)
        }),
        ("fixed height", |list| {
            list.fixed_dimensions(None, Some(50.0))
        }),
        ("framed", |list| {
            framed_child(list, 2.0, |content| {
                widget::container(content).padding(2.0).into()
            })
        }),
        ("in forms", |list| forms(vec![(Level::Preferred, list)])),
    ];
    for (name, wrap) in wrappers {
        for width in [120.0, 199.0, 204.0, 300.0] {
            let content = column_child(vec![wrap(list())], GAP);
            let mut widget = stages(vec![Stage::new(Level::Preferred, content)]);
            let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
            lay_out(&mut widget, &mut tree, width, HEIGHT);
            // `fixed width` needs 150 and the others 100 (104 framed): at
            // 120 the fixed width does not fit and the stage is refused,
            // and every other case is committed as planned.
            let fits = widget.selection().unwrap().is_ok();
            assert_eq!(
                fits,
                !(name == "fixed width" && width < 150.0),
                "{name} at {width}"
            );
        }
    }
}

/// `Child::view` shows an own root as it shows any composite: laid out in
/// the width it is given, it shows the stage for that width.
#[test]
fn a_view_of_the_part_shows_the_stage_for_its_width() {
    let renderer = renderer();
    let shown: Shown = Rc::new(Cell::new(usize::MAX));
    let part = as_part(&shown);
    let changes: Vec<f32> = arrangements(&shown)
        .iter()
        .map(|stage| stage.query(Level::Preferred, &renderer).minimum.width)
        .collect();
    for (width, stage) in [
        (changes[0] + 10.0, 0),
        (changes[0] - 10.0, 1),
        (changes[1] - 10.0, 2),
    ] {
        let mut view = part.view(Level::Preferred);
        let mut tree = Tree::new(view.as_widget());
        shown.set(usize::MAX);
        view.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(width, HEIGHT)),
        );
        assert_eq!(shown.get(), stage, "at {width}");
    }
}

/// A part that is laid out after what holds it was built still knows what it stands on.
#[test]
fn a_part_shown_through_child_view_keeps_the_surface_that_it_stands_on() {
    use crate::surface::Ground;
    let panel = Ground::of(household_tones::Surface::SidePanel);
    let seen = Rc::new(Cell::new(Ground::default()));
    let tells = seen.clone();
    let words = child(move |_| {
        tells.set(Ground::here());
        widget::text("Trees").into()
    });
    let part: Child<'static, ()> = column_child(vec![words], GAP);
    let held = panel.hold();
    let mut view = part.view(Level::Preferred);
    drop(held);
    let mut tree = Tree::new(view.as_widget());
    let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 200.0));
    (view.as_widget_mut()).layout(&mut tree, &renderer(), &limits);
    assert_eq!(seen.get(), panel);
    assert_eq!(Ground::here(), Ground::default(), "nothing is left held");
}

/// A pop-up and a hover card choose among their stages outside any list's
/// layout pass (`choose_attached`, `choose_hover`) and commit the plan
/// later. An own root as their content is planned and committed as it is
/// in a list: the plan records the stage for the room's width, and the
/// commit agrees.
#[test]
fn a_popup_and_a_hover_card_plan_and_commit_an_own_root() {
    let renderer = renderer();
    let anchor = Rectangle::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0));
    for (window_width, stage) in [(400.0, 0), (150.0, 1)] {
        let window = Rectangle::with_size(Size::new(window_width, 300.0));
        let content = || {
            vec![Stage::new(
                Level::Preferred,
                boxes(sized(200.0, 20.0), sized(100.0, 40.0)),
            )]
        };
        let attachment = Attachment::below(anchor);
        let popup = content();
        let hover = content();
        let plans = [
            (
                "pop-up",
                &popup,
                choose_attached(&popup, &renderer, window, &attachment).unwrap(),
            ),
            (
                "hover card",
                &hover,
                choose_hover(&hover, &renderer, window, &attachment, &[]).unwrap(),
            ),
        ];
        for (what, stages, plan) in plans {
            let geometry = &plan.stage.geometry;
            assert_eq!(geometry.children.len(), 1, "{what} in {window_width}");
            assert_eq!(
                geometry.children[0].index, stage,
                "{what} in {window_width}"
            );
            let mut element = widget::space().into();
            let mut tree = Tree::empty();
            assert!(
                plan.commit(stages, &renderer, &mut element, &mut tree)
                    .is_ok(),
                "{what} in {window_width}"
            );
        }
    }
}

/// The check an app's test calls on its view's tree (`Child::problems`),
/// through the widgets' own builders: a stage that can never be chosen, a
/// stage hidden while another shows, and a scroller left at its floor, each
/// with its path; and nothing for a page that has none of them.
#[test]
fn problems_are_reported_for_a_view_built_from_the_widgets() {
    let renderer = renderer();
    let room = Size::new(600.0, 400.0);
    // A good page: a list whose stages get narrower, over a scroller that
    // grows in height, in a column that grows.
    let scroller = || {
        scroll_child(
            |_| widget::Space::new().width(80).height(500).into(),
            Size::new(80.0, 40.0),
        )
        .grow_height(1.0)
    };
    let good = column_child(
        vec![boxes(sized(200.0, 20.0), sized(100.0, 40.0)), scroller()],
        GAP,
    )
    .grow_height(1.0);
    assert_eq!(good.problems(Level::Preferred, &renderer, room), []);

    // Its last stage is wider than its first: never chosen.
    let never = column_child(
        vec![
            sized(10.0, 10.0),
            boxes(sized(100.0, 20.0), sized(200.0, 40.0)),
        ],
        GAP,
    );
    assert_eq!(
        never.problems(Level::Preferred, &renderer, room),
        [Problem::NeverChosen {
            list: vec![1],
            stage: 1
        }]
    );

    // Its first stage hides from Mild while its last shows.
    let hiding = own_root(
        vec![OwnStage::given(
            sized(200.0, 20.0).hidden_when(|level| level >= Level::Mild),
        )],
        OwnStage::given(sized(100.0, 40.0)),
    );
    assert_eq!(hiding.problems(Level::Preferred, &renderer, room), []);
    assert_eq!(
        hiding.problems(Level::Mild, &renderer, room),
        [
            Problem::PartlyHidden {
                list: vec![],
                stage: 0
            },
            Problem::NoPlan {
                part: vec![],
                error: AllocationError::InvalidInput
            },
        ]
    );

    // The scroller grows in height in a column that does not, inside the
    // page's column: the inner column is as high as it measures, and the
    // scroller is left at its floor.
    let stuck = column_child(
        vec![column_child(vec![sized(200.0, 20.0), scroller()], GAP)],
        GAP,
    );
    assert_eq!(
        stuck.problems(Level::Preferred, &renderer, room),
        [Problem::AtFloor {
            scroller: vec![0, 1],
            width: false,
            height: true
        }]
    );
}
