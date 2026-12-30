// SPDX-License-Identifier: GPL-3.0-only

//! A plan read together with the parts that made it: one walk that visits
//! every node of a plan with the part that made it, where it is, and its
//! path ([`Visit`], `Child::walk`).
//!
//! A plan holds nothing of the host's ([`Plan`]): it says where each node
//! goes, not which part made it. A host that draws a plan, binds it to its
//! own bookkeeping or looks a node up by what it keeps in a part's note
//! needs both at once, and gets them by walking the part and its plan
//! together, by the rule planning made the plan by: which part of its
//! parent a placement is of is the placement's index ([`Placed::index`],
//! which has the rule for every structure). What a walk adds to it:
//!
//! - below an own root's placement the level is the chosen stage's, which
//!   is the level of everything below it;
//! - a family's node was made by the form it selects at the level, in the
//!   family's place, so the family and its form are visited on the same
//!   node, at the same position and with the same path, the family first.
//!
//! A hidden node was returned at once by the hidden part asked for it, so
//! it is visited with that part and nothing below it is: not a hidden
//! family's form, not a hidden composition's children. A placement that
//! names no part of the tree (an index past a composition's children, a
//! frame's or a scroller's placement at any index but 0, a number past an
//! own root's stages) cannot have come from the part's own planning; it is
//! skipped with everything below it.
//!
//! This is the rule household-widgets' `Commit::bind` and `render` follow
//! over the widgets' own plan; here it is written once, over the core's.

use crate::allocation::fits;
use crate::part::{Child, LeafHeight, Structure, is_amount};
use crate::plan::{Failure, Placed, Plan};
use crate::{AllocationError, Host, Level, Point, Sides, Size};

/// One node of a plan, as a walk visits it (`Child::walk`): the part that
/// made it, and where the node is.
///
/// Everything here is borrowed or copied for the length of one visit: the
/// path is the walk's own, as far as this node. A host that wants to keep
/// a path copies it (`path.to_vec()`).
pub struct Visit<'v, 'a, H: Host> {
    /// The part that made the node: the root of the walk, or the part its
    /// parent placed there ([`Placed::index`]), or the form a family
    /// selects, on the family's node.
    pub part: &'v Child<'a, H>,
    /// The node's plan.
    pub plan: &'v Plan,
    /// The node's top left corner, from the root's: the positions of the
    /// placements on the way down, added up ([`Placed::position`]).
    pub position: Point,
    /// The node's path from the root, one step per placement, as a
    /// failure's path has it (`Failure::path`); `Child::part_at` at this
    /// path is the part placed here (the family, where a family and its
    /// form share the node).
    pub path: &'v [usize],
    /// The level the part was planned at: the level of the walk, or, below
    /// a stage of an own root that names a level, that stage's
    /// (`OwnStage::level`). A host reads the part's forms at this level.
    pub level: Level,
    /// The growth in height in effect for the part, as planning had it
    /// (`Child::grow_height_in_effect`): its own, or the growth the forms or
    /// the frame round it passed it. A host that lays the node out again
    /// raises its height by it as planning did.
    pub grow_height: f32,
}

/// The stage an own root shows in a plan (`Child::stage_shown`): the stage
/// planning chose, as the plan records it.
pub struct StageShown<'p, 'a, H: Host> {
    /// The stage's number in the own root's list, from 0.
    pub number: usize,
    /// The stage's part.
    pub part: &'p Child<'a, H>,
    /// The level the stage was planned at (`OwnStage::level`).
    pub level: Level,
    /// The stage's plan: the own root's one placement.
    pub plan: &'p Plan,
}

/// A part that is a boundary (`Child::boundary`: a scroller, or a leaf
/// that takes a range of heights) and is at its floor in a plan
/// (`Child::boundaries_at_floor`): where its node is, and the axes along
/// which it grows and is no larger than its floor.
///
/// "At its floor" is the least length the part can have there, however it
/// came to it: by its room, which had nothing for it to grow into, or by
/// its cap, which holds a part to a width at or below the floor it says
/// of itself. Either way it may show less than it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct AtFloor {
    /// The node's path from the root of the plan (`Visit::path`).
    pub path: Vec<usize>,
    /// It grows in width and is as wide as its floor.
    pub width: bool,
    /// It grows in height and is as high as its floor.
    pub height: bool,
}

