// SPDX-License-Identifier: GPL-3.0-only

//! What a part is: its structure, the rules it declares, and the builders that
//! declare them.

use crate::frame::{Frame, Padding};
use crate::measure::{Adjustment, MinimumWidth, PreferredWidth, SizeQuery};
use crate::overhang::{Edge, Reach};
use crate::scroller::{Ranges, Scroller, Way};
use crate::{Arrangement, Host, Level, Measured, Sides, Size};
use std::rc::Rc;

/// A composition: immediate children in a row, column or wrap, planned
/// together (`Child::row`, `Child::row_top`, `Child::column`,
/// `Child::wrap`, and the wrappers `Child::fill_width` and
/// `Child::fixed_dimensions`, which put one child in a column).
pub struct Composition<'a, H: Host> {
    pub(crate) children: Vec<Child<'a, H>>,
    pub(crate) arrangement: Arrangement,
    pub(crate) spacing: f32,
    pub(crate) top_aligned: bool,
}

impl<'a, H: Host> Composition<'a, H> {
    /// The declared children, hidden or not, in their order. A placement of
    /// a composition's plan names its child by its index here.
    pub fn children(&self) -> &[Child<'a, H>] {
        &self.children
    }

    /// How the children are set out.
    pub fn arrangement(&self) -> Arrangement {
        self.arrangement
    }

    /// The spacing between visible children, and between a wrap's rows.
    pub fn spacing(&self) -> f32 {
        self.spacing
    }

    /// Whether a row aligns each child to its top edge (`Child::row_top`)
    /// rather than centring it on the row's height.
    pub fn top_aligned(&self) -> bool {
        self.top_aligned
    }
}

/// A component family's forms (`Child::forms`): the first form, which
/// holds from `Preferred`, and the later ones, each from its threshold.
///
/// The first form is a field of its own, so the form selected at a level
/// always exists: it is the last later form whose threshold the level has
/// reached, or else the first. Forms built from thresholds that do not start
/// at `Preferred` or do not strictly increase make an invalid child
/// (`Child::invalid_unless`), which is never measured or planned, so the
/// selection over such thresholds only decides where that child is hidden.
pub struct Forms<'a, H: Host> {
    first: Child<'a, H>,
    later: Vec<(Level, Child<'a, H>)>,
}

impl<'a, H: Host> Forms<'a, H> {
    /// The form that stands for the family at `level`.
    pub fn select(&self, level: Level) -> &Child<'a, H> {
        self.later
            .iter()
            .rev()
            .find(|(threshold, _)| *threshold <= level)
            .map_or(&self.first, |(_, form)| form)
    }
}

/// One stage of a part's own stage list ([`OwnRoot`]): a part, and the
/// level it is planned at.
///
/// A stage either names its level (`OwnStage::at`) or takes the level the
/// holder gives the list (`OwnStage::given`). Those are the only two ways
/// to make one, so a stage always has a level to be planned at.
pub struct OwnStage<'a, H: Host> {
    /// The level the stage names, or none: the level given to the list.
    level: Option<Level>,
    part: Child<'a, H>,
}

impl<'a, H: Host> OwnStage<'a, H> {
    /// A stage planned at `level`, whatever level the holder is at.
    pub fn at(level: Level, part: Child<'a, H>) -> Self {
        Self {
            level: Some(level),
            part,
        }
    }

    /// A stage planned at the level the holder gives the list.
    pub fn given(part: Child<'a, H>) -> Self {
        Self { level: None, part }
    }

    /// The level this stage is planned at when the list is given `given`.
    pub fn level(&self, given: Level) -> Level {
        self.level.unwrap_or(given)
    }

    /// The stage's part.
    pub fn part(&self) -> &Child<'a, H> {
        &self.part
    }

    /// The stage's measurement when the list is given `level`, and its
    /// least width from it: the width below which the stage does not fit,
    /// as a stage is checked against a room when it is planned
    /// (`WidthCapacity::least`). `room` is the room beside the list.
    fn measure(&self, level: Level, context: &H::Context, room: Sides) -> (Measured, f32) {
        let measured = self.part.measured_in(self.level(level), context, room);
        (measured, self.part.width_capacity(measured).least())
    }
}

/// An own root (`Child::own_root`): a stage list placed as a part of its
/// holder's tree. It shows one of its stages, chosen by the width the part
/// is given and by nothing else: the first, in order, that fits that width.
///
/// It is for a part whose choice depends only on the room it is given (a
/// setting row with its control beside or below its label, a toolbar). A
/// choice that takes room from a neighbour, or that trades height, belongs
/// to the stage list of the part that holds both.
///
/// **A list cannot lack a stage.** The last stage is a field of its own:
/// the stage that is to fit the smallest room the part can be given is
/// named where the list is written, and there is no list that shows
/// nothing. The stages are numbered in their order from 0, the last one
/// last.
///
/// **Measured**, the list prefers what its first stage prefers, and its
/// least width is the smaller of its first stage's least width and its
/// last stage's. So no least width is written beside the list, and a
/// measurement asks two stages whatever the length of the list (one, when
/// the list has one stage), each once.
///
/// That is the least width of the whole list when the list is *well
/// formed*: each stage's least width is below that of every stage before
/// it, so the last stage's is the smallest. A stage that is not narrower
/// than every earlier one can never be chosen, since whenever it fits an
/// earlier one fits first. Measuring does not check this, because it would
/// have to measure every stage; [`OwnRoot::never_chosen`] does, and
/// `Child::problems` calls it for every list in a tree, for a test or a
/// debugging view. A list whose last stage is wider than a
/// stage between declares a floor above the width it could work in, and
/// its holder never gives it the narrower widths. A list whose last stage
/// is wider than its first is still a valid part: it never goes below what
/// its first stage can take, it shows its first stage wherever it fits,
/// and the last stage is never reached. That happens without a mistake in
/// the stages themselves when they are measured at different levels: a
/// first stage at the level given and a last stage that names `Strong`,
/// held at `AllPermitted`, where the first is the narrower of the two.
/// `never_chosen` at that level reports the last stage.
///
/// Its minimum height is its first stage's: the height it has in unbounded
/// width, as a paragraph's measured height is the height of its one line.
/// It comes from the first stage because a measurement's minimum may not
/// exceed its preferred size, which is the first stage's, and a last stage
/// is usually the tallest. It is not a floor at the width the part is
/// given: as a paragraph's height depends on its width, so does this
/// part's, through the stage that width selects, and the height that is a
/// floor is the planned one (`Plan::minimum_height`).
///
/// **Planned** in a width, it takes the first stage that fits that width
/// with unbounded height, and its height is that stage's height there. A
/// stage is planned as a root list's stage is (`Child::root_across`), where
/// a part with parts to set out takes the width; a stage whose part is
/// centred (`Child::centre_width`) is planned as the only child of a
/// column is, as wide as it is itself, and stands in the middle of the
/// width. That height is a floor, as an ordinary leaf's is: the part is
/// never offered less, and if it does not fit the height available, that is
/// a failure for the holder's list to act on. It never takes a later stage
/// because an earlier one was too tall. When no stage fits the width, the
/// failure is the last stage's, the one meant to fit, one step into the
/// list.
///
/// **A stage does not hide.** What hides is the list, or parts inside a
/// stage: to hide the list at a level, hide the own root
/// (`Child::hidden_when` on the part `Child::own_root` returns). The part
/// also counts as hidden, and takes no slot and no gap in its holder, when
/// every stage is hidden at its level. A list in which some stage is hidden
/// at its level while another shows is invalid input at that level,
/// whichever stage it is, the first, the last or one between: the list has
/// no valid measurement there, and every plan that holds it fails with
/// `AllocationError::InvalidInput`, as for a bad leaf measurement. So no
/// stage is ever chosen to show nothing. A stage counts as hidden as any
/// part does (`Child::is_hidden`): it is declared hidden, or everything it
/// holds is. That is read from what the parts declare and asks no leaf its
/// size, so the check costs no measurement, of a stage between the first
/// and the last no more than of the others. [`OwnRoot::partly_hidden`]
/// says which stages make a list invalid, and `Child::problems` reports
/// them for every list in a tree.
///
/// **Its height cannot be squeezed.** The height the part is planned at is
/// its floor, so its holder never shares a shortage of height with it,
/// whatever its stage holds. A scroller, or a leaf that takes a range of
/// heights, placed in a column gives up height in a short room; the same
/// part inside a stage does not. One that grows in height starts from its
/// floor (`Child::boundary`), so the stage is short and the list, when it
/// grows, gives it the room. One that does not grow in height makes the
/// stage as tall as its content, up to no limit, and in a room shorter
/// than that the holder's stage does not fit.
///
/// **Growing in height.** A list that grows in height (`Child::grow_height`,
/// or growth a frame or forms round it pass it) and is given more height
/// than its chosen stage took plans that stage along the room it has
/// (`Child::plan_along`), so that what grows inside the stage takes the
/// room. The stage is already chosen, and what its width decided is not
/// planned again: the height changes no choice.
///
/// **The record of the choice.** The plan has one placement, whose index
/// is the chosen stage's number ([`Placed::index`](crate::Placed::index)),
/// at the part's top left corner, or further across for a centred stage
/// narrower than the part. So the plan itself says which stage was
/// chosen, a host draws that one, and nothing is chosen a second time. A
/// failure's path and a walk's path take the same number as their step into
/// the list, and below a stage that names a level the level is that
/// stage's (`Child::part_at`, `Child::walk`).
///
/// A setting row: its control beside its label, or else below it.
///
/// ```
/// use household_layout::{Child, Host, Structure, Level, Offer, OwnStage, Sides, Size};
///
/// /// A box of one size, whatever it is offered.
/// struct Boxes;
///
/// impl Host for Boxes {
///     type Leaf = Size;
///     type Context = ();
///     type Note = ();
///     type Chrome = ();
///
///     fn size(leaf: &Size, _: Level, _: &(), _: Offer) -> Size {
///         *leaf
///     }
/// }
///
/// let label = || Child::<Boxes>::leaf(Size::new(200.0, 20.0));
/// let control = || Child::<Boxes>::leaf(Size::new(80.0, 30.0));
/// let row = Child::own_root(
///     vec![OwnStage::given(Child::row(vec![label(), control()], 8.0))],
///     // The stage that must fit.
///     OwnStage::given(Child::column(vec![label(), control()], 8.0)),
/// );
///
/// // It prefers its first stage, and can go as narrow as its last.
/// let measured = row.query(Level::Preferred, &());
/// assert_eq!(measured.preferred, Size::new(288.0, 30.0));
/// assert_eq!(measured.minimum.width, 200.0);
///
/// // 288 wide or more, the control is beside the label; the plan records
/// // stage 0, and the part is as wide as its room and as high as the stage.
/// let wide = row.query_at(Level::Preferred, &(), Size::new(300.0, 500.0)).unwrap();
/// assert_eq!(wide.children()[0].index(), 0);
/// assert_eq!(wide.size(), Size::new(300.0, 30.0));
///
/// // Narrower, it is below: stage 1, 20 + 8 + 30 high.
/// let narrow = row.query_at(Level::Preferred, &(), Size::new(250.0, 500.0)).unwrap();
/// assert_eq!(narrow.children()[0].index(), 1);
/// assert_eq!(narrow.size(), Size::new(250.0, 58.0));
///
/// // Height takes no part in the choice: in a room 300 wide and 40 high
/// // the first stage is still the one chosen, and it fits.
/// let short = row.query_at(Level::Preferred, &(), Size::new(300.0, 40.0)).unwrap();
/// assert_eq!(short.children()[0].index(), 0);
///
/// // Every stage is narrower than the ones before it.
/// let Structure::OwnRoot(list) = row.structure() else { unreachable!() };
/// // (`Sides::NONE`: nothing of it may hang over its room.)
/// assert!(list.never_chosen(Level::Preferred, &(), Sides::NONE).is_empty());
/// // And the tree has none of the mistakes `problems` looks for.
/// assert!(row.problems(Level::Preferred, &(), Size::new(300.0, 500.0)).is_empty());
/// ```
pub struct OwnRoot<'a, H: Host> {
    earlier: Vec<OwnStage<'a, H>>,
    last: OwnStage<'a, H>,
}

