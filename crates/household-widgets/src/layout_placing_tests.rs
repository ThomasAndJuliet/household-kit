// SPDX-License-Identifier: GPL-3.0-only

//! The placing widget by itself (`layout_placing.rs`).
//!
//! The tests here hold the widget's own rules, one at a time: what each
//! kind of thing held is laid out with and what its node may be, each step
//! of the layout, and each thing a widget is asked afterwards. Most of the
//! last are said twice: as what the placing widget does, and as "what a
//! row of the toolkit does with the same things at the same places", so
//! that a hook that drifts from the toolkit's own containers is found.
//!
//! The things held are probes (`Probe`): a native widget of one size that
//! writes down what it is asked, with what layout, and keeps in the tree
//! the number of the probe that first stood at its place.

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::Point;
use cosmic::iced::advanced::clipboard::{self, DndDestinationRectangles};
use cosmic::iced::advanced::widget::operation::Scrollable;
use cosmic::iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use cosmic::iced::clipboard::dnd::{self, DndAction, DndDestinationRectangle};
use cosmic::iced::widget::{Row, scrollable};
use std::any::Any;
use std::cell::RefCell;

/// One thing a probe was asked.
#[derive(Clone, Debug, PartialEq)]
enum Saw {
    /// It was laid out with these limits.
    Limits(u64, layout::Limits),
    /// It was drawn, with this layout, viewport and cursor.
    Drawn {
        probe: u64,
        bounds: Rectangle,
        offset: Vector,
        viewport: Rectangle,
        cursor: mouse::Cursor,
    },
    /// It was given an event, with this layout, cursor and viewport.
    Event {
        probe: u64,
        bounds: Rectangle,
        offset: Vector,
        cursor: mouse::Cursor,
        viewport: Rectangle,
    },
    /// It was operated on.
    Operated {
        probe: u64,
        bounds: Rectangle,
        offset: Vector,
    },
    /// It was asked what the pointer is over, for its overlay, or for
    /// its drag destinations, and was handed `with` beside its layout.
    Asked {
        probe: u64,
        what: &'static str,
        offset: Vector,
        with: With,
    },
}

/// What a probe is handed with a question, beside its layout.
#[derive(Clone, Copy, Debug, PartialEq)]
enum With {
    /// Asked what the pointer is over: the cursor and the viewport.
    Pointer(mouse::Cursor, Rectangle),
    /// Asked for its overlay: the viewport, and how far the overlay is
    /// to be moved, which is how far the holders of the thing are
    /// scrolled.
    Overlay(Rectangle, Vector),
    /// Asked for its drag destinations: nothing more.
    Nothing,
}

/// The cursor every probe of these tests is drawn with, the viewport it
/// is given an event with and asked for the pointer and its overlay
/// with, and how far its overlay is to be moved. Each is unlike anything
/// a holder could make of its own layout, so that a holder that hands on
/// something else than it was handed is seen.
const DRAWN_WITH: mouse::Cursor = mouse::Cursor::Available(Point::new(2.0, 3.0));
const SEEN_THROUGH: Rectangle = Rectangle {
    x: 3.0,
    y: 4.0,
    width: 1000.0,
    height: 1000.0,
};
const MOVED_BY: Vector = Vector::new(7.0, 9.0);

/// What the probes of one test were asked, in order.
type Log = Rc<RefCell<Vec<Saw>>>;

/// A native widget `size` large whatever it is offered, that writes down
/// what it is asked.
#[derive(Clone)]
struct Probe {
    number: u64,
    size: Size,
    log: Log,
    name: Option<widget::Id>,
    /// Whether it captures every event.
    captures: bool,
    /// What the pointer is over it.
    over: mouse::Interaction,
    /// Whether it has an overlay.
    overlay: bool,
}

/// The state of a probe: the number of the probe the state was made for.
/// A later probe at the same place in the tree is given this state, so
/// the number says whose state a place has.
struct Born(u64);

/// What a probe hands an operation.
struct Number(u64);

/// A probe's overlay.
struct Over;

impl overlay::Overlay<(), Theme, Renderer> for Over {
    fn layout(&mut self, _: &Renderer, _: Size) -> layout::Node {
        layout::Node::new(Size::new(1.0, 1.0))
    }
    fn draw(
        &self,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
    ) {
    }
}

fn probe(number: u64, width: f32, height: f32, log: &Log) -> Probe {
    Probe {
        number,
        size: Size::new(width, height),
        log: log.clone(),
        name: None,
        captures: false,
        over: mouse::Interaction::default(),
        overlay: false,
    }
}

impl Probe {
    fn named(mut self, name: &'static str) -> Self {
        self.name = Some(widget::Id::new(name));
        self
    }
    fn capturing(mut self) -> Self {
        self.captures = true;
        self
    }
    fn over(mut self, over: mouse::Interaction) -> Self {
        self.over = over;
        self
    }
    fn with_overlay(mut self) -> Self {
        self.overlay = true;
        self
    }
    fn element(&self) -> Element<'static, ()> {
        Element::new(self.clone())
    }
}

impl Widget<(), Theme, Renderer> for Probe {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Born>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Born(self.number))
    }
    fn id(&self) -> Option<widget::Id> {
        self.name.clone()
    }
    fn set_id(&mut self, id: widget::Id) {
        self.name = Some(id);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.log
            .borrow_mut()
            .push(Saw::Limits(self.number, *limits));
        layout::Node::new(self.size)
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.log.borrow_mut().push(Saw::Drawn {
            probe: self.number,
            bounds: layout.bounds(),
            offset: layout.virtual_offset(),
            viewport: *viewport,
            cursor,
        });
    }
    fn update(
        &mut self,
        _: &mut Tree,
        _: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, ()>,
        viewport: &Rectangle,
    ) {
        self.log.borrow_mut().push(Saw::Event {
            probe: self.number,
            bounds: layout.bounds(),
            offset: layout.virtual_offset(),
            cursor,
            viewport: *viewport,
        });
        if self.captures {
            shell.capture_event();
        }
    }
    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.log.borrow_mut().push(Saw::Operated {
            probe: self.number,
            bounds: layout.bounds(),
            offset: layout.virtual_offset(),
        });
        operation.custom(None, layout.bounds(), &mut Number(self.number));
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        self.log.borrow_mut().push(Saw::Asked {
            probe: self.number,
            what: "the pointer",
            offset: layout.virtual_offset(),
            with: With::Pointer(cursor, *viewport),
        });
        if cursor.is_over(layout.bounds()) {
            self.over
        } else {
            mouse::Interaction::default()
        }
    }
    fn overlay<'a>(
        &'a mut self,
        _: &'a mut Tree,
        layout: Layout<'a>,
        _: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, (), Theme, Renderer>> {
        self.log.borrow_mut().push(Saw::Asked {
            probe: self.number,
            what: "its overlay",
            offset: layout.virtual_offset(),
            with: With::Overlay(*viewport, translation),
        });
        self.overlay.then(|| overlay::Element::new(Box::new(Over)))
    }
    fn drag_destinations(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        _: &Renderer,
        destinations: &mut DndDestinationRectangles,
    ) {
        let bounds = layout.bounds();
        self.log.borrow_mut().push(Saw::Asked {
            probe: self.number,
            what: "its drag destinations",
            offset: layout.virtual_offset(),
            with: With::Nothing,
        });
        destinations.push(DndDestinationRectangle {
            id: u128::from(self.number),
            rectangle: dnd::Rectangle {
                x: f64::from(bounds.x),
                y: f64::from(bounds.y),
                width: f64::from(bounds.width),
                height: f64::from(bounds.height),
            },
            mime_types: Vec::new(),
            actions: DndAction::Move,
            preferred: DndAction::Move,
        });
    }
}

/// One thing an operation heard.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Heard {
    Container(Rectangle),
    Probe(u64, Rectangle),
    Region(u64, Rectangle),
    Report(u64, Rectangle),
    /// A scrollable: its box, and how far it is scrolled.
    Scrollable(Rectangle, Vector),
}