/// A mistake in a tree of parts that laying out does not report, or reports
/// only as a stage that does not fit (`Child::problems`). Plain values: a
/// path is a list of steps from the part that was asked, as a failure's
/// path is (`Failure::path`), and `Child::part_at` finds the part there.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// A stage of an own root that can never be chosen, because a stage
    /// before it fits wherever it does (`OwnRoot::never_chosen`).
    NeverChosen {
        /// The path to the own root.
        list: Vec<usize>,
        /// The stage's number in the list.
        stage: usize,
    },
    /// A stage of an own root that is hidden while another stage shows,
    /// which makes the list invalid input at that level
    /// (`OwnRoot::partly_hidden`).
    PartlyHidden {
        /// The path to the own root.
        list: Vec<usize>,
        /// The hidden stage's number in the list.
        stage: usize,
    },
    /// A scroller, or a leaf that takes a range of heights, that declares
    /// growth and, planned in the room, is no larger than its floor along
    /// that axis: it has the least length it can have, by its room, which
    /// gave it nothing to grow into, or by its cap, which holds it there
    /// (`Child::boundaries_at_floor`). A scroller is reported only where
    /// that hides some of its content.
    AtFloor {
        /// The path to the part in the plan.
        scroller: Vec<usize>,
        /// It grows in width and is as wide as its floor.
        width: bool,
        /// It grows in height and is as high as its floor.
        height: bool,
    },
    /// A part whose cap is below the least width it can have
    /// (`Child::cap_width`). What becomes of the part is one of two
    /// things, by what it is.
    ///
    /// A part made of parts is never narrower than they need, so this cap
    /// does not hold: the part is planned as wide as they need, and
    /// `least` is the least width it measures.
    ///
    /// A leaf's cap brings its least width down with it, so a leaf is
    /// reported only where its view cannot be that narrow: asked its size
    /// at its cap it answers wider, and `least` is the width it answers.
    /// Such a leaf is invalid (`Child::query`), so it has no plan and
    /// neither has anything that is planned with it in it: a stage that
    /// holds it is never chosen.
    ///
    /// A part made of parts that measures as no size is not reported: it
    /// has no least width to compare. A leaf that is no size for another
    /// reason (a floor that is no length, a width below its cap that its
    /// view cannot be) is reported where its view answers wider than its
    /// cap as well, since its cap is below what it can be whatever else
    /// is wrong with it; a leaf declared invalid, a leaf that is a
    /// boundary and a leaf whose measurement its caller replaced and
    /// whose view measuring did not ask are asked nothing, and are not
    /// reported (`Child::wider_than_its_cap`). Found by measuring, in any
    /// room.
    CapBelowLeast {
        /// The path to the part.
        part: Vec<usize>,
        /// Its cap.
        cap: f32,
        /// The least width it measures, or for a leaf the width it
        /// answers at its cap.
        least: f32,
    },
    /// A scroller whose range ends below where it starts (`Ranges`): it
    /// measures as no size, so nothing that holds it has a plan. Found by
    /// measuring, in any room, with its two ends as they are when it is as
    /// wide as it likes.
    NotARange {
        /// The path to the scroller.
        scroller: Vec<usize>,
        /// Its floor.
        from: f32,
        /// Its upper end.
        up_to: f32,
    },
    /// A scroller that grows along its way and has an upper end
    /// (`Ranges`): growth is shared with no caps along the height, so the
    /// two together are invalid input. The cure is to take one of the two
    /// words away, where `NotARange` is two numbers to put right. Found in
    /// any room. For a scroller down the growth is the growth in height
    /// in effect, its own or what a frame or forms round it pass it.
    GrowsPastItsEnd {
        /// The path to the scroller.
        scroller: Vec<usize>,
    },
    /// The tree has no plan in the room, so no scroller could be looked
    /// at: what failed, and where (`Child::query_at_blaming`).
    NoPlan {
        /// The path to the part the failure is about.
        part: Vec<usize>,
        error: AllocationError,
    },
}

