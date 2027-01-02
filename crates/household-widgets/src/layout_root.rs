// SPDX-License-Identifier: GPL-3.0-only

//! The root of a view: the widget that chooses which of the view's stages
//! is shown in the room it is given, and shows it.
//!
//! A view is a list of stages that must show something (`view::stages`).
//! Which stage is shown is the engine's answer and a function of the plans
//! alone (`household_layout::choose_shown`): the first of the earlier
//! stages with a plan in the room, or else the last, in the room where it
//! fits and otherwise in the room it needs at least. This widget asks that
//! once in each layout, renders the stage from its plan, and lays it out.
//! There is no loop over stages here, no second layout, and nothing to
//! put back: what laying out finds (a native part of another size than it
//! said) does not change which stage is shown. It is recorded
//! (`Faults`) and reported by `View::problems`.
//!
//! A last stage that does not fit the room is shown in the room it needs,
//! inside a scrollable as large as the view's room that scrolls both
//! ways. That scrollable is this widget's and is nowhere in the tree of
//! parts: no plan holds it and no application can write it. The plan is
//! the stage's own, in the larger room, and the widget shows a plan larger
//! than its box in the one widget the toolkit has for that.
//!
//! Where this widget meets the toolkit:
//!
//! | | |
//! |---|---|
//! | Its lengths | fill, both ways: a view has no words for them |
//! | The room | the largest size its limits allow |
//! | Limits unbounded along a way (a view measured inside a leaf of another view) | the room is unbounded there, which is the engine's own unbounded room: the stages are planned in it, and a stage is never given more room or scrolled along that way |
//! | Its own node | `limits.resolve(fill, fill, what it shows)`: the room along a way the limits bound and do not compress, and as far as what it shows reaches along a way they compress |
//! | The stage, where it fits | rendered at the place the engine gives it (`household_layout::Chosen::position`) in a placing widget that reaches from this widget's corner as far as the stage does (`Child::render_in`), which is laid out with no least size and with that size as the most |
//! | The stage, where it does not fit | rendered at its place in a placing widget of the room it was planned in, which a scrollable at this widget's corner, as large as the room, scrolls both ways |
//! | Nothing has a plan | an empty space, in a node of this widget's own size |
//!
//! **What a view keeps, and where.** The toolkit takes all state that is kept
//! by a name out of its tree of widgets as it builds what an application
//! shows, gives it back to the widgets as they are matched with the tree
//! (`diff`), and lets go of what is left when it has laid the window's view
//! out. A view cannot take part in that. Its widgets are made only when it
//! has a room, in its layout, and a view in a dialog is laid out after the
//! toolkit has let go.
//!
//! So a view does the same for itself, in its own layout and wherever it is
//! laid out: it takes the named state out of the tree of what it showed
//! last, matches what it shows now with that tree, and lets go of what is
//! left (`lay_out_shown`). It keeps that tree as the state of one
//! child of its own (`Rendered`), in which the toolkit does not look for
//! names. What is kept in a view is therefore the view's: a widget that
//! moves from one view to another starts afresh there.
//!
//! **Which view it is.** The key of what a view keeps by a name
//! (`kept::KeepsState`) and of its menus, which the whole window knows, begins
//! with which view it is. So one view shown twice in a window has two sets
//! of menus, as it keeps two sets of reading positions and of items' state.
//! What is said below of a view's scrollers is as true of its items. An item
//! of a list is the exception: its key begins with which list it is
//! (`Keys::of`), and a list is shown once in a window.
//!
//! With no word from the application, a view is known by its place in the
//! window's tree of widgets. This widget's state in that tree is a number
//! no other place has (`Identity`). The toolkit makes a widget's state
//! when it first builds a widget at a place, and keeps it at that place
//! over every rebuild; it matches what is built with what was there by
//! position and by kind of widget, and every view's root is one kind. So
//! the number belongs to the place and not to the view:
//!
//! - the same view built again at the same place has the same number, and
//!   its scrollers stay where they were;
//! - a view built at another place has a new number, and its scrollers
//!   start at the top;
//! - a view built where another view stood has that view's number, and its
//!   scrollers of the same name paths open where the other's stood.
//!
//! A view that moves, or that must be told from whatever else can stand at
//! its place (a pane after one that can close, a pane that shows one
//! conversation and then another), is told which it is by the application
//! (`View::instance`), and is then known by that value wherever it is
//! built: the child that has the view's tree has the value for its name, and
//! the view takes the child of that name from the toolkit's store in its
//! `diff`. The two kinds of key are written differently (`Which::key`), so
//! no value an application gives is ever a place's number.
//!
//! The other shape would give the layout module's own list
//! (`ResponsiveLevels`) this rule. That list refuses a stage whose widgets
//! do not agree with its plan and takes the next, which is what the
//! applications built on it rely on, so the two are two widgets.
use super::*;
use cosmic::iced::Point;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar};
use shown::{LaidOut, Refused, Shown};

