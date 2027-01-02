// SPDX-License-Identifier: GPL-3.0-only

//! Attached geometry is a query and commit extension of the staged engine.
//!
//! Choosing where an attached surface goes (its stage, side and alignment)
//! is geometry over stages and rectangles, and it is the engine's
//! (`household_layout::attach`, which says how placement is meant to work).
//! Here are the interface's own types over iced's rectangles and padding,
//! which convert to the engine's at the edge, number for number, and
//! committing the choice: rendering the chosen stage, laying the native
//! content out, checking it agrees with the plan, retaining it between
//! layouts, and trying the next pair when it disagrees.
//!
//! The engine chooses with plans it has not bound. So a placement that is
//! tried and not chosen is no longer converted and bound, and a report
//! callback (`Child::report_information`) no longer runs for it; it runs for
//! the chosen plan only (`StagePlan::from_core`). A report callback must be
//! pure, so what is reported is the same.

use super::*;
#[cfg(test)]
use cosmic::iced::Point;

#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub anchor: Rectangle,
    pub candidates: Vec<AnchorCandidate>,
    pub preference: PlacementPreference,
    /// Expand to the candidate region's width instead of the measured
    /// preferred panel width. Growth inside that width remains the Child's.
    pub fill_width: bool,
    /// Insets between the complete measured paint box and its visible surface.
    /// Attachment uses surface edges; the whole paint box must still fit.
    pub surface_insets: cosmic::iced::Padding,
}

impl Attachment {
    pub fn new(anchor: Rectangle, candidates: Vec<AnchorCandidate>) -> Self {
        Self {
            anchor,
            candidates,
            preference: PlacementPreference::default(),
            fill_width: false,
            surface_insets: cosmic::iced::Padding::ZERO,
        }
    }
    /// Below/above candidates are useful for a horizontal list's child panel.
    pub fn below(anchor: Rectangle) -> Self {
        Self::new(
            anchor,
            vec![
                AnchorCandidate::new(Side::Below, Alignment::Start),
                AnchorCandidate::new(Side::Below, Alignment::End),
                AnchorCandidate::new(Side::Above, Alignment::Start),
                AnchorCandidate::new(Side::Above, Alignment::End),
            ],
        )
    }
    pub fn beside(anchor: Rectangle) -> Self {
        Self::new(
            anchor,
            vec![
                AnchorCandidate::new(Side::Right, Alignment::Start),
                AnchorCandidate::new(Side::Left, Alignment::Start),
                AnchorCandidate::new(Side::Right, Alignment::End),
                AnchorCandidate::new(Side::Left, Alignment::End),
            ],
        )
    }
    pub fn preference(mut self, preference: PlacementPreference) -> Self {
        self.preference = preference;
        self
    }
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// The engine's attachment: the same, with its rectangle and padding.
    pub(super) fn to_core(&self) -> household_layout::Attachment {
        household_layout::Attachment {
            anchor: core_rect(self.anchor),
            candidates: self.candidates.clone(),
            preference: self.preference,
            fill_width: self.fill_width,
            surface_insets: core_padding(self.surface_insets),
        }
    }

