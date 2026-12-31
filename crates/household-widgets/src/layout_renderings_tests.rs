// SPDX-License-Identifier: GPL-3.0-only

//! A rendering compared with its plan.
//!
//! A part is rendered from its plan by the placing widget
//! (`Child::render_in`), and the plan says everything of where the
//! rendering is: the box of every part, where every leaf's view stands,
//! what every scroller scrolls and how far. The tests here render a part
//! from a plan, lay the rendering out as a stage is committed, and hold
//! what an application could see of it to the plan (`compare`,
//! `Tally::against_the_plan`):
//!
//! - what an operation is told and in what order: each part's region and
//!   report with its bounds, each leaf's view, each scroller's
//!   scrollable, before and after every scrollable is scrolled;
//! - what the pointer is over and what a click sends, at a grid of points
//!   and at the middle of every leaf;
//! - whether the wheel, turned over each scroller, moves it;
//! - the box of every node that was laid out.
//!
//! To read a rendering by its plan the comparison reads the part and the
//! plan as the rendering does (`Read`): which part publishes each region
//! and report, by their order, which leaf each view is, by the region the
//! leaf publishes, and which parts are a frame's chrome or a decoration.
//!
//! The size of every region, report and leaf's view is the plan's to the
//! last bit, and every corner is, but inside a frame's chrome or a
//! decoration, where the toolkit places and a corner is within the
//! tolerance, and inside chrome or a decoration that has a fault, where
//! nothing is compared. Whatever is not as the plan says is a line of
//! text in `Tally::outside`, and a comparison has passed where that is
//! empty.
//!
//! Every count is held: each test asserts the whole of what it counted,
//! so that a class that comes to hold more than it did (corners within
//! the tolerance, points that are not compared) is seen as surely as a
//! difference.
//!
//! The fixtures (`fixtures`) are the parts the layout's own tests build
//! to show a rendering that is not as its plan says: chrome that pads
//! more or less than its frame declares, a plan that is not its part's, a
//! leaf whose view breaks its word. The faults each records are written
//! out, by its name (`finds`).

use super::random_views::{self, Kind, Made, Met, Random, Words, view};
use super::test_fixtures::shaped;
use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::clipboard;
use cosmic::iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use cosmic::iced::advanced::widget::operation::{Focusable, Scrollable, TextInput};
use cosmic::iced::{Color, Point};
use household_layout::Way;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};

/// One thing an operation is told by a rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    /// A part's region, by its number, with the bounds it is published
    /// with.
    Region(u64, Rectangle),
    /// A part's report, by its source's number, with its bounds.
    Report(u64, Rectangle),
    /// The view of a leaf of a random view, by its number, with its box.
    Leaf(u64, Rectangle),
    /// Something that can be focused, typed in, or that holds text, and
    /// anything else a native view tells an operation: its box.
    Focusable(Rectangle),
    TextInput(Rectangle),
    Text(Rectangle),
    Custom(Rectangle),
    /// A scrollable: its box, what it scrolls, and how far it is scrolled.
    Scrollable(Rectangle, Rectangle, Vector),
}

/// The operation that listens to a rendering, and scrolls every
/// scrollable where it is asked to.
#[derive(Default)]
struct Listens {
    told: Vec<Told>,
    scroll_to: Option<f32>,
}

impl Operation for Listens {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.told
            .push(Told::Scrollable(bounds, content, translation));
        if let Some(to) = self.scroll_to {
            state.scroll_to(AbsoluteOffset {
                x: Some(to),
                y: Some(to),
            });
        }
    }
    fn focusable(&mut self, _: Option<&widget::Id>, bounds: Rectangle, _: &mut dyn Focusable) {
        self.told.push(Told::Focusable(bounds));
    }
    fn text_input(&mut self, _: Option<&widget::Id>, bounds: Rectangle, _: &mut dyn TextInput) {
        self.told.push(Told::TextInput(bounds));
    }
    fn text(&mut self, _: Option<&widget::Id>, bounds: Rectangle, _: &str) {
        self.told.push(Told::Text(bounds));
    }
    fn custom(&mut self, _: Option<&widget::Id>, bounds: Rectangle, state: &mut dyn Any) {
        self.told.push(
            if let Some(region) = state.downcast_ref::<AcceptedRegion>() {
                Told::Region(region.region.id.0, region.bounds)
            } else if let Some(report) = state.downcast_ref::<AcceptedSourceReport>() {
                Told::Report(report.report.source.0, report.bounds)
            } else if let Some(Met(id)) = state.downcast_ref::<Met>() {
                Told::Leaf(*id, bounds)
            } else {
                Told::Custom(bounds)
            },
        );
    }
}

/// How far every scrollable is scrolled before the second listening, both
/// ways.
const SCROLLED: f32 = 37.0;

/// What a rendering of a part came out as.
struct Came {
    faults: Vec<Fault>,
    /// What an operation is told, before anything is scrolled.
    told: Vec<Told>,
    /// The same after every scrollable was scrolled by `SCROLLED`.
    scrolled: Vec<Told>,
    /// At each point the pointer is put at (`points`), in the scrolled
    /// state: what the pointer is over, how many messages a click there
    /// sent, and the leaves of these tests that took the click, by their
    /// numbers (`random_views::clicked`).
    pointer: Vec<(mouse::Interaction, usize, Vec<u64>)>,
    /// The box of every node that was laid out, from the rendering's
    /// corner, before anything was scrolled.
    boxes: Vec<Rectangle>,
    /// How far each scrollable is scrolled, in the order an operation is
    /// told of them: before the wheel is turned, and after each turn of it
    /// back over the middle of a scroller (`wheels`), last of all. One
    /// list more than there are turns.
    wheeled: Vec<Vec<Vector>>,
    /// The name of every widget whose state the toolkit keeps by a name
    /// and not by its place, in the tree's order (`kept_by_name`).
    kept: Vec<String>,
}

/// The names of the widgets in `tree` whose state is kept by a name, in
/// the tree's order: a named part of a view, under the view's key
/// and its own name path (`kept::KeepsState`). Nothing else of the kit's
/// gives a widget a name, and a leaf's view may.
fn kept_by_name(tree: &Tree, found: &mut Vec<String>) {
    use cosmic::iced::core::id::Internal;
    if let Some(Internal::Custom(_, name)) = tree.id.as_ref().map(|id| &id.0) {
        found.push(name.to_string());
    }
    for child in &tree.children {
        kept_by_name(child, found);
    }
}

/// The points the pointer is put at for a rendering of `plan`: a grid of
/// `count` points each way over the plan's box, row by row, and then the
/// middle of every leaf's box, where
/// the plan has it once every scroller is scrolled (`scrolled_by`). A
/// grid alone can miss every leaf that takes a click, and then nothing
/// shows that an event reaches one. A plan with no bound one way is taken
/// as 4,000 long that way.
///
/// The points that the plan has on a scrollbar come last: a press there
/// scrolls, and what a later point is over is then no longer what the
/// plan says of it.
fn points(plan: &GeometryPlan, count: u16, read: &Read) -> Vec<Point> {
    let grid = grid(plan, count).into_iter();
    let middles = read.leaves.iter().filter_map(|leaf| {
        let (_, planned) = node_at(plan, leaf.at.steps())?;
        let moved = leaf
            .inside
            .iter()
            .filter_map(|scroller| read.scrolled_by(plan, *scroller))
            .fold(Vector::ZERO, |sum, by| sum + by);
        let middle = planned.center() - moved;
        (middle.x.is_finite() && middle.y.is_finite()).then_some(middle)
    });
    let (bars, others): (Vec<Point>, Vec<Point>) = grid
        .chain(middles)
        .partition(|point| read.over(plan, &BTreeMap::new(), *point) == Over::Scrollbar);
    others.into_iter().chain(bars).collect()
}

/// The points the wheel is turned at: the middle of every scroller's box,
/// where the plan has it once every scroller is scrolled. A view whose
/// leaves send nothing when they are pressed (a page drawn from a
/// specification has no message to send) still takes this event, so it is
/// what shows there that an event reaches what a placing widget holds.
fn wheels(plan: &GeometryPlan, read: &Read) -> Vec<Point> {
    read.scrollers
        .iter()
        .enumerate()
        .filter_map(|(place, scroller)| {
            let scrolled = read.scrolled(plan, place)?;
            let moved = scroller
                .inside
                .iter()
                .filter_map(|outer| read.scrolled_by(plan, *outer))
                .fold(Vector::ZERO, |sum, by| sum + by);
            let middle = scrolled.bounds.center() - moved;
            (middle.x.is_finite() && middle.y.is_finite()).then_some(middle)
        })
        .collect()
}

/// A grid of `count` points each way over the plan's box, row by row.
fn grid(plan: &GeometryPlan, count: u16) -> Vec<Point> {
    let along =
        |length: f32, step: u16| length.min(4000.0) * f32::from(step) / f32::from(count + 1);
    (1..=count)
        .flat_map(|row| (1..=count).map(move |column| (row, column)))
        .map(|(row, column)| {
            Point::new(along(plan.size.width, column), along(plan.size.height, row))
        })
        .collect()
}

/// The box of every node of a layout, from the corner `from`.
fn boxes_of(node: &layout::Node, from: Vector, found: &mut Vec<Rectangle>) {
    let bounds = node.bounds() + from;
    found.push(bounds);
    for child in node.children() {
        boxes_of(child, Vector::new(bounds.x, bounds.y), found);
    }
}

/// What is tried on a rendering once it is laid out and scrolled.
#[derive(Clone, Copy)]
struct Tried<'t> {
    /// Where the pointer is put and a click made (`points`, or `grid`
    /// alone).
    points: &'t [Point],
    /// Where the wheel is turned afterwards (`wheels`).
    wheels: &'t [Point],
}

/// Render `part` from `plan` and lay it out as a stage is committed (as
/// wide as the plan at most, its height its own). The rendering is one
/// that is shown whatever differs, so that what it publishes can be read
/// beside its faults.
fn came<'a, Message: 'a>(
    part: &Child<'a, Message>,
    level: Level,
    plan: &GeometryPlan,
    key: Option<&str>,
    renderer: &Renderer,
    tried: Tried<'_>,
) -> Came {
    let faults = Faults::showing();
    let view = key.map(|key| OfAView { key, stage: 0 });
    let mut content = part.render_in(level, plan, Point::ORIGIN, plan.size, &faults, view);
    let mut tree = Tree::new(content.as_widget());
    let limits = layout::Limits::with_compression(
        Size::ZERO,
        Size::new(plan.size.width, f32::INFINITY),
        Size::new(true, true),
    );
    let node = content.as_widget_mut().layout(&mut tree, renderer, &limits);
    let mut boxes = Vec::new();
    boxes_of(&node, Vector::ZERO, &mut boxes);
    let mut kept = Vec::new();
    kept_by_name(&tree, &mut kept);
    let listen = |content: &mut Element<'a, Message>,
                  scroll_to: Option<f32>,
                  tree: &mut Tree,
                  renderer: &Renderer| {
        let mut listens = Listens {
            told: Vec::new(),
            scroll_to,
        };
        content
            .as_widget_mut()
            .operate(tree, Layout::new(&node), renderer, &mut listens);
        listens.told
    };
    let told = listen(&mut content, None, &mut tree, renderer);
    listen(&mut content, Some(SCROLLED), &mut tree, renderer);
    let scrolled = listen(&mut content, None, &mut tree, renderer);

    // The window is drawn before anybody points at it. What a part says of
    // its own accord it says here (a list, which group is being read), and
    // what is counted below is what the clicks send.
    let within = Rectangle::with_size(node.size());
    content.as_widget_mut().update(
        &mut tree,
        &Event::Window(cosmic::iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        )),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        renderer,
        &mut clipboard::Null,
        &mut Shell::new(&mut Vec::new()),
        &within,
    );

    // The pointer, over what is laid out and not only over what is drawn.
    let mut pointer = Vec::new();
    random_views::clicked();
    for point in tried.points {
        let cursor = mouse::Cursor::Available(*point);
        let over = content.as_widget().mouse_interaction(
            &tree,
            Layout::new(&node),
            cursor,
            &within,
            renderer,
        );
        let mut messages = Vec::new();
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            let mut shell = Shell::new(&mut messages);
            content.as_widget_mut().update(
                &mut tree,
                &Event::Mouse(event),
                Layout::new(&node),
                cursor,
                renderer,
                &mut clipboard::Null,
                &mut shell,
                &within,
            );
        }
        pointer.push((over, messages.len(), random_views::clicked()));
    }
    // The wheel, turned back towards the start over each scroller, one
    // turn at a time, with what every scrollable says after each.
    let offsets = |told: Vec<Told>| -> Vec<Vector> {
        told.into_iter()
            .filter_map(|told| match told {
                Told::Scrollable(_, _, by) => Some(by),
                _ => None,
            })
            .collect()
    };
    let mut wheeled = vec![offsets(listen(&mut content, None, &mut tree, renderer))];
    for point in tried.wheels {
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        content.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels { x: 13.0, y: 13.0 },
            }),
            Layout::new(&node),
            mouse::Cursor::Available(*point),
            renderer,
            &mut clipboard::Null,
            &mut shell,
            &within,
        );
        wheeled.push(offsets(listen(&mut content, None, &mut tree, renderer)));
    }
    Came {
        faults: faults.all(),
        told,
        scrolled,
        pointer,
        boxes,
        wheeled,
        kept,
    }
}