/// An operation that writes down what it hears, and scrolls the
/// scrollable it hears `scroll.0`th to `scroll.1`, both ways. The toolkit
/// tells an operation of a scrollable after it has told it of what the
/// scrollable scrolls.
#[derive(Default)]
struct Hears {
    heard: Vec<Heard>,
    scrollables: usize,
    scroll: Option<(usize, f32)>,
}

impl Operation for Hears {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn container(&mut self, _: Option<&widget::Id>, bounds: Rectangle) {
        self.heard.push(Heard::Container(bounds));
    }
    fn scrollable(
        &mut self,
        _: Option<&widget::Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.heard.push(Heard::Scrollable(bounds, translation));
        if let Some((which, to)) = self.scroll
            && which == self.scrollables
        {
            state.scroll_to(AbsoluteOffset {
                x: Some(to),
                y: Some(to),
            });
        }
        self.scrollables += 1;
    }
    fn custom(&mut self, _: Option<&widget::Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(Number(number)) = state.downcast_ref::<Number>() {
            self.heard.push(Heard::Probe(*number, bounds));
        } else if let Some(region) = state.downcast_ref::<AcceptedRegion>() {
            assert_eq!(region.bounds, bounds);
            self.heard
                .push(Heard::Region(region.region.id.0, region.bounds));
        } else if let Some(report) = state.downcast_ref::<AcceptedSourceReport>() {
            assert_eq!(report.bounds, bounds);
            self.heard
                .push(Heard::Report(report.report.source.0, report.bounds));
        }
    }
}

/// A widget with its tree and its layout.
struct Stood {
    element: Element<'static, ()>,
    tree: Tree,
    node: layout::Node,
    /// The virtual offset of the layout it is asked everything with:
    /// what a scrollable round it would say it is scrolled by.
    offset: Vector,
}

/// `element` with a new tree, laid out with `limits`.
fn stand(mut element: Element<'static, ()>, limits: layout::Limits, renderer: &Renderer) -> Stood {
    let mut tree = Tree::new(element.as_widget());
    let node = element.as_widget_mut().layout(&mut tree, renderer, &limits);
    Stood {
        element,
        tree,
        node,
        offset: Vector::ZERO,
    }
}

impl Stood {
    /// `element` in this one's place: given this one's tree as the toolkit
    /// gives it (`Tree::diff`), and laid out.
    fn replaced_by(
        mut self,
        mut element: Element<'static, ()>,
        limits: layout::Limits,
        renderer: &Renderer,
    ) -> Self {
        self.tree.diff(element.as_widget_mut());
        let node = element
            .as_widget_mut()
            .layout(&mut self.tree, renderer, &limits);
        Self {
            element,
            tree: self.tree,
            node,
            offset: self.offset,
        }
    }

    /// What an operation hears, after it scrolls what `scroll` says.
    fn hears(&mut self, scroll: Option<(usize, f32)>, renderer: &Renderer) -> Vec<Heard> {
        let mut hears = Hears {
            scroll,
            ..Hears::default()
        };
        self.element.as_widget_mut().operate(
            &mut self.tree,
            Layout::new(&self.node).with_virtual_offset(self.offset),
            renderer,
            &mut hears,
        );
        hears.heard
    }

    /// Give it one event; whether the event was captured.
    fn given_an_event(&mut self, renderer: &Renderer) -> bool {
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        self.element.as_widget_mut().update(
            &mut self.tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Layout::new(&self.node).with_virtual_offset(self.offset),
            mouse::Cursor::Available(Point::new(1.0, 1.0)),
            renderer,
            &mut clipboard::Null,
            &mut shell,
            &SEEN_THROUGH,
        );
        shell.is_event_captured()
    }

    fn drawn(&self, viewport: Rectangle, renderer: &mut Renderer) {
        self.element.as_widget().draw(
            &self.tree,
            renderer,
            &Theme::default(),
            &renderer::Style::default(),
            Layout::new(&self.node).with_virtual_offset(self.offset),
            DRAWN_WITH,
            &viewport,
        );
    }

    fn pointer_at(&self, x: f32, y: f32, renderer: &Renderer) -> mouse::Interaction {
        self.element.as_widget().mouse_interaction(
            &self.tree,
            Layout::new(&self.node).with_virtual_offset(self.offset),
            mouse::Cursor::Available(Point::new(x, y)),
            &SEEN_THROUGH,
            renderer,
        )
    }

    /// How many overlays its group of overlays has, or none where it has
    /// no overlay.
    fn overlays(&mut self, renderer: &Renderer) -> Option<usize> {
        let room = Size::new(1000.0, 1000.0);
        self.element
            .as_widget_mut()
            .overlay(
                &mut self.tree,
                Layout::new(&self.node).with_virtual_offset(self.offset),
                renderer,
                &SEEN_THROUGH,
                MOVED_BY,
            )
            .map(|mut overlay| {
                overlay
                    .as_overlay_mut()
                    .layout(renderer, room)
                    .children()
                    .len()
            })
    }

    /// Each drag destination: its number and its box.
    fn destinations(&self, renderer: &Renderer) -> Vec<(u128, [f64; 4])> {
        let mut destinations = DndDestinationRectangles::new();
        self.element.as_widget().drag_destinations(
            &self.tree,
            Layout::new(&self.node).with_virtual_offset(self.offset),
            renderer,
            &mut destinations,
        );
        destinations
            .into_rectangles()
            .into_iter()
            .map(|one| {
                let at = one.rectangle;
                (one.id, [at.x, at.y, at.width, at.height])
            })
            .collect()
    }

    /// The number each probe's state in the tree was made for, in the
    /// tree's order.
    fn born(&self) -> Vec<u64> {
        fn walk(tree: &Tree, found: &mut Vec<u64>) {
            if tree.tag == tree::Tag::of::<Born>() {
                found.push(tree.state.downcast_ref::<Born>().0);
            }
            for child in &tree.children {
                walk(child, found);
            }
        }
        let mut found = Vec::new();
        walk(&self.tree, &mut found);
        found
    }
}

/// The log's contents, taken out.
fn taken(log: &Log) -> Vec<Saw> {
    std::mem::take(&mut *log.borrow_mut())
}

/// Room enough for every holder of these tests.
fn room() -> layout::Limits {
    layout::Limits::new(Size::ZERO, Size::new(500.0, 200.0))
}

/// The probes side by side from the left, their tops at the top, in a row
/// of the toolkit.
fn in_a_row(probes: &[Probe]) -> Element<'static, ()> {
    Row::from_vec(probes.iter().map(Probe::element).collect()).into()
}

/// The same probes at the same places in a placing widget, each as a
/// leaf's view of its own size, the `index`th at the path `[index]`.
fn in_a_placing(probes: &[Probe], faults: &Faults) -> Element<'static, ()> {
    let width = probes.iter().map(|probe| probe.size.width).sum();
    let height = probes
        .iter()
        .map(|probe| probe.size.height)
        .fold(0.0, f32::max);
    let mut x = 0.0;
    let things: Vec<_> = probes
        .iter()
        .enumerate()
        .map(|(index, probe)| {
            let position = Point::new(x, 0.0);
            x += probe.size.width;
            Ok(Held::view(
                probe.element(),
                position,
                probe.size,
                Path::root().below(index),
                ViewSizes::exactly(probe.size),
                false,
            ))
        })
        .collect();
    Placing::of(
        Size::new(width, height),
        Path::root(),
        things,
        faults.clone(),
    )
    .into()
}

