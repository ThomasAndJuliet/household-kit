// SPDX-License-Identifier: GPL-3.0-only

//! Random views for the tests of the rendering: a tree of parts made from
//! a number, written with the layout module's own words, in which every
//! native thing keeps its word.
//!
//! A view is first a description (`Made`), from which two things are read:
//! the part an application would write (`Made::child`), and, beside a plan
//! of that part, where the plan says each part and each leaf's view stands
//! (`Made::planned`). A test renders the part from the plan, lays it out,
//! and compares what was laid out with what the plan says.
//!
//! **Every native thing keeps its word.** A leaf's view (`Marked`) is the
//! size its shape gives for what it is offered, the same when it is
//! measured and when it is laid out. Chrome adds exactly the padding its
//! frame declares, and a decorator adds nothing. So a plan of such a view
//! and its rendering can differ only through the rendering itself, and any
//! fault at all in one (`Faults`) is a find.
//!
//! **What is made.** Leaves of a fixed size, leaves that fill the width
//! they are given, leaves that take more lines when narrower, and leaves
//! that take a range of heights; rows (centred and top-aligned), columns
//! and wraps, with spacing; frames with unequal padding; scrollers down and
//! sideways, with and without names; own roots with stages at their own
//! level or the given one; forms; a part with lengths fixed and a part
//! that fills the width (each a part of its own that holds the other, as
//! `Child::fixed_dimensions` and `Child::fill_width` make them). On any
//! part: growth in width and in height, a weight, a cap, centring, hiding
//! from a level on, and a decorator; on a leaf, that its box reaches past what
//! is seen of it. Lengths are mostly not exact in
//! binary, since the sums of such lengths are where two ways of adding
//! them up can differ.
//!
//! Every part has a region with its own number (`RegionId`), which the
//! rendering publishes with the part's box when it is operated on, and
//! every leaf's view reports its own box in the same operation (`Met`).
//! `Seen` collects both, in the order the operation meets them.

use super::*;
use std::any::Any;

/// Numbers from a seed (SplitMix64): the same seed gives the same view on
/// every machine.
pub(super) struct Random(u64);

impl Random {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `n`.
    pub(super) fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n.max(1))) as u32
    }

    /// True `percent` times in a hundred.
    pub(super) fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    /// A length from `from` to `to`. Three in four are not exact in
    /// binary (a thousandth of the way at a time); the rest are whole.
    pub(super) fn length(&mut self, from: f32, to: f32) -> f32 {
        let along = self.below(1000) as f32 / 999.0;
        let length = from + (to - from) * along;
        if self.chance(25) {
            length.round()
        } else {
            length
        }
    }

    fn level(&mut self) -> Level {
        Level::ALL[self.below(4) as usize]
    }
}

/// One part of a random view.
#[derive(Clone, Debug)]
pub(super) struct Made {
    /// Its number: its region's, and for a leaf what its view reports.
    pub(super) id: u64,
    pub(super) kind: Kind,
    pub(super) words: Words,
}

#[derive(Clone, Debug)]
pub(super) enum Kind {
    /// A leaf `width` by `height` whatever it is offered.
    Sized {
        width: f32,
        height: f32,
    },
    /// A leaf `height` high that fills the width it is given, preferring
    /// `preferred` and usable down to `minimum`.
    Fills {
        preferred: f32,
        minimum: f32,
        height: f32,
    },
    /// A leaf `natural` wide on one line of `line`, which takes more lines
    /// when it is narrower, down to `least` wide.
    Wraps {
        natural: f32,
        line: f32,
        least: f32,
    },
    /// A leaf that takes a range of heights: `width` wide, as high as it
    /// is offered up to `content`, and not below `floor`.
    Viewport {
        width: f32,
        content: f32,
        floor: f32,
    },
    Row {
        top: bool,
        spacing: f32,
        parts: Vec<Made>,
    },
    Column {
        spacing: f32,
        parts: Vec<Made>,
    },
    Wrap {
        spacing: f32,
        parts: Vec<Made>,
    },
    /// Padding as left, top, right, bottom.
    Frame {
        padding: [f32; 4],
        content: Box<Made>,
    },
    Scroller {
        sideways: bool,
        floor: f32,
        named: bool,
        content: Box<Made>,
    },
    /// Each stage with the level it names, or none where it takes the
    /// level it is given. The last is the list's last stage.
    OwnRoot {
        stages: Vec<(Option<Level>, Made)>,
    },
    /// The first form, and the later ones with the level each begins at.
    Forms {
        first: Box<Made>,
        later: Vec<(Level, Made)>,
    },
    /// `content` with one or both of its lengths fixed
    /// (`Child::fixed_dimensions`), which is a part of its own that holds
    /// it: a column of one.
    FixedDimensions {
        width: Option<f32>,
        height: Option<f32>,
        content: Box<Made>,
    },
    /// `content` in all the width its holder gives (`Child::fill_width`),
    /// a part of its own that holds it likewise.
    FillsWidth {
        content: Box<Made>,
    },
}