/// What the comparison of many renderings with their plans found: how
/// much was compared, and how much of it is the plan's to the last bit.
/// `outside` is everything that is not as its plan says, each said in one
/// line of text; a comparison has passed where it is empty.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    /// Plans rendered.
    pub(crate) renderings: usize,
    /// The regions, reports and leaves' views that the rendering told an
    /// operation of before anything was scrolled, each compared with its
    /// part's box in the plan. Then, of their corners: those that are the
    /// plan's to the last bit; those within the tolerance of it, inside a
    /// frame's chrome or a decoration, where the toolkit places; and
    /// those inside chrome or a decoration that has a fault, which are
    /// not compared. Every size is the plan's to the last bit, or it is
    /// in `outside`.
    pub(crate) planned: [usize; 4],
    /// Regions and reports that the rendering told in the order the plan
    /// has them: a part's regions, then its reports, then what the parts
    /// it holds publish.
    pub(crate) in_order: usize,
    /// Scrollers whose scrollable was told as the plan says, in both
    /// listenings: its box the scroller's, what it scrolls as far as the
    /// content reaches, scrolled by nothing before and by what was asked
    /// after, or to its end. And scrollables that are no scroller's, of
    /// which the plan says nothing.
    pub(crate) scrollers: [usize; 2],
    /// The names under which the toolkit keeps a widget's state whatever
    /// its place in the tree, counted in each rendering as it is first
    /// laid out: a named scroller of a view has one. And those of them
    /// that another widget of the same rendering has too, which would
    /// then be given the same state.
    pub(crate) kept: [usize; 2],
    /// What the native widgets of a rendering (a leaf's own view, a
    /// frame's chrome, a decoration) told an operation of themselves, in
    /// both listenings: things that can be focused, things that can be
    /// typed in, texts, and anything else that is not a publication of
    /// the kit's, a leaf of these tests or a scrollable. These are
    /// counted and not compared with the plan, which says nothing of
    /// what is inside a native widget.
    pub(crate) native: [usize; 4],
    /// Points at which what the pointer is over and what takes a click
    /// were compared with what the plan has there. Those over a leaf of
    /// these tests, which answered and took the click; over nothing that
    /// answers; on a scrollbar; and over a leaf whose view is not these
    /// tests' own, which answered as that view answers laid out by itself
    /// (`alone_at`). Then those not compared: after a press on a
    /// scrollbar, which scrolls; and at or inside a part that has a
    /// fault, where something is not as its plan says.
    pub(crate) pointed: [usize; 6],
    /// The messages that the clicks sent, at all the points together.
    pub(crate) sent: usize,
    /// Scrollables that the wheel moved, over all its turns.
    pub(crate) wheeled: usize,
    /// Turns of the wheel, each over the middle of a scroller, compared
    /// with the plan. Those over one scroller that was scrolled, which
    /// moved back, alone; those over one scroller at its start, or over
    /// none, where nothing moved; and those over several scrollers, one
    /// in another, where one of them at the most moved. Then those in a
    /// rendering that has a fault, which are not compared.
    pub(crate) wheel: [usize; 4],
    /// Parts whose plan's box was looked for among the nodes that were
    /// laid out. Those that are a node's box to the last bit; leaves
    /// whose view stands at the box's corner and is a smaller size that
    /// its plan allows; those within the tolerance of a node's box, each
    /// a frame, a decorated part or inside one, where the toolkit lays
    /// out; and those at or inside a part that has a fault, which are
    /// not compared.
    pub(crate) boxes: [usize; 4],
    /// Everything that is not as its plan says.
    pub(crate) outside: Vec<String>,
}

impl Tally {
    /// Add what another comparison found.
    pub(crate) fn add(&mut self, mut other: Self) {
        fn each<const N: usize>(sum: &mut [usize; N], more: [usize; N]) {
            for (sum, more) in sum.iter_mut().zip(more) {
                *sum += more;
            }
        }
        self.renderings += other.renderings;
        each(&mut self.planned, other.planned);
        self.in_order += other.in_order;
        each(&mut self.scrollers, other.scrollers);
        each(&mut self.kept, other.kept);
        each(&mut self.native, other.native);
        each(&mut self.pointed, other.pointed);
        self.sent += other.sent;
        self.wheeled += other.wheeled;
        each(&mut self.wheel, other.wheel);
        each(&mut self.boxes, other.boxes);
        self.outside.append(&mut other.outside);
    }
}

/// Whether two lengths are the same to the last bit.
fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
}

/// Whether two lengths are within the tolerance of each other.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= FIT_EPSILON
}

/// The node of `plan` at `path`, with its box from the plan's corner:
/// each corner the sum of the positions on the way down, outermost first.
fn node_at<'p>(plan: &'p GeometryPlan, path: &[usize]) -> Option<(&'p GeometryPlan, Rectangle)> {
    let mut node = plan;
    let mut corner = Point::ORIGIN;
    for step in path {
        let placed = node.children.iter().find(|placed| placed.index == *step)?;
        corner = Point::new(corner.x + placed.position.x, corner.y + placed.position.y);
        node = &placed.geometry;
    }
    Some((node, Rectangle::new(corner, node.size)))
}

/// One thing a rendering publishes for a part: a region or a report, by
/// its number, and the path of the part.
struct Publication {
    report: bool,
    id: u64,
    at: Path,
}

/// What the comparison reads from a part and its plan, as the rendering
/// reads them: which part each thing that is published belongs to, and
/// which parts a native widget of the rendering goes round. With it a
/// thing told is known by the path of its part, and is held to that
/// part's node of the plan and to no other.
#[derive(Default)]
struct Read {
    /// What is published, in the order an operation is told it: a part's
    /// regions and then its reports, a family's before its form's, a
    /// part's before those of the parts it holds.
    published: Vec<Publication>,
    /// The frames: a frame's chrome is a native widget round its content.
    frames: Vec<Path>,
    /// The parts that have a decorator.
    decorated: Vec<Path>,
    /// Every part that is rendered, a part before the parts it holds. A
    /// family of forms is here as its form, which has its node and its
    /// path.
    parts: Vec<PartRead>,
    /// The scrollers, a scroller before those inside it.
    scrollers: Vec<Scrolls>,
    /// The scrollers by their places in `scrollers`, in the order an
    /// operation is told of their scrollables: the toolkit tells of a
    /// scrollable after what it scrolls.
    told_scrollers: Vec<usize>,
    /// The leaves, in the rendering's order.
    leaves: Vec<LeafRead>,
}

/// A part of the plan that is rendered: where it is, whether it is a leaf,
/// and the scrollers it is inside, outermost first, by their places in
/// `Read::scrollers`.
struct PartRead {
    at: Path,
    leaf: bool,
    inside: Vec<usize>,
}

/// The view of a leaf that is not one of these tests' own (it publishes no
/// region, so nothing says which view is its), built a second time to be
/// laid out by itself: what such a leaf answers the pointer in a
/// rendering is compared with what it answers alone (`alone_at`).
struct Alone<'a, Message> {
    /// The leaf's place in `Read::leaves`.
    leaf: usize,
    view: Element<'a, Message>,
    /// The limits a leaf's view is laid out with from its plan
    /// (`placing::Held::view`): the box's width; the box's height where
    /// the leaf takes a range of heights and was given one, and no bound
    /// on the height otherwise.
    limits: layout::Limits,
    /// Its tree and its node once it is laid out, which is when the
    /// pointer is first over it.
    laid: Option<(Tree, layout::Node)>,
}

/// A scroller of the plan: where it is, which way it scrolls, the room
/// beside it for its bar, and the scrollers it is inside, outermost first, by their places in
/// `Read::scrollers`.
struct Scrolls {
    at: Path,
    way: Way,
    beside: f32,
    inside: Vec<usize>,
}

/// A leaf of the plan: where it is, the number of the first region it
/// publishes (which, for a leaf of these tests, is the number its view
/// answers by), and the scrollers it is inside, outermost first.
struct LeafRead {
    at: Path,
    id: Option<u64>,
    inside: Vec<usize>,
}

impl Read {
    /// What is read from `part` and its `plan`, and with it the views of
    /// the leaves that are not these tests' own, each to be laid out by
    /// itself.
    fn of<'a, Message: 'a>(
        part: &Part<'a, Message>,
        level: Level,
        plan: &GeometryPlan,
    ) -> (Self, Vec<Alone<'a, Message>>) {
        let mut read = Self::default();
        let mut alone = Vec::new();
        read.part(part, level, plan, &Path::root(), &[], 0.0, &mut alone);
        (read, alone)
    }

    #[allow(clippy::too_many_arguments)]
    fn part<'a, Message: 'a>(
        &mut self,
        part: &Part<'a, Message>,
        level: Level,
        plan: &GeometryPlan,
        at: &Path,
        inside: &[usize],
        beside: f32,
        alone: &mut Vec<Alone<'a, Message>>,
    ) {
        if plan.hidden {
            return;
        }
        let note = part.note();
        if !matches!(part.structure(), Structure::Forms(_)) {
            self.parts.push(PartRead {
                at: at.clone(),
                leaf: matches!(part.structure(), Structure::Leaf(_)),
                inside: inside.to_vec(),
            });
        }
        for region in &note.regions {
            self.published.push(Publication {
                report: false,
                id: region.id.0,
                at: at.clone(),
            });
        }
        for report in &plan.source_reports {
            if report.owner == note.preparation {
                self.published.push(Publication {
                    report: true,
                    id: report.source.0,
                    at: at.clone(),
                });
            }
        }
        if note.decorator.is_some() {
            self.decorated.push(at.clone());
        }
        match part.structure() {
            Structure::Leaf(leaf) => {
                let id = note.regions.first().map(|region| region.id.0);
                if id.is_none() {
                    let ranges = matches!(leaf.height(), LeafHeight::Range { .. });
                    let height = if ranges {
                        plan.size.height
                    } else {
                        f32::INFINITY
                    };
                    alone.push(Alone {
                        leaf: self.leaves.len(),
                        view: leaf.content().build(level, &crate::view::Beside::default()),
                        limits: layout::Limits::with_compression(
                            Size::ZERO,
                            Size::new(plan.size.width, height),
                            Size::new(plan.size.width.is_infinite(), !ranges),
                        ),
                        laid: None,
                    });
                }
                self.leaves.push(LeafRead {
                    at: at.clone(),
                    id,
                    inside: inside.to_vec(),
                });
            }
            Structure::Composition(composition) => {
                for placed in &plan.children {
                    if let Some(child) = composition.children().get(placed.index) {
                        self.part(
                            child,
                            level,
                            &placed.geometry,
                            &at.below(placed.index),
                            inside,
                            room_beside(placed, plan, beside),
                            alone,
                        );
                    }
                }
            }
            Structure::OwnRoot(own) => {
                if let Some(placed) = plan.children.first()
                    && let Some(stage) = own.stage(placed.index)
                {
                    self.part(
                        stage.part(),
                        stage.level(level),
                        &placed.geometry,
                        &at.below(placed.index),
                        inside,
                        room_beside(placed, plan, beside),
                        alone,
                    );
                }
            }
            Structure::Frame(frame) => {
                self.frames.push(at.clone());
                if let Some(placed) = plan.children.first() {
                    self.part(
                        frame.content(),
                        level,
                        &placed.geometry,
                        &at.below(placed.index),
                        inside,
                        frame::beside(frame, plan, beside),
                        alone,
                    );
                }
            }
            Structure::Scroller(scroller) => {
                let place = self.scrollers.len();
                self.scrollers.push(Scrolls {
                    at: at.clone(),
                    way: scroller.way(),
                    beside,
                    inside: inside.to_vec(),
                });
                if let Some(placed) = plan.children.first() {
                    let mut within = inside.to_vec();
                    within.push(place);
                    self.part(
                        scroller.content(),
                        level,
                        &placed.geometry,
                        &at.below(placed.index),
                        &within,
                        0.0,
                        alone,
                    );
                }
                self.told_scrollers.push(place);
            }
            // The form has the family's plan and its path.
            Structure::Forms(forms) => {
                self.part(forms.select(level), level, plan, at, inside, beside, alone);
            }
        }
    }

    /// The part each thing of `told` belongs to, where that can be known:
    /// a region and a report by the order they are published in (a
    /// rendering that publishes less than all of them leaves some out and
    /// keeps the order), and the view of a leaf of a random view by the
    /// region of the same number, which is its leaf's. Anything else a
    /// native view tells has no part known here.
    fn paths(&self, told: &[Told]) -> Vec<Option<Path>> {
        let mut next = 0;
        let mut of_region: BTreeMap<u64, Path> = BTreeMap::new();
        told.iter()
            .map(|told| match told {
                Told::Region(id, _) | Told::Report(id, _) => {
                    let report = matches!(told, Told::Report(..));
                    let found = self
                        .published
                        .iter()
                        .enumerate()
                        .skip(next)
                        .find(|(_, published)| published.report == report && published.id == *id);
                    found.map(|(place, published)| {
                        next = place + 1;
                        if !report {
                            of_region.insert(*id, published.at.clone());
                        }
                        published.at.clone()
                    })
                }
                Told::Leaf(id, _) => of_region.get(id).cloned(),
                _ => None,
            })
            .collect()
    }
}

