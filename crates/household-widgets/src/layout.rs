// SPDX-License-Identifier: GPL-3.0-only

//! Measured native representations, in increasing order of permitted compromise.
//!
//! The view factory must be free of application side effects: it is called for
//! disposable measurements as well as the selected representation. Queries use
//! fresh widget state and cannot consume the runtime's named widget state.
//! Compatible selected widgets retain their native state through ordinary tree
//! reconciliation. Changing widget types discards that local state, including
//! focus and inline overlays; this adapter does not transfer it between controls.

// Every household app lays out through this engine, and no number or tree may
// crash it. A number it cannot use makes an invalid child; a plan that does
// not match the child given it is refused; a widget tree or layout without the
// part it should hold does nothing there.

use crate::list_state::{InList, ScrolledList};
use crate::problem::{Differs, Names};
use crate::said::{Beside, InAField, TipText};
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use std::borrow::Cow;
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;

/// The hooks of a widget whose node holds the node of its content as its
/// one child, and which says where in its own tree the content's tree is
/// (`Self::shown_in`, `Self::shown_in_mut`): a list of stages
/// (`ResponsiveLevels`) and a view's root (`root::Root`), which make that
/// node in their own `layout`. Each hook is passed straight on to the content, with the child's layout (`child_layout`).
/// Given a layout without the child, or a tree without the content's tree,
/// which neither widget's layout makes, a hook does nothing and answers
/// with its neutral value: no user application may panic over one.
///
/// It is beside `forward_widget!` and not an arm of it, because that one
/// passes on the wrapper's own layout: its wrappers add no node.
macro_rules! forward_through_child_node {
    ($message:ty) => {
        fn draw(
            &self,
            tree: &Tree,
            renderer: &mut Renderer,
            theme: &Theme,
            style: &renderer::Style,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
        ) {
            let (Some(layout), Some(content)) = (child_layout(layout), Self::shown_in(tree)) else {
                return;
            };
            self.content
                .as_widget()
                .draw(content, renderer, theme, style, layout, cursor, viewport);
        }

        fn update(
            &mut self,
            tree: &mut Tree,
            event: &Event,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            renderer: &Renderer,
            clipboard: &mut dyn Clipboard,
            shell: &mut Shell<'_, $message>,
            viewport: &Rectangle,
        ) {
            let (Some(layout), Some(content)) = (child_layout(layout), Self::shown_in_mut(tree))
            else {
                return;
            };
            self.content.as_widget_mut().update(
                content, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }

        fn operate(
            &mut self,
            tree: &mut Tree,
            layout: Layout<'_>,
            renderer: &Renderer,
            operation: &mut dyn Operation,
        ) {
            let (Some(layout), Some(content)) = (child_layout(layout), Self::shown_in_mut(tree))
            else {
                return;
            };
            self.content
                .as_widget_mut()
                .operate(content, layout, renderer, operation);
        }

        fn mouse_interaction(
            &self,
            tree: &Tree,
            layout: Layout<'_>,
            cursor: mouse::Cursor,
            viewport: &Rectangle,
            renderer: &Renderer,
        ) -> mouse::Interaction {
            let (Some(layout), Some(content)) = (child_layout(layout), Self::shown_in(tree)) else {
                return mouse::Interaction::default();
            };
            self.content
                .as_widget()
                .mouse_interaction(content, layout, cursor, viewport, renderer)
        }

        fn overlay<'node>(
            &'node mut self,
            tree: &'node mut Tree,
            layout: Layout<'node>,
            renderer: &Renderer,
            viewport: &Rectangle,
            translation: Vector,
        ) -> Option<overlay::Element<'node, $message, Theme, Renderer>> {
            let layout = child_layout(layout)?;
            let content = Self::shown_in_mut(tree)?;
            self.content
                .as_widget_mut()
                .overlay(content, layout, renderer, viewport, translation)
        }

        fn drag_destinations(
            &self,
            tree: &Tree,
            layout: Layout<'_>,
            renderer: &Renderer,
            destinations: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
        ) {
            let (Some(layout), Some(content)) = (child_layout(layout), Self::shown_in(tree)) else {
                return;
            };
            self.content
                .as_widget()
                .drag_destinations(content, layout, renderer, destinations);
        }

        #[cfg(feature = "a11y")]
        fn a11y_nodes(
            &self,
            layout: Layout<'_>,
            tree: &Tree,
            cursor: mouse::Cursor,
        ) -> iced_accessibility::A11yTree {
            let (Some(layout), Some(content)) = (child_layout(layout), Self::shown_in(tree)) else {
                return iced_accessibility::A11yTree::default();
            };
            self.content.as_widget().a11y_nodes(layout, content, cursor)
        }
    };
}

#[path = "layout_alike.rs"]
pub(crate) mod alike;
#[path = "layout_frame.rs"]
mod frame;
// The placing widget: every part that is rendered is held by one
// (`Child::render_in`, `Commit::held`).
#[path = "layout_placing.rs"]
mod placing;
use alike::Alike;
use placing::{Held, Placing, Published, Whose};
#[path = "layout_information.rs"]
mod information;
#[path = "layout_kept.rs"]
mod kept;
#[path = "layout_listed.rs"]
mod listed;
#[path = "layout_navigation.rs"]
mod navigation;
#[path = "layout_older.rs"]
mod older;
#[path = "layout_row_widths.rs"]
mod row_widths;
#[path = "layout_scroller.rs"]
mod scroller;
#[cfg(feature = "a11y")]
#[path = "layout_told.rs"]
mod told;
#[path = "layout_unseen.rs"]
mod unseen;
pub use frame::framed_child;
pub(crate) use frame::{framed_row_stop, inset_child};
pub use navigation::*;
pub use older::*;
#[path = "layout_presentation.rs"]
mod presentation;
use information::SourceInformation;
pub use information::{
    AcceptedSourceReport, InformationId, InformationLoss, LossKind, SourceId, SourceReport,
    SourceReports,
};
pub use presentation::{
    Detail, Emphasis, Presentation, PresentationFamily, PresentationRequest,
    UnsupportedPresentation,
};

#[path = "layout_answers.rs"]
mod answers;
#[path = "layout_faults.rs"]
pub(crate) mod faults;
#[path = "layout_root.rs"]
mod root;
#[path = "layout_shown.rs"]
pub(crate) mod shown;
pub(crate) use answers::Pass;
use faults::{Fault, Faults, Path};
pub(crate) use root::Root;
#[cfg(test)]
pub(crate) use root::shown_by_a_view;

/// How many questions were put to native views on this thread since this
/// was last asked, and how many different ones: for a test of what a
/// check costs.
#[cfg(test)]
pub(crate) fn measurements_taken() -> (usize, usize) {
    let taken = answers::MEASURED.with(|measured| std::mem::take(&mut *measured.borrow_mut()));
    let different: std::collections::HashSet<_> = taken.iter().collect();
    (taken.len(), different.len())
}
use answers::LeafView;
pub(crate) use answers::Value;
pub(crate) use answers::surroundings;
#[cfg(test)]
pub(crate) use answers::{KEPT_FOR, drop_kept, kept_len};

#[path = "layout_popup.rs"]
mod attached;
#[path = "layout_hover.rs"]
mod hover;
pub use attached::{AttachedPlan, Attachment, choose_attached, commit_attached};
pub(crate) use attached::{
    ChainCard, ChainFailure, RetainedGeometry, choose_attached_avoiding, choose_attached_chain,
    commit_attached_retaining, commit_attached_retaining_avoiding,
};
pub use hover::choose_hover;
pub(crate) use hover::{HoverRetained, commit_hover_retaining};

// The engine's pure geometry lives in `household-layout`, which names no
// toolkit type, so that the charts lay out with the same code. Its values
// and the sharing of a length are this interface's, re-exported at the same
// paths; the rest of this file converts iced's `Size` to and from the
// core's at the edge, and the arithmetic is the core's, written once.
pub(crate) use household_layout::FIT_EPSILON;
pub use household_layout::{
    Alignment, AllocationError, AnchorCandidate, Arrangement, Level, PlacementPreference, Problem,
    Side, WidthCapacity, allocate_width,
};
use household_layout::{Host, LeafHeight, Measured, Offer, Sides, Structure, is_amount};

/// Query representations without retaining the result of any rejected query.
/// `None` explicitly means that none of the permitted representations fits.
pub fn first_fitting(
    max_level: Level,
    available: Size,
    measure: impl Fn(Level) -> Size,
) -> Option<Level> {
    Level::ALL
        .into_iter()
        .take_while(|level| *level <= max_level)
        .find(|level| {
            let size = measure(*level);
            size.width.is_finite()
                && size.height.is_finite()
                && size.width >= 0.0
                && size.height >= 0.0
                && size.width <= available.width
                && size.height <= available.height
        })
}

/// Preferred and useful minimum geometry of a component at one exact level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasuredSize {
    pub preferred: Size,
    pub minimum: Size,
}

// The core measures in its own `Size`, which has iced's two fields; the
// interface keeps iced's. These convert at the edge, number for number.
impl From<MeasuredSize> for Measured {
    fn from(size: MeasuredSize) -> Self {
        Self {
            preferred: core_size(size.preferred),
            minimum: core_size(size.minimum),
        }
    }
}

impl From<Measured> for MeasuredSize {
    fn from(size: Measured) -> Self {
        Self {
            preferred: toolkit_size(size.preferred),
            minimum: toolkit_size(size.minimum),
        }
    }
}

fn core_size(size: Size) -> household_layout::Size {
    household_layout::Size::new(size.width, size.height)
}

fn toolkit_size(size: household_layout::Size) -> Size {
    Size::new(size.width, size.height)
}

// Placing a popup or a hover card is the core's, over its own rectangles and
// padding, which have iced's fields; these convert at the edge, number for
// number.
fn core_rect(rect: Rectangle) -> household_layout::Rectangle {
    household_layout::Rectangle {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

fn toolkit_rect(rect: household_layout::Rectangle) -> Rectangle {
    Rectangle {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

fn core_padding(padding: cosmic::iced::Padding) -> household_layout::Padding {
    household_layout::Padding {
        top: padding.top,
        right: padding.right,
        bottom: padding.bottom,
        left: padding.left,
    }
}

fn toolkit_padding(padding: household_layout::Padding) -> cosmic::iced::Padding {
    cosmic::iced::Padding {
        top: padding.top,
        right: padding.right,
        bottom: padding.bottom,
        left: padding.left,
    }
}

/// Geometry proposed by a pure query. No widget state is retained here.
#[derive(Clone, Debug)]
pub struct GeometryPlan {
    pub size: Size,
    pub hidden: bool,
    pub children: Vec<Placement>,
    // Which placements stand on each line, as the engine planned them.
    // Nothing is rendered from this: every placement has its position,
    // which says where it stands whatever line it is on. The field is
    // kept because two plans are the same plan only where their lines
    // are (`PartialEq`), and a caller that keeps a plan to see whether
    // the next one differs relies on that.
    rows: Vec<Vec<usize>>,
    minimum_height: f32,
    native_size: Option<ViewSizes>,
    /// How much of the box hangs over the room beside the part
    /// (`household_layout::Plan::over`). Its position has that in it already;
    /// what is kept in the same room, a bar, reads it (`room_beside`).
    over: Sides,
    bindings: Vec<(PreparedId, Level)>,
    source_reports: Vec<SourceReport>,
}

/// The sizes a leaf's native view may take when it is shown, as planning
/// recorded them (`household_layout::LeafSizes`): from `least` to `most` on
/// each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ViewSizes {
    least: Size,
    most: Size,
}

impl ViewSizes {
    /// Exactly `size`, on both axes.
    fn exactly(size: Size) -> Self {
        Self {
            least: size,
            most: size,
        }
    }
}

impl GeometryPlan {
    /// Useful minimum height after measuring this form at its offered width.
    /// Divider constraints must use this width-dependent result for wrapped
    /// children rather than an unconstrained preferred height.
    pub fn minimum_height(&self) -> f32 {
        self.minimum_height
    }
}

// Geometric equality is useful when checking decorators and pure re-queries.
// Preparation bindings certify a commit, rather than changing its geometry.
impl PartialEq for GeometryPlan {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size
            && self.hidden == other.hidden
            && self.children == other.children
            && self.rows == other.rows
            && self.minimum_height == other.minimum_height
            && self.native_size == other.native_size
            && self.over == other.over
            && self.source_reports == other.source_reports
    }
}

// Keep the allocation alive in every plan, so pointer identity cannot be reused
// while an old plan still exists. Clones of an immutable preparation share it.
#[derive(Clone, Debug)]
struct PreparedId(Arc<()>);

impl PreparedId {
    fn new() -> Self {
        Self(Arc::new(()))
    }
}

impl PartialEq for PreparedId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// Index in the declared immediate children (hidden children are omitted).
    pub index: usize,
    pub position: cosmic::iced::Point,
    pub geometry: GeometryPlan,
}

impl GeometryPlan {
    /// The engine's plan as the interface's: the same tree, with iced's
    /// `Size` and `Point`, and no bindings and no reports, which
    /// `Child::bind_geometry` adds. Every number is the engine's own `f32`.
    fn from_core(plan: &household_layout::Plan) -> Self {
        Self {
            size: toolkit_size(plan.size()),
            hidden: plan.is_hidden(),
            children: plan
                .children()
                .iter()
                .map(|placed| Placement {
                    index: placed.index(),
                    position: cosmic::iced::Point::new(placed.position().x, placed.position().y),
                    geometry: Self::from_core(placed.plan()),
                })
                .collect(),
            rows: plan.rows().to_vec(),
            minimum_height: plan.minimum_height(),
            native_size: plan.leaf_sizes().map(|sizes| ViewSizes {
                least: toolkit_size(sizes.least),
                most: toolkit_size(sizes.most),
            }),
            over: plan.over(),
            bindings: Vec::new(),
            source_reports: Vec::new(),
        }
    }

    /// A leaf's plan of `size`, with nothing bound, for tests that give a
    /// child a plan it was not planned from.
    #[cfg(test)]
    fn leaf(size: Size) -> Self {
        Self {
            size,
            hidden: false,
            children: Vec::new(),
            rows: Vec::new(),
            minimum_height: size.height,
            native_size: None,
            over: Sides::NONE,
            bindings: Vec::new(),
            source_reports: Vec::new(),
        }
    }

    /// Trial facts about this plan and its immediate-child subplans. These are
    /// never active-source notifications; accepted native traversal publishes
    /// the current facts through `AcceptedSourceReport` instead.
    pub fn reports(&self) -> Vec<&SourceReport> {
        let mut reports: Vec<_> = self.source_reports.iter().collect();
        for child in &self.children {
            reports.extend(child.geometry.reports());
        }
        reports
    }

    pub(crate) fn same_preparation(&self, other: &Self) -> bool {
        self.bindings == other.bindings
            && self.children.len() == other.children.len()
            && self
                .children
                .iter()
                .zip(&other.children)
                .all(|(a, b)| a.index == b.index && a.geometry.same_preparation(&b.geometry))
    }
}

/// What a part is rendered with, beside its plan: where its widgets record
/// what is not as planned; in a view, the key that a named part is kept under
/// (`Keys`); and what stands beside the control in it (`view::Beside`).
#[derive(Clone, Copy)]
struct Rendering<'r> {
    faults: &'r Faults,
    /// What the part stands on.
    ground: crate::surface::Ground,
    /// None outside a view: a list of the layout module, a pop-up and a
    /// part's own view have no key, and everything there keeps its state
    /// by its place in the tree of widgets.
    keys: Option<Keys<'r>>,
    /// The items of the list that the part is in, the innermost where one is in another.
    #[cfg(feature = "a11y")]
    items: Option<&'r Rc<crate::list_state::Items>>,
    /// The reader of the enclosing `.one_stop()` list, if any.
    one_stop: Option<&'r Rc<std::cell::RefCell<crate::list_state::Reader>>>,
    /// Whether the current item's primary row pressable should always be a
    /// keyboard stop (`framed_row_stop`). Cleared once consumed by that pressable.
    row_is_stop: bool,
    /// What a part round this one said that the control in it is called
    /// (`Child::called`), the innermost that did.
    called: Option<&'r Rc<str>>,
    /// What a part round this one said that is read beside the control in it
    /// (`Child::beside`), the innermost that did.
    says: Option<&'r Rc<str>>,
    /// What the field says that the part is in (`Child::in_a_field`).
    field: Option<&'r InAField>,
    /// How much room there is beside the part, at its end side, which nothing else stands
    /// in: to the edge of the surface it is in, where it reaches as far as the surface's
    /// inset lets it. The bar of a scroller stands there ([`scroller::held`]).
    beside: f32,
}