    /// The interface's attachment of the engine's: the same, with iced's
    /// rectangle and padding.
    pub(super) fn from_core(attachment: &household_layout::Attachment) -> Self {
        Self {
            anchor: toolkit_rect(attachment.anchor),
            candidates: attachment.candidates.clone(),
            preference: attachment.preference,
            fill_width: attachment.fill_width,
            surface_insets: toolkit_padding(attachment.surface_insets),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttachedPlan {
    pub stage: StagePlan,
    pub candidate_index: usize,
    pub bounds: Rectangle,
}

impl AttachedPlan {
    /// The engine's placement among `stages`, as the interface's: the
    /// chosen stage's plan bound to its child (`StagePlan::from_core`), and
    /// the bounds in iced's rectangle.
    pub(super) fn from_core<'a, Message: 'a>(
        stages: &[Stage<'a, Message>],
        chosen: &household_layout::AttachedPlan,
    ) -> Self {
        Self {
            stage: StagePlan::from_core(stages, &chosen.stage),
            candidate_index: chosen.candidate_index,
            bounds: toolkit_rect(chosen.bounds),
        }
    }
}

/// The offer and the origin are derived from the same anchor equation. A
/// candidate is rejected when its complete queried bounds do not fit
/// (`household_layout::choose_attached`).
pub fn choose_attached<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    window: Rectangle,
    attachment: &Attachment,
) -> Result<AttachedPlan, NoFit> {
    choose_attached_inner(stages, renderer, window, attachment, &[], &[])
}

/// The engine's choice (`household_layout::choose_attached_excluding`), over
/// iced's rectangles, bound to the chosen stage's child.
fn choose_attached_inner<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    window: Rectangle,
    attachment: &Attachment,
    rejected: &[(usize, usize)],
    obstacles: &[Rectangle],
) -> Result<AttachedPlan, NoFit> {
    let obstacles: Vec<_> = obstacles.iter().copied().map(core_rect).collect();
    household_layout::choose_attached_excluding(
        stages,
        renderer,
        core_rect(window),
        &attachment.to_core(),
        rejected,
        &obstacles,
    )
    .map(|chosen| AttachedPlan::from_core(stages, &chosen))
}

/// Query a permitted attachment while protecting earlier ancestor surfaces.
/// The immediate parent may share its reserved shadow margin; older ancestors
/// are obstacles, so reversing a nested side placement cannot cover them.
pub(crate) fn choose_attached_avoiding<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    window: Rectangle,
    attachment: &Attachment,
    obstacles: &[Rectangle],
) -> Result<AttachedPlan, NoFit> {
    choose_attached_inner(stages, renderer, window, attachment, &[], obstacles)
}

// A chain of surfaces is scheduled by the engine; a card's plan is the
// interface's.
pub(crate) use household_layout::ChainFailure;
pub(crate) type ChainCard = household_layout::ChainCard<AttachedPlan>;
pub(crate) type ChainSelection = household_layout::ChainSelection<AttachedPlan>;

/// Negotiate ordinary attachments before a component-declared embedded form:
/// the engine's scheduler (`household_layout::choose_attached_chain`), with
/// the interface's plan as each card's.
pub(crate) fn choose_attached_chain(
    count: usize,
    max_span: impl Fn(usize) -> usize,
    query: impl FnMut(&[ChainCard], usize, usize) -> Result<AttachedPlan, ChainFailure>,
) -> ChainSelection {
    household_layout::choose_attached_chain(count, max_span, query)
}

/// Select and commit in the declared order, trying the next pair when live
/// native state disagrees with a disposable query. This mirrors `stages`.
pub fn commit_attached<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    window: Rectangle,
    attachment: &Attachment,
    content: &mut Element<'a, Message>,
    tree: &mut Tree,
) -> Result<(AttachedPlan, layout::Node), NoFit> {
    commit_attached_retaining(
        stages,
        renderer,
        window,
        attachment,
        content,
        tree,
        &mut RetainedGeometry::default(),
    )
}

/// A selected native widget object survives repeated overlay layout within a
/// view generation. Native controls can keep redraw status on that object as
/// well as durable state in Tree. A new view makes each panel anew, and this
/// with it; a view that is laid out again keeps it, and what was rendered is
/// used again only where the new plan of its stage equals the last.
pub(crate) struct RetainedGeometry {
    plan: Option<AttachedPlan>,
    /// What the pop-up is known by in its window, where its named parts keep what is theirs
    /// under their names and its texts can be selected, as in a view (`Keys`)
    known: Option<String>,
    /// The faults of the retained widgets, which share this list
    /// (`Faults`): it is emptied before each layout of them. A pop-up
    /// whose widgets are not as planned is refused.
    faults: Faults,
}
impl Default for RetainedGeometry {
    fn default() -> Self {
        Self {
            plan: None,
            known: None,
            faults: Faults::refusing(),
        }
    }
}
impl RetainedGeometry {
    /// Of a pop-up whose parts are known by their names, and it by `name`, which has no `/`
    pub(crate) fn known_by(name: String) -> Self {
        Self {
            known: Some(name),
            ..Self::default()
        }
    }
    pub(crate) fn clear(&mut self) {
        self.plan = None;
    }
}