/// The words on a part, each said or not.
#[derive(Clone, Debug, Default)]
pub(super) struct Words {
    grow: Option<f32>,
    weight: Option<f32>,
    grow_height: Option<f32>,
    cap: Option<f32>,
    centred: bool,
    hidden_from: Option<Level>,
    decorated: bool,
    /// How far a leaf's box reaches past what is seen of it, at its start and
    /// at its end (`Child::seen_within`)
    seen_within: Option<[f32; 2]>,
}

impl Kind {
    /// What the kind is called in a tally.
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Sized { .. } => "a leaf of one size",
            Self::Fills { .. } => "a filling leaf",
            Self::Wraps { .. } => "a wrapping leaf",
            Self::Viewport { .. } => "a ranging leaf",
            Self::Row { top: false, .. } => "a row",
            Self::Row { top: true, .. } => "a top-aligned row",
            Self::Column { .. } => "a column",
            Self::Wrap { .. } => "a wrap",
            Self::Frame { .. } => "a frame",
            Self::Scroller { .. } => "a scroller",
            Self::OwnRoot { .. } => "an own root",
            Self::Forms { .. } => "forms",
            Self::FixedDimensions { .. } => "fixed lengths",
            Self::FillsWidth { .. } => "a fill of the width",
        }
    }
}

/// The view of the number `seed`.
pub(super) fn view(seed: u64) -> Made {
    let mut random = Random::new(seed);
    let mut next = 0;
    let depth = 1 + random.below(4);
    made(&mut random, depth, &mut next)
}

fn made(random: &mut Random, depth: u32, next: &mut u64) -> Made {
    let id = *next;
    *next += 1;
    let several = |random: &mut Random, next: &mut u64, most: u32| -> Vec<Made> {
        (0..1 + random.below(most))
            .map(|_| made(random, depth - 1, next))
            .collect()
    };
    let kind = if depth == 0 || random.chance(25) {
        match random.below(8) {
            0..=2 => Kind::Sized {
                width: random.length(4.0, 90.0),
                height: random.length(4.0, 40.0),
            },
            3 | 4 => {
                let minimum = random.length(5.0, 40.0);
                Kind::Fills {
                    preferred: minimum + random.length(0.0, 80.0),
                    minimum,
                    height: random.length(6.0, 30.0),
                }
            }
            5 | 6 => {
                let least = random.length(20.0, 40.0);
                Kind::Wraps {
                    natural: least + random.length(10.0, 150.0),
                    line: random.length(8.0, 16.0),
                    least,
                }
            }
            _ => {
                let floor = random.length(5.0, 30.0);
                Kind::Viewport {
                    width: random.length(20.0, 80.0),
                    content: floor + random.length(0.0, 200.0),
                    floor,
                }
            }
        }
    } else {
        match random.below(14) {
            0..=2 => Kind::Row {
                top: random.chance(30),
                spacing: random.length(0.0, 9.0),
                parts: several(random, next, 4),
            },
            3..=5 => Kind::Column {
                spacing: random.length(0.0, 9.0),
                parts: several(random, next, 5),
            },
            6 | 7 => Kind::Wrap {
                spacing: random.length(0.0, 7.0),
                parts: several(random, next, 6),
            },
            8 => Kind::Frame {
                padding: [
                    random.length(0.0, 12.0),
                    random.length(0.0, 12.0),
                    random.length(0.0, 12.0),
                    random.length(0.0, 12.0),
                ],
                content: Box::new(made(random, depth - 1, next)),
            },
            9 => Kind::Scroller {
                sideways: random.chance(25),
                floor: random.length(10.0, 60.0),
                named: random.chance(50),
                content: Box::new(made(random, depth - 1, next)),
            },
            10 => Kind::OwnRoot {
                stages: (0..1 + random.below(3))
                    .map(|_| {
                        let level = random.chance(50).then(|| random.level());
                        (level, made(random, depth - 1, next))
                    })
                    .collect(),
            },
            11 => {
                let (width, height) = match random.below(3) {
                    0 => (Some(random.length(20.0, 300.0)), None),
                    1 => (None, Some(random.length(20.0, 300.0))),
                    _ => (
                        Some(random.length(20.0, 300.0)),
                        Some(random.length(20.0, 300.0)),
                    ),
                };
                Kind::FixedDimensions {
                    width,
                    height,
                    content: Box::new(made(random, depth - 1, next)),
                }
            }
            12 => Kind::FillsWidth {
                content: Box::new(made(random, depth - 1, next)),
            },
            _ => {
                let first = Box::new(made(random, depth - 1, next));
                // Later forms begin at levels that rise, after the first.
                let mut later = Vec::new();
                for level in [Level::Mild, Level::Strong, Level::AllPermitted] {
                    if random.chance(40) {
                        later.push((level, made(random, depth - 1, next)));
                    }
                }
                Kind::Forms { first, later }
            }
        }
    };
    let mut words = Words::default();
    if random.chance(25) {
        words.grow = Some(random.length(0.5, 3.0));
    }
    if random.chance(15) {
        words.weight = Some(random.length(0.0, 3.0));
    }
    if random.chance(20) {
        words.grow_height = Some(random.length(0.5, 3.0));
    }
    if random.chance(10) {
        words.cap = Some(random.length(30.0, 400.0));
    }
    words.centred = random.chance(12);
    if random.chance(8) {
        words.hidden_from = Some(random.level());
    }
    words.decorated = random.chance(10);
    // Asked of numbers of its own, so that the views are the ones they were
    // before a leaf could say this
    let mut apart = Random::new(random.0);
    let leaf = matches!(
        kind,
        Kind::Sized { .. } | Kind::Fills { .. } | Kind::Wraps { .. } | Kind::Viewport { .. }
    );
    if leaf && apart.chance(30) {
        let side = |random: &mut Random| [0.0, 4.0, 8.0, 16.0][random.below(4) as usize];
        words.seen_within = Some([side(&mut apart), side(&mut apart)]);
    }
    Made { id, kind, words }
}