/// The stage of a view that is rendered.
#[derive(Clone, Copy)]
struct OfAView<'r> {
    /// The view's key (`root::Root`).
    key: &'r str,
    /// The stage's number in the view.
    stage: usize,
}

/// What the parts of a view are known by in the window: each named one keeps its state
/// under its key, and its menus are known by it. The key goes down with the rendering, so
/// that a part adds its own name to what it is given and nothing is looked for.
///
/// It is the view's key (which view this is among the views of its window, `root::Root`),
/// `/`, and the part's name path as `Child::names_at` reads it. So a part of the same name
/// path in another stage of the view, or at another place among its neighbours, has the
/// same key, and is given the state this one had.
///
/// A name that two parts of one holder have is neither's: each is known by where it stands
/// (`alike::Alike`).
///
/// An item of a list is the same item in whichever column, group and stage it stands, and
/// its name path has all three in it. So its key is which list and which item it is
/// (`crate::list_state::ItemOf`), and what is in it has that and the names below the item.
#[derive(Clone, Copy)]
struct Keys<'r> {
    /// The key of the nearest named part round the part, or the view's.
    round: &'r str,
    /// How many steps of a part's [`Path`] lead to that one.
    round_at: usize,
    /// What the part round this one is itself known by, if by anything.
    holder: Option<&'r str>,
    stands: Stands,
    /// The number of the view's stage that is rendered.
    stage: usize,
    /// The names that several parts have in the nearest named part round the part, or in the
    /// view.
    alike: &'r [Alike<'r>],
}

/// How a part stands in the one round it, as far as what it is known by goes.
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    /// Among others, or in a space of its holder's: it is known by its own name alone.
    ByItself,
    /// It is all that a scroller or an own root shows, and is known by that one's name
    /// where it has none: neither has a space of its own, and the design draws the two as
    /// one frame. So a setting's control is `control` in every stage of its row, though in
    /// the last that is the name of the strip it scrolls in.
    Alone,
    /// It is the form that a family shows, which is one part with the family (one path
    /// leads to both): it is known by the family's name, and the family keeps it.
    AsTheForm,
}

impl<'r> Keys<'r> {
    /// The keys of a view that is known by `view`, at the root of a stage.
    fn of_a_view(view: OfAView<'r>, alike: &'r [Alike<'r>]) -> Self {
        Self {
            round: view.key,
            round_at: 0,
            holder: None,
            stands: Stands::ByItself,
            stage: view.stage,
            alike,
        }
    }

    /// What the part with this `note`, which stands `at` that place, is known by. This is
    /// where a key is made, and it is asked for once for each part, in their order.
    fn of<Message>(self, note: &Note<'_, Message>, at: &Path) -> Option<Cow<'r, str>> {
        if self.stands == Stands::AsTheForm {
            return self.holder.map(Cow::Borrowed);
        }
        match (&note.in_list, &note.name) {
            (Some(InList::Item(item, _)), _) => Some(item.kept_under().into()),
            (_, Some(name)) => {
                let name = name.as_str();
                let alike = self.alike.iter().find(|alike| alike.is(name));
                Some(match alike {
                    Some(alike) => alike.next(self.round, self.stage, at).into(),
                    None => format!("{}/{name}", self.round).into(),
                })
            }
            _ if self.stands == Stands::Alone => self.holder.map(Cow::Borrowed),
            _ => None,
        }
    }

    /// The names that several parts have in the part with this `note`, where it is a holder
    /// of names: where it has one itself. `read` reads them.
    fn alike_in<'p, Message>(
        self,
        note: &Note<'_, Message>,
        read: impl FnOnce() -> Vec<Alike<'p>>,
    ) -> Option<Vec<Alike<'p>>> {
        (self.stands != Stands::AsTheForm && note.name.is_some()).then(read)
    }

    /// What a part of this `structure` and `note`, which is `known` by that, keeps
    /// everything in it under (`Child::held`, step 8).
    ///
    /// A scroller or an own root and the one part it shows are known by one name. So the
    /// part has the key itself, whether it stands in a strip that scrolls or not in the
    /// stage at hand, and what is round it has a key made of that one.
    fn kept_under<'a, Message>(
        self,
        structure: &Structure<'a, Native<'a, Message>>,
        note: &Note<'a, Message>,
        known: Option<&str>,
    ) -> Option<String> {
        let known = known.filter(|_| self.stands != Stands::AsTheForm)?;
        if shows_one_part(structure) {
            return note.name.as_ref().map(|_| format!("{known}:round"));
        }
        Some(known.to_owned())
    }

    /// The leaf that stands `at` that place is being built while the answer lives: its
    /// texts are known by where they are in the nearest part that is known
    /// (`crate::reading::Key`). An item of a list has its own place left out, which
    /// changes as the rows before it come and go. An application knows them by the `name`
    /// of the leaf itself.
    fn hold_a_leaf(self, name: Option<&crate::said::Name>, at: &Path) -> impl Drop {
        let below = at.steps().get(self.round_at..).unwrap_or_default();
        crate::reading::Key::of_a_leaf(self.round, below, name.cloned())
    }

    /// These, for what is in a part that is `known` by that, at that place, and in which the names `alike`
    /// are several parts', where it is a holder of names (`alike_in`).
    fn within<'p>(
        self,
        known: Option<&'p str>,
        at: &Path,
        alike: Option<&'p [Alike<'p>]>,
    ) -> Keys<'p>
    where
        'r: 'p,
    {
        Keys {
            round: known.unwrap_or(self.round),
            round_at: known.map_or(self.round_at, |_| at.steps().len()),
            // What a form shows alone has no name of the family's: the family keeps it
            holder: known.filter(|_| self.stands != Stands::AsTheForm),
            stands: Stands::ByItself,
            stage: self.stage,
            alike: alike.unwrap_or(self.alike),
        }
    }
}

impl Rendering<'_> {
    /// A handle on the list of faults, for a widget that checks itself.
    fn faults(&self) -> Faults {
        self.faults.clone()
    }
}

impl<'r> Rendering<'r> {
    /// This, for what is in a part with this `note`, which is `known` by that
    /// (`Keys::of`) and has those names `alike` in it (`Keys::alike_in`): what stands beside
    /// its control is what it says, or what a part round it said.
    fn of_a_part<'p, Message>(
        &'p self,
        note: &'p Note<'_, Message>,
        known: Option<&'p str>,
        at: &Path,
        alike: Option<&'p [Alike<'p>]>,
    ) -> Rendering<'p>
    where
        'r: 'p,
    {
        let one_stop = match &note.list {
            Some(list) if list.one_stop => Some(&list.reader),
            Some(_) => None,
            None => self.one_stop,
        };
        let row_is_stop = match &note.in_list {
            Some(InList::Item(..)) => one_stop.is_some(),
            _ => self.row_is_stop,
        };
        Rendering {
            faults: self.faults,
            ground: (note.surface).map_or(self.ground, |s| crate::surface::Ground::of(s.fill)),
            keys: self.keys.map(|keys| keys.within(known, at, alike)),
            #[cfg(feature = "a11y")]
            items: (self.keys).and(note.list.as_ref().map(|list| &list.items).or(self.items)),
            one_stop,
            row_is_stop,
            called: note.called.as_ref().or(self.called),
            says: note.says.as_ref().or(self.says),
            field: note.field.as_ref().or(self.field),
            beside: self.beside,
        }
    }

    /// This, with `row_is_stop` cleared (once consumed by the row's primary
    /// target, so inner controls keep their own focusability).
    fn without_row_stop(self) -> Self {
        Self {
            row_is_stop: false,
            ..self
        }
    }

    /// This, for the form of a family that is `known` by that.
    fn of_the_form<'p>(&'p self, known: Option<&'p str>) -> Rendering<'p> {
        let keys = self.keys.map(|keys| Keys {
            holder: known,
            stands: Stands::AsTheForm,
            ..keys
        });
        Rendering { keys, ..*self }
    }

    /// This, for what is all that a scroller or an own root shows.
    fn of_what_is_shown_alone(self) -> Self {
        let keys = self.keys.map(|keys| Keys {
            stands: Stands::Alone,
            ..keys
        });
        Self { keys, ..self }
    }

    /// This, for what stands at `placed` in the part that `plan` is of ([`room_beside`])
    fn of_a_part_in(&self, placed: &Placement, plan: &GeometryPlan) -> Rendering<'_> {
        self.with_beside(room_beside(placed, plan, self.beside))
    }

    /// This, with so much room beside the part.
    fn with_beside(&self, beside: f32) -> Rendering<'_> {
        Rendering { beside, ..*self }
    }
}

/// The room beside what stands at `placed` in the part that `plan` is of, which has so
/// much `beside` itself. What reaches that part's end has the room beside that. Elsewhere
/// it has what a bar needs, as far as nothing stands there: in a row, the gap before what
/// comes after it, and at the end of a line that is not full, what is left of it and the
/// room beside that.
///
/// The room is measured from the part's box. Where that hangs over less of the room than
/// the box of `plan` does, the part ends where that one does all the same, and has the
/// difference too.
fn room_beside(placed: &Placement, plan: &GeometryPlan, beside: f32) -> f32 {
    /// Less than this between two edges is the arithmetic of the plan
    const ROUNDING: f32 = 0.01;
    let (top, bottom) = (
        placed.position.y,
        placed.position.y + placed.geometry.size.height,
    );
    let end = placed.position.x + placed.geometry.size.width;
    let further = (plan.over.end - placed.geometry.over.end).max(0.0);
    if plan.size.width - further - end < ROUNDING {
        return beside + further;
    }
    let after = plan.children.iter().filter(|other| {
        let at = other.position;
        at.x >= end && at.y < bottom && at.y + other.geometry.size.height > top
    });
    let free = after
        .map(|other| other.position.x)
        .fold(plan.size.width + beside, f32::min)
        - end;
    free.min(crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP)
}

/// Whether a part of this structure shows one part and has no space of its own, so
/// that the two are known by one name (`Child::known_at`).
fn shows_one_part<'a, Message>(structure: &Structure<'a, Native<'a, Message>>) -> bool {
    matches!(structure, Structure::Scroller(_) | Structure::OwnRoot(_))
}

/// What is wrong with the component a part is, given what stands beside the
/// control in it (`view::Leaf::mistakes`).
type Mistakes<'a> = Rc<dyn Fn(&Beside) -> Vec<crate::problem::Mistake> + 'a>;

/// What draws a leaf: given the level, and what stands beside the control in it
/// (`view::Leaf::view_beside`). Its size is the same whatever that is.
type ViewFactory<'a, Message> = Rc<dyn Fn(Level, &Beside) -> Element<'a, Message> + 'a>;
type ViewMap<'a, Message> = Rc<dyn Fn(Element<'a, Message>) -> Element<'a, Message> + 'a>;

/// A part of a stage that was given a menu, as the mistakes of a view are
/// looked for (`Child::menu_mistakes`)
struct HasMenu {
    /// How deep in the stage it is
    depth: usize,
    /// The path of the part its menus are known by (`Child::known_at`)
    known_at: Option<Vec<usize>>,
    /// It was given a menu of its own
    menu: bool,
    /// It was given what the control in it opens
    opens: bool,
}

impl HasMenu {
    /// Whether a menu of this part and one of `holder`, which it is in, are
    /// known by one name and one word
    fn is_one_with(&self, holder: &Self) -> bool {
        self.known_at == holder.known_at && (self.menu && holder.menu || self.opens && holder.opens)
    }
}

/// What makes a part the source of a menu (`crate::window::declare`): it is
/// given the source's identity and all that is held for the part. It holds
/// the menu, so the note asks nothing of the message type.
pub(crate) type MenuSource<'a, Message> =
    Rc<dyn Fn(widget::Id, Element<'a, Message>) -> Element<'a, Message> + 'a>;

/// What a part's tip is, given the level it is shown at, how wide it is there,
/// and what the view said of it.
type Tells<'a> = Rc<dyn Fn(Level, f32, Option<TipText>) -> Option<TipText> + 'a>;

/// The widgets as the engine's host (`household_layout::Host`): a leaf is a
/// native view, built by its factory at a level; measuring needs the
/// renderer; every part carries the widgets' `Note`; and a frame's chrome is
/// what goes round its content when it is rendered (`frame::Chrome`): a
/// native decorator that draws its padding (`framed_child`), or nothing
/// (`inset_child`).
///
/// The engine's one question, a leaf's size at a level within an offer, is
/// answered by laying the view out natively with fresh state
/// (`measure_element_in`): an offer to take the height it needs is laid out
/// with its height compressed to its own, an offer of a height to be laid
/// out in is laid out in that height. Those are the four measurements the
/// engine makes of a native view: with unbounded room, at a declared
/// minimum width, at a viewport's floor, and at the width allocated while
/// planning.
///
/// Within one layout pass of a root list of stages, a question already
/// answered is not put to the view again (`layout_answers.rs`): the leaf
/// is its view factory together with the number it is known by
/// (`LeafView`).
struct Native<'a, Message>(PhantomData<fn() -> (&'a (), Message)>);

impl<'a, Message> Host for Native<'a, Message> {
    type Leaf = LeafView<'a, Message>;
    type Context = Renderer;
    type Note = Note<'a, Message>;
    type Chrome = frame::Chrome<'a, Message>;
    /// The bar that `scroller::held` gives a strip, and the gap over it
    const BAR: f32 = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    /// The bar that `scroller::held` stands beside what scrolls down, and the
    /// gap before it
    const BAR_BESIDE: f32 = Self::BAR;

    fn size(
        leaf: &Self::Leaf,
        level: Level,
        context: &Self::Context,
        offer: Offer,
    ) -> household_layout::Size {
        core_size(leaf.size(level, context, offer))
    }
}