/// A placing widget of 200 by 100 that holds the one thing `held` makes of
/// a probe 30 by 10, laid out in room enough: the limits the probe was
/// laid out with.
fn limits_of(held: impl FnOnce(Element<'static, ()>) -> Held<'static, ()>) -> layout::Limits {
    let log = Log::default();
    let thing = held(probe(1, 30.0, 10.0, &log).element());
    let placing = Placing::of(
        Size::new(200.0, 100.0),
        Path::root(),
        [Ok(thing)],
        Faults::showing(),
    );
    stand(placing.into(), room(), &renderer());
    match taken(&log).as_slice() {
        [Saw::Limits(1, limits)] => *limits,
        other => panic!("the probe was laid out once: {other:?}"),
    }
}

/// The faults of a placing widget that holds the one thing `held` makes of
/// a probe that comes out `shown`.
fn faults_of(
    shown: Size,
    held: impl FnOnce(Element<'static, ()>) -> Held<'static, ()>,
) -> Vec<Fault> {
    let log = Log::default();
    let faults = Faults::showing();
    let thing = held(probe(1, shown.width, shown.height, &log).element());
    let placing = Placing::of(
        Size::new(200.0, 100.0),
        Path::root(),
        [Ok(thing)],
        faults.clone(),
    );
    stand(placing.into(), room(), &renderer());
    faults.all()
}

const BOX: Size = Size::new(80.0, 30.0);

fn at() -> Path {
    Path::root().below(3).below(1)
}

#[test]
fn a_placing_widget_is_its_size_whatever_it_is_given_and_says_where_the_limits_do_not_admit_it() {
    let renderer = renderer();
    let size = Size::new(100.0, 40.0);
    let unbounded = Size::new(f32::INFINITY, f32::INFINITY);
    for (least, most, admitted) in [
        (Size::ZERO, size, true),
        (Size::ZERO, unbounded, true),
        (Size::ZERO, Size::new(500.0, 200.0), true),
        // Its own size at both ends, which is what a button of fixed
        // lengths that pads as its frame declares hands its content.
        (size, size, true),
        // Less room by half the tolerance, and by twice it.
        (Size::ZERO, Size::new(100.0 - 0.0005, 40.0), true),
        (Size::ZERO, Size::new(100.0 - 0.002, 40.0), false),
        (Size::ZERO, Size::new(100.0, 40.0 - 0.002), false),
        (Size::ZERO, Size::new(60.0, 40.0), false),
        (Size::ZERO, Size::new(100.0, 10.0), false),
        (Size::ZERO, Size::ZERO, false),
        // A least size above its own, by half the tolerance and by twice
        // it, each way: it is its size all the same, and says so.
        (Size::new(100.0 + 0.0005, 40.0), unbounded, true),
        (Size::new(100.0 + 0.002, 40.0), unbounded, false),
        (Size::new(100.0, 40.0 + 0.002), unbounded, false),
        (Size::new(110.0, 0.0), Size::new(110.0, 400.0), false),
        (Size::new(0.0, 50.0), Size::new(400.0, 50.0), false),
        (Size::new(300.0, 300.0), Size::new(400.0, 400.0), false),
        // Too little one way and too much the other.
        (Size::new(0.0, 50.0), Size::new(60.0, 50.0), false),
    ] {
        let faults = Faults::showing();
        let placing: Element<'static, ()> = Placing::of(size, at(), [], faults.clone()).into();
        assert_eq!(
            placing.as_widget().size(),
            Size::new(Length::Fixed(100.0), Length::Fixed(40.0))
        );
        let stood = stand(placing, layout::Limits::new(least, most), &renderer);
        assert_eq!(stood.node.size(), size, "given {least:?} to {most:?}");
        let expected = if admitted {
            Vec::new()
        } else {
            vec![Fault {
                at: at(),
                differs: Differs::InRoom {
                    planned: size,
                    least,
                    most,
                },
            }]
        };
        assert_eq!(faults.all(), expected, "given {least:?} to {most:?}");
    }
}

// A placing widget whose box is no part's own, but all that a part's
// native widget has inside it (`Whose::Inside`), says the same of the
// same limits in the words for that: `Differs::InPadding`, at the part
// whose native widget it is.
#[test]
fn a_placing_widget_that_is_the_inside_of_a_parts_native_widget_says_so_of_that_part() {
    let renderer = renderer();
    let size = Size::new(100.0, 40.0);
    for (least, most, admitted) in [
        (Size::ZERO, size, true),
        (Size::ZERO, Size::new(92.0, f32::INFINITY), false),
        (Size::new(104.0, 0.0), Size::new(104.0, 400.0), false),
    ] {
        let faults = Faults::showing();
        let placing: Element<'static, ()> =
            Placing::whose(size, Whose::Inside(at()), [], faults.clone()).into();
        let stood = stand(placing, layout::Limits::new(least, most), &renderer);
        assert_eq!(stood.node.size(), size, "given {least:?} to {most:?}");
        let expected = if admitted {
            Vec::new()
        } else {
            vec![Fault {
                at: at(),
                differs: Differs::InPadding {
                    inside: size,
                    least,
                    most,
                },
            }]
        };
        assert_eq!(faults.all(), expected, "given {least:?} to {most:?}");
    }
}

#[test]
fn a_leafs_view_is_laid_out_in_its_boxs_width_and_at_its_own_height() {
    let none = Size::ZERO;
    let endless = f32::INFINITY;
    let view = |size: Size, ranges: bool| {
        limits_of(move |probe| {
            Held::view(
                probe,
                Point::ORIGIN,
                size,
                at(),
                ViewSizes::exactly(size),
                ranges,
            )
        })
    };
    // No least size; the box's width; no bound on its height, which is
    // compressed to its own; its width not compressed.
    assert_eq!(
        view(BOX, false),
        layout::Limits::with_compression(none, Size::new(80.0, endless), Size::new(false, true))
    );
    // A leaf that takes a range of heights and was given one: within the
    // box's height, and not compressed.
    assert_eq!(
        view(BOX, true),
        layout::Limits::with_compression(none, Size::new(80.0, 30.0), Size::new(false, false))
    );
    // Where the box's width has no bound, the width is compressed.
    let wide = Size::new(endless, 30.0);
    assert_eq!(
        view(wide, false),
        layout::Limits::with_compression(none, Size::new(endless, endless), Size::new(true, true))
    );
    assert_eq!(
        view(wide, true),
        layout::Limits::with_compression(none, Size::new(endless, 30.0), Size::new(true, false))
    );
}

#[test]
fn a_native_thing_is_laid_out_in_its_boxs_width_with_no_bound_on_its_height_and_compressed() {
    assert_eq!(
        limits_of(|probe| Held::native(probe, Point::ORIGIN, BOX, at())),
        layout::Limits::with_compression(
            Size::ZERO,
            Size::new(80.0, f32::INFINITY),
            Size::new(true, true)
        )
    );
}

#[test]
fn a_thing_that_fills_is_laid_out_in_its_box_and_not_compressed() {
    let limits = limits_of(|probe| Held::filling(probe, Point::ORIGIN, BOX, at()));
    assert_eq!(
        limits,
        layout::Limits::with_compression(Size::ZERO, BOX, Size::new(false, false))
    );
    assert_eq!(limits, layout::Limits::new(Size::ZERO, BOX));
}

#[test]
fn a_leafs_view_may_be_any_size_its_plan_recorded_and_no_other() {
    let sizes = ViewSizes {
        least: Size::new(40.0, 10.0),
        most: Size::new(80.0, 30.0),
    };
    let found = |width: f32, height: f32| {
        faults_of(Size::new(width, height), move |probe| {
            Held::view(probe, Point::ORIGIN, BOX, at(), sizes, false)
        })
    };
    for (width, height) in [
        (40.0, 10.0),
        (80.0, 30.0),
        (60.0, 20.0),
        // Outside by half the tolerance, each way.
        (40.0 - 0.0005, 10.0),
        (80.0 + 0.0005, 30.0),
        (60.0, 10.0 - 0.0005),
        (60.0, 30.0 + 0.0005),
    ] {
        assert_eq!(found(width, height), Vec::new(), "{width} by {height}");
    }
    for (width, height) in [
        // Outside by twice the tolerance, each way.
        (40.0 - 0.002, 20.0),
        (80.0 + 0.002, 20.0),
        (60.0, 10.0 - 0.002),
        (60.0, 30.0 + 0.002),
        (f32::INFINITY, 20.0),
        (60.0, f32::INFINITY),
        (f32::NAN, 20.0),
    ] {
        let faults = found(width, height);
        let [fault] = faults.as_slice() else {
            panic!("{width} by {height}: {faults:?}");
        };
        assert_eq!(fault.at, at());
        let Differs::InSize { least, most, shown } = fault.differs else {
            panic!("{width} by {height}: {fault:?}");
        };
        assert_eq!((least, most), (sizes.least, sizes.most));
        assert!(shown.width.to_bits() == width.to_bits() && shown.height == height);
    }
}

#[test]
fn a_native_thing_and_a_thing_that_fills_may_be_their_box_alone() {
    type Makes = fn(Element<'static, ()>) -> Held<'static, ()>;
    let kinds: [(&str, Makes); 2] = [
        ("native", |probe| {
            Held::native(probe, Point::ORIGIN, BOX, at())
        }),
        ("filling", |probe| {
            Held::filling(probe, Point::ORIGIN, BOX, at())
        }),
    ];
    for (kind, held) in kinds {
        for shown in [
            BOX,
            Size::new(80.0 + 0.0005, 30.0),
            Size::new(80.0, 30.0 - 0.0005),
        ] {
            assert_eq!(faults_of(shown, held), Vec::new(), "{kind} {shown:?}");
        }
        for shown in [
            Size::new(80.0 + 0.002, 30.0),
            Size::new(80.0 - 0.002, 30.0),
            Size::new(80.0, 30.0 + 0.002),
            Size::new(80.0, 30.0 - 0.002),
            Size::new(72.0, 22.0),
            Size::new(80.0, f32::INFINITY),
        ] {
            assert_eq!(
                faults_of(shown, held),
                vec![Fault {
                    at: at(),
                    differs: Differs::InSize {
                        least: BOX,
                        most: BOX,
                        shown,
                    },
                }],
                "{kind} {shown:?}"
            );
        }
    }
}

#[test]
fn each_thing_stands_at_its_position_whatever_size_it_came_out() {
    let renderer = renderer();
    let log = Log::default();
    let faults = Faults::showing();
    // Positions that are not exact in binary, one before the corner and
    // one past the far edge: a position is the plan's, and is not kept
    // inside the box.
    let positions = [
        Point::new(0.0, 0.0),
        Point::new(12.3, -4.7),
        Point::new(1000.1, 7.0),
    ];
    let things: Vec<_> = positions
        .iter()
        .zip(1..)
        .map(|(position, number)| {
            // The second comes out smaller than its box.
            let shown = if number == 2 { 20.0 } else { 30.0 };
            Ok(Held::view(
                probe(number, shown, 10.0, &log).element(),
                *position,
                Size::new(30.0, 10.0),
                Path::root().below(7),
                ViewSizes::exactly(Size::new(30.0, 10.0)),
                false,
            ))
        })
        .collect();
    let placing = Placing::of(Size::new(50.0, 50.0), Path::root(), things, faults.clone());
    let stood = stand(placing.into(), room(), &renderer);
    assert_eq!(stood.node.size(), Size::new(50.0, 50.0));
    let boxes: Vec<Rectangle> = stood
        .node
        .children()
        .iter()
        .map(layout::Node::bounds)
        .collect();
    assert_eq!(
        boxes,
        [
            Rectangle::new(positions[0], Size::new(30.0, 10.0)),
            Rectangle::new(positions[1], Size::new(20.0, 10.0)),
            Rectangle::new(positions[2], Size::new(30.0, 10.0)),
        ]
    );
    assert_eq!(stood.born(), [1, 2, 3]);
    // One fault, for the one that is not a size its plan allows.
    assert_eq!(faults.all().len(), 1);
}

#[test]
fn a_placement_whose_plan_is_not_its_parts_is_recorded_at_every_layout() {
    let renderer = renderer();
    let log = Log::default();
    let faults = Faults::showing();
    let lost = [Path::root().below(1), Path::root().below(4).below(0)];
    let held = |number: u64| {
        Ok(Held::view(
            probe(number, 30.0, 10.0, &log).element(),
            Point::new(0.0, 0.0),
            Size::new(30.0, 10.0),
            Path::root().below(0),
            ViewSizes::exactly(Size::new(30.0, 10.0)),
            false,
        ))
    };
    let things = vec![held(1), Err(lost[0].clone()), held(2), Err(lost[1].clone())];
    let mut placing: Element<'static, ()> =
        Placing::of(Size::new(50.0, 50.0), Path::root(), things, faults.clone()).into();
    // Nothing is held for a placement that is not its part's.
    let mut tree = Tree::new(placing.as_widget());
    assert_eq!(tree.children.len(), 2);
    let expected: Vec<Fault> = lost
        .iter()
        .map(|at| Fault {
            at: at.clone(),
            differs: Differs::InShape,
        })
        .collect();
    assert!(faults.is_empty());
    // A pop-up keeps its widgets between layouts and empties the list
    // before each.
    for _ in 0..3 {
        faults.clear();
        placing
            .as_widget_mut()
            .layout(&mut tree, &renderer, &room());
        assert_eq!(faults.all(), expected);
    }
}

#[test]
fn a_tree_with_too_few_children_is_laid_out_as_far_as_it_goes_and_recorded() {
    let mut renderer = renderer();
    let log = Log::default();
    let faults = Faults::showing();
    let probes = [probe(1, 30.0, 10.0, &log), probe(2, 30.0, 10.0, &log)];
    let mut placing = in_a_placing(&probes, &faults);
    let mut tree = Tree::new(placing.as_widget());
    tree.children.truncate(1);
    let node = placing
        .as_widget_mut()
        .layout(&mut tree, &renderer, &room());
    assert_eq!(node.size(), Size::new(60.0, 10.0));
    assert_eq!(node.children().len(), 1);
    assert_eq!(
        faults.all(),
        vec![Fault {
            at: Path::root(),
            differs: Differs::InShape,
        }]
    );
    // And everything else it is asked reaches what was laid out, and
    // nothing fails.
    let mut stood = Stood {
        element: placing,
        tree,
        node,
        offset: Vector::ZERO,
    };
    taken(&log);
    stood.hears(None, &renderer);
    stood.given_an_event(&renderer);
    stood.drawn(Rectangle::with_size(Size::new(500.0, 200.0)), &mut renderer);
    stood.pointer_at(1.0, 1.0, &renderer);
    stood.overlays(&renderer);
    assert_eq!(stood.destinations(&renderer).len(), 1);
    let asked: Vec<u64> = taken(&log)
        .iter()
        .map(|saw| match saw {
            Saw::Limits(probe, _)
            | Saw::Drawn { probe, .. }
            | Saw::Event { probe, .. }
            | Saw::Operated { probe, .. }
            | Saw::Asked { probe, .. } => *probe,
        })
        .collect();
    assert_eq!(asked, [1; 6]);
}

/// What a holder of three probes answers to everything a widget is asked
/// after its layout.
#[derive(Debug, PartialEq)]
struct Answers {
    size: Size,
    boxes: Vec<Rectangle>,
    heard: Vec<Heard>,
    captured: bool,
    /// What the probes saw of the operation, the event, three drawings
    /// (of everything, of the middle alone, and of nothing), the pointer
    /// at five points, the overlays and the drag destinations.
    saw: Vec<Saw>,
    pointer: Vec<mouse::Interaction>,
    overlays: Option<usize>,
    destinations: Vec<(u128, [f64; 4])>,
}

/// Three probes, 30, 50 and 40 wide: the first captures every event, the
/// last two have overlays where `overlays` says.
fn three(log: &Log, overlays: bool) -> [Probe; 3] {
    let second = probe(2, 50.0, 20.0, log).over(mouse::Interaction::Grab);
    let third = probe(3, 40.0, 10.0, log).over(mouse::Interaction::Text);
    [
        probe(1, 30.0, 10.0, log)
            .over(mouse::Interaction::Pointer)
            .capturing(),
        if overlays {
            second.with_overlay()
        } else {
            second
        },
        if overlays {
            third.with_overlay()
        } else {
            third
        },
    ]
}

fn answers(holder: Element<'static, ()>, log: &Log) -> Answers {
    let mut renderer = renderer();
    let mut stood = stand(holder, room(), &renderer);
    // The limits are the holder's own business: a row gives each part
    // what is left, a placing widget what its plan says.
    taken(log);
    let heard = stood.hears(None, &renderer);
    let captured = stood.given_an_event(&renderer);
    for viewport in [
        Rectangle::with_size(Size::new(500.0, 200.0)),
        Rectangle::new(Point::new(35.0, 0.0), Size::new(40.0, 40.0)),
        Rectangle::new(Point::new(300.0, 300.0), Size::new(40.0, 40.0)),
    ] {
        stood.drawn(viewport, &mut renderer);
    }
    let pointer = [
        (15.0, 5.0),
        (55.0, 5.0),
        (100.0, 5.0),
        (15.0, 15.0),
        (300.0, 5.0),
    ]
    .into_iter()
    .map(|(x, y)| stood.pointer_at(x, y, &renderer))
    .collect();
    let overlays = stood.overlays(&renderer);
    let destinations = stood.destinations(&renderer);
    Answers {
        size: stood.node.size(),
        boxes: stood
            .node
            .children()
            .iter()
            .map(layout::Node::bounds)
            .collect(),
        heard,
        captured,
        saw: taken(log),
        pointer,
        overlays,
        destinations,
    }
}

#[test]
fn a_placing_widget_answers_what_a_row_of_the_same_things_at_the_same_places_answers() {
    for overlays in [true, false] {
        let log = Log::default();
        let probes = three(&log, overlays);
        let row = answers(in_a_row(&probes), &log);
        let placing = answers(in_a_placing(&probes, &Faults::showing()), &log);
        assert_eq!(placing, row);

        // And what that is, said out.
        let whole = Rectangle::with_size(Size::new(120.0, 20.0));
        let boxes = [
            Rectangle::new(Point::new(0.0, 0.0), Size::new(30.0, 10.0)),
            Rectangle::new(Point::new(30.0, 0.0), Size::new(50.0, 20.0)),
            Rectangle::new(Point::new(80.0, 0.0), Size::new(40.0, 10.0)),
        ];
        assert_eq!(placing.size, whole.size());
        assert_eq!(placing.boxes, boxes);
        // An operation: the holder, then each thing in order.
        assert_eq!(
            placing.heard,
            [
                Heard::Container(whole),
                Heard::Probe(1, boxes[0]),
                Heard::Probe(2, boxes[1]),
                Heard::Probe(3, boxes[2]),
            ]
        );
        // An event goes to every thing, in order, though the first
        // captured it.
        assert!(placing.captured);
        let none = Vector::ZERO;
        let everything = Rectangle::with_size(Size::new(500.0, 200.0));
        let middle = Rectangle::new(Point::new(35.0, 0.0), Size::new(40.0, 40.0));
        let saw = |probe: usize| (probe as u64 + 1, boxes[probe]);
        let operated = |(probe, bounds)| Saw::Operated {
            probe,
            bounds,
            offset: none,
        };
        // Each thing is handed the cursor and the viewport its holder was
        // handed, and no other.
        let given = |(probe, bounds)| Saw::Event {
            probe,
            bounds,
            offset: none,
            cursor: mouse::Cursor::Available(Point::new(1.0, 1.0)),
            viewport: SEEN_THROUGH,
        };
        let drawn = |(probe, bounds), viewport| Saw::Drawn {
            probe,
            bounds,
            offset: none,
            viewport,
            cursor: DRAWN_WITH,
        };
        // Every thing is asked what the pointer is over, at each of the
        // five points, with the cursor at that point and the viewport;
        // then for its overlay, with the viewport and how far the overlay
        // is to be moved; then for its drag destinations.
        let asked = |what: &'static str, with: With| {
            (1..=3).map(move |probe| Saw::Asked {
                probe,
                what,
                offset: none,
                with,
            })
        };
        let points = [
            (15.0, 5.0),
            (55.0, 5.0),
            (100.0, 5.0),
            (15.0, 15.0),
            (300.0, 5.0),
        ];
        let expected: Vec<Saw> = [
            operated(saw(0)),
            operated(saw(1)),
            operated(saw(2)),
            given(saw(0)),
            given(saw(1)),
            given(saw(2)),
            // Drawn: each thing whose box meets the viewport, which is
            // passed on as it was given.
            drawn(saw(0), everything),
            drawn(saw(1), everything),
            drawn(saw(2), everything),
            drawn(saw(1), middle),
        ]
        .into_iter()
        .chain(points.into_iter().flat_map(|(x, y)| {
            let cursor = mouse::Cursor::Available(Point::new(x, y));
            asked("the pointer", With::Pointer(cursor, SEEN_THROUGH))
        }))
        .chain(asked("its overlay", With::Overlay(SEEN_THROUGH, MOVED_BY)))
        .chain(asked("its drag destinations", With::Nothing))
        .collect();
        assert_eq!(placing.saw, expected);
        assert_eq!(
            placing.pointer,
            [
                mouse::Interaction::Pointer,
                mouse::Interaction::Grab,
                mouse::Interaction::Text,
                mouse::Interaction::default(),
                mouse::Interaction::default(),
            ]
        );
        assert_eq!(placing.overlays, overlays.then_some(2));
        // Each thing's, which the toolkit's list hands back last first.
        assert_eq!(
            placing.destinations,
            [
                (3, [80.0, 0.0, 40.0, 10.0]),
                (2, [30.0, 0.0, 50.0, 20.0]),
                (1, [0.0, 0.0, 30.0, 10.0]),
            ]
        );
    }
}

/// A leaf's view may be smaller than its box (a leaf that takes a range of
/// heights is given one, and a view may be narrower than the room it was
/// given). What is drawn goes by the plan's box and not by the view's
/// node: a view may draw outside its node.
#[test]
fn a_thing_is_drawn_where_its_plans_box_meets_the_viewport_though_its_view_does_not() {
    let mut renderer = renderer();
    let log = Log::default();
    let shown = Rectangle::new(Point::new(5.0, 7.0), Size::new(30.0, 10.0));
    let thing = Held::view(
        probe(1, shown.width, shown.height, &log).element(),
        shown.position(),
        BOX,
        at(),
        ViewSizes {
            least: Size::ZERO,
            most: BOX,
        },
        false,
    );
    let placing = Placing::of(
        Size::new(200.0, 100.0),
        Path::root(),
        [Ok(thing)],
        Faults::showing(),
    );
    let stood = stand(placing.into(), room(), &renderer);
    taken(&log);
    // The box is from 5 to 85 across and the view from 5 to 35.
    let over_the_box = Rectangle::new(Point::new(60.0, 0.0), Size::new(20.0, 50.0));
    let past_the_box = Rectangle::new(Point::new(90.0, 0.0), Size::new(20.0, 50.0));
    stood.drawn(over_the_box, &mut renderer);
    stood.drawn(past_the_box, &mut renderer);
    assert_eq!(
        taken(&log),
        [Saw::Drawn {
            probe: 1,
            bounds: shown,
            offset: Vector::ZERO,
            viewport: over_the_box,
            cursor: DRAWN_WITH,
        }]
    );
}

#[test]
fn the_pointer_is_over_the_greatest_of_the_things_it_is_over() {
    let renderer = renderer();
    let log = Log::default();
    // Two things at one place, which a plan never makes and a placing
    // widget does not forbid.
    for (first, second) in [
        (mouse::Interaction::Pointer, mouse::Interaction::Grab),
        (mouse::Interaction::Grab, mouse::Interaction::Pointer),
    ] {
        let things = [(1, first), (2, second)].map(|(number, over)| {
            Ok(Held::view(
                probe(number, 30.0, 10.0, &log).over(over).element(),
                Point::ORIGIN,
                Size::new(30.0, 10.0),
                Path::root(),
                ViewSizes::exactly(Size::new(30.0, 10.0)),
                false,
            ))
        });
        let placing = Placing::of(
            Size::new(30.0, 10.0),
            Path::root(),
            things,
            Faults::showing(),
        );
        let stood = stand(placing.into(), room(), &renderer);
        assert_eq!(
            stood.pointer_at(5.0, 5.0, &renderer),
            first.max(second),
            "{first:?} and {second:?}"
        );
    }
}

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

fn report(source: u64) -> SourceReport {
    SourceReport {
        source: SourceId(source),
        revision: 1,
        presentation: None,
        level: Level::Preferred,
        size: BOX,
        losses: Vec::new(),
        owner: PreparedId::new(),
    }
}

/// A placing widget of 200 by 100 that holds, at (5, 7) in a box of 80 by
/// 30, a probe that comes out 30 by 10, publishing: for a family of
/// forms, region 10 and report 20; for its form, regions 11 and 12 and
/// report 21.
fn publishing(log: &Log, faults: &Faults) -> Element<'static, ()> {
    let thing = Held::view(
        probe(1, 30.0, 10.0, log).element(),
        Point::new(5.0, 7.0),
        BOX,
        at(),
        ViewSizes {
            least: Size::ZERO,
            most: BOX,
        },
        false,
    )
    .publishing(Published {
        regions: vec![region(11), region(12)],
        reports: vec![report(21)],
    })
    .publishing(Published {
        regions: vec![region(10)],
        reports: vec![report(20)],
    });
    Placing::of(
        Size::new(200.0, 100.0),
        Path::root(),
        [Ok(thing)],
        faults.clone(),
    )
    .into()
}

#[test]
fn what_a_part_publishes_is_told_at_its_plans_box_before_the_part_itself() {
    let renderer = renderer();
    let log = Log::default();
    let mut stood = stand(publishing(&log, &Faults::showing()), room(), &renderer);
    // The plan's box, where the view itself came out smaller.
    let planned = Rectangle::new(Point::new(5.0, 7.0), BOX);
    assert_eq!(
        stood.hears(None, &renderer),
        [
            Heard::Container(Rectangle::with_size(Size::new(200.0, 100.0))),
            // The family's, each region and then each report; then its
            // form's.
            Heard::Region(10, planned),
            Heard::Report(20, planned),
            Heard::Region(11, planned),
            Heard::Region(12, planned),
            Heard::Report(21, planned),
            Heard::Probe(
                1,
                Rectangle::new(Point::new(5.0, 7.0), Size::new(30.0, 10.0))
            ),
        ]
    );
}

#[test]
fn a_refused_rendering_with_a_fault_is_operated_on_nowhere() {
    let renderer = renderer();
    for (faults, shown) in [(Faults::refusing(), false), (Faults::showing(), true)] {
        let log = Log::default();
        let mut stood = stand(publishing(&log, &faults), room(), &renderer);
        taken(&log);
        // Nothing differs: it is operated on whatever the rule.
        assert!(faults.is_empty());
        assert_eq!(stood.hears(None, &renderer).len(), 7);
        assert_eq!(taken(&log).len(), 1);
        // Something differs, found after the layout by anything that
        // shares the list: the rule is asked at each operation.
        faults.found(&at(), Differs::InShape);
        let heard = stood.hears(None, &renderer);
        assert_eq!(heard.len(), if shown { 7 } else { 0 }, "{heard:?}");
        assert_eq!(taken(&log).len(), usize::from(shown));
        // And once the list is empty again, it is operated on again.
        faults.clear();
        assert_eq!(stood.hears(None, &renderer).len(), 7);
    }
}

/// The virtual offset each probe was handed, with each thing it was asked,
/// without repeats.
fn handed(saw: &[Saw]) -> Vec<(&'static str, Vector)> {
    let mut found = Vec::new();
    for saw in saw {
        let one = match saw {
            Saw::Operated { offset, .. } => ("an operation", *offset),
            Saw::Event { offset, .. } => ("an event", *offset),
            Saw::Drawn { offset, .. } => ("a drawing", *offset),
            Saw::Asked { what, offset, .. } => (*what, *offset),
            Saw::Limits(..) => continue,
        };
        if !found.contains(&one) {
            found.push(one);
        }
    }
    found
}

/// A layout says how far a scrollable round it is scrolled (its virtual
/// offset), and a widget that holds others hands that on with everything
/// it asks them. Here the holder is asked everything with a layout that
/// says (5, 9), and each thing held is handed the same: in a placing
/// widget as in a row of the toolkit, and through a placing widget in a
/// placing widget.
#[test]
fn everything_a_thing_is_asked_comes_with_the_offset_of_its_holders_layout() {
    let mut renderer = renderer();
    let said = Vector::new(5.0, 9.0);
    let log = Log::default();
    let probes = [
        probe(1, 30.0, 10.0, &log),
        probe(2, 50.0, 20.0, &log).with_overlay(),
    ];
    let nested = Placing::of(
        Size::new(80.0, 20.0),
        Path::root(),
        [Ok(Held::filling(
            in_a_placing(&probes, &Faults::showing()),
            Point::ORIGIN,
            Size::new(80.0, 20.0),
            Path::root(),
        ))],
        Faults::showing(),
    );
    for (holder, element) in [
        ("a row", in_a_row(&probes)),
        (
            "a placing widget",
            in_a_placing(&probes, &Faults::showing()),
        ),
        ("a placing widget in a placing widget", nested.into()),
    ] {
        let mut stood = stand(element, room(), &renderer);
        stood.offset = said;
        taken(&log);
        stood.hears(None, &renderer);
        stood.given_an_event(&renderer);
        stood.drawn(Rectangle::with_size(Size::new(500.0, 200.0)), &mut renderer);
        stood.pointer_at(10.0, 5.0, &renderer);
        stood.overlays(&renderer);
        stood.destinations(&renderer);
        assert_eq!(
            handed(&taken(&log)),
            [
                ("an operation", said),
                ("an event", said),
                ("a drawing", said),
                ("the pointer", said),
                ("its overlay", said),
                ("its drag destinations", said),
            ],
            "{holder}"
        );
    }
}

/// `content`, 300 high, in a scrollable 100 high, which an operation
/// scrolls down by 37.
fn scrolled(content: Element<'static, ()>, renderer: &Renderer) -> Stood {
    let mut stood = stand(
        scrollable(content).into(),
        layout::Limits::new(Size::ZERO, Size::new(200.0, 100.0)),
        renderer,
    );
    stood.hears(Some((0, 37.0)), renderer);
    stood
}

#[test]
fn inside_a_scrolled_scrollable_a_placing_widget_hands_on_what_a_row_hands_on() {
    let mut renderer = renderer();
    let seen = |holder: Element<'static, ()>, log: &Log, renderer: &mut Renderer| {
        let mut stood = scrolled(holder, renderer);
        taken(log);
        let heard = stood.hears(None, renderer);
        stood.given_an_event(renderer);
        stood.drawn(Rectangle::with_size(Size::new(200.0, 100.0)), renderer);
        let pointer = stood.pointer_at(10.0, 10.0, renderer);
        let overlays = stood.overlays(renderer);
        let destinations = stood.destinations(renderer);
        (heard, taken(log), pointer, overlays, destinations)
    };

    let log = Log::default();
    let probes = [
        probe(1, 30.0, 300.0, &log).over(mouse::Interaction::Grab),
        probe(2, 50.0, 300.0, &log).with_overlay(),
    ];
    let row = seen(in_a_row(&probes), &log, &mut renderer);
    let placing = seen(
        in_a_placing(&probes, &Faults::showing()),
        &log,
        &mut renderer,
    );
    assert_eq!(placing, row);
    // The scrollable is scrolled, and what it hands its content says so:
    // the test would hold nothing were the offset none.
    let scrolled_by = Vector::new(0.0, 37.0);
    assert!(
        placing.0.contains(&Heard::Scrollable(
            Rectangle::with_size(Size::new(80.0, 100.0)),
            scrolled_by
        )),
        "{:?}",
        placing.0
    );
    // The toolkit's scrollable says how far it is scrolled with an
    // operation, an event, a drawing and the drag destinations, and
    // not with the pointer or an overlay, which it moves itself: with an
    // overlay it says, as the offset, how far the overlay was to be
    // moved when the scrollable was asked.
    let everything = [
        ("an operation", scrolled_by),
        ("an event", scrolled_by),
        ("a drawing", scrolled_by),
        ("the pointer", Vector::ZERO),
        ("its overlay", MOVED_BY),
        ("its drag destinations", scrolled_by),
    ];
    assert_eq!(handed(&placing.1), everything);
    // And each thing is asked for its overlay with what the scrollable
    // made of what it was handed: the part of its box the viewport
    // shows, and how far the overlay is to be moved less how far the
    // scrollable is scrolled. A placing widget hands both on as they
    // are, so a menu opened in a scrolled page stands at its button.
    let shows = Rectangle::new(Point::new(3.0, 4.0), Size::new(77.0, 96.0));
    let overlays_asked = |saw: &[Saw]| -> Vec<(u64, With)> {
        saw.iter()
            .filter_map(|saw| match saw {
                Saw::Asked {
                    probe,
                    with: with @ With::Overlay(..),
                    ..
                } => Some((*probe, *with)),
                _ => None,
            })
            .collect()
    };
    let moved = With::Overlay(shows, MOVED_BY - scrolled_by);
    assert_eq!(overlays_asked(&placing.1), [(1, moved), (2, moved)]);

    // A placing widget inside a placing widget hands the same on.
    let log = Log::default();
    let inner = in_a_placing(&[probe(1, 30.0, 300.0, &log)], &Faults::showing());
    let outer = Placing::of(
        Size::new(30.0, 300.0),
        Path::root(),
        [Ok(Held::filling(
            inner,
            Point::ORIGIN,
            Size::new(30.0, 300.0),
            Path::root(),
        ))],
        Faults::showing(),
    );
    let nested = seen(outer.into(), &log, &mut renderer);
    assert_eq!(handed(&nested.1), everything);
    // The scrollable is as wide as the one probe here.
    let shows = Rectangle::new(Point::new(3.0, 4.0), Size::new(27.0, 96.0));
    assert_eq!(
        overlays_asked(&nested.1),
        [(1, With::Overlay(shows, MOVED_BY - scrolled_by))]
    );
}