pub(crate) fn commit_attached_retaining<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    window: Rectangle,
    attachment: &Attachment,
    content: &mut Element<'a, Message>,
    tree: &mut Tree,
    retained: &mut RetainedGeometry,
) -> Result<(AttachedPlan, layout::Node), NoFit> {
    commit_attached_retaining_avoiding(
        stages,
        renderer,
        window,
        attachment,
        content,
        tree,
        retained,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn commit_attached_retaining_avoiding<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    window: Rectangle,
    attachment: &Attachment,
    content: &mut Element<'a, Message>,
    tree: &mut Tree,
    retained: &mut RetainedGeometry,
    obstacles: &[Rectangle],
) -> Result<(AttachedPlan, layout::Node), NoFit> {
    let mut rejected = Vec::new();
    loop {
        let plan =
            choose_attached_inner(stages, renderer, window, attachment, &rejected, obstacles)?;
        // Where it stands is no part of what was rendered: it can have moved with what it
        // hangs from
        let result = if retained.plan.as_ref().is_some_and(|previous| {
            previous.stage == plan.stage
                && previous
                    .stage
                    .geometry
                    .same_preparation(&plan.stage.geometry)
        }) {
            plan.layout_committed(renderer, content, tree, &retained.faults)
        } else {
            // The widgets are made anew. A control with a name keeps its
            // state wherever in them it now is, as when the runtime builds
            // a view.
            with_named_states(|named| named.extend(tree.take_all_named()));
            let known = retained.known.as_deref();
            plan.commit_recording(stages, renderer, content, tree, &retained.faults, known)
        };
        match result {
            Ok(node) => {
                retained.plan = Some(plan.clone());
                return Ok((plan, node));
            }
            Err(_) => {
                retained.clear();
                rejected.push((plan.stage.stage_index, plan.candidate_index));
            }
        }
    }
}

impl AttachedPlan {
    /// Commit the exact queried GeometryPlan with ordinary native tree diffing.
    /// The caller retains `content` and `tree` between layouts, preserving
    /// compatible native widget state. A disagreeing native layout is NoFit.
    pub fn commit<'a, Message: 'a>(
        &self,
        stages: &[Stage<'a, Message>],
        renderer: &Renderer,
        content: &mut Element<'a, Message>,
        tree: &mut Tree,
    ) -> Result<layout::Node, NoFit> {
        let faults = Faults::refusing();
        self.commit_recording(stages, renderer, content, tree, &faults, None)
    }
    /// `commit`, with the list the rendered widgets record their faults
    /// in (`Faults`), which a caller that retains the widgets keeps with
    /// them, and what the pop-up is `known` by, if its parts are.
    fn commit_recording<'a, Message: 'a>(
        &self,
        stages: &[Stage<'a, Message>],
        renderer: &Renderer,
        content: &mut Element<'a, Message>,
        tree: &mut Tree,
        faults: &Faults,
        known: Option<&str>,
    ) -> Result<layout::Node, NoFit> {
        let failure = NoFit { attempted: 1 };
        let Some(stage) = stages.get(self.stage.stage_index) else {
            return Err(failure);
        };
        if stage.level != self.stage.level {
            return Err(failure);
        }
        let (geometry, number) = (&self.stage.geometry, self.stage.stage_index);
        let view = known.map(|key| OfAView { key, stage: number });
        let corner = cosmic::iced::Point::ORIGIN;
        *content =
            (stage.content).render_in(stage.level, geometry, corner, geometry.size, faults, view);
        tree.diff(content.as_widget_mut());
        self.layout_committed(renderer, content, tree, faults)
    }
    fn layout_committed<Message>(
        &self,
        renderer: &Renderer,
        content: &mut Element<'_, Message>,
        tree: &mut Tree,
        faults: &Faults,
    ) -> Result<layout::Node, NoFit> {
        faults.clear();
        // The limits are the pop-up's own: no least size, and the plan's
        // size as the most.
        let planned = self.stage.geometry.size;
        let node = content.as_widget_mut().layout(
            tree,
            renderer,
            &layout::Limits::new(Size::ZERO, planned),
        );
        // What was laid out is the plan's size whatever it was given
        // (`placing::Placing`), so the size that is compared with the
        // bounds is the plan's own. For a plan the engine made they are
        // the same size. The fields of an `AttachedPlan` are public, and
        // one made by hand is refused where its bounds are of another
        // size, or where a length or a place of them is not a number
        // or has no end: the comparison is asked as "is it the same",
        // which a length that is not a number never is, and neither is
        // one that has no end, of the plan's or of the bounds': the
        // difference of two such lengths is not a number. So the plan's
        // own size needs no question of its own here.
        let same = |planned: f32, bound: f32| (planned - bound).abs() <= FIT_EPSILON;
        let is_the_plans = same(planned.width, self.bounds.width)
            && same(planned.height, self.bounds.height)
            && self.bounds.x.is_finite()
            && self.bounds.y.is_finite();
        if !faults.is_empty() || !is_the_plans {
            return Err(NoFit { attempted: 1 });
        }
        Ok(node.move_to(self.bounds.position()))
    }
}

/// Whether `rect` lies inside `window`, edges included: the engine's
/// (`household_layout::attach::contains`), on iced's rectangles.
#[cfg(test)]
fn contains(window: Rectangle, rect: Rectangle) -> bool {
    household_layout::attach::contains(core_rect(window), core_rect(rect))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;

    fn box_child(width: f32, height: f32) -> Child<'static, ()> {
        child(move |_| widget::space().width(width).height(height).into())
    }

    // A pop-up refuses widgets that are not as planned: the list its
    // retained widgets share is one that refuses, so nothing of the panel
    // is operated on from the moment a fault is in it.
    #[test]
    fn a_pop_ups_retained_widgets_refuse_what_differs() {
        let retained = RetainedGeometry::default();
        assert!(retained.faults.operated_on());
        retained.faults.found(&Path::root(), Differs::InShape);
        assert!(!retained.faults.operated_on());
    }

    #[test]
    fn attached_geometry_flips_before_commit_and_remains_inside_resized_windows() {
        let renderer = renderer();
        let stages = vec![Stage::new(Level::Preferred, box_child(120.0, 80.0))];
        for window_size in [Size::new(400.0, 300.0), Size::new(200.0, 160.0)] {
            let window = Rectangle::with_size(window_size);
            let anchor = Rectangle::new(
                Point::new(window_size.width - 30.0, window_size.height - 20.0),
                Size::new(20.0, 10.0),
            );
            let attachment = Attachment::below(anchor);
            let expected = choose_attached(&stages, &renderer, window, &attachment).unwrap();
            assert_eq!(expected.candidate_index, 3, "above-end fits; no post-clamp");
            assert!(contains(window, expected.bounds));
            let mut content = widget::space().into();
            let (committed, node) = commit_attached(
                &stages,
                &renderer,
                window,
                &attachment,
                &mut content,
                &mut Tree::empty(),
            )
            .unwrap();
            assert_eq!(committed, expected);
            assert_eq!(node.bounds(), expected.bounds);
            assert_eq!(node.size(), expected.stage.geometry.size);
        }
    }

    #[test]
    fn attachment_uses_visible_surface_edge_and_constrains_complete_shadow_box() {
        let renderer = renderer();
        let stages = vec![Stage::new(Level::Preferred, box_child(100.0, 60.0))];
        let window = Rectangle::with_size(Size::new(400.0, 300.0));
        let anchor = Rectangle::new(Point::new(150.0, 100.0), Size::new(80.0, 40.0));
        let insets = crate::popup_surface::shadow_padding();
        for side in [Side::Right, Side::Left, Side::Above, Side::Below] {
            let mut attachment =
                Attachment::new(anchor, vec![AnchorCandidate::new(side, Alignment::Start)]);
            attachment.surface_insets = insets;
            let plan = choose_attached(&stages, &renderer, window, &attachment).unwrap();
            assert!(contains(window, plan.bounds));
            match side {
                Side::Right => assert_eq!(plan.bounds.x + insets.left, anchor.x + anchor.width),
                Side::Left => {
                    assert_eq!(plan.bounds.x + plan.bounds.width - insets.right, anchor.x)
                }
                Side::Below => assert_eq!(plan.bounds.y + insets.top, anchor.y + anchor.height),
                Side::Above => {
                    assert_eq!(plan.bounds.y + plan.bounds.height - insets.bottom, anchor.y)
                }
            }
            let mut content = widget::space().into();
            let (accepted, node) = commit_attached(
                &stages,
                &renderer,
                window,
                &attachment,
                &mut content,
                &mut Tree::empty(),
            )
            .unwrap();
            assert_eq!(accepted, plan);
            assert_eq!(node.bounds(), plan.bounds);
        }
        // A visible surface fitting alone cannot certify its off-window shadow.
        let mut at_edge = Attachment::new(
            Rectangle::new(Point::new(0.0, 40.0), Size::new(20.0, 20.0)),
            vec![AnchorCandidate::new(Side::Below, Alignment::Start)],
        );
        at_edge.surface_insets = insets;
        assert!(choose_attached(&stages, &renderer, window, &at_edge).is_err());
    }

    #[test]
    fn placement_policy_orders_declared_stages_without_promoting_levels() {
        let renderer = renderer();
        let stages = vec![
            Stage::new(Level::Preferred, box_child(100.0, 80.0)),
            Stage::new(Level::Strong, box_child(100.0, 40.0)),
        ];
        let window = Rectangle::with_size(Size::new(200.0, 200.0));
        let attachment = Attachment::new(
            Rectangle::new(Point::new(0.0, 140.0), Size::new(10.0, 10.0)),
            vec![
                AnchorCandidate::new(Side::Below, Alignment::Start),
                AnchorCandidate::new(Side::Above, Alignment::Start),
            ],
        );
        let preferred = choose_attached(&stages, &renderer, window, &attachment).unwrap();
        assert_eq!(
            (preferred.stage.level, preferred.candidate_index),
            (Level::Preferred, 1)
        );
        let anchored = choose_attached(
            &stages,
            &renderer,
            window,
            &attachment.preference(PlacementPreference::AnchorFirst),
        )
        .unwrap();
        assert_eq!(
            (anchored.stage.level, anchored.candidate_index),
            (Level::Strong, 0)
        );
    }

    #[test]
    fn too_tall_native_content_is_explicit_no_fit() {
        let renderer = renderer();
        let window = Rectangle::with_size(Size::new(200.0, 100.0));
        let attachment = Attachment::below(Rectangle::new(Point::ORIGIN, Size::new(20.0, 10.0)));
        let stages = vec![Stage::new(Level::Preferred, box_child(100.0, 300.0))];
        assert_eq!(
            choose_attached(&stages, &renderer, window, &attachment),
            Err(NoFit { attempted: 4 })
        );
    }

    #[test]
    fn declared_bounded_start_fits_wide_content_without_changing_primary_side() {
        let renderer = renderer();
        let window = Rectangle::with_size(Size::new(300.0, 120.0));
        let source = Rectangle::new(Point::new(170.0, 10.0), Size::new(20.0, 20.0));
        let stages = vec![Stage::new(Level::Preferred, box_child(280.0, 30.0))];
        for alignment in [Alignment::Start, Alignment::End, Alignment::Center] {
            let strict =
                Attachment::new(source, vec![AnchorCandidate::new(Side::Below, alignment)]);
            assert!(
                choose_attached(&stages, &renderer, window, &strict).is_err(),
                "strict alignment offers retain their existing meaning"
            );
        }
        let bounded = Attachment::new(
            source,
            vec![AnchorCandidate::new(Side::Below, Alignment::StartBounded)],
        );
        let expected = choose_attached(&stages, &renderer, window, &bounded).unwrap();
        assert_eq!(
            expected.bounds,
            Rectangle::new(Point::new(20.0, 30.0), Size::new(280.0, 30.0))
        );
        assert!(contains(window, expected.bounds));
        let mut content = widget::space().into();
        let (plan, node) = commit_attached(
            &stages,
            &renderer,
            window,
            &bounded,
            &mut content,
            &mut Tree::empty(),
        )
        .unwrap();
        assert_eq!(plan, expected);
        assert_eq!(
            node.bounds(),
            expected.bounds,
            "commit uses the already-selected anchor equation"
        );
    }

    #[test]
    fn bounded_start_uses_the_offered_region_origin_on_both_axes() {
        let renderer = renderer();
        let region = Rectangle::new(Point::new(40.0, 10.0), Size::new(240.0, 100.0));
        let source = Rectangle::new(Point::new(170.0, 20.0), Size::new(20.0, 20.0));
        let stages = vec![Stage::new(Level::Preferred, box_child(220.0, 30.0))];
        let attachment = Attachment::new(
            source,
            vec![AnchorCandidate::new(Side::Below, Alignment::StartBounded)],
        );
        let plan = choose_attached(&stages, &renderer, region, &attachment).unwrap();
        assert_eq!(plan.bounds.position(), Point::new(60.0, 40.0));
        assert!(
            contains(region, plan.bounds),
            "an obstacle-free subregion is a real measurement region"
        );

        let window = Rectangle::with_size(Size::new(120.0, 300.0));
        let source = Rectangle::new(Point::new(10.0, 170.0), Size::new(20.0, 20.0));
        let stages = vec![Stage::new(Level::Preferred, box_child(30.0, 280.0))];
        let attachment = Attachment::new(
            source,
            vec![AnchorCandidate::new(Side::Right, Alignment::StartBounded)],
        );
        let plan = choose_attached(&stages, &renderer, window, &attachment).unwrap();
        assert_eq!(plan.bounds.position(), Point::new(30.0, 20.0));
        assert!(contains(window, plan.bounds));
    }

    struct Stateful;
    impl Widget<(), Theme, Renderer> for Stateful {
        fn tag(&self) -> tree::Tag {
            tree::Tag::of::<bool>()
        }
        fn state(&self) -> tree::State {
            tree::State::new(false)
        }
        fn size(&self) -> Size<Length> {
            Size::new(Length::Shrink, Length::Shrink)
        }
        fn layout(&mut self, tree: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
            layout::Node::new(Size::new(
                if *tree.state.downcast_ref::<bool>() {
                    140.0
                } else {
                    100.0
                },
                20.0,
            ))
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

    #[test]
    fn a_live_native_disagreement_falls_through_to_the_next_declared_stage() {
        let renderer = renderer();
        let first = child(|_| Element::new(Stateful));
        // Seed the same committed wrapper shape, then change only the native
        // retained state: fresh disposable probes still report width 100.
        let initial = first
            .query_at(Level::Preferred, &renderer, Size::new(100.0, 100.0))
            .unwrap();
        let mut content = first.render(Level::Preferred, &initial, &Faults::refusing());
        let mut tree = Tree::new(content.as_widget());
        content.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(100.0, 100.0)),
        );
        fn mark(tree: &mut Tree) {
            if tree.tag == tree::Tag::of::<bool>() {
                *tree.state.downcast_mut::<bool>() = true;
            }
            for child in &mut tree.children {
                mark(child);
            }
        }
        mark(&mut tree);
        let stages = vec![
            Stage::new(Level::Preferred, first),
            Stage::new(Level::Mild, box_child(60.0, 20.0)),
        ];
        let window = Rectangle::with_size(Size::new(200.0, 100.0));
        let attachment = Attachment::new(
            Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0)),
            vec![AnchorCandidate::new(Side::Below, Alignment::Start)],
        );
        let (plan, node) = commit_attached(
            &stages,
            &renderer,
            window,
            &attachment,
            &mut content,
            &mut tree,
        )
        .unwrap();
        assert_eq!(plan.stage.level, Level::Mild);
        assert_eq!(node.size(), Size::new(60.0, 20.0));
    }

    /// A frame 120 by 40 that declares a padding of 10 round a part 100
    /// by 20, whose chrome is a button of the frame's size with `padding`
    /// of its own. A button of fixed lengths hands its content what its
    /// padding leaves of it as a least size, so with less padding than
    /// the frame declares the content is handed a least size above its
    /// plan's.
    fn in_a_button_that_pads(padding: f32) -> Child<'static, ()> {
        framed_child(box_child(100.0, 20.0), 10.0, move |content| {
            widget::button::custom(content)
                .width(120)
                .height(40)
                .padding(padding)
                .into()
        })
    }

    // A pop-up keeps its widgets between layouts and lays them out again
    // from the same plan (`layout_committed`), emptying the list of faults
    // before each layout. Everything a placing widget records, it records
    // when it is laid out, so a fault is found again at every layout and
    // never only at the first: the panel is refused the second time as the
    // first, for the same faults. Two cases: chrome that hands its content
    // a least size above its plan's, and a plan that is not its part's
    // (made for a row of three parts and bound to a row of one).
    #[test]
    fn a_pop_up_that_keeps_its_widgets_finds_the_same_faults_at_every_layout() {
        let renderer = renderer();
        let window = Rectangle::with_size(Size::new(400.0, 300.0));
        let attachment =
            Attachment::below(Rectangle::new(Point::new(0.0, 20.0), Size::new(20.0, 10.0)));
        let part = || box_child(40.0, 20.0);
        let [x, y, z] = [part(), part(), part()];
        let three = vec![Stage::new(
            Level::Preferred,
            row_child(vec![x.clone(), y, z], 4.0),
        )];
        let one = vec![Stage::new(Level::Preferred, row_child(vec![x], 4.0))];
        let from_three =
            choose_attached(&three, &renderer, window, &attachment).expect("the row of three");
        let from_one =
            choose_attached(&one, &renderer, window, &attachment).expect("the row of one");
        let mut not_its_parts = from_three;
        not_its_parts.stage.geometry.bindings = from_one.stage.geometry.bindings;

        let pads_too_little = vec![Stage::new(Level::Preferred, in_a_button_that_pads(5.0))];
        let squeezed = choose_attached(&pads_too_little, &renderer, window, &attachment)
            .expect("the frame's own plan");
        let planned = Size::new(100.0, 20.0);
        // Refused at the commit and at each layout after it, with the
        // widgets and the tree the commit left, for the same faults.
        let refused_each_time = |what: &str,
                                 plan: &AttachedPlan,
                                 stages: &[Stage<'static, ()>],
                                 differs: &[Differs]| {
            let faults = Faults::refusing();
            let mut content: Element<'static, ()> = widget::space().into();
            let mut tree = Tree::empty();
            let found = |faults: &Faults| -> Vec<Differs> {
                faults.all().iter().map(|fault| fault.differs).collect()
            };
            let first =
                plan.commit_recording(stages, &renderer, &mut content, &mut tree, &faults, None);
            assert_eq!(first.err(), Some(NoFit { attempted: 1 }), "{what}");
            assert_eq!(found(&faults), differs, "{what}");
            for _ in 0..2 {
                let again = plan.layout_committed(&renderer, &mut content, &mut tree, &faults);
                assert_eq!(again.err(), Some(NoFit { attempted: 1 }), "{what}");
                assert_eq!(found(&faults), differs, "{what}");
            }
        };
        refused_each_time(
            "chrome that pads too little",
            &squeezed,
            &pads_too_little,
            &[Differs::InRoom {
                planned,
                least: Size::new(110.0, 30.0),
                most: Size::new(110.0, 30.0),
            }],
        );
        refused_each_time(
            "a plan that is not its part's",
            &not_its_parts,
            &one,
            &[Differs::InShape, Differs::InShape],
        );
        // The same frame with the padding it declares is committed, the
        // second time as the first.
        let pads = vec![Stage::new(Level::Preferred, in_a_button_that_pads(10.0))];
        let plan = choose_attached(&pads, &renderer, window, &attachment).expect("its own plan");
        let faults = Faults::refusing();
        let mut content: Element<'static, ()> = widget::space().into();
        let mut tree = Tree::empty();
        let first = plan.commit_recording(&pads, &renderer, &mut content, &mut tree, &faults, None);
        let again = plan.layout_committed(&renderer, &mut content, &mut tree, &faults);
        let size = |node: Result<layout::Node, NoFit>| node.map(|node| node.size());
        assert_eq!(size(first), Ok(Size::new(120.0, 40.0)));
        assert_eq!(size(again), Ok(Size::new(120.0, 40.0)));
    }

    // What is laid out for a pop-up is its plan's size, so the size a
    // pop-up compares with the bounds it stands in is the plan's own. The
    // engine makes the bounds from the plan's size, so for a plan it made
    // the two agree. The fields of an `AttachedPlan` are public, and one
    // made by hand whose bounds are another size than its plan's, or no
    // finite size, is refused: its panel would not fill the bounds it
    // says it has.
    #[test]
    fn a_plan_made_by_hand_whose_bounds_are_not_its_plans_size_is_refused() {
        let renderer = renderer();
        let window = Rectangle::with_size(Size::new(400.0, 300.0));
        let attachment =
            Attachment::below(Rectangle::new(Point::new(0.0, 20.0), Size::new(20.0, 10.0)));
        let stages = vec![Stage::new(Level::Preferred, box_child(120.0, 80.0))];
        let commit = |plan: &AttachedPlan| {
            let mut content: Element<'static, ()> = widget::space().into();
            plan.commit(&stages, &renderer, &mut content, &mut Tree::empty())
                .map(|node| node.bounds())
        };
        let made = choose_attached(&stages, &renderer, window, &attachment).expect("it fits");
        assert_eq!(made.bounds.size(), made.stage.geometry.size);
        assert_eq!(commit(&made), Ok(made.bounds));
        let refused = Err(NoFit { attempted: 1 });
        for (wider, higher) in [(10.0, 0.0), (-10.0, 0.0), (0.0, 10.0), (0.0, -10.0)] {
            let mut by_hand = made.clone();
            by_hand.bounds.width += wider;
            by_hand.bounds.height += higher;
            assert_eq!(commit(&by_hand), refused, "{wider} wider, {higher} higher");
            // It is the comparison that refuses, and no widget: the
            // panel is laid out in its plan's own size whatever the
            // bounds say, so no part is said to lack room that its plan
            // gave it.
            let faults = Faults::refusing();
            let mut content: Element<'static, ()> = widget::space().into();
            let committed = by_hand
                .commit_recording(
                    &stages,
                    &renderer,
                    &mut content,
                    &mut Tree::empty(),
                    &faults,
                    None,
                )
                .map(|node| node.bounds());
            assert_eq!(committed, refused, "{wider} wider, {higher} higher");
            assert_eq!(faults.all(), Vec::new(), "{wider} wider, {higher} higher");
        }
        // Moved, and the same size: committed where it says.
        let mut moved = made.clone();
        moved.bounds.x += 10.0;
        assert_eq!(commit(&moved), Ok(moved.bounds));
        // A plan of another size than the bounds, the bounds as made.
        let mut larger = made.clone();
        larger.stage.geometry.size.width = f32::INFINITY;
        assert_eq!(commit(&larger), refused);
        // Bounds with a length or a place that is not a number, or that
        // has no end: no size is the same as one that is not a number,
        // and a panel has to stand somewhere.
        for which in ["width", "height", "x", "y"] {
            for to in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut by_hand = made.clone();
                let bounds = &mut by_hand.bounds;
                match which {
                    "width" => bounds.width = to,
                    "height" => bounds.height = to,
                    "x" => bounds.x = to,
                    _ => bounds.y = to,
                }
                assert_eq!(commit(&by_hand), refused, "{which} {to}");
            }
        }
    }
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    fn plan(index: usize, span: usize) -> AttachedPlan {
        AttachedPlan {
            stage: StagePlan {
                stage_index: 0,
                level: Level::Preferred,
                geometry: GeometryPlan::leaf(Size::new(20.0 * span as f32, 30.0)),
            },
            candidate_index: 0,
            bounds: Rectangle::new(
                Point::new(index as f32 * 25.0, 0.0),
                Size::new(20.0 * span as f32, 30.0),
            ),
        }
    }

    #[test]
    fn chain_scheduler_exhausts_attachment_before_declared_inline_composition() {
        let mut attempts = Vec::new();
        let selected = choose_attached_chain(
            3,
            |index| 3 - index,
            |prefix, index, span| {
                attempts.push((index, span));
                if index == 1 {
                    return Err(ChainFailure::NoFit(NoFit { attempted: 4 }));
                }
                assert!(
                    prefix
                        .last()
                        .is_none_or(|parent| parent.index + parent.span == index)
                );
                Ok(plan(index, span))
            },
        );
        assert_eq!(attempts, [(0, 1), (1, 1), (0, 2), (2, 1)]);
        assert_eq!(
            selected
                .cards
                .iter()
                .map(|card| (card.index, card.span))
                .collect::<Vec<_>>(),
            [(0, 2), (2, 1)]
        );
        assert!(selected.no_fit.is_none());
    }

    #[test]
    fn missing_sources_do_not_enable_inline_and_unusable_inline_is_no_fit() {
        let selected = choose_attached_chain(
            2,
            |_| 2,
            |_, index, span| {
                if index == 0 {
                    Ok(plan(index, span))
                } else {
                    Err(ChainFailure::MissingSource(NoFit { attempted: 0 }))
                }
            },
        );
        assert_eq!(selected.cards.len(), 1);
        assert_eq!(selected.no_fit, Some((1, NoFit { attempted: 0 })));
        let selected = choose_attached_chain(
            2,
            |_| 2,
            |_, index, span| {
                if index == 0 && span == 1 {
                    Ok(plan(index, span))
                } else {
                    Err(ChainFailure::NoFit(NoFit { attempted: 2 }))
                }
            },
        );
        assert!(selected.cards.is_empty());
        assert_eq!(selected.no_fit, Some((0, NoFit { attempted: 2 })));
    }
}