/// The next number to give a place (`Identity::new`). It is this module's
/// own, so nothing else can set it back: the toolkit's counter for its
/// unique ids can be reset by any caller (`widget::Id::reset`), after
/// which two places would be given one number.
static NEXT_IDENTITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The state a view's root has in the tree of widgets: the number of its
/// place among the places where views are built (the module's
/// documentation, "Which view it is").
struct Identity(u64);

impl Identity {
    /// The identity of a place where a view is built for the first time:
    /// the next number, which no other place has.
    fn new() -> Self {
        Self(NEXT_IDENTITY.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    /// The identity kept in `tree`, a view's root's own tree. None for a
    /// tree that was not made for a view's root and so has no such state:
    /// the toolkit hands a widget the tree it made for it, so that is a
    /// caller's mistake, and the view is then laid out with no key
    /// (`Root::key`).
    fn kept_in(tree: &Tree) -> Option<u64> {
        match &tree.state {
            tree::State::Some(state) => state.downcast_ref::<Self>().map(|identity| identity.0),
            tree::State::None => None,
        }
    }
}

/// The state of a view's root's one child: the tree whose one child is that
/// of what the view showed last (`layout_content`). It is a state and not a
/// child so that the toolkit does not take the named state out of it (the
/// module's documentation, "What a view keeps, and where").
struct Rendered(Tree);

impl Rendered {
    /// The tree a view's root keeps in `tree`, the root's own. None for a
    /// tree that was not made for a view's root.
    fn kept_in(tree: &Tree) -> Option<&Tree> {
        match &tree.children.first()?.state {
            tree::State::Some(state) => Some(&state.downcast_ref::<Self>()?.0),
            tree::State::None => None,
        }
    }

    fn kept_in_mut(tree: &mut Tree) -> Option<&mut Tree> {
        match &mut tree.children.first_mut()?.state {
            tree::State::Some(state) => Some(&mut state.downcast_mut::<Self>()?.0),
            tree::State::None => None,
        }
    }
}

/// Which view a root is, by one of the two ways it can be known.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Which {
    /// By its place in the tree of widgets: the place's number
    /// (`Identity`).
    Place(u64),
    /// By what the application told it (`Root::instance`): the hash of
    /// that value.
    Told(u64),
}

impl Which {
    /// The view's key, the first part of what its named parts keep
    /// their state under. Each way
    /// of knowing a view has a word of its own in front of its number, so
    /// a place's key and a told value's key are never the same text,
    /// whatever the two numbers are: a value an application gives cannot
    /// be taken for a place.
    fn key(self) -> String {
        match self {
            Self::Place(number) => format!("place-{number:016x}"),
            Self::Told(hash) => format!("told-{hash:016x}"),
        }
    }
}

/// `value` as one number.
fn hash_of(value: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The root of a view (the module's documentation).
pub(crate) struct Root<'a, Message> {
    /// The stages before the last, in the order they are preferred.
    earlier: Vec<Stage<'a, Message>>,
    /// The last stage, which is shown where no earlier one fits.
    last: Stage<'a, Message>,
    /// Which view this is, where the application said (`instance`): the
    /// hash of its value.
    instance: Option<u64>,
    /// What the view stands on: what holds it says so, or the application (`standing_on`).
    ground: crate::surface::Ground,
    /// What the last layout showed: the stage's rendering, in its
    /// scrollable where it did not fit, or an empty space.
    content: Element<'a, Message>,
}

impl<'a, Message: 'a> Root<'a, Message> {
    /// The root of a view of these stages. The last stage is an argument
    /// of its own, so a view always has one.
    pub(crate) fn new(earlier: Vec<Stage<'a, Message>>, last: Stage<'a, Message>) -> Self {
        Self {
            earlier,
            last,
            instance: None,
            ground: crate::surface::Ground::here(),
            content: widget::space().width(0).height(0).into(),
        }
    }

    /// This view, known by `which` and not by its place in the tree of
    /// widgets (`View::instance`): any value that differs from that of
    /// every other view told one in the window, wherever in the window
    /// that view is built, and that stays the same for as long as the
    /// view should keep its reading positions.
    pub(crate) fn instance(mut self, which: impl std::hash::Hash) -> Self {
        self.instance = Some(hash_of(which));
        self
    }

    /// This view on a surface that the application painted (`View::standing_on`).
    pub(crate) fn standing_on(mut self, surface: household_tones::Surface) -> Self {
        self.ground = crate::surface::Ground::of(surface);
        self
    }

    /// The stage numbered `index` (`stage_of`).
    fn stage(&self, index: usize) -> &Stage<'a, Message> {
        stage_of(&self.earlier, &self.last, index)
    }

