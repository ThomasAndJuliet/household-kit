// SPDX-License-Identifier: GPL-3.0-only

//! The placing widget: a box of a fixed size with things at fixed places
//! in it.
//!
//! A plan says where every part of what is rendered stands: each node has
//! a size, and a placement for each part it holds, with the part's position
//! in the node's box (`GeometryPlan`). A placing widget ([`Placing`]) is
//! how that becomes a layout with nothing worked out a second time. It is
//! as large as it was made, whatever limits it is given, and each thing it
//! holds ([`Held`]) stands at the position it was given. So where a placing
//! widget holds a placing widget, the box that is laid out is the plan's
//! box because nothing else was ever computed.
//!
//! **Every part is held by exactly one placing widget**, and that holder
//! does everything the rendering owes the part:
//!
//! - it lays the part's widget out by its kind, with the limits the thing
//!   held carries;
//! - it compares the node that comes back with the sizes the plan allows,
//!   and records what is outside them ([`Differs::InSize`]);
//! - it puts the node at the plan's position;
//! - when it is operated on, it publishes the part's reports and regions
//!   at the plan's box.
//!
//! A node of the plan that has placements is a placing widget (a row, a
//! column, a wrap, an own root), and so is the box that a native widget is
//! given as its content: a frame's chrome, a decorator and a scrollable
//! each hold one placing widget with one thing in it. Inside a native
//! widget the toolkit decides where that content stands, so "by
//! construction" stops there: the native widget's size is compared with
//! its plan by its own holder, and the placing widget inside says where
//! the limits it was given do not admit its size ([`Differs::InRoom`]).
//!
//! **The limits a placing widget is given.** It is its size whatever
//! they are, and it says when they do not admit that size, at the least
//! as at the most: whatever gave them reckons with a box of another size
//! there, and then what the placing widget holds is not where, or not as
//! large as, the plan says. The rule has no exception, and the widget
//! does not know what holds it. Limits come to it from three kinds of
//! giver:
//!
//! - a placing widget that holds it ([`Held::filling`]): no least size
//!   and its box as the most, which always admit it;
//! - a native widget that the rendering put round a part under the kit's
//!   own contract (a frame's chrome adds exactly the padding the frame
//!   declares, a decorator does not change its part's size): limits that
//!   do not admit the size break that contract. Too little room is chrome
//!   that pads more than declared or has a smaller size of its own; a
//!   least size above the plan's is chrome with a size of its own and
//!   less padding than declared, since a button of fixed lengths hands
//!   what its padding leaves on to its content as a least size;
//! - the widget of the kit that stands between an application's holder
//!   and a rendering (a view's root, a list of stages, a pop-up, a part's
//!   own view). It gives the root placing widget limits of its own making
//!   and never its holder's passed on: a holder outside the kit is under
//!   no contract with the plan, the room it gives is what was planned in,
//!   and a least size it gives is its business with that widget's node.
//!
//! **What a thing held is.** There are three kinds, and one constructor
//! for each. They differ only in the limits the thing is laid out with
//! and the sizes its node may have, so a thing held carries both, and
//! `Placing::layout` treats every thing alike.
//!
//! | Constructor | Laid out with | Its node may be |
//! |---|---|---|
//! | [`Held::view`], a leaf's native view | no least size; the box's width; height unbounded and compressed, or, for a leaf that takes a range of heights, the box's height and not compressed; width compressed only where it is unbounded | the sizes the plan recorded for the view |
//! | [`Held::native`], a native widget round a part: chrome, a decoration | no least size, the box's width, unbounded height, both compressed | the box |
//! | [`Held::filling`], a thing that fills what it is given: a placing widget, a scrollable | no least size, the box as the most, not compressed | the box |
//!
//! The rows are two for the two native kinds on purpose. A scrollable
//! given the limits of `native` would be compressed to the height of its
//! content and would scroll nothing. Chrome given the limits of `filling`
//! and written with a length that fills would come out the box's size
//! whatever padding it adds, and chrome that pads less than its frame
//! declares would not be found.
//!
//! **Faults.** Everything is recorded in the rendering's one list
//! (`Faults`), at the path of the part it is about (`Path`): a thing held
//! whose node is not a size its plan allows; a placing widget given
//! limits that do not admit its size (said of the part whose box it is,
//! `Whose`); and a placement whose plan was not made for its part, for
//! which nothing is built and the holder records
//! [`Differs::InShape`] at each layout. It is recorded at each layout and
//! not once when the plan is rendered, because a pop-up keeps its widgets
//! between layouts and empties the list before each.
//!
//! **Paint.** A placing widget draws nothing of its own, with one
//! exception: where the part whose box it is was made with a surface
//! (`arranged_child`, `inset_child`; `crate::surface`), it draws it in its
//! box before the things it holds, and hands the surface's colours for
//! text and icons to them. The surface's lines, and the box of the part that
//! is highlighted in it, are boxes that whoever made the widget read from the
//! plan (`gaps`, `highlighted_part`).
//!
//! **The tree of widgets.** A placing widget has one child in the tree
//! for each thing it holds, in the plan's order, and a tag of its own, so
//! that the toolkit never hands its children to a widget of another kind
//! that is built in its place.
use super::*;
use crate::reading::selecting::{Around, within};
use cosmic::iced::Point;
use cosmic::iced::advanced::widget::tree;