impl<'a, H: Host> OwnRoot<'a, H> {
    /// The stages in their order, the last one last.
    pub fn stages(&self) -> impl Iterator<Item = &OwnStage<'a, H>> {
        self.earlier.iter().chain(std::iter::once(&self.last))
    }

    /// The stage numbered `index`, if the list has one.
    pub fn stage(&self, index: usize) -> Option<&OwnStage<'a, H>> {
        if index == self.earlier.len() {
            Some(&self.last)
        } else {
            self.earlier.get(index)
        }
    }

    /// What the list measures when it is given `level`: what its first
    /// stage prefers, with that stage's minimum height, and the smaller of
    /// its first and its last stage's least widths. The stages between are not asked, and a list
    /// of one stage asks that stage once. A list with a stage hidden while
    /// another shows has no valid measurement ([`OwnRoot`], "a stage does
    /// not hide"), and no stage of it is asked.
    pub(crate) fn measure(&self, level: Level, context: &H::Context, room: Sides) -> Measured {
        if self.is_partly_hidden(level) {
            return Measured::INVALID;
        }
        let (last, last_least) = self.last.measure(level, context, room);
        let (first, least) = match self.earlier.first() {
            Some(first) => {
                let (first, first_least) = first.measure(level, context, room);
                // The smaller of the two, so that the least width is never
                // above the preferred width, which is the first stage's.
                // A least width that is not a number stays one (`f32::min`
                // would drop it).
                let least = if first_least.is_nan() || last_least.is_nan() {
                    f32::NAN
                } else {
                    first_least.min(last_least)
                };
                (first, least)
            }
            None => (last, last_least),
        };
        Measured {
            preferred: first.preferred,
            minimum: Size::new(least, first.minimum.height),
        }
    }

    /// Whether some stage is hidden at its level while another shows, when
    /// the list is given `level`: invalid input ([`OwnRoot`]). It reads
    /// what the parts declare (`Child::is_hidden`, which is given no
    /// context and so cannot ask a leaf its size).
    pub(crate) fn is_partly_hidden(&self, level: Level) -> bool {
        let hidden = |stage: &OwnStage<'a, H>| stage.part.is_hidden(stage.level(level));
        self.stages().any(hidden) && !self.stages().all(hidden)
    }

    /// Each stage's least width when the list is given `level`, in order.
    /// Every stage is measured, which measuring the list does not do.
    fn least_widths(&self, level: Level, context: &H::Context, room: Sides) -> Vec<f32> {
        self.stages()
            .map(|stage| stage.measure(level, context, room).1)
            .collect()
    }

    /// Why the list is invalid input when it is given `level`: the numbers
    /// of the stages hidden at their level while another stage shows
    /// ([`OwnRoot`], "a stage does not hide"). Empty for a valid list: when
    /// no stage is hidden, and when every stage is, which hides the list.
    /// For tests and debugging views, as `never_chosen` is, to name the
    /// stages behind an `AllocationError::InvalidInput`: it asks no leaf
    /// anything. Measuring and planning refuse such a list themselves and
    /// do not call this.
    pub fn partly_hidden(&self, level: Level) -> Vec<usize> {
        let hidden: Vec<usize> = self
            .stages()
            .enumerate()
            .filter(|(_, stage)| stage.part.is_hidden(stage.level(level)))
            .map(|(index, _)| index)
            .collect();
        if hidden.len() > self.earlier.len() {
            // Every stage: the list is hidden.
            Vec::new()
        } else {
            hidden
        }
    }

    /// The numbers of the stages that can never be chosen when the list is
    /// given `level`: those whose least width is not below the least width
    /// of every stage before them, so that an earlier stage fits whenever
    /// they do. Empty for a well-formed list.
    ///
    /// `room` is the room beside the list (`Child::room_inside`), as a stage's
    /// width is of what is seen of it: with none the stages have their boxes'.
    ///
    /// A check for tests and debugging views: it measures every stage, and
    /// nothing in measuring or planning calls it. For a list that is partly
    /// hidden at the level the answer means nothing, since a hidden stage
    /// has no width; `Child::problems`, which is the check to call on a
    /// whole tree, reports that instead.
    pub fn never_chosen(&self, level: Level, context: &H::Context, room: Sides) -> Vec<usize> {
        let mut narrowest = f32::INFINITY;
        let mut unreachable = Vec::new();
        for (index, least) in self
            .least_widths(level, context, room)
            .into_iter()
            .enumerate()
        {
            if least < narrowest {
                narrowest = least;
            } else {
                unreachable.push(index);
            }
        }
        unreachable
    }
}