/// A shape: the size a leaf's view takes for the largest size it is
/// offered.
type Shape = Rc<dyn Fn(Size) -> Size>;

/// A leaf's view in a random view: it is the size its shape gives, it
/// reports its own box when it is operated on (`Met`), and it fills that
/// box with a colour of its own, so that a picture shows where it stands.
/// It answers the pointer too, so that a test can tell which view a
/// point reaches: over its box the pointer has a shape that goes by its
/// number (`SHAPES`), and a press of the left button there sends a
/// message and writes its number down (`clicked`).
struct Marked {
    id: u64,
    shape: Shape,
}

/// The shapes the pointer has over a `Marked` view, by the view's number.
/// The shape that says the pointer is over nothing is not among them.
const SHAPES: [mouse::Interaction; 7] = [
    mouse::Interaction::Pointer,
    mouse::Interaction::Grab,
    mouse::Interaction::Text,
    mouse::Interaction::Crosshair,
    mouse::Interaction::Cell,
    mouse::Interaction::Copy,
    mouse::Interaction::ZoomIn,
];

thread_local! {
    /// The numbers of the `Marked` views that took a press since the list
    /// was last read (`clicked`), in order. The message of the layout's
    /// tests is `()`, which cannot say which view sent it, so the number
    /// goes by this list of the test's own thread.
    static CLICKED: Cell<Vec<u64>> = const { Cell::new(Vec::new()) };
}

/// The shape the pointer has over the `Marked` view numbered `id`.
pub(super) fn shape_of(id: u64) -> mouse::Interaction {
    // The remainder is below the list's length, so it is a place in it.
    SHAPES[(id % SHAPES.len() as u64) as usize]
}

/// The numbers of the `Marked` views that took a press on this thread
/// since this was last asked, in order.
pub(super) fn clicked() -> Vec<u64> {
    CLICKED.with(Cell::take)
}

/// What a `Marked` view gives an operation: its number. Its box is the
/// operation's `bounds`.
pub(super) struct Met(pub(super) u64);