impl<'a, H: Host> Child<'a, H> {
    /// Every problem found in this tree at `level`, planned in `room`: the
    /// one check to call from a test of a view, or from a debugging view.
    /// Laying out never calls it, and it reports by returning: an empty
    /// list is a tree with none of these mistakes at this level in this
    /// room.
    ///
    /// It is two checks, one after the other: what measuring finds, which
    /// is the same in every room (`problems_in_any_room`), and what the
    /// tree's plan in `room` shows (`problems_planned`). A host that has
    /// planned the tree already calls the two itself, with the outcome it
    /// has, and nothing is planned again. This one plans the tree once.
    ///
    /// It costs more than a layout: it measures every stage of every own
    /// root. A scroller in a room so small that its floor is all it could
    /// have is reported too, which is no mistake: the caller knows its
    /// room.
    pub fn problems(&self, level: Level, context: &H::Context, room: Size) -> Vec<Problem> {
        let mut found = self.problems_in_any_room(level, context);
        let planned = self.query_at_blaming(level, context, room);
        found.extend(self.problems_planned(level, context, planned.as_ref()));
        found
    }

    /// The problems measuring finds in this tree at `level`, which are the
    /// same in every room: nothing is planned.
    ///
    /// It looks at the whole tree as it stands at `level`, wherever a plan
    /// would go: every own root, in every stage of every own root that is
    /// not hidden there, in the form each family selects, and nothing
    /// below a hidden part. For each own root it reports the stages hidden
    /// while another shows ([`Problem::PartlyHidden`]); or else, since the
    /// widths of such a list mean nothing, the stages that can never be
    /// chosen ([`Problem::NeverChosen`]). For each part with a cap it
    /// reports a cap below the least width the part can have
    /// ([`Problem::CapBelowLeast`]): a part made of parts that needs more,
    /// and a leaf that answers wider at its cap, which is invalid and has
    /// no plan in any room. For each scroller it reports a range
    /// that ends below where it starts ([`Problem::NotARange`]) and an
    /// upper end on one that grows along its way
    /// ([`Problem::GrowsPastItsEnd`]).
    ///
    /// A partly hidden list leaves the tree without a plan wherever
    /// measuring reaches it: as the tree itself, in a composition, a frame
    /// or forms, and as the first or the last stage of another list. In a
    /// stage between the first and the last of another list it never
    /// prevents a plan by itself: measuring does not ask that stage, and
    /// planning passes over it as over a stage that does not fit, to the
    /// stages after it. The tree then has a plan, and this reports the
    /// partly hidden list all the same. The list that holds it is reported
    /// too, as a stage that can never be chosen: a stage with no valid
    /// measurement has no least width.
    pub fn problems_in_any_room(&self, level: Level, context: &H::Context) -> Vec<Problem> {
        let mut found = Vec::new();
        self.list_problems(
            level,
            context,
            Sides::NONE,
            0.0,
            &mut Vec::new(),
            &mut found,
        );
        found
    }

    /// What an outcome of planning this tree at `level` shows
    /// (`query_at_blaming`): in a plan, the scrollers left at their floor
    /// ([`Problem::AtFloor`], `boundaries_at_floor`); in a failure, that
    /// there is no plan, with what failed and where
    /// ([`Problem::NoPlan`]). A scroller in a stage that the plan did not
    /// choose is not looked at: it has no size there.
    pub fn problems_planned(
        &self,
        level: Level,
        context: &H::Context,
        planned: Result<&Plan, &Failure>,
    ) -> Vec<Problem> {
        match planned {
            Ok(plan) => self
                .boundaries_at_floor(level, context, plan)
                .into_iter()
                .map(|at_floor| Problem::AtFloor {
                    scroller: at_floor.path,
                    width: at_floor.width,
                    height: at_floor.height,
                })
                .collect(),
            Err(failure) => vec![Problem::NoPlan {
                part: failure.path().to_vec(),
                error: failure.error(),
            }],
        }
    }