/// A part of the widgets' tree: the engine's part, with the widgets as its
/// host. A composition's children, a frame's content and a family's forms
/// are parts; `Child` is the interface's handle on one.
type Part<'a, Message> = household_layout::Child<'a, Native<'a, Message>>;

/// A queryable leaf or composite. Only the root selects a level. Composites
/// forward that exact level; outward weights never replace internal weights.
///
/// What a child is, how it is measured and how it is planned are the
/// engine's (`household_layout::Child`, its part): its kind, the
/// adjustments to its measurement, and its weights, growth and hiding. This
/// is the interface's handle on that part, and it adds what is the
/// widgets': building views, binding a plan to the child it was planned
/// from and rendering it by the placing widget (`Commit`), and the
/// bookkeeping every part carries in its note (`Note`). Each builder below
/// declares on the part through the engine's builder of the same name,
/// then does the widgets' bookkeeping.
pub struct Child<'a, Message> {
    part: Part<'a, Message>,
}

/// What the widgets keep on every child for themselves, apart from its
/// geometry: the preparation identity that certifies a plan was made from
/// this child (`bind_geometry`), the decorator that styles its rendered
/// content (`map_view`), the presentation it was prepared with
/// (`PresentationFamily::prepare`), the information it reports
/// (`report_information`) and the regions it names (`report_region`).
/// Planning never reads any of it: it is the host's note on the engine's
/// part (`household_layout::Host::Note`).
///
/// What hangs from a part is here too (`tip`, `menu`, `opens`), beside its
/// name: a part's
/// size never depends on what hangs from it, because nothing that
/// measures or plans reads the note, and nothing that hangs is built
/// until the part is rendered.
struct Note<'a, Message> {
    preparation: PreparedId,
    decorator: Option<ViewMap<'a, Message>>,
    presentation: Option<Presentation>,
    information: Option<SourceInformation<'a>>,
    regions: Vec<Region>,
    /// The name the view gave this part (`view::Part::named`). Planning
    /// never reads it. It is read for what a view showed
    /// (`Child::named_parts`), and where the part is rendered in a view
    /// everything in it is kept under it (`Child::held`, step 8).
    name: Option<crate::said::Name>,
    /// What the part is in a list, where the view layer made it a part of one
    /// (`crate::view::list`, `Child::in_list`). An item of a list has a name
    /// too. Planning never reads it. Where the part is rendered, the list's
    /// items are kept by their keys (`Keys::of`).
    in_list: Option<InList>,
    /// The list this part is the scroller of (`Child::of_list`). Planning never
    /// reads it. Where the part is rendered, it stands where the list's reader
    /// is (`listed::Listed`).
    list: Option<ScrolledList<'a, Message>>,
    /// What the view said for the part's tip, where it said something
    /// (`view::IntoPart::tooltip`, `crate::said::TipText`). Planning never
    /// reads it. Where the part is rendered, what is held for it is made a
    /// source of the window's one information card (`Child::held`, step 5).
    tip: Option<TipText>,
    /// What the part says of itself, given what the view said: a leaf's
    /// (`crate::view::Leaf::tip`), or a component's that is made of several
    /// (`Child::telling`). Without it the tip is what the view said. Planning
    /// never reads it.
    tells: Option<Tells<'a>>,
    /// The part's own menu, and the menu that the control in it opens, where
    /// the view said one (`view::IntoPart::menu`, `view::IntoPart::opens`).
    /// Planning never reads them. Where the part is rendered, what is held
    /// for it is made the source of each (`Child::held`, step 6).
    menu: Option<MenuSource<'a, Message>>,
    opens: Option<MenuSource<'a, Message>>,
    /// Whether the part keeps its room and is not there otherwise, where the
    /// view said one or the other (`view::IntoPart::unseen`). Planning never
    /// reads it, so the part's box is the same. Where the part is rendered,
    /// what is held for it is wrapped, seen or not (`Child::held`, step 7).
    unseen: Option<bool>,
    /// What the control in the part is called, where the view said it
    /// (`view::IntoPart::called`). Planning never reads it. Where the part is
    /// rendered, every leaf in it is told it as it is drawn, unless a part
    /// nearer to the leaf says another (`Rendering::called`).
    called: Option<Rc<str>>,
    /// What is read beside the control in the part (`view::Part::beside`), kept
    /// and told as `called` is. The part's tip leaves it out.
    says: Option<Rc<str>>,
    /// What the field of a form says of the control in this part (`Child::in_a_field`):
    /// the innermost that did is the control's, as with its name.
    field: Option<InAField>,
    /// Whether the part is a box that is typed into, of which a field has one
    /// (`Child::component_mistakes`).
    is_an_entry: bool,
    /// Whether the view said a menu for the part where it had one already. It
    /// is read for the mistakes of a view alone (`Child::menu_mistakes`).
    menu_already: bool,
    /// Whether the view said what the control opens where that was said
    /// already, or the control has it with it (a dropdown its list). It is
    /// read for the mistakes of a view alone (`Child::menu_mistakes`).
    opens_already: bool,
    /// Whether the part is a control that asks for a menu
    /// (`view::Leaf::asks_for_a_menu`). It is read for the mistakes of a view
    /// alone (`Child::menu_mistakes`).
    asks: bool,
    /// What the component that made the part was given that it cannot be
    /// (`Child::mistaken`). It is read for the mistakes of a view alone
    /// (`Child::component_mistakes`).
    mistake: Option<crate::problem::Mistake>,
    /// What is wrong with the component that the part is, and with the menus it
    /// was given, asked when the mistakes are (`Child::component_mistakes`)
    mistakes: Vec<Mistakes<'a>>,
    /// What the view says about this part (`view::Words`): what it was
    /// made as, and the words said on it. The view layer writes it and
    /// declares the part from it (`view::Part::into_child`); a part that
    /// no view made has the value that says so. Planning and rendering
    /// never read it. It is read for what a view showed
    /// (`Child::named_parts`).
    words: crate::said::Words,
    /// The surface this part paints in its own box, where the view layer
    /// made it a container of a kind that has one (`crate::surface`).
    /// Planning never reads it: a surface takes no room. The placing
    /// widget that is the part's box draws it when the part is rendered.
    ///
    /// Only a part whose box is such a placing widget has one: a row, a
    /// column or a wrap, and a frame with no chrome. It is written where
    /// one of those is made and nowhere else (`arranged_child`,
    /// `inset_child`), so no part holds a surface that nothing draws.
    surface: Option<crate::surface::Surface>,
    /// The name of the part in it that this part's surface highlights, where
    /// the view layer said one (`Child::highlighting`). Planning never reads
    /// it: a wash takes no room. It is read where the surface is painted
    /// (`Child::held`), and a name that no part in it has highlights nothing.
    highlighted: Option<crate::said::Name>,
    /// The corners of the part's own box, where something draws one to its edge
    /// (`Child::with_corners`). Planning never reads it. What holds the part alone has
    /// its shape from it (`popup_surface::holding`).
    corners: Option<crate::surface::Corners>,
}

/// A child's note before anything is declared: a fresh preparation
/// identity, and nothing else. The engine gives every part it builds this
/// note, the column that `fill_width` and `fixed_dimensions` put a child in
/// included.
impl<Message> Default for Note<'_, Message> {
    fn default() -> Self {
        Self {
            preparation: PreparedId::new(),
            decorator: None,
            presentation: None,
            information: None,
            regions: Vec::new(),
            name: None,
            in_list: None,
            list: None,
            tip: None,
            tells: None,
            menu: None,
            opens: None,
            unseen: None,
            called: None,
            says: None,
            field: None,
            is_an_entry: false,
            menu_already: false,
            opens_already: false,
            asks: false,
            mistake: None,
            mistakes: Vec::new(),
            words: crate::said::Words::default(),
            surface: None,
            highlighted: None,
            corners: None,
        }
    }
}

// Written by hand, as for `Child`: the decorator is an `Rc`, and a derived
// `Clone` would ask for `Message: Clone`.
impl<Message> Clone for Note<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            preparation: self.preparation.clone(),
            decorator: self.decorator.clone(),
            presentation: self.presentation,
            information: self.information.clone(),
            regions: self.regions.clone(),
            name: self.name.clone(),
            in_list: self.in_list.clone(),
            list: self.list.clone(),
            tip: self.tip.clone(),
            tells: self.tells.clone(),
            menu: self.menu.clone(),
            opens: self.opens.clone(),
            unseen: self.unseen,
            called: self.called.clone(),
            says: self.says.clone(),
            field: self.field.clone(),
            is_an_entry: self.is_an_entry,
            menu_already: self.menu_already,
            opens_already: self.opens_already,
            asks: self.asks,
            mistake: self.mistake,
            mistakes: self.mistakes.clone(),
            words: self.words,
            surface: self.surface,
            highlighted: self.highlighted.clone(),
            corners: self.corners,
        }
    }
}

// Written by hand: the part's views and decorators are `Rc`s, so a clone
// shares the prepared parts and needs no `Message: Clone`.
impl<Message> Clone for Child<'_, Message> {
    fn clone(&self) -> Self {
        Self {
            part: self.part.clone(),
        }
    }
}