    /// Every stage with its number, in order.
    fn stages(&self) -> impl Iterator<Item = (usize, &Stage<'a, Message>)> {
        self.earlier
            .iter()
            .chain(std::iter::once(&self.last))
            .enumerate()
    }

    /// The number of the last stage.
    pub(crate) fn last_index(&self) -> usize {
        self.earlier.len()
    }

    /// The view's key: what a named part's state is kept under and its
    /// menus known by, before the part's name path (`Keys`). The view is
    /// known by the value the application told it (`instance`), or else
    /// by the identity kept in `tree`, this widget's own tree
    /// (`Identity`), and the key says which of the two (`Which::key`).
    ///
    /// None where neither is there, which is a tree that was not made for
    /// this widget: the view is then rendered with no key, and its named
    /// parts keep their state by their place in the tree of widgets, as every
    /// other part does.
    fn key(&self, tree: &Tree) -> Option<String> {
        self.instance
            .map(Which::Told)
            .or_else(|| Identity::kept_in(tree).map(Which::Place))
            .map(Which::key)
    }

    /// The name of the child that has this view's tree, where the application
    /// told the view which it is. None where the view is known by its place,
    /// as the child then is.
    fn told(&self) -> Option<String> {
        self.instance.map(|value| Which::Told(value).key())
    }

    /// The child that has this view's tree, with `state` in it.
    fn rendered(&self, state: tree::State) -> Tree {
        Tree {
            id: self.told().map(widget::Id::new),
            tag: tree::Tag::of::<Rendered>(),
            state,
            ..Tree::empty()
        }
    }

    /// That child for a view that has shown nothing yet.
    fn nothing_rendered(&self) -> Tree {
        self.rendered(tree::State::new(Rendered(Tree::empty())))
    }

    /// The tree of what this view shows, in the view's own tree.
    fn shown_in(tree: &Tree) -> Option<&Tree> {
        Rendered::kept_in(tree)?.children.first()
    }

    fn shown_in_mut(tree: &mut Tree) -> Option<&mut Tree> {
        Rendered::kept_in_mut(tree)?.children.first_mut()
    }