/// What a child is: exactly one of six structures, each holding only what that
/// structure needs.
///
/// - `Leaf`: the host's leaf and how it takes height (`Leaf`). The engine
///   knows the leaf only through the host's one question (`Host::size`),
///   which it asks both for disposable measurements and for the plan it
///   keeps (`Child::leaf`, `Child::ranged_leaf`).
/// - `Composition`: immediate children in a row, column or wrap, planned
///   together (`Child::row`, `Child::row_top`, `Child::column`,
///   `Child::wrap`, and the wrappers `Child::fill_width` and
///   `Child::fixed_dimensions`, which put one child in a column).
/// - `Frame`: a fixed padding round one child, drawn by the host's chrome
///   (`Child::frame`).
/// - `Forms`: a component family's own alternatives, one per level threshold;
///   the form selected at a level is planned and drawn in the family's
///   place (`Child::forms`).
/// - `OwnRoot`: the part's own stage list, of which the first stage that
///   fits the width the part is given is planned and drawn in the part's
///   place (`Child::own_root`).
/// - `Scroller`: one part shown in a box that may be shorter than the part
///   along one way, in which the part scrolls (`Child::scroller`).
///
/// Every question whose answer depends on the structure (is it hidden, how is it
/// measured, how is it planned, and in the host how it is drawn) is one
/// `match` on this enum with no wildcard arm, so a new structure cannot compile
/// until each of those questions has an answer for it. A child cannot be two
/// structures at once, and only a leaf has a host's leaf: nothing has to check
/// which optional part is set, and no placeholder leaf stands in for the
/// structures without one.
pub enum Structure<'a, H: Host> {
    Leaf(Leaf<'a, H>),
    Composition(Rc<Composition<'a, H>>),
    Frame(Rc<Frame<'a, H>>),
    Forms(Rc<Forms<'a, H>>),
    OwnRoot(Rc<OwnRoot<'a, H>>),
    Scroller(Rc<Scroller<'a, H>>),
}

/// What `reach` says at each level.
fn kept(reach: impl Fn(Level) -> Reach) -> Rc<Reaches> {
    Rc::new(Level::ALL.map(reach))
}

impl<H: Host> Structure<'_, H> {
    /// Whether all that a part made of this holds is hidden, at each level: of a
    /// leaf nothing is.
    fn holds_nothing(&self) -> AtLevels<bool> {
        Level::ALL.map(|level| match self {
            Self::Leaf(_) => false,
            Self::Composition(composition) => composition
                .children
                .iter()
                .all(|child| child.is_hidden(level)),
            Self::Frame(frame) => frame.content.is_hidden(level),
            Self::Scroller(scroller) => scroller.content.is_hidden(level),
            Self::Forms(forms) => forms.select(level).is_hidden(level),
            Self::OwnRoot(own) => own
                .stages()
                .all(|stage| stage.part.is_hidden(stage.level(level))),
        })
    }

    /// How far a part made of this would reach past what is seen of it
    /// (`crate::overhang` has the table), from its parts, which know it of
    /// themselves: none where nothing in it reaches anywhere. A leaf's builder
    /// says it (`Child::seen_within`).
    fn reaches(&self) -> Option<Rc<Reaches>> {
        match self {
            Self::Leaf(_) => None,
            Self::Composition(composition) => {
                let children = &composition.children;
                children.iter().any(Child::may_reach).then(|| {
                    kept(|level| {
                        let mut reaches = children
                            .iter()
                            .filter(|child| !child.is_hidden(level))
                            .map(|child| child.reach(level));
                        match composition.arrangement {
                            Arrangement::Row => {
                                let first = reaches.next().unwrap_or_default();
                                Reach {
                                    start: first.start,
                                    end: reaches.last().unwrap_or(first).end,
                                }
                            }
                            Arrangement::Column | Arrangement::Wrap => {
                                reaches.fold(Reach::default(), Reach::most)
                            }
                        }
                    })
                })
            }
            Self::Frame(frame) => frame
                .content
                .may_reach()
                .then(|| kept(|level| frame.content.reach(level).past(frame.padding.sides()))),
            Self::Forms(forms) => {
                let mut later = forms.later.iter();
                (forms.first.may_reach() || later.any(|(_, form)| form.may_reach()))
                    .then(|| kept(|level| forms.select(level).reach(level)))
            }
            Self::OwnRoot(own) => own.stages().any(|stage| stage.part.may_reach()).then(|| {
                kept(|level| {
                    own.stages()
                        .map(|stage| stage.part.reach(stage.level(level)))
                        .fold(Reach::default(), Reach::most)
                })
            }),
            Self::Scroller(scroller) => match scroller.way {
                Way::Down => scroller
                    .content
                    .may_reach()
                    .then(|| kept(|level| scroller.content.reach(level).scrolled())),
                // Its edge is where its content is cut
                Way::Sideways => None,
            },
        }
    }
}

/// The host's leaf, and how it takes height.
pub struct Leaf<'a, H: Host> {
    pub(crate) content: H::Leaf,
    pub(crate) height: LeafHeight<'a, H>,
}

impl<'a, H: Host> Leaf<'a, H> {
    /// The host's leaf, as the host built it.
    pub fn content(&self) -> &H::Leaf {
        &self.content
    }

    /// How the leaf takes height.
    pub fn height(&self) -> &LeafHeight<'a, H> {
        &self.height
    }
}

/// A leaf's floor of size, measured by the caller with the host's context:
/// its least width and its floor of height when it is as wide as the third
/// argument. That width is unbounded when the leaf is measured (the floor
/// when it is as wide as it likes, which is what sharing starts from) and
/// the width the leaf is given when it is planned (`Child::plan_across`
/// asks once, and the plan records the answer as its floor). A floor that
/// does not depend on the width does not read it.
///
/// Of the answer in a width planning reads the height only: it checks that
/// the answer is a size and records the height as the plan's floor. The
/// least width that counts is the one measuring was given, with no width,
/// which is what the leaf's holder allocated its width by; the least
/// width answered in a width is not compared with that width.
pub type MinimumQuery<'a, H> = Rc<dyn Fn(Level, &<H as Host>::Context, f32) -> Size + 'a>;

/// How a leaf takes height: the engine's rule for height, declared where it
/// applies.
///
/// A leaf's height is measured at the width it is allocated, with unbounded
/// room, and that height is a hard floor: offered less, the leaf does not
/// fit. Only a leaf that takes a range of heights is offered a finite
/// height, and only down to the floor it declares. The reason is that a
/// leaf laid out in less height than it needs is clipped, and a clipped
/// height must never pass for a fit; a leaf that takes a range of heights
/// is one built to work in less height (a native viewport scrolls), and
/// says how little.
///
/// A column shares a shortage of height only among the parts whose plans
/// record a floor below their height, which only such a leaf's plan, or a
/// plan containing one, does; a wrap does the same between its rows
/// (`Composition::plan_along`).
///
/// Along each axis in which such a leaf declares growth it is a boundary:
/// its size there is its floor and the room, and its content is not asked
/// (`Child::boundary`).
///
/// household-widgets declares such a leaf as a scrolling viewport
/// (`scroll_child`, `scroll_child_with_minimum`), because that is how the
/// apps declare their scrolling areas; what it declares is a leaf that
/// takes a range of heights (`Child::ranged_leaf`).
pub enum LeafHeight<'a, H: Host> {
    /// An ordinary leaf: its measured height is a floor, and the leaf is
    /// planned at exactly that height (`Child::leaf`).
    Floor,
    /// A leaf that works at any height from its floor up, and is offered
    /// one in that range. `minimum` is its floor at a width, measured by
    /// the caller with the same context as the leaf (`Child::ranged_leaf`,
    /// [`MinimumQuery`]).
    Range { minimum: MinimumQuery<'a, H> },
}

// Written by hand: the floor is an `Rc`, and a derived `Clone` would ask
// for `H: Clone`.
impl<H: Host> Clone for LeafHeight<'_, H> {
    fn clone(&self) -> Self {
        match self {
            Self::Floor => Self::Floor,
            Self::Range { minimum } => Self::Range {
                minimum: minimum.clone(),
            },
        }
    }
}

// Written by hand, as for `Structure`: a derived `Clone` would ask for
// `H: Clone`; the host's leaf is cloned as the host clones it.
impl<H: Host> Clone for Leaf<'_, H>
where
    H::Leaf: Clone,
{
    fn clone(&self) -> Self {
        Self {
            content: self.content.clone(),
            height: self.height.clone(),
        }
    }
}

// Written by hand, as for `Child`: every variant but the leaf holds an
// `Rc`, so a clone shares the prepared parts and needs no `H: Clone`.
impl<H: Host> Clone for Structure<'_, H>
where
    H::Leaf: Clone,
{
    fn clone(&self) -> Self {
        match self {
            Self::Leaf(leaf) => Self::Leaf(leaf.clone()),
            Self::Composition(composition) => Self::Composition(composition.clone()),
            Self::Frame(frame) => Self::Frame(frame.clone()),
            Self::Forms(forms) => Self::Forms(forms.clone()),
            Self::OwnRoot(own) => Self::OwnRoot(own.clone()),
            Self::Scroller(scroller) => Self::Scroller(scroller.clone()),
        }
    }
}

/// Which of a child's dimensions are fixed (`Child::fixed_dimensions`).
///
/// The numbers a caller gives are not kept here: they go into the child's
/// measurement (`Adjustment::FixedDimensions`), which raises each to the
/// content's minimum. What the planner fixes is the child's measured minimum
/// in each fixed dimension, every adjustment included, and it obtains those
/// sizes in one step (`Fixed::sizes`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fixed {
    pub width: bool,
    pub height: bool,
}