impl<'a, Message: 'a> Child<'a, Message> {
    /// The interface's handle on `part`.
    fn from_part(part: Part<'a, Message>) -> Self {
        Self { part }
    }

    /// Declare on the part with the engine's builder, `declare`, then give
    /// the child a fresh preparation identity, as every declaration that
    /// changes what is planned does: a plan made before it was made from
    /// another child.
    fn redeclared(self, declare: impl FnOnce(Part<'a, Message>) -> Part<'a, Message>) -> Self {
        let mut child = Self::from_part(declare(self.part));
        child.refresh_preparation();
        child
    }

    /// Mark this child invalid unless `valid`
    /// (`household_layout::Child::invalid_unless`).
    fn invalid_unless(self, valid: bool) -> Self {
        Self::from_part(self.part.invalid_unless(valid))
    }

    /// The preparation identity in this child's note, which the binding
    /// tests compare with a plan's bindings.
    #[cfg(test)]
    fn preparation(&self) -> &PreparedId {
        &self.part.note().preparation
    }

    /// What this child is, which tests match on.
    #[cfg(test)]
    fn structure(&self) -> &Structure<'a, Native<'a, Message>> {
        self.part.structure()
    }

    /// What this child declares about sharing room, as the engine has it
    /// (`household_layout::Sharing`): for the test that a part of a view
    /// is declared as its words say.
    #[cfg(test)]
    pub(crate) fn sharing(&self) -> household_layout::Sharing {
        self.part.sharing()
    }

    /// For a leaf, the number its questions are known by
    /// (`layout_answers.rs`), which the tests of sharing name leaves by.
    #[cfg(test)]
    fn leaf_number(&self) -> Option<u64> {
        match self.part.structure() {
            Structure::Leaf(leaf) => Some(leaf.content().number()),
            Structure::Composition(_)
            | Structure::Frame(_)
            | Structure::Forms(_)
            | Structure::OwnRoot(_)
            | Structure::Scroller(_) => None,
        }
    }

    fn refresh_preparation(&mut self) {
        self.part.note_mut().preparation = PreparedId::new();
    }

    pub fn presentation(&self) -> Option<Presentation> {
        self.part.note().presentation
    }

    /// Report family-local information loss from prepared immutable data and
    /// this exact candidate geometry. This pure callback runs for trial queries
    /// too: it must not update a hover, registry, application state or perform
    /// work such as parsing, I/O or generation. Rebuild the Child on a content
    /// revision or presentation/dependency change; retain a clone only while
    /// its prepared snapshot is unchanged.
    pub fn report_information(
        mut self,
        source: SourceId,
        revision: u64,
        report: impl Fn(Level, &GeometryPlan) -> Vec<InformationLoss> + 'a,
    ) -> Self {
        self.part.note_mut().information = Some(SourceInformation {
            source,
            revision,
            report: Rc::new(report),
        });
        self.refresh_preparation();
        self
    }

    /// Name an accepted native box for section navigation. Multiple roles may
    /// describe the same box. Rebuilding refreshes the preparation identity.
    pub fn report_region(mut self, region: Region) -> Self {
        self.part.note_mut().regions.push(region);
        self.refresh_preparation();
        self
    }

    /// A scroller of the tree round `content`: `content` shown in a box
    /// that may be shorter than it along `way`, in which it scrolls
    /// (`household_layout::Child::scroller`). The box is never shorter
    /// that way than `from` answers, asked with the level, the renderer
    /// and the length the scroller has across its way, and it has no upper
    /// end (`household_layout::Ranges::from`). Its content is a child of
    /// this tree, planned with it and drawn from its plan in one native
    /// scrollable (`scroller::held`). A view's scroller and its strip
    /// are made by this (`view::scroller`, `view::sideways`).
    ///
    /// The two ends are closures here and not the engine's `Ranges`,
    /// because `Ranges` names the host and the kit's host type is private
    /// to this module.
    pub(crate) fn scroller(
        content: Self,
        way: household_layout::Way,
        from: impl Fn(Level, &Renderer, f32) -> f32 + 'a,
    ) -> Self {
        let range = household_layout::Ranges::from(from);
        Self::from_part(Part::scroller(content.part, way, range))
    }

    /// `Child::scroller` with an upper end: one that does not grow along
    /// its way is never longer that way than `up_to` answers, asked as
    /// `from` is (`household_layout::Ranges::up_to`).
    pub(crate) fn scroller_between(
        content: Self,
        way: household_layout::Way,
        from: impl Fn(Level, &Renderer, f32) -> f32 + 'a,
        up_to: impl Fn(Level, &Renderer, f32) -> f32 + 'a,
    ) -> Self {
        let range = household_layout::Ranges::from(from).up_to(up_to);
        Self::from_part(Part::scroller(content.part, way, range))
    }

    /// `Child::scroller` whose floor is only what a non-growing scroller may
    /// shrink down to (`household_layout::Ranges::down_to`), never raising a
    /// shorter content up to it.
    pub(crate) fn scroller_down_to(
        content: Self,
        way: household_layout::Way,
        from: impl Fn(Level, &Renderer, f32) -> f32 + 'a,
        up_to: Option<impl Fn(Level, &Renderer, f32) -> f32 + 'a>,
    ) -> Self {
        let mut range = household_layout::Ranges::down_to(from);
        if let Some(up_to) = up_to {
            range = range.up_to(up_to);
        }
        Self::from_part(Part::scroller(content.part, way, range))
    }

    /// Give this part a name (`view::Part::named`). The name is kept in the
    /// part's note and read by nothing in measuring or planning, so it
    /// does not change what was prepared: a plan made before is still this
    /// child's. Rendering in a view reads it for a part that is kept by
    /// its name (`Keys::of`).
    pub(crate) fn named(mut self, name: crate::said::Name) -> Self {
        self.part.note_mut().name = Some(name);
        self
    }

    /// Call this part `name`, unless it has a name (`named`).
    pub(crate) fn named_if_not(mut self, name: crate::said::Name) -> Self {
        self.part.note_mut().name.get_or_insert(name);
        self
    }

    /// Say what this part is in a list (`view::list`), kept in its note as a
    /// name is. An item of a list has its key for its name unless it was given
    /// another.
    pub(crate) fn in_list(mut self, is: InList) -> Self {
        let note = self.part.note_mut();
        if let InList::Item(item, _) = &is {
            note.name.get_or_insert_with(|| item.key.clone());
        }
        note.in_list = Some(is);
        self
    }

    /// Say that this part, a scroller, scrolls `list` (`view::list`), kept in
    /// its note as a name is.
    pub(crate) fn of_list(mut self, list: ScrolledList<'a, Message>) -> Self {
        self.part.note_mut().list = Some(list);
        self
    }

    /// Say this about the part (`view::IntoPart::tooltip`) on the window's one
    /// information card, or nothing now (`crate::said::TipText`). Like a name,
    /// it is kept in the part's note and read by nothing in measuring or
    /// planning, so it changes nothing that was prepared: a plan made before is
    /// still this child's, and the part asks its views no question more or
    /// fewer for it. Rendering reads it (`held`).
    pub(crate) fn tooltip(mut self, tip: TipText) -> Self {
        self.part.note_mut().tip = Some(tip);
        self
    }

    /// Say what this part's tip is, given what the view says of it: the part's
    /// own words, and in which order they stand. Whether the view speaks before
    /// or after this is one and the same.
    pub(crate) fn telling(
        mut self,
        tells: impl Fn(Level, f32, Option<TipText>) -> Option<TipText> + 'a,
    ) -> Self {
        self.part.note_mut().tells = Some(Rc::new(tells));
        self
    }

    /// Give this part a menu of its own (`view::IntoPart::menu`). Like a tip,
    /// it is kept in the part's note and read by nothing in measuring or
    /// planning. Rendering reads it (`held`). A part has one menu: what it has
    /// already it keeps, and that it was told another is a mistake of the view
    /// (`Self::menu_mistakes`).
    pub(crate) fn menu(mut self, source: MenuSource<'a, Message>) -> Self {
        let note = self.part.note_mut();
        note.menu_already = note.menu.is_some();
        note.menu.get_or_insert(source);
        self
    }

    /// Say whether this part is unseen (`view::IntoPart::unseen`), kept as a
    /// tip is.
    pub(crate) fn unseen(mut self, unseen: bool) -> Self {
        self.part.note_mut().unseen = Some(unseen);
        self
    }

    /// Say what the control in this part is called (`view::IntoPart::called`),
    /// kept as a tip is. What was said first stays: a component that names a
    /// control it was given by what stands beside it does not take away the
    /// name it came with.
    pub(crate) fn called(mut self, words: Rc<str>) -> Self {
        self.part.note_mut().called.get_or_insert(words);
        self
    }

    /// Say what is read beside the control in this part
    /// (`view::Part::beside`), kept as a tip is.
    pub(crate) fn beside(mut self, words: Rc<str>) -> Self {
        self.part.note_mut().says = Some(words);
        self
    }

    /// Say what the field of a form says of the control in this part (`view::Field`),
    /// kept as a tip is.
    pub(crate) fn in_a_field(mut self, field: InAField) -> Self {
        self.part.note_mut().field = Some(field);
        self
    }

    /// Say that this part is a box that is typed into (`Note::is_an_entry`).
    pub(crate) fn an_entry(mut self) -> Self {
        self.part.note_mut().is_an_entry = true;
        self
    }

    /// Say what the control in this part opens (`view::IntoPart::opens`),
    /// kept as [`Self::menu`] is. A control opens one thing: what it has
    /// already it keeps, and that it was told another is a mistake of the
    /// view (`Self::menu_mistakes`).
    pub(crate) fn opens(mut self, source: MenuSource<'a, Message>) -> Self {
        let note = self.part.note_mut();
        note.opens_already = note.opens.is_some();
        note.opens.get_or_insert(source);
        self
    }

    /// Say how far this leaf's box reaches past what is seen of it at a level
    /// (`household_layout::Child::seen_within`, which places it by that).
    pub(crate) fn seen_within(self, insets: impl Fn(Level) -> Sides + 'a) -> Self {
        Self::from_part(self.part.seen_within(insets))
    }

    /// Say whether this part is a control that asks for a menu
    /// (`Note::asks`).
    pub(crate) fn asking(mut self, asks: bool) -> Self {
        self.part.note_mut().asks = asks;
        self
    }

    /// Say what the component that made this part was given that it cannot be
    /// (`Note::mistake`).
    pub(crate) fn mistaken(mut self, mistake: Option<crate::problem::Mistake>) -> Self {
        self.part.note_mut().mistake = mistake;
        self
    }

    /// Say what finds the mistakes in the component that this part is, or in a
    /// menu that it was given
    /// (`Note::mistakes`).
    pub(crate) fn mistaking(
        mut self,
        mistakes: impl Fn(&Beside) -> Vec<crate::problem::Mistake> + 'a,
    ) -> Self {
        self.part.note_mut().mistakes.push(Rc::new(mistakes));
        self
    }

    /// What the view says about this part (`Note::words`).
    pub(crate) fn words(&self) -> crate::said::Words {
        self.part.note().words
    }

    /// What the view says about this part, for the view layer to write a
    /// word in. Nothing is declared by it: the view layer declares the
    /// part from the whole value, once (`view::Part::into_child`).
    pub(crate) fn words_mut(&mut self) -> &mut crate::said::Words {
        &mut self.part.note_mut().words
    }

    /// This part, painting `surface` in its own box when it is rendered
    /// (`crate::surface`), where it is given one: its fill and corners,
    /// and where the surface draws lines and the part is a row, a column
    /// or a wrap, a line in each gap between its parts (`gaps`).
    ///
    /// It is private to this module, and called where a part whose box
    /// is a placing widget is made and nowhere else: a row, a column or
    /// a wrap (`arranged_child`) and a frame with no chrome
    /// (`inset_child`). The box of a part of any other structure is a
    /// widget of the toolkit or no widget at all (a leaf's view, a
    /// scroller, the chrome of a frame with native chrome, a family of
    /// forms), and nothing of the kit paints in it: so there is no way to
    /// say a surface on one.
    ///
    /// Its edge is then seen, so nothing in it hangs over what is beside it
    /// (`household_layout::Child::with_a_seen_edge`).
    fn painted(mut self, surface: Option<crate::surface::Surface>) -> Self {
        if surface.is_some() {
            self = self.with_a_seen_edge();
        }
        self.part.note_mut().surface = surface;
        self.with_corners(surface.map(|surface| surface.corners))
    }

    /// Say what corners this part's own box is drawn with, by the value that it is drawn
    /// by, or that it has no such box (`Note::corners`)
    pub(crate) fn with_corners(mut self, corners: Option<crate::surface::Corners>) -> Self {
        self.part.note_mut().corners = corners;
        self
    }

    /// Whether this part's own surface is raised: it draws its shadow itself
    pub(crate) fn is_raised(&self) -> bool {
        let surface = self.part.note().surface;
        surface.is_some_and(|surface| surface.raised.is_some())
    }

    /// The corners of this part's own box ([`Self::with_corners`])
    pub(crate) fn corners(&self) -> Option<crate::surface::Corners> {
        self.part.note().corners
    }

    /// Say that something paints this part's box
    /// (`household_layout::Child::with_a_seen_edge`)
    fn with_a_seen_edge(self) -> Self {
        Self::from_part(self.part.with_a_seen_edge())
    }

    /// This part, whose surface highlights the part in it called `name`, or
    /// none (`Note::highlighted`).
    pub(crate) fn highlighting(mut self, name: Option<crate::said::Name>) -> Self {
        self.part.note_mut().highlighted = name;
        self
    }

    /// How many frames this part and everything it holds have, at
    /// `level`: those with native chrome first, then those with none
    /// (`frame::Chrome`). For a test that says which of the two a part
    /// was made with: nothing that is laid out tells them apart, since a
    /// toolkit container gives the widgets' tree its content's own state
    /// and its content's own node.
    #[cfg(test)]
    pub(crate) fn frames(&self, level: Level) -> [usize; 2] {
        fn count<Message>(part: &Part<'_, Message>, level: Level, found: &mut [usize; 2]) {
            match part.structure() {
                Structure::Leaf(_) => {}
                Structure::Composition(composition) => {
                    for child in composition.children() {
                        count(child, level, found);
                    }
                }
                Structure::OwnRoot(own) => {
                    for stage in own.stages() {
                        count(stage.part(), stage.level(level), found);
                    }
                }
                Structure::Frame(frame) => {
                    match frame.chrome() {
                        frame::Chrome::Native(_) | frame::Chrome::RowStop(_) => found[0] += 1,
                        frame::Chrome::None => found[1] += 1,
                    }
                    count(frame.content(), level, found);
                }
                Structure::Scroller(scroller) => count(scroller.content(), level, found),
                Structure::Forms(forms) => count(forms.select(level), level, found),
            }
        }
        let mut found = [0; 2];
        count(&self.part, level, &mut found);
        found
    }

    /// The most width this part has by its own wish
    /// (`household_layout::Child::cap_width`).
    pub(crate) fn cap_width(self, cap: f32) -> Self {
        self.redeclared(|part| part.cap_width(cap))
    }

    /// Squeezed no further than `floor`, which is asked with the renderer
    /// each time the part is measured
    /// (`household_layout::Child::shrinks_to`).
    pub(crate) fn shrinks_to(self, floor: impl Fn(Level, &Renderer) -> f32 + 'a) -> Self {
        self.redeclared(move |part| part.shrinks_to(floor))
    }

    /// In the middle of the width its holder has left over
    /// (`household_layout::Child::centre_width`). With the room at its sides it is no
    /// longer one box with corners, whatever it is by itself (`Note::corners`).
    pub(crate) fn centre_width(self) -> Self {
        self.redeclared(household_layout::Child::centre_width)
            .with_corners(None)
    }

    /// What the part at `path` in this child's tree at `level` is called
    /// ([`Names`]): its own name path where it has a name, the name path
    /// of the nearest named part that holds it, and whether it is the root.
    /// A path that names no part has the names of what is on the way to
    /// it and no name of its own.
    fn names_at(&self, level: Level, path: &[usize]) -> Names {
        let name_at = |steps: usize| {
            path.get(..steps)
                .and_then(|path| self.part.part_at(level, path))
                .and_then(|part| part.note().name.as_ref())
                .map(|name| name.as_str())
        };
        // The named parts on the way down to the part, the part not among
        // them.
        let mut round: Vec<&str> = (0..path.len()).filter_map(name_at).collect();
        let holder = round.join("/");
        let part = match name_at(path.len()) {
            Some(own) => {
                round.push(own);
                round.join("/")
            }
            None => String::new(),
        };
        Names {
            part,
            holder,
            root: path.is_empty(),
        }
    }

    /// The path of the part that the one at `path` is known by: its own, or
    /// where it has no name and is all that a named scroller or own root shows,
    /// that one's. Neither has a space of its own, and the design draws it and
    /// what it shows as one frame, with one name (`shown_by`). So a setting's
    /// control is `control` in every stage of its row, though in the last that
    /// is the name of the strip it scrolls in. None where the part is known by
    /// no name.
    fn known_at<'p>(&self, level: Level, path: &'p [usize]) -> Option<&'p [usize]> {
        let mut path = path;
        loop {
            if !self.names_at(level, path).part.is_empty() {
                return Some(path);
            }
            path = path.split_last()?.1;
            let holder = self.part.part_at(level, path)?;
            if !shows_one_part(holder.structure()) {
                return None;
            }
        }
    }

    /// A problem the engine found in this child's tree at `level`, with
    /// names in place of its path (`names_at`).
    fn named_problem(&self, level: Level, problem: Problem) -> NamedProblem {
        let path = match &problem {
            Problem::NeverChosen { list, .. } | Problem::PartlyHidden { list, .. } => list,
            Problem::AtFloor { scroller, .. }
            | Problem::NotARange { scroller, .. }
            | Problem::GrowsPastItsEnd { scroller } => scroller,
            Problem::CapBelowLeast { part, .. } | Problem::NoPlan { part, .. } => part,
        };
        NamedProblem {
            names: self.names_at(level, path),
            problem,
        }
    }

    /// The problems measuring finds in this child's tree at `level`, the
    /// same in every room (`household_layout::Child::problems_in_any_room`):
    /// the stages that are empty or never chosen, the caps below the least
    /// width their part can have and the scrollers whose ends are no range
    /// or that grow past their end, each with the name path of the part it
    /// is about and of the part that holds it. The parts inside a scroller
    /// are parts of this tree and are looked at with the rest. Nothing is
    /// planned.
    pub(crate) fn problems_in_any_room(
        &self,
        level: Level,
        renderer: &Renderer,
    ) -> Vec<NamedProblem> {
        self.part
            .problems_in_any_room(level, renderer)
            .into_iter()
            .map(|problem| self.named_problem(level, problem))
            .collect()
    }

    /// What `planned` shows, which is what the engine's planning of this
    /// child at `level` gave: the plan it was laid out from, or why it has
    /// none. Each problem has the name path of the part it is about and of
    /// the part that holds it. This child is not planned again.
    ///
    /// A failure is one problem: the part that does not fit. A plan gives
    /// the scrollers in it that are left at their floor with content
    /// hidden (`household_layout::Child::problems_planned`), at any depth:
    /// what a scroller scrolls is in the plan.
    pub(crate) fn problems_planned(
        &self,
        level: Level,
        renderer: &Renderer,
        planned: Result<&household_layout::Plan, &household_layout::Failure>,
    ) -> Vec<NamedProblem> {
        self.part
            .problems_planned(level, renderer, planned)
            .into_iter()
            .map(|problem| self.named_problem(level, problem))
            .collect()
    }

    /// Every named part in `plan`, the engine's plan that this child made
    /// at `level`: its path, its box and what the view says about it
    /// (`Note::words`), in the order planning placed them. This child is
    /// not planned again.
    ///
    /// A path is the names of the named parts round it, outermost first,
    /// and its own, joined by `/`: a part named `label` in a part named
    /// `setting-row` is `setting-row/label`. A part with no name adds
    /// nothing to the path of what it holds.
    ///
    /// What a scroller scrolls is in `plan` like any other part: the boxes
    /// of the parts inside it are where they are before anything is
    /// scrolled, and may lie outside the scroller's box.
    ///
    /// `origin` is where the plan's own corner stands in the room it was
    /// made in (`household_layout::Chosen::position`), and each box is
    /// given from that room's corner.
    ///
    /// The plan is walked with the parts that made it
    /// (`household_layout::Child::walk`); a layout that does not call this
    /// pays nothing for the names.
    fn named_parts(
        &self,
        level: Level,
        plan: &household_layout::Plan,
        origin: cosmic::iced::Point,
    ) -> Vec<shown::NamedPart> {
        let mut found = Vec::new();
        // The names on the way down to the node being visited, each with
        // the depth of its node.
        let mut above: Vec<(usize, crate::said::Name)> = Vec::new();
        self.part.walk(level, plan, |visit| {
            let depth = visit.path.len();
            above.retain(|(at, _)| *at < depth);
            if visit.plan.is_hidden() {
                return;
            }
            let note = visit.part.note();
            if let Some(name) = &note.name {
                above.push((depth, name.clone()));
            }
            let path = above
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join("/");
            let size = visit.plan.size();
            let corner =
                cosmic::iced::Point::new(origin.x + visit.position.x, origin.y + visit.position.y);
            if note.name.is_some() {
                found.push(shown::NamedPart {
                    path: path.clone(),
                    bounds: cosmic::iced::Rectangle::new(
                        corner,
                        Size::new(size.width, size.height),
                    ),
                    words: note.words,
                    stage: visit
                        .part
                        .stage_shown(visit.level, visit.plan)
                        .map(|stage| stage.number),
                    shows: Self::shown_by(visit.part, visit.level, visit.plan),
                });
            }
        });
        found
    }

    /// The mistakes in what `plan`, which this child made at `level`, says of
    /// menus, each with the names of the part it is about:
    ///
    /// - a part that has a menu and no name to know it by (`known_at`);
    /// - a part known by the name of what holds it, where the holder was given
    ///   a menu with the same word: the two menus would be one to the window;
    /// - a control that was told what it opens and had that already;
    /// - a control that asks for a menu where no part round it, and not the
    ///   control itself, was given one.
    ///
    /// They are read from what the view said, whatever the menus hold now.
    pub(crate) fn menu_mistakes(
        &self,
        level: Level,
        plan: &household_layout::Plan,
    ) -> Vec<(Names, crate::problem::Mistake)> {
        use crate::problem::Mistake;
        let mut found = Vec::new();
        // The parts with a menu on the way down to the node being visited
        let mut above: Vec<HasMenu> = Vec::new();
        self.part.walk(level, plan, |visit| {
            let depth = visit.path.len();
            above.retain(|holder| holder.depth < depth);
            if visit.plan.is_hidden() {
                return;
            }
            let note = visit.part.note();
            let mut mistaken = |mistake| found.push((self.names_at(level, visit.path), mistake));
            if note.menu.is_some() || note.opens.is_some() {
                let part = HasMenu {
                    depth,
                    known_at: self.known_at(level, visit.path).map(<[usize]>::to_vec),
                    menu: note.menu.is_some(),
                    opens: note.opens.is_some(),
                };
                if part.known_at.is_none() {
                    mistaken(Mistake::MenuWithNoName);
                } else if above.iter().any(|holder| part.is_one_with(holder)) {
                    mistaken(Mistake::MenuOfItsHoldersName);
                }
                above.push(part);
            }
            if note.menu_already {
                mistaken(Mistake::MenuAlready);
            }
            if note.opens_already {
                mistaken(Mistake::OpensAlready);
            }
            if note.asks && above.is_empty() {
                mistaken(Mistake::OpensNothing);
            }
        });
        found
    }

    /// The mistakes that the components in `plan`, which this child made at
    /// `level`, found in what they were given (`Child::mistaken`), each with the
    /// names of its part.
    pub(crate) fn component_mistakes(
        &self,
        level: Level,
        plan: &household_layout::Plan,
    ) -> Vec<(Names, crate::problem::Mistake)> {
        let mut found = Vec::new();
        // What the parts on the way down to the one being visited call the
        // control in them, each with its depth
        let mut above: Vec<(usize, Rc<str>)> = Vec::new();
        // The field that the one being visited is in: its depth, its names, and how many
        // boxes were found in it
        let mut field: Option<(usize, Names, usize)> = None;
        self.part.walk(level, plan, |visit| {
            let depth = visit.path.len();
            above.retain(|(holder, _)| *holder < depth);
            field.take_if(|(holder, ..)| *holder >= depth);
            if visit.plan.is_hidden() {
                return;
            }
            let note = visit.part.note();
            above.extend(note.called.clone().map(|called| (depth, called)));
            let called = above.last().map(|(_, called)| called.clone());
            if note.field.is_some() {
                field = Some((depth, self.names_at(level, visit.path), 0));
            }
            if let Some((_, names, entries)) = field.as_mut().filter(|_| note.is_an_entry) {
                *entries += 1;
                if *entries == 2 {
                    found.push((names.clone(), crate::problem::Mistake::TwoEntriesInAField));
                }
            }
            let beside = Beside::new(called, None);
            let of_the_value = note.mistakes.iter().flat_map(|mistakes| mistakes(&beside));
            for mistake in note.mistake.into_iter().chain(of_the_value) {
                found.push((self.names_at(level, visit.path), mistake));
            }
        });
        found
    }

    /// What `part` shows in its box in `plan`, which it made at `level`,
    /// by what that was made as (`view::NamedPart::shows`).
    ///
    /// A part with a space of its own, and a component, show themselves:
    /// what their words say they were made as. An own root has no space of
    /// its own, and its box is its stage's: it shows what the stage it is
    /// in shows, and that stage is the one its plan records
    /// (`household_layout::Child::stage_shown`). A scroller has none
    /// either: it shows what its content shows, in the content's plan,
    /// which is the scroller's one placement.
    fn shown_by(
        part: &Part<'a, Message>,
        level: Level,
        plan: &household_layout::Plan,
    ) -> crate::said::Made {
        if let Some(stage) = part.stage_shown(level, plan) {
            return Self::shown_by(stage.part, stage.level, stage.plan);
        }
        match (part.structure(), plan.children().first()) {
            (Structure::Scroller(scroller), Some(content)) => {
                Self::shown_by(scroller.content(), level, content.plan())
            }
            (
                Structure::Leaf(_)
                | Structure::Composition(_)
                | Structure::Frame(_)
                | Structure::Forms(_)
                | Structure::OwnRoot(_)
                | Structure::Scroller(_),
                _,
            ) => part.note().words.made,
        }
    }

    /// The engine's finished plan as the interface's plan, bound to this
    /// child, the child it was planned from, at the level it was planned
    /// at: the one way from an engine plan to a plan that can be rendered,
    /// and the one walk that binds plans. `query_at`, a view's root and
    /// the choice of a stage (`StagePlan::from_core`) all come here.
    ///
    /// What binding is. Every node of a plan records which children made it
    /// (`GeometryPlan::bindings`: a child's preparation identity and the
    /// level), and a child that reports information adds its report on the
    /// node it made (`source_reports`), made by its callback from that node.
    /// `render` draws a node only for a child whose binding it carries, so a
    /// plan can be committed only by the children it was planned from, and
    /// only the reports of the plan that is committed are published.
    ///
    /// Why it is apart from planning. Planning is geometry: where each part
    /// goes and whether it fits. Preparation identities and reports belong
    /// to the widgets, not to the geometry, and the planner lives in a
    /// crate that knows nothing of them (household-layout). Binding also
    /// needs only the plan that is kept: planning makes and discards trial
    /// plans (a stage that does not fit is dropped, and an own root tries
    /// its stages in turn), and those need no binding. So planning
    /// (`household_layout::Child::plan_width`, and the compositions' and the
    /// frame's planning) makes plans with no bindings and no reports, and
    /// whoever keeps a plan calls this once on it, which makes the
    /// interface's plan of the engine's (`GeometryPlan::from_core`) and
    /// binds that.
    ///
    /// How the walk pairs a node with the child that made it: by the rule
    /// planning follows, one arm per kind (`Commit::bind`). Which part of
    /// its parent a placement is of is the placement's index, by the
    /// engine's one rule for a step (`household_layout::Placed::index`).
    /// The form selected at the level made the very node the family
    /// returns, so that node is bound twice: by the form, then by the
    /// family.
    ///
    /// A hidden node was returned at once by the hidden child that was asked
    /// for it (a hidden family, frame, scroller or composition returns
    /// before asking what it holds), so it is bound by that child alone and
    /// nothing below it is visited. A placement whose index names no child,
    /// or a plan of a frame, a scroller or an own root without its
    /// placement, cannot come from the child's own planning; the walk
    /// leaves that part unbound, and `render` refuses it.
    ///
    /// The order is the order planning bound in when it did it as it went:
    /// what is below a node is bound before the node itself, and a family's
    /// form before the family. So each node ends with the same bindings and
    /// reports in the same order, and each report callback is given the
    /// node as it was then: every node below it bound and reported, the
    /// node's earlier bindings and reports in place, and its own binding.
    /// Each node is finished when it is bound, because binding runs on the
    /// finished plan: planning makes a part's plan in two steps, and the
    /// second changes what the first returned (the heights, and where each
    /// part stands down the page), but both are over before anything is
    /// bound. A form's node is the family's, raised to the room where the
    /// family grows in height, which the form, given that growth, has done
    /// (`household_layout::Child::grow_height_in_effect`).
    ///
    /// The one difference from binding as planning went: a report callback
    /// now runs once for each node of the finished plan that its child
    /// made, and no longer also for the trial plans that were discarded or
    /// for plans that failed. A report callback must be pure
    /// (`report_information`), so what it reports is the same.
    fn bind_geometry(&self, level: Level, plan: &household_layout::Plan) -> GeometryPlan {
        let mut bound = GeometryPlan::from_core(plan);
        self.part.bind(level, &mut bound);
        bound
    }

    pub fn view(&self, level: Level) -> Element<'a, Message> {
        if self.part.is_hidden(level) {
            return widget::space().width(0).height(0).into();
        }
        // A bare leaf's own view is the leaf's view itself: what holds it (a
        // tab strip, a native row) reads its lengths from it and finds its
        // state at the root of its tree. Every other part's own view is the
        // part rendered from the plan of its own size (`FixedComponent`).
        let note = self.part.note();
        match self.part.structure() {
            Structure::Leaf(leaf)
                if note.decorator.is_none()
                    && note.presentation.is_none()
                    && note.information.is_none() =>
            {
                let beside =
                    Beside::new(note.called.clone(), note.says.clone()).within(note.field.clone());
                leaf.content().build(level, &beside)
            }
            Structure::Leaf(_)
            | Structure::Composition(_)
            | Structure::Frame(_)
            | Structure::Forms(_)
            | Structure::OwnRoot(_)
            | Structure::Scroller(_) => Element::new(FixedComponent {
                child: self.clone(),
                level,
                ground: crate::surface::Ground::here(),
                content: widget::space().into(),
            }),
        }
    }

    /// The engine's measurement of the part (`household_layout::Child::query`).
    pub fn query(&self, level: Level, renderer: &Renderer) -> MeasuredSize {
        self.part.query(level, renderer).into()
    }

    /// Every problem found in this child's tree at `level`, planned in
    /// `available`: the check for a test of a view to call, on the child it
    /// gives a stage (`household_layout::Child::problems`).
    ///
    /// It returns, as plain values with the path to each part: the stages
    /// of an own root that can never be chosen (`Problem::NeverChosen`),
    /// the stages hidden while another stage of their list shows
    /// (`Problem::PartlyHidden`), a cap below the least width its part
    /// can have (`Problem::CapBelowLeast`), a scroller whose range ends
    /// below where it starts (`Problem::NotARange`) or that grows along
    /// its way and has an upper end (`Problem::GrowsPastItsEnd`), the
    /// parts that declare growth and are left at their floor in that room
    /// (`Problem::AtFloor`: a leaf that takes a range of heights wherever
    /// it is at its floor, and a scroller of the tree only where that
    /// hides some of its content), and, when the tree has no plan there,
    /// that it has none (`Problem::NoPlan`). An empty list is a tree with
    /// none of these at this level in this room.
    /// Laying out never calls it, and it costs more than a layout: it
    /// measures every stage of every own root.
    ///
    /// ```ignore
    /// let page = settings_page(&model);
    /// let found = page.problems(Level::Preferred, &renderer, Size::new(900.0, 600.0));
    /// assert!(found.is_empty(), "{found:?}");
    /// ```
    pub fn problems(&self, level: Level, renderer: &Renderer, available: Size) -> Vec<Problem> {
        self.part.problems(level, renderer, core_size(available))
    }

    /// Allocate first, then measure native content at its allocated width with
    /// unbounded height. Thus a clipped height can never certify a fit. A useful
    /// minimum narrower than intrinsic width must be explicitly declared.
    // The engine makes the plan (`household_layout::Child::query_at`), and
    // it is given as the interface has it, bound to this child with its
    // reports (`bind_geometry`), which is what is rendered.
    pub fn query_at(
        &self,
        level: Level,
        renderer: &Renderer,
        available: Size,
    ) -> Result<GeometryPlan, AllocationError> {
        self.part
            .query_at(level, renderer, core_size(available))
            .map(|plan| self.bind_geometry(level, &plan))
    }

    /// Plan this child in `width` × `height`, as its parent does
    /// (`household_layout::Child::plan_width`): the plan has no bindings
    /// and no reports, which `query_at` adds to the plan it returns
    /// (`bind_geometry`).
    #[cfg(test)]
    fn plan_width(
        &self,
        level: Level,
        renderer: &Renderer,
        width: f32,
        height: f32,
    ) -> Result<GeometryPlan, AllocationError> {
        self.part
            .plan_width(level, renderer, width, height)
            .map(|plan| GeometryPlan::from_core(&plan))
    }

    /// This child rendered from `plan`, which it made at `level`, in a
    /// box of the plan's size with the part at its corner (`render_in`):
    /// what a list of the layout module, a pop-up and a part's own view
    /// lay out. What is laid out is the plan's size whatever limits it is
    /// given, and what differs from the plan is recorded in `faults`
    /// when it is laid out ([`Fault`]).
    ///
    /// None of the three has a view's key (`render_in`), so a scroller
    /// in what they render keeps its reading position by its place in
    /// the tree of widgets. A pop-up that is given a name has one
    /// (`popup::RetainedGeometry::known_by`).
    fn render(&self, level: Level, plan: &GeometryPlan, faults: &Faults) -> Element<'a, Message> {
        self.render_in(
            level,
            plan,
            cosmic::iced::Point::ORIGIN,
            plan.size,
            faults,
            None,
        )
    }

    /// This child rendered from `plan`, which it made at `level`, as one
    /// placing widget of `size` with the part at `position` in it
    /// (`placing::Placing`, `Commit::held`): the root of what is rendered.
    /// What is laid out is `size` whatever limits it is given, and what
    /// differs from the plan is recorded in `faults` when it is laid out
    /// ([`Fault`]). A plan that is not this child's renders nothing in
    /// that box, and that is recorded.
    ///
    /// `view` is the view whose stage this is, where it is one's. What is rendered
    /// stands on the ground that is held here (`surface::Ground`).
    fn render_in(
        &self,
        level: Level,
        plan: &GeometryPlan,
        position: cosmic::iced::Point,
        size: Size,
        faults: &Faults,
        view: Option<OfAView<'_>>,
    ) -> Element<'a, Message> {
        let alike = view.map(|view| Alike::in_view(&self.part, level, plan, view.key));
        let alike = alike.as_deref().unwrap_or_default();
        let rendering = Rendering {
            faults,
            ground: crate::surface::Ground::here(),
            keys: view.map(|view| Keys::of_a_view(view, alike)),
            #[cfg(feature = "a11y")]
            items: None,
            one_stop: None,
            row_is_stop: false,
            called: None,
            says: None,
            field: None,
            beside: 0.0,
        };
        let root = Path::root();
        let part = self.part.held(level, plan, position, &root, &rendering);
        Placing::of(size, root, [part], faults.clone()).into()
    }

    /// Reserve the full width allocated by the parent, keeping the inner
    /// component's natural geometry and reports intact. Useful for wrapping
    /// navigation followed by trailing controls: a short final row must not
    /// move those controls into space already allocated to navigation.
    pub fn fill_width(self) -> Self {
        Self::from_part(self.part.fill_width())
    }

    /// Reserve exact dimensions for this prepared component. A dimension below
    /// its measured useful minimum is raised to that minimum; insufficient
    /// available space fails the stage rather than shrinking the request.
    /// Apply this to the expanded form, before declaring a collapsed form.
    /// The inner child remains an ordinary nested composition and keeps its
    /// reports and native state. Values must be finite and nonnegative; any
    /// other makes the child invalid (`invalid_unless`).
    pub fn fixed_dimensions(self, width: Option<f32>, height: Option<f32>) -> Self {
        Self::from_part(self.part.fixed_dimensions(width, height))
    }

    /// Decorate this component's rendered content without changing its geometry.
    /// Useful ranges, structured forms and exact-level queries stay unchanged.
    /// Apply only styling round the existing component box: no padding, size
    /// changes or overflow. Native commits verify the decorated size and
    /// reject a disagreeing stage. The decorator is given one widget, which
    /// is the component at its plan's size: it does not reach the
    /// component's own parts, and so cannot place them again. A decoration
    /// that aligns what it is given by moving its parts (`crate::Level`)
    /// therefore finds nothing to move and does nothing: a part of a layout
    /// is aligned by its plan. Factories and decorators must be free of
    /// application side effects. Hidden forms are never decorated.
    ///
    /// The edge of the component's box is then seen, as what decorates a box paints
    /// it: a word in it does not hang over what is beside it.
    pub fn map_view(
        mut self,
        decorate: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
    ) -> Self {
        self = self.map_view_unseen(decorate);
        self.with_a_seen_edge()
    }

    /// Decorate this component's rendered content without changing its geometry
    /// or giving it a seen edge: for a wrapper that paints nothing and only
    /// reports to assistive technology.
    pub(crate) fn map_view_unseen(
        mut self,
        decorate: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
    ) -> Self {
        let note = self.part.note_mut();
        note.decorator = Some(match note.decorator.take() {
            Some(previous) => Rc::new(move |content| decorate(previous(content))),
            None => Rc::new(decorate),
        });
        self.refresh_preparation();
        self
    }

    /// How readily this part gives width up in a shortage; zero protects
    /// its preferred width. It is about width only: in a column short of
    /// height every part that takes a range of heights gives height,
    /// whatever its weight.
    ///
    /// Finite and nonnegative; any other weight makes the child invalid
    /// (`invalid_unless`), as for `grow` and `grow_height`.
    pub fn weight(self, weight: f32) -> Self {
        self.redeclared(|part| part.weight(weight))
    }

    /// Share surplus only after shrinking has finished.
    pub fn grow(self, grow: f32) -> Self {
        self.redeclared(|part| part.grow(grow))
    }

    /// Share surplus height in a column independently of width growth. Native
    /// content keeps its measured height floor; a declared viewport expands.
    pub fn grow_height(self, grow: f32) -> Self {
        self.redeclared(|part| part.grow_height(grow))
    }

    /// Explicit component permission to omit this form. No layout slot, gap,
    /// event target, overlay or accessibility node is built for hidden children.
    pub fn hidden_when(self, hidden: impl Fn(Level) -> bool + 'a) -> Self {
        self.redeclared(move |part| part.hidden_when(hidden))
    }

    pub fn round_width_up(self) -> Self {
        self.redeclared(|part| part.round_width_up())
    }

    /// Set the desired width independently of the measured useful minimum.
    /// A parent may allocate less down to that minimum; when the minimum is
    /// larger than the requested width it remains authoritative. Geometry is
    /// remeasured at the allocated width, including wrapping and chrome.
    pub fn preferred_width(self, width: f32) -> Self {
        self.redeclared(|part| part.preferred_width(width))
    }

    /// Derive a preferred width from the same prepared data and renderer as
    /// the component, without replacing its independently measured minimum.
    pub fn preferred_width_with(
        self,
        preferred: impl Fn(Level, &Renderer, MeasuredSize) -> f32 + 'a,
    ) -> Self {
        self.redeclared(move |part| {
            part.preferred_width_with(move |level, renderer: &Renderer, measured: Measured| {
                preferred(level, renderer, measured.into())
            })
        })
    }

    /// Declare a finite, nonnegative useful width floor. If native intrinsic
    /// width is smaller (including an all-Fill subtree reporting zero), the
    /// preferred offer is raised to the floor. A native leaf with positive
    /// infinite intrinsic width is probed at this declared floor; only a finite
    /// fitting native result can use the floor as its initial preferred offer.
    /// Native content is measured again
    /// at its allocated width, including the actual height of wrapping text.
    /// The component is responsible for making that form usable.
    pub fn minimum_width(self, minimum: impl Fn(Level, Size) -> f32 + 'a) -> Self {
        self.redeclared(move |part| {
            part.minimum_width(move |level, preferred: household_layout::Size| {
                minimum(level, toolkit_size(preferred))
            })
        })
    }

    /// A useful width floor measured from prepared native content using the
    /// query's renderer. The callback is pure and must capture the same data,
    /// typography and presentation as this component's selected view.
    pub fn minimum_width_with(self, minimum: impl Fn(Level, &Renderer, Size) -> f32 + 'a) -> Self {
        self.redeclared(move |part| {
            part.minimum_width_with(
                move |level, renderer: &Renderer, preferred: household_layout::Size| {
                    minimum(level, renderer, toolkit_size(preferred))
                },
            )
        })
    }
}