    /// What this view shows in `room`: it is laid out there for real, and
    /// the account of that layout is given (`Shown`).
    ///
    /// It lays out a copy of the view in a tree of its own, as a
    /// measurement does (`speculate`), so nothing the application keeps
    /// is touched.
    pub(crate) fn shown(&self, renderer: &Renderer, room: Size) -> Shown<'a, Message> {
        let _pass = answers::Pass::open(renderer);
        let _disposable = (speculate(), isolate_named_state());
        let copy_of = |stage: &Stage<'a, Message>| Stage::new(stage.level, stage.content.clone());
        // The copy is not told which view it is: its tree is new and the
        // named state is set aside, so there is no position for a key to
        // find.
        let mut copy = Self::new(
            self.earlier.iter().map(copy_of).collect(),
            copy_of(&self.last),
        );
        copy.ground = self.ground;
        let mut tree = {
            let widget: &dyn Widget<Message, Theme, Renderer> = &copy;
            Tree::new(widget)
        };
        let (node, mut shown) =
            copy.lay_out(&mut tree, renderer, &layout::Limits::new(Size::ZERO, room));
        if let Some(laid) = &mut shown.laid_out {
            laid.no_stop_items =
                listed::check_one_stop_rows(&mut copy, &mut tree, Layout::new(&node), renderer);
            let mut mistaken = crate::reading::passage::Mistaken::default();
            copy.operate(&mut tree, Layout::new(&node), renderer, &mut mistaken);
            laid.passage_mistakes = mistaken.mistakes();
        }
        shown
    }

    /// What measuring finds wrong in each stage, the same in every room
    /// (`Child::problems_in_any_room`), each with its stage's number.
    pub(crate) fn problems_in_any_room(&self, renderer: &Renderer) -> Vec<(usize, NamedProblem)> {
        self.stages()
            .flat_map(|(index, stage)| {
                stage
                    .content
                    .problems_in_any_room(stage.level, renderer)
                    .into_iter()
                    .map(move |problem| (index, problem))
            })
            .collect()
    }

    /// What is wider in each stage than the list's column it is in is said to
    /// become (`Child::wider_than_their_columns`), with its stage's number.
    pub(crate) fn wider_than_their_columns(
        &self,
        renderer: &Renderer,
    ) -> Vec<(usize, (Names, crate::problem::Mistake))> {
        self.stages()
            .flat_map(|(index, stage)| {
                let found = stage
                    .content
                    .wider_than_their_columns(stage.level, renderer);
                found.into_iter().map(move |found| (index, found))
            })
            .collect()
    }

    /// The part the stage numbered `stage` does not fit for, where it has
    /// no plan: `failure` as the problem it is
    /// (`household_layout::Problem::NoPlan`), with the name path of the
    /// part the failure names and of what holds it.
    pub(crate) fn does_not_fit(
        &self,
        stage: usize,
        renderer: &Renderer,
        failure: &household_layout::Failure,
    ) -> Vec<NamedProblem> {
        let stage = self.stage(stage);
        stage
            .content
            .problems_planned(stage.level, renderer, Err(failure))
    }

    /// Whether the least width of the stage numbered `stage` fits `room`'s
    /// width, which is the engine's answer
    /// (`household_layout::Child::least_width_fits`): the stage as a whole
    /// is admitted there. A stage that passes and still lacks width has a
    /// part that needs more than is said for it.
    pub(crate) fn least_width_fits(&self, stage: usize, renderer: &Renderer, room: Size) -> bool {
        let stage = self.stage(stage);
        stage
            .content
            .part
            .least_width_fits(stage.level, renderer, room.width)
    }

    /// What the part at `path` in the stage numbered `stage` is called
    /// (`Child::names_at`).
    pub(crate) fn names_at(&self, stage: usize, path: &[usize]) -> Names {
        let stage = self.stage(stage);
        stage.content.names_at(stage.level, path)
    }

    /// Lay this view out in `limits`: the stage the engine chooses for the
    /// room is rendered and laid out in `tree`, and the layout is given
    /// with the account of what was shown (`Shown`), which is made here
    /// and nowhere else. The module's documentation has the rule for each
    /// thing this does.
    fn lay_out(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> (layout::Node, Shown<'a, Message>) {
        // One layout pass: each different question about a leaf's size is
        // put to its view once from here to the end of this call, whichever
        // stage asks it (`layout_answers.rs`). A view laid out inside a
        // leaf's view while a pass is under way joins that pass.
        let _pass = answers::Pass::open(renderer);
        let _ground = self.ground.hold();
        // A tree that was not made for this widget has no place yet for what
        // the view shows.
        if Rendered::kept_in(tree).is_none() {
            tree.children = vec![self.nothing_rendered()];
        }
        let limits = limits.width(Length::Fill).height(Length::Fill);
        let room = limits.max();
        let refused = |gave_way: Vec<(usize, household_layout::Failure)>| {
            gave_way
                .into_iter()
                .map(|(stage, why)| Refused { stage, why })
                .collect()
        };
        let chosen = match household_layout::choose_shown(
            &self.earlier,
            &self.last,
            renderer,
            core_size(room),
        ) {
            Ok(chosen) => chosen,
            Err(failures) => {
                // Nothing has a plan: an empty space, in a node of this
                // widget's own size.
                self.content = widget::space().width(0).height(0).into();
                let own = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);
                let node = match lay_out_shown(tree, &mut self.content, renderer, &limits.loose()) {
                    Some(node) => layout::Node::with_children(own, vec![node]),
                    None => layout::Node::new(own),
                };
                let shown = Shown {
                    room,
                    laid_out: None,
                    refused: refused(failures),
                };
                return (node, shown);
            }
        };
        // Whether the stage is shown in a larger room, scrolled, is the
        // engine's answer, read here and kept in the account (`Shown`).
        let scrolled = chosen.in_a_larger_room();
        let household_layout::Chosen {
            stage:
                household_layout::StagePlan {
                    stage_index,
                    level,
                    plan,
                },
            position,
            planned_in,
            gave_way,
        } = chosen;
        let (position, planned_in) = (Point::new(position.x, position.y), toolkit_size(planned_in));
        let key = self.key(tree);
        let view = key.as_deref().map(|key| OfAView {
            key,
            stage: stage_index,
        });
        // Borrowed from the two lists and not from the whole widget, whose
        // content is replaced below.
        let stage = stage_of(&self.earlier, &self.last, stage_index);
        let geometry = stage.content.bind_geometry(level, &plan);
        let faults = Faults::showing();
        // What this widget lays out, and the most it may be. The stage
        // is rendered as one placing widget with the stage at the place
        // the engine gives it (`Child::render_in`), so where the stage
        // stands is that widget's doing and nothing is moved here.
        //
        // The limits are this widget's own, and never the window's
        // passed on: no least size, and as the most the size of what is
        // laid out. Whether the stage fits the room was decided by the
        // engine when it chose the stage, by its own comparison; laying
        // out does not decide it a second time, so no sum of a position
        // and a size is compared with the room here.
        let (content, most) = if scrolled {
            // What scrolls is a box of the room the stage was planned
            // in, with the stage at its place in it: a centred stage in
            // a room too low for it is in the middle of what scrolls, as
            // it would be in the room. Along a way that room has no
            // bound the stage is never given more room than it takes
            // (`household_layout::choose_shown`), so the box is as long
            // that way as the stage is, and nothing scrolls that way.
            // The scrollable is as large as the view's room, and along
            // a way the room has no bound, as long as what it scrolls.
            let scrolls = bounded(planned_in, geometry.size);
            let stage = stage
                .content
                .render_in(level, &geometry, position, scrolls, &faults, view);
            (in_a_scrollable(stage), bounded(room, scrolls))
        } else {
            // The placing widget reaches as far as the stage does from
            // the view's corner.
            let reaches = Size::new(
                position.x + geometry.size.width,
                position.y + geometry.size.height,
            );
            let stage = stage
                .content
                .render_in(level, &geometry, position, reaches, &faults, view);
            (stage, reaches)
        };
        self.content = content;
        let own = |shows: Size| limits.resolve(Length::Fill, Length::Fill, shows);
        let content_limits = layout::Limits::new(Size::ZERO, most);
        let node = match lay_out_shown(tree, &mut self.content, renderer, &content_limits) {
            // What is laid out is at this widget's corner, and this
            // widget reaches as far as it does: as far as the stage
            // where the stage fits, and the scrollable's box where it
            // is scrolled.
            Some(node) => layout::Node::with_children(own(node.size()), vec![node]),
            // A tree with no place for the content: nothing is laid out,
            // and that is recorded for the stage.
            None => {
                faults.found(&Path::root(), Differs::InShape);
                layout::Node::new(own(Size::ZERO))
            }
        };
        // The account has a copy of what the layout found. The list is
        // the stage's widgets' and stays as it is: a view's stage is shown
        // as it came out, which is the rule this list was made with
        // (`Faults::showing`), so the keyboard and what the stage reports
        // go on working in it whatever is found, now or later.
        let shown = Shown {
            room,
            laid_out: Some(LaidOut {
                stage: stage_index,
                level,
                part: stage.content.clone(),
                plan,
                geometry,
                planned_in,
                scrolled,
                position,
                faults: faults.all(),
                no_stop_items: Vec::new(),
                passage_mistakes: Vec::new(),
            }),
            refused: refused(gave_way),
        };
        (node, shown)
    }
}