/// The size of each fixed dimension at one level; `None` where the dimension
/// is not fixed.
#[derive(Clone, Copy)]
pub(crate) struct FixedSizes {
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
}

impl Fixed {
    /// The fixed sizes, taken from one measurement of the child, which is made
    /// only when a dimension is fixed.
    pub(crate) fn sizes(self, measure: impl FnOnce() -> Measured) -> FixedSizes {
        if !self.width && !self.height {
            return FixedSizes {
                width: None,
                height: None,
            };
        }
        let minimum = measure().minimum;
        FixedSizes {
            width: self.width.then_some(minimum.width),
            height: self.height.then_some(minimum.height),
        }
    }

    /// Whether either dimension is fixed.
    pub fn any(self) -> bool {
        self.width || self.height
    }
}

/// The axes along which a part is a boundary (`Child::boundary`): its size
/// there comes from its floor and the room, and what it holds is not asked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Boundary {
    pub width: bool,
    pub height: bool,
}

impl Boundary {
    /// Whether the part is a boundary along either axis.
    pub fn any(self) -> bool {
        self.width || self.height
    }
}

/// How a part takes part in sharing room with the parts beside it: the
/// plain numbers it declares, as it declared them (`Child::sharing`).
///
/// - `weight`: how readily it gives width up in a shortage
///   (`WidthCapacity::weight`); zero protects its preferred width. It says
///   nothing about height.
/// - `grow`: its share of a surplus of width, after shrinking has finished.
/// - `grow_height`: its share of a surplus of height in a column; forms
///   and a frame pass theirs on (`Child::grow_height_in_effect`).
/// - `reserve_width`: it takes the whole width its parent allocates, not
///   only the width its content needs (`Child::fill_width`).
/// - `fixed`: which of its dimensions are fixed (`Child::fixed_dimensions`).
/// - `cap`: the most width it has by its own wish (`Child::cap_width`);
///   infinite when it has none.
/// - `centred`: where it stands in width that its holder has left over
///   (`Child::centre_width`).
///
/// A copy: the builders are the only way to change what a part declares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharing {
    pub weight: f32,
    pub grow: f32,
    pub grow_height: f32,
    pub reserve_width: bool,
    pub fixed: Fixed,
    pub cap: f32,
    pub centred: bool,
}

/// A queryable leaf or composite. Only the root selects a level. Composites
/// forward that exact level; outward weights never replace internal weights.
///
/// A child is its `structure` (what it is) together with what any structure may carry:
/// the adjustments to its measurement and the other declarations a caller
/// adds with the builder methods below (weights and growth, hiding), and the
/// host's note. Every child is built by `Child::new` from its structure alone,
/// with nothing else declared yet.
///
/// How a child is measured (`query`): a hidden child measures zero.
/// Otherwise its structure gives the unadjusted measurement (`base_measurement`),
/// and the adjustments the builders declared are applied to it one after
/// another in the order they were declared (`measure_adjusted`). The list
/// can be read to see what a child is; the order is the order of the calls,
/// and it matters, because each adjustment acts on what the ones before it
/// left (see `Adjustment` for an example). Last, whatever the order of the
/// calls, its floor and its cap of width are resolved together
/// (`between_floor_and_cap`).
pub struct Child<'a, H: Host> {
    pub(crate) structure: Structure<'a, H>,
    pub(crate) adjustments: Vec<Adjustment<'a, H>>,
    pub(crate) hidden: Rc<dyn Fn(Level) -> bool + 'a>,
    pub(crate) sharing: Sharing,
    /// The floor of width it declares (`shrinks_to`); none where it
    /// declares none.
    pub(crate) floor: Option<Floor<'a, H>>,
    /// A builder was given a number it cannot use (`invalid_unless`).
    pub(crate) invalid: bool,
    /// Whether all it holds is hidden, at each level. What is in a part does not
    /// change once it is in it, so this is worked out from them once, where the
    /// part is made, and not at each question.
    pub(crate) holds_nothing: AtLevels<bool>,
    /// How far this part's box would reach past what is seen of it, at each
    /// level, worked out once as `holds_nothing` is: none where nothing in it
    /// reaches anywhere, and then the room beside it is of no use to it.
    pub(crate) reaches: Option<Rc<Reaches>>,
    pub(crate) note: H::Note,
}

/// One for each of the levels, in their order.
pub(crate) type AtLevels<T> = [T; Level::ALL.len()];

/// How far a part would reach, at each level.
pub(crate) type Reaches = AtLevels<Reach>;

/// A part's declared floor of width, asked with the host's context
/// (`Child::shrinks_to`).
pub(crate) type Floor<'a, H> = Rc<dyn Fn(Level, &<H as Host>::Context) -> f32 + 'a>;