/// A box of a fixed size with things at fixed places in it (the module's
/// documentation).
pub(super) struct Placing<'a, Message> {
    /// Its box: what `layout` returns, whatever limits it is given.
    size: Size,
    /// Whose box this is: what is said, and of which part, where what
    /// holds this widget gives it limits that do not admit `size`.
    whose: Whose,
    /// What it holds, in the plan's order. The tree of widgets has one
    /// child for each, in this order.
    held: Vec<Held<'a, Message>>,
    /// The placements that were not rendered because their plan is not
    /// their part's. Each is recorded as `Differs::InShape` at every
    /// layout.
    not_its_parts: Vec<Path>,
    /// The rendering's list of faults, and its rule for a fault.
    faults: Faults,
    /// The surface it draws in its box, where its part has one.
    painted: Option<Painted>,
    heading: Option<Box<Moving>>,
    /// A departing heading can still be in the gap before the next group.
    group_gap: f32,
}

// A group always puts its heading first. Iced needs a reference to a Node
// to position a Layout. Keep just the heading geometry from layout, never
// a second widget, tree, or measurement.
struct Moving {
    shift: Rc<std::cell::Cell<f32>>,
    node: layout::Node,
    ground: crate::surface::Ground,
}

impl Moving {
    fn cover(&self, parent: Rectangle) -> Rectangle {
        let slot = self.node.bounds();
        Rectangle {
            y: parent.y + slot.y + self.shift.get(),
            height: slot.height,
            ..parent
        }
    }
}

// Use the same positions and occlusion for every way into the tree.
// The list's internal control survey alone needs the unscrolled slots.
fn positions<'n>(
    heading: Option<&'n Moving>,
    layout: Layout<'n>,
    cursor: mouse::Cursor,
) -> impl Iterator<Item = (Layout<'n>, bool, mouse::Cursor)> {
    let moving = heading.filter(|h| h.shift.get() > 0.0);
    let covered = moving.is_some_and(|h| cursor.is_over(h.cover(layout.bounds())));
    layout.children().enumerate().map(move |(i, child)| {
        if i == 0
            && let Some(h) = moving
        {
            let at = layout.position();
            return (
                Layout::with_offset(Vector::new(at.x, at.y + h.shift.get()), &h.node),
                true,
                cursor,
            );
        }
        (
            child,
            false,
            if covered {
                mouse::Cursor::Unavailable
            } else {
                cursor
            },
        )
    })
}