impl Widget<(), Theme, Renderer> for Marked {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new((self.shape)(limits.max()))
    }
    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.custom(None, layout.bounds(), &mut Met(self.id));
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, ()>,
        _: &Rectangle,
    ) {
        let pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        );
        if pressed && cursor.is_over(layout.bounds()) {
            CLICKED.with(|clicked| {
                let mut numbers = clicked.take();
                numbers.push(self.id);
                clicked.set(numbers);
            });
            shell.publish(());
        }
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            shape_of(self.id)
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        use cosmic::iced::advanced::Renderer as _;
        // A colour from the number, never white and never the next one's.
        let shade = |shift: u64| 0.15 + 0.7 * (((self.id * 37 + shift * 101) % 17) as f32 / 16.0);
        renderer.fill_quad(
            renderer::Quad {
                bounds: layout.bounds(),
                ..renderer::Quad::default()
            },
            cosmic::iced::Color::from_rgb(shade(0), shade(1), shade(2)),
        );
    }
}

/// What one operation met in a rendering, in order.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    /// A part's region, published with this box.
    Part(u64, Rectangle),
    /// A leaf's view, with its own box.
    Leaf(u64, Rectangle),
}

/// The operation that collects what a rendering publishes and what its
/// leaves report.
#[derive(Default)]
pub(super) struct Seen {
    pub(super) met: Vec<What>,
}

impl Operation for Seen {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn custom(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        bounds: Rectangle,
        state: &mut dyn Any,
    ) {
        if let Some(region) = state.downcast_ref::<AcceptedRegion>() {
            self.met.push(What::Part(region.region.id.0, region.bounds));
        } else if let Some(Met(id)) = state.downcast_ref::<Met>() {
            self.met.push(What::Leaf(*id, bounds));
        }
    }
}

/// A part that a plan shows, and where.
pub(super) struct PlannedPart<'a> {
    pub(super) made: &'a Made,
    /// The number of the part that holds it, or none for the first.
    pub(super) holder: Option<u64>,
    /// Its box, from the corner of what was planned: each corner the sum
    /// of the positions on the way down to it, outermost first.
    pub(super) bounds: Rectangle,
}

/// Where a plan says the parts and the leaves' views of a view stand.
#[derive(Default)]
pub(super) struct Planned<'a> {
    /// Each part that is shown, a part before the parts it holds.
    pub(super) parts: Vec<PlannedPart<'a>>,
    /// Each leaf that is shown, with the corner of its box and the sizes
    /// its view may take.
    pub(super) leaves: Vec<(u64, cosmic::iced::Point, ViewSizes)>,
}