/// The widgets' half of the engine, over the engine's parts: binding a
/// finished plan to the parts it was planned from (`bind`), and rendering
/// it as what a placing widget holds (`held`). The engine plans;
/// these walk the plan and the parts together, one arm per kind, reading
/// the parts through the engine's read access and the widgets' bookkeeping
/// from each part's note.
trait Commit<'a, Message> {
    /// The walk of `Child::bind_geometry`, over a node in place.
    fn bind(&self, level: Level, plan: &mut GeometryPlan);

    /// What a holder holds for this part (`placing::Held`), rendered from
    /// `plan` to stand at `position` in the holder's box. `at` is where
    /// `plan` is in the plan that is rendered ([`Path`]). `Err`, with the
    /// part's path, where `plan` was not made for this part: nothing is
    /// built for it, and its holder records that
    /// (`placing::Placing::of`).
    ///
    /// In order:
    ///
    /// 1. A plan that was not bound to this part at this level is not the
    ///    part's.
    /// 2. A hidden plan is an empty placing widget of the plan's size,
    ///    which is no size, and publishes nothing. The engine leaves a
    ///    hidden part out of its holder's plan, so this is met at the
    ///    root of what is rendered.
    /// 3. By its structure, the part is: a leaf, its native view; a
    ///    composition, a placing widget of the node's size that holds
    ///    each placement's part at the placement's position; an own
    ///    root, a placing widget of the node's size that holds the stage
    ///    its plan records; a frame, its native chrome round its content,
    ///    or with no chrome a placing widget of the frame's own box that
    ///    holds the content (`frame::held`); a scroller, a scrollable
    ///    round its content (`scroller::held`); forms, the form chosen,
    ///    which has the family's own node and path. A plan that lacks
    ///    what the structure needs was made for another part.
    /// 4. What the part publishes, its regions and its reports in the
    ///    plan, goes on the outermost thing held for it. A part with a
    ///    decorator is held as the decoration, a native widget, round a
    ///    placing widget of the part's size that holds step 3's thing at
    ///    its corner; any other part is step 3's thing itself.
    /// 5. A part with a tip (`Child::tooltip`) is a source of the window's
    ///    one information card: step 4's thing is wrapped as one
    ///    (`crate::hover_card::tip`), the same whether the tip says words
    ///    now or nothing. The source is the part's box, so a leaf's bare
    ///    view, which may be smaller than its box, is put in a placing
    ///    widget of the box's size first (`placing::Held::made_a_source`).
    /// 6. A part with a menu is the source of it, in the same way: step 5's
    ///    thing is wrapped as the source of what its control opens
    ///    (`Child::opens`), and that as the source of the part's own menu
    ///    (`Child::menu`), the same whether a menu has rows now or none. The
    ///    identity is what the part is known by in its view
    ///    (`Keys::of`): a part known by none, or outside a view,
    ///    has none, and declares nothing.
    ///    An item of a list is then wrapped as one for assistive technology
    ///    (`told::ToldAsAnItem`), where the toolkit was built to tell it.
    /// 7. A part that was told whether it is unseen (`Child::unseen`) is
    ///    wrapped so that it can be, its tip and its menus with it, and the
    ///    same whether it is now (`unseen::Unseen`).
    /// 8. A named part of a view is kept by its name: step 7's thing is
    ///    wrapped in the keeper (`kept::KeepsState`), which the holder
    ///    matches by the part's key (`Keys::kept_under`).
    fn held(
        &self,
        level: Level,
        plan: &GeometryPlan,
        position: cosmic::iced::Point,
        at: &Path,
        rendering: &Rendering<'_>,
    ) -> Result<Held<'a, Message>, Path>;
}