/// What the plan says of a scroller: its scrollable's box, which is its
/// own and the room beside it, from the rendering's corner,
/// how far what it scrolls reaches from that corner, and how far it is
/// scrolled once it was asked to scroll by `SCROLLED` both ways.
struct Scrolled {
    bounds: Rectangle,
    /// As far as the content reaches along the scroller's way, its
    /// position and its size; across the way that or the scroller's own
    /// length, whichever is less.
    reaches: Size,
    /// Along its way by what was asked, or to its end where that is
    /// less, to a whole pixel, which is how the toolkit's scrollable
    /// moves what it scrolls; across it by nothing.
    by: Vector,
}

/// What the plan says the pointer is over at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    /// The view of the leaf of these tests with this number, which gives
    /// the pointer its shape and takes the click.
    Leaf(u64),
    /// The box of a leaf whose view is not one of these tests': what it
    /// answers is its own. The leaf by its place in `Read::leaves`, and
    /// where the point is from the corner of the leaf's box.
    Native(usize, Vector),
    /// The scrollbar of a scroller that has more than it shows: the
    /// toolkit's scrollable keeps the pointer from what it scrolls, and a
    /// press there scrolls.
    Scrollbar,
    /// Nothing that answers.
    Nothing,
}

impl Read {
    /// The plan's account of the scroller at `place` in `scrollers`.
    fn scrolled(&self, plan: &GeometryPlan, place: usize) -> Option<Scrolled> {
        let scroller = self.scrollers.get(place)?;
        let (node, bounds) = node_at(plan, scroller.at.steps())?;
        let placed = node.children.first()?;
        let (across, down) = (
            placed.position.x + placed.geometry.size.width,
            placed.position.y + placed.geometry.size.height,
        );
        let to_its_end =
            |reaches: f32, shows: f32| SCROLLED.min((reaches - shows).max(0.0)).round();
        Some(match scroller.way {
            Way::Down => Scrolled {
                bounds: Rectangle {
                    width: bounds.width + scroller.beside,
                    ..bounds
                },
                reaches: Size::new(across.min(node.size.width), down),
                by: Vector::new(0.0, to_its_end(down, node.size.height)),
            },
            Way::Sideways => Scrolled {
                bounds,
                reaches: Size::new(across, down.min(node.size.height)),
                by: Vector::new(to_its_end(across, node.size.width), 0.0),
            },
        })
    }

    /// How far the plan says the scroller at `place` is scrolled.
    fn scrolled_by(&self, plan: &GeometryPlan, place: usize) -> Option<Vector> {
        self.scrolled(plan, place).map(|scrolled| scrolled.by)
    }

    /// Where `point` is in what the innermost of the scrollers `inside`
    /// scrolls, outermost first: the point moved by how far each is
    /// scrolled. None where the point is outside one of them, and so
    /// reaches nothing inside it.
    fn through(&self, plan: &GeometryPlan, inside: &[usize], point: Point) -> Option<Point> {
        inside.iter().try_fold(point, |point, place| {
            let scrolled = self.scrolled(plan, *place)?;
            scrolled.bounds.contains(point).then(|| point + scrolled.by)
        })
    }

    /// What the plan says the pointer is over at `point`, once every
    /// scroller is scrolled. `views` are the views of these tests' own
    /// leaves, by their numbers, each with the box it was laid out with:
    /// a view answers where it is, and it may be smaller than its leaf's
    /// box where its plan allows that (a leaf that takes a range of
    /// heights and does not fill the one it is given). Whether it is at
    /// the box's corner and of a size its plan allows is compared apart.
    fn over(&self, plan: &GeometryPlan, views: &BTreeMap<u64, Rectangle>, point: Point) -> Over {
        // A scrollable that has more than it shows draws a scrollbar along
        // its far edge (`crate::scroll::bar`).
        const SCROLLBAR: f32 = crate::scroll::SCROLLBAR_WIDTH;
        for (place, scroller) in self.scrollers.iter().enumerate() {
            let (Some(point), Some(scrolled)) = (
                self.through(plan, &scroller.inside, point),
                self.scrolled(plan, place),
            ) else {
                continue;
            };
            let bounds = scrolled.bounds;
            let bar = match scroller.way {
                Way::Down if scrolled.reaches.height > bounds.height => Rectangle {
                    x: bounds.x + bounds.width - SCROLLBAR,
                    width: SCROLLBAR,
                    ..bounds
                },
                Way::Sideways if scrolled.reaches.width > bounds.width => Rectangle {
                    y: bounds.y + bounds.height - SCROLLBAR,
                    height: SCROLLBAR,
                    ..bounds
                },
                Way::Down | Way::Sideways => continue,
            };
            if bounds.contains(point) && bar.contains(point) {
                return Over::Scrollbar;
            }
        }
        for (place, leaf) in self.leaves.iter().enumerate() {
            let (Some(point), Some((_, planned))) = (
                self.through(plan, &leaf.inside, point),
                node_at(plan, leaf.at.steps()),
            ) else {
                continue;
            };
            match leaf.id.and_then(|id| Some((id, views.get(&id)?))) {
                Some((id, view)) if view.contains(point) => return Over::Leaf(id),
                Some(_) => {}
                None if planned.contains(point) => {
                    return Over::Native(place, point - planned.position());
                }
                None => {}
            }
        }
        Over::Nothing
    }
}

/// Whether `inner` is `outer` or a part inside it.
fn at_or_inside(inner: &Path, outer: &Path) -> bool {
    inner.steps().starts_with(outer.steps())
}