    /// The problems of the own roots, the caps and the scrollers in this
    /// tree at `level`, each with its path: the steps a plan's placements
    /// would take ([`Placed::index`]). `inherited_growth` is the growth in
    /// height the forms or the frame round this part pass it, as planning
    /// passes it (`Child::grow_height_in_effect`), and `room` the room beside
    /// this part, as planning hands it down (`Child::room_inside`): each is
    /// measured as it is planned.
    fn list_problems(
        &self,
        level: Level,
        context: &H::Context,
        room: Sides,
        inherited_growth: f32,
        path: &mut Vec<usize>,
        found: &mut Vec<Problem>,
    ) {
        if self.is_hidden(level) {
            return;
        }
        if self.sharing.cap.is_finite() {
            // A cap is below a least width only where there is one. A
            // part that measures as no size has none to compare, and
            // what is wrong with it may be something else (a range that
            // is none, a floor that is no length). A leaf among them
            // whose view measuring asked is asked at its cap, and where it
            // answers wider than the cap, that width is the least it
            // showed it can be.
            let room = match &self.structure {
                // Its cap is its box's
                Structure::Leaf(_) => Sides::NONE,
                _ => room,
            };
            let measured = self.measured_in(level, context, room);
            let least = if is_amount(measured.minimum.width) {
                Some(measured.minimum.width).filter(|least| !fits(*least, self.sharing.cap))
            } else {
                self.wider_than_its_cap(level, context)
            };
            if let Some(least) = least {
                found.push(Problem::CapBelowLeast {
                    part: path.clone(),
                    cap: self.sharing.cap,
                    least,
                });
            }
        }
        let grow_height = self.grow_height_in_effect(inherited_growth);
        let beside = |step| self.room_inside(level, step, room);
        match &self.structure {
            Structure::Leaf(_) => {}
            Structure::Forms(forms) => {
                forms.select(level).list_problems(
                    level,
                    context,
                    beside(0),
                    grow_height,
                    path,
                    found,
                );
            }
            Structure::Composition(composition) => {
                for (index, child) in composition.children.iter().enumerate() {
                    path.push(index);
                    child.list_problems(level, context, beside(index), 0.0, path, found);
                    path.pop();
                }
            }
            Structure::Frame(frame) => {
                path.push(0);
                frame
                    .content
                    .list_problems(level, context, beside(0), grow_height, path, found);
                path.pop();
            }
            Structure::Scroller(scroller) => {
                // Its ends as measuring asks them, with an unbounded
                // length across.
                let ends = scroller.ends_asked(level, context, f32::INFINITY);
                if let Some((from, up_to)) = ends.ends_below_its_floor() {
                    found.push(Problem::NotARange {
                        scroller: path.clone(),
                        from,
                        up_to,
                    });
                }
                let grows = scroller.grows_along(self.sharing.grow, grow_height);
                if scroller.grows_past_its_end(grows) {
                    found.push(Problem::GrowsPastItsEnd {
                        scroller: path.clone(),
                    });
                }
                path.push(0);
                scroller
                    .content
                    .list_problems(level, context, beside(0), 0.0, path, found);
                path.pop();
            }
            Structure::OwnRoot(own) => {
                let hidden = own.partly_hidden(level);
                if hidden.is_empty() {
                    found.extend(own.never_chosen(level, context, beside(0)).into_iter().map(
                        |stage| Problem::NeverChosen {
                            list: path.clone(),
                            stage,
                        },
                    ));
                } else {
                    found.extend(hidden.into_iter().map(|stage| Problem::PartlyHidden {
                        list: path.clone(),
                        stage,
                    }));
                }
                for (index, stage) in own.stages().enumerate() {
                    path.push(index);
                    stage.part().list_problems(
                        stage.level(level),
                        context,
                        beside(index),
                        0.0,
                        path,
                        found,
                    );
                    path.pop();
                }
            }
        }
    }