/// `size` with each length that has no bound replaced by that length of
/// `own`.
fn bounded(size: Size, own: Size) -> Size {
    let one = |length: f32, own: f32| if length.is_finite() { length } else { own };
    Size::new(one(size.width, own.width), one(size.height, own.height))
}

/// A stage that does not fit the view's room, as it is shown: `stage`,
/// the placing widget that holds the stage in the box that scrolls, in a
/// scrollable that scrolls both ways and fills what it is given. `Root`
/// lays the scrollable out itself, in the view's room.
///
/// There is no placing widget round the scrollable. With one, the root's
/// one child would have the same tag whether the stage fits or not, the
/// children under it would be matched by their places, and a stage that
/// is itself one unnamed scroller would hand its reading position to this
/// scrollable where the room gets too small and take this one's back
/// where it grows again. As it is, the root's child is a placing widget
/// where the stage fits and a scrollable where it does not, and state
/// starts again where one takes the other's place.
///
/// A scrollable that scrolls both ways gives what it scrolls no least
/// size and no bound either way, so the placing widget inside is always
/// given limits that admit its size.
fn in_a_scrollable<'a, Message: 'a>(stage: Element<'a, Message>) -> Element<'a, Message> {
    let scrollable = cosmic::iced::widget::scrollable(stage)
        .direction(Direction::Both {
            vertical: Scrollbar::default(),
            horizontal: Scrollbar::default(),
        })
        .width(Length::Fill)
        .height(Length::Fill);
    crate::scroll::Follows::new(scrollable.into()).into()
}

/// The stage numbered `index` of a view whose stages are `earlier` and
/// then `last`, as the engine numbers them
/// (`household_layout::choose_shown`): an earlier stage, and the last for
/// the number after theirs. The engine gives no other number; given one,
/// this answers with the last stage.
fn stage_of<'s, 'a, Message>(
    earlier: &'s [Stage<'a, Message>],
    last: &'s Stage<'a, Message>,
    index: usize,
) -> &'s Stage<'a, Message> {
    earlier.get(index).unwrap_or(last)
}