/// Whether a number a caller gives as a length, a weight or a growth factor
/// can be used: finite and not negative.
pub fn is_amount(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

impl<H: Host> Clone for Child<'_, H>
where
    H::Leaf: Clone,
    H::Note: Clone,
{
    fn clone(&self) -> Self {
        Self {
            structure: self.structure.clone(),
            adjustments: self.adjustments.clone(),
            hidden: self.hidden.clone(),
            sharing: self.sharing,
            floor: self.floor.clone(),
            invalid: self.invalid,
            holds_nothing: self.holds_nothing,
            reaches: self.reaches.clone(),
            note: self.note.clone(),
        }
    }
}

impl<'a, H: Host> Child<'a, H> {
    /// What this child is.
    pub fn structure(&self) -> &Structure<'a, H> {
        &self.structure
    }

    /// What the host keeps on this child.
    pub fn note(&self) -> &H::Note {
        &self.note
    }

    /// What the host keeps on this child, to change it. Nothing the engine
    /// plans with is in it.
    pub fn note_mut(&mut self) -> &mut H::Note {
        &mut self.note
    }

    /// How this child takes part in sharing room, as declared.
    pub fn sharing(&self) -> Sharing {
        self.sharing
    }

    /// The axes along which this child is a boundary: its size there comes
    /// from its floor and the room, and what it holds is not asked.
    ///
    /// - A leaf that takes a range of heights (`LeafHeight::Range`), called
    ///   a ranged leaf below: the axes in which it declares growth, `grow`
    ///   for its width and `grow_height` for its height.
    /// - A scroller (`Child::scroller`): the way it scrolls, where it
    ///   declares growth that way. Across its way it is as its content,
    ///   and never a boundary ([`Scroller`]).
    /// - Any other child: neither.
    ///
    /// A child whose measurement was replaced (`with_measurement`) is a
    /// boundary along neither axis. A replaced measurement is the
    /// measurement, on both axes, so such a ranged leaf starts from its
    /// replacement and not from its floor, its content is not asked what
    /// it needs along either axis, and it is planned within its
    /// replacement's height (all the room, where it grows in height) as
    /// one that does not grow is.
    ///
    /// The rest of this is about a ranged leaf, whose content is one
    /// native view that the engine can only ask its size. A scroller's
    /// content is a part of the tree and is planned with it; how a
    /// scroller is measured and planned is in its module ([`Scroller`]).
    ///
    /// A ranged leaf shows content of any size in whatever room it has, so
    /// where it grows, its content's size says nothing about its own:
    ///
    /// - **Along an axis in which it grows,** its size is its floor and the
    ///   room. It measures its floor, so it starts from its floor when spare
    ///   room is shared, and it is planned at the size it is given. Its content
    ///   is not asked about that axis: what is inside it is not measured to
    ///   place it. With no room to grow into (a column with no limit on its
    ///   height, a holder that does not grow itself), it stays at its floor.
    /// - **Along an axis in which it does not grow,** it prefers its
    ///   content's size, up to the room and never below its floor: a menu
    ///   that is as tall as its rows until the window is too short, and
    ///   scrolls from there.
    ///
    /// What is asked of the content (`Host::size`), by the axes in which the
    /// leaf grows:
    ///
    /// | Grows in | Asked of its content |
    /// |---|---|
    /// | neither | its size in unbounded room; then its size in the width it is given, at the height it would take with no room to limit it; and once more at the height it is given, where that is another |
    /// | width only | the height it needs at the width the leaf is given |
    /// | height only | its size in unbounded room, of which the width is used |
    /// | both | nothing |
    ///
    /// Only the leaf's own declaration counts, not a growth in height that
    /// forms or a frame round it pass it (`grow_height_in_effect`): the leaf is
    /// measured before anything is passed. Such a leaf is measured by its
    /// content and still given the room.
    ///
    /// **What planning no longer checks.** A boundary is planned at the size
    /// it is given, and its view is not asked whether it fits that size:
    /// not along the axis in which it grows, and, for one that grows in
    /// height only, not at the width it is allocated either (its width is
    /// asked once, in unbounded room). A view that does not fit is found
    /// when it is shown, where the host verifies it and refuses the stage
    /// (household-widgets' `render`). What the view may be there is in the
    /// plan (`Plan::leaf_sizes`): smaller than its box along an axis on
    /// which it was not asked, never larger, and held to its answer where
    /// it was asked.
    ///
    /// **In a pop-up.** A pop-up's part is planned no wider than it prefers
    /// unless the attachment fills its width (`attach`), and a ranged leaf that
    /// grows in width prefers its floor. So one placed directly in a pop-up is
    /// as wide as its floor there: give it a floor of the width it should have,
    /// or let the attachment fill the width. Growth in height alone is not
    /// affected.
    ///
    /// **A ranged leaf that grows needs room to grow into.** Its holder must
    /// have spare room to share, all the way up: a column that grows itself, in
    /// a root that fills its window. Otherwise it sits at its floor, and
    /// nothing in planning says so. `Child::boundaries_at_floor` reports such
    /// leaves in a plan, and scrollers that hide content at their floor, and
    /// `Child::problems` in a tree and a room.
    ///
    /// A label beside a ranged leaf, in a row 868 wide with a gap of 8. The
    /// label prefers 360 and can narrow to 160; the leaf's floor is 300 × 80
    /// and its content is 900 × 2000.
    ///
    /// ```
    /// use household_layout::{Child, Host, Level, Offer, Size};
    ///
    /// /// A leaf of one size that takes less width or height when the room
    /// /// has less, as a scrolling view does.
    /// struct Views;
    ///
    /// impl Host for Views {
    ///     type Leaf = Size;
    ///     type Context = ();
    ///     type Note = ();
    ///     type Chrome = ();
    ///
    ///     fn size(leaf: &Size, _: Level, _: &(), offer: Offer) -> Size {
    ///         match offer {
    ///             Offer::NeededHeight(room) => Size::new(leaf.width.min(room.width), leaf.height),
    ///             Offer::OfferedHeight(room) => {
    ///                 Size::new(leaf.width.min(room.width), leaf.height.min(room.height))
    ///             }
    ///         }
    ///     }
    /// }
    ///
    /// let label = || {
    ///     Child::<Views>::leaf(Size::new(360.0, 20.0)).minimum_width(|_, _| 160.0)
    /// };
    /// let ranged = || {
    ///     Child::<Views>::ranged_leaf(Size::new(900.0, 2000.0), |_, _, _| Size::new(300.0, 80.0))
    /// };
    /// let widths = |row: &Child<Views>| {
    ///     let plan = row.query_at(Level::Preferred, &(), Size::new(868.0, 500.0)).unwrap();
    ///     let size = |index: usize| plan.children()[index].plan().size();
    ///     (size(0).width, size(1))
    /// };
    ///
    /// // The ranged leaf does not grow: it prefers its content's 900, and the
    /// // two share the shortage of 400 by how far each can narrow, 200 and
    /// // 600. The label is squeezed to 260.
    /// let row = Child::row(vec![label(), ranged()], 8.0);
    /// assert!(!ranged().boundary().any());
    /// assert_eq!(widths(&row), (260.0, Size::new(600.0, 500.0)));
    ///
    /// // The ranged leaf grows in width: it starts from its floor of 300, so
    /// // the label keeps its 360 and the leaf takes the 200 to spare.
    /// // In height it does not grow, so it still takes its content's
    /// // height, up to the room.
    /// let row = Child::row(vec![label(), ranged().grow(1.0)], 8.0);
    /// assert!(ranged().grow(1.0).boundary().width);
    /// assert_eq!(widths(&row), (360.0, Size::new(500.0, 500.0)));
    /// ```
    pub fn boundary(&self) -> Boundary {
        // A replaced measurement is always the first entry of the list
        // (`Adjustment::Replaced`).
        if matches!(self.adjustments.first(), Some(Adjustment::Replaced(_))) {
            return Boundary::default();
        }
        // By its own declaration: a part is a boundary before anything is
        // passed to it.
        let (grows, grows_in_height) = (self.sharing.grow > 0.0, self.sharing.grow_height > 0.0);
        match &self.structure {
            // A leaf that takes a range of heights: along each axis in
            // which it grows.
            Structure::Leaf(leaf) => match leaf.height {
                LeafHeight::Range { .. } => Boundary {
                    width: grows,
                    height: grows_in_height,
                },
                LeafHeight::Floor => Boundary::default(),
            },
            // A scroller: along its way, where it grows that way.
            Structure::Scroller(scroller) => {
                let along = scroller.grows_along(self.sharing.grow, self.sharing.grow_height);
                match scroller.way {
                    Way::Down => Boundary {
                        width: false,
                        height: along,
                    },
                    Way::Sideways => Boundary {
                        width: along,
                        height: false,
                    },
                }
            }
            Structure::Composition(_)
            | Structure::Frame(_)
            | Structure::Forms(_)
            | Structure::OwnRoot(_) => Boundary::default(),
        }
    }

    /// Mark this child invalid unless `valid`: the one way a child is marked
    /// invalid.
    ///
    /// An invalid child is one whose builder was given something it cannot
    /// use: a weight, growth factor, spacing, padding, spacer width, viewport
    /// floor or fixed dimension that is NaN, infinite or negative
    /// (`is_amount`), or forms whose thresholds do not start at `Preferred`
    /// or do not strictly increase. It is still built, it keeps the number it
    /// was given, and later builders keep the mark (it is never cleared, and
    /// the wrappers `fill_width` and `fixed_dimensions` take it on). A host
    /// marks a child itself for a number only it can check.
    ///
    /// An invalid child has no valid size. Measuring it (`query`) gives NaN
    /// in every dimension: that is the one place the mark becomes an invalid
    /// measurement, and every measurement that includes it is checked as any
    /// measurement is (`validate_measurement`). Planning it (`plan_across`)
    /// fails at once, so a plan cannot pass through it on a path that does
    /// not measure it first. Every query and plan that includes it therefore
    /// fails with `AllocationError::InvalidInput`, as for a bad leaf
    /// measurement: that stage does not fit, the next declared stage is
    /// tried, and with none left the caller's fallback shows. Where it is
    /// hidden at a level it takes no part there, as any hidden child, and the
    /// rest lays out.
    ///
    /// Not a panic, because these numbers come from drags and measurements
    /// while an app runs, and a user application must never go down for one.
    /// Not a clamp or a default, because a number the engine made usable
    /// would lay out something the caller never declared, and the mistake
    /// would never show. The bad number is kept rather than replaced, so a
    /// path that reached it would compute with it and fail at the engine's
    /// own checks, not succeed quietly.
    pub fn invalid_unless(mut self, valid: bool) -> Self {
        self.invalid |= !valid;
        self
    }

    /// Whether this child, planned as a root at `level`, takes the whole
    /// width it is given (`Child::root_across`). A part that does not is
    /// as wide as it prefers there, or as its growth makes it.
    ///
    /// A part takes the width where there is something to set out or to
    /// place in it:
    ///
    /// - a composition, whose children are set out in it, and an own root,
    ///   whose stage that width chooses: always;
    /// - a holder of one part (a frame, a scroller down): where that part
    ///   is centred (`Child::centre_width`), since the part is then placed
    ///   in the width and needs it to stand in the middle of, or where
    ///   that part itself takes the width;
    /// - a strip: never, since what scrolls sideways has no width left
    ///   over;
    /// - a family: where the form it selects does;
    /// - a leaf: never.
    ///
    /// So the word "centred" on the one part of a holder does something
    /// at a root whether or not the holder grows, as it does on a part of
    /// a column at a root.
    pub(crate) fn takes_the_whole_width(&self, level: Level) -> bool {
        // The rule for a holder of one part, written once for every such
        // holder.
        let for_its_one_part =
            |part: &Self| part.sharing.centred || part.takes_the_whole_width(level);
        match &self.structure {
            Structure::Leaf(_) => false,
            Structure::Composition(_) | Structure::OwnRoot(_) => true,
            Structure::Frame(frame) => for_its_one_part(&frame.content),
            Structure::Forms(forms) => forms.select(level).takes_the_whole_width(level),
            Structure::Scroller(scroller) => match scroller.way {
                Way::Down => for_its_one_part(&scroller.content),
                // What scrolls sideways has no width left over to set
                // anything out in.
                Way::Sideways => false,
            },
        }
    }

    /// This leaf's box reaches past what is seen of it, by `insets` at each
    /// level: it stands by what is seen, and the rest of its box hangs over the
    /// room beside it as far as there is any (`crate::overhang` has the rule).
    /// A side that is no length is nothing. A leaf that prefers to be narrower
    /// than what it says at the sides it has room at keeps its box, and hangs
    /// over nothing.
    ///
    /// It is a leaf's to say. What is made of parts reaches as far as they do,
    /// and this changes nothing on it.
    ///
    /// ```
    /// use household_layout::{Child, Edge, Host, Level, Offer, Padding, Sides, Size};
    ///
    /// struct Boxes;
    /// impl Host for Boxes {
    ///     type Leaf = Size;
    ///     type Context = ();
    ///     type Note = ();
    ///     type Chrome = ();
    ///     fn size(leaf: &Size, _: Level, _: &(), _: Offer) -> Size {
    ///         *leaf
    ///     }
    /// }
    ///
    /// // A word in a box that nobody sees, 16 round it, in a card with 24.
    /// let word = Child::<Boxes>::leaf(Size::new(100.0, 32.0)).seen_within(|_| Sides::both(16.0));
    /// let padding = Padding { left: 24.0, right: 24.0, ..Padding::default() };
    /// let card = Child::frame(word, padding, (), Edge::Seen);
    /// let plan = card.query_at(Level::Preferred, &(), Size::new(400.0, 400.0)).unwrap();
    /// // The word begins where the padding ends, and its box 16 before that.
    /// assert_eq!(plan.children()[0].position().x, 8.0);
    /// assert_eq!(plan.children()[0].plan().size().width, 100.0);
    /// // The card is as wide as the word and its padding.
    /// assert_eq!(plan.size().width, 68.0 + 48.0);
    /// ```
    pub fn seen_within(mut self, insets: impl Fn(Level) -> Sides) -> Self {
        if matches!(self.structure, Structure::Leaf(_)) {
            let reaches = kept(|level| Reach::of(insets(level).lengths()));
            let is_nowhere = reaches.iter().all(|reach| reach.sides().is_none());
            self.reaches = (!is_nowhere).then_some(reaches);
        }
        self
    }

    /// The edge of this part's box is seen, as something is painted in it:
    /// nothing in it hangs over the room beside it. What is inside a frame
    /// still hangs over the frame's padding.
    pub fn with_a_seen_edge(mut self) -> Self {
        // What is in it can use what room it has inside, and is told of a bar
        if self.may_reach() {
            self.reaches = Some(kept(|_| Reach::default()));
        }
        self
    }

    /// How far this part's box would reach past what is seen of it at `level`,
    /// had it the room (`crate::overhang`).
    pub(crate) fn reach(&self, level: Level) -> Reach {
        match &self.reaches {
            Some(reaches) if !(self.hidden)(level) => {
                reaches.get(level as usize).copied().unwrap_or_default()
            }
            _ => Reach::default(),
        }
    }

    /// Whether something in this part reaches past what is seen of it at some
    /// level. No room is asked for or given where not.
    pub(crate) fn may_reach(&self) -> bool {
        self.reaches.is_some()
    }

    /// Whether this child takes no part at `level`: it is declared hidden
    /// there, or everything it holds is.
    pub fn is_hidden(&self, level: Level) -> bool {
        let holds_nothing = self.holds_nothing.get(level as usize);
        holds_nothing.copied().unwrap_or_default() || (self.hidden)(level)
    }

    /// How readily this child gives width up when its holder is short of
    /// it; zero protects its preferred width. It is about width only: in
    /// a column short of height every child that takes a range of heights
    /// gives height, whatever its weight.
    ///
    /// Finite and nonnegative; any other weight makes the child invalid
    /// (`invalid_unless`), as for `grow` and `grow_height`.
    pub fn weight(mut self, weight: f32) -> Self {
        self.sharing.weight = weight;
        self.invalid_unless(is_amount(weight))
    }

    /// Share surplus only after shrinking has finished. A leaf that takes a
    /// range of heights and grows in width is a boundary along its width
    /// (`boundary`).
    ///
    /// What grows is given the width, and a leaf, an own root, a frame and
    /// a scroller down are then that wide: the box of each is the width it
    /// took, whatever is in it (`Frame::plan_across`,
    /// `Scroller::plan_across`). A row, a column or a wrap sets its
    /// children out in the width and is as wide as they come out, so one
    /// that grows with no child that does is no wider for it;
    /// [`Child::fill_width`] is the word that reserves the width for such
    /// a one.
    pub fn grow(mut self, grow: f32) -> Self {
        self.sharing.grow = grow;
        self.invalid_unless(is_amount(grow))
    }

    /// The most width this part has by its own wish. It grows into a
    /// surplus up to `cap` and no further, and what it leaves goes to the
    /// other parts that grow (`allocate_with_growth_capped`). It prefers
    /// no more than `cap`, and a leaf can be no wider: a label that
    /// prefers 300, capped at 150, is 150 and is drawn in that, and is
    /// measured as high as it is there (`Child::query`). A leaf whose view
    /// cannot be as narrow as its cap is invalid, and
    /// `Problem::CapBelowLeast` reports it with the width it answers. A part
    /// made of parts is never narrower than its least width as measured
    /// and adjusted, so a cap below that gives way
    /// (`Problem::CapBelowLeast` reports it). That least width is what
    /// its parts need, unless the older `minimum_width` was said on the
    /// part, whose number then stands in its place.
    ///
    /// The cap is a declaration beside the floor (`shrinks_to`) and not a
    /// step of measuring: the two are resolved by one rule after every
    /// adjustment, whatever the order they were said in
    /// (`Child::between_floor_and_cap` has the rule). Said twice, the
    /// later stands. Not negative and a number, or the child is invalid
    /// (`invalid_unless`); infinite is no cap.
    pub fn cap_width(mut self, cap: f32) -> Self {
        self.sharing.cap = cap;
        self.invalid_unless(cap >= 0.0)
    }

    /// Squeezed no further than `floor`: the least width this part has
    /// when its holder is short of width. It is asked with the level and
    /// the host's context each time the part is measured, since a floor
    /// may be a length that needs them (so many characters, so many ems).
    ///
    /// A floor is never more than what the part prefers or than its cap
    /// (`cap_width`), and on a part made of parts it is never less than
    /// the part's least width as measured and adjusted: what its parts
    /// need, or the number an older `minimum_width` on the part put in
    /// its place, which stands as a need. On a leaf it takes the place of
    /// the least width the leaf says of itself, which for a plain leaf is
    /// its whole preferred width: that is what a floor on a label or a
    /// field is for. A floor that is no length (not finite, or negative)
    /// leaves the part with no measurement.
    ///
    /// It says how far the part is squeezed and not how readily
    /// (`weight`): a part of weight zero keeps its preferred width
    /// whatever its floor. Like the cap it is a declaration and not a
    /// step of measuring (`Child::between_floor_and_cap` has the one rule
    /// for both); said twice, the later stands. `minimum_width` is the
    /// older declaration of a least width, an adjustment, which raises the
    /// preferred width to the floor where a floor here gives way to it.
    /// The two meet differently on the two kinds of part, as said above:
    /// on a leaf this floor replaces the older one, and on a part made of
    /// parts the older one is a need that this floor does not go below.
    /// No part needs both, and the older one goes with its last caller.
    pub fn shrinks_to(mut self, floor: impl Fn(Level, &H::Context) -> f32 + 'a) -> Self {
        self.floor = Some(Rc::new(floor));
        self
    }

    /// Stand in the middle of the width its holder has left over, and not
    /// at the start of it. It changes nothing where the holder has no
    /// width left over, and it says nothing about height.
    ///
    /// A holder has width left over when no part takes it: every part that
    /// grows is at its cap (`cap_width`), or none grows. The room stays
    /// inside the holder, which is then as wide as it was given, and this
    /// says where the part stands in it:
    ///
    /// - **Across a column**, each part by itself: a part narrower than the
    ///   column stands at the left, and one that is centred stands in the
    ///   middle of the column's width.
    /// - **Along a row** (and along each row of a wrap), the parts
    ///   together: with no centred part they are packed from the left.
    ///   With some, half of the room left over goes before the first
    ///   centred part and half after the last, and the gaps between parts
    ///   are unchanged. So the parts before the first centred one stay at
    ///   the start, those after the last stand at the end, and those from
    ///   the first to the last stand together in the middle of what is
    ///   between.
    ///
    /// ```text
    /// room 900, gap 0, each part 100 wide; c is centred
    ///
    /// [c]         c at 400
    /// [c, c]      c at 350 and 450
    /// [c, b]      c at 350, b at 800
    /// [a, c, b]   a at 0, c at 400, b at 800
    /// ```
    ///
    /// Halves are not rounded, as nothing else here is: a row centres its
    /// parts on its height the same way.
    ///
    /// A frame's content and a stage of an own root are one part in their
    /// holder's width. A centred one is planned there as the only child of
    /// a column is: where any other is planned as a root is and stands at
    /// the start (`Child::root_across_alone`), it takes what its capacity,
    /// its growth and its cap give it, stands in the middle of the rest,
    /// and its holder spans the width (`Child::across_alone`).
    /// Such a holder, planned as a root, takes the whole room whether or
    /// not it grows, because it has a part to place in it
    /// (`Child::takes_the_whole_width`); under a column or in a row it is
    /// as wide as its holder allocates it, as any part is, and where that
    /// is no wider than its part there is nothing to stand in the middle
    /// of. A plan has no position, so planning a part as a root
    /// (`Child::query_at`) cannot place it: a centred stage at the root of
    /// a list is placed by the list (`choose_shown`, `Chosen::position`).
    ///
    /// ```
    /// use household_layout::{Child, Host, Level, Offer, Size};
    ///
    /// struct Boxes;
    /// impl Host for Boxes {
    ///     type Leaf = Size;
    ///     type Context = ();
    ///     type Note = ();
    ///     type Chrome = ();
    ///     fn size(leaf: &Size, _: Level, _: &(), _: Offer) -> Size {
    ///         *leaf
    ///     }
    /// }
    ///
    /// let part = || Child::<Boxes>::leaf(Size::new(100.0, 20.0));
    /// let row = Child::row(vec![part(), part().centre_width(), part()], 0.0);
    /// let plan = row.query_at(Level::Preferred, &(), Size::new(900.0, 500.0));
    /// let starts: Vec<f32> = plan
    ///     .iter()
    ///     .flat_map(|plan| plan.children())
    ///     .map(|placed| placed.position().x)
    ///     .collect();
    /// assert_eq!(starts, [0.0, 400.0, 800.0]);
    /// ```
    pub fn centre_width(mut self) -> Self {
        self.sharing.centred = true;
        self
    }

    /// Share surplus height in a column independently of width growth. A
    /// leaf keeps its measured height floor; a leaf that takes a range of
    /// heights expands, and is a boundary along its height (`boundary`): it
    /// starts from its floor, not from its content's height.
    pub fn grow_height(mut self, grow: f32) -> Self {
        self.sharing.grow_height = grow;
        self.invalid_unless(is_amount(grow))
    }

    /// Explicit component permission to omit this form. A hidden child takes
    /// no part: no slot, no gap. A part that holds this one asks as it is made,
    /// so the answer at a level is one and the same from there on.
    pub fn hidden_when(mut self, hidden: impl Fn(Level) -> bool + 'a) -> Self {
        self.hidden = Rc::new(hidden);
        self
    }

    /// Round the preferred and the minimum width up to whole pixels. A
    /// leaf whose preferred width that moves is asked its height at the
    /// whole width, as after every declaration that gives a leaf another
    /// width to prefer (`Child::query` has the rule): a text that was a
    /// fraction too narrow for its words on two lines has two lines at the
    /// pixel above. A width that is whole already is not moved, and
    /// nothing is asked.
    pub fn round_width_up(mut self) -> Self {
        self.adjustments.push(Adjustment::RoundWidthUp);
        self
    }

    /// Set the desired width independently of the measured useful minimum.
    /// A parent may allocate less down to that minimum; when the minimum is
    /// larger than the requested width it remains authoritative. Geometry is
    /// remeasured at the allocated width.
    pub fn preferred_width(self, width: f32) -> Self {
        self.preferred_width_with(move |_, _, _| width)
    }

    /// Derive a preferred width from the same prepared data and context as
    /// the component, without replacing its independently measured minimum.
    pub fn preferred_width_with(
        mut self,
        preferred: impl Fn(Level, &H::Context, Measured) -> f32 + 'a,
    ) -> Self {
        let preferred: PreferredWidth<'a, H> = Rc::new(preferred);
        self.adjustments.push(Adjustment::PreferredWidth(preferred));
        self
    }

    /// Declare a finite, nonnegative useful width floor. If the measured
    /// width is smaller (a leaf may measure zero), the preferred width is
    /// raised to the floor. A leaf with positive infinite width is measured
    /// at this declared floor; only a finite fitting result can use the
    /// floor as its initial preferred width. A leaf is measured again at its
    /// allocated width.
    pub fn minimum_width(self, minimum: impl Fn(Level, Size) -> f32 + 'a) -> Self {
        self.minimum_width_with(move |level, _, preferred| minimum(level, preferred))
    }

    /// A useful width floor measured with the query's context. The callback
    /// is pure and must capture the same data as this component's leaf.
    pub fn minimum_width_with(
        mut self,
        minimum: impl Fn(Level, &H::Context, Size) -> f32 + 'a,
    ) -> Self {
        let minimum: MinimumWidth<'a, H> = Rc::new(minimum);
        self.adjustments.push(Adjustment::MinimumWidth(minimum));
        self
    }

    /// Measure this child with `query` instead: what its structure measures and
    /// every adjustment declared so far no longer count, as the list shows by
    /// starting again from the replacement. Adjustments declared after this
    /// apply to the replacement. A leaf's view is not asked for the
    /// replacement, and is asked its height where a declaration after it
    /// gives the leaf another width to prefer (`Child::query` has the rule).
    ///
    /// A replacement with a number among its four that is not a number,
    /// or is negative, says that the part has no size, and the part
    /// measures as the one value for that whatever is declared after
    /// (`Child::query`, "No size is one value"). An unbounded width says
    /// that the part fills the width it is given.
    pub fn with_measurement(mut self, query: impl Fn(Level, &H::Context) -> Measured + 'a) -> Self {
        let query: SizeQuery<'a, H> = Rc::new(query);
        self.adjustments.clear();
        self.adjustments.push(Adjustment::Replaced(query));
        self
    }
}