impl Made {
    /// The part an application would write for this description.
    pub(super) fn child(&self) -> Child<'static, ()> {
        let id = self.id;
        let leaf = |shape: Shape| {
            child(move |_| {
                Element::new(Marked {
                    id,
                    shape: shape.clone(),
                })
            })
        };
        let children = |parts: &[Made]| parts.iter().map(Made::child).collect::<Vec<_>>();
        let part = match &self.kind {
            Kind::Sized { width, height } => {
                let size = Size::new(*width, *height);
                leaf(Rc::new(move |_| size))
            }
            Kind::Fills {
                preferred,
                minimum,
                height,
            } => {
                let (minimum, height) = (*minimum, *height);
                leaf(Rc::new(move |offer: Size| {
                    Size::new(
                        if offer.width.is_finite() {
                            offer.width
                        } else {
                            0.0
                        },
                        height,
                    )
                }))
                .minimum_width(move |_, _| minimum)
                .preferred_width(*preferred)
            }
            Kind::Wraps {
                natural,
                line,
                least,
            } => {
                let (natural, line, least) = (*natural, *line, *least);
                leaf(Rc::new(move |offer: Size| {
                    let width = offer.width.min(natural);
                    Size::new(width, line * (natural / width).ceil())
                }))
                .minimum_width(move |_, _| least)
            }
            Kind::Viewport {
                width,
                content,
                floor,
            } => {
                let (width, content) = (*width, *content);
                let shape: Shape = Rc::new(move |offer: Size| {
                    Size::new(offer.width.min(width), offer.height.min(content))
                });
                scroll_child(
                    move |_| {
                        Element::new(Marked {
                            id,
                            shape: shape.clone(),
                        })
                    },
                    Size::new(width, *floor),
                )
            }
            Kind::Row {
                top: false,
                spacing,
                parts,
            } => row_child(children(parts), *spacing),
            Kind::Row {
                top: true,
                spacing,
                parts,
            } => row_child_top(children(parts), *spacing),
            Kind::Column { spacing, parts } => column_child(children(parts), *spacing),
            Kind::Wrap { spacing, parts } => wrap_child(children(parts), *spacing),
            Kind::Frame { padding, content } => {
                let [left, top, right, bottom] = *padding;
                let padding = cosmic::iced::Padding {
                    top,
                    right,
                    bottom,
                    left,
                };
                framed_child(content.child(), padding, move |content| {
                    widget::container(content).padding(padding).into()
                })
            }
            Kind::Scroller {
                sideways,
                floor,
                named,
                content,
            } => {
                let floor = *floor;
                let way = if *sideways {
                    household_layout::Way::Sideways
                } else {
                    household_layout::Way::Down
                };
                let scroller = Child::scroller(content.child(), way, move |_, _, _| floor);
                if *named {
                    scroller.named(format!("scroller-{id}").into())
                } else {
                    scroller
                }
            }
            Kind::OwnRoot { stages } => {
                let stage = |(level, made): &(Option<Level>, Made)| match level {
                    Some(level) => OwnStage::at(*level, made.child()),
                    None => OwnStage::given(made.child()),
                };
                match stages.split_last() {
                    Some((last, earlier)) => {
                        own_root(earlier.iter().map(stage).collect(), stage(last))
                    }
                    // The generator makes no own root without a stage.
                    None => forms(Vec::new()),
                }
            }
            Kind::Forms { first, later } => forms(
                std::iter::once((Level::Preferred, first.child()))
                    .chain(later.iter().map(|(level, made)| (*level, made.child())))
                    .collect(),
            ),
            Kind::FixedDimensions {
                width,
                height,
                content,
            } => content.child().fixed_dimensions(*width, *height),
            Kind::FillsWidth { content } => content.child().fill_width(),
        };
        let words = &self.words;
        let mut part = part;
        if let Some(cap) = words.cap {
            part = part.cap_width(cap);
        }
        if let Some(weight) = words.weight {
            part = part.weight(weight);
        }
        if let Some(grow) = words.grow {
            part = part.grow(grow);
        }
        if let Some(grow) = words.grow_height {
            part = part.grow_height(grow);
        }
        if words.centred {
            part = part.centre_width();
        }
        if let Some(from) = words.hidden_from {
            part = part.hidden_when(move |level| level >= from);
        }
        if let Some([start, end]) = words.seen_within {
            part = part.seen_within(move |_| Sides { start, end });
        }
        if words.decorated {
            part = part.map_view(|content| widget::container(content).into());
        }
        part.report_region(Region {
            id: RegionId(id),
            role: RegionRole::Section,
            revision: 1,
            section: None,
            column: None,
            order: None,
            viewport: None,
            clips: Vec::new(),
        })
    }

    /// The form that stands for a family of forms at `level`: the last
    /// later form whose level has been reached, or else the first
    /// (`household_layout::Forms::select`).
    fn form<'a>(first: &'a Made, later: &'a [(Level, Made)], level: Level) -> &'a Made {
        later
            .iter()
            .rev()
            .find(|(from, _)| *from <= level)
            .map_or(first, |(_, form)| form)
    }

    /// The part at `path` from this one at `level`: a path as a fault's
    /// is, each step the number of a part among its holder's
    /// (`household_layout::Child::part_at`). A family of forms is the form
    /// that stands for it at the level, with no step.
    pub(super) fn part_at(&self, level: Level, path: &[usize]) -> Option<&Made> {
        if let Kind::Forms { first, later } = &self.kind {
            return Self::form(first, later, level).part_at(level, path);
        }
        let Some((step, rest)) = path.split_first() else {
            return Some(self);
        };
        match &self.kind {
            Kind::Row { parts, .. } | Kind::Column { parts, .. } | Kind::Wrap { parts, .. } => {
                parts.get(*step)?.part_at(level, rest)
            }
            Kind::Frame { content, .. }
            | Kind::Scroller { content, .. }
            | Kind::FixedDimensions { content, .. }
            | Kind::FillsWidth { content } => content.part_at(level, rest),
            Kind::OwnRoot { stages } => {
                let (own, stage) = stages.get(*step)?;
                stage.part_at(own.unwrap_or(level), rest)
            }
            _ => None,
        }
    }

    /// The words said on this part, by their names.
    pub(super) fn words(&self) -> Vec<&'static str> {
        let words = &self.words;
        [
            (words.grow.is_some(), "grow"),
            (words.weight.is_some(), "weight"),
            (words.grow_height.is_some(), "grow_height"),
            (words.cap.is_some(), "cap_width"),
            (words.centred, "centre_width"),
            (words.hidden_from.is_some(), "hidden_when"),
            (words.decorated, "map_view"),
            (words.seen_within.is_some(), "seen_within"),
        ]
        .into_iter()
        .filter_map(|(said, word)| said.then_some(word))
        .collect()
    }

    /// The leaves of one size in this view that are capped below their
    /// own width, by their numbers: in every stage and every form of it,
    /// shown or not.
    ///
    /// Such a leaf is ill made. A leaf of one size answers that size
    /// whatever it is offered, so it is wider than the width declared for
    /// it at every width it can be given, and the engine measures it as
    /// invalid (`household_layout::Child::query`: a leaf's measured height
    /// is its height at its measured width, and a leaf that answers wider
    /// than that width has none). The generator says any word on any part
    /// and so makes some, which is wanted: what an ill-made leaf does to
    /// the view that holds it is then held by a test, beside what every
    /// well-made view does.
    pub(super) fn wider_than_their_cap(&self) -> Vec<u64> {
        let mut found = Vec::new();
        self.wider_than_their_cap_into(&mut found);
        found
    }

    fn wider_than_their_cap_into(&self, found: &mut Vec<u64>) {
        match &self.kind {
            Kind::Sized { width, .. } => {
                if self.words.cap.is_some_and(|cap| cap < *width) {
                    found.push(self.id);
                }
            }
            Kind::Fills { .. } | Kind::Wraps { .. } | Kind::Viewport { .. } => {}
            Kind::Row { parts, .. } | Kind::Column { parts, .. } | Kind::Wrap { parts, .. } => {
                for part in parts {
                    part.wider_than_their_cap_into(found);
                }
            }
            Kind::Frame { content, .. }
            | Kind::Scroller { content, .. }
            | Kind::FixedDimensions { content, .. }
            | Kind::FillsWidth { content } => content.wider_than_their_cap_into(found),
            Kind::OwnRoot { stages } => {
                for (_, stage) in stages {
                    stage.wider_than_their_cap_into(found);
                }
            }
            Kind::Forms { first, later } => {
                first.wider_than_their_cap_into(found);
                for (_, form) in later {
                    form.wider_than_their_cap_into(found);
                }
            }
        }
    }

    /// Where `plan`, a plan of this view's part at `level`, says each part
    /// and each leaf's view stands. A plan that is not this view's (a
    /// placement that names no part of it) gives what could be read.
    pub(super) fn planned(&self, level: Level, plan: &GeometryPlan) -> Planned<'_> {
        let mut planned = Planned::default();
        self.planned_at(level, plan, cosmic::iced::Point::ORIGIN, None, &mut planned);
        planned
    }

    fn planned_at<'a>(
        &'a self,
        level: Level,
        plan: &GeometryPlan,
        corner: cosmic::iced::Point,
        holder: Option<u64>,
        planned: &mut Planned<'a>,
    ) {
        // A hidden part is shown as nothing and publishes nothing.
        if plan.hidden {
            return;
        }
        planned.parts.push(PlannedPart {
            made: self,
            holder,
            bounds: Rectangle::new(corner, plan.size),
        });
        let below = |placed: &Placement| {
            cosmic::iced::Point::new(corner.x + placed.position.x, corner.y + placed.position.y)
        };
        let held = Some(self.id);
        match &self.kind {
            Kind::Sized { .. }
            | Kind::Fills { .. }
            | Kind::Wraps { .. }
            | Kind::Viewport { .. } => {
                if let Some(sizes) = plan.native_size {
                    planned.leaves.push((self.id, corner, sizes));
                }
            }
            Kind::Row { parts, .. } | Kind::Column { parts, .. } | Kind::Wrap { parts, .. } => {
                for placed in &plan.children {
                    if let Some(part) = parts.get(placed.index) {
                        part.planned_at(level, &placed.geometry, below(placed), held, planned);
                    }
                }
            }
            Kind::Frame { content, .. }
            | Kind::Scroller { content, .. }
            | Kind::FixedDimensions { content, .. }
            | Kind::FillsWidth { content } => {
                if let Some(placed) = plan.children.first() {
                    content.planned_at(level, &placed.geometry, below(placed), held, planned);
                }
            }
            Kind::OwnRoot { stages } => {
                if let Some(placed) = plan.children.first()
                    && let Some((own, stage)) = stages.get(placed.index)
                {
                    let level = own.unwrap_or(level);
                    stage.planned_at(level, &placed.geometry, below(placed), held, planned);
                }
            }
            // The form has the family's plan and box.
            Kind::Forms { first, later } => {
                let form = Self::form(first, later, level);
                form.planned_at(level, plan, corner, held, planned);
            }
        }
    }
}