impl Tally {
    /// Compare a rendering with its plan: what it told an operation, in
    /// what order, how its scrollers scroll, what the pointer is over and
    /// what takes a click, and the boxes that were laid out.
    ///
    /// A part publishes at its plan's box: the size is the plan's to the
    /// last bit everywhere, and so is the corner wherever the kit places.
    /// Inside a frame's chrome or a decoration the toolkit places, so
    /// there a corner is within the tolerance of the plan's; and where
    /// that chrome or decoration has a fault of its own or of the room it
    /// leaves, where it puts its content is not the plan's place and is
    /// not compared. A leaf's view stands at its box's corner and is a
    /// size its plan allows, but where the leaf itself has a fault.
    fn against_the_plan(
        &mut self,
        whose: &str,
        plan: &GeometryPlan,
        placing: &Came,
        read: &Read,
        tried: Tried<'_>,
        alone: &[Option<(mouse::Interaction, usize)>],
    ) {
        let places = read.paths(&placing.told);
        // The names state is kept under, and how many of them are a name
        // that an earlier widget of this rendering has.
        let names: BTreeSet<&String> = placing.kept.iter().collect();
        self.kept[0] += placing.kept.len();
        self.kept[1] += placing.kept.len() - names.len();
        // What the native widgets say of themselves, in both listenings.
        for told in placing.told.iter().chain(&placing.scrolled) {
            match told {
                Told::Focusable(_) => self.native[0] += 1,
                Told::TextInput(_) => self.native[1] += 1,
                Told::Text(_) => self.native[2] += 1,
                Told::Custom(_) => self.native[3] += 1,
                Told::Region(..) | Told::Report(..) | Told::Leaf(..) | Told::Scrollable(..) => {}
            }
        }
        // The frames and the decorated parts that `at` is inside. A
        // frame's content is a step below the frame. A decorated part's
        // own region is published round its decoration and its form's
        // inside it, at one path, so a decorated part counts as inside
        // its own decoration.
        let natives_round = |at: &Path| -> Vec<&Path> {
            let frames = read
                .frames
                .iter()
                .filter(|frame| at_or_inside(at, frame) && *frame != at);
            let decorated = read
                .decorated
                .iter()
                .filter(|decorated| at_or_inside(at, decorated));
            frames.chain(decorated).collect()
        };
        for (told, at) in placing.told.iter().zip(&places) {
            let (what, bounds, view) = match told {
                Told::Region(id, bounds) => (format!("region {id}"), *bounds, false),
                Told::Report(id, bounds) => (format!("report {id}"), *bounds, false),
                Told::Leaf(id, bounds) => (format!("the view of leaf {id}"), *bounds, true),
                _ => continue,
            };
            self.planned[0] += 1;
            let Some((at, (node, wanted))) = at
                .as_ref()
                .and_then(|at| Some((at, node_at(plan, at.steps())?)))
            else {
                self.outside.push(format!(
                    "{whose}: {what} is told and the plan has no part for it"
                ));
                continue;
            };
            let faults_at = |part: &Path| placing.faults.iter().any(|fault| &fault.at == part);
            // The size.
            let allowed = match (view, node.native_size) {
                (false, _) | (true, None) => ViewSizes {
                    least: wanted.size(),
                    most: wanted.size(),
                },
                (true, Some(sizes)) => sizes,
            };
            let within = |shown: f32, least: f32, most: f32| {
                if view {
                    shown - most <= FIT_EPSILON && least - shown <= FIT_EPSILON
                } else {
                    same(shown, most)
                }
            };
            let fits = within(bounds.width, allowed.least.width, allowed.most.width)
                && within(bounds.height, allowed.least.height, allowed.most.height);
            // A leaf's view of another size than its plan allows is a fault
            // of that leaf, and where the rendering recorded one at it,
            // the size is said already.
            let said = view && faults_at(at);
            if !fits && !said {
                self.outside.push(format!(
                    "{whose}: {what} may be {allowed:?} by its plan and is {:?}",
                    bounds.size()
                ));
            }
            // The corner.
            let round = natives_round(at);
            let its_chrome_differs = round.iter().any(|native| {
                placing.faults.iter().any(|fault| {
                    at_or_inside(&fault.at, native)
                        && fault.at.steps().len() <= native.steps().len() + 1
                })
            });
            if same(bounds.x, wanted.x) && same(bounds.y, wanted.y) {
                self.planned[1] += 1;
            } else if its_chrome_differs {
                self.planned[3] += 1;
            } else if !round.is_empty() && near(bounds.x, wanted.x) && near(bounds.y, wanted.y) {
                self.planned[2] += 1;
            } else {
                self.outside.push(format!(
                    "{whose}: {what} is planned at {:?} and placed at {:?}",
                    wanted.position(),
                    bounds.position()
                ));
            }
        }

        // Where the toolkit lays out and not the kit: a frame, a
        // decorated part, and everything inside either.
        let native = |at: &Path| {
            !natives_round(at).is_empty() || read.frames.iter().any(|frame| frame == at)
        };
        // A part that has a fault, or is inside one that has, or is
        // inside chrome or a decoration that has one or leaves its
        // content another room: something there is not as its plan says,
        // and what the plan says of it is not looked for.
        let differs = |at: &Path| {
            placing.faults.iter().any(|fault| {
                at_or_inside(at, &fault.at)
                    || natives_round(at).iter().any(|native| {
                        at_or_inside(&fault.at, native)
                            && fault.at.steps().len() <= native.steps().len() + 1
                    })
            })
        };

        // What is published, in the plan's order: a part's regions, its
        // reports, and then what the parts it holds publish.
        let wanted: Vec<(bool, u64)> = read
            .published
            .iter()
            .filter(|published| !differs(&published.at))
            .map(|published| (published.report, published.id))
            .collect();
        let told: Vec<(bool, u64)> = placing
            .told
            .iter()
            .zip(&places)
            .filter(|(_, at)| at.as_ref().is_none_or(|at| !differs(at)))
            .filter_map(|(told, _)| match told {
                Told::Region(id, _) => Some((false, *id)),
                Told::Report(id, _) => Some((true, *id)),
                _ => None,
            })
            .collect();
        if told == wanted {
            self.in_order += told.len();
        } else {
            self.outside.push(format!(
                "{whose}: the plan publishes {wanted:?} (a report is true) and {told:?} is told"
            ));
        }

        // The scrollers: each one's scrollable is told with the
        // scroller's box, scrolling a box as far as the content reaches,
        // by nothing before it was asked and by what the plan says after.
        // Which of the scrollables an operation is told of is each
        // scroller's, by its place among them: the wheel is read by it.
        let mut told_at: Vec<Option<usize>> = vec![None; read.scrollers.len()];
        for (listening, after) in [(&placing.told, false), (&placing.scrolled, true)] {
            let mut scrollables = listening
                .iter()
                .filter_map(|told| match told {
                    Told::Scrollable(bounds, content, by) => Some((*bounds, *content, *by)),
                    _ => None,
                })
                .enumerate();
            for place in &read.told_scrollers {
                let (Some(scroller), Some(scrolled)) =
                    (read.scrollers.get(*place), read.scrolled(plan, *place))
                else {
                    continue;
                };
                if differs(&scroller.at) {
                    continue;
                }
                let wanted = scrolled.bounds;
                let is_it = |bounds: &Rectangle| {
                    let (corner, size) = if native(&scroller.at) {
                        (
                            near(bounds.x, wanted.x) && near(bounds.y, wanted.y),
                            near(bounds.width, wanted.width) && near(bounds.height, wanted.height),
                        )
                    } else {
                        (
                            same(bounds.x, wanted.x) && same(bounds.y, wanted.y),
                            same(bounds.width, wanted.width) && same(bounds.height, wanted.height),
                        )
                    };
                    corner && size
                };
                // A scrollable told before it that is not it is a native
                // view's own.
                let mut found = None;
                for (index, told) in scrollables.by_ref() {
                    if is_it(&told.0) {
                        found = Some(told);
                        if let Some(place) = told_at.get_mut(*place) {
                            *place = Some(index);
                        }
                        break;
                    }
                    self.scrollers[1] += 1;
                }
                let Some((bounds, content, by)) = found else {
                    self.outside.push(format!(
                        "{whose}: the scroller at {:?} is planned at {wanted:?} and no \
                         scrollable is told there",
                        scroller.at.steps()
                    ));
                    continue;
                };
                let by_plan = if after { scrolled.by } else { Vector::ZERO };
                if same(content.x, bounds.x)
                    && same(content.y, bounds.y)
                    && same(content.width, scrolled.reaches.width)
                    && same(content.height, scrolled.reaches.height)
                    && same(by.x, by_plan.x)
                    && same(by.y, by_plan.y)
                {
                    self.scrollers[0] += 1;
                } else {
                    self.outside.push(format!(
                        "{whose}: the scroller at {:?} scrolls {:?} by {by_plan:?} by its plan, \
                         and its scrollable at {bounds:?} scrolls {content:?} by {by:?}",
                        scroller.at.steps(),
                        scrolled.reaches
                    ));
                }
            }
            self.scrollers[1] += scrollables.count();
        }

        // The pointer and the click, in the scrolled state: the leaf
        // whose view holds the point, where the plan has it, is the one
        // that answers.
        self.sent += placing
            .pointer
            .iter()
            .map(|(_, sent, _)| sent)
            .sum::<usize>();
        // Where something is not as its plan says, the plan is not asked
        // what the pointer is over: in the plan's box of each part that
        // has a fault, or is at or inside chrome or a decoration that has
        // one (`differs`), and in the box of each thing told at such a
        // part, which may reach out of the plan's box (a view wider than
        // it said). Each with the scrollers it is inside, and taken one
        // pixel wider. Everywhere else in the same rendering the plan is
        // asked.
        let mut faulty: Vec<(&[usize], Rectangle)> = Vec::new();
        for part in &read.parts {
            if differs(&part.at)
                && let Some((_, planned)) = node_at(plan, part.at.steps())
            {
                faulty.push((&part.inside, planned));
            }
        }
        for (told, at) in placing.told.iter().zip(&places) {
            let (Told::Region(_, bounds) | Told::Report(_, bounds) | Told::Leaf(_, bounds)) = told
            else {
                continue;
            };
            let part = at
                .as_ref()
                .filter(|at| differs(at))
                .and_then(|at| read.parts.iter().find(|part| &part.at == at));
            if let Some(part) = part {
                faulty.push((&part.inside, *bounds));
            }
        }
        let in_a_fault = |point: Point| {
            faulty.iter().any(|(inside, area)| {
                read.through(plan, inside, point).is_some_and(|point| {
                    point.x >= area.x - 1.0
                        && point.y >= area.y - 1.0
                        && point.x <= area.x + area.width + 1.0
                        && point.y <= area.y + area.height + 1.0
                })
            })
        };
        let views = views_of(&placing.told);
        let mut scrolled_by_hand = false;
        for (index, (point, came)) in tried.points.iter().zip(&placing.pointer).enumerate() {
            if scrolled_by_hand {
                self.pointed[4] += 1;
                continue;
            }
            let over = read.over(plan, &views, *point);
            // A press on a scrollbar scrolls, wherever it is.
            scrolled_by_hand = over == Over::Scrollbar;
            if in_a_fault(*point) {
                self.pointed[5] += 1;
                continue;
            }
            let (kind, wanted) = match over {
                Over::Leaf(id) => (0, (random_views::shape_of(id), 1, vec![id])),
                Over::Nothing => (1, (mouse::Interaction::default(), 0, Vec::new())),
                Over::Scrollbar => (2, (mouse::Interaction::default(), 0, Vec::new())),
                // A leaf whose view is not these tests' own answers as it
                // answers by itself, at the same place in its box.
                Over::Native(..) => match alone.get(index).copied().flatten() {
                    Some((shape, sent)) => (3, (shape, sent, Vec::new())),
                    None => {
                        self.outside.push(format!(
                            "{whose}: at {point:?} the plan has {over:?}, and no view of that \
                             leaf was laid out by itself"
                        ));
                        continue;
                    }
                },
            };
            if *came == wanted {
                self.pointed[kind] += 1;
            } else {
                self.outside.push(format!(
                    "{whose}: at {point:?} the plan has {over:?}, which answers {wanted:?}, \
                     and the pointer and the click give {came:?}"
                ));
            }
        }

        // The wheel, one turn at a time: the scroller the plan has under
        // the point is the one that moves. Where the plan has one scroller
        // under the point, that one moves back where it is scrolled, and
        // nothing moves where it is at its start; with no scroller under
        // the point nothing moves. Under a point inside several scrollers,
        // one in another, which of them takes the turn is the toolkit's
        // rule (the innermost that can move, or the one that moved last):
        // there one of them at the most moves, and nothing else. How far
        // each is scrolled before a turn is what it said before it, so a
        // scroller moved by an earlier turn is where it was left.
        let read_at = |turn: usize, place: usize| -> Option<Vector> {
            let told = told_at.get(place).copied().flatten()?;
            placing.wheeled.get(turn)?.get(told).copied()
        };
        for (turn, point) in tried.wheels.iter().enumerate() {
            if !placing.faults.is_empty() {
                self.wheel[3] += 1;
                continue;
            }
            let through = |inside: &[usize]| {
                inside.iter().try_fold(*point, |point, place| {
                    let scrolled = read.scrolled(plan, *place)?;
                    if !scrolled.bounds.contains(point) {
                        return None;
                    }
                    Some(point + read_at(turn, *place)?)
                })
            };
            let places = 0..read.scrollers.len();
            let under: Vec<usize> = places
                .clone()
                .filter(|place| {
                    read.scrollers
                        .get(*place)
                        .and_then(|scroller| through(&scroller.inside))
                        .zip(read.scrolled(plan, *place))
                        .is_some_and(|(point, scrolled)| scrolled.bounds.contains(point))
                })
                .collect();
            let moved: Vec<usize> = places
                .filter(|place| read_at(turn, *place) != read_at(turn + 1, *place))
                .collect();
            let scrolled = |place: usize| {
                read.scrollers
                    .get(place)
                    .zip(read_at(turn, place))
                    .is_some_and(|(scroller, by)| match scroller.way {
                        Way::Down => by.y > 0.0,
                        Way::Sideways => by.x > 0.0,
                    })
            };
            let (kind, as_planned) = match under.as_slice() {
                [one] if scrolled(*one) => (0, moved == [*one]),
                [] | [_] => (1, moved.is_empty()),
                _ => (
                    2,
                    moved.len() <= 1 && moved.iter().all(|place| under.contains(place)),
                ),
            };
            if as_planned {
                self.wheel[kind] += 1;
            } else {
                self.outside.push(format!(
                    "{whose}: the wheel turned at {point:?}, where the plan has the scrollers \
                     {under:?} under it, moved the scrollers {moved:?}"
                ));
            }
        }

        // Every part's box is the box of something that was laid out; a
        // scroller's with the room beside it that its scrollable reaches over.
        for PartRead { at, leaf, .. } in &read.parts {
            if differs(at) {
                self.boxes[3] += 1;
                continue;
            }
            let Some((node, wanted)) = node_at(plan, at.steps()) else {
                self.outside.push(format!(
                    "{whose}: the plan has no node for the part at {:?}",
                    at.steps()
                ));
                continue;
            };
            let scroller = read
                .scrollers
                .iter()
                .position(|scroller| &scroller.at == at);
            let wanted = scroller
                .and_then(|place| read.scrolled(plan, place))
                .map_or(wanted, |scrolled| scrolled.bounds);
            let exact = |laid: &Rectangle| {
                same(laid.x, wanted.x)
                    && same(laid.y, wanted.y)
                    && same(laid.width, wanted.width)
                    && same(laid.height, wanted.height)
            };
            // A leaf's view stands at its box's corner, within the tolerance
            // inside what the toolkit lays out, and may be a smaller size that
            // its plan allows.
            let corner =
                |laid: f32, wanted: f32| same(laid, wanted) || (native(at) && near(laid, wanted));
            let allowed = |laid: &Rectangle| {
                let within = |shown: f32, least: f32, most: f32| {
                    shown - most <= FIT_EPSILON && least - shown <= FIT_EPSILON
                };
                node.native_size.is_some_and(|sizes| {
                    *leaf
                        && corner(laid.x, wanted.x)
                        && corner(laid.y, wanted.y)
                        && within(laid.width, sizes.least.width, sizes.most.width)
                        && within(laid.height, sizes.least.height, sizes.most.height)
                })
            };
            let close = |laid: &Rectangle| {
                native(at)
                    && near(laid.x, wanted.x)
                    && near(laid.y, wanted.y)
                    && near(laid.width, wanted.width)
                    && near(laid.height, wanted.height)
            };
            if placing.boxes.iter().any(exact) {
                self.boxes[0] += 1;
            } else if placing.boxes.iter().any(allowed) {
                self.boxes[1] += 1;
            } else if placing.boxes.iter().any(close) {
                self.boxes[2] += 1;
            } else {
                self.outside.push(format!(
                    "{whose}: the part at {:?} is planned at {wanted:?} and nothing is \
                     laid out there",
                    at.steps()
                ));
            }
        }
    }
}

/// What the parts of `part` are kept under in a view known by `view`, in the order of the
/// words. The rendering carries the keys down; here each is read from the part's path and
/// its names (`Child::known_at`, `Child::names_at`), so the two share no code.
fn keys_by_path<'a, Message: 'a>(
    part: &Child<'a, Message>,
    level: Level,
    plan: &GeometryPlan,
    view: &str,
) -> Vec<String> {
    let names = |path: &[usize]| part.names_at(level, path).part;
    let mut keys = Vec::new();
    let mut under = vec![(Vec::new(), plan)];
    while let Some((path, plan)) = under.pop() {
        // Nothing is held of what has no room
        if plan.hidden {
            continue;
        }
        under.extend(plan.children.iter().map(|placed| {
            let path = [path.as_slice(), &[placed.index]].concat();
            (path, &placed.geometry)
        }));
        let Some(made) = part.part.part_at(level, &path) else {
            continue;
        };
        let note = made.note();
        keys.extend(note.list.as_ref().map(|list| list.kept_under()));
        let Some(known) = part.known_at(level, &path) else {
            continue;
        };
        let item = (0..=known.len()).rev().find_map(|steps| {
            let over = &known[..steps];
            match &part.part.part_at(level, over)?.note().in_list {
                Some(InList::Item(item, _)) => Some((item, names(over))),
                _ => None,
            }
        });
        let key = match item {
            Some((item, over)) => {
                let below = names(known);
                format!("{}{}", item.kept_under(), &below[over.len()..])
            }
            None => format!("{view}/{}", names(known)),
        };
        if !shows_one_part(made.structure()) {
            keys.push(key);
        } else if note.name.is_some() {
            keys.push(format!("{key}:round"));
        }
    }
    keys.sort();
    keys
}

/// Render `part` from `plan`, hold the rendering to the plan, and add
/// what was compared to `tally`. `grid` is how many points each way the
/// pointer is put at over the plan's box, besides the middle of every
/// leaf. The part is rendered with a key, as a view's root renders its
/// stage, so that a named scroller keeps its state by its name. Returns
/// what the rendering published before anything was scrolled and its
/// faults, for a caller that has more to hold them to.
fn compare<'a, Message: 'a>(
    whose: &str,
    part: &Child<'a, Message>,
    level: Level,
    plan: &GeometryPlan,
    renderer: &Renderer,
    grid: u16,
    tally: &mut Tally,
) -> Placed {
    let (read, mut alone) = Read::of(&part.part, level, plan);
    let points = points(plan, grid, &read);
    let wheels = wheels(plan, &read);
    let tried = Tried {
        points: &points,
        wheels: &wheels,
    };
    let placing = came(part, level, plan, Some("view"), renderer, tried);
    let alone = alone_at(
        &mut alone,
        plan,
        &read,
        &views_of(&placing.told),
        &points,
        renderer,
    );
    if placing.faults.is_empty() {
        let mut kept = placing.kept.clone();
        kept.sort();
        assert_eq!(kept, keys_by_path(part, level, plan, "view"), "{whose}");
    }
    tally.renderings += 1;
    tally.against_the_plan(whose, plan, &placing, &read, tried, &alone);
    // How many scrollables the wheel moved, over all its turns.
    if let (Some(first), Some(last)) = (placing.wheeled.first(), placing.wheeled.last()) {
        tally.wheeled += first
            .iter()
            .zip(last)
            .filter(|(before, after)| before != after)
            .count();
    }
    Placed {
        told: placing.told,
        faults: placing.faults,
    }
}

/// The views of these tests' own leaves that an operation was told of, by
/// their numbers, each with its box.
fn views_of(told: &[Told]) -> BTreeMap<u64, Rectangle> {
    told.iter()
        .filter_map(|told| match told {
            Told::Leaf(id, bounds) => Some((*id, *bounds)),
            _ => None,
        })
        .collect()
}