#[test]
fn a_region_has_the_scrolling_taken_off_its_box_and_a_report_has_not() {
    let renderer = renderer();
    let log = Log::default();
    // The publishing widget, made 300 high so that it scrolls.
    let content = Placing::of(
        Size::new(200.0, 300.0),
        Path::root(),
        [Ok(Held::filling(
            publishing(&log, &Faults::showing()),
            Point::new(0.0, 50.0),
            Size::new(200.0, 100.0),
            Path::root(),
        ))],
        Faults::showing(),
    );
    let mut stood = scrolled(content.into(), &renderer);
    let heard = stood.hears(None, &renderer);
    // The box in the content, which is where the layout has it: the
    // scrollable says how far it is scrolled, and does not move it.
    let planned = Rectangle::new(Point::new(5.0, 57.0), BOX);
    let moved = Rectangle::new(Point::new(5.0, 20.0), BOX);
    let published: Vec<Heard> = heard
        .into_iter()
        .filter(|heard| matches!(heard, Heard::Region(..) | Heard::Report(..)))
        .collect();
    assert_eq!(
        published,
        [
            Heard::Region(10, moved),
            Heard::Report(20, planned),
            Heard::Region(11, moved),
            Heard::Region(12, moved),
            Heard::Report(21, planned),
        ]
    );
}