/// The surface a placing widget draws in its box (`Placing::painting`).
struct Painted {
    surface: crate::surface::Surface,
    /// The boxes its lines are drawn in, from the corner of the widget's
    /// own box.
    lines: Vec<Rectangle>,
    /// The part of it that is highlighted, if one is, its box from the same
    /// corner.
    highlighted: Option<crate::surface::Highlighted>,
}

/// Whose box a placing widget's is. The widget knows nothing of what
/// holds it; this is what whoever makes it says of the box, so that a
/// fault of the box is said of the right part in the right words.
pub(super) enum Whose {
    /// A part's own: the node of the plan at this path, or that part's
    /// box inside a native widget that goes round it. Limits that do not
    /// admit it are [`Differs::InRoom`] at the part.
    Part(Path),
    /// All that the native widget of the part at this path has inside
    /// it, where that is no part's own box: what a frame's padding leaves
    /// of the frame's width, where the content does not take all of it
    /// (a centred content, set in; the content of a frame that grows
    /// where the content does not). Limits that do not admit it are
    /// [`Differs::InPadding`] at that part, which is the one whose native
    /// widget gave them.
    Inside(Path),
}

impl Whose {
    /// The part a fault of the box is said of.
    fn part(&self) -> &Path {
        match self {
            Self::Part(at) | Self::Inside(at) => at,
        }
    }
}

/// One thing a placing widget holds: the widget of one part, with the
/// plan's box for it, what it is laid out with and what its node may be.
/// It is made by one of three constructors and in no other way, so the
/// limits and the sizes allowed always belong together.
pub(super) struct Held<'a, Message> {
    element: Element<'a, Message>,
    /// The plan's box: where it stands in the holder's box, and its size.
    position: Point,
    size: Size,
    /// The part this is, for a fault.
    at: Path,
    /// The limits it is laid out with.
    limits: layout::Limits,
    /// The sizes its node may have: the box at both ends, but for a
    /// leaf's view, which has the sizes its plan recorded.
    allowed: ViewSizes,
    /// What is published at the box when the holder is operated on, in
    /// order: a family of forms before its chosen form.
    published: Vec<Published>,
    /// Whether its node is its box: so of everything but a leaf's view,
    /// whose node may be smaller than the box its plan gave it (a text is
    /// as wide as its words in a box that is wider).
    fills: bool,
}

/// What one part publishes at its box when its holder is operated on: its
/// regions (`AcceptedRegion`) and then its reports (`AcceptedSourceReport`).
pub(super) struct Published {
    pub(super) regions: Vec<Region>,
    pub(super) reports: Vec<SourceReport>,
}

impl<'a, Message> Held<'a, Message> {
    /// A leaf's native view, laid out as it was planned and allowed the
    /// sizes its plan recorded (`sizes`). `ranges` says that the leaf
    /// takes a range of heights and was given one: it is laid out within
    /// the box's height. Any other leaf is laid out with no bound on its
    /// height and compressed to its own.
    pub(super) fn view(
        view: Element<'a, Message>,
        position: Point,
        size: Size,
        at: Path,
        sizes: ViewSizes,
        ranges: bool,
    ) -> Self {
        let height = if ranges { size.height } else { f32::INFINITY };
        Self {
            element: view,
            position,
            size,
            at,
            limits: layout::Limits::with_compression(
                Size::ZERO,
                Size::new(size.width, height),
                Size::new(size.width.is_infinite(), !ranges),
            ),
            allowed: sizes,
            published: Vec::new(),
            fills: false,
        }
    }

    /// A native widget round a part (a frame's chrome, a decorated part),
    /// laid out as a plan is committed, with the box's width and no bound
    /// on its height, and allowed its box alone.
    pub(super) fn native(
        element: Element<'a, Message>,
        position: Point,
        size: Size,
        at: Path,
    ) -> Self {
        Self {
            element,
            position,
            size,
            at,
            limits: layout::Limits::with_compression(
                Size::ZERO,
                Size::new(size.width, f32::INFINITY),
                Size::new(true, true),
            ),
            allowed: ViewSizes::exactly(size),
            published: Vec::new(),
            fills: true,
        }
    }