impl<'a, Message: 'a> Commit<'a, Message> for Part<'a, Message> {
    fn bind(&self, level: Level, plan: &mut GeometryPlan) {
        if !plan.hidden {
            match self.structure() {
                Structure::Leaf(_) => {}
                Structure::Composition(composition) => {
                    for placed in &mut plan.children {
                        if let Some(child) = composition.children().get(placed.index) {
                            child.bind(level, &mut placed.geometry);
                        }
                    }
                }
                Structure::Frame(frame) => {
                    if let Some(placed) = plan.children.first_mut() {
                        frame.content().bind(level, &mut placed.geometry);
                    }
                }
                // A scroller's one placement was made by its content, at
                // the same level.
                Structure::Scroller(scroller) => {
                    if let Some(placed) = plan.children.first_mut() {
                        scroller.content().bind(level, &mut placed.geometry);
                    }
                }
                Structure::Forms(forms) => forms.select(level).bind(level, plan),
                // The one placement was made by the stage the plan records,
                // at that stage's level (`household_layout::OwnRoot`). The
                // other stages made no node, so nothing of theirs is bound
                // and none of their reports is made.
                Structure::OwnRoot(own) => {
                    if let Some(placed) = plan.children.first_mut()
                        && let Some(stage) = own.stage(placed.index)
                    {
                        stage.part().bind(stage.level(level), &mut placed.geometry);
                    }
                }
            }
        }
        plan.bindings.push((self.note().preparation.clone(), level));
        if !plan.hidden
            && let Some(information) = &self.note().information
        {
            let losses = (information.report)(level, plan);
            plan.source_reports.push(SourceReport {
                source: information.source,
                revision: information.revision,
                presentation: self.note().presentation,
                level,
                size: plan.size,
                losses,
                owner: self.note().preparation.clone(),
            });
        }
    }

    fn held(
        &self,
        level: Level,
        plan: &GeometryPlan,
        position: cosmic::iced::Point,
        at: &Path,
        rendering: &Rendering<'_>,
    ) -> Result<Held<'a, Message>, Path> {
        let note = self.note();
        #[cfg(feature = "a11y")]
        let items = rendering.items;
        let one_stop = rendering.one_stop;
        // 1. The plan is not the part's.
        let bound = plan
            .bindings
            .iter()
            .any(|(id, planned_level)| id == &note.preparation && *planned_level == level);
        if !bound {
            return Err(at.clone());
        }
        // 2. The plan is hidden.
        if plan.hidden {
            let nothing = Placing::of(plan.size, at.clone(), [], rendering.faults());
            return Ok(Held::filling(
                nothing.into(),
                position,
                plan.size,
                at.clone(),
            ));
        }
        let keys = rendering.keys;
        let known = keys.and_then(|keys| keys.of(note, at));
        let known = known.as_deref();
        let key = keys.and_then(|keys| keys.kept_under(self.structure(), note, known));
        let alike = keys.zip(known).and_then(|(keys, known)| {
            keys.alike_in(note, || Alike::in_holder(self, level, plan, known))
        });
        let rendering = &rendering.of_a_part(note, known, at, alike.as_deref());
        let _ground = rendering.ground.hold();
        // 3. By structure. Inside a decoration the thing stands at the
        // corner, and the decoration stands at the position.
        let within = match note.decorator {
            Some(_) => cosmic::iced::Point::ORIGIN,
            None => position,
        };
        let thing = match self.structure() {
            Structure::Leaf(leaf) => {
                // A leaf's own plan always records the sizes its view may
                // take (`household_layout::Plan::leaf_sizes`).
                let Some(sizes) = plan.native_size else {
                    return Err(at.clone());
                };
                let ranges = matches!(leaf.height(), LeafHeight::Range { .. });
                let beside = Beside::new(rendering.called.cloned(), rendering.says.cloned())
                    .within(rendering.field.cloned());
                let texts = rendering
                    .keys
                    .map(|keys| keys.hold_a_leaf(note.name.as_ref(), at));
                let view = leaf.content().build(level, &beside);
                drop(texts);
                Held::view(view, within, plan.size, at.clone(), sizes, ranges)
            }
            Structure::Composition(composition) => {
                // A wrap's lines are not widgets: the positions say where
                // every part of every line is.
                let parts = plan.children.iter().map(|placed| {
                    let placed_at = at.below(placed.index);
                    match composition.children().get(placed.index) {
                        Some(part) => part.held(
                            level,
                            &placed.geometry,
                            placed.position,
                            &placed_at,
                            &rendering.of_a_part_in(placed, plan),
                        ),
                        None => Err(placed_at),
                    }
                });
                let placing = Placing::of(plan.size, at.clone(), parts, rendering.faults());
                let heading = plan
                    .children
                    .first()
                    .and_then(|first| composition.children().get(first.index))
                    .and_then(|part| part.note().in_list.as_ref());
                let placing = if matches!(note.in_list, Some(InList::Column { .. })) {
                    placing.with_group_gap(composition.spacing())
                } else {
                    placing
                };
                let placing = match heading {
                    Some(InList::Heading(crate::list_state::Heading::Sticky(shift))) => {
                        placing.with_heading(shift.clone(), rendering.ground)
                    }
                    _ => placing,
                };
                let placing = match note.surface {
                    Some(surface) => placing.painting(
                        surface,
                        gaps(composition.arrangement(), plan),
                        note.highlighted
                            .as_ref()
                            .and_then(|name| highlighted_part(composition.children(), plan, name)),
                    ),
                    None => placing,
                };
                Held::filling(placing.into(), within, plan.size, at.clone())
            }
            Structure::OwnRoot(own) => {
                // The stage the plan records, at that stage's level: the
                // one chosen when the plan was made, and never chosen
                // again here (`household_layout::OwnRoot`).
                let Some((placed, stage)) = plan
                    .children
                    .first()
                    .and_then(|placed| Some((placed, own.stage(placed.index)?)))
                else {
                    return Err(at.clone());
                };
                let stage = stage.part().held(
                    stage.level(level),
                    &placed.geometry,
                    placed.position,
                    &at.below(placed.index),
                    &rendering
                        .of_a_part_in(placed, plan)
                        .of_what_is_shown_alone(),
                );
                let placing = Placing::of(plan.size, at.clone(), [stage], rendering.faults());
                Held::filling(placing.into(), within, plan.size, at.clone())
            }
            Structure::Frame(frame) => {
                frame::held(frame, level, plan, within, at, rendering, note.surface)?
            }
            Structure::Scroller(scroller) => {
                // A list's scroller is the same one whatever it is called in
                // another stage, and is kept as the list it scrolls. Any other
                // keeps its reading position by its name, as every part keeps
                // what is in it (step 8).
                let list = note.list.as_ref();
                let kept_under = list.and_then(|list| rendering.keys.map(|_| list.kept_under()));
                let keeps = scroller::Keeps { kept_under, list };
                scroller::held(scroller, level, plan, within, at, rendering, keeps)?
            }
            Structure::Forms(forms) => {
                forms
                    .select(level)
                    .held(level, plan, within, at, &rendering.of_the_form(known))?
            }
        };
        // 4. What the part publishes, on the outermost thing held for it.
        let own = Published {
            regions: note.regions.clone(),
            reports: plan
                .source_reports
                .iter()
                .filter(|report| report.owner == note.preparation)
                .cloned()
                .collect(),
        };
        let held = match &note.decorator {
            None => thing.publishing(own),
            Some(decorate) => {
                let inside = Placing::of(plan.size, at.clone(), [Ok(thing)], rendering.faults());
                Held::native(decorate(inside.into()), position, plan.size, at.clone())
                    .publishing(own)
            }
        };
        // 5. A tip: the part's own words with the view's, or the view's alone,
        // without what is read beside it already.
        // The source goes round the whole of what is held for the part, the
        // decoration too, so the pointer anywhere on the part's box is on it;
        // and inside the keeper of step 8, so the part is still matched by its
        // name.
        let tip = match &note.tells {
            Some(tells) => tells(level, plan.size.width, note.tip.clone()),
            None => note.tip.clone(),
        };
        let tip = match rendering.says {
            Some(says) => tip.map(|tip| tip.without(says)),
            None => tip,
        };
        let held = match tip {
            Some(tip) => held.made_a_source(rendering.faults(), |whole| {
                crate::hover_card::tip(whole, tip.words())
            }),
            None => held,
        };
        // 6. The menus, round the tip and inside the keeper too. Each word
        // has an identity of its own, as one part may have both.
        let sources = [("opens", &note.opens), ("menu", &note.menu)];
        let held = sources
            .into_iter()
            .fold(held, |held, (word, source)| match source {
                Some(source) if let Some(key) = known => {
                    let id = widget::Id::new(format!("{key}:{word}"));
                    held.made_a_source(rendering.faults(), |whole| source(id, whole))
                }
                _ => held,
            });
        // In a `.one_stop()` list, wrap each built row outside its menu
        // declarer and inside `ToldAsAnItem`/`KeepsState` so clicks and right
        // presses set the row in hand before the menu opens, and focus
        // operations see only the row in hand.
        let held = match &note.in_list {
            Some(InList::Item(item, _)) if let Some(reader) = one_stop => {
                held.listed_item(item.list, item.key.clone(), reader.clone())
            }
            _ => held,
        };
        // An item of a list says to assistive technology that it is one, and
        // which. It is round all that is in the item, and inside what may
        // be unseen, of which nothing is told.
        #[cfg(feature = "a11y")]
        let held = match &note.in_list {
            Some(InList::Item(_, number)) if let Some(items) = items => {
                held.told_as_an_item(items.clone(), *number)
            }
            _ => held,
        };
        // 7. Unseen, or seen by one that may be unseen.
        let held = match note.unseen {
            Some(unseen) => held.that_may_be_unseen(unseen),
            None => held,
        };
        // 8. A named part is kept by its name. The toolkit gives a widget
        // the state of whatever stood at its place among its siblings. But
        // a part's neighbours come and go, and by place the part after one
        // that went would be given that one's state; and another stage has
        // the part at another place, where it would begin again. So the
        // outermost thing held for it is the keeper (`kept::KeepsState`),
        // which its holder matches by the part's key (`Placing::diff`) and
        // which keeps everything in the part under it. It goes round the
        // whole of what is held, the decoration too, so nothing of the
        // part is matched by place, whatever it is made of. Outside a view
        // there is no key, and a named part is held as any other.
        Ok(match key {
            Some(key) => held.kept_under(key),
            None => held,
        })
    }
}