/// The constructors, and the wrappers that make a new part: each new part
/// starts with the host's default note.
impl<'a, H: Host> Child<'a, H>
where
    H::Note: Default,
{
    /// The one place a child is built. The public constructors choose the
    /// structure, which also says how the child is measured and, for a leaf, how
    /// it takes height; everything a caller may declare afterwards starts
    /// here at its neutral value: no measuring adjustments, visible,
    /// weight 1 and no growth, no reserved or fixed dimensions, valid, and
    /// the host's default note.
    fn new(structure: Structure<'a, H>) -> Self {
        let (holds_nothing, reaches) = (structure.holds_nothing(), structure.reaches());
        Self {
            structure,
            adjustments: Vec::new(),
            hidden: Rc::new(|_| false),
            sharing: Sharing {
                weight: 1.0,
                grow: 0.0,
                grow_height: 0.0,
                reserve_width: false,
                fixed: Fixed::default(),
                cap: f32::INFINITY,
                centred: false,
            },
            floor: None,
            invalid: false,
            holds_nothing,
            reaches,
            note: H::Note::default(),
        }
    }

    /// A leaf whose height is a floor (`LeafHeight::Floor`).
    pub fn leaf(content: H::Leaf) -> Self {
        Self::new(Structure::Leaf(Leaf {
            content,
            height: LeafHeight::Floor,
        }))
    }

    /// A leaf that takes a range of heights, from the floor `minimum`
    /// measures up (`LeafHeight::Range`). `minimum` is given the width the
    /// leaf is as wide as: unbounded when it is measured, the width it is
    /// given when it is planned ([`MinimumQuery`]). If the leaf has no
    /// finite preferred dimension, its floor supplies it, once the leaf
    /// measured at its floor fits there.
    ///
    /// The floor first applies to the leaf's measurement
    /// (`Adjustment::ViewportFloor`), before anything declared on the child
    /// after.
    pub fn ranged_leaf(
        content: H::Leaf,
        minimum: impl Fn(Level, &H::Context, f32) -> Size + 'a,
    ) -> Self {
        let minimum: MinimumQuery<'a, H> = Rc::new(minimum);
        let mut child = Self::new(Structure::Leaf(Leaf {
            content,
            height: LeafHeight::Range { minimum },
        }));
        child.adjustments.push(Adjustment::ViewportFloor);
        child
    }

    /// A component family's own structured forms, inherited until the next
    /// threshold: `first` with its threshold, then the `later` ones. The
    /// first threshold must be Preferred and thresholds strictly increase.
    /// Every selected form receives the requested level, so an inherited
    /// composite still forwards Mild/Strong rules to its own immediate
    /// children. The returned child's outward weights are independent of the
    /// form's internals. Thresholds that break either rule make the child
    /// invalid (`invalid_unless`).
    ///
    /// To the rule for a leaf's height (`Child::query`) a family is a part
    /// made of parts, also where the form it shows is a leaf: a width
    /// declared on the family (a cap, a preferred width, the older least
    /// width) is not put to its form, whose view is asked only in a width
    /// declared on the form itself.
    pub fn forms(first: (Level, Self), later: Vec<(Level, Self)>) -> Self {
        let (first_threshold, first) = first;
        let increasing = later
            .iter()
            .try_fold(first_threshold, |previous, (threshold, _)| {
                (previous < *threshold).then_some(*threshold)
            })
            .is_some();
        Self::new(Structure::Forms(Rc::new(Forms { first, later })))
            .invalid_unless(first_threshold == Level::Preferred && increasing)
    }

    /// An own root: a stage list placed as a part. `earlier` in order, then
    /// `last`, the stage that is to fit the smallest room the part can be
    /// given. The part shows the first stage that fits the width it is
    /// given; each stage names its level or takes the holder's
    /// ([`OwnStage`]). What it measures, how it is planned and what its
    /// plan records are said on [`OwnRoot`].
    pub fn own_root(earlier: Vec<OwnStage<'a, H>>, last: OwnStage<'a, H>) -> Self {
        Self::new(Structure::OwnRoot(Rc::new(OwnRoot { earlier, last })))
    }

    /// Children side by side on one line, each centred on the row's height.
    pub fn row(children: Vec<Self>, spacing: f32) -> Self {
        Self::compose(children, spacing, Arrangement::Row)
    }

    /// A row with each immediate child aligned to its top edge.
    pub fn row_top(children: Vec<Self>, spacing: f32) -> Self {
        Self::compose_aligned(children, spacing, Arrangement::Row, true)
    }

    /// Children stacked from the top.
    pub fn column(children: Vec<Self>, spacing: f32) -> Self {
        Self::compose(children, spacing, Arrangement::Column)
    }

    /// Children in rows, a new row below when the next does not fit.
    pub fn wrap(children: Vec<Self>, spacing: f32) -> Self {
        Self::compose(children, spacing, Arrangement::Wrap)
    }

    fn compose(children: Vec<Self>, spacing: f32, arrangement: Arrangement) -> Self {
        Self::compose_aligned(children, spacing, arrangement, false)
    }

    fn compose_aligned(
        children: Vec<Self>,
        spacing: f32,
        arrangement: Arrangement,
        top_aligned: bool,
    ) -> Self {
        let composition = Rc::new(Composition {
            children,
            arrangement,
            spacing,
            top_aligned,
        });
        Self::new(Structure::Composition(composition)).invalid_unless(is_amount(spacing))
    }

    /// A fixed padding round `content`, drawn by the host's `chrome`. All
    /// geometry, forms, minima and requested levels of the content remain
    /// part of the same engine. Hidden content omits the entire frame and
    /// its spacing. Padding must be finite and nonnegative; any other makes
    /// the frame invalid (`invalid_unless`).
    ///
    /// `edge` is whether something is painted in the frame's box, by its chrome
    /// or by whoever draws it: where nothing is, what the frame holds hangs over
    /// the padding and on over the room beside it (`crate::overhang`).
    pub fn frame(content: Self, padding: Padding, chrome: H::Chrome, edge: Edge) -> Self {
        Self::frame_at_least(content, padding, 0.0, chrome, edge)
    }

    /// A frame (`Child::frame`) that is never lower than `least_height`,
    /// its padding included: as high as the larger of its content with the
    /// padding and `least_height`, with the content in the middle of the
    /// height that is left (`Frame` and its module). Across, and in what
    /// hides it and what makes it no size, it is the frame it would be
    /// without a least height. A least height of zero is none. It must be
    /// finite and nonnegative, as the padding must; any other makes the
    /// frame invalid (`invalid_unless`).
    pub fn frame_at_least(
        content: Self,
        padding: Padding,
        least_height: f32,
        chrome: H::Chrome,
        edge: Edge,
    ) -> Self {
        let valid = [
            padding.left,
            padding.right,
            padding.top,
            padding.bottom,
            least_height,
        ]
        .into_iter()
        .all(is_amount);
        let frame = Self::new(Structure::Frame(Rc::new(Frame {
            content,
            padding,
            least_height,
            chrome,
        })))
        .invalid_unless(valid);
        match edge {
            Edge::Seen => frame.with_a_seen_edge(),
            Edge::NotSeen => frame,
        }
    }

    /// A scroller: `content` shown in a box that may be shorter than it
    /// along `way`, in which it scrolls, the box's length along that way
    /// between the ends of `range` ([`Scroller`] and its module say how it
    /// is measured and planned).
    ///
    /// The content is a part of this tree: a walk of the plan reaches it
    /// and everything in it, one step, 0, below the scroller, and a
    /// failure in it is named by its path. A scroller is hidden where its
    /// content is. A range that is none (`Ranges`) is not marked here,
    /// since its ends are asked when the scroller is measured and planned:
    /// it measures as no size there, and its plan is invalid input.
    ///
    /// ```
    /// use household_layout::{Child, Host, Level, Offer, Ranges, Size, Way};
    ///
    /// struct Boxes;
    /// impl Host for Boxes {
    ///     type Leaf = Size;
    ///     type Context = ();
    ///     type Note = ();
    ///     type Chrome = ();
    ///     fn size(leaf: &Size, _: Level, _: &(), _: Offer) -> Size {
    ///         *leaf
    ///     }
    /// }
    ///
    /// // A list 200 wide and 500 high, in a scroller that is at least 100
    /// // high and no higher than 400.
    /// let list = Child::<Boxes>::leaf(Size::new(200.0, 500.0));
    /// let range = Ranges::from(|_, _, _| 100.0).up_to(|_, _, _| 400.0);
    /// let scroller = Child::scroller(list, Way::Down, range);
    ///
    /// // In a room 300 high it has the room's height, and its content
    /// // keeps its own 500, of which 300 show at a time.
    /// let plan = scroller
    ///     .query_at(Level::Preferred, &(), Size::new(600.0, 300.0))
    ///     .unwrap();
    /// assert_eq!(plan.size(), Size::new(200.0, 300.0));
    /// assert_eq!(plan.children()[0].plan().size(), Size::new(200.0, 500.0));
    ///
    /// // In a room with height to spare it stops at its upper end.
    /// let plan = scroller
    ///     .query_at(Level::Preferred, &(), Size::new(600.0, 900.0))
    ///     .unwrap();
    /// assert_eq!(plan.size(), Size::new(200.0, 400.0));
    /// ```
    pub fn scroller(content: Self, way: Way, range: Ranges<'a, H>) -> Self {
        Self::new(Structure::Scroller(Rc::new(Scroller {
            content,
            way,
            range,
        })))
    }

    /// Reserve the full width allocated by the parent, keeping the inner
    /// component's natural geometry intact. Useful for wrapping navigation
    /// followed by trailing controls: a short final row must not move those
    /// controls into space already allocated to navigation.
    pub fn fill_width(self) -> Self {
        let weight = self.sharing.weight;
        let grow_height = self.sharing.grow_height;
        let invalid = self.invalid;
        let mut result = Self::column(vec![self], 0.0);
        result.sharing.weight = weight;
        result.sharing.grow_height = grow_height;
        result.sharing.reserve_width = true;
        result.sharing.grow = 1.0;
        result.invalid_unless(!invalid)
    }

    /// Reserve exact dimensions for this prepared component. A dimension below
    /// its measured useful minimum is raised to that minimum; insufficient
    /// available space fails the stage rather than shrinking the request.
    /// Apply this to the expanded form, before declaring a collapsed form.
    /// The inner child remains an ordinary nested composition. Values must
    /// be finite and nonnegative; any other makes the child invalid
    /// (`invalid_unless`).
    pub fn fixed_dimensions(self, width: Option<f32>, height: Option<f32>) -> Self {
        if width.is_none() && height.is_none() {
            return self;
        }
        // A wrapper keeps the inner child's measured geometry intact.
        let weight = self.sharing.weight;
        let grow = self.sharing.grow;
        let grow_height = self.sharing.grow_height;
        let invalid = self.invalid;
        let mut result = Self::column(vec![self], 0.0);
        result.sharing.weight = weight;
        result.sharing.grow = grow;
        result.sharing.grow_height = grow_height;
        // The numbers go into the measurement; the planner needs only which
        // dimensions they fix (`Fixed`).
        result.sharing.fixed = Fixed {
            width: width.is_some(),
            height: height.is_some(),
        };
        result
            .adjustments
            .push(Adjustment::FixedDimensions { width, height });
        let valid = !invalid && [width, height].into_iter().flatten().all(is_amount);
        result.invalid_unless(valid)
    }
}