    /// A thing that fills the box it is given (a placing widget, a
    /// scrollable), given its box and allowed its box alone.
    pub(super) fn filling(
        element: Element<'a, Message>,
        position: Point,
        size: Size,
        at: Path,
    ) -> Self {
        Self {
            element,
            position,
            size,
            at,
            limits: layout::Limits::new(Size::ZERO, size),
            allowed: ViewSizes::exactly(size),
            published: Vec::new(),
            fills: true,
        }
    }

    /// This thing, which fills its box, laid out so much wider than the box at its end
    /// side: a scrollable, whose bar stands beside what it scrolls. Its part's box is the
    /// plan's as before, and that is what is published.
    pub(super) fn reaching(mut self, beside: f32) -> Self {
        let size = Size::new(self.size.width + beside, self.size.height);
        self.limits = layout::Limits::new(Size::ZERO, size);
        self.allowed = ViewSizes::exactly(size);
        self
    }

    /// This thing with its state kept under `key`: it is matched by the
    /// key among what its holder holds (`Placing::diff`), and everything in
    /// it is given back to it wherever it is built under that key
    /// (`kept::KeepsState`). The keeper goes round the thing and changes
    /// nothing of how it is laid out or what its node may be.
    pub(super) fn kept_under(mut self, key: String) -> Self
    where
        Message: 'a,
    {
        self.element = Element::new(super::kept::KeepsState::new(self.element, key));
        self
    }

    /// This thing as a built row of a `.one_stop()` list (`listed::ListedItem`).
    /// Nothing of how it is laid out changes.
    pub(super) fn listed_item(
        mut self,
        list: u64,
        key: crate::said::Name,
        reader: Rc<std::cell::RefCell<crate::list_state::Reader>>,
    ) -> Self
    where
        Message: 'a,
    {
        self.element = Element::new(super::listed::ListedItem::new(
            self.element,
            list,
            key,
            reader,
        ));
        self
    }

    /// This thing told to assistive technology as the item of this `number` of a
    /// list's `items` (`told::ToldAsAnItem`). Nothing of how it is laid out changes.
    #[cfg(feature = "a11y")]
    pub(super) fn told_as_an_item(
        mut self,
        items: Rc<crate::list_state::Items>,
        number: usize,
    ) -> Self
    where
        Message: 'a,
    {
        self.element = Element::new(super::told::ToldAsAnItem::new(self.element, items, number));
        self
    }

    /// This thing, unseen or not, for a part that was told which
    /// (`unseen::Unseen`). Nothing of how it is laid out changes.
    pub(super) fn that_may_be_unseen(mut self, unseen: bool) -> Self
    where
        Message: 'a,
    {
        self.element = Element::new(super::unseen::Unseen::new(self.element, unseen));
        self
    }