/// The gaps between the parts of a row or a column, each as a box in the
/// composition's own box: what a surface that draws lines draws them in
/// (`crate::surface`). They are read from `plan`, the composition's plan,
/// and nothing is worked out a second time: a gap of a column is what the
/// plan leaves between the bottom of one part and the top of the next,
/// from side to side of the column, and a gap of a row is what it leaves
/// between the right of one part and the left of the next, from the top
/// of the row to its bottom. A part that is hidden has no placement, so
/// no gap stands beside it; two parts that touch have no gap between
/// them. A wrap has none here: its parts stand in lines, and what a line
/// between two of them would be is not designed.
fn gaps(arrangement: household_layout::Arrangement, plan: &GeometryPlan) -> Vec<Rectangle> {
    let shown: Vec<&Placement> = plan
        .children
        .iter()
        .filter(|placed| !placed.geometry.hidden)
        .collect();
    shown
        .iter()
        .zip(shown.iter().skip(1))
        .filter_map(|(before, after)| {
            let gap = match arrangement {
                household_layout::Arrangement::Column => {
                    let top = before.position.y + before.geometry.size.height;
                    Rectangle::new(
                        cosmic::iced::Point::new(0.0, top),
                        Size::new(plan.size.width, after.position.y - top),
                    )
                }
                household_layout::Arrangement::Row => {
                    let left = before.position.x + before.geometry.size.width;
                    Rectangle::new(
                        cosmic::iced::Point::new(left, 0.0),
                        Size::new(after.position.x - left, plan.size.height),
                    )
                }
                household_layout::Arrangement::Wrap => return None,
            };
            (gap.width > 0.0 && gap.height > 0.0).then_some(gap)
        })
        .collect()
}

/// The box in `plan` of the one of `parts` that is called `name`, and whether
/// it is the first or the last of those that are shown: what a surface needs
/// of the part it highlights. None where no part has the name, or the one
/// that has it is hidden.
///
/// First and last are said of parts that stand one under another. Only a
/// column of the kit's highlights a part (a section's card).
fn highlighted_part<Message>(
    parts: &[Part<'_, Message>],
    plan: &GeometryPlan,
    name: &crate::said::Name,
) -> Option<crate::surface::Highlighted> {
    let mut shown = (plan.children.iter()).filter(|placed| !placed.geometry.hidden);
    let mut before = 0;
    let placed = shown.by_ref().find(|placed| {
        let is_it = parts
            .get(placed.index)
            .is_some_and(|part| part.note().name.as_ref() == Some(name));
        before += usize::from(!is_it);
        is_it
    })?;
    Some(crate::surface::Highlighted {
        bounds: Rectangle::new(placed.position, placed.geometry.size),
        first: before == 0,
        last: shown.next().is_none(),
    })
}

/// A leaf that is a value (`crate::view::leaf`): `view` draws the form it is
/// given, told what stands beside it, and the leaf's answers are kept under
/// `value` between passes (`layout_answers.rs`).
pub(crate) fn value_child<'a, Message: 'a>(
    view: impl Fn(Level, &Beside) -> Element<'a, Message> + 'a,
    value: answers::Value,
) -> Child<'a, Message> {
    let view: ViewFactory<'a, Message> = Rc::new(view);
    Child::from_part(Part::leaf(LeafView::of_value(view, value)))
}

/// One stage of an own root (`own_root`): a child, planned at the level the
/// stage names (`OwnStage::at`) or at the level the holder gives the list
/// (`OwnStage::given`).
pub struct OwnStage<'a, Message> {
    stage: household_layout::OwnStage<'a, Native<'a, Message>>,
}

impl<'a, Message: 'a> OwnStage<'a, Message> {
    /// A stage planned at `level`, whatever level the holder is at.
    pub fn at(level: Level, content: Child<'a, Message>) -> Self {
        Self {
            stage: household_layout::OwnStage::at(level, content.part),
        }
    }

    /// A stage planned at the level the holder gives the list.
    pub fn given(content: Child<'a, Message>) -> Self {
        Self {
            stage: household_layout::OwnStage::given(content.part),
        }
    }
}

/// An own root: a part that chooses its own arrangement by the width it is
/// given and by nothing else. It shows the first of `earlier`, in order,
/// that fits that width, or else `last`, the stage that is to fit the
/// smallest room the part can be given. The last stage is an argument of its
/// own, so a list cannot lack one: there is no fallback to declare, and no
/// list that draws nothing.
///
/// It is for a part whose choice depends only on its own room: a setting
/// row with its control beside or below its label, a toolbar, a header. A
/// choice that takes room from a neighbour, or that trades height, belongs
/// to the `stages(..)` of the part that holds both.
///
/// It is a part of the holder's tree (`household_layout::OwnRoot`), in
/// place of a second `stages(..)` widget placed as a leaf with its least
/// width written beside it:
///
/// ```ignore
/// // Before: a widget in a leaf, and a number that must match its last stage.
/// child(move |_| {
///     stages(vec![
///         Stage::new(Level::Preferred, row_child(vec![label(), control()], gap)),
///         Stage::new(Level::Preferred, column_child(vec![label(), control()], gap)),
///     ])
///     .into()
/// })
/// .minimum_width(|_, _| 120.0)
///
/// // Now: the stages are parts, and the least width is the last stage's.
/// own_root(
///     vec![OwnStage::given(row_child(vec![label(), control()], gap))],
///     OwnStage::given(column_child(vec![label(), control()], gap)),
/// )
/// ```
///
/// - What it prefers is measured from its first stage, and its least width
///   is the smaller of its first and its last stage's (the last stage's,
///   in a list whose stages get narrower), so no width is written beside
///   it.
/// - Height takes no part in the choice. The part is as high as the stage
///   chosen, and where that does not fit, the holder's stage does not fit.
/// - The plan records the stage chosen, and that stage is the one rendered
///   and verified: nothing is chosen again when the plan is committed. If
///   the stage's native views then disagree with the plan, the holder's
///   stage is refused, as for any part in it.
/// - Declared to grow in height (`Child::grow_height`) and given more height
///   than its stage took, it gives the stage that room, so that a scroller
///   in the stage that grows in height fills it.
/// - A stage that is not narrower than every stage before it can never be
///   chosen. `Child::problems` reports such stages, for a test of the view
///   to call.
/// - Its height cannot be squeezed: the stage's height is the part's floor.
///   A scroller in a stage that does not grow in height makes the stage as
///   tall as its content, and in a shorter room the holder's stage does not
///   fit. Give such a scroller `grow_height`, and the list too.
/// - A stage does not hide. To hide the list at a level, hide the own root
///   (`hidden_when` on what this returns); parts inside a stage may hide as
///   anywhere. A list with a stage hidden at a level while another shows
///   is invalid input at that level, whichever stage it is: nothing that
///   holds it can be laid out there. `Child::problems` says which stages.
///
/// The result is an ordinary child: `grow`, `weight`, `framed_child` and
/// the rest apply to it as to any part.
pub fn own_root<'a, Message: 'a>(
    earlier: Vec<OwnStage<'a, Message>>,
    last: OwnStage<'a, Message>,
) -> Child<'a, Message> {
    Child::from_part(Part::own_root(
        earlier.into_iter().map(|stage| stage.stage).collect(),
        last.stage,
    ))
}

impl<'a, Message: 'a> Child<'a, Message> {
    /// Measure this child with `query` instead: what its kind measures and
    /// every adjustment declared so far no longer count, as the list shows by
    /// starting again from the replacement. Adjustments declared after this
    /// apply to the replacement.
    pub(crate) fn with_measurement(
        self,
        query: impl Fn(Level, &Renderer) -> MeasuredSize + 'a,
    ) -> Self {
        self.redeclared(move |part| {
            part.with_measurement(move |level, renderer: &Renderer| query(level, renderer).into())
        })
    }
}

pub fn row_child<'a, Message: 'a>(
    children: Vec<Child<'a, Message>>,
    spacing: f32,
) -> Child<'a, Message> {
    Child::from_part(Part::row(parts(children), spacing))
}

/// Arrange a row with each immediate child aligned to its top edge.
pub fn row_child_top<'a, Message: 'a>(
    children: Vec<Child<'a, Message>>,
    spacing: f32,
) -> Child<'a, Message> {
    Child::from_part(Part::row_top(parts(children), spacing))
}

pub fn column_child<'a, Message: 'a>(
    children: Vec<Child<'a, Message>>,
    spacing: f32,
) -> Child<'a, Message> {
    Child::from_part(Part::column(parts(children), spacing))
}

pub fn wrap_child<'a, Message: 'a>(
    children: Vec<Child<'a, Message>>,
    spacing: f32,
) -> Child<'a, Message> {
    Child::from_part(Part::wrap(parts(children), spacing))
}

/// A row, a column or a wrap of `children`, `spacing` apart, as the view
/// layer's word for it says (`view::Arranged`), painting `surface` in its
/// own box where it is given one (`crate::surface`). It is the
/// constructor of that word (`row_child`, `row_child_top`, `column_child`,
/// `wrap_child`) and, with it, the one place where a row, a column or a
/// wrap is given a surface: the surface is said where the part that
/// draws it is made.
pub(crate) fn arranged_child<'a, Message: 'a>(
    arranged: crate::said::Arranged,
    children: Vec<Child<'a, Message>>,
    spacing: f32,
    surface: Option<crate::surface::Surface>,
) -> Child<'a, Message> {
    use crate::said::Arranged;
    match arranged {
        Arranged::Row => row_child(children, spacing),
        Arranged::RowTopAligned => row_child_top(children, spacing),
        Arranged::Column => column_child(children, spacing),
        Arranged::Wrap => wrap_child(children, spacing),
    }
    .painted(surface)
}

/// The engine's parts of `children`, in their order.
fn parts<'a, Message>(children: Vec<Child<'a, Message>>) -> Vec<Part<'a, Message>> {
    children.into_iter().map(|child| child.part).collect()
}

/// The core's checks of a size (`household_layout::finite_size`,
/// `household_layout::validate_measurement`), on iced's sizes.
fn finite_size(size: Size) -> bool {
    household_layout::finite_size(core_size(size))
}
#[cfg(test)]
fn validate_measurement(size: MeasuredSize) -> Result<(), AllocationError> {
    household_layout::validate_measurement(size.into())
}