/// What a leaf that is not one of these tests' own answers by itself, at
/// each of `points` that the plan has over such a leaf: the shape it gives
/// the pointer there and how many messages a click there sends. None at a
/// point over anything else.
///
/// The leaf's view is laid out alone, with the limits its plan gives it,
/// and asked at the place the point has in the leaf's box. It is laid out
/// once and keeps its state from one point to the next, as the leaf in
/// the rendering does, though it is given only the clicks that are over
/// it. Nothing is asked after a press on a scrollbar, which scrolls: the
/// rendering is not compared after one either.
fn alone_at<'a, Message: 'a>(
    alone: &mut [Alone<'a, Message>],
    plan: &GeometryPlan,
    read: &Read,
    views: &BTreeMap<u64, Rectangle>,
    points: &[Point],
    renderer: &Renderer,
) -> Vec<Option<(mouse::Interaction, usize)>> {
    let mut answers = Vec::with_capacity(points.len());
    for point in points {
        let over = read.over(plan, views, *point);
        let Over::Native(leaf, at) = over else {
            answers.push(None);
            if over == Over::Scrollbar {
                break;
            }
            continue;
        };
        let Some(Alone {
            view, limits, laid, ..
        }) = alone.iter_mut().find(|alone| alone.leaf == leaf)
        else {
            answers.push(None);
            continue;
        };
        let (tree, node) = laid.get_or_insert_with(|| {
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(&mut tree, renderer, limits);
            (tree, node)
        });
        let cursor = mouse::Cursor::Available(Point::ORIGIN + at);
        let within = Rectangle::with_size(node.size());
        let shape =
            view.as_widget()
                .mouse_interaction(tree, Layout::new(node), cursor, &within, renderer);
        let mut messages = Vec::new();
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            let mut shell = Shell::new(&mut messages);
            view.as_widget_mut().update(
                tree,
                &Event::Mouse(event),
                Layout::new(node),
                cursor,
                renderer,
                &mut clipboard::Null,
                &mut shell,
                &within,
            );
        }
        answers.push(Some((shape, messages.len())));
    }
    answers
}

/// What the rendering of a part came out as, for a caller of `compare`
/// that has more to hold it to: what it told an operation before anything
/// was scrolled, and its faults.
struct Placed {
    told: Vec<Told>,
    faults: Vec<Fault>,
}

/// Hold the rendering of the stage a view showed to its plan, and say
/// what is not as the plan says. A view that
/// showed nothing is not compared. This is for the view layer's tests,
/// which have a view and not a part of the layout.
pub(crate) fn compare_shown<'a, Message: 'a>(
    whose: &str,
    shown: &shown::Shown<'a, Message>,
    grid: u16,
    tally: &mut Tally,
) {
    let Some(laid) = &shown.laid_out else {
        return;
    };
    compare(
        whose,
        &laid.part,
        laid.level,
        &laid.geometry,
        &renderer(),
        grid,
        tally,
    );
}

/// The rooms a view is planned in at one level, from what it measures
/// there: the size it prefers; its least width with all the height there
/// is; a width between the two; more than it prefers both ways, so that
/// what grows does; all the width there is; and a room of any size near
/// what it prefers, often too short or too narrow.
fn rooms(measured: MeasuredSize, random: &mut Random) -> [Size; 6] {
    let (preferred, minimum) = (measured.preferred, measured.minimum);
    let between = minimum.width + (preferred.width - minimum.width) * random.length(0.0, 1.0);
    [
        preferred,
        Size::new(minimum.width, f32::INFINITY),
        Size::new(between, 4000.0),
        Size::new(
            preferred.width + random.length(0.0, 300.0),
            preferred.height + random.length(0.0, 300.0),
        ),
        Size::new(f32::INFINITY, preferred.height + random.length(0.0, 100.0)),
        Size::new(
            preferred.width * random.length(0.5, 1.5),
            preferred.height * random.length(0.3, 1.5),
        ),
    ]
}

/// How the placing widget's rendering of the random views stands to
/// their plans.
#[derive(Debug, Default)]
struct Planned {
    /// Parts whose published bounds were compared with the plan's box,
    /// and leaves whose views were.
    parts: usize,
    leaves: usize,
    /// Corners that are the plan's to the last bit; and those within the
    /// tolerance of it, each inside a frame's chrome.
    corners: [usize; 2],
    /// Anything else.
    outside: Vec<String>,
}

/// Compare what the placing widget's rendering of a random view told an
/// operation with the plan: each part's bounds are the plan's box, each
/// leaf's view is at its box's corner and a size its plan allows. A
/// corner is the plan's to the last bit, but inside a frame's chrome,
/// where the toolkit places and not the kit: there it is within the
/// tolerance.
fn against_the_plan(
    whose: &str,
    made: &Made,
    level: Level,
    plan: &GeometryPlan,
    told: &[Told],
    found: &mut Planned,
) {
    let planned = made.planned(level, plan);
    let holders: BTreeMap<u64, Option<u64>> = planned
        .parts
        .iter()
        .map(|part| (part.made.id, part.holder))
        .collect();
    let frames: BTreeSet<u64> = planned
        .parts
        .iter()
        .filter(|part| matches!(part.made.kind, Kind::Frame { .. }))
        .map(|part| part.made.id)
        .collect();
    // Whether the part is inside a frame's chrome.
    let in_chrome = |id: u64| {
        let mut at = holders.get(&id).copied().flatten();
        while let Some(holder) = at {
            if frames.contains(&holder) {
                return true;
            }
            at = holders.get(&holder).copied().flatten();
        }
        false
    };
    let corner = |found: &mut Planned, what: String, id: u64, shown: Point, wanted: Point| {
        if same(shown.x, wanted.x) && same(shown.y, wanted.y) {
            found.corners[0] += 1;
        } else if near(shown.x, wanted.x) && near(shown.y, wanted.y) && in_chrome(id) {
            found.corners[1] += 1;
        } else {
            found.outside.push(format!(
                "{whose}: {what} is planned at {wanted:?} and placed at {shown:?}"
            ));
        }
    };
    let mut regions: BTreeMap<u64, Rectangle> = BTreeMap::new();
    let mut views: BTreeMap<u64, Rectangle> = BTreeMap::new();
    for told in told {
        let twice = match told {
            Told::Region(id, bounds) => regions.insert(*id, *bounds).is_some(),
            Told::Leaf(id, bounds) => views.insert(*id, *bounds).is_some(),
            _ => false,
        };
        if twice {
            found
                .outside
                .push(format!("{whose}: {told:?} is told twice"));
        }
    }
    for part in &planned.parts {
        let (id, wanted) = (part.made.id, part.bounds);
        let what = format!("{} {id}", part.made.kind.name());
        found.parts += 1;
        let Some(shown) = regions.remove(&id) else {
            found
                .outside
                .push(format!("{whose}: {what} is not published"));
            continue;
        };
        corner(found, what.clone(), id, shown.position(), wanted.position());
        if !same(shown.width, wanted.width) || !same(shown.height, wanted.height) {
            found.outside.push(format!(
                "{whose}: {what} is planned {:?} and published {:?}",
                wanted.size(),
                shown.size()
            ));
        }
    }
    for (id, wanted, sizes) in &planned.leaves {
        found.leaves += 1;
        let Some(shown) = views.remove(id) else {
            found
                .outside
                .push(format!("{whose}: the view of leaf {id} is not laid out"));
            continue;
        };
        corner(
            found,
            format!("the view of leaf {id}"),
            *id,
            shown.position(),
            *wanted,
        );
        let within = |shown: f32, least: f32, most: f32| {
            shown - most <= FIT_EPSILON && least - shown <= FIT_EPSILON
        };
        if !within(shown.width, sizes.least.width, sizes.most.width)
            || !within(shown.height, sizes.least.height, sizes.most.height)
        {
            found.outside.push(format!(
                "{whose}: the view of leaf {id} may be {sizes:?} and is {:?}",
                shown.size()
            ));
        }
    }
    for id in regions.keys().chain(views.keys()) {
        found.outside.push(format!(
            "{whose}: {id} is told and the plan does not show it"
        ));
    }
}

/// The lines of `outside`, the first few, for a failure's message.
fn first(outside: &[String]) -> String {
    let more = outside.len().saturating_sub(12);
    let mut said = outside
        .iter()
        .take(12)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    if more > 0 {
        said.push_str(&format!("\nand {more} more"));
    }
    said
}

// The random views of `random_views`, each at every level in six rooms.
// The leaves keep their word, so no rendering records a fault.
//
// The rendering is held to the plan twice, by two readings of the plan
// that share no code: by what the part and its plan say as the rendering
// reads them (`Tally::against_the_plan`), and by what the random view
// says of itself (`against_the_plan`, `Made::planned`).
#[test]
fn a_random_view_is_told_pointed_at_and_scrolled_as_its_plan_says() {
    let renderer = renderer();
    let mut tally = Tally::default();
    let mut found = Planned::default();
    let mut views = 0;
    for seed in 0..5000 {
        let made = view(seed);
        let part = made.child();
        // The rooms' own numbers, apart from the view's: those of
        // `placed_tests`.
        let mut random = Random::new(!seed);
        views += 1;
        for level in Level::ALL {
            let measured = part.query(level, &renderer);
            for room in rooms(measured, &mut random) {
                let Ok(plan) = part.query_at(level, &renderer, room) else {
                    continue;
                };
                let whose = format!(
                    "view {seed} at {level:?} in {} by {}",
                    room.width, room.height
                );
                let told = compare(&whose, &part, level, &plan, &renderer, 2, &mut tally);
                against_the_plan(&whose, &made, level, &plan, &told.told, &mut found);
                if !told.faults.is_empty() {
                    found
                        .outside
                        .push(format!("{whose}: faults {:?}", told.faults));
                }
            }
        }
    }
    println!("PLAN {views} views: {tally:?}");
    println!("PLAN by the view's own account: {found:?}");
    assert!(tally.outside.is_empty(), "{}", first(&tally.outside));
    assert!(found.outside.is_empty(), "{}", first(&found.outside));
    // Every count is held, so that a class that comes to hold more is
    // seen. What was compared is what `placed_tests` compares with the
    // plan.
    assert_eq!((views, tally.renderings), (5000, 104_575));
    assert_eq!((found.parts, found.leaves), (658_159, 383_225));
    assert_eq!(found.corners, [1_040_978, 406]);
    // Every size is the plan's, and every corner is, but 406 inside a
    // frame's chrome that are within the tolerance. No chrome of a random
    // view has a fault.
    assert_eq!(tally.planned, [1_041_384, 1_040_978, 406, 0]);
    // What is published is told in the plan's order, and every scroller's
    // scrollable is told as its plan says, before and after it is
    // scrolled; a random view has no scrollable that is not a scroller's.
    assert_eq!(tally.in_order, 658_159);
    assert_eq!(tally.scrollers, [39_036, 0]);
    // Of the 19,518 scrollers, 10,519 are named. They keep their reading
    // position under a name, and what each shows is kept under it too. No two
    // widgets of a rendering have one name. (A named scroller that is a form of
    // a family with no name is known by none: a view cannot say one.)
    assert_eq!(tally.kept, [20_226, 0]);
    // A random view's leaves are these tests' own, and its chrome and
    // decorations are containers: none says anything else of itself. Each
    // scroller asks, in each of the two listenings, whether the focus is
    // lent to a menu: it brings into view what takes it.
    assert_eq!(tally.native, [0, 0, 0, 2 * 19_518]);
    // The pointer, at a grid of four points and at the middle of every
    // leaf: at 569,845 points the leaf whose view the plan has there
    // answered and took the click, each sending its one message; at
    // 231,349 nothing answered; 172 are on a scrollbar, and 159 more came
    // after a press on one. No leaf is another's than these tests', and
    // no rendering has a fault.
    assert_eq!(
        (tally.pointed, tally.sent),
        ([569_845, 231_349, 172, 0, 159, 0], 569_845)
    );
    // The wheel, turned over the middle of each of the 19,518 scrollers:
    // 2,515 turns were over one scroller that was scrolled, and it moved
    // back, alone; at 15,781 the one scroller under the point was at its
    // start and nothing moved; and 1,222 were over a scroller inside
    // another, where one of the two at the most moved. In all 2,652
    // scrollables moved.
    assert_eq!(
        (tally.wheel, tally.wheeled),
        ([2515, 15_781, 1222, 0], 2652)
    );
    // Every part's box is the box of a node that was laid out: 606,168
    // to the last bit; 32,583 leaves whose view is smaller than the box,
    // as their plan allows; and 163 within the tolerance, each a frame, a
    // decorated part or inside one.
    assert_eq!(tally.boxes, [606_168, 32_583, 163, 0]);
}

/// The region a fixture's part publishes, by its number.
fn region(id: u64) -> Region {
    Region {
        id: RegionId(id),
        role: RegionRole::Section,
        revision: 1,
        section: None,
        column: None,
        order: None,
        viewport: None,
        clips: Vec::new(),
    }
}

/// A leaf `width` by `height` whose view keeps its word, reports its box
/// when it is operated on, fills it with a colour, and publishes the
/// region `id` (`random_views`).
fn leaf(id: u64, width: f32, height: f32) -> Child<'static, ()> {
    Made {
        id,
        kind: Kind::Sized { width, height },
        words: Words::default(),
    }
    .child()
}

/// A leaf 40 by 20.
fn ok(id: u64) -> Child<'static, ()> {
    leaf(id, 40.0, 20.0)
}

/// Chrome that adds `padding` all round its content, and draws its box.
fn chrome(padding: f32) -> impl Fn(Element<'static, ()>) -> Element<'static, ()> {
    move |content| {
        cosmic::iced::widget::container(content)
            .padding(padding)
            .style(|_| cosmic::iced::widget::container::Style {
                background: Some(Color::from_rgb(0.8, 0.85, 0.9).into()),
                ..Default::default()
            })
            .into()
    }
}

/// A row of `count` leaves, each 23.7 by 10, with 3.3 between them: long
/// enough that the toolkit's own row, which adds the lengths in another
/// order than the plan, would come out narrower than its plan
/// (`placed_tests`).
fn long_row(count: u64) -> Child<'static, ()> {
    row_child((1..=count).map(|id| leaf(id, 23.7, 10.0)).collect(), 3.3).report_region(region(0))
}