    /// This thing made a source of the window's by `make`: of its one
    /// information card (`crate::hover_card::tip`), or of a menu
    /// (`crate::window::declare`).
    ///
    /// **The source is the part's box.** The pointer anywhere on the box
    /// is on the part, and what is shown is attached to the part. A thing
    /// whose node is its box is wrapped as it is. A leaf's view may be
    /// smaller than its box (`fills`), so it is first put at the corner of
    /// a placing widget of the box's size, as the inside of a decoration
    /// is, and the source goes round that.
    ///
    /// The source hands its layout on unchanged, so nothing of how the
    /// thing is laid out or what its node may be is another; and it is the
    /// same widgets whether the tip says words now or nothing, and whether
    /// the menu has rows, so what is inside keeps its place in the tree of
    /// widgets.
    pub(super) fn made_a_source(
        self,
        faults: Faults,
        make: impl FnOnce(Element<'a, Message>) -> Element<'a, Message>,
    ) -> Self
    where
        Message: 'a,
    {
        let mut whole = if self.fills {
            self
        } else {
            self.in_its_box(faults)
        };
        whole.element = make(whole.element);
        whole
    }

    /// This thing at the corner of a placing widget that is its box: what
    /// is held for the part is then the box, at the thing's position, and
    /// publishes what the thing published.
    fn in_its_box(mut self, faults: Faults) -> Self
    where
        Message: 'a,
    {
        let (position, size, at) = (self.position, self.size, self.at.clone());
        let published = std::mem::take(&mut self.published);
        self.position = Point::ORIGIN;
        let placing = Placing::of(size, at.clone(), [Ok(self)], faults);
        let mut whole = Self::filling(placing.into(), position, size, at);
        whole.published = published;
        whole
    }

    /// This thing, publishing `first` before what it already publishes: a
    /// part's own regions and reports go before those of the form that
    /// stands for it.
    pub(super) fn publishing(mut self, first: Published) -> Self {
        self.published.insert(0, first);
        self
    }

    /// Whether a node of size `shown` is a size the plan allows this
    /// thing, within the tolerance on each axis.
    fn allows(&self, shown: Size) -> bool {
        let within = |shown: f32, least: f32, most: f32| {
            shown - most <= FIT_EPSILON && least - shown <= FIT_EPSILON
        };
        finite_size(shown)
            && within(
                shown.width,
                self.allowed.least.width,
                self.allowed.most.width,
            )
            && within(
                shown.height,
                self.allowed.least.height,
                self.allowed.most.height,
            )
    }

    /// The plan's box of this thing, where its holder's box is at
    /// `holder`.
    fn box_in(&self, holder: Rectangle) -> Rectangle {
        Rectangle::new(
            Point::new(holder.x + self.position.x, holder.y + self.position.y),
            self.size,
        )
    }
}

impl<'a, Message> Placing<'a, Message> {
    /// A placing widget of `size` that holds `things`, in order. A thing
    /// that is `Err` is a placement whose plan is not its part's, with the
    /// part's path: nothing is held for it, and it is recorded at each
    /// layout.
    ///
    /// `at` is the part whose box the placing widget is.
    pub(super) fn of(
        size: Size,
        at: Path,
        things: impl IntoIterator<Item = Result<Held<'a, Message>, Path>>,
        faults: Faults,
    ) -> Self {
        Self::whose(size, Whose::Part(at), things, faults)
    }

    /// The same, of a box that is said whose it is (`Whose`).
    pub(super) fn whose(
        size: Size,
        whose: Whose,
        things: impl IntoIterator<Item = Result<Held<'a, Message>, Path>>,
        faults: Faults,
    ) -> Self {
        let mut held = Vec::new();
        let mut not_its_parts = Vec::new();
        for thing in things {
            match thing {
                Ok(thing) => held.push(thing),
                Err(path) => not_its_parts.push(path),
            }
        }
        Self {
            size,
            whose,
            held,
            not_its_parts,
            faults,
            painted: None,
            heading: None,
            group_gap: 0.0,
        }
    }

    pub(super) fn with_group_gap(mut self, gap: f32) -> Self {
        self.group_gap = gap;
        self
    }

    pub(super) fn with_heading(
        mut self,
        shift: Rc<std::cell::Cell<f32>>,
        ground: crate::surface::Ground,
    ) -> Self {
        self.heading = Some(Box::new(Moving {
            shift,
            ground,
            node: layout::Node::default(),
        }));
        self
    }