#[test]
fn a_named_thing_is_matched_by_its_name_among_the_things_held_as_in_a_row() {
    let renderer = renderer();
    type Holds = fn(&[Probe]) -> Element<'static, ()>;
    let holders: [(&str, Holds); 2] = [
        ("a row", in_a_row),
        ("a placing widget", |probes| {
            in_a_placing(probes, &Faults::showing())
        }),
    ];
    for (holder, holds) in holders {
        let log = Log::default();
        let wide = |number: u64| probe(number, 30.0, 10.0, &log);
        let stood = stand(holds(&[wide(1).named("kept"), wide(2)]), room(), &renderer);
        assert_eq!(stood.born(), [1, 2], "{holder}");
        // The named one moves to the end: its state goes with it, and
        // the place it left starts anew.
        let stood = stood.replaced_by(
            holds(&[wide(3), wide(4), wide(5).named("kept")]),
            room(),
            &renderer,
        );
        assert_eq!(stood.born(), [3, 2, 1], "{holder}");
        // The others are matched by their place.
        let stood = stood.replaced_by(
            holds(&[wide(6).named("kept"), wide(7), wide(8)]),
            room(),
            &renderer,
        );
        assert_eq!(stood.born(), [1, 2, 8], "{holder}");
    }
}

// Two things held under one name, which an application's leaves can be:
// the toolkit keeps the states of that name in their order and gives them
// to the things of that name in theirs, and a placing widget does as a
// row does. A thing of that name for which no state is left starts anew.
#[test]
fn two_things_of_one_name_are_matched_in_their_order_among_those_of_that_name() {
    let renderer = renderer();
    type Holds = fn(&[Probe]) -> Element<'static, ()>;
    let holders: [(&str, Holds); 2] = [
        ("a row", in_a_row),
        ("a placing widget", |probes| {
            in_a_placing(probes, &Faults::showing())
        }),
    ];
    for (holder, holds) in holders {
        let log = Log::default();
        let wide = |number: u64| probe(number, 30.0, 10.0, &log);
        let twin = |number: u64| wide(number).named("twin");
        let stood = stand(holds(&[twin(1), twin(2), wide(3)]), room(), &renderer);
        assert_eq!(stood.born(), [1, 2, 3], "{holder}");
        // Both move one place on: each keeps its state, the first of the
        // name the first state and the second the second.
        let stood = stood.replaced_by(holds(&[wide(4), twin(5), twin(6)]), room(), &renderer);
        assert_eq!(stood.born(), [4, 1, 2], "{holder}");
        // One of the two is left: it has the first state. The thing
        // without a name is matched by its place, as before.
        let stood = stood.replaced_by(holds(&[wide(7), twin(8)]), room(), &renderer);
        assert_eq!(stood.born(), [4, 1], "{holder}");
        // Three of the name where one state is kept: the first has it.
        let stood = stood.replaced_by(holds(&[twin(9), twin(10), twin(11)]), room(), &renderer);
        assert_eq!(stood.born(), [1, 10, 11], "{holder}");
    }
}

