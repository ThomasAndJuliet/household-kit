// SPDX-License-Identifier: GPL-3.0-only

//! What a view is made with when it is not written in the words of `crate::view`: a
//! leaf that is a function, a scroller with its least size beside it, a family of
//! forms, and a list of stages that is a widget by itself.
//!
//! Nothing in `crate::view` uses it, and it is deleted when the last view that does
//! has moved. What both ways of writing stand on is in `layout.rs`: a row, a column,
//! a wrap, an own root, and the `Stage` that a view's root and a pop-up choose from.

use super::*;

pub fn child<'a, Message: 'a>(
    view: impl Fn(Level) -> Element<'a, Message> + 'a,
) -> Child<'a, Message> {
    let view: ViewFactory<'a, Message> = Rc::new(move |level, _: &Beside| view(level));
    Child::from_part(Part::leaf(LeafView::new(view)))
}

/// A component family's own structured forms, inherited until the next
/// threshold. The first threshold must be Preferred and thresholds strictly
/// increase. Every selected form receives the requested level, so an inherited
/// composite still forwards Mild/Strong rules to its own immediate children.
/// The returned child's outward weights are independent of the form's internals.
/// Thresholds that break either rule make the child invalid (`invalid_unless`).
pub fn forms<'a, Message: 'a>(
    alternatives: Vec<(Level, Child<'a, Message>)>,
) -> Child<'a, Message> {
    let mut alternatives = alternatives.into_iter();
    let Some((first_threshold, first)) = alternatives.next() else {
        // No form at all: there is nothing to stand for the family, so the
        // invalid child is a leaf that shows nothing. Being invalid, it is
        // never measured or planned.
        return child(|_| widget::space().width(0).height(0).into()).invalid_unless(false);
    };
    let later: Vec<_> = alternatives
        .map(|(threshold, form)| (threshold, form.part))
        .collect();
    Child::from_part(Part::forms((first_threshold, first.part), later))
}

/// Declare a native scrolling viewport, including its scrollbar and any other
/// controls in `view`. The declaration is local; no stage invents scrolling.
/// `view` must actually implement scrolling at the offered viewport dimensions.
/// If a Fill viewport has no finite intrinsic preferred dimension, its declared
/// minimum supplies that initial offer after a bounded native probe succeeds.
///
/// A scroller is a boundary along each axis in which it grows
/// (`household_layout::Child::boundary`). With `.grow(..)` its width is its
/// floor and the room; with `.grow_height(..)` its height is. Along such an
/// axis `view` is not built to measure the scroller, and the scroller starts
/// from its floor when spare room is shared, so it needs a holder that has
/// room to give: one that grows itself, in a root that fills its window.
/// Along an axis in which it does not grow it prefers its content's size, up
/// to the room, as a menu or a card's body does. A scroller that grows on
/// both axes is never asked its size: `view` is built once, to be shown.
pub fn scroll_child<'a, Message: 'a>(
    view: impl Fn(Level) -> Element<'a, Message> + 'a,
    minimum: Size,
) -> Child<'a, Message> {
    // The engine's measuring interpreter rejects a bad floor too,
    // but a replaced measurement discards that entry; the mark does not go.
    scroll_child_with_minimum(view, move |_, _| minimum).invalid_unless(finite_size(minimum))
}

/// Declare a scrolling viewport whose useful floor is measured with the same
/// native renderer as its contents. A changed level or typography therefore
/// refreshes both measurement and selected viewport geometry. Nonfinite or
/// negative queried floors are explicit invalid input, never clipped viewports.
///
/// This is the one declaration of a leaf that takes a range of heights
/// (`household_layout::Child::ranged_leaf`, `LeafHeight::Range`); the name
/// is the apps' name for their scrolling areas. The floor first applies to
/// the leaf's measurement, before anything declared on the child after.
/// The engine asks a floor with the width the leaf is as wide as; a floor
/// declared here does not depend on it.
pub fn scroll_child_with_minimum<'a, Message: 'a>(
    view: impl Fn(Level) -> Element<'a, Message> + 'a,
    minimum: impl Fn(Level, &Renderer) -> Size + 'a,
) -> Child<'a, Message> {
    let view: ViewFactory<'a, Message> = Rc::new(move |level, _: &Beside| view(level));
    Child::from_part(Part::ranged_leaf(
        LeafView::new(view),
        move |level, renderer: &Renderer, _| core_size(minimum(level, renderer)),
    ))
}

pub fn spacer<'a, Message: 'a>(minimum: f32) -> Child<'a, Message> {
    child(|_| widget::Space::new().width(Length::Fill).height(0).into())
        .with_measurement(move |_, _| MeasuredSize {
            preferred: Size::new(minimum, 0.0),
            minimum: Size::new(minimum, 0.0),
        })
        .weight(0.0)
        .grow(1.0)
        .invalid_unless(is_amount(minimum))
}

