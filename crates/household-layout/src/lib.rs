// SPDX-License-Identifier: GPL-3.0-only

//! Arrangement for the household's apps, charts and diagrams: the apps'
//! layout engine without a toolkit.
//!
//! The household apps lay out through one engine (household-widgets'
//! `layout`): given a tree of parts, one level and a room, where does each
//! part go, and does it all fit? This crate is that engine's pure geometry,
//! moved out of the widgets so that the charts can lay out with the very
//! same code. It draws nothing, measures nothing and names no toolkit type;
//! the widgets keep their interface and delegate here, as the host of the
//! leaves ([`Host`]).
//!
//! # How the engine works
//!
//! **The host.** The engine does not know what a leaf is. Whoever owns the
//! leaves and draws the result is the host, and the engine asks it one
//! question: this leaf's size, at this level, within this offer
//! ([`Host::size`]). An offer is a room, either dimension of which may be
//! unbounded, and how the leaf is to use its height: take the height it
//! needs, or be laid out in the height offered ([`Offer`]). The host also
//! keeps a note of its own on every part and the chrome of every frame; the
//! engine carries them and never reads them. household-widgets is a host
//! whose leaves are native views, measured by laying them out; a chart is
//! one whose leaves are text and marks.
//!
//! **A part** ([`Child`]) has one structure ([`Structure`]): a leaf of the
//! host's; a composition, whose children are set out in a row, a column or
//! a wrap; a frame, a fixed padding round one child, and a least height
//! where it has one; forms, a family's alternatives, one per level; an own
//! root, a list of stages of which
//! the first that fits the width the part is given is shown; or a
//! scroller, one part shown in a box that may be shorter than the part
//! along one way, in which it scrolls. Whatever its structure, a part declares how it
//! shares room with the parts beside it ([`Sharing`]: its weight, its
//! growth in width and in height, whether it reserves the width it is
//! allocated, which dimensions are fixed), when it is hidden, and any
//! adjustments to its measurement. It is built by a constructor for its
//! structure and declared by builders; nothing outside the engine writes to it.
//!
//! **A level** is how much a part may compromise: `Preferred`, `Mild`,
//! `Strong`, `AllPermitted`. Only the root is given a level; every part
//! below is measured and planned at that same level. A part may be hidden
//! at a level, and then it takes no room and no gap. Forms choose by the
//! level: each form holds from its threshold until the next, so at any
//! level exactly one form stands for the family. The host tries a list of
//! (level, tree) stages in order and keeps the first that fits.
//!
//! **Measuring** gives a part's preferred size and its useful minimum
//! ([`Measured`]). A part's structure gives the first measurement: a leaf is
//! asked its size in unbounded room, and that size is both its preferred
//! size and its minimum; a composition adds up or stacks its visible
//! children; a frame adds its padding to its content; forms measure the
//! form selected; an own root asks its first and its last stage (it
//! prefers what the first prefers, and can be as narrow as the last); a
//! scroller is as its content across its way, and along it has its two
//! ends ([`Ranges`]). Then the adjustments its builders declared are applied,
//! one after another in the order they were declared: a floor of width, a
//! preferred width, rounding up, fixed dimensions, or a measurement that
//! replaces everything before it. The order is visible and it matters: each
//! acts on what the ones before it left. Last come the two declarations
//! whose order does not matter, the part's floor and its cap of width
//! ([`Child::shrinks_to`], [`Child::cap_width`]), by one rule: the part can
//! be as narrow as the smallest of its floor, what it prefers and its cap,
//! though never narrower than the parts it is made of need, and it prefers
//! no more than its cap. A hidden part measures zero, and an
//! invalid one (a builder was given NaN, an infinite or a negative number,
//! or forms out of order) measures NaN, which fails every plan that
//! includes it with [`AllocationError::InvalidInput`]; the engine never
//! panics and never quietly repairs a number.
//!
//! **Width first, height second.** A plan is made from the top. The root
//! is allocated its width from the room, and a composition shares its width
//! among its children by what each prefers and can work in
//! ([`WidthCapacity`], [`allocate_with_growth`]). Only then is each leaf
//! asked its size at the width it was allocated, with unbounded height, so
//! the height it gets is the height it needs at that width: a paragraph is
//! taller when narrower, and the plan has it so. That height is a floor:
//! the leaf is never offered less, because a leaf laid out in less height
//! than it needs is clipped, and a clipped height must never pass for a
//! fit. The one exception is a leaf declared to take a range of heights
//! ([`LeafHeight::Range`]: a scrolling area), which declares its own floor
//! below its height and is offered a height between the two.
//!
//! **A floor** is what a part cannot go below. In width it is the minimum
//! measured, or the preferred width when the part's weight is zero
//! ([`WidthCapacity::least`]); in height it is what a leaf needs at its
//! width, or a ranged leaf's declared floor. A plan records its floor of
//! height ([`Plan::minimum_height`]), so a parent knows how far it can be
//! squeezed.
//!
//! **A shortage and a surplus.** When the room is narrower than the
//! children prefer, the shortage is taken from them in proportion to
//! `weight × (preferred − minimum)`, none below its floor; a weight of zero
//! keeps its preferred width. When the room is wider, the surplus goes to
//! the children that grow, in proportion to their growth, and stays empty
//! when none does. A row has one line, so it offers each child its own
//! height. A column shares its height the same way, each child offering its
//! planned height down to its floor of height at its weight, and growing by
//! its `grow_height`: so a shortage of height falls on the ranged leaves
//! alone, and with none the column does not fit. A wrap packs its children
//! into rows by their floors, shares each row's width as a row does, and,
//! if the rows are taller than the room, shares the height between the
//! rows as a column of rows. A frame plans its content in what its padding
//! leaves. Forms plan their selected form in the family's place; their
//! growth in height, and a frame's, passes to what they hold. An own root
//! plans the first of its stages that fits the width, and a scroller its
//! one content, each as a root is planned and with no growth passed to it;
//! a scroller's content may be longer than the scroller's box along its
//! way ([`Scroller`]).
//!
//! **Does it fit?** What a part needs is one number: a leaf's size, or,
//! for parts set one after another, their floors and the gaps between
//! them, added up in one order. That number is compared with the room, and
//! what the room is then shared into is not added up again to decide
//! anything. So a row, a column and a wrap always fit the size they say
//! they need, whatever the size ([`allocation`], "How a fit is decided").
//! The comparison allows [`FIT_EPSILON`], for a room that a toolkit added
//! up in its own order and for the one rounding a frame makes. A part that
//! does not fit fails the
//! whole plan with [`AllocationError::NoFit`], saying what it required and
//! what there was, and the host tries its next stage.
//!
//! **Which part did not fit.** Inside the engine a failure also names the
//! part it is about ([`Failure`]): the part whose check failed (a child for
//! a check on that child, such as its floor against a row's width; the
//! composition for a check on its children together, their floors and
//! the gaps between them added up), as a path of placements from the part
//! asked. It
//! is made where the check fails and gains a step at each part that
//! places it on the way up ([`Placed::index`] has the rule for a step).
//! `Child::query_at_blaming`,
//! [`choose_stage_blaming`] and [`choose_shown`] return it, and
//! `Child::part_at` turns its path back into the part, so that a host can
//! tell its reader which part could not be fitted; `Child::query_at` and
//! [`choose_stage`] return what they always have. A failure to fit also
//! says which of the room's two lengths it is of ([`Dimension`]).
//!
//! **A plan** ([`Plan`]) is the tree of sizes and positions: each part's
//! size, its placements (which part of it each is of, by the one rule for
//! a step, [`Placed::index`]; its position; its own plan), a row's or a
//! wrap's rows, its floor of height, and for a leaf the
//! size the host gave it. It holds nothing of the host's; a host that keeps
//! more (the widgets bind every node to the part that made it) makes its own
//! plan from this one.
//!
//! **Reading a plan with its parts.** A host that draws a plan, or finds a
//! node by what it keeps on a part, needs the part that made each node.
//! `Child::walk` visits every node with that part, its position from the
//! root, its path and the growth in height in effect for it ([`Visit`]),
//! pairing them by the rule planning followed ([`Placed::index`]); a
//! family and its selected form share a node ([`walk`]).
//!
//! **Stages and attached surfaces.** A host rarely asks for one plan: it
//! declares stages, (level, part) pairs in the order it prefers them, and
//! keeps the first that fits ([`choose_stage`]). A list that must show
//! something has a last stage that is shown whether it fits or not, in the
//! room it needs at least where the room given is too small
//! ([`choose_shown`]), which also places a centred stage in the room. A
//! popup or a card attached
//! to a control chooses its stage together with where it goes: a side of
//! the control and an alignment, each of which offers a real region of the
//! window before anything is measured, so that what fits is placed where
//! it was measured for and is never moved back into the window afterwards
//! ([`choose_attached`]). A hover card prefers the regions clear of the
//! surfaces already open, and covers them only when nothing else fits
//! ([`choose_hover`]). Committing the choice (drawing it, and checking what
//! is drawn agrees with the plan) is the host's.
//!
//! # A worked example
//!
//! A host whose leaves are boxes of a fixed size and paragraphs that are
//! 120 wide on one line of 10, and narrower take as many lines of 10 as
//! they need: two from 60 wide, three from 40. A row of an icon 20 square,
//! which may not shrink (weight zero), and a paragraph usable down to 30
//! wide, 10 apart, in a room 70 wide: the row prefers 150, so 80 must go,
//! and all of it comes
//! from the paragraph, whose rate is 1 × (120 − 30) against the icon's
//! zero. Of the 60 the gap leaves, the icon keeps 20 and the paragraph
//! gets 40, at which it takes three lines. The row is as high as its
//! tallest part, and the icon is centred on it.
//!
//! ```
//! use household_layout::{Child, Host, Level, Offer, Point, Size};
//!
//! enum Shape {
//!     Fixed(Size),
//!     Paragraph,
//! }
//!
//! struct Boxes;
//!
//! impl Host for Boxes {
//!     type Leaf = Shape;
//!     type Context = ();
//!     type Note = ();
//!     type Chrome = ();
//!
//!     fn size(leaf: &Shape, _: Level, _: &(), offer: Offer) -> Size {
//!         let (Offer::NeededHeight(room) | Offer::OfferedHeight(room)) = offer;
//!         match leaf {
//!             Shape::Fixed(size) => *size,
//!             Shape::Paragraph => {
//!                 let width = room.width.min(120.0);
//!                 Size::new(width, 10.0 * (120.0 / width).ceil())
//!             }
//!         }
//!     }
//! }
//!
//! let icon = Child::<Boxes>::leaf(Shape::Fixed(Size::new(20.0, 20.0))).weight(0.0);
//! let text = Child::leaf(Shape::Paragraph).minimum_width(|_, _| 30.0);
//! let row = Child::row(vec![icon, text], 10.0);
//!
//! let measured = row.query(Level::Preferred, &());
//! assert_eq!(measured.preferred, Size::new(150.0, 20.0));
//! assert_eq!(measured.minimum, Size::new(60.0, 20.0));
//!
//! let plan = row
//!     .query_at(Level::Preferred, &(), Size::new(70.0, 100.0))
//!     .unwrap();
//! assert_eq!(plan.size(), Size::new(70.0, 30.0));
//! let placed: Vec<_> = plan
//!     .children()
//!     .iter()
//!     .map(|placed| (placed.index(), placed.position(), placed.plan().size()))
//!     .collect();
//! assert_eq!(
//!     placed,
//!     [
//!         (0, Point::new(0.0, 5.0), Size::new(20.0, 20.0)),
//!         (1, Point::new(30.0, 0.0), Size::new(40.0, 30.0)),
//!     ]
//! );
//! assert_eq!(plan.rows(), [vec![0, 1]]);
//! assert_eq!(plan.minimum_height(), 30.0);
//!
//! // The row cannot be narrower than the icon, the paragraph's floor and
//! // the gap: 20 + 30 + 10.
//! assert_eq!(
//!     row.query_at(Level::Preferred, &(), Size::new(50.0, 100.0)),
//!     Err(household_layout::AllocationError::NoFit {
//!         required: 60.0,
//!         available: 50.0,
//!     }),
//! );
//! ```
//!
//! # What the crate holds
//!
//! - [`host`]: [`Host`], the one seam: whoever owns the leaves, and the one
//!   question the engine asks of a leaf, its size within an [`Offer`].
//! - [`part`]: [`Child`], a part: its [`Structure`] (a [`Leaf`], a
//!   [`Composition`], a [`Frame`] or [`Forms`]), how it shares room
//!   ([`Sharing`]), and the builders and constructors that declare it.
//!   How a part is measured is in a private module (`measure`): its structure's
//!   measurement, then the adjustments its builders declared, in order.
//! - [`plan`]: [`Plan`], where each part goes, and planning a part in a
//!   room (`Child::query_at`, `Child::plan_width`); a failure with the part
//!   it is about ([`Failure`], `Child::query_at_blaming`) and the part at a
//!   path (`Child::part_at`). How a row, a column and a wrap are measured
//!   and planned is in a private module (`arrange`).
//! - [`overhang`]: [`Sides`], how far a part is seen within its box, and
//!   how far its box hangs over the room beside it.
//! - [`walk`]: a plan read with the parts that made it (`Child::walk`,
//!   [`Visit`]).
//! - [`frame`]: [`Frame`], a [`Padding`] round one part, measured and
//!   planned.
//! - [`level`]: [`Level`], how much a part may compromise, and
//!   [`Arrangement`], how a part sets out its immediate parts (row, column
//!   or wrap).
//! - [`size`]: [`Size`], [`Point`], [`Rectangle`] and [`Measured`] (a
//!   preferred and a useful minimum size), and the checks a size passes
//!   before the engine uses it ([`finite_size`], [`valid_available`],
//!   [`validate_measurement`]).
//! - [`stage`]: a host's stages as the engine reads them ([`AsStage`],
//!   with the engine's own [`Stage`]), the first that fits
//!   ([`choose_stage`], [`StagePlan`]), and [`NoFit`] when none does, or
//!   what each stage lacked ([`choose_stage_blaming`]); and what a list
//!   that must show something shows ([`choose_shown`], [`Chosen`]).
//! - [`attach`]: placing a popup against an anchor in a window: the
//!   [`Attachment`] and its candidates ([`Side`], [`Alignment`],
//!   [`AnchorCandidate`], [`PlacementPreference`]), the placement chosen
//!   ([`AttachedPlan`]), and the scheduler of a chain of surfaces
//!   ([`choose_attached_chain`]). Its documentation says how placement
//!   works, with a worked example.
//! - [`hover`]: placing a hover card, clear of the surfaces already open
//!   where it can be ([`choose_hover`], [`place_hover`]).
//! - [`allocation`]: [`WidthCapacity`] and the sharing of a length among
//!   parts ([`allocate_width`], [`allocate_with_growth`], [`allocate_one`]),
//!   its errors ([`AllocationError`]), how a fit is decided so that
//!   rounding refuses none, and the tolerance of every fit
//!   ([`FIT_EPSILON`]).