/// What is done to a fixture's plan by hand before it is rendered.
type Alter = Box<dyn Fn(&mut GeometryPlan)>;

/// One fixture of the list below: a part, the room it is planned in at
/// `Preferred`, and what is done to its plan by hand.
struct Fixture {
    name: &'static str,
    part: Child<'static, ()>,
    room: Size,
    alter: Option<Alter>,
}

impl Fixture {
    fn new(name: &'static str, part: Child<'static, ()>, room: Size) -> Self {
        Self {
            name,
            part,
            room,
            alter: None,
        }
    }
    fn altered(mut self, alter: impl Fn(&mut GeometryPlan) + 'static) -> Self {
        self.alter = Some(Box::new(alter));
        self
    }
}

/// A fault at the part `at` steps down from a fixture's root.
fn found(at: &[usize], differs: Differs) -> Fault {
    Fault {
        at: at.iter().fold(Path::root(), |path, step| path.below(*step)),
        differs,
    }
}

/// The faults the placing widget's rendering of a fixture records, by the
/// fixture's name, each written out: where, and how it differs. A fixture
/// that is not named here records none. This is what holds a fixture when
/// there is no other rendering to compare it with.
fn finds(fixture: &str) -> Vec<Fault> {
    match fixture {
        "a leaf whose decoration pads it, in a column" => vec![
            found(
                &[1],
                Differs::InRoom {
                    planned: Size::new(40.0, 20.0),
                    least: Size::new(0.0, 0.0),
                    most: Size::new(32.0, f32::INFINITY),
                },
            ),
            found(
                &[1],
                Differs::InSize {
                    least: Size::new(40.0, 20.0),
                    most: Size::new(40.0, 20.0),
                    shown: Size::new(40.0, 28.0),
                },
            ),
        ],
        "a row whose decoration pads it, in a row" => vec![
            found(
                &[0],
                Differs::InRoom {
                    planned: Size::new(40.0, 20.0),
                    least: Size::new(0.0, 0.0),
                    most: Size::new(32.0, f32::INFINITY),
                },
            ),
            found(
                &[0],
                Differs::InSize {
                    least: Size::new(40.0, 20.0),
                    most: Size::new(40.0, 20.0),
                    shown: Size::new(40.0, 28.0),
                },
            ),
        ],
        "a row whose decoration pads it across only" => vec![found(
            &[0],
            Differs::InRoom {
                planned: Size::new(40.0, 20.0),
                least: Size::new(0.0, 0.0),
                most: Size::new(32.0, f32::INFINITY),
            },
        )],
        "a row of three whose decoration pads it" => vec![
            found(
                &[1],
                Differs::InRoom {
                    planned: Size::new(128.0, 20.0),
                    least: Size::new(0.0, 0.0),
                    most: Size::new(116.0, f32::INFINITY),
                },
            ),
            found(
                &[1],
                Differs::InSize {
                    least: Size::new(128.0, 20.0),
                    most: Size::new(128.0, 20.0),
                    shown: Size::new(128.0, 32.0),
                },
            ),
        ],
        "a padded leaf deep in a column, a frame, an own root, a scroller and forms" => vec![
            found(
                &[1, 0, 1, 0, 1],
                Differs::InRoom {
                    planned: Size::new(40.0, 20.0),
                    least: Size::new(0.0, 0.0),
                    most: Size::new(32.0, f32::INFINITY),
                },
            ),
            found(
                &[1, 0, 1, 0, 1],
                Differs::InSize {
                    least: Size::new(40.0, 20.0),
                    most: Size::new(40.0, 20.0),
                    shown: Size::new(40.0, 28.0),
                },
            ),
        ],
        "a frame whose chrome pads more than it declares" => vec![
            found(
                &[1, 0],
                Differs::InRoom {
                    planned: Size::new(40.0, 20.0),
                    least: Size::new(0.0, 0.0),
                    most: Size::new(32.0, f32::INFINITY),
                },
            ),
            found(
                &[1],
                Differs::InSize {
                    least: Size::new(48.0, 28.0),
                    most: Size::new(48.0, 28.0),
                    shown: Size::new(48.0, 36.0),
                },
            ),
        ],
        "a frame whose chrome pads less than it declares" => vec![found(
            &[1],
            Differs::InSize {
                least: Size::new(48.0, 28.0),
                most: Size::new(48.0, 28.0),
                shown: Size::new(44.0, 24.0),
            },
        )],
        "a frame round a frame whose chrome pads less than it declares" => vec![found(
            &[0],
            Differs::InSize {
                least: Size::new(48.0, 28.0),
                most: Size::new(48.0, 28.0),
                shown: Size::new(44.0, 24.0),
            },
        )],
        "a frame whose chrome is a button of fixed lengths that pads less than it declares" => {
            vec![found(
                &[1, 0],
                Differs::InRoom {
                    planned: Size::new(100.0, 20.0),
                    least: Size::new(110.0, 30.0),
                    most: Size::new(110.0, 30.0),
                },
            )]
        }
        "a frame whose chrome leaves less than its padding round a centred content" => vec![found(
            &[],
            Differs::InPadding {
                inside: Size::new(292.0, 20.0),
                least: Size::new(0.0, 0.0),
                most: Size::new(284.0, f32::INFINITY),
            },
        )],
        "a frame given a plan without its placement" => vec![found(&[1], Differs::InShape)],
        "a frame whose content's plan is not the content's" => vec![found(&[0], Differs::InShape)],
        "a scroller given a plan without its placement" => vec![found(&[1], Differs::InShape)],
        "an own root given a plan without its placement" => vec![found(&[1], Differs::InShape)],
        "an own root given a plan of a stage it does not have" => {
            vec![found(&[1], Differs::InShape)]
        }
        "a leaf given a plan without the sizes its view may take" => {
            vec![found(&[1], Differs::InShape)]
        }
        "a family whose plan is not its form's" => vec![found(&[1], Differs::InShape)],
        "a row given the plan of a longer row" => {
            vec![found(&[1], Differs::InShape), found(&[2], Differs::InShape)]
        }
        "a column given the plan of a longer column" => {
            vec![found(&[1], Differs::InShape), found(&[2], Differs::InShape)]
        }
        "a wrap given the plan of a longer wrap" => {
            vec![found(&[1], Differs::InShape), found(&[2], Differs::InShape)]
        }
        "a leaf whose view is wider than it said" => vec![found(
            &[1],
            Differs::InSize {
                least: Size::new(40.0, 20.0),
                most: Size::new(40.0, 20.0),
                shown: Size::new(55.0, 20.0),
            },
        )],
        _ => Vec::new(),
    }
}