    /// This widget, drawing `surface` in its box before what it holds,
    /// with a line in each of `lines` where the surface draws lines, and
    /// its wash over the part that is `highlighted`: boxes from the corner of
    /// this widget's own box.
    pub(super) fn painting(
        mut self,
        surface: crate::surface::Surface,
        lines: Vec<Rectangle>,
        highlighted: Option<crate::surface::Highlighted>,
    ) -> Self {
        self.painted = Some(Painted {
            surface,
            lines,
            highlighted,
        });
        self
    }
}

impl<'a, Message: 'a> From<Placing<'a, Message>> for Element<'a, Message> {
    fn from(placing: Placing<'a, Message>) -> Self {
        Element::new(placing)
    }
}

/// The state of a `Placing`: nothing, of a type of its own, so that its
/// tag is its own.
struct Placed;

impl<Message> Widget<Message, Theme, Renderer> for Placing<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Placed>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Placed)
    }

    fn children(&self) -> Vec<Tree> {
        self.held
            .iter()
            .map(|held| Tree::new(&held.element))
            .collect()
    }

    /// The tree's children are matched with the things held as the toolkit
    /// matches the children of any of its own widgets: a child with a name
    /// by that name among its siblings, and the others by their place.
    fn diff(&mut self, tree: &mut Tree) {
        let ids = self
            .held
            .iter()
            .map(|held| held.element.as_widget().id())
            .collect();
        tree.diff_children_custom(
            &mut self.held,
            ids,
            |tree, held| tree.diff(held.element.as_widget_mut()),
            |held| Tree::new(&held.element),
        );
    }

    /// Its size, as two fixed lengths: it is that large whatever it is
    /// given.
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(self.size.width),
            Length::Fixed(self.size.height),
        )
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // Its limits: whether they admit its size, at the least as at the
        // most. It is its size all the same.
        let (least, most) = (limits.min(), limits.max());
        let admits = |size: f32, least: f32, most: f32| {
            size <= most + FIT_EPSILON && least <= size + FIT_EPSILON
        };
        if !(admits(self.size.width, least.width, most.width)
            && admits(self.size.height, least.height, most.height))
        {
            let differs = match self.whose {
                Whose::Part(_) => Differs::InRoom {
                    planned: self.size,
                    least,
                    most,
                },
                Whose::Inside(_) => Differs::InPadding {
                    inside: self.size,
                    least,
                    most,
                },
            };
            self.faults.found(self.whose.part(), differs);
        }
        // The placements that are not their parts'.
        for path in &self.not_its_parts {
            self.faults.found(path, Differs::InShape);
        }
        // A tree with fewer children than things held, which no layout
        // through the kit makes: what it has is laid out, and the rest is
        // recorded as a plan that does not match.
        if tree.children.len() < self.held.len() {
            self.faults.found(self.whose.part(), Differs::InShape);
        }
        // Each thing held: laid out by its kind, compared with what its
        // plan allows, and put at its place.
        let nodes: Vec<_> = self
            .held
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(held, tree)| {
                let node = held
                    .element
                    .as_widget_mut()
                    .layout(tree, renderer, &held.limits);
                if !held.allows(node.size()) {
                    self.faults.found(
                        &held.at,
                        Differs::InSize {
                            least: held.allowed.least,
                            most: held.allowed.most,
                            shown: node.size(),
                        },
                    );
                }
                node.move_to(held.position)
            })
            .collect();
        if let (Some(h), Some(node)) = (&mut self.heading, nodes.first()) {
            h.node.clone_from(node);
        }
        layout::Node::with_children(self.size, nodes)
    }

    /// Its surface first, where it has one and its box meets the
    /// viewport: the fill and the lines, moved to where the box stands.
    /// Then each thing held whose plan's box meets the viewport is drawn,
    /// in order, with the surface's colours for text and icons where there
    /// is a surface and with the style it was given where there is none.
    /// The viewport is passed on as it was given, and nothing is clipped. A heading
    /// that stays in view is drawn last, over the rows.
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
        use cosmic::iced::advanced::Renderer as _;
        let offset = layout.virtual_offset();
        let bounds = layout.bounds();
        let handed_on = self.painted.as_ref().map(|painted| {
            let paint = painted.surface.paint(theme);
            if bounds.intersection(viewport).is_some() {
                let corner = Vector::new(bounds.x, bounds.y);
                let lines: Vec<Rectangle> =
                    painted.lines.iter().map(|line| *line + corner).collect();
                let highlighted = (painted.highlighted).map(|part| crate::surface::Highlighted {
                    bounds: part.bounds + corner,
                    ..part
                });
                crate::surface::draw(renderer, &paint, bounds, highlighted, &lines);
            }
            paint.handed_on(style)
        });
        let style = handed_on.as_ref().unwrap_or(style);
        let heading = self.heading.as_deref();
        let mut children = self
            .held
            .iter()
            .zip(&tree.children)
            .zip(positions(heading, layout, cursor));
        let last = heading.and_then(|_| children.next());
        for ((held, tree), (child, moved, cursor)) in children.chain(last) {
            let area = match heading {
                Some(h) if moved => h.cover(bounds),
                _ => held.box_in(bounds),
            };
            let reach = Rectangle {
                height: area.height + self.group_gap,
                ..area
            };
            if reach.intersection(viewport).is_none() {
                continue;
            }
            let draw = |renderer: &mut Renderer| {
                held.element.as_widget().draw(
                    tree,
                    renderer,
                    theme,
                    style,
                    child.with_virtual_offset(offset),
                    cursor,
                    viewport,
                );
            };
            match heading {
                // A layer is drawn by kind, all its boxes and then all its text, and
                // not in the order that it was told. So what covers the rows is in a
                // layer of its own, which begins after theirs. It has the viewport's
                // bounds and not the heading's: the focus can be drawn round a control.
                Some(h) if moved => renderer.with_layer(*viewport, |renderer| {
                    let mut fill = crate::surface::filled(h.ground.surface(), theme).fill;
                    fill.a = 1.0;
                    let covers = renderer::Quad {
                        bounds: area,
                        ..Default::default()
                    };
                    renderer.fill_quad(covers, fill);
                    draw(renderer);
                }),
                _ => draw(renderer),
            }
        }
    }

    /// Each thing held is given every event, in order, as the toolkit's
    /// row gives them: it does not stop where one is captured. What a heading covers
    /// hears of a press on the heading, with no pointer over it, as of any press
    /// elsewhere: a box that is typed into lets go of the keyboard at one. It does not
    /// hear of the wheel, which is the heading's and then the list's.
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let is_wheel = matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. }));
        let offset = layout.virtual_offset();
        for ((held, tree), (child, _, here)) in self
            .held
            .iter_mut()
            .zip(&mut tree.children)
            .zip(positions(self.heading.as_deref(), layout, cursor))
        {
            let is_covered = cursor.position().is_some() && here.position().is_none();
            if is_covered && is_wheel {
                continue;
            }
            held.element.as_widget_mut().update(
                tree,
                event,
                child.with_virtual_offset(offset),
                here,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    /// Nothing, where the rendering is refused and has a fault
    /// (`Faults::operated_on`): a refused surface is operated on nowhere,
    /// and whether a fault refuses it is the rendering's rule. It is asked
    /// before each thing held and not once for them all, because a fault
    /// can be found while an operation is under way: a native widget that
    /// lays its content out again when it is operated on (one that shows
    /// its content in an overlay does) has that content, a placing widget,
    /// record what it finds then, and the things held after it, which may
    /// be leaves with no placing widget of their own to ask, are then not
    /// reached in that pass.
    ///
    /// While nothing refuses, for each thing held in order: what its part
    /// publishes, at the plan's box (each region and then each report, a
    /// family's before its form's), and then the thing itself. A region's
    /// bounds have the virtual offset taken off them and a report's have
    /// not.
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if !self.faults.operated_on() {
            return;
        }
        let offset = layout.virtual_offset();
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            let mut said = super::listed::HeadingAt::default();
            if let Some(heading) = &self.heading {
                operation.custom(None, heading.cover(layout.bounds()), &mut said);
            }
            let heading = self.heading.as_deref().filter(|_| !said.as_laid_out);
            for ((held, tree), (child, is_moved, _)) in self
                .held
                .iter_mut()
                .zip(&mut tree.children)
                .zip(positions(heading, layout, mouse::Cursor::Unavailable))
            {
                if !self.faults.operated_on() {
                    return;
                }
                let bounds = Rectangle::new(child.position(), held.size);
                for published in &held.published {
                    for region in &published.regions {
                        let mut bounds = bounds;
                        bounds.x -= offset.x;
                        bounds.y -= offset.y;
                        let mut accepted = AcceptedRegion {
                            region: region.clone(),
                            bounds,
                        };
                        operation.custom(None, bounds, &mut accepted);
                    }
                    for report in &published.reports {
                        // An operation is given a copy: it cannot change
                        // what is published next time.
                        let mut accepted = AcceptedSourceReport {
                            report: report.clone(),
                            bounds,
                        };
                        operation.custom(None, bounds, &mut accepted);
                    }
                }
                let covers = heading.filter(|_| is_moved);
                let covers = covers.map(|heading| heading.cover(layout.bounds()));
                let over = covers.map(|_| Around::Over);
                within(over, covers.unwrap_or(bounds), operation, |operation| {
                    held.element.as_widget_mut().operate(
                        tree,
                        child.with_virtual_offset(offset),
                        renderer,
                        operation,
                    );
                });
            }
        });
    }

    /// The greatest of the things held, as the toolkit's row answers.
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let offset = layout.virtual_offset();
        self.held
            .iter()
            .zip(&tree.children)
            .zip(positions(self.heading.as_deref(), layout, cursor))
            .map(|((held, tree), (child, _, here))| {
                if cursor.position().is_some() && here.position().is_none() {
                    return mouse::Interaction::default();
                }
                held.element.as_widget().mouse_interaction(
                    tree,
                    child.with_virtual_offset(offset),
                    here,
                    viewport,
                    renderer,
                )
            })
            .max()
            .unwrap_or_default()
    }

    /// The overlays of the things held, as one group.
    fn overlay<'node>(
        &'node mut self,
        tree: &'node mut Tree,
        layout: Layout<'node>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'node, Message, Theme, Renderer>> {
        let offset = layout.virtual_offset();
        let overlays = self
            .held
            .iter_mut()
            .zip(&mut tree.children)
            .zip(positions(
                self.heading.as_deref(),
                layout,
                mouse::Cursor::Unavailable,
            ))
            .filter_map(|((held, tree), (child, _, _))| {
                held.element.as_widget_mut().overlay(
                    tree,
                    child.with_virtual_offset(offset),
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect::<Vec<_>>();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }

    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        destinations: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        let offset = layout.virtual_offset();
        for ((held, tree), (child, _, _)) in self.held.iter().zip(&tree.children).zip(positions(
            self.heading.as_deref(),
            layout,
            mouse::Cursor::Unavailable,
        )) {
            held.element.as_widget().drag_destinations(
                tree,
                child.with_virtual_offset(offset),
                renderer,
                destinations,
            );
        }
    }

    /// The nodes of the things held, joined, as the toolkit's row answers.
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let offset = layout.virtual_offset();
        iced_accessibility::A11yTree::join(
            self.held
                .iter()
                .zip(&tree.children)
                .zip(positions(self.heading.as_deref(), layout, cursor))
                .enumerate()
                .map(|(index, ((held, tree), (child, _, cursor)))| {
                    // Native buttons publish Layout::bounds directly. Give the
                    // heading window coordinates, consuming the virtual offset once.
                    let child = if index == 0
                        && let Some(h) = self.heading.as_deref()
                    {
                        let at = layout.position();
                        Layout::with_offset(
                            Vector::new(at.x, at.y + h.shift.get()) - offset,
                            &h.node,
                        )
                    } else {
                        child.with_virtual_offset(offset)
                    };
                    held.element.as_widget().a11y_nodes(child, tree, cursor)
                }),
        )
    }
}