// A number the engine cannot use is `AllocationError::InvalidInput`, never a
// crash: every household app lays out through this crate.
#![forbid(unsafe_code)]
// No panic path in what an app runs: the README's "No panic paths" says the
// rule, and how a module that does not keep it yet says so
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]

pub mod allocation;
mod arrange;
pub mod attach;
pub mod frame;
pub mod host;
pub mod hover;
pub mod level;
mod measure;
mod overhang;
pub mod part;
pub mod plan;
pub mod scroller;
pub mod size;
pub mod stage;
pub mod walk;

pub use allocation::{
    AllocationError, FIT_EPSILON, WidthCapacity, allocate_one, allocate_one_capped, allocate_width,
    allocate_with_growth, allocate_with_growth_capped,
};
pub use attach::{
    Alignment, AnchorCandidate, AttachedPlan, Attachment, ChainCard, ChainFailure, ChainSelection,
    PlacementPreference, Side, choose_attached, choose_attached_avoiding, choose_attached_chain,
    choose_attached_excluding,
};
pub use frame::{Frame, Padding};
pub use host::{Host, Offer};
pub use hover::{HoverChoice, choose_hover, place_hover};
pub use level::{Arrangement, Level};
pub use overhang::{Edge, Sides};
pub use part::{
    Boundary, Child, Composition, Fixed, Forms, Leaf, LeafHeight, MinimumQuery, OwnRoot, OwnStage,
    Sharing, Structure, is_amount,
};
pub use plan::{Dimension, Failure, LeafSizes, Placed, Plan};
pub use scroller::{End, Ranges, Scroller, Way};
pub use size::{
    Measured, Point, Rectangle, Size, finite_size, valid_available, validate_measurement,
};
pub use stage::{
    AsStage, Chosen, NoFit, Stage, StagePlan, choose_shown, choose_stage, choose_stage_blaming,
};
pub use walk::{AtFloor, Problem, StageShown, Visit};