#[test]
fn a_placing_widget_never_takes_the_state_of_a_row_or_gives_its_own_to_one() {
    let renderer = renderer();
    let log = Log::default();
    let two = |from: u64| {
        [
            probe(from, 30.0, 10.0, &log),
            probe(from + 1, 30.0, 10.0, &log),
        ]
    };
    let placing = |from: u64| in_a_placing(&two(from), &Faults::showing());
    let stood = stand(in_a_row(&two(1)), room(), &renderer);
    assert_eq!(stood.born(), [1, 2]);
    // A row's place, taken by a placing widget: nothing of the row's is
    // kept.
    let stood = stood.replaced_by(placing(3), room(), &renderer);
    assert_eq!(stood.born(), [3, 4]);
    // A placing widget's place, taken by a placing widget: each thing
    // keeps its state by its place.
    let stood = stood.replaced_by(placing(5), room(), &renderer);
    assert_eq!(stood.born(), [3, 4]);
    // And taken by a row: nothing of the placing widget's is kept.
    let stood = stood.replaced_by(in_a_row(&two(7)), room(), &renderer);
    assert_eq!(stood.born(), [7, 8]);
    let row = in_a_row(&two(1));
    assert!(row.as_widget().tag() != placing(1).as_widget().tag());
}

/// How far each scrollable is scrolled down, in the order an operation
/// hears them.
fn scrolled_down(stood: &mut Stood, renderer: &Renderer) -> Vec<f32> {
    stood
        .hears(None, renderer)
        .into_iter()
        .filter_map(|heard| match heard {
            Heard::Scrollable(_, translation) => Some(translation.y),
            _ => None,
        })
        .collect()
}