    /// Visit every node of `plan`, which this part made at `level`, with the
    /// part that made it (`Visit`): a part before the parts it holds, in the
    /// order of the plan's placements; a family before its form, on the same
    /// node; nothing below a hidden node; and nothing of a placement that
    /// names no part of this tree (the module's documentation gives the
    /// rule).
    ///
    /// A callback rather than an iterator, because of the path. The walk
    /// keeps one path, a step pushed on the way into a placement and popped
    /// on the way out, and gives each visit a slice of it. An iterator's
    /// items cannot borrow from the iterator, so each item would need a
    /// path of its own, one allocation per node; and the iterator would
    /// keep its own stack of the nodes still to visit, which a recursive
    /// walk keeps on the call stack. So the walk allocates only the path,
    /// once it is a step deep, and grows it only as deep as the plan goes.
    /// A host that wants the visits as a list collects them in the
    /// callback.
    pub fn walk(&self, level: Level, plan: &Plan, mut visit: impl FnMut(Visit<'_, 'a, H>)) {
        let mut path = Vec::new();
        self.walk_node(
            level,
            plan,
            Point::new(0.0, 0.0),
            0.0,
            &mut path,
            &mut visit,
        );
    }

    /// For an own root, the stage it shows in `plan`, which this part made
    /// at `level`: the stage planning chose there, read from the plan and
    /// not worked out again. An own root's plan has one placement, made by
    /// the chosen stage and carrying that stage's number (`Placed::index`);
    /// this reads it by that rule, the rule a walk goes down by. A family
    /// is read in the form it selects at the level, which made the
    /// family's node.
    ///
    /// None for a part that is no own root, for a hidden node, and for a
    /// plan this own root did not make (no placement, or a number past
    /// its stages).
    pub fn stage_shown<'p>(
        &'p self,
        level: Level,
        plan: &'p Plan,
    ) -> Option<StageShown<'p, 'a, H>> {
        let mut part = self;
        while let Structure::Forms(forms) = &part.structure {
            part = forms.select(level);
        }
        let Structure::OwnRoot(own) = &part.structure else {
            return None;
        };
        let placed = plan.children.first()?;
        let stage = own.stage(placed.index)?;
        Some(StageShown {
            number: placed.index,
            part: stage.part(),
            level: stage.level(level),
            plan: &placed.plan,
        })
    }

    /// The boundaries in `plan`, which this part made at `level`, that are
    /// no larger than their floor along an axis in which they declare
    /// growth (`Child::boundary`): each has the least length it can have
    /// there ([`AtFloor`]).
    ///
    /// A part that grows so starts from its floor and takes its share of
    /// the spare room; where its holder has none to share (a column with no
    /// limit on its height, a frame or a column that does not grow itself)
    /// it stays at its floor, with nothing saying so. This says so, for a
    /// test of a view or a debugging view to ask. It also reports one in a
    /// room so small that its floor is all it could have, which is no
    /// mistake: the caller knows its room. And it reports one that its own
    /// cap holds at or below its floor (`Child::cap_width`), whatever the
    /// room: a leaf whose cap is below the floor it says of itself is as
    /// wide as the cap, and a strip capped at its floor is that wide. Its
    /// floor says it needs more, so it may hide what it holds.
    ///
    /// The two kinds of boundary are reported by what is known of each:
    ///
    /// - A leaf that takes a range of heights is reported wherever it is
    ///   at its floor: its content is one native view, and how large that
    ///   is in the leaf's box is not in the plan.
    /// - A scroller is reported only where it is at its floor and its
    ///   content's plan is longer than its box
    ///   (`Scroller::hides_content_at_its_floor`): a box that shows its
    ///   content whole hides nothing, however little room it has.
    ///
    /// A check, as `OwnRoot::never_chosen` is: the floor of a height it
    /// reads from the plan; the floor of a width, which no plan records,
    /// it asks again, of a leaf as measuring asks it and of a strip with
    /// the length across its plan has; it asks no leaf its size, and
    /// nothing in measuring or planning calls it.
    pub fn boundaries_at_floor(
        &self,
        level: Level,
        context: &H::Context,
        plan: &Plan,
    ) -> Vec<AtFloor> {
        let mut found = Vec::new();
        self.walk(level, plan, |visit| {
            let boundary = visit.part.boundary();
            if visit.plan.hidden || !boundary.any() {
                return;
            }
            let size = visit.plan.size;
            let (width, height) = match &visit.part.structure {
                Structure::Leaf(leaf) => match &leaf.height {
                    // The floor of its width is the one its own question
                    // answers with no width given, which no plan records;
                    // the floor of its height is the plan's. A leaf that a
                    // cap holds narrower than that floor is at its floor
                    // too (`AtFloor`).
                    LeafHeight::Range { minimum } => (
                        boundary.width
                            && fits(
                                size.width,
                                minimum(visit.level, context, f32::INFINITY).width,
                            ),
                        boundary.height && fits(size.height, visit.plan.minimum_height),
                    ),
                    LeafHeight::Floor => return,
                },
                // A scroller is a boundary along its way only, and its
                // content is in its plan.
                Structure::Scroller(scroller) => {
                    let hides =
                        scroller.hides_content_at_its_floor(visit.level, context, visit.plan);
                    (boundary.width && hides, boundary.height && hides)
                }
                Structure::Composition(_)
                | Structure::Frame(_)
                | Structure::Forms(_)
                | Structure::OwnRoot(_) => return,
            };
            if width || height {
                found.push(AtFloor {
                    path: visit.path.to_vec(),
                    width,
                    height,
                });
            }
        });
        found
    }

    /// Visit this part's node, at `position` and `path`, with the growth in
    /// height the forms or the frame round it pass it, and then what it
    /// holds.
    fn walk_node<F: FnMut(Visit<'_, 'a, H>)>(
        &self,
        level: Level,
        plan: &Plan,
        position: Point,
        inherited_growth: f32,
        path: &mut Vec<usize>,
        visit: &mut F,
    ) {
        let grow_height = self.grow_height_in_effect(inherited_growth);
        visit(Visit {
            part: self,
            plan,
            position,
            path: path.as_slice(),
            level,
            grow_height,
        });
        if plan.hidden {
            return;
        }
        match &self.structure {
            Structure::Leaf(_) => {}
            // The form made this same node, in the family's place, with the
            // family's growth in height.
            Structure::Forms(forms) => {
                forms
                    .select(level)
                    .walk_node(level, plan, position, grow_height, path, visit);
            }
            // A composition plans its children as children, each with its
            // own growth in height.
            Structure::Composition(composition) => {
                for placed in &plan.children {
                    if let Some(child) = composition.children.get(placed.index) {
                        child.walk_placed(level, placed, position, 0.0, path, visit);
                    }
                }
            }
            // An own root's one placement was made by the stage of that
            // number, at that stage's level and planned as a root is, with
            // no growth in height passed to it.
            Structure::OwnRoot(own) => {
                for placed in &plan.children {
                    if let Some(stage) = own.stage(placed.index) {
                        stage.part().walk_placed(
                            stage.level(level),
                            placed,
                            position,
                            0.0,
                            path,
                            visit,
                        );
                    }
                }
            }
            // A frame passes its growth in height to its content.
            Structure::Frame(frame) => {
                for placed in plan.children.iter().filter(|placed| placed.index == 0) {
                    frame
                        .content
                        .walk_placed(level, placed, position, grow_height, path, visit);
                }
            }
            // A scroller plans its content as a root is planned, with no
            // growth in height passed to it.
            Structure::Scroller(scroller) => {
                for placed in plan.children.iter().filter(|placed| placed.index == 0) {
                    scroller
                        .content
                        .walk_placed(level, placed, position, 0.0, path, visit);
                }
            }
        }
    }

    /// Visit this part's node where `placed` puts it in its parent's, whose
    /// top left corner is at `origin`: one step further down.
    fn walk_placed<F: FnMut(Visit<'_, 'a, H>)>(
        &self,
        level: Level,
        placed: &Placed,
        origin: Point,
        inherited_growth: f32,
        path: &mut Vec<usize>,
        visit: &mut F,
    ) {
        let position = Point::new(origin.x + placed.position.x, origin.y + placed.position.y);
        path.push(placed.index);
        self.walk_node(level, &placed.plan, position, inherited_growth, path, visit);
        path.pop();
    }
}