impl<'view, Message: 'view> Widget<Message, Theme, Renderer> for Root<'view, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Identity>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Identity::new())
    }

    fn children(&self) -> Vec<Tree> {
        vec![self.nothing_rendered()]
    }

    /// Which stage is shown is not known until this is given a room, so what
    /// it shows is matched with the tree in `layout`. What is done here is to
    /// find this view's tree: the one of its name, wherever the view was
    /// built last, and otherwise the one at its place if that is the same
    /// view's.
    fn diff(&mut self, tree: &mut Tree) {
        let told = self.told();
        let kept = told
            .as_ref()
            .and_then(|name| with_named_states(|named| named.remove(name.as_str())))
            .flatten();
        let id = told.map(widget::Id::new);
        match kept {
            Some((tag, state, _)) if tag == tree::Tag::of::<Rendered>() => {
                tree.children = vec![self.rendered(state)];
            }
            _ if Rendered::kept_in(tree).is_some()
                && tree.children.first().is_some_and(|child| child.id == id) => {}
            _ => tree.children = self.children(),
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // The account is for a check (`shown`); a window needs the layout.
        self.lay_out(tree, renderer, limits).0
    }

    forward_through_child_node!(Message);
}

/// The tree of what a view showed last, where `tree` is that of a view's root:
/// for a test of what is kept there.
#[cfg(test)]
pub(crate) fn shown_by_a_view(tree: &Tree) -> Option<&Tree> {
    Rendered::kept_in(tree)
}