/// Why a view's root is not a placing widget round its scrollable (the
/// design's F1). A view that does not fit its room at its last stage is
/// scrolled as a whole: its root holds a scrollable round the stage. The
/// stage may itself be a scroller with no name, which keeps its reading
/// position by its place. Were the root one placing widget in both
/// shapes, the scrollable of the whole and the stage's own would be the
/// first thing held by a widget of one tag, and the toolkit would give
/// the one the other's position when the room crosses the stage's least
/// size. With the root's scrollable held by the root itself, the two
/// shapes differ by their tag at the root, and nothing is handed over.
#[test]
fn a_scrollable_held_by_a_placing_widget_gives_its_position_to_a_scrollable_in_its_place() {
    let renderer = renderer();
    let log = Log::default();
    let limits = layout::Limits::new(Size::ZERO, Size::new(100.0, 50.0));
    let fills = |content: Element<'static, ()>, size: Size| -> Element<'static, ()> {
        Placing::of(
            size,
            Path::root(),
            [Ok(Held::filling(
                content,
                Point::ORIGIN,
                size,
                Path::root(),
            ))],
            Faults::showing(),
        )
        .into()
    };
    // The stage: a scroller 100 by 200, round something 900 high.
    let stage = |number: u64| -> Element<'static, ()> {
        let content = in_a_placing(&[probe(number, 100.0, 900.0, &log)], &Faults::showing());
        fills(
            scrollable(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            Size::new(100.0, 200.0),
        )
    };
    // The whole view scrolled in a room 50 high.
    let scrolling = |number: u64| -> Element<'static, ()> {
        scrollable(stage(number))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    // A scrollable is heard after what it scrolls, so the stage's own
    // is the first heard and the whole view's the second. The stage's is
    // scrolled to 37 and the whole view to 11.
    let scroll_both = |stood: &mut Stood| {
        stood.hears(Some((0, 37.0)), &renderer);
        stood.hears(Some((1, 11.0)), &renderer);
        assert_eq!(scrolled_down(stood, &renderer), [37.0, 11.0]);
    };

    // As first designed: the root is a placing widget in both shapes.
    let small = Size::new(100.0, 50.0);
    let mut stood = stand(fills(scrolling(1), small), limits, &renderer);
    scroll_both(&mut stood);
    let mut stood = stood.replaced_by(stage(2), room(), &renderer);
    // The stage's own scroller has the position of the whole view.
    assert_eq!(scrolled_down(&mut stood, &renderer), [11.0]);

    // As a view's root is built (`layout_root`): the root holds the
    // scrollable itself, so the two shapes have another tag at the root,
    // and the stage's scroller starts at its top.
    let mut stood = stand(scrolling(3), limits, &renderer);
    scroll_both(&mut stood);
    let mut stood = stood.replaced_by(stage(4), room(), &renderer);
    assert_eq!(scrolled_down(&mut stood, &renderer), [0.0]);
}