/// The parts the existing tests of the layout build to show a rendering
/// that differs from its plan, and a few they build that do not. Every
/// part publishes a region, and every leaf but one draws.
fn fixtures(renderer: &Renderer) -> Vec<Fixture> {
    const ROOM: Size = Size::new(300.0, 300.0);
    const ANY: Size = Size::new(f32::INFINITY, f32::INFINITY);
    let padded = |id: u64| ok(id).map_view(chrome(4.0));
    let planned = |part: &Child<'static, ()>, room: Size| {
        part.query_at(Level::Preferred, renderer, room)
            .expect("the part's own plan")
    };
    let growing = |id: u64| {
        framed_child(
            leaf(id, 20.0, 30.0).fixed_dimensions(None, Some(30.0)),
            4.0,
            chrome(4.0),
        )
        .grow_height(1.0)
        .report_region(region(id + 1))
    };
    let mut fixtures = vec![
        // `view_review_tests`: a decorated leaf that pads itself, beside
        // another part.
        Fixture::new(
            "a leaf whose decoration pads it, in a column",
            column_child(vec![leaf(1, 30.0, 10.0), padded(2)], 4.0).report_region(region(0)),
            ROOM,
        ),
        // `decorator_tests`: a decorated row that pads itself, in a row.
        Fixture::new(
            "a row whose decoration pads it, in a row",
            row_child(
                vec![
                    row_child(vec![ok(2)], 0.0)
                        .map_view(chrome(4.0))
                        .report_region(region(1)),
                ],
                0.0,
            )
            .report_region(region(0)),
            Size::new(100.0, 100.0),
        ),
        Fixture::new(
            "a row whose decoration pads it across only",
            row_child(
                vec![
                    row_child(vec![ok(2)], 0.0)
                        .map_view(|content| {
                            widget::container(content)
                                .padding(cosmic::iced::Padding::new(0.0).left(4).right(4))
                                .into()
                        })
                        .report_region(region(1)),
                ],
                0.0,
            )
            .report_region(region(0)),
            Size::new(100.0, 100.0),
        ),
        // The same with three parts inside, which the toolkit packs at
        // other places than the plan's once they are squeezed.
        Fixture::new(
            "a row of three whose decoration pads it",
            column_child(
                vec![
                    ok(1),
                    row_child(vec![ok(3), ok(4), ok(5)], 4.0)
                        .map_view(chrome(6.0))
                        .report_region(region(2)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        ),
        // `mismatch_tests::a_fault_says_the_way_to_its_part`.
        Fixture::new(
            "a padded leaf deep in a column, a frame, an own root, a scroller and forms",
            column_child(
                vec![
                    ok(1),
                    framed_child(
                        own_root(
                            vec![OwnStage::given(leaf(2, 1000.0, 20.0))],
                            OwnStage::given(
                                Child::scroller(
                                    forms(vec![(
                                        Level::Preferred,
                                        row_child(vec![ok(3), padded(4)], 4.0)
                                            .report_region(region(5)),
                                    )])
                                    .report_region(region(6)),
                                    household_layout::Way::Down,
                                    |_, _, _| 10.0,
                                )
                                .report_region(region(7)),
                            ),
                        )
                        .report_region(region(8)),
                        4.0,
                        chrome(4.0),
                    )
                    .report_region(region(9)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        ),
        // Chrome that does not add its frame's padding.
        Fixture::new(
            "a frame whose chrome pads more than it declares",
            column_child(
                vec![
                    ok(1),
                    framed_child(ok(2), 4.0, chrome(8.0)).report_region(region(3)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        ),
        Fixture::new(
            "a frame whose chrome pads less than it declares",
            column_child(
                vec![
                    ok(1),
                    framed_child(ok(2), 4.0, chrome(2.0)).report_region(region(3)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        ),
        Fixture::new(
            "a frame round a frame whose chrome pads less than it declares",
            framed_child(
                framed_child(ok(1), 4.0, chrome(2.0)).report_region(region(2)),
                3.0,
                chrome(3.0),
            )
            .report_region(region(0)),
            ROOM,
        ),
        // Chrome that hands its content a least size above the content's
        // plan, and chrome that leaves less than its padding round a
        // centred content. Each has a test of its own below, with its
        // faults.
        Fixture::new(
            "a frame whose chrome is a button of fixed lengths that pads less than it declares",
            column_child(vec![ok(3), in_a_button_that_pads(5.0)], 4.0).report_region(region(4)),
            ROOM,
        ),
        Fixture::new(
            "a frame whose chrome leaves less than its padding round a centred content",
            round_a_centred_leaf(8.0),
            ROOM,
        ),
        // `placed_tests`: a frame that grows in height round content of a
        // fixed height, alone and inside another frame. It is as high as
        // its chrome, and nothing differs.
        Fixture::new(
            "a frame that grows in height round content of a fixed height",
            growing(1),
            Size::new(100.0, 200.0),
        ),
        Fixture::new(
            "a frame round a frame that grows in height round content of a fixed height",
            framed_child(growing(1), 5.0, chrome(5.0)).report_region(region(0)),
            Size::new(100.0, 200.0),
        ),
        // `placed_tests`: the long rows.
        Fixture::new("a row of 700 parts", long_row(700), ANY),
        Fixture::new("a row of 300 parts", long_row(300), ANY),
        Fixture::new(
            "a row of 700 parts in a frame",
            framed_child(long_row(700), 4.0, chrome(4.0)).report_region(region(701)),
            ANY,
        ),
        Fixture::new(
            "a column of 700 parts",
            column_child((1..=700).map(|id| leaf(id, 10.0, 23.7)).collect(), 3.3)
                .report_region(region(0)),
            ANY,
        ),
        // A part that is hidden as a whole.
        Fixture::new("a hidden part", ok(0).hidden_when(|_| true), ROOM),
        // A named and an unnamed scroller, scrolled.
        Fixture::new(
            "two scrollers in a row",
            row_child(
                vec![
                    Child::scroller(
                        column_child((1..=12).map(ok).collect(), 4.0).report_region(region(20)),
                        household_layout::Way::Down,
                        |_, _, _| 60.0,
                    )
                    .named("first".into())
                    .report_region(region(21)),
                    Child::scroller(
                        row_child((31..=42).map(ok).collect(), 4.0).report_region(region(50)),
                        household_layout::Way::Sideways,
                        |_, _, _| 60.0,
                    )
                    .report_region(region(51)),
                ],
                8.0,
            )
            .report_region(region(0)),
            Size::new(200.0, 100.0),
        ),
        // `mismatch_tests`: a frame's plan without its placement.
        Fixture::new(
            "a frame given a plan without its placement",
            column_child(
                vec![
                    ok(1),
                    framed_child(ok(2), 4.0, chrome(4.0)).report_region(region(3)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(frame) = plan.children.get_mut(1) {
                frame.geometry.children.clear();
            }
        }),
        // A frame whose content's plan is not bound to the content.
        Fixture::new(
            "a frame whose content's plan is not the content's",
            framed_child(ok(1), 4.0, chrome(4.0)).report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(content) = plan.children.first_mut() {
                content.geometry.bindings.clear();
            }
        }),
        // What a part reports is published beside its regions, on the
        // outermost thing held for it: by a leaf, by a family and by its
        // form, which share one plan and one path, by a decorated part,
        // and by the part that holds them all.
        Fixture::new(
            "a leaf, a family, its form and a decorated part that each report",
            column_child(
                vec![
                    ok(1).report_information(SourceId(11), 1, |_, _| Vec::new()),
                    forms(vec![(
                        Level::Preferred,
                        row_child(vec![ok(2), ok(3)], 4.0)
                            .report_region(region(4))
                            .report_information(SourceId(12), 1, |_, _| Vec::new()),
                    )])
                    .report_region(region(5))
                    .report_information(SourceId(13), 1, |_, _| Vec::new()),
                    row_child(vec![ok(6)], 0.0)
                        .map_view(chrome(0.0))
                        .report_region(region(7))
                        .report_information(SourceId(14), 1, |_, _| Vec::new()),
                ],
                4.0,
            )
            .report_region(region(0))
            .report_information(SourceId(10), 1, |_, _| Vec::new()),
            ROOM,
        ),
        // The other parts whose plan can lack what their structure
        // needs: a scroller and an own root without their one placement,
        // an own root whose placement names a stage it does not have, a
        // leaf without the sizes its view may take, and a family whose
        // plan is its own and not its form's.
        Fixture::new(
            "a scroller given a plan without its placement",
            column_child(
                vec![
                    ok(1),
                    Child::scroller(ok(2), household_layout::Way::Down, |_, _, _| 10.0)
                        .report_region(region(3)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(scroller) = plan.children.get_mut(1) {
                scroller.geometry.children.clear();
            }
        }),
        Fixture::new(
            "an own root given a plan without its placement",
            column_child(
                vec![
                    ok(1),
                    own_root(Vec::new(), OwnStage::given(ok(2))).report_region(region(3)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(own) = plan.children.get_mut(1) {
                own.geometry.children.clear();
            }
        }),
        Fixture::new(
            "an own root given a plan of a stage it does not have",
            column_child(
                vec![
                    ok(1),
                    own_root(Vec::new(), OwnStage::given(ok(2))).report_region(region(3)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(own) = plan.children.get_mut(1)
                && let Some(placed) = own.geometry.children.first_mut()
            {
                placed.index = 7;
            }
        }),
        Fixture::new(
            "a leaf given a plan without the sizes its view may take",
            column_child(vec![ok(1), ok(2)], 4.0).report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(leaf) = plan.children.get_mut(1) {
                leaf.geometry.native_size = None;
            }
        }),
        // The form is bound before its family, to the one plan.
        Fixture::new(
            "a family whose plan is not its form's",
            column_child(
                vec![
                    ok(1),
                    forms(vec![(
                        Level::Preferred,
                        row_child(vec![ok(2)], 0.0).report_region(region(3)),
                    )])
                    .report_region(region(4)),
                ],
                4.0,
            )
            .report_region(region(0)),
            ROOM,
        )
        .altered(|plan| {
            if let Some(family) = plan.children.get_mut(1)
                && family.geometry.bindings.len() == 2
            {
                family.geometry.bindings.remove(0);
            }
        }),
    ];
    // `mismatch_tests`: rows that name placements the plan no longer has.
    let [x, y, z] = [ok(1), ok(2), ok(3)];
    fixtures.push(
        Fixture::new(
            "a row whose plan lost a placement",
            row_child(vec![x.clone(), y.clone()], 4.0).report_region(region(0)),
            ROOM,
        )
        .altered(|plan| plan.children.truncate(1)),
    );
    fixtures.push(
        Fixture::new(
            "a wrap whose plan lost two placements",
            wrap_child(vec![x.clone(), y.clone(), z.clone()], 4.0).report_region(region(0)),
            Size::new(50.0, 300.0),
        )
        .altered(|plan| plan.children.truncate(1)),
    );
    // `mismatch_tests`: a composition with fewer children than the plan
    // has placements, by the plan of one with three bound to one with one.
    type Compose = fn(Vec<Child<'static, ()>>, f32) -> Child<'static, ()>;
    let arrangements: [(&'static str, Compose, Size); 3] = [
        ("a row given the plan of a longer row", row_child, ROOM),
        (
            "a column given the plan of a longer column",
            column_child,
            ROOM,
        ),
        (
            "a wrap given the plan of a longer wrap",
            wrap_child,
            Size::new(50.0, 300.0),
        ),
    ];
    for (name, compose, room) in arrangements {
        let three = compose(vec![x.clone(), y.clone(), z.clone()], 4.0);
        let one = compose(vec![x.clone()], 4.0);
        let own = planned(&one, room);
        let foreign = planned(&three, room);
        fixtures.push(Fixture::new(name, one, room).altered(move |plan| {
            let mut given = foreign.clone();
            given.bindings = own.bindings.clone();
            *plan = given;
        }));
    }
    // A leaf whose view is another size than it said when it was planned.
    let width = Rc::new(Cell::new(40.0));
    let grown = width.clone();
    let part = column_child(
        vec![
            ok(1),
            shaped(move |_| Size::new(width.get(), 20.0)).report_region(region(2)),
            ok(3),
        ],
        4.0,
    )
    .report_region(region(0));
    fixtures.push(
        Fixture::new("a leaf whose view is wider than it said", part, ROOM)
            .altered(move |_| grown.set(55.0)),
    );
    fixtures
}

// The parts the layout's own tests build, most of them to show a
// rendering that is not as its plan says. Each records the faults that
// are written out for it (`finds`), and is as its plan says everywhere
// but at the parts that have one.
#[test]
fn the_layouts_fixtures_record_the_faults_written_out_and_are_otherwise_as_planned() {
    let renderer = renderer();
    let mut all = Tally::default();
    let mut count = 0;
    // No two fixtures have one name: a fixture's faults are written out
    // by its name (`finds`).
    let mut names = BTreeSet::new();
    for fixture in fixtures(&renderer) {
        let mut plan = fixture
            .part
            .query_at(Level::Preferred, &renderer, fixture.room)
            .expect("the fixture's own plan");
        if let Some(alter) = &fixture.alter {
            alter(&mut plan);
        }
        let mut tally = Tally::default();
        let placed = compare(
            fixture.name,
            &fixture.part,
            Level::Preferred,
            &plan,
            &renderer,
            3,
            &mut tally,
        );
        assert_eq!(placed.faults, finds(fixture.name), "{}", fixture.name);
        names.insert(fixture.name);
        println!("PLAN fixture {}: {tally:?}", fixture.name);
        count += 1;
        all.add(tally);
    }
    println!("PLAN {count} fixtures: {all:?}");
    assert_eq!(all.outside, Vec::<String>::new());
    assert_eq!((count, all.renderings, names.len()), (32, 32, 32));
    // Every count is held. Of what was told, 4,980 sizes are the plan's;
    // 4,959 corners are, and 21 are inside chrome or a decoration that
    // has a fault, where the toolkit places.
    assert_eq!(all.planned, [4980, 4959, 0, 21]);
    // What is published is told in the plan's order.
    assert_eq!(all.in_order, 2497);
    // Each of the three scrollers is told as its plan says, before and
    // after it is scrolled, and no other scrollable is told.
    assert_eq!(all.scrollers, [6, 0]);
    // One of the three is named and rendered in a view, and keeps its
    // reading position under its name, as what it shows does what is in it.
    assert_eq!(all.kept, [2, 0]);
    // One fixture's chrome is a button, which says in each of the two
    // listenings that it can be focused; nothing else says anything of
    // itself. Each of the three scrollers asks in each whether the focus is
    // lent to a menu.
    assert_eq!(all.native, [2, 0, 0, 2 * 3]);
    // The pointer: at 2,535 points the leaf whose view the plan has
    // there answered and took the click, at 106 nothing did, and none is
    // on a scrollbar; 113 are at or
    // inside a part that has a fault: those are not compared with the
    // plan. The other points of a fixture that has a fault are. The
    // clicks sent 2,596 messages in all.
    assert_eq!((all.pointed, all.sent), ([2535, 106, 0, 0, 0, 113], 2596));
    // The wheel: two turns each over one scroller that was scrolled,
    // which moved back, and one turn in a fixture that has a fault.
    assert_eq!((all.wheel, all.wheeled), ([2, 0, 0, 1], 2));
    // Every part's box is the box of a node that was laid out, to the
    // last bit, but the 29 parts at or inside a part that has a fault.
    assert_eq!(all.boxes, [2495, 0, 0, 29]);
}

// A view's root holds its stage at a place of its own, in a box that is
// the root's and may be larger than the stage: a stage that is centred,
// or one that stands in the view's own scrollable. The comparisons above
// render at the corner in the plan's own size, so this is what holds the
// other two things `render_in` is told. The rendering is the size it is
// told, and the part is told of, answers the pointer and takes a click
// at the place it is told, and nowhere else.
#[test]
fn a_part_rendered_at_a_place_of_its_own_in_a_larger_box_is_there() {
    let renderer = renderer();
    let part = column_child(vec![ok(1), ok(2)], 4.0).report_region(region(0));
    let plan = part
        .query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0))
        .expect("the part's own plan");
    assert_eq!(plan.size, Size::new(40.0, 44.0));
    let (position, size) = (Point::new(13.0, 7.0), Size::new(100.0, 80.0));
    let faults = Faults::showing();
    let mut content = part.render_in(Level::Preferred, &plan, position, size, &faults, None);
    let mut tree = Tree::new(content.as_widget());
    let node = content.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, size),
    );
    assert_eq!(node.size(), size);
    let mut listens = Listens {
        told: Vec::new(),
        scroll_to: None,
    };
    content
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut listens);
    let at = |x: f32, y: f32, width: f32, height: f32| {
        Rectangle::new(Point::new(x, y), Size::new(width, height))
    };
    assert_eq!(
        listens.told,
        [
            Told::Region(0, at(13.0, 7.0, 40.0, 44.0)),
            Told::Region(1, at(13.0, 7.0, 40.0, 20.0)),
            Told::Leaf(1, at(13.0, 7.0, 40.0, 20.0)),
            Told::Region(2, at(13.0, 31.0, 40.0, 20.0)),
            Told::Leaf(2, at(13.0, 31.0, 40.0, 20.0)),
        ]
    );
    assert!(faults.is_empty(), "{:?}", faults.all());
    // The pointer and a click: inside the second leaf, which is from 13
    // to 53 across and from 31 to 51 down; where that leaf would be were
    // the part at the corner; and in the box outside the part.
    let within = Rectangle::with_size(size);
    random_views::clicked();
    let mut answered = Vec::new();
    for point in [
        Point::new(50.0, 48.0),
        Point::new(5.0, 28.0),
        Point::new(80.0, 70.0),
    ] {
        let cursor = mouse::Cursor::Available(point);
        let over = content.as_widget().mouse_interaction(
            &tree,
            Layout::new(&node),
            cursor,
            &within,
            &renderer,
        );
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        content.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Layout::new(&node),
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &within,
        );
        answered.push((over, random_views::clicked()));
    }
    assert_eq!(
        answered,
        [
            (mouse::Interaction::Text, vec![2]),
            (mouse::Interaction::default(), Vec::new()),
            (mouse::Interaction::default(), Vec::new()),
        ]
    );
}

// A part's own view (`Child::view`) is its plan's size, and where it
// stands in a larger holder is the holder's business. Here the holder is
// a button of fixed lengths, which hands its content limits of exactly
// its inside, 180 by 60: a least size larger than every plan below. The
// view's node is the plan's size at the corner the button's padding
// gives it, the part publishes its region with that box, and no fault is
// recorded: a least size is no fault. That holds for every structure,
// since the outermost widget of every rendering is a placing widget, which
// is its size whatever it is given.
#[test]
fn a_parts_own_view_is_its_plans_size_in_a_holder_that_gives_a_least_size() {
    let renderer = renderer();
    let least = Size::new(180.0, 60.0);
    let two = || vec![ok(1), ok(2)];
    let cases: Vec<(&str, Child<'static, ()>, Size)> = vec![
        ("a row", row_child(two(), 0.0), Size::new(80.0, 20.0)),
        ("a column", column_child(two(), 0.0), Size::new(40.0, 40.0)),
        ("a wrap", wrap_child(two(), 0.0), Size::new(80.0, 20.0)),
        (
            "an own root",
            own_root(Vec::new(), OwnStage::given(row_child(two(), 0.0))),
            Size::new(180.0, 20.0),
        ),
        (
            "a family",
            forms(vec![(Level::Preferred, row_child(two(), 0.0))]),
            Size::new(80.0, 20.0),
        ),
        (
            "a scroller",
            Child::scroller(ok(1), household_layout::Way::Down, |_, _, _| 10.0),
            Size::new(40.0, 20.0),
        ),
        (
            "a frame",
            framed_child(ok(1), 4.0, chrome(4.0)),
            Size::new(48.0, 28.0),
        ),
        (
            "a decorated row",
            row_child(two(), 0.0).map_view(chrome(0.0)),
            Size::new(80.0, 20.0),
        ),
        (
            "a decorated leaf",
            leaf(3, 40.0, 20.0).map_view(chrome(0.0)),
            Size::new(40.0, 20.0),
        ),
        ("a leaf", leaf(3, 40.0, 20.0), Size::new(40.0, 20.0)),
    ];
    for (name, part, planned) in cases {
        let part = part.report_region(region(0));
        let plan = part
            .query_at(Level::Preferred, &renderer, least)
            .expect("the part's own plan");
        assert_eq!(plan.size, planned, "{name}");
        let mut holder: Element<'static, ()> = widget::button::custom(part.view(Level::Preferred))
            .width(200)
            .height(80)
            .padding(10)
            .into();
        let mut tree = Tree::new(holder.as_widget());
        let node = holder.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(300.0, 300.0)),
        );
        let mut listens = Listens {
            told: Vec::new(),
            scroll_to: None,
        };
        holder
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut listens);
        // The view's node, in the button's padding, and the box the part
        // publishes its region with.
        let shown = Rectangle::new(Point::new(10.0, 10.0), planned);
        assert_eq!(
            node.children().first().map(layout::Node::bounds),
            Some(shown),
            "{name}"
        );
        // A leaf's own view is the leaf's view itself, and publishes
        // nothing of the leaf's.
        let told = if name == "a leaf" {
            Told::Leaf(3, shown)
        } else {
            Told::Region(0, shown)
        };
        assert!(listens.told.contains(&told), "{name}: {:?}", listens.told);
        assert_eq!(
            listens.told.contains(&Told::Region(0, shown)),
            name != "a leaf",
            "{name}"
        );
    }
}

/// A frame 120 by 40 that declares a padding of 10 round a row 100 by 20,
/// whose chrome is a button of the frame's size, as fixed lengths, with
/// `padding` of its own. The row publishes region 2, its one leaf region
/// 1 and the frame region 0.
fn in_a_button_that_pads(padding: f32) -> Child<'static, ()> {
    framed_child(
        row_child(vec![leaf(1, 100.0, 20.0)], 0.0).report_region(region(2)),
        10.0,
        move |content| {
            widget::button::custom(content)
                .width(120)
                .height(40)
                .padding(padding)
                .into()
        },
    )
    .report_region(region(0))
}

// A list of the layout module shows the first of its stages in which
// nothing differs from the plan. A first stage whose chrome pads less than
// its frame declares hands its content a least size above its plan's
// (the test below); the content's placing widget records that its limits
// do not admit its size, the list refuses the stage, and the second is
// shown. With the padding the frame declares the first is shown.
#[test]
fn a_list_whose_first_stage_has_chrome_that_pads_too_little_shows_its_second() {
    let renderer = renderer();
    let shown = |padding: f32| {
        let mut list = stages(vec![
            Stage::new(Level::Preferred, in_a_button_that_pads(padding)),
            Stage::new(Level::Preferred, leaf(7, 30.0, 10.0)),
        ]);
        let node = list.layout(
            &mut Tree::empty(),
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(300.0, 300.0)),
        );
        let stage = match list.selection() {
            Some(Ok(plan)) => Some(plan.stage_index),
            _ => None,
        };
        (stage, node.children().first().map(layout::Node::size))
    };
    assert_eq!(shown(10.0), (Some(0), Some(Size::new(120.0, 40.0))));
    assert_eq!(shown(5.0), (Some(1), Some(Size::new(30.0, 10.0))));
}

// Chrome that has a size of its own hands what its padding leaves of it on
// to its content as a least size (the toolkit's button of fixed lengths
// does). Where it pads as its frame declares, that least size is the
// content's plan's size and nothing differs. Where it pads less, the
// content is handed a least size above its plan's, and does not stand
// where its plan says: here at (5, 5) and not at (10, 10). The content is
// its plan's size all the same, and says that the limits it was given do
// not admit it.
#[test]
fn chrome_that_hands_its_content_a_least_size_above_its_plans_is_found() {
    let renderer = renderer();
    let planned = Size::new(100.0, 20.0);
    let content = Path::root().below(0);
    let region_of = |told: &[Told], id: u64| {
        told.iter().find_map(|told| match told {
            Told::Region(region, bounds) if *region == id => Some(*bounds),
            _ => None,
        })
    };
    for (padding, finds) in [
        (10.0, Vec::new()),
        (
            5.0,
            vec![Fault {
                at: content.clone(),
                differs: Differs::InRoom {
                    planned,
                    least: Size::new(110.0, 30.0),
                    most: Size::new(110.0, 30.0),
                },
            }],
        ),
    ] {
        let part = in_a_button_that_pads(padding);
        let plan = part
            .query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0))
            .expect("the frame's own plan");
        assert_eq!(plan.size, Size::new(120.0, 40.0));
        let came = came(
            &part,
            Level::Preferred,
            &plan,
            None,
            &renderer,
            Tried {
                points: &grid(&plan, 1),
                wheels: &[],
            },
        );
        assert_eq!(came.faults, finds, "padding {padding}");
        // The frame is its plan's size, and the content stands where the
        // button's own padding puts it, at its plan's size: both the
        // content's own region and the region of the leaf it holds.
        let whole = Rectangle::with_size(Size::new(120.0, 40.0));
        let stands = Rectangle::new(Point::new(padding, padding), planned);
        assert_eq!(region_of(&came.told, 0), Some(whole), "{padding}");
        assert_eq!(region_of(&came.told, 2), Some(stands), "{padding}");
        assert_eq!(region_of(&came.told, 1), Some(stands), "{padding}");
    }
}

/// A frame that declares a padding of 4 round a centred leaf 40 by 20,
/// which makes it span the width it is given, and whose chrome pads
/// `sides` at its left and its right and 4 above and below. The leaf
/// publishes region 1 and the frame region 0.
fn round_a_centred_leaf(sides: f32) -> Child<'static, ()> {
    framed_child(leaf(1, 40.0, 20.0).centre_width(), 4.0, move |content| {
        widget::container(content)
            .padding(cosmic::iced::Padding::new(4.0).left(sides).right(sides))
            .into()
    })
    .report_region(region(0))
}

// A frame round a centred content spans the width it is given, and what
// its chrome goes round is a box as wide as the frame less its padding,
// with the content set in. Chrome that pads more than the frame declares
// leaves that box less width. The content has room all the same, and is
// drawn 4 from where its plan has it. The box is its size whatever it is
// given and says so, of the frame whose chrome it is and with the size the
// frame has inside its padding: not of the content, which is 40 wide and
// was given room for 40.
#[test]
fn chrome_that_leaves_less_than_its_padding_round_a_centred_content_is_found_at_the_frame() {
    let renderer = renderer();
    let leaf_of = |told: &[Told]| {
        told.iter().find_map(|told| match told {
            Told::Leaf(1, bounds) => Some(*bounds),
            _ => None,
        })
    };
    for (sides, finds, leaf_at) in [
        (4.0, Vec::new(), 130.0),
        (
            8.0,
            vec![Fault {
                at: Path::root(),
                differs: Differs::InPadding {
                    inside: Size::new(292.0, 20.0),
                    least: Size::ZERO,
                    most: Size::new(284.0, f32::INFINITY),
                },
            }],
            134.0,
        ),
    ] {
        let part = round_a_centred_leaf(sides);
        let plan = part
            .query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0))
            .expect("the frame's own plan");
        assert_eq!(plan.size, Size::new(300.0, 28.0));
        assert_eq!(
            node_at(&plan, &[0]).map(|(_, bounds)| bounds),
            Some(Rectangle::new(
                Point::new(130.0, 4.0),
                Size::new(40.0, 20.0)
            ))
        );
        let came = came(
            &part,
            Level::Preferred,
            &plan,
            None,
            &renderer,
            Tried {
                points: &grid(&plan, 1),
                wheels: &[],
            },
        );
        assert_eq!(came.faults, finds, "sides {sides}");
        let stands = Some(Rectangle::new(
            Point::new(leaf_at, 4.0),
            Size::new(40.0, 20.0),
        ));
        assert_eq!(leaf_of(&came.told), stands, "sides {sides}");
    }
}

// The toolkit's `row!`, `column!` and `stack!` leave out a child whose own
// lengths say that it has no length one way (a fixed length of 0). A
// placing widget's lengths are fixed. So a part that is planned with no
// height, inside chrome or a decorator made of one of them, is left out of
// it, a leaf or a composition alike: nothing of the part is laid out or
// told, and the chrome comes out the size of what it has left, which is
// found.
#[test]
fn a_part_of_no_height_is_left_out_by_chrome_made_of_the_toolkits_column() {
    let renderer = renderer();
    let in_a_column = |content: Element<'static, ()>| -> Element<'static, ()> {
        cosmic::iced::widget::column![content].into()
    };
    let flat = || leaf(1, 40.0, 0.0);
    let planned = Size::new(40.0, 0.0);
    // Left out, the column is empty and has no size, where the part is
    // planned 40 wide.
    let left_out = vec![Fault {
        at: Path::root(),
        differs: Differs::InSize {
            least: planned,
            most: planned,
            shown: Size::ZERO,
        },
    }];
    for (what, part) in [
        ("a leaf", flat().map_view(in_a_column)),
        (
            "a row of that leaf",
            row_child(vec![flat()], 0.0).map_view(in_a_column),
        ),
    ] {
        let plan = part
            .query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0))
            .expect("the part's own plan");
        assert_eq!(plan.size, planned, "{what}");
        let came = came(
            &part,
            Level::Preferred,
            &plan,
            None,
            &renderer,
            Tried {
                points: &grid(&plan, 1),
                wheels: &[],
            },
        );
        let tells_its_leaf = came
            .told
            .iter()
            .any(|told| matches!(told, Told::Leaf(1, _)));
        assert!(!tells_its_leaf, "{what}");
        assert_eq!(came.faults, left_out, "{what}");
    }
}

// A key is the names on the way down. A part in a strip that has the name, and one in
// a strip with none, are known as the names of their path say.
#[test]
fn a_key_is_the_names_on_the_way_down() {
    let named = |child: Child<'static, ()>, name: &'static str| child.named(name.into());
    let holder = named(column_child(vec![named(ok(1), "in"), ok(2)], 4.0), "holder");
    let strip = |child| Child::scroller(child, Way::Down, |_, _, _| 10.0);
    let part = column_child(
        vec![
            holder,
            named(strip(ok(3)), "strip"),
            strip(named(ok(4), "alone")),
            named(strip(strip(ok(5))), "two"),
        ],
        4.0,
    );
    let renderer = renderer();
    let plan = part
        .query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0))
        .expect("a plan");
    let kept = keys_by_path(&part, Level::Preferred, &plan, "view");
    let expected = [
        "view/alone",
        "view/holder",
        "view/holder/in",
        "view/strip",
        "view/strip:round",
        "view/two",
        "view/two:round",
    ];
    assert_eq!(kept, expected);
    let mut tally = Tally::default();
    compare(
        "neighbours",
        &part,
        Level::Preferred,
        &plan,
        &renderer,
        1,
        &mut tally,
    );
}