/// The first declared stage that fits in `available`: the engine's first fit
/// (`household_layout::choose_stage`), its plan bound to the stage's child.
pub fn choose_stage<'a, Message: 'a>(
    stages: &[Stage<'a, Message>],
    renderer: &Renderer,
    available: Size,
) -> Result<StagePlan, NoFit> {
    household_layout::choose_stage(stages, renderer, core_size(available))
        .map(|chosen| StagePlan::from_core(stages, &chosen))
}

pub fn stages<'a, Message: 'a>(stages: Vec<Stage<'a, Message>>) -> ResponsiveLevels<'a, Message> {
    ResponsiveLevels {
        stages,
        width: Length::Fill,
        height: Length::Shrink,
        content: widget::space().width(0).height(0).into(),
        selection: None,
        fallback: None,
    }
}

/// Compatibility convenience: the same component at successive permitted levels.
pub fn responsive<'a, Message: 'a>(
    max_level: Level,
    view: impl Fn(Level) -> Element<'a, Message> + 'a,
) -> ResponsiveLevels<'a, Message> {
    responsive_child(max_level, child(view))
}

pub fn responsive_child<'a, Message: 'a>(
    max_level: Level,
    child: Child<'a, Message>,
) -> ResponsiveLevels<'a, Message> {
    stages(
        Level::ALL
            .into_iter()
            .take_while(|level| *level <= max_level)
            .map(|level| Stage::new(level, child.clone()))
            .collect(),
    )
}

pub fn row<'a, Message: 'a>(
    max_level: Level,
    children: Vec<Child<'a, Message>>,
    spacing: f32,
) -> ResponsiveLevels<'a, Message> {
    responsive_child(max_level, row_child(children, spacing))
}

pub struct ResponsiveLevels<'a, Message> {
    pub(super) stages: Vec<Stage<'a, Message>>,
    width: Length,
    height: Length,
    content: Element<'a, Message>,
    selection: Option<Result<StagePlan, NoFit>>,
    fallback: Option<Box<dyn Fn() -> Element<'a, Message> + 'a>>,
}

impl<'a, Message: 'a> ResponsiveLevels<'a, Message> {
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
    pub fn selection(&self) -> Option<&Result<StagePlan, NoFit>> {
        self.selection.as_ref()
    }
    pub fn fallback(mut self, fallback: impl Fn() -> Element<'a, Message> + 'a) -> Self {
        self.fallback = Some(Box::new(fallback));
        self
    }
}

impl<Message> ResponsiveLevels<'_, Message> {
    /// The tree of what this list shows, in the list's own tree
    /// (`layout_content`).
    fn shown_in(tree: &Tree) -> Option<&Tree> {
        tree.children.first()
    }

    fn shown_in_mut(tree: &mut Tree) -> Option<&mut Tree> {
        tree.children.first_mut()
    }
}

impl<'view, Message: 'view> Widget<Message, Theme, Renderer> for ResponsiveLevels<'view, Message> {
    fn diff(&mut self, _tree: &mut Tree) {
        // The parent has not allocated width yet. Reconcile the selected
        // representation in layout, like libcosmic's native Responsive.
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // One layout pass: each different question about a leaf's size is
        // put to its view once from here to the end of this call, whichever
        // stage asks it, or until a stage laid out live is refused
        // (`layout_answers.rs`). A list laid out inside a
        // leaf's view while a pass is under way joins that pass.
        let _pass = answers::Pass::open(renderer);
        let limits = limits.width(self.width).height(self.height);
        let available = limits.max();
        let mut rejected_live_tree = false;
        for (stage_index, stage) in self.stages.iter().enumerate() {
            let Ok(geometry) = stage.content.query_at(stage.level, renderer, available) else {
                continue;
            };
            if rejected_live_tree {
                // A failed native candidate may have a different arrangement.
                // Save named state before reconciling the next shape, just as
                // the native runtime does at a view rebuild boundary.
                with_named_states(|named| named.extend(tree.take_all_named()));
            }
            let faults = Faults::refusing();
            self.content = stage.content.render(stage.level, &geometry, &faults);
            // The limits are this list's own, and never its holder's
            // passed on: no least size, and the plan's size as the most.
            // What is rendered is the plan's size whatever it is given
            // (`placing::Placing`), so its size is not compared here: a
            // stage is refused where something in it is not as its plan
            // says, and that is in the list of faults.
            let commit_limits = layout::Limits::new(Size::ZERO, geometry.size);
            // Content that could not be laid out does not agree, and
            // neither does content with a fault (`Faults`).
            if let Some(node) = layout_content(tree, &mut self.content, renderer, &commit_limits)
                && faults.is_empty()
            {
                self.selection = Some(Ok(StagePlan {
                    stage_index,
                    level: stage.level,
                    geometry,
                }));
                return layout::Node::with_children(
                    limits.resolve(self.width, self.height, node.size()),
                    vec![node],
                );
            }
            // No hook can observe this intermediate candidate. Continue in the
            // parent's declared order, never adding a stronger implicit level.
            rejected_live_tree = true;
            // The refused stage was laid out in the kept tree, where a view
            // may have recorded geometry that its next measurement reads.
            // The answers given before it are no longer known to hold, in
            // the pass this list opened or in the one it joined. Not so
            // when this list is itself being measured: its tree is
            // disposable and no view records anything there
            // (`is_speculative`), so the answers still hold and are kept.
            if !is_speculative() {
                answers::forget();
            }
        }
        self.selection = Some(Err(NoFit {
            attempted: self.stages.len(),
        }));
        self.content = self.fallback.as_ref().map_or_else(
            || widget::space().width(0).height(0).into(),
            |fallback| fallback(),
        );
        match layout_content(tree, &mut self.content, renderer, &limits.loose()) {
            Some(node) => layout::Node::with_children(
                limits.resolve(self.width, self.height, node.size()),
                vec![node],
            ),
            // Nothing to show: the widget's own box, with no child in it
            // (`child_layout`).
            None => layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO)),
        }
    }

    forward_through_child_node!(Message);
}

impl<'a, Message: 'a> From<ResponsiveLevels<'a, Message>> for Element<'a, Message> {
    fn from(responsive: ResponsiveLevels<'a, Message>) -> Self {
        Self::new(responsive)
    }
}