/// A leaf whose view is a probe 40 by 20.
fn leaf(number: u64, log: &Log) -> Child<'static, ()> {
    let probe = probe(number, 40.0, 20.0, log);
    child(move |_| probe.element())
}

/// `part` planned in a room `width` wide and rendered.
fn rendered(part: &Child<'static, ()>, width: f32) -> Element<'static, ()> {
    let plan = part
        .query_at(Level::Preferred, &renderer(), Size::new(width, 400.0))
        .expect("the part fits its room");
    part.render_in(
        Level::Preferred,
        &plan,
        Point::ORIGIN,
        plan.size,
        &Faults::showing(),
        None,
    )
}

#[test]
fn a_part_of_a_wrap_keeps_its_state_when_the_line_breaks_before_it() {
    let renderer = renderer();
    let log = Log::default();
    let wrap = |from: u64| {
        wrap_child(
            (from..from + 3).map(|number| leaf(number, &log)).collect(),
            4.0,
        )
    };
    let limits = |width: f32| layout::Limits::new(Size::ZERO, Size::new(width, 400.0));
    let lines = |stood: &Stood| {
        // How many of the probes stand on the first line.
        fn tops(node: &layout::Node, from: f32, found: &mut Vec<f32>) {
            if node.children().is_empty() && node.size() == Size::new(40.0, 20.0) {
                found.push(from + node.bounds().y);
            }
            for child in node.children() {
                tops(child, from + node.bounds().y, found);
            }
        }
        let mut found = Vec::new();
        tops(&stood.node, 0.0, &mut found);
        found.iter().filter(|top| **top == 0.0).count()
    };
    // One line of three, then two lines of two and one, then one line
    // again. A wrap's lines are not widgets: the third part is the third
    // thing held whatever line it stands on, and keeps its state. (Were
    // each line a widget, as in a column of the toolkit's rows, the part
    // that moves to another line would start anew each time it moves.)
    let stood = stand(rendered(&wrap(1), 200.0), limits(200.0), &renderer);
    assert_eq!((stood.born(), lines(&stood)), (vec![1, 2, 3], 3));
    let stood = stood.replaced_by(rendered(&wrap(11), 100.0), limits(100.0), &renderer);
    assert_eq!((stood.born(), lines(&stood)), (vec![1, 2, 3], 2));
    let stood = stood.replaced_by(rendered(&wrap(21), 200.0), limits(200.0), &renderer);
    assert_eq!((stood.born(), lines(&stood)), (vec![1, 2, 3], 3));
}

#[test]
fn a_leaf_and_a_composition_at_one_place_do_not_share_their_state() {
    let renderer = renderer();
    let log = Log::default();
    // Two stages of one view: a leaf above a leaf, and a row of one leaf
    // above a leaf.
    let leaves = |from: u64| column_child(vec![leaf(from, &log), leaf(from + 1, &log)], 4.0);
    let with_a_row = |from: u64| {
        column_child(
            vec![row_child(vec![leaf(from, &log)], 4.0), leaf(from + 1, &log)],
            4.0,
        )
    };
    let stood = stand(rendered(&leaves(1), 200.0), room(), &renderer);
    assert_eq!(stood.born(), [1, 2]);
    // The first place is taken by a row: the leaf in it starts anew, and
    // the second place keeps its state.
    let stood = stood.replaced_by(rendered(&with_a_row(11), 200.0), room(), &renderer);
    assert_eq!(stood.born(), [11, 2]);
    // And back.
    let stood = stood.replaced_by(rendered(&leaves(21), 200.0), room(), &renderer);
    assert_eq!(stood.born(), [21, 2]);
}

#[cfg(feature = "a11y")]
#[test]
fn accessibility_reaches_every_thing_a_placing_widget_holds_as_in_a_row() {
    let renderer = renderer();
    let buttons = || -> Vec<Element<'static, ()>> {
        ["one", "two", "three"]
            .into_iter()
            .map(|label| widget::button::text(label).on_press(()).into())
            .collect()
    };
    let nodes = |holder: Element<'static, ()>| {
        let stood = stand(holder, room(), &renderer);
        let nodes = stood.element.as_widget().a11y_nodes(
            Layout::new(&stood.node),
            &stood.tree,
            mouse::Cursor::Unavailable,
        );
        (nodes.root().len(), nodes.children().len())
    };
    let row = nodes(Row::from_vec(buttons()).into());
    let things: Vec<_> = buttons()
        .into_iter()
        .zip(0u8..)
        .map(|(button, index)| {
            Ok(Held::native(
                button,
                Point::new(100.0 * f32::from(index), 0.0),
                Size::new(100.0, 40.0),
                Path::root().below(usize::from(index)),
            ))
        })
        .collect();
    let placing = Placing::of(
        Size::new(300.0, 40.0),
        Path::root(),
        things,
        Faults::showing(),
    );
    assert_eq!(nodes(placing.into()), row);
    assert_eq!(row.0, 3);
}