// A name that two parts of one holder have is neither's, whether they are neighbours or stand
// in two rows with no name: each is known by where it stands, and so is what is in it. A part
// of that name in another holder is another, and one that has no room is not there.
#[test]
fn a_name_that_two_parts_have_is_neithers() {
    let named = |child: Child<'static, ()>, name: &'static str| child.named(name.into());
    let twin = || named(column_child(vec![named(ok(1), "in"), ok(2)], 4.0), "twin");
    let kept = |parts: Vec<Child<'static, ()>>, stage| {
        let part = column_child(parts, 4.0);
        let renderer = renderer();
        let plan = part
            .query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0))
            .expect("a plan");
        let faults = Faults::showing();
        let view = Some(OfAView { key: "view", stage });
        let level = Level::Preferred;
        let content = part.render_in(level, &plan, Point::ORIGIN, plan.size, &faults, view);
        let mut content = content;
        let mut tree = Tree::new(content.as_widget());
        let most = layout::Limits::new(Size::ZERO, plan.size);
        content.as_widget_mut().layout(&mut tree, &renderer, &most);
        let mut kept = Vec::new();
        kept_by_name(&tree, &mut kept);
        kept.sort();
        kept
    };
    let one = |key: &str| [key.to_owned(), format!("{key}/in")];
    assert_eq!(kept(vec![twin()], 0), one("view/twin"));
    let apart = named(column_child(vec![twin()], 4.0), "apart");
    let hidden = twin().hidden_when(|_| true);
    let others = ["view/apart", "view/apart/twin", "view/apart/twin/in"];
    let alone = [&others.map(String::from)[..], &one("view/twin")].concat();
    assert_eq!(kept(vec![twin(), apart, hidden], 0), alone);
    alike::expect();
    let is_neithers = |keys: &[String]| {
        assert!(keys.iter().all(|key| !one("view/twin").contains(key)));
        let mut each = keys.to_vec();
        each.dedup();
        assert_eq!((keys.len(), each.len()), (4, 4), "{keys:?}");
    };
    let neighbours = kept(vec![twin(), twin()], 0);
    is_neithers(&neighbours);
    let rows = [(), ()].map(|()| row_child(vec![twin()], 4.0));
    is_neithers(&kept(rows.into(), 0));
    // They are the same ones only where nothing round them is otherwise
    assert_eq!(kept(vec![twin(), twin()], 0), neighbours);
    for others in [
        kept(vec![twin(), twin()], 1),
        kept(vec![twin(), twin(), twin()], 0),
        kept(vec![ok(3), twin(), twin()], 0),
    ] {
        assert!(others.iter().all(|key| !neighbours.contains(key)));
    }
}