/// Lay out `content`, what a view shows now, with the state of what it showed
/// last, which is in `tree`, the view's own (the module's documentation, "What
/// a view keeps, and where"). Nothing where the tree has no place for it.
fn lay_out_shown<Message>(
    tree: &mut Tree,
    content: &mut Element<'_, Message>,
    renderer: &Renderer,
    limits: &layout::Limits,
) -> Option<layout::Node> {
    let kept = Rendered::kept_in_mut(tree)?;
    // Until the guard is dropped the store has this view's state alone.
    let _own = isolate_named_state();
    with_named_states(|named| *named = kept.take_all_named());
    layout_content(kept, content, renderer, limits)
}

impl<'a, Message: 'a> From<Root<'a, Message>> for Element<'a, Message> {
    fn from(root: Root<'a, Message>) -> Self {
        Self::new(root)
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_fixtures::sized;
    use super::*;
    use crate::test_renderer::renderer;

    // A view that is given a least size by what holds it (a button of
    // fixed lengths gives its content its whole inside as the least)
    // lays its stage out with limits of its own, no least size and the
    // size of what is laid out as the most, and never with its holder's
    // passed on. Passed on, the stage's placing widget would say that
    // the room does not admit it, of a stage that fits. The account of a
    // window's own layout is not kept (`Widget::layout`), so this is
    // asked of `lay_out` itself.
    #[test]
    fn a_view_that_is_given_a_least_size_finds_no_fault_in_a_stage_that_fits() {
        let renderer = renderer();
        let mut view = Root::new(Vec::new(), Stage::new(Level::Preferred, sized(100.0, 50.0)));
        let mut tree = {
            let widget: &dyn Widget<(), Theme, Renderer> = &view;
            Tree::new(widget)
        };
        let limits = layout::Limits::new(Size::new(300.0, 200.0), Size::new(400.0, 300.0));
        let (node, shown) = view.lay_out(&mut tree, &renderer, &limits);
        assert_eq!((shown.stage(), shown.scrolled()), (Some(0), false));
        assert_eq!(shown.faults(), []);
        // The view takes its room, and the stage is its own size at the
        // view's corner.
        assert_eq!(node.size(), Size::new(400.0, 300.0));
        assert_eq!(
            node.children().first().map(layout::Node::bounds),
            Some(Rectangle::with_size(Size::new(100.0, 50.0)))
        );
    }

    // A place's key and a told value's key are different texts whatever
    // their numbers, and above all where the numbers are equal: the first
    // place is numbered 0, and nothing stops a value from hashing to 0.
    #[test]
    fn a_places_key_is_never_a_told_values_key() {
        for number in [0, 1, 7, u64::MAX, hash_of(7_u8)] {
            assert_ne!(Which::Place(number).key(), Which::Told(number).key());
        }
        assert_eq!(Which::Place(7).key(), "place-0000000000000007");
        assert_eq!(Which::Told(7).key(), "told-0000000000000007");
        // One way of knowing, two numbers: two keys.
        assert_ne!(Which::Place(1).key(), Which::Place(2).key());
        assert_ne!(Which::Told(1).key(), Which::Told(2).key());
    }

    // Each place is given a number no other has, from the module's own
    // counter.
    #[test]
    fn each_new_identity_is_another_number() {
        let (first, second, third) = (Identity::new().0, Identity::new().0, Identity::new().0);
        assert!(first != second && second != third && first != third);
    }
}