/// One exact level and component arrangement in the parent's ordered policy.
pub struct Stage<'a, Message> {
    pub level: Level,
    pub content: Child<'a, Message>,
}
impl<'a, Message> Stage<'a, Message> {
    pub fn new(level: Level, content: Child<'a, Message>) -> Self {
        Self { level, content }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StagePlan {
    pub stage_index: usize,
    pub level: Level,
    pub geometry: GeometryPlan,
}

// The engine reads the widgets' stages as they are: a level and the part
// the child is a handle on. So it chooses over the caller's own slice, with
// no copy of a child.
impl<'a, Message> household_layout::AsStage<'a, Native<'a, Message>> for Stage<'a, Message> {
    fn level(&self) -> Level {
        self.level
    }

    fn part(&self) -> &Part<'a, Message> {
        &self.content.part
    }
}

impl StagePlan {
    /// The engine's choice of a stage among `stages`, as the interface's: its
    /// plan bound to the chosen stage's child at its level
    /// (`Child::bind_geometry`), which is what `Child::query_at` returns for
    /// that stage.
    ///
    /// Only the plan chosen is bound. The engine chooses with plans it has
    /// not bound (`household_layout::Child::query_at`), so a stage or a
    /// placement that is tried and not chosen is never converted or bound,
    /// and a report callback (`Child::report_information`) runs only for the
    /// plan returned: where the engine's choosing went through
    /// `Child::query_at`, it ran for every plan that was made. A report
    /// callback must be pure, so what is reported is the same.
    ///
    /// The engine chose from `stages`, so the stage is there. Were it not,
    /// the plan is left unbound, and `render` refuses an unbound plan.
    fn from_core<'a, Message: 'a>(
        stages: &[Stage<'a, Message>],
        chosen: &household_layout::StagePlan,
    ) -> Self {
        Self {
            stage_index: chosen.stage_index,
            level: chosen.level,
            geometry: match stages.get(chosen.stage_index) {
                Some(stage) => stage.content.bind_geometry(chosen.level, &chosen.plan),
                None => GeometryPlan::from_core(&chosen.plan),
            },
        }
    }
}

// No declared stage supplied complete fitting geometry: the engine's answer,
// re-exported at the interface's path.
pub use household_layout::NoFit;

/// A problem in a tree of parts (`Child::problems`) with names in place of
/// its path ([`Names`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NamedProblem {
    pub(crate) names: Names,
    pub(crate) problem: Problem,
}

// A standalone fixed-level view uses the same geometry implementation as
// stages: the part is planned once in the room it is given and rendered
// from that plan. Where it has no plan there, or what was laid out is not
// as the plan says (`Faults`), nothing is laid out.
//
// A part's own view is its plan's size, whatever its structure and
// whatever least size its holder gives it. The holder is an application's
// (a container, a button, a scrollable) and is under no contract with the
// plan: the room it gives is what the part is planned in, and where the
// part then stands in a holder that reckoned with something larger is the
// holder's business. So the rendering is laid out with limits of this
// widget's own making, which have no least size and the plan's size as
// the most, and never with the holder's passed on
// (`placing::Placing`, "The limits a placing widget is given").
struct FixedComponent<'a, Message> {
    child: Child<'a, Message>,
    level: Level,
    ground: crate::surface::Ground,
    content: Element<'a, Message>,
}
impl<'a, Message: 'a> Widget<Message, Theme, Renderer> for FixedComponent<'a, Message> {
    forward_widget!(Message, Theme, Renderer; draw, update, operate, mouse_interaction, overlay, drag_destinations);
    fn diff(&mut self, _: &mut Tree) {}
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let _ground = self.ground.hold();
        let plan = self.child.query_at(self.level, renderer, limits.max());
        let faults = Faults::refusing();
        let (content, own) = match plan {
            Ok(plan) => (
                self.child.render(self.level, &plan, &faults),
                layout::Limits::new(Size::ZERO, plan.size),
            ),
            Err(_) => (widget::space().width(0).height(0).into(), *limits),
        };
        self.content = content;
        match layout_content(tree, &mut self.content, renderer, &own) {
            Some(node) if faults.is_empty() => node,
            _ => {
                self.content = widget::space().width(0).height(0).into();
                layout_content(tree, &mut self.content, renderer, limits)
                    .unwrap_or_else(|| layout::Node::new(Size::ZERO))
            }
        }
    }
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let Some(content) = tree.children.first() else {
            return iced_accessibility::A11yTree::default();
        };
        self.content.as_widget().a11y_nodes(layout, content, cursor)
    }
}

/// Reconcile a wrapper's tree with its one content element and lay the
/// content out within `limits`. `diff_children` leaves the tree one child
/// per element it is given, so the content's own tree is the first child.
/// Were it missing, the content is not laid out and there is no node; the
/// caller then lays out nothing there, as the engine renders nothing for a
/// plan that does not match.
fn layout_content<Message>(
    tree: &mut Tree,
    content: &mut Element<'_, Message>,
    renderer: &Renderer,
    limits: &layout::Limits,
) -> Option<layout::Node> {
    tree.diff_children(std::slice::from_mut(content));
    let content_tree = tree.children.first_mut()?;
    Some(
        content
            .as_widget_mut()
            .layout(content_tree, renderer, limits),
    )
}

// Tree::diff and layout-time diffing (e.g. a nested native Responsive) consult
// this runtime map. A fresh Tree alone would let a discarded probe steal focus
// or popup state from the committed UI. Restore even when a factory panics.
struct NamedStateGuard<F: FnOnce()>(Option<F>);

thread_local! {
    /// How many disposable measurements are under way on this thread
    static SPECULATING: Cell<usize> = const { Cell::new(0) };
}

/// Whether the layout under way is a disposable measurement, rather than
/// the layout presented. Widgets that keep geometry across frames (a
/// virtualised list's item heights, its reading position) read it then,
/// but commit nothing: queries cannot edit retained state. (What a view's
/// size is read from, that is. Building a view may still bring its retained
/// state up to date, as building a `scroll_list` does; `layout_answers.rs`
/// says why that changes no answer.)
pub fn is_speculative() -> bool {
    SPECULATING.with(Cell::get) > 0
}

/// Mark a disposable measurement for as long as the guard lives
pub(crate) fn speculate() -> impl Drop {
    SPECULATING.with(|depth| depth.set(depth.get() + 1));
    NamedStateGuard(Some(|| {
        SPECULATING.with(|depth| depth.set(depth.get() - 1))
    }))
}

/// The fork's store of named widget state (`tree::NAMED`): the state and
/// the children of every widget whose id is a name, by that name, as
/// `UserInterface::build` takes them out of the kept tree before the new
/// widgets are reconciled with it.
type NamedStates = std::collections::HashMap<
    std::borrow::Cow<'static, str>,
    (tree::Tag, tree::State, Vec<(usize, Tree)>),
>;

/// `change` made to the fork's store of named widget state, and what it
/// answers. This is the one way this crate reaches the store.
///
/// None, with `change` not called and so nothing taken, kept or changed,
/// where the store cannot be had: something else on this thread holds it,
/// or the thread is ending. The fork holds it only for the length of one
/// statement of its own and never while it calls a widget, so no caller
/// here meets that; were the fork to change, a caller would go on with the
/// state left where it was, and no application may panic over it.
pub(crate) fn with_named_states<T>(change: impl FnOnce(&mut NamedStates) -> T) -> Option<T> {
    tree::NAMED
        .try_with(|named| {
            named
                .try_borrow_mut()
                .ok()
                .map(|mut named| change(&mut named))
        })
        .ok()
        .flatten()
}

/// The named widget state set aside for as long as the guard lives, and
/// put back when it is dropped: what is laid out meanwhile is given none
/// of it, so a disposable layout cannot take a kept widget's state. Where
/// the store cannot be had (`with_named_states`) nothing is set aside.
pub(crate) fn isolate_named_state() -> impl Drop {
    let saved = with_named_states(std::mem::take);
    NamedStateGuard(Some(move || {
        if let Some(saved) = saved {
            with_named_states(|named| *named = saved);
        }
    }))
}

pub(crate) fn measure_element_in<'a, Message>(
    view: impl FnOnce() -> Element<'a, Message>,
    renderer: &Renderer,
    maximum: Size,
    compress_height: bool,
) -> Size {
    // Only an unbounded intrinsic probe compresses Fill widths. At an
    // allocated finite width, native Fill columns must consume that offer.
    let _isolation = isolate_named_state();
    let _speculation = speculate();
    let mut candidate = view();
    let mut tree = Tree::new(candidate.as_widget());
    tree.diff(candidate.as_widget_mut());
    candidate
        .as_widget_mut()
        .layout(
            &mut tree,
            renderer,
            &layout::Limits::with_compression(
                Size::ZERO,
                maximum,
                Size::new(maximum.width.is_infinite(), compress_height),
            ),
        )
        .size()
}

impl<F: FnOnce()> Drop for NamedStateGuard<F> {
    fn drop(&mut self) {
        if let Some(restore) = self.0.take() {
            restore();
        }
    }
}

/// The layout of the selected representation (or the fallback): the one
/// child of the node `ResponsiveLevels::layout` returns. Every layout it
/// returns has that child. Given a layout without one, which was not made by
/// this widget's layout, there is nothing of this widget's to draw, update,
/// operate on or point at there, so each caller does nothing and answers
/// with the neutral value (no interaction, no overlay, no accessibility
/// nodes), as the engine renders nothing for a plan that does not match. The
/// same holds for a tree without the content's own tree, the first child
/// `layout_content` leaves in it.
fn child_layout(layout: Layout<'_>) -> Option<Layout<'_>> {
    layout
        .children()
        .next()
        .map(|child| child.with_virtual_offset(layout.virtual_offset()))
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "layout_contract_tests.rs"]
mod contract_tests;

#[cfg(test)]
#[path = "layout_engine_tests.rs"]
mod engine_tests;

#[cfg(test)]
#[path = "layout_decorator_tests.rs"]
mod decorator_tests;

#[cfg(test)]
#[path = "layout_input_tests.rs"]
mod input_tests;

#[cfg(test)]
#[path = "layout_presentation_tests.rs"]
mod presentation_tests;

#[cfg(test)]
#[path = "layout_measuring_tests.rs"]
mod measuring_tests;

#[cfg(test)]
#[path = "layout_height_tests.rs"]
mod height_tests;

#[cfg(test)]
#[path = "layout_invalid_tests.rs"]
mod invalid_tests;

#[cfg(test)]
#[path = "layout_mismatch_tests.rs"]
mod mismatch_tests;

#[cfg(test)]
#[path = "layout_arrangement_tests.rs"]
mod arrangement_tests;

#[cfg(test)]
#[path = "layout_test_fixtures.rs"]
mod test_fixtures;

#[cfg(test)]
#[path = "layout_width_dependent_tests.rs"]
mod width_dependent_tests;

#[cfg(test)]
#[path = "layout_overflow_tests.rs"]
mod overflow_tests;

#[cfg(test)]
#[path = "layout_unbounded_tests.rs"]
mod unbounded_tests;

#[cfg(test)]
#[path = "layout_offer_tests.rs"]
mod offer_tests;

#[cfg(test)]
#[path = "layout_tolerance_tests.rs"]
mod tolerance_tests;

#[cfg(test)]
#[path = "layout_decision_tests.rs"]
mod decision_tests;

#[cfg(test)]
#[path = "layout_binding_tests.rs"]
mod binding_tests;

#[cfg(test)]
#[path = "layout_own_root_tests.rs"]
mod own_root_tests;

#[cfg(test)]
#[path = "layout_answers_tests.rs"]
mod answers_tests;

#[cfg(test)]
#[path = "layout_scroller_tests.rs"]
mod scroller_tests;

#[cfg(test)]
#[path = "layout_random_views.rs"]
mod random_views;

#[cfg(test)]
#[path = "layout_placed_tests.rs"]
mod placed_tests;

#[cfg(test)]
#[path = "layout_placing_tests.rs"]
mod placing_tests;

#[cfg(test)]
#[path = "layout_renderings_tests.rs"]
pub(crate) mod renderings_tests;

#[cfg(test)]
mod renderer_minimum_tests {
    use super::*;
    use crate::test_renderer::renderer;

    #[expect(
        clippy::disallowed_methods,
        reason = "a text at a size of the test's own, which no style is"
    )]
    fn floor(size: f32) -> Child<'static, ()> {
        child(move |_| {
            widget::container(widget::text("More models").size(size))
                .padding([4.0, 12.0])
                .into()
        })
    }

    #[test]
    fn useful_width_uses_actual_native_typography_in_query_and_commit() {
        let renderer = renderer();
        let small = floor(12.0);
        let large = floor(24.0);
        let small_width = small.query(Level::Preferred, &renderer).preferred.width;
        let large_width = large.query(Level::Preferred, &renderer).preferred.width;
        assert!(
            large_width > small_width,
            "the native font determines the useful floor"
        );
        let content: Child<'_, ()> = child(|_| {
            widget::text("A wrapping model label that stays complete")
                .width(Length::Fill)
                .into()
        })
        .minimum_width_with(move |level, renderer, _| {
            if level >= Level::Mild {
                large.query(level, renderer).preferred.width
            } else {
                small.query(level, renderer).preferred.width
            }
        });
        for (level, width) in [(Level::Preferred, small_width), (Level::Mild, large_width)] {
            assert_eq!(content.query(level, &renderer).minimum.width, width);
            assert!(
                content
                    .query_at(level, &renderer, Size::new(width - 1.0, 1000.0))
                    .is_err()
            );
            let mut selected = stages(vec![Stage::new(level, content.clone())]);
            let mut tree = Tree::empty();
            let node = selected.layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(width, 1000.0)),
            );
            assert!(
                selected.selection().unwrap().is_ok(),
                "native commit must verify the measured floor"
            );
            assert_eq!(node.size().width, width);
        }
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a text at two sizes of the test's own, which no style is"
    )]
    fn scrolling_floor_refreshes_with_native_typography_and_rejects_small_offers() {
        let renderer = renderer();
        for font_size in [12.0, 24.0] {
            let probe = floor(font_size);
            let minimum = probe.query(Level::Preferred, &renderer).preferred;
            let content: Child<'_, ()> = scroll_child_with_minimum(
                move |_| {
                    widget::scrollable(widget::text("A model row\n".repeat(50)).size(font_size))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                },
                move |level, renderer| probe.query(level, renderer).preferred,
            );
            assert_eq!(content.query(Level::Preferred, &renderer).minimum, minimum);
            assert!(
                content
                    .query_at(
                        Level::Preferred,
                        &renderer,
                        Size::new(minimum.width - 1.0, 100.0)
                    )
                    .is_err()
            );
            assert!(
                content
                    .query_at(
                        Level::Preferred,
                        &renderer,
                        Size::new(minimum.width, minimum.height - 1.0)
                    )
                    .is_err()
            );
            let mut selected = stages(vec![Stage::new(Level::Preferred, content)]);
            let mut tree = Tree::empty();
            let node = selected.layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, minimum),
            );
            assert!(selected.selection().unwrap().is_ok());
            assert_eq!(node.size(), minimum);
        }
    }

    #[test]
    fn invalid_measured_floors_do_not_produce_a_plan() {
        let renderer = renderer();
        for invalid in [f32::NAN, f32::INFINITY, -1.0] {
            let width: Child<'_, ()> =
                child(|_| widget::text("Model").into()).minimum_width_with(move |_, _, _| invalid);
            assert_eq!(
                width.query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0)),
                Err(AllocationError::InvalidInput)
            );
            let scrolling: Child<'_, ()> = scroll_child_with_minimum(
                |_| widget::scrollable(widget::text("Model")).into(),
                move |_, _| Size::new(invalid, 32.0),
            );
            assert_eq!(
                scrolling.query_at(Level::Preferred, &renderer, Size::new(300.0, 300.0)),
                Err(AllocationError::InvalidInput)
            );
        }
    }
}
