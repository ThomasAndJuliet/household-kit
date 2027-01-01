// SPDX-License-Identifier: GPL-3.0-only

//! Parts: kinds, names, the sharing words, stage lists and scrollers
//! (`view_part.rs`). Every box here is read by name from what a view
//! showed (`View::shown`, `Shown::boxes`), as the test against the
//! specification will read them.

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::{Length, Rectangle, Size};
use cosmic::widget;

/// A block of a fixed size: a component whose width and height are known.
#[derive(Clone, Value)]
pub(crate) struct Block {
    width: LogicalPixels,
    height: LogicalPixels,
}

pub(crate) fn block(width: f32, height: f32) -> Block {
    Block {
        width: width.into(),
        height: height.into(),
    }
}

impl<'a, M: 'a> Leaf<'a, M> for Block {
    fn view(&self, _: Level) -> Element<'a, M> {
        widget::Space::new()
            .width(self.width.get())
            .height(self.height.get())
            .into()
    }
}

/// A block with two forms: 120 wide, and 40 wide from `Strong`.
#[derive(Clone, Value)]
struct Compacts;

impl<'a, M: 'a> Leaf<'a, M> for Compacts {
    fn view(&self, form: Level) -> Element<'a, M> {
        let width = if form >= Level::Strong { 40 } else { 120 };
        widget::Space::new().width(width).height(20).into()
    }
    fn forms(&self) -> &'static [Level] {
        &[Level::Preferred, Level::Strong]
    }
}

const LONG: &str = "Show the reading column beside the conversation";

/// The box of every node of a layout, from the top left of the whole.
pub(super) fn drawn_boxes(
    node: &cosmic::iced::advanced::layout::Node,
    from: cosmic::iced::Vector,
    found: &mut Vec<Rectangle>,
) {
    let bounds = node.bounds() + from;
    found.push(bounds);
    for child in node.children() {
        drawn_boxes(child, cosmic::iced::Vector::new(bounds.x, bounds.y), found);
    }
}

/// What a window lays out of `view` in `room`: the box of everything that
/// was laid out, the view's own first, from the view's top left corner.
pub(super) fn drawn_in<'a, M: 'a>(
    view: View<'a, M>,
    renderer: &Renderer,
    room: Size,
) -> Vec<Rectangle> {
    let mut element: Element<'a, M> = view.into();
    let mut tree = cosmic::iced::advanced::widget::Tree::new(element.as_widget());
    let node = element.as_widget_mut().layout(
        &mut tree,
        renderer,
        &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, room),
    );
    let mut found = Vec::new();
    drawn_boxes(&node, cosmic::iced::Vector::ZERO, &mut found);
    found
}

/// Every named part's path and box when `part` is laid out alone in
/// `room`, at `level`; nothing where it does not fit.
///
/// The part is the one stage of a view, and the boxes are read from what
/// that view showed (`View::shown`, `Shown::boxes`). Two things are
/// checked on the way, so that a test that reads boxes is also a test
/// that the views take the boxes they were planned. A stage whose plan
/// fits comes out as planned when it is laid out, inside a scroller too:
/// nothing in it is another size than its plan says (`Shown::faults`).
/// And each named box is where a window lays something out, to the last
/// bit.
///
/// The stage that was shown is also held to its plan as the layout's own
/// tests hold a rendering (`layout::renderings_tests`): its scrollers
/// are told as the plan says, before and after they are scrolled, and
/// every part's box is the box of something that was laid out; a leaf
/// answers the pointer as its own view does laid out by itself; and the
/// wheel moves the scroller the plan has under it. A part of the view
/// layer publishes no region of those tests, so what it publishes is not
/// read there.
pub(super) fn part_boxes<'a, M: 'a>(
    part: &Part<'a, M>,
    level: Level,
    renderer: &Renderer,
    room: Size,
) -> Vec<(String, Rectangle)> {
    part_boxes_with_bars(part, level, renderer, room, &[])
}

/// As [`part_boxes`], where what draws the scrollers of these names is so much wider than
/// they are planned: the room beside each, where its bar stands
fn part_boxes_with_bars<'a, M: 'a>(
    part: &Part<'a, M>,
    level: Level,
    renderer: &Renderer,
    room: Size,
    beside: &[(&str, f32)],
) -> Vec<(String, Rectangle)> {
    let view = || stages(Vec::<Part<'a, M>>::new(), part.clone().at(level));
    let shown = view().shown(renderer, room);
    assert_eq!(shown.faults(), [], "planned and shown disagree in {room:?}");
    let mut compared = crate::layout::renderings_tests::Tally::default();
    crate::layout::renderings_tests::compare_shown(
        &format!("a part in {room:?}"),
        &shown,
        3,
        &mut compared,
    );
    assert_eq!(compared.outside, Vec::<String>::new());
    // Nothing is left out of the comparison for a fault: no part's box,
    // no point of the nine of a grid and the middle of each leaf, and no
    // turn of the wheel.
    assert_eq!(
        (compared.planned, compared.in_order),
        ([0; 4], 0),
        "in {room:?}"
    );
    let points: usize = compared.pointed.iter().sum();
    assert!(points >= 9 * compared.renderings, "in {room:?}");
    assert_eq!(
        (compared.boxes[3], compared.pointed[5], compared.wheel[3]),
        (0, 0, 0),
        "in {room:?}"
    );
    if shown.scrolled() || shown.stage().is_none() {
        return Vec::new();
    }
    let boxes = shown.boxes();
    let drawn = drawn_in(view(), renderer, room);
    // Each named box is where something is laid out, to the last bit: it
    // is the box of a node. For a component alone, whose view may come
    // out smaller than the box its plan gives it, the node of that view
    // stands at the box's corner and is no larger than the box. A
    // container, a frame, a scroller or an own root is its plan's size
    // whatever it holds, so a smaller node at its corner (its first
    // part's, say) does not stand for it. What draws a scroller reaches
    // over the room beside it too, which is what `beside` says and no other.
    for part in shown.parts() {
        let (name, planned) = (&part.path, part.bounds);
        let component = matches!(part.words.made, Made::Component);
        let beside = beside.iter().find(|(its, _)| its == name);
        let beside = beside.map_or(0.0, |(_, beside)| *beside);
        assert!(
            drawn.iter().any(|drawn| {
                drawn.position() == planned.position()
                    && if component {
                        drawn.width <= planned.width && drawn.height <= planned.height
                    } else {
                        let planned = Size::new(planned.width + beside, planned.height);
                        drawn.size() == planned
                    }
            }),
            "{name} is planned at {planned:?} and nothing is drawn there"
        );
    }
    boxes
}

/// The named boxes of `part`, alone in a room `width` by `height`.
pub(crate) fn boxes_in<M: 'static>(
    part: &Part<'static, M>,
    width: f32,
    height: f32,
) -> Vec<(String, Rectangle)> {
    part_boxes(
        part,
        Level::Preferred,
        &renderer(),
        Size::new(width, height),
    )
}

/// As [`boxes_in`], where the scroller of this name has so much room `beside` it for its
/// bar
fn boxes_with_a_bar(
    part: &Part<'static, ()>,
    (width, height): (f32, f32),
    beside: (&str, f32),
) -> Vec<(String, Rectangle)> {
    let room = Size::new(width, height);
    part_boxes_with_bars(part, Level::Preferred, &renderer(), room, &[beside])
}

fn boxes(part: &Part<'static, ()>, width: f32) -> Vec<(String, Rectangle)> {
    boxes_in(part, width, 2000.0)
}

/// What assistive technology is told of `part`, alone in a room.
#[cfg(feature = "a11y")]
pub(crate) fn told<M: Clone + 'static>(
    part: &Part<'static, M>,
    room: Size,
) -> Vec<iced_accessibility::accesskit::Node> {
    use cosmic::iced::advanced::{Layout, layout, mouse, widget::Tree};
    let mut view: Element<'static, M> = stages(Vec::<Part<'static, M>>::new(), part.clone()).into();
    let mut tree = Tree::new(&view);
    tree.diff(&mut view);
    let limits = layout::Limits::new(Size::ZERO, room);
    let _window = crate::window::Context::default().enter();
    let node = view.as_widget_mut().layout(&mut tree, &renderer(), &limits);
    let told = (view.as_widget()).a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
    (told.root().iter().chain(told.children()))
        .map(|node| node.node().clone())
        .collect()
}

/// What is wrong in `part`, alone in a view: the name of each part that a
/// mistake is about, with the mistake.
pub(crate) fn mistakes_in<M: Clone + 'static>(part: Part<'static, M>) -> Vec<(String, Mistake)> {
    let view = stages(Vec::<Part<'static, M>>::new(), part);
    let _window = crate::window::Context::default().enter();
    let found = view.problems(&renderer(), Size::new(900.0, 600.0));
    found
        .into_iter()
        .map(|problem| (problem.part, problem.mistake))
        .collect()
}

/// How far the picture of an icon button is within its square, of side `square`:
/// its box reaches so far past what is seen of it ([`Leaf::seen_within`])
pub(crate) fn round_the_picture(square: f32) -> f32 {
    use crate::button::{ButtonLook, action_icon};
    (square - f32::from(action_icon(ButtonLook::Icon))) / 2.0
}

/// The box called `name`.
pub(crate) fn named(boxes: &[(String, Rectangle)], name: &str) -> Rectangle {
    let found: Vec<_> = boxes.iter().filter(|(path, _)| path == name).collect();
    assert_eq!(found.len(), 1, "{name} in {boxes:?}");
    found[0].1
}

// A container's space is its kind's: the kind's
// inset round its parts and the kind's gap between them, as the frame of
// that kind is drawn. A frame is the container of one part.
#[test]
fn a_container_takes_its_space_from_its_kind() {
    let pair = || [block(50.0, 20.0).named("a"), block(30.0, 10.0).named("b")];
    for kind in [
        Kind::GroupRelated,
        Kind::GroupSeparate,
        Kind::Toolbar,
        Kind::Panel,
        Kind::Card,
        Kind::Sample,
        Kind::Page,
    ] {
        let (inset, gap) = (kind.inset(), kind.gap());
        let (across, down) = (inset.left + inset.right, inset.top + inset.bottom);
        // A row: the first part at the inset, the second a gap on,
        // each centred on the line, and the row as big as both with
        // the inset round them.
        let found = boxes(&row(kind, pair()).named("holder"), 400.0);
        let (first, second) = (named(&found, "holder/a"), named(&found, "holder/b"));
        assert_eq!((first.x, first.y), (inset.left, inset.top), "{kind:?}");
        assert_eq!(second.x, inset.left + 50.0 + gap, "{kind:?}");
        let holder = named(&found, "holder");
        assert_eq!(
            (holder.width, holder.height),
            (50.0 + gap + 30.0 + across, 20.0 + down),
            "{kind:?}"
        );
        // A column.
        let found = boxes(&column(kind, pair()).named("holder"), 400.0);
        let second = named(&found, "holder/b");
        assert_eq!(
            (second.x, second.y),
            (inset.left, inset.top + 20.0 + gap),
            "{kind:?}"
        );
        let holder = named(&found, "holder");
        assert_eq!(
            (holder.width, holder.height),
            (50.0 + across, 20.0 + gap + 10.0 + down),
            "{kind:?}"
        );
        // A wrap is a row until the room ends: 50 + gap + 30 does not
        // fit in 60 with the inset.
        let found = boxes(&wrap(kind, pair()).named("holder"), 400.0);
        assert_eq!(
            named(&found, "holder/b").x,
            inset.left + 50.0 + gap,
            "{kind:?}"
        );
        let found = boxes(&wrap(kind, pair()).named("holder"), 60.0 + across);
        let below = named(&found, "holder/b");
        assert_eq!(
            (below.x, below.y),
            (inset.left, inset.top + 20.0 + gap),
            "{kind:?}"
        );
        // A frame: the inset round one part.
        let framed = frame(kind, block(50.0, 20.0).named("in")).named("frame");
        let found = boxes(&framed, 400.0);
        let inner = named(&found, "frame/in");
        assert_eq!((inner.x, inner.y), (inset.left, inset.top), "{kind:?}");
        let outer = named(&found, "frame");
        assert_eq!(
            (outer.width, outer.height),
            (50.0 + across, 20.0 + down),
            "{kind:?}"
        );
    }
    // A row's label in a list of rows in a card starts 16 + 12 + 12 from
    // the card's edge, as the Settings page is drawn.
    let card: Part<'static, ()> = frame(
        Kind::Card,
        column(
            Kind::Sample,
            [row(Kind::Sample, [block(50.0, 20.0).named("label")])],
        ),
    )
    .named("card");
    assert_eq!(named(&boxes(&card, 400.0), "card/label").x, 40.0);
}

// A container of a kind that says a least height is that high where its
// parts need less, with the parts in the middle of it, and as high as its
// parts need where that is more: a setting's row, in a card and in a
// panel, at every interface size. Its width is as any container's.
#[test]
fn a_container_of_a_kind_with_a_least_height_is_at_least_that_high() {
    use crate::text_style::tests::WithInterfaceSize;
    use crate::view::InterfaceSize;
    let pair = || [block(50.0, 20.0).named("a"), block(30.0, 26.0).named("b")];
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for kind in [Kind::SettingRow, Kind::PanelSettingRow] {
            let (inset, gap) = (kind.inset(), kind.gap());
            let (across, down) = (inset.left + inset.right, inset.top + inset.bottom);
            let Some(least) = kind.least_height() else {
                panic!("{kind:?} says a least height");
            };
            assert_eq!(least, crate::spacing::control_height() + down);
            // A row lower than a control: the least height, each part
            // centred on it.
            let found = boxes(&row(kind, pair()).named("holder"), 400.0);
            let holder = named(&found, "holder");
            assert_eq!(
                (holder.width, holder.height),
                (50.0 + gap + 30.0 + across, least),
                "{kind:?} {size:?}"
            );
            let (first, second) = (named(&found, "holder/a"), named(&found, "holder/b"));
            assert_eq!(
                (first.x, first.y),
                (inset.left, (least - 20.0) / 2.0),
                "{kind:?} {size:?}"
            );
            assert_eq!(
                (second.x, second.y),
                (inset.left + 50.0 + gap, (least - 26.0) / 2.0),
                "{kind:?} {size:?}"
            );
            // A column higher than a control: as high as its parts, its
            // gap and its inset, the first part at the inset.
            let found = boxes(&column(kind, pair()).named("holder"), 400.0);
            let holder = named(&found, "holder");
            assert_eq!(
                (holder.width, holder.height),
                (50.0 + across, 20.0 + gap + 26.0 + down),
                "{kind:?} {size:?}"
            );
            let first = named(&found, "holder/a");
            assert_eq!((first.x, first.y), (inset.left, inset.top));
            // A frame round one part lower than a control.
            let framed = frame(kind, block(50.0, 20.0).named("in")).named("frame");
            let found = boxes(&framed, 400.0);
            let outer = named(&found, "frame");
            assert_eq!(
                (outer.width, outer.height),
                (50.0 + across, least),
                "{kind:?} {size:?}"
            );
            let inner = named(&found, "frame/in");
            assert_eq!((inner.x, inner.y), (inset.left, (least - 20.0) / 2.0));
        }
    }
    // What grows in such a row takes the width the row is given, and a
    // row in a column is as wide as the column.
    let wide: Part<'static, ()> = column(
        Kind::GroupRelated,
        [
            block(300.0, 10.0).named("above"),
            row(
                Kind::SettingRow,
                [
                    block(50.0, 20.0).named("a").grows(),
                    block(30.0, 26.0).named("b"),
                ],
            )
            .named("row"),
        ],
    );
    let found = boxes(&wide, 400.0);
    assert_eq!(named(&found, "row").width, 400.0);
    assert_eq!(named(&found, "row/b").x, 400.0 - 24.0 - 30.0);
    // Across, a container of such a kind is as any other: the parts of a
    // setting's row are where a list row's are, further in by what the
    // inset is more, whether they grow, are centred, wrap or are squeezed.
    // (The parts are higher than a control here, so the least height is
    // not what makes the rows differ.)
    type Build = fn(Kind) -> Part<'static, ()>;
    fn tall() -> [Part<'static, ()>; 2] {
        [block(50.0, 40.0).named("a"), block(30.0, 44.0).named("b")]
    }
    let builds: [(&str, Build); 10] = [
        ("row", |kind| row(kind, tall())),
        ("column", |kind| column(kind, tall())),
        ("wrap", |kind| wrap(kind, tall())),
        ("row, grows", |kind| {
            row(
                kind,
                [
                    block(50.0, 40.0).named("a").grows(),
                    block(30.0, 44.0).named("b"),
                ],
            )
        }),
        ("row, centred", |kind| {
            row(
                kind,
                [
                    block(50.0, 40.0).named("a").centred(),
                    block(30.0, 44.0).named("b"),
                ],
            )
        }),
        ("column, centred", |kind| {
            column(
                kind,
                [
                    block(50.0, 40.0).named("a").centred(),
                    block(30.0, 44.0).named("b"),
                ],
            )
        }),
        ("frame", |kind| frame(kind, block(50.0, 40.0).named("a"))),
        ("frame, centred", |kind| {
            frame(kind, block(50.0, 40.0).named("a").centred())
        }),
        ("frame, grows", |kind| {
            frame(kind, block(50.0, 40.0).named("a").grows())
        }),
        // The part centred is not the frame's own, but one inside it.
        ("frame, centred inside", |kind| {
            frame(
                kind,
                column(Kind::GroupRelated, [block(50.0, 40.0).named("a").centred()]),
            )
        }),
    ];
    for (what, build) in builds {
        for inside in [400.0, 70.0] {
            let across = |kind: Kind| {
                let inset = kind.inset();
                let found = boxes(
                    &build(kind).named("holder"),
                    inside + inset.left + inset.right,
                );
                found
                    .into_iter()
                    .map(|(path, at)| {
                        if path == "holder" {
                            (path, 0.0, at.width - inset.left - inset.right)
                        } else {
                            (path, at.x - inset.left, at.width)
                        }
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                across(Kind::SettingRow),
                across(Kind::Sample),
                "{what} in {inside}"
            );
        }
    }
    // No other kind says a least height: a list row is as high as its
    // parts and its inset.
    let found = boxes(&row(Kind::Sample, pair()).named("holder"), 400.0);
    let down = Kind::Sample.inset().top + Kind::Sample.inset().bottom;
    assert_eq!(named(&found, "holder").height, 26.0 + down);
}

// Names nest as paths. A part with no name adds nothing; a name may be a
// path; a name may be made at run time.
#[test]
fn names_nest_as_paths() {
    let part: Part<'static, ()> = column(
        Kind::GroupRelated,
        [
            row(
                Kind::GroupRelated,
                [
                    block(10.0, 10.0).named("label"),
                    // In a column with no name.
                    column(Kind::GroupRelated, [block(10.0, 10.0).named("control")]),
                ],
            )
            .named("setting-row"),
            block(10.0, 10.0).named("setting-row/note"),
            block(10.0, 10.0).named(format!("column-{}", 1)),
            block(10.0, 10.0).into(),
        ],
    )
    .named("settings");
    let found = boxes(&part, 400.0);
    let paths: Vec<_> = found.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "settings",
            "settings/setting-row",
            "settings/setting-row/label",
            "settings/setting-row/control",
            "settings/setting-row/note",
            "settings/column-1",
        ]
    );
    // A later name replaces an earlier one.
    let renamed: Part<'static, ()> = block(10.0, 10.0).named("first").named("second");
    assert_eq!(boxes(&renamed, 400.0)[0].0, "second");
}

// The view's word overrides the component's own answer about its width.
#[test]
fn the_views_word_overrides_the_components() {
    let gap = Kind::GroupRelated.gap();
    let beside = |label: Part<'static, ()>| {
        row(
            Kind::GroupRelated,
            [label.named("label"), block(100.0, 10.0).fixed()],
        )
    };
    let width_in = |label: Part<'static, ()>, room: f32| {
        let found = boxes(&beside(label), room);
        (!found.is_empty()).then(|| named(&found, "label").width)
    };
    let whole = width_in(Label::new(LONG).fixed(), 2000.0).expect("fits");
    assert!(whole > 200.0);

    // A label shrinks to the label floor and grows, unless the view says.
    assert_eq!(
        width_in(Label::new(LONG).into(), 160.0 + gap + 100.0),
        Some(160.0)
    );
    assert_eq!(
        width_in(Label::new(LONG).into(), 900.0),
        Some(900.0 - gap - 100.0)
    );
    // Fixed: its own width wherever it fits, and it fits nowhere narrower.
    assert_eq!(width_in(Label::new(LONG).fixed(), 900.0), Some(whole));
    assert_eq!(
        width_in(Label::new(LONG).fixed(), whole + gap + 100.0 - 1.0),
        None
    );
    // `.fixed()` takes growing away; `.grows()` gives it back and does not
    // let the part be squeezed.
    assert_eq!(
        width_in(Label::new(LONG).fixed().grows(), 900.0),
        Some(900.0 - gap - 100.0)
    );
    assert_eq!(
        width_in(Label::new(LONG).fixed().grows(), whole + gap + 100.0 - 1.0),
        None
    );
    // Another floor: ten characters.
    let ten = Extent::characters(10).pixels();
    assert_eq!(
        width_in(
            Label::new(LONG).shrinks_to(Extent::characters(10)),
            ten + gap + 100.0
        ),
        Some(ten)
    );
    assert_eq!(
        width_in(
            Label::new(LONG).shrinks_to(Extent::characters(10)),
            ten + gap + 100.0 - 1.0
        ),
        None
    );
    // The label grew before `.shrinks_to`, so it still does; the two words
    // in either order are the same.
    assert_eq!(
        width_in(Label::new(LONG).shrinks_to(Extent::characters(10)), 900.0),
        Some(900.0 - gap - 100.0)
    );
    let one_way = Label::new(LONG).fixed().shrinks_to(measure::LABEL).grows();
    let other_way = Label::new(LONG).fixed().grows().shrinks_to(measure::LABEL);
    for room in [268.0 + gap - 8.0, 500.0, 900.0] {
        assert_eq!(
            width_in(one_way.clone(), room),
            width_in(other_way.clone(), room)
        );
    }
    // `.fixed().shrinks_to(..)` does not grow.
    assert_eq!(
        width_in(Label::new(LONG).fixed().shrinks_to(measure::LABEL), 900.0),
        Some(whole)
    );
    // A floor is never more than what the part prefers.
    let short = width_in(Label::new("To").fixed(), 900.0).expect("fits");
    assert!(short < 160.0);
    assert_eq!(
        width_in(
            Label::new("To").fixed().shrinks_to(measure::LABEL),
            short + gap + 100.0
        ),
        Some(short)
    );
}

// A cap: the part prefers no more than the measure, and growing gives it
// no more; what it leaves goes to the other parts that grow.
#[test]
fn a_part_is_no_wider_than_its_cap() {
    let gap = Kind::GroupRelated.gap();
    let cap = measure::LABEL.pixels();
    let widths = |parts: [Part<'static, ()>; 2], room: f32| {
        let [a, b] = parts;
        let found = boxes(&row(Kind::GroupRelated, [a.named("a"), b.named("b")]), room);
        (named(&found, "a").width, named(&found, "b").width)
    };
    let room = 500.0 + gap;
    // Without a cap the surplus of 400 is halved.
    assert_eq!(
        widths([block(50.0, 10.0).grows(), block(50.0, 10.0).grows()], room),
        (250.0, 250.0)
    );
    // With it, the first stops at the cap and the second has the rest.
    assert_eq!(
        widths(
            [
                block(50.0, 10.0).grows().caps_at(measure::LABEL),
                block(50.0, 10.0).grows()
            ],
            room
        ),
        (cap, 500.0 - cap)
    );
    // Both capped: the rest of the room is nobody's.
    assert_eq!(
        widths(
            [
                block(50.0, 10.0).grows().caps_at(measure::LABEL),
                block(50.0, 10.0).caps_at(measure::LABEL).grows()
            ],
            room
        ),
        (cap, cap)
    );
    // A long label prefers no more than its cap, and wraps there.
    let capped: Part<'static, ()> = Label::new(LONG).caps_at(measure::LABEL).named("label");
    let found = boxes(&row(Kind::GroupRelated, [capped]), 900.0);
    let one_line: Part<'static, ()> = Label::new(LONG).fixed().named("label");
    let line = named(&boxes(&row(Kind::GroupRelated, [one_line]), 900.0), "label").height;
    let label = named(&found, "label");
    assert_eq!(label.width, cap);
    assert!(label.height > line, "{label:?}");
}

// A one-line label that keeps its end is cut at its start: of two paths in too
// little room, those that end alike are drawn alike, and those that begin alike
// are not. A label that does not say so is cut the other way.
#[test]
fn a_label_that_keeps_its_end_is_cut_at_its_start() {
    let drawn = |label: Label<'static>| {
        let view = || {
            let label = label.clone().shrinks_to(Extent::characters(4));
            stages(Vec::<Part<'static, ()>>::new(), label).into()
        };
        crate::window::fixture::Mounted::new(Size::new(120.0, 30.0)).drawn(&view)
    };
    let [first, ends_alike, begins_alike] = [
        "/charts/of/the/estuary/with/its/islands/and/tides/pine",
        "/sheets/of/the/estuary/with/its/islands/and/tides/pine",
        "/charts/of/the/estuary/with/its/islands/and/tides/elms",
    ]
    .map(Label::new);
    let at_start = |label: &Label<'static>| drawn(label.clone().keeps_its_end());
    let at_end = |label: &Label<'static>| drawn(label.clone().one_line());
    assert!(at_start(&first) == at_start(&ends_alike));
    assert!(at_start(&first) != at_start(&begins_alike));
    assert!(at_end(&first) != at_end(&ends_alike));
    assert!(at_end(&first) == at_end(&begins_alike));
}

// A holder gives a one-line label less room than it needs: the label is
// told by the view to shrink, to seven characters. It keeps its one line
// (and is cut there, with an ellipsis); a label that wraps takes more.
#[test]
fn a_one_line_label_squeezed_in_a_row_keeps_its_line() {
    let gap = Kind::GroupRelated.gap();
    let seven = Extent::characters(7).pixels();
    let squeezed = |label: Label<'static>, room: f32| {
        let part: Part<'static, ()> = row(
            Kind::GroupRelated,
            [
                label.shrinks_to(Extent::characters(7)).named("label"),
                block(100.0, 10.0).fixed(),
            ],
        );
        let found = boxes(&part, room);
        (!found.is_empty()).then(|| named(&found, "label"))
    };
    let whole = squeezed(Label::new(LONG).one_line(), 2000.0).expect("fits");
    let room = 120.0 + gap + 100.0;
    let cut = squeezed(Label::new(LONG).one_line(), room).expect("fits");
    assert_eq!(cut.width, 120.0);
    assert!(cut.width < whole.width);
    assert_eq!(
        cut.height, whole.height,
        "a one-line label took more than its line"
    );
    // The same label without `.one_line()`, in the same room, wraps.
    let wrapped = squeezed(Label::new(LONG), room).expect("fits");
    assert!(wrapped.height > whole.height);
    // And it goes no narrower than its floor.
    assert_eq!(
        squeezed(Label::new(LONG).one_line(), seven + gap + 100.0).map(|label| label.width),
        Some(seven)
    );
    assert!(squeezed(Label::new(LONG).one_line(), seven + gap + 100.0 - 1.0).is_none());
}

/// A label and a block, beside one another or else one under the other.
fn pair(control: f32) -> Part<'static, ()> {
    let label = Label::new("To").fixed().named("label");
    let control = block(control, 20.0).named("control");
    own_root(
        [row(Kind::GroupRelated, [label.clone(), control.clone()])],
        column(Kind::GroupRelated, [label, control]),
    )
    .named("pair")
}

// An own root chooses by the room it is given, alone: two of them in one
// column choose differently.
#[test]
fn an_own_root_chooses_by_its_own_room() {
    let part = column(
        Kind::GroupRelated,
        [pair(100.0).named("narrow"), pair(300.0).named("wide")],
    );
    let found = boxes(&part, 305.0);
    // 100 fits beside the label in 305: on one line.
    assert!(named(&found, "narrow/control").x > 0.0);
    // 300 does not: under it.
    let under = named(&found, "wide/control");
    assert_eq!(under.x, 0.0);
    assert!(under.y > named(&found, "wide/label").y);
    // In a wide room both are on one line.
    let found = boxes(&part, 900.0);
    assert!(named(&found, "wide/control").x > 0.0);
}

// `levels(part)` is the arrangement at each level in turn: a component
// with a form from Strong is in that form where the room is too small for
// the earlier ones.
#[test]
fn levels_tries_the_arrangement_at_each_level() {
    let gap = Kind::GroupRelated.gap();
    let bar = || -> Part<'static, ()> {
        levels(row(
            Kind::GroupRelated,
            [Compacts.named("tool"), block(60.0, 20.0).fixed()],
        ))
    };
    assert_eq!(named(&boxes(&bar(), 180.0 + gap), "tool").width, 120.0);
    assert_eq!(named(&boxes(&bar(), 180.0 + gap - 1.0), "tool").width, 40.0);
    assert_eq!(named(&boxes(&bar(), 100.0 + gap), "tool").width, 40.0);
    // The same row without `levels` stays in its first form and does not
    // fit.
    let plain: Part<'static, ()> = row(
        Kind::GroupRelated,
        [Compacts.named("tool"), block(60.0, 20.0).fixed()],
    );
    assert!(boxes(&plain, 180.0 + gap - 1.0).is_empty());
    // A stage that names its level, in an own root.
    let at_strong: Part<'static, ()> = own_root(
        [row(Kind::GroupRelated, [Compacts.named("tool")])],
        row(Kind::GroupRelated, [Compacts.named("tool")]).at(Level::Strong),
    );
    assert_eq!(named(&boxes(&at_strong, 119.0), "tool").width, 40.0);
}

// The stage list at the root of a view: the first stage that fits, in
// width and in height; a stage with no level is at Preferred; the last
// stage is the one that is left.
#[test]
fn a_view_chooses_the_first_stage_that_fits() {
    let renderer = renderer();
    let view = || -> View<'static, ()> {
        stages(
            [
                Stage::from(row(
                    Kind::GroupRelated,
                    [block(300.0, 50.0).into(), Compacts.into()],
                )),
                column(
                    Kind::GroupRelated,
                    [block(300.0, 50.0).into(), Compacts.into()],
                )
                .into(),
                column(
                    Kind::GroupRelated,
                    [block(100.0, 50.0).into(), Compacts.into()],
                )
                .at(Level::Strong),
            ],
            scroller(column(
                Kind::GroupRelated,
                [block(100.0, 50.0).into(), Compacts.into()],
            )),
        )
    };
    let gap = Kind::GroupRelated.gap();
    let stage_in =
        |width: f32, height: f32| view().shown(&renderer, Size::new(width, height)).stage();
    assert_eq!(stage_in(420.0 + gap, 600.0), Some(0));
    assert_eq!(stage_in(420.0 + gap - 1.0, 600.0), Some(1));
    // Too low for the column of 50 and 20: the stage is refused for its
    // height, and so is the next; the last scrolls.
    assert_eq!(stage_in(420.0 + gap - 1.0, 70.0 + gap), Some(1));
    assert_eq!(stage_in(420.0 + gap - 1.0, 70.0 + gap - 1.0), Some(3));
    assert_eq!(stage_in(299.0, 600.0), Some(2));
    assert_eq!(stage_in(100.0, 600.0), Some(2));
    // The last stage scrolls down, not across: it is as narrow as its
    // content can be, which is 120 at Preferred. That is the least room
    // this view fits. Below it no stage fits, and the view shows its last
    // all the same, in a scroller of its own: a view is never blank.
    let scrolled_in = |width: f32, height: f32| {
        let shown = view().shown(&renderer, Size::new(width, height));
        (shown.stage(), shown.scrolled())
    };
    assert_eq!(scrolled_in(120.0, 69.0), (Some(3), false));
    assert_eq!(scrolled_in(119.0, 69.0), (Some(3), true));
    assert_eq!(scrolled_in(99.0, 600.0), (Some(3), true));
    assert_eq!(scrolled_in(1.0, 1.0), (Some(3), true));
}

// A scroller ranges in height from its floor: it takes the height its
// holders are given, and where that is below the floor the stage does not
// fit. Its holders say nothing about height.
#[test]
fn a_scroller_ranges_from_its_floor() {
    let gap = Kind::GroupSeparate.gap();
    let eight = Extent::lines(8).pixels();
    let page = || -> Part<'static, ()> {
        column(
            Kind::GroupSeparate,
            [
                block(200.0, 40.0).named("title"),
                row(
                    Kind::GroupSeparate,
                    [
                        block(80.0, 30.0).named("side"),
                        scroller(block(300.0, 900.0))
                            .ranges_from(Extent::lines(8))
                            .grows()
                            .named("body"),
                    ],
                ),
            ],
        )
    };
    // Room to spare: the body has all the height under the title, and all
    // the width beside the side list.
    let found = boxes_in(&page(), 700.0, 500.0);
    let body = named(&found, "body");
    assert_eq!(body.height, 500.0 - 40.0 - gap);
    assert_eq!(body.width, 700.0 - 80.0 - Kind::GroupSeparate.gap());
    // It takes the height it is given whatever its content needs: with a
    // content of 100 it is as high as with one of 900.
    let short: Part<'static, ()> = column(
        Kind::GroupSeparate,
        [
            block(200.0, 40.0).named("title"),
            row(
                Kind::GroupSeparate,
                [
                    block(80.0, 30.0).named("side"),
                    scroller(block(300.0, 100.0)).named("body"),
                ],
            ),
        ],
    );
    assert_eq!(
        named(&boxes_in(&short, 700.0, 500.0), "body").height,
        500.0 - 40.0 - gap
    );
    // Exactly its floor fits; a pixel less does not.
    let least = 40.0 + gap + eight;
    assert_eq!(
        named(&boxes_in(&page(), 700.0, least), "body").height,
        eight
    );
    assert!(boxes_in(&page(), 700.0, least - 1.0).is_empty());
    // With no floor said it comes down to one line.
    let unsaid: Part<'static, ()> = column(
        Kind::GroupSeparate,
        [
            block(200.0, 40.0).named("title"),
            scroller(block(300.0, 900.0)).named("body"),
        ],
    );
    let line = Extent::lines(1).pixels();
    assert_eq!(
        named(&boxes_in(&unsaid, 700.0, 40.0 + gap + line), "body").height,
        line
    );
    assert!(boxes_in(&unsaid, 700.0, 40.0 + gap + line - 1.0).is_empty());
}

// A part scrolls sideways in less width than it needs, down to its floor,
// and is as high as its content and, where it scrolls, its bar.
#[test]
fn a_part_scrolls_sideways_from_its_floor() {
    let twelve = Extent::characters(12).pixels();
    let strip = || -> Part<'static, ()> {
        column(
            Kind::GroupRelated,
            [sideways(block(600.0, 30.0))
                .ranges_from(Extent::characters(12))
                .named("strip")],
        )
    };
    let found = boxes(&strip(), 400.0);
    let shown = named(&found, "strip");
    assert_eq!(shown.width, 400.0);
    let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    assert_eq!(shown.height, 30.0 + bar);
    let whole = named(&boxes(&strip(), 600.0), "strip");
    assert_eq!(whole.height, 30.0);
    assert_eq!(named(&boxes(&strip(), twelve), "strip").width, twelve);
    assert!(boxes(&strip(), twelve - 1.0).is_empty());
}

// A part made with the layout module's constructors goes into a view as
// it is, and a part of a view goes into the layout module's.
#[test]
fn old_and_new_parts_go_into_one_another() {
    let old =
        crate::layout::child(|_| widget::Space::new().width(70).height(10).into()).weight(0.0);
    let part: Part<'static, ()> = row(
        Kind::GroupRelated,
        [
            part::unconverted(old).named("old"),
            block(30.0, 10.0).named("new"),
        ],
    );
    let found = boxes(&part, 400.0);
    assert_eq!(named(&found, "old").width, 70.0);
    assert_eq!(named(&found, "new").x, 70.0 + Kind::GroupRelated.gap());
    let child: crate::layout::Child<'static, ()> = part.into();
    assert_eq!(
        child.query(Level::Preferred, &renderer()).preferred.width,
        100.0 + Kind::GroupRelated.gap()
    );
}

// A scroller that ranges from 2 to 12 lines is as high as its content
// between the two, and scrolls beyond 12. Its holders are not told to
// take height: the room here is far higher than the part.
#[test]
fn a_scroller_told_how_high_it_may_get_is_as_high_as_its_content() {
    let line = Extent::lines(1).pixels();
    let gap = Kind::GroupSeparate.gap();
    let draft = |lines: f32| -> Part<'static, ()> {
        column(
            Kind::GroupSeparate,
            [
                block(200.0, 40.0).named("title"),
                scroller(block(300.0, lines * line).named("text"))
                    .ranges_from(Extent::lines(2))
                    .up_to(Extent::lines(12))
                    .named("draft"),
            ],
        )
    };
    let high = |lines: f32, room: f32| {
        let found = boxes_in(&draft(lines), 400.0, room);
        (!found.is_empty()).then(|| {
            (
                named(&found, "draft").height,
                named(&found, "draft/text").height,
            )
        })
    };
    // One line of content: its floor, two lines.
    assert_eq!(high(1.0, 900.0), Some((2.0 * line, line)));
    // Five lines: five.
    assert_eq!(high(5.0, 900.0), Some((5.0 * line, 5.0 * line)));
    // Thirty lines: twelve, and the thirty are inside it, to scroll.
    assert_eq!(high(30.0, 900.0), Some((12.0 * line, 30.0 * line)));
    // In a room lower than it would be, it takes what there is.
    assert_eq!(
        high(30.0, 40.0 + gap + 7.0 * line),
        Some((7.0 * line, 30.0 * line))
    );
    // Down to two lines; in a room lower than that the stage does not fit.
    let least = 40.0 + gap + 2.0 * line;
    assert_eq!(high(30.0, least), Some((2.0 * line, 30.0 * line)));
    assert_eq!(high(30.0, least - 1.0), None);
}

#[test]
fn a_scroller_with_down_to_is_never_higher_than_its_content() {
    let line = Extent::lines(1).pixels();
    let gap = Kind::GroupSeparate.gap();
    let boxed = |lines: f32| -> Part<'static, ()> {
        column(
            Kind::GroupSeparate,
            [
                block(200.0, 40.0).named("title"),
                scroller(block(300.0, lines * line).named("text"))
                    .down_to(Extent::lines(3))
                    .up_to(Extent::lines(11))
                    .named("cmd"),
            ],
        )
    };
    let high = |lines: f32, room: f32| {
        let found = boxes_in(&boxed(lines), 400.0, room);
        (!found.is_empty()).then(|| {
            (
                named(&found, "cmd").height,
                named(&found, "cmd/text").height,
            )
        })
    };
    // One line of content stays one line tall rather than rising to 3 lines.
    assert_eq!(high(1.0, 900.0), Some((line, line)));
    // Thirty lines cap at 11 and shrink down to 3 in tight room.
    assert_eq!(high(30.0, 900.0), Some((11.0 * line, 30.0 * line)));
    let least = 40.0 + gap + 3.0 * line;
    assert_eq!(high(30.0, least), Some((3.0 * line, 30.0 * line)));
    assert_eq!(high(30.0, least - 1.0), None);
}

// "Up to" below "ranges from" is not a range. The part is refused where it
// is laid out: no stage that holds it fits, in any room, and nothing
// panics. The same two the right way round fit.
#[test]
fn a_range_that_ends_below_its_floor_is_refused() {
    let backwards = |from: Extent<High>, to: Extent<High>| -> Part<'static, ()> {
        column(
            Kind::GroupSeparate,
            [scroller(block(300.0, 200.0))
                .ranges_from(from)
                .up_to(to)
                .named("draft")],
        )
    };
    // In one unit, and in two that only the font can compare.
    assert!(
        boxes_in(
            &backwards(Extent::lines(12), Extent::lines(2)),
            400.0,
            900.0
        )
        .is_empty()
    );
    assert!(boxes_in(&backwards(Extent::lines(12), Extent::em(1.0)), 400.0, 900.0).is_empty());
    assert!(
        !boxes_in(
            &backwards(Extent::lines(2), Extent::lines(12)),
            400.0,
            900.0
        )
        .is_empty()
    );
    assert!(!boxes_in(&backwards(Extent::em(1.0), Extent::lines(12)), 400.0, 900.0).is_empty());
}

// A cap holds wherever the part is: in a column, as a stage of an own
// root, at the root of a view's stage, and there with a scroller in it.
#[test]
fn a_cap_holds_wherever_the_part_is() {
    let capped = || -> Part<'static, ()> {
        column(Kind::GroupSeparate, [Label::new(LONG).named("text")])
            .caps_at(measure::LABEL)
            .named("capped")
    };
    let wide = |part: Part<'static, ()>| named(&boxes_in(&part, 900.0, 500.0), "capped").width;
    assert_eq!(wide(column(Kind::GroupSeparate, [capped()])), 160.0);
    assert_eq!(
        wide(column(
            Kind::GroupSeparate,
            [own_root([capped()], capped())]
        )),
        160.0
    );
    assert_eq!(wide(capped()), 160.0);
    // At the root of a view's stage, alone and with a scroller in it.
    let renderer = renderer();
    let at_the_root = |part: Part<'static, ()>| {
        stages(Vec::<Part<'static, ()>>::new(), part)
            .shown(&renderer, Size::new(900.0, 500.0))
            .plan()
            .map(|plan| plan.size.width)
    };
    assert_eq!(at_the_root(capped()), Some(160.0));
    assert_eq!(
        at_the_root(
            column(
                Kind::GroupSeparate,
                [Label::new(LONG).into(), scroller(Label::new("x")).into()]
            )
            .caps_at(measure::LABEL)
        ),
        Some(160.0)
    );
    // And as the content of a scroller.
    assert_eq!(
        wide(column(Kind::GroupSeparate, [scroller(capped()).grows()])),
        160.0
    );
}

// The layout module's scroller, round the layout module's view of a part
// (`Child::view`), is planned by what it is told of itself and knows
// nothing of its content. Here it is told a least width of 50 for a
// content that needs 300: the plan accepts 100, the content's view lays
// out nothing there, and the layout module's list shows the stage, with
// the scroller empty. (A view's `scroller` holds its content as a part of
// the stage, and such a stage has no plan: `view_scroller_tests.rs`.)
#[test]
fn the_layout_modules_scroller_knows_nothing_of_content_that_does_not_fit() {
    use cosmic::iced::advanced::Widget;
    use cosmic::iced::advanced::widget::Tree;
    let renderer = renderer();
    let shown_in = |width: f32| {
        let content: layout::Child<'static, ()> =
            row(Kind::GroupRelated, [block(300.0, 900.0).into()]).into();
        let scroller = layout::scroll_child_with_minimum(
            move |level| {
                cosmic::iced::widget::scrollable(content.view(level))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            },
            |_, _| Size::new(50.0, 20.0),
        )
        .grow(1.0)
        .grow_height(1.0);
        let planned = scroller
            .query_at(Level::Preferred, &renderer, Size::new(width, 500.0))
            .is_ok();
        let mut shown = layout::stages(vec![layout::Stage::new(
            Level::Preferred,
            layout::column_child(vec![scroller], 0.0),
        )])
        .width(Length::Fill)
        .height(Length::Fill);
        let widget: &mut dyn Widget<(), cosmic::Theme, Renderer> = &mut shown;
        let mut tree = Tree::new(&*widget);
        widget.layout(
            &mut tree,
            &renderer,
            &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, Size::new(width, 500.0)),
        );
        (planned, shown.selection().is_some_and(Result::is_ok))
    };
    assert_eq!(shown_in(300.0), (true, true));
    assert_eq!(shown_in(100.0), (true, true));
}

// A scroller that scrolls down is never squeezed below the least width of
// its content, whatever floor the view says: beside a part of 100 in 300,
// a content of 300 does not fit, with the word as without it.
#[test]
fn a_scroller_is_not_squeezed_below_its_content() {
    let beside = |body: Part<'static, ()>| -> Part<'static, ()> {
        column(
            Kind::GroupSeparate,
            [row(
                Kind::GroupSeparate,
                [body.named("body"), block(100.0, 10.0).into()],
            )],
        )
    };
    let content = || scroller(row(Kind::GroupRelated, [block(300.0, 900.0).named("in")]));
    let gap = Kind::GroupSeparate.gap();
    let bar = ("body", 10.0);
    assert!(boxes_with_a_bar(&beside(content().into()), (300.0, 500.0), bar).is_empty());
    assert!(
        boxes_with_a_bar(
            &beside(content().shrinks_to(measure::LABEL)),
            (300.0, 500.0),
            bar
        )
        .is_empty()
    );
    // With room for the content it fits, and the content has its box.
    let found = boxes_with_a_bar(
        &beside(content().shrinks_to(measure::LABEL)),
        (400.0 + gap, 500.0),
        bar,
    );
    assert_eq!(named(&found, "body").width, 300.0);
    assert_eq!(named(&found, "body/in").width, 300.0);
}

// A strip that scrolls sideways is as high as its content needs, not as
// its content prefers: a label capped at 160 prefers one line and needs
// more, and a column short of height does not squeeze the strip below it.
#[test]
fn a_sideways_strip_is_as_high_as_its_content_needs() {
    let renderer = renderer();
    let page = || -> Part<'static, ()> {
        column(
            Kind::GroupSeparate,
            [
                sideways(row(
                    Kind::GroupSeparate,
                    [Label::new(LONG).caps_at(measure::LABEL).named("text")],
                ))
                .named("strip"),
                scroller(block(100.0, 900.0)).named("body"),
            ],
        )
    };
    // What the label needs at 160 wide.
    let label: layout::Child<'static, ()> = Label::new(LONG).caps_at(measure::LABEL).into();
    let needed = label
        .query_at(Level::Preferred, &renderer, Size::new(160.0, f32::INFINITY))
        .map(|plan| plan.size.height);
    let Ok(needed) = needed else {
        panic!("the label fits 160");
    };
    assert!(needed > Extent::lines(2).pixels() - 1.0);
    let least = needed + Kind::GroupSeparate.gap() + Extent::lines(1).pixels();
    for room in [500.0, least + 1.0] {
        let found = boxes_with_a_bar(&page(), (300.0, room), ("body", 10.0));
        assert_eq!(named(&found, "strip").height, needed, "in {room}");
        assert_eq!(named(&found, "strip/text").height, needed, "in {room}");
    }
    let found = boxes_with_a_bar(&page(), (300.0, least), ("body", 10.0));
    assert_eq!(named(&found, "strip").height, needed);
    assert_eq!(named(&found, "strip/text").height, needed);
    // Lower than that the stage does not fit.
    assert!(boxes_in(&page(), 300.0, least - 1.0).is_empty());
}

// A strip is a holder of one part, and in height it passes on what that
// part does, as a frame does. Round a part that takes the height it is
// given (a scroller down) the strip takes it too, and is as high under a
// column as under a row or alone at a stage's root; round a part that
// does not, it is as high as the part under every holder.
#[test]
fn a_strip_takes_the_height_it_is_given_where_its_content_does() {
    let gap = Kind::GroupRelated.gap();
    let ranging = || -> Part<'static, ()> {
        sideways(scroller(block(100.0, 900.0)).named("in")).named("strip")
    };
    let plain = || -> Part<'static, ()> { sideways(block(100.0, 40.0).named("in")).named("strip") };
    let beside = || block(60.0, 30.0).named("beside");

    for (holder, page, height) in [
        ("alone", ranging(), 500.0),
        (
            "a row",
            row(Kind::GroupRelated, [ranging(), beside()]),
            500.0,
        ),
        (
            "a column",
            column(Kind::GroupRelated, [ranging(), beside()]),
            500.0 - gap - 30.0,
        ),
    ] {
        let found = boxes_in(&page, 900.0, 500.0);
        assert_eq!(named(&found, "strip").height, height, "under {holder}");
        assert_eq!(named(&found, "strip/in").height, height, "under {holder}");
    }
    for (holder, page) in [
        ("alone", plain()),
        ("a row", row(Kind::GroupRelated, [plain(), beside()])),
        ("a column", column(Kind::GroupRelated, [plain(), beside()])),
    ] {
        let found = boxes_in(&page, 900.0, 500.0);
        assert_eq!(named(&found, "strip").height, 40.0, "under {holder}");
        assert_eq!(named(&found, "strip/in").height, 40.0, "under {holder}");
    }

    let words = words_of(ranging());
    assert_eq!((words.inside.ranges, words.takes_height()), (true, true));
    let words = words_of(plain());
    assert_eq!((words.inside.ranges, words.takes_height()), (false, false));
    // Its width is its own word, whatever is in it: it takes the width
    // that is left unless the view says otherwise.
    assert!(words_of(ranging()).grows());
    assert!(!words_of(ranging().fixed()).grows());

    // The holders pass the word on in turn.
    let above = words_of(column(Kind::GroupRelated, [ranging(), beside()]));
    assert_eq!((above.inside.ranges, above.takes_height()), (true, true));
}

// Each word changes only what it says. `.shrinks_to` leaves growing as it
// was, also for a container that grows because a part in it does; and
// `.fixed().grows()` is never squeezed and takes the room that is left.
#[test]
fn a_word_leaves_the_rest_as_it_was() {
    let gap = Kind::GroupRelated.gap();
    let holder = || -> Part<'static, ()> { column(Kind::GroupSeparate, [Label::new(LONG).into()]) };
    let beside = |part: Part<'static, ()>, room: f32| {
        let found = boxes(
            &row(
                Kind::GroupRelated,
                [part.named("part"), block(100.0, 10.0).into()],
            ),
            room,
        );
        (!found.is_empty()).then(|| named(&found, "part").width)
    };
    // The container grows because its label does.
    assert_eq!(beside(holder(), 900.0), Some(900.0 - gap - 100.0));
    // Told how far it is squeezed, it grows as before.
    assert_eq!(
        beside(holder().shrinks_to(measure::LABEL), 900.0),
        Some(900.0 - gap - 100.0)
    );
    // Fixed, it is its own width and is not squeezed: 300 is too little.
    let own = beside(holder().fixed(), 900.0);
    assert!(own.is_some_and(|own| own > 300.0 && own < 400.0), "{own:?}");
    assert_eq!(beside(holder().fixed(), 300.0), None);
    // Fixed and growing, it takes the room that is left and is still not
    // squeezed; the same words on a label do the same.
    assert_eq!(
        beside(holder().fixed().grows(), 900.0),
        Some(900.0 - gap - 100.0)
    );
    assert_eq!(beside(holder().fixed().grows(), 300.0), None);
    assert_eq!(
        beside(Label::new(LONG).fixed().grows(), 900.0),
        Some(900.0 - gap - 100.0)
    );
    assert_eq!(beside(Label::new(LONG).fixed().grows(), 300.0), None);
}

/// A button 100 by 30: a widget that keeps state of its own.
#[derive(Clone, Value)]
struct Pressable;

impl<'a, M: Clone + 'a> Leaf<'a, M> for Pressable {
    fn view(&self, _: Level) -> Element<'a, M> {
        cosmic::iced::widget::button(widget::Space::new().width(100).height(30))
            .padding(0)
            .into()
    }
}

/// Reads every scrollable's offset down, and where `to` is set moves each
/// to that offset.
struct Offsets {
    to: Option<f32>,
    found: Vec<f32>,
}

impl cosmic::iced::advanced::widget::Operation for Offsets {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation),
    ) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        _: Rectangle,
        _: Rectangle,
        at: cosmic::iced::Vector,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        use cosmic::iced::advanced::widget::operation::scrollable::AbsoluteOffset;
        self.found.push(at.y);
        if let Some(to) = self.to {
            state.scroll_to(AbsoluteOffset {
                x: Some(0.0),
                y: Some(to),
            });
        }
    }
}

/// The stage and the scrollers' offsets of `view` laid out at each width
/// in turn, over one kept tree of widgets, as `UserInterface::build` does
/// between two views (the fork's `iced/runtime/src/user_interface.rs`,
/// 103 to 124): the named states are taken out of the kept tree, the new
/// view is diffed against it and laid out. The scrollers are moved to
/// 1250 after the first.
fn offsets_over(
    view: impl Fn() -> View<'static, ()>,
    widths: &[f32],
) -> Vec<(Option<usize>, Vec<f32>)> {
    use cosmic::iced::advanced::Layout;
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::widget::tree::NAMED;
    let renderer = renderer();
    let mut shown: Element<'static, ()> = view().into();
    let mut tree = Tree::new(shown.as_widget());
    let mut found = Vec::new();
    for (pass, width) in widths.iter().enumerate() {
        let room = Size::new(*width, 500.0);
        shown = view().into();
        NAMED.with(|named| *named.borrow_mut() = tree.take_all_named());
        tree.diff(shown.as_widget_mut());
        let node = shown.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, room),
        );
        NAMED.with(|named| named.borrow_mut().clear());
        let mut offsets = Offsets {
            to: (pass == 0).then_some(1250.0),
            found: Vec::new(),
        };
        shown
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut offsets);
        // The stage is the room's: read from a layout of the view in a
        // tree of its own.
        found.push((view().shown(&renderer, room).stage(), offsets.found));
    }
    found
}

// A kind's least height changes how high a part is, and nothing else of
// it. An empty part of such a kind is hidden as an empty part of any kind
// is: it has no box, takes no place in its holder and no gap, and a card
// draws no line for it. So a card with an empty item between two rows is
// the card of the two rows.
#[test]
fn an_empty_part_of_a_kind_with_a_least_height_is_hidden() {
    for kind in [Kind::Sample, Kind::SettingRow, Kind::PanelSettingRow] {
        let item = |name: &'static str| -> Part<'static, ()> {
            row(kind, [block(50.0, 40.0).grows()]).named(name)
        };
        let empty = || -> Part<'static, ()> { row(Kind::GroupRelated, []) };
        let card = |between: Option<Part<'static, ()>>| -> Part<'static, ()> {
            let mut items = vec![item("a")];
            items.extend(between);
            items.push(item("b"));
            column(Kind::SettingsCard, items).named("card")
        };
        let two = boxes(&card(None), 400.0);
        let down = kind.inset().top + kind.inset().bottom;
        assert_eq!(
            named(&two, "card").height,
            2.0 * (40.0 + down) + Kind::SettingsCard.gap(),
            "{kind:?}"
        );
        // A frame of the kind round a part that holds nothing, which is
        // what a section makes of such a part; and a container of the
        // kind that holds nothing.
        for hidden in [frame(kind, empty()).named("x"), row(kind, []).named("x")] {
            assert_eq!(boxes(&card(Some(hidden)), 400.0), two, "{kind:?}");
        }
    }
}

// And so the mistake is still found: an own root whose last stage is an
// empty container is told of (`Mistake::EmptyStage`), whatever the kind
// of the container, and everything a view's problems say of it is what
// they say of a list row.
#[test]
fn an_empty_stage_of_a_kind_with_a_least_height_is_told_of() {
    let found = |kind: Kind| {
        let view: View<'static, ()> = stages(
            Vec::<Part<'static, ()>>::new(),
            column(
                Kind::GroupSeparate,
                [
                    block(50.0, 10.0).into(),
                    own_root([row(kind, [block(300.0, 10.0).into()])], row(kind, []))
                        .named("chips"),
                ],
            )
            .named("page"),
        );
        problems_in(&view, Size::new(500.0, 500.0))
    };
    let of_a_list_row = found(Kind::Sample);
    let empty = (
        0,
        "page/chips".to_owned(),
        "page".to_owned(),
        Mistake::EmptyStage { stage: 1 },
    );
    assert!(of_a_list_row.contains(&empty), "{of_a_list_row:?}");
    for kind in [Kind::SettingRow, Kind::PanelSettingRow] {
        assert_eq!(found(kind), of_a_list_row, "{kind:?}");
    }
}

// In a row whose parts are at the top of its line (`row_top_aligned`),
// the line is what the least height is round: the parts are at the top of
// a line as high as the tallest of them, and that line stands in the
// middle of the least height, as any content lower than it does.
#[test]
fn a_top_aligned_row_of_a_kind_with_a_least_height_has_its_line_in_the_middle() {
    for kind in [Kind::SettingRow, Kind::PanelSettingRow] {
        let inset = kind.inset();
        let Some(least) = kind.least_height() else {
            panic!("{kind:?} says a least height");
        };
        let part: Part<'static, ()> = row_top_aligned(
            kind,
            [block(50.0, 20.0).named("a"), block(30.0, 26.0).named("b")],
        )
        .named("holder");
        let found = boxes(&part, 400.0);
        assert_eq!(named(&found, "holder").height, least, "{kind:?}");
        let top = (least - 26.0) / 2.0;
        assert_eq!(named(&found, "holder/a").y, top, "{kind:?}");
        assert_eq!(named(&found, "holder/b").y, top, "{kind:?}");
        assert_eq!(named(&found, "holder/a").x, inset.left, "{kind:?}");
    }
}

// A least height is the frame's own, and no part holds it: nothing is
// asked for it. So a second layout of a card of rows that have a least
// height asks no view anything, as a second layout of a card of rows of
// any other kind does not, since what the rows' own parts were asked is
// kept between layouts.
#[test]
fn a_least_height_is_not_asked_for_again_in_a_second_layout() {
    let renderer = renderer();
    let view = || -> View<'static, ()> {
        stages(
            Vec::<Part<'static, ()>>::new(),
            column(
                Kind::SettingsCard,
                (0..3).map(|at| {
                    row(
                        Kind::SettingRow,
                        [block(50.0, 20.0).grows(), block(30.0, 26.0).into()],
                    )
                    .named(format!("row-{at}"))
                }),
            ),
        )
    };
    let room = Size::new(400.0, 300.0);
    // Nothing kept from another test: the first layout asks its views.
    crate::layout::drop_kept();
    crate::layout::measurements_taken();
    let _ = view().shown(&renderer, room);
    let (first, _) = crate::layout::measurements_taken();
    assert!(first > 0);
    let _ = view().shown(&renderer, room);
    assert_eq!(crate::layout::measurements_taken(), (0, 0));
}

// The reading position survives a change of stage: a named scroller is
// the same scroller in every stage, though each stage builds it in
// another place. At 900 it is moved to 1250; it is still there at 800
// (the same stage), at 300 (the next stage) and back at 900.
#[test]
fn a_named_scroller_keeps_its_place_across_stages() {
    let page = |name: Option<&'static str>, beside: fn() -> Part<'static, ()>| {
        move || -> View<'static, ()> {
            let body = || -> Part<'static, ()> {
                let body = scroller(block(200.0, 3000.0));
                match name {
                    Some(name) => body.named(name),
                    None => body.into(),
                }
            };
            stages(
                [row(
                    Kind::GroupSeparate,
                    [block(400.0, 30.0).into(), body()],
                )],
                column(
                    Kind::GroupSeparate,
                    [block(100.0, 30.0).into(), beside(), body()],
                ),
            )
        }
    };
    let widths = [900.0, 800.0, 300.0, 900.0];
    // In the second stage the scroller's place in the first holds a plain
    // block, or a widget with state of its own (a button): the two cases
    // differ in iced's reconciliation.
    let plain: fn() -> Part<'static, ()> = || block(100.0, 30.0).into();
    let stateful: fn() -> Part<'static, ()> = || Pressable.into();
    for beside in [plain, stateful] {
        let named = offsets_over(page(Some("body"), beside), &widths);
        assert_eq!(
            named.iter().map(|(stage, _)| *stage).collect::<Vec<_>>(),
            [Some(0), Some(0), Some(1), Some(0)]
        );
        assert_eq!(
            named.iter().map(|(_, at)| at.clone()).collect::<Vec<_>>(),
            [[0.0], [1250.0], [1250.0], [1250.0]]
        );
    }
    // A scroller with no name keeps its place only while its place in the
    // tree is the same: within a stage, and not across two.
    let unnamed = offsets_over(page(None, plain), &widths);
    assert_eq!(unnamed[1].1, [1250.0]);
    assert_eq!(unnamed[2].1, [0.0]);
    assert_eq!(unnamed[3].1, [0.0]);
}

// The cap wins over a component's own width: a one-line label, which is
// fixed, is as wide as its cap and no wider; so is a part told to grow;
// and a floor above the cap is the cap.
#[test]
fn a_cap_wins_over_a_components_own_width() {
    let alone = |part: Part<'static, ()>, room: f32| {
        let found = boxes(&row(Kind::GroupRelated, [part.named("part")]), room);
        (!found.is_empty()).then(|| named(&found, "part").width)
    };
    // The label is 329 wide by itself.
    let own = alone(Label::new(LONG).one_line().into(), 900.0);
    assert!(own.is_some_and(|own| own > 300.0), "{own:?}");
    assert_eq!(
        alone(Label::new(LONG).one_line().caps_at(measure::LABEL), 900.0),
        Some(160.0)
    );
    assert_eq!(
        alone(Label::new(LONG).grows().caps_at(measure::LABEL), 900.0),
        Some(160.0)
    );
    // A floor of forty characters is above 160: in a room of 170 the
    // label still fits, at its cap.
    assert!(Extent::characters(40).pixels() > 160.0);
    let floored = || {
        Label::new(LONG)
            .shrinks_to(Extent::characters(40))
            .caps_at(measure::LABEL)
    };
    assert_eq!(alone(floored(), 900.0), Some(160.0));
    assert_eq!(alone(floored(), 170.0), Some(160.0));
    // The same for a container told a floor above its cap, where its
    // parts can be that narrow.
    let told = || -> Part<'static, ()> {
        row(Kind::GroupRelated, [Label::new(LONG).into()])
            .shrinks_to(Extent::characters(40))
            .caps_at(measure::LABEL)
    };
    assert_eq!(alone(told(), 170.0), Some(160.0));
    // A container is no narrower than its parts can be: there the cap
    // gives way, and the view's problems say so.
    let holder = || -> Part<'static, ()> {
        row(Kind::GroupRelated, [block(300.0, 20.0).into()]).caps_at(measure::LABEL)
    };
    assert_eq!(alone(holder(), 900.0), Some(300.0));
}

// A view's floor and its cap are the engine's two declarations
// (`household_layout::Child::shrinks_to`, `cap_width`), and the view's
// lowering says each as it stands, so the engine's one rule is the
// view's: the least width is the smallest of the floor, what the part
// prefers and the cap, though a part made of parts is never narrower than
// they need; and the part prefers no more than its cap. Here a block 300
// wide is the component and a row that holds one is the container.
#[test]
fn a_views_floor_and_cap_are_the_engines() {
    let renderer = renderer();
    let widths = |part: Part<'static, ()>| {
        let child: crate::layout::Child<'static, ()> = part.into();
        let measured = child.query(Level::Preferred, &renderer);
        (measured.minimum.width, measured.preferred.width)
    };
    let characters = |count: u16| Extent::characters(count).pixels();
    let cap = measure::LABEL.pixels();
    assert!(characters(5) < characters(10) && characters(10) < cap);
    assert!(cap < characters(30) && characters(30) < 300.0 && 300.0 < characters(60));
    let label = || block(300.0, 20.0).into_part();
    assert_eq!(widths(label()), (300.0, 300.0));
    assert_eq!(
        widths(label().shrinks_to(Extent::characters(10))),
        (characters(10), 300.0)
    );
    assert_eq!(widths(label().caps_at(measure::LABEL)), (cap, cap));
    assert_eq!(
        widths(
            label()
                .shrinks_to(Extent::characters(30))
                .caps_at(measure::LABEL)
        ),
        (cap, cap)
    );
    assert_eq!(
        widths(label().shrinks_to(Extent::characters(60))),
        (300.0, 300.0)
    );
    // A row whose block can be as narrow as five characters and prefers
    // 300; the kind sets nothing round one part.
    let holder = |floor: u16| {
        row(
            Kind::GroupRelated,
            [block(300.0, 20.0).shrinks_to(Extent::characters(floor))],
        )
    };
    assert_eq!(widths(holder(5)), (characters(5), 300.0));
    assert_eq!(
        widths(
            holder(5)
                .shrinks_to(Extent::characters(30))
                .caps_at(measure::LABEL)
        ),
        (cap, cap)
    );
    assert_eq!(
        widths(holder(10).shrinks_to(Extent::characters(5))),
        (characters(10), 300.0)
    );
    assert_eq!(
        widths(holder(30).caps_at(measure::LABEL)),
        (characters(30), characters(30))
    );
    // A part still made with the layout module's constructors is what it
    // is to the engine. A leaf that says there it can be 100 wide is a
    // component: the view's floor takes that number's place, and a cap
    // brings it down. A row of the same leaf is a container, and what it
    // needs stands.
    let old = || {
        crate::layout::child(|_| widget::Space::new().width(300).height(20).into())
            .minimum_width(|_, _| 100.0)
    };
    let leaf = || part::unconverted(old());
    assert_eq!(widths(leaf()), (100.0, 300.0));
    assert_eq!(
        widths(leaf().shrinks_to(Extent::characters(5))),
        (characters(5), 300.0)
    );
    assert_eq!(
        widths(
            leaf()
                .shrinks_to(Extent::characters(5))
                .caps_at(measure::LABEL)
        ),
        (characters(5), cap)
    );
    let made_of_parts = || part::unconverted(crate::layout::row_child(vec![old()], 0.0));
    assert_eq!(
        widths(made_of_parts().shrinks_to(Extent::characters(5))),
        (100.0, 300.0)
    );
    // The word says that the part is squeezed, whatever was said of its
    // weight with the layout module's constructors: one that kept its
    // width there gives width up once the view says how far.
    let weight = |part: Part<'static, ()>| {
        let child: crate::layout::Child<'static, ()> = part.into();
        child.sharing().weight
    };
    let kept = || part::unconverted(old().weight(0.0));
    assert_eq!(weight(kept()), 0.0);
    assert_eq!(weight(kept().shrinks_to(Extent::characters(5))), 1.0);
}

// Growing goes all the way up, through a frame, an own root, a wrap and a
// scroller: each is as wide as the room that is left beside a block of
// 100, because the label in it grows.
#[test]
fn growing_goes_up_through_every_holder() {
    let gap = Kind::GroupRelated.gap();
    let label = || -> Part<'static, ()> { Label::new("Reading column").into() };
    // `bar` is the room that its bar has in the gap, where it scrolls
    let beside = |holder: Part<'static, ()>, bar: f32| {
        let found = boxes_with_a_bar(
            &column(
                Kind::GroupSeparate,
                [row(
                    Kind::GroupRelated,
                    [holder.named("holder"), block(100.0, 10.0).into()],
                )],
            ),
            (700.0, 500.0),
            ("holder", bar),
        );
        named(&found, "holder").width
    };
    let left = 700.0 - gap - 100.0;
    assert_eq!(beside(frame(Kind::Card, label()), 0.0), left);
    assert_eq!(beside(own_root([label()], label()), 0.0), left);
    assert_eq!(beside(wrap(Kind::GroupRelated, [label()]), 0.0), left);
    assert_eq!(beside(scroller(label()).into(), 10.0), left);
    assert_eq!(
        beside(
            scroller(label())
                .ranges_from(Extent::lines(1))
                .up_to(Extent::lines(4))
                .into(),
            10.0
        ),
        left
    );
    // And a holder of parts that do not grow is as wide as they are.
    assert_eq!(beside(frame(Kind::Toolbar, block(50.0, 10.0)), 0.0), {
        let inset = Kind::Toolbar.inset();
        inset.left + 50.0 + inset.right
    });
    assert_eq!(beside(scroller(block(50.0, 900.0)).into(), 10.0), 50.0);
}

// Ranging in height goes up through a frame and an own root, so that the
// scroller in them has the height that is left under a title of 40. It
// does not go up through a wrap, where a scroller is left at its floor.
#[test]
fn ranging_goes_up_through_a_frame_and_an_own_root() {
    let gap = Kind::GroupSeparate.gap();
    let line = Extent::lines(1).pixels();
    let body = || -> Part<'static, ()> { scroller(block(300.0, 900.0)).named("body") };
    let under_a_title = |holder: Part<'static, ()>, beside: f32| {
        let found = boxes_with_a_bar(
            &column(Kind::GroupSeparate, [block(200.0, 40.0).into(), holder]),
            (700.0, 500.0),
            ("body", beside),
        );
        named(&found, "body").height
    };
    let left = 500.0 - 40.0 - gap;
    let inset = Kind::Card.inset();
    assert_eq!(
        under_a_title(frame(Kind::Card, body()), 16.0),
        left - inset.top - inset.bottom
    );
    assert_eq!(under_a_title(own_root([body()], body()), 0.0), left);
    assert_eq!(under_a_title(row(Kind::GroupSeparate, [body()]), 0.0), left);
    assert_eq!(
        under_a_title(wrap(Kind::GroupSeparate, [body()]), 0.0),
        line
    );
    // And the wrap itself is as high as its one line, not as the room.
    let found = boxes_in(
        &column(
            Kind::GroupSeparate,
            [
                block(200.0, 40.0).into(),
                wrap(Kind::GroupSeparate, [body()]).named("wrap"),
            ],
        ),
        700.0,
        500.0,
    );
    assert!((named(&found, "wrap").height - line).abs() < 0.001);
}

// A stage is planned in the view's whole room: a part in it that grows
// has the view's width, and a stage that is itself a part that ranges has
// the view's height. A stage in which nothing grows is as wide as its
// parts.
#[test]
fn a_stage_is_planned_in_the_views_room() {
    let renderer = renderer();
    let size_of = |part: Part<'static, ()>| {
        stages(Vec::<Part<'static, ()>>::new(), part)
            .shown(&renderer, Size::new(700.0, 500.0))
            .plan()
            .map(|plan| plan.size)
    };
    let with_a_grower = size_of(column(
        Kind::GroupSeparate,
        [Label::new("Reading column").into()],
    ));
    assert_eq!(with_a_grower.map(|size| size.width), Some(700.0));
    let without = size_of(column(Kind::GroupSeparate, [block(200.0, 40.0).into()]));
    assert_eq!(without.map(|size| size.width), Some(200.0));
    // A scroller as the whole stage has the whole height, and so has a
    // stage that is a frame or a row with a scroller in it.
    assert_eq!(
        size_of(scroller(block(300.0, 900.0)).into()),
        Some(Size::new(300.0, 500.0))
    );
    let framed = size_of(frame(Kind::Card, scroller(block(300.0, 900.0))));
    assert_eq!(framed.map(|size| size.height), Some(500.0));
    let in_a_row = size_of(row(
        Kind::GroupSeparate,
        [
            block(80.0, 30.0).into(),
            scroller(block(300.0, 900.0)).into(),
        ],
    ));
    assert_eq!(in_a_row.map(|size| size.height), Some(500.0));
}

// The mistakes a view can hold without a word from the layout, each
// reported by the names of its part and of what holds it.
#[test]
fn a_views_problems_are_reported_by_name() {
    let renderer = renderer();
    let found = |part: Part<'static, ()>| {
        stages(Vec::<Part<'static, ()>>::new(), part)
            .problems(&renderer, Size::new(700.0, 500.0))
            .into_iter()
            .map(|problem| (problem.part, problem.holder, problem.mistake))
            .collect::<Vec<_>>()
    };
    let at_floor = |part: &str, holder: &str| {
        vec![(
            part.to_owned(),
            holder.to_owned(),
            Mistake::ScrollerAtItsFloor,
        )]
    };
    let body = || -> Part<'static, ()> { scroller(block(300.0, 900.0)).named("body") };
    // A page with none.
    assert_eq!(
        found(column(Kind::GroupSeparate, [block(200.0, 40.0).into(), body()]).named("page")),
        []
    );
    // A scroller in a wrap.
    assert_eq!(
        found(
            column(
                Kind::GroupSeparate,
                [wrap(Kind::GroupSeparate, [block(80.0, 30.0).into(), body()]).named("chips")]
            )
            .named("page")
        ),
        at_floor("page/chips/body", "page/chips")
    );
    // A scroller in a scroller that scrolls the same way.
    assert_eq!(
        found(
            column(
                Kind::GroupSeparate,
                [scroller(
                    column(Kind::GroupSeparate, [block(200.0, 40.0).into(), body()]).named("inner")
                )
                .named("outer")]
            )
            .named("page")
        ),
        at_floor("page/outer/inner/body", "page/outer/inner")
    );
    // An own root with an empty last stage: "the chips, or nothing".
    let none = || -> Part<'static, ()> { row(Kind::GroupSeparate, []) };
    let chips = || -> Part<'static, ()> { row(Kind::GroupSeparate, [block(300.0, 10.0).into()]) };
    let empty = found(
        column(
            Kind::GroupSeparate,
            [
                block(50.0, 10.0).into(),
                own_root([chips()], none()).named("chips"),
            ],
        )
        .named("page"),
    );
    assert!(
        empty.contains(&(
            "page/chips".to_owned(),
            "page".to_owned(),
            Mistake::EmptyStage { stage: 1 }
        )),
        "{empty:?}"
    );
    // A cap below what a container's parts can be.
    assert_eq!(
        found(
            column(
                Kind::GroupSeparate,
                [row(Kind::GroupRelated, [block(300.0, 20.0).into()])
                    .caps_at(measure::LABEL)
                    .named("capped")]
            )
            .named("page")
        ),
        [(
            "page/capped".to_owned(),
            "page".to_owned(),
            Mistake::CapBelowTheLeastWidth {
                cap: 160.0,
                least: 300.0
            }
        )]
    );
    // A cap a component comes down to is no problem.
    assert_eq!(
        found(column(
            Kind::GroupSeparate,
            [Label::new(LONG).one_line().caps_at(measure::LABEL)]
        )),
        []
    );
    // The sentence an application's test prints.
    let said = stages(
        Vec::<Part<'static, ()>>::new(),
        column(
            Kind::GroupSeparate,
            [wrap(Kind::GroupSeparate, [body()]).named("chips")],
        ),
    )
    .problems(&renderer, Size::new(700.0, 500.0))
    .iter()
    .map(ToString::to_string)
    .collect::<Vec<_>>();
    assert_eq!(
        said,
        ["stage 0: the scroller `chips/body` in `chips` is left at its floor"]
    );
}

// A range that ends below its floor is refused when it is laid out, and
// the view's problems say which scroller it is, by name, in any room.
#[test]
fn a_range_that_ends_below_its_floor_is_reported_by_name() {
    let renderer = renderer();
    let line = Extent::lines(1).pixels();
    let page = |from: u16, to: u16| {
        stages(
            Vec::<Part<'static, ()>>::new(),
            column(
                Kind::GroupSeparate,
                [
                    block(200.0, 40.0).into(),
                    scroller(block(300.0, 200.0))
                        .ranges_from(Extent::lines(from))
                        .up_to(Extent::lines(to))
                        .named("draft"),
                ],
            )
            .named("composer"),
        )
    };
    for room in [Size::new(700.0, 500.0), Size::new(360.0, 180.0)] {
        let found = page(12, 2).problems(&renderer, room);
        assert_eq!(
            found
                .iter()
                .map(|problem| (
                    problem.part.as_str(),
                    problem.holder.as_str(),
                    problem.mistake
                ))
                .collect::<Vec<_>>(),
            // The scroller, and what follows from it: its stage has no
            // plan in any room, and the view shows nothing.
            [
                (
                    "composer/draft",
                    "composer",
                    Mistake::RangeEndsBelowItsFloor {
                        from: 12.0 * line,
                        up_to: 2.0 * line
                    }
                ),
                (
                    "composer",
                    "",
                    Mistake::DoesNotFit {
                        shown: ShownInstead::Nothing
                    }
                )
            ],
            "in {room:?}"
        );
    }
    assert_eq!(page(2, 12).problems(&renderer, Size::new(700.0, 500.0)), []);
}

// "Row, top aligned": each part at the top of the line, in the kind's
// inset and gap as a row's are. A row centres its parts on the line.
#[test]
fn a_top_aligned_row_puts_each_part_at_the_top_of_its_line() {
    let pair = || [block(50.0, 20.0).named("a"), block(30.0, 80.0).named("b")];
    for kind in [Kind::GroupSeparate, Kind::Card] {
        let (inset, gap) = (kind.inset().left, kind.gap());
        let top = boxes(&row_top_aligned(kind, pair()), 600.0);
        assert_eq!(
            named(&top, "a"),
            Rectangle::new((inset, inset).into(), Size::new(50.0, 20.0))
        );
        assert_eq!(
            named(&top, "b"),
            Rectangle::new((inset + 50.0 + gap, inset).into(), Size::new(30.0, 80.0))
        );
        let centred = boxes(&row(kind, pair()), 600.0);
        assert_eq!(named(&centred, "a").y, inset + 30.0);
        assert_eq!(named(&centred, "a").x, inset);
        assert_eq!(named(&centred, "b"), named(&top, "b"));
    }
    // It grows and ranges with its parts, as a row does.
    let grower = row_top_aligned(
        Kind::GroupSeparate,
        [
            block(50.0, 20.0).grows().named("a"),
            block(30.0, 80.0).named("b"),
        ],
    );
    let found = boxes(&grower, 600.0);
    assert_eq!(
        named(&found, "a").width,
        600.0 - Kind::GroupSeparate.gap() - 30.0
    );
    assert_eq!(named(&found, "a").y, 0.0);
}

/// A part that grows from 50 to its cap, the label measure (160).
fn capped(name: &'static str) -> Part<'static, ()> {
    block(50.0, 20.0)
        .grows()
        .caps_at(measure::LABEL)
        .named(name)
}

// Without the word a part at its cap stands at the start of the room left
// over: at the left of a column, and in a row whose growers are all at
// their caps the parts are packed from the left, the room after them.
#[test]
fn without_the_word_a_part_at_its_cap_stands_at_the_start() {
    let cap = measure::LABEL.pixels();
    let gap = Kind::GroupSeparate.gap();
    let across = boxes(&column(Kind::GroupSeparate, [capped("a")]), 900.0);
    assert_eq!(
        named(&across, "a"),
        Rectangle::new((0.0, 0.0).into(), Size::new(cap, 20.0))
    );
    let along = boxes(&row(Kind::GroupSeparate, [capped("a"), capped("b")]), 900.0);
    assert_eq!((named(&along, "a").x, named(&along, "a").width), (0.0, cap));
    assert_eq!(
        (named(&along, "b").x, named(&along, "b").width),
        (cap + gap, cap)
    );
    assert_eq!(named(&boxes(&capped("a"), 900.0), "a").x, 0.0);
}

// "Caps at the measure, centred": a centred part stands in the middle of
// the width left over round it. The sums are the specification's: one part
// capped at 160 in 900 starts at (900 - 160) / 2 = 370, and the kind's
// inset does not change that, since a kind's inset is the same at both
// sides: in a card, 16 + (900 - 32 - 160) / 2 = 370 again.
//
// Every box here is also checked to be drawn where it is planned
// (`part_boxes`).
#[test]
fn a_centred_part_stands_in_the_middle_of_the_room_left_over() {
    let cap = measure::LABEL.pixels();
    assert_eq!(cap, 160.0);
    let x_of = |part: &Part<'static, ()>, name: &str| named(&boxes(part, 900.0), name).x;
    let widths = |part: &Part<'static, ()>, name: &str| named(&boxes(part, 900.0), name).width;

    // In a column, each part by itself; and a kind with an inset.
    for kind in [Kind::GroupSeparate, Kind::Page, Kind::Card] {
        let part = column(
            kind,
            [
                capped("a").centred(),
                capped("b"),
                block(100.0, 20.0).centred().named("c"),
            ],
        )
        .named("column");
        assert_eq!(x_of(&part, "column/a"), 370.0, "{kind:?}");
        assert_eq!(x_of(&part, "column/b"), kind.inset().left, "{kind:?}");
        assert_eq!(x_of(&part, "column/c"), 400.0, "{kind:?}");
        // The column keeps the room: it is as wide as it was given.
        assert_eq!(widths(&part, "column"), 900.0);
    }

    // In a row, the parts together. Two columns at their caps: together
    // in the middle, the row's gap between them.
    let gap = Kind::GroupSeparate.gap();
    let rail = |name: &'static str| block(12.0, 20.0).named(name);
    let two = row(
        Kind::GroupSeparate,
        [capped("a").centred(), capped("b").centred()],
    )
    .named("row");
    let before = (900.0 - cap - gap - cap) / 2.0;
    assert_eq!(
        (x_of(&two, "row/a"), x_of(&two, "row/b")),
        (before, before + cap + gap)
    );
    assert_eq!(widths(&two, "row"), 900.0);
    // A column and a rail: the column in the middle of what the rail
    // leaves, the rail at the end.
    let railed = row(Kind::GroupSeparate, [capped("a").centred(), rail("rail")]);
    assert_eq!(
        (x_of(&railed, "a"), x_of(&railed, "rail")),
        ((900.0 - cap - gap - 12.0) / 2.0, 900.0 - 12.0)
    );
    // Between two fixed parts: one at the start, one at the end.
    let between = row(
        Kind::GroupSeparate,
        [rail("first"), capped("a").centred(), rail("last")],
    );
    assert_eq!(
        (
            x_of(&between, "first"),
            x_of(&between, "a"),
            x_of(&between, "last")
        ),
        (0.0, 370.0, 900.0 - 12.0)
    );
    // In a top-aligned row and in a wrap, as in a row.
    let top = row_top_aligned(Kind::GroupSeparate, [capped("a").centred()]);
    assert_eq!(x_of(&top, "a"), 370.0);
    let wrapped = wrap(Kind::GroupSeparate, [capped("a").centred()]);
    assert_eq!(x_of(&wrapped, "a"), 370.0);

    // As the one part of a frame, of a scroller, and of a stage.
    let framed = frame(Kind::Card, capped("a").centred()).named("card");
    assert_eq!(x_of(&framed, "card/a"), 370.0);
    assert_eq!(widths(&framed, "card"), 900.0);
    // A card round a part that does not grow does not grow itself, and
    // takes the room all the same: it has a part to place in it.
    let framed = frame(Kind::Card, block(100.0, 20.0).centred().named("c")).named("card");
    assert_eq!(x_of(&framed, "card/c"), 400.0);
    assert_eq!(widths(&framed, "card"), 900.0);
    let scrolled: Part<'static, ()> = scroller(capped("a").centred()).named("scroller");
    assert_eq!(x_of(&scrolled, "scroller/a"), 370.0);
    assert_eq!(x_of(&capped("a").centred(), "a"), 370.0);
    // As a stage of a view: planned at 370 and 160 wide, and laid out
    // there. What is laid out is the leaf's own view, at the corner of
    // its box and as wide as it comes out, which is 50.
    let room = Size::new(900.0, 500.0);
    let view = || stages(Vec::<Part<'static, ()>>::new(), capped("a").centred());
    let shown = view().shown(&renderer(), room);
    assert_eq!(shown.stage(), Some(0));
    let planned = named(&shown.boxes(), "a");
    assert_eq!((planned.x, planned.width), (370.0, 160.0));
    let drawn = drawn_in(view(), &renderer(), room);
    assert!(
        drawn
            .iter()
            .any(|drawn| drawn.x == 370.0 && drawn.width == 50.0),
        "{drawn:?}"
    );

    // In a card and as a stage of an own root it is laid out where it was
    // planned too: these two place their one part themselves. Its view
    // again, at the corner of its box.
    let held: [Part<'static, ()>; 2] = [
        frame(Kind::Card, capped("a").centred()),
        own_root(Vec::<Part<'static, ()>>::new(), capped("a").centred()),
    ];
    for held in held {
        let view = stages(Vec::<Part<'static, ()>>::new(), held);
        let drawn = drawn_in(view, &renderer(), room);
        assert!(
            drawn
                .iter()
                .any(|drawn| drawn.x == 370.0 && drawn.width == 50.0),
            "{drawn:?}"
        );
    }

    // An odd pixel is split in halves, as a row splits it when it centres
    // a part on its height: positions are not rounded.
    let odd = column(Kind::GroupSeparate, [capped("a").centred()]);
    assert_eq!(named(&boxes(&odd, 901.0), "a").x, 370.5);
}

// The word means the same where the part is a stage of an own root as
// where it is a stage of a view: it stands in the middle of the width the
// own root is given, whichever stage is chosen. Here the own root is
// alone, in a column, and in a card, in 900; then in a room where only
// its last stage fits, which is centred too.
#[test]
fn a_centred_stage_of_an_own_root_stands_in_the_middle() {
    let own = || -> Part<'static, ()> {
        own_root(
            [capped("a").centred()],
            block(40.0, 20.0).centred().named("b"),
        )
        .named("own")
    };
    let x_of = |part: &Part<'static, ()>, room: f32, name: &str| named(&boxes(part, room), name).x;
    assert_eq!(x_of(&own(), 900.0, "own/a"), 370.0);
    let held = column(Kind::GroupSeparate, [own()]);
    assert_eq!(x_of(&held, 900.0, "own/a"), 370.0);
    assert_eq!(named(&boxes(&held, 900.0), "own").width, 900.0);
    let framed = frame(Kind::Card, own()).named("card");
    assert_eq!(x_of(&framed, 900.0, "card/own/a"), 370.0);
    // The first stage is 50 at least; in 46 the last is chosen, 40 wide.
    assert_eq!(x_of(&own(), 46.0, "own/b"), 3.0);
    // Without the word the stage starts at the own root's start.
    let plain: Part<'static, ()> =
        own_root([capped("a")], block(40.0, 20.0).named("b")).named("own");
    assert_eq!(x_of(&plain, 900.0, "own/a"), 0.0);
    let view = stages(Vec::<Part<'static, ()>>::new(), own());
    assert_eq!(problems_in(&view, Size::new(900.0, 500.0)), []);
}

// The word changes nothing where no room is left over: while a part that
// grows is below its cap, in a holder that does not grow, and in a room
// no wider than the part. None of these is a mistake, and the view's
// problems say nothing.
#[test]
fn the_word_changes_nothing_where_no_room_is_left_over() {
    let renderer = renderer();
    let gap = Kind::GroupSeparate.gap();
    // A grower below its cap takes the room.
    let filled = |centred: bool| {
        let a = if centred {
            capped("a").centred()
        } else {
            capped("a")
        };
        row(
            Kind::GroupSeparate,
            [a, block(50.0, 20.0).grows().named("b")],
        )
    };
    assert_eq!(boxes(&filled(true), 900.0), boxes(&filled(false), 900.0));
    assert_eq!(named(&boxes(&filled(true), 900.0), "b").x, 160.0 + gap);
    // A row of fixed parts in a column is as wide as its parts: the room
    // is the column's, and the row's centred part has none round it.
    let fixed = column(
        Kind::GroupSeparate,
        [row(
            Kind::GroupSeparate,
            [
                block(50.0, 20.0).centred().named("a"),
                block(50.0, 20.0).named("b"),
            ],
        )
        .named("row")],
    );
    let found = boxes(&fixed, 900.0);
    assert_eq!(
        (named(&found, "row/a").x, named(&found, "row").width),
        (0.0, 100.0 + gap)
    );
    // A room narrower than the cap.
    let narrow = column(Kind::GroupSeparate, [capped("a").centred()]);
    assert_eq!(
        named(&boxes(&narrow, 120.0), "a"),
        Rectangle::new((0.0, 0.0).into(), Size::new(120.0, 20.0))
    );
    for (part, width) in [
        (filled(true), 900.0),
        (fixed, 900.0),
        (narrow.clone(), 900.0),
        (narrow, 120.0),
    ] {
        assert_eq!(
            stages(Vec::<Part<'static, ()>>::new(), part)
                .problems(&renderer, Size::new(width, 500.0)),
            []
        );
    }
}

// An own root's list is its component's, and its content the caller's: a
// stage of it that this content never uses is not reported for the view.
#[test]
fn an_own_roots_unused_stage_is_not_the_views_mistake() {
    let renderer = renderer();
    let part: Part<'static, ()> = own_root(
        [Part::from(block(300.0, 100.0))],
        Part::from(block(300.0, 100.0)),
    )
    .named("pair");
    assert_eq!(
        stages(Vec::<Part<'static, ()>>::new(), part).problems(&renderer, Size::new(700.0, 500.0)),
        []
    );
}

/// A scroller of the layout module whose content, a row of one block 300
/// wide, is not known to its plan: it says it can be 50 wide. Its content
/// is shown by the layout module's own view of a part (`Child::view`),
/// which lays out nothing in a room the part does not fit.
fn unplanned_scroller() -> Part<'static, ()> {
    let content: layout::Child<'static, ()> =
        row(Kind::GroupRelated, [block(300.0, 900.0).named("content")]).into();
    part::unconverted(
        layout::scroll_child_with_minimum(
            move |level| {
                cosmic::iced::widget::scrollable(content.view(level))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
            },
            |_, _| Size::new(50.0, 20.0),
        )
        .grow(1.0)
        .grow_height(1.0),
    )
}

/// What `view` shows in `room`: its stage, whether it is scrolled, and
/// what a window lays out of it.
fn shown(view: View<'static, ()>, room: Size) -> (Option<usize>, bool, Vec<Rectangle>) {
    let shown = view.shown(&renderer(), room);
    (
        shown.stage(),
        shown.scrolled(),
        drawn_in(view, &renderer(), room),
    )
}

/// The view's problems in `room`, as (stage, part, holder, mistake).
fn problems_in(view: &View<'static, ()>, room: Size) -> Vec<(usize, String, String, Mistake)> {
    view.problems(&renderer(), room)
        .into_iter()
        .map(|problem| (problem.stage, problem.part, problem.holder, problem.mistake))
        .collect()
}

// A view is never blank. Where no stage fits the room, the last is laid
// out all the same: planned as wide and as high as it needs at least, and
// shown in a scroller as large as the view's room, which scrolls both
// ways. The view's problems name what does not fit.
#[test]
fn a_view_whose_every_stage_is_too_large_shows_its_last_in_a_scroller() {
    let gap = Kind::GroupSeparate.gap();
    let view = || {
        stages(
            [block(400.0, 50.0).named("wide")],
            column(
                Kind::GroupSeparate,
                [block(300.0, 50.0).named("a"), block(200.0, 20.0).named("b")],
            )
            .named("narrow"),
        )
    };
    let whole = Size::new(300.0, 50.0 + gap + 20.0);
    // A room it fits: the last stage, not scrolled, and no problem.
    let (stage, scrolled, drawn) = shown(view(), Size::new(300.0, 600.0));
    assert_eq!((stage, scrolled), (Some(1), false));
    assert_eq!(drawn[0].size(), Size::new(300.0, 600.0));
    assert_eq!(problems_in(&view(), Size::new(300.0, 600.0)), []);
    // Too narrow, too low, and both, down to one pixel: the last stage
    // whole, at its least size along each way it does not fit, in a view
    // as large as its room. What scrolls is the room the stage was
    // planned in, with the stage in it.
    for room in [
        Size::new(250.0, 600.0),
        Size::new(300.0, 60.0),
        Size::new(250.0, 60.0),
        Size::new(1.0, 1.0),
    ] {
        let (stage, scrolled, drawn) = shown(view(), room);
        assert_eq!((stage, scrolled), (Some(1), true), "{room:?}");
        assert_eq!(drawn[0].size(), room, "{room:?}");
        let planned_in = Size::new(room.width.max(whole.width), room.height.max(whole.height));
        assert_eq!(
            view().shown(&renderer(), room).planned_in(),
            Some(planned_in),
            "{room:?}"
        );
        assert!(
            drawn.iter().any(|drawn| drawn.size() == planned_in),
            "{room:?}: {drawn:?}"
        );
        assert!(drawn.iter().any(|drawn| drawn.size() == whole), "{room:?}");
        for part in [Size::new(300.0, 50.0), Size::new(200.0, 20.0)] {
            assert!(drawn.iter().any(|drawn| drawn.size() == part), "{room:?}");
        }
    }
    // What does not fit is named. It is the stage, by its number and its
    // name, where the stage as a whole can be no narrower or no lower
    // than it is: the engine finds that before it comes to any part.
    assert_eq!(
        problems_in(&view(), Size::new(250.0, 600.0)),
        [(
            1,
            "narrow".to_owned(),
            String::new(),
            Mistake::DoesNotFit {
                shown: ShownInstead::Scrolled
            }
        )]
    );
    let too_low = view().problems(&renderer(), Size::new(300.0, 60.0));
    assert_eq!(
        too_low.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["stage 1: `narrow` in the stage does not fit: the stage is shown in a scroller"]
    );
}

// Which stage a view shows is decided by the plans alone. A component of
// the layout module in a leaf, whose own view lays out nothing in a room
// its content does not fit (`Child::view`), is planned by what it says of
// itself, 50 wide: its stage fits a room 100 wide and is the stage shown,
// before the last stage as when it is the last, and nothing is scrolled.
// The component is blank there (its content, 300 wide, is not laid out),
// and no problem says so: what a component does inside its own view is
// not in any plan of the view.
#[test]
fn a_stage_is_chosen_by_its_plan_whatever_a_component_lays_out_inside_its_view() {
    let page = || column(Kind::GroupSeparate, [unplanned_scroller().named("list")]).named("page");
    let before = || stages([page()], block(40.0, 20.0).named("small"));
    let only = || stages(Vec::<Part<'static, ()>>::new(), page());
    let content = Size::new(300.0, 900.0);
    for (what, view) in [
        ("before the last", &before as &dyn Fn() -> View<'static, ()>),
        ("the last", &only),
    ] {
        // Wide enough: the stage, with the component's content laid out.
        let (stage, scrolled, drawn) = shown(view(), Size::new(300.0, 500.0));
        assert_eq!((stage, scrolled), (Some(0), false), "{what}");
        assert!(drawn.iter().any(|drawn| drawn.size() == content), "{what}");
        assert_eq!(problems_in(&view(), Size::new(300.0, 500.0)), [], "{what}");
        // Narrower: the same stage, the component 100 wide and blank.
        let room = Size::new(100.0, 500.0);
        let (stage, scrolled, drawn) = shown(view(), room);
        assert_eq!((stage, scrolled), (Some(0), false), "{what}");
        assert!(drawn.iter().any(|drawn| drawn.size() == room), "{what}");
        assert!(!drawn.iter().any(|drawn| drawn.size() == content), "{what}");
        let shown = view().shown(&renderer(), room);
        assert_eq!(
            (shown.refused(), shown.faults()),
            (&[][..], &[][..]),
            "{what}"
        );
        assert_eq!(problems_in(&view(), room), [], "{what}");
    }
}

// One value says everything about what a view showed in a room, and it is
// the account the layout made of itself (`View::shown`): the stage, its
// level, the plan it was rendered from, the room that plan was made in and
// where the stage stands in it, whether the stage is scrolled, every stage
// that has no plan in the room with why, what was not as planned, and the
// named parts' boxes.
#[test]
fn what_a_view_showed_is_one_value() {
    use crate::layout::AllocationError;
    let renderer = renderer();
    let gap = Kind::GroupSeparate.gap();
    let view = || -> View<'static, ()> {
        stages(
            [block(400.0, 50.0).named("wide").at(Level::Preferred)],
            column(
                Kind::GroupSeparate,
                [block(300.0, 50.0).named("a"), block(200.0, 20.0).named("b")],
            )
            .named("narrow")
            .at(Level::Mild),
        )
    };
    let least = Size::new(300.0, 50.0 + gap + 20.0);
    // Why a stage has no plan: what it needs and what there was.
    let no_plan = |refused: &Refused| (refused.stage, refused.why.error());
    let too_narrow = |required: f32, available: f32| AllocationError::NoFit {
        required,
        available,
    };

    // The first stage fits: shown whole, planned in the room.
    let room = Size::new(500.0, 600.0);
    let shown = view().shown(&renderer, room);
    assert_eq!(
        (shown.stage(), shown.level(), shown.scrolled()),
        (Some(0), Some(Level::Preferred), false)
    );
    assert_eq!(shown.room(), room);
    assert_eq!(shown.planned_in(), Some(room));
    assert_eq!(shown.position(), Some(cosmic::iced::Point::ORIGIN));
    assert_eq!(shown.faults(), []);
    assert_eq!(
        shown.plan().map(|plan| plan.size),
        Some(Size::new(400.0, 50.0))
    );
    assert_eq!(shown.refused(), []);
    assert_eq!(
        shown.boxes(),
        [(
            "wide".to_owned(),
            Rectangle::new(cosmic::iced::Point::ORIGIN, Size::new(400.0, 50.0))
        )]
    );

    // The first stage gives way, and the account says why. The last is
    // shown whole, at its own level.
    let room = Size::new(350.0, 600.0);
    let shown = view().shown(&renderer, room);
    assert_eq!(
        (shown.stage(), shown.level(), shown.scrolled()),
        (Some(1), Some(Level::Mild), false)
    );
    assert_eq!(shown.planned_in(), Some(room));
    assert_eq!(
        shown.refused().iter().map(no_plan).collect::<Vec<_>>(),
        [(0, too_narrow(400.0, 350.0))]
    );
    assert_eq!(
        shown.refused()[0].why.dimension(),
        Some(household_layout::Dimension::Width)
    );
    assert_eq!(named(&shown.boxes(), "narrow/b").y, 50.0 + gap);

    // No stage fits. The last is shown scrolled: it is among the stages
    // with no plan in the room, and it was planned in the room made as
    // large as it needs at least, which is where its boxes are.
    let room = Size::new(250.0, 60.0);
    let shown = view().shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(1), true));
    assert_eq!((shown.room(), shown.planned_in()), (room, Some(least)));
    assert_eq!(shown.plan().map(|plan| plan.size), Some(least));
    assert_eq!(
        shown.refused().iter().map(no_plan).collect::<Vec<_>>(),
        [(0, too_narrow(400.0, 250.0)), (1, too_narrow(300.0, 250.0))]
    );
    assert_eq!(
        named(&shown.boxes(), "narrow/a").size(),
        Size::new(300.0, 50.0)
    );

    // A centred stage narrower than its room stands in the middle of the
    // room's width, and its boxes are measured from the room's corner.
    let centred: View<'static, ()> = stages(
        Vec::<Part<'static, ()>>::new(),
        block(40.0, 20.0).centred().named("small"),
    );
    let centred = centred.shown(&renderer, Size::new(100.0, 500.0));
    assert_eq!(
        centred.position(),
        Some(cosmic::iced::Point::new(30.0, 0.0))
    );
    assert_eq!(
        centred.plan().map(|plan| plan.size),
        Some(Size::new(40.0, 20.0))
    );
    assert_eq!(
        centred.boxes(),
        [(
            "small".to_owned(),
            Rectangle::new(cosmic::iced::Point::new(30.0, 0.0), Size::new(40.0, 20.0))
        )]
    );

    // Nothing shown: no stage, no plan, no boxes, and nothing scrolled.
    let nothing = stages(
        Vec::<Part<'static, ()>>::new(),
        column(
            Kind::GroupRelated,
            [scroller(block(50.0, 900.0))
                .ranges_from(Extent::lines(5))
                .up_to(Extent::lines(2))
                .named("notes")],
        )
        .named("page"),
    )
    .shown(&renderer, Size::new(300.0, 400.0));
    assert_eq!(
        (nothing.stage(), nothing.level(), nothing.scrolled()),
        (None, None, false)
    );
    assert!(nothing.plan().is_none());
    assert_eq!((nothing.planned_in(), nothing.position()), (None, None));
    assert_eq!(nothing.boxes(), []);
    assert_eq!(nothing.refused().len(), 1);
}

// An own root whose stages all fail shows its last: the view's last stage
// is laid out as wide as it needs at least, which is as wide as the own
// root's last stage needs, and the own root chooses that stage there.
#[test]
fn an_own_root_whose_stages_all_fail_shows_its_last() {
    let pair = || -> Part<'static, ()> {
        own_root(
            [Part::from(block(400.0, 20.0))],
            Part::from(block(300.0, 24.0)),
        )
        .named("pair")
    };
    let view = || {
        stages(
            Vec::<Part<'static, ()>>::new(),
            column(Kind::GroupSeparate, [pair()]).named("page"),
        )
    };
    let (stage, scrolled, drawn) = shown(view(), Size::new(200.0, 500.0));
    assert_eq!((stage, scrolled), (Some(0), true));
    assert!(
        drawn
            .iter()
            .any(|drawn| drawn.size() == Size::new(300.0, 24.0))
    );
    assert!(!drawn.iter().any(|drawn| drawn.width == 400.0));
    assert_eq!(
        problems_in(&view(), Size::new(200.0, 500.0)),
        [(
            0,
            "page".to_owned(),
            String::new(),
            Mistake::DoesNotFit {
                shown: ShownInstead::Scrolled
            }
        )]
    );
    // A part's own view put straight into an application's widgets,
    // outside any stage, is the layout module's view of a part: it lays
    // out nothing in a room the part does not fit.
    let child: layout::Child<'static, ()> = pair().into();
    let mut direct = child.view(Level::Preferred);
    let mut tree = cosmic::iced::advanced::widget::Tree::new(direct.as_widget());
    let node = direct.as_widget_mut().layout(
        &mut tree,
        &renderer(),
        &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, Size::new(200.0, 500.0)),
    );
    assert_eq!(node.size(), Size::ZERO);
    let mut inside = Vec::new();
    drawn_boxes(&node, cosmic::iced::Vector::ZERO, &mut inside);
    assert!(
        !inside
            .iter()
            .any(|drawn| drawn.size() == Size::new(300.0, 24.0))
    );
}

// What measuring finds is the same in every room, so it is reported for
// every stage of a view and not only for the stage the room shows: a
// test that draws a view in one room finds a cap that does not hold, or
// an own root with an empty stage, in a stage that another room shows.
#[test]
fn what_measuring_finds_is_reported_for_every_stage() {
    let none = || -> Part<'static, ()> { row(Kind::GroupSeparate, []) };
    let chips = || -> Part<'static, ()> { row(Kind::GroupSeparate, [block(300.0, 10.0).into()]) };
    let view = || -> View<'static, ()> {
        stages(
            [
                block(100.0, 20.0).named("first"),
                row(Kind::GroupRelated, [block(300.0, 20.0).into()])
                    .caps_at(measure::LABEL)
                    .named("capped"),
            ],
            own_root([chips()], none()).named("chips"),
        )
    };
    // The first stage fits this room, and is the stage shown.
    let room = Size::new(500.0, 500.0);
    assert_eq!(view().shown(&renderer(), room).stage(), Some(0));
    assert_eq!(
        problems_in(&view(), room),
        [
            (
                1,
                "capped".to_owned(),
                String::new(),
                Mistake::CapBelowTheLeastWidth {
                    cap: 160.0,
                    least: 300.0
                }
            ),
            (
                2,
                "chips".to_owned(),
                String::new(),
                Mistake::EmptyStage { stage: 1 }
            )
        ]
    );
}

// The boxes read from what a view showed are those of the stage shown: a
// stage that gave way is in the account by its number and why, and its
// boxes are not given.
#[test]
fn the_boxes_are_those_of_the_stage_shown() {
    let renderer = renderer();
    let view: View<'static, ()> = stages(
        [column(Kind::GroupSeparate, [block(300.0, 20.0).named("wide")]).named("page")],
        block(40.0, 20.0).named("small"),
    );
    let shown = view.shown(&renderer, Size::new(100.0, 500.0));
    assert_eq!((shown.stage(), shown.scrolled()), (Some(1), false));
    assert_eq!(shown.refused().len(), 1);
    assert_eq!(
        shown.boxes(),
        [(
            "small".to_owned(),
            Rectangle::new(cosmic::iced::Point::ORIGIN, Size::new(40.0, 20.0))
        )]
    );
}

/// What the view says about `part`, read as an application's test reads
/// it: the part is named, shown alone in a room, and its words are taken
/// from what the view showed.
fn words_of(part: Part<'static, ()>) -> Words {
    let renderer = renderer();
    let shown = stages(Vec::<Part<'static, ()>>::new(), part.named("it"))
        .shown(&renderer, Size::new(900.0, 600.0));
    let found: Vec<Words> = shown
        .parts()
        .into_iter()
        .filter(|part| part.path == "it")
        .map(|part| part.words)
        .collect();
    assert_eq!(found.len(), 1, "{:?}", shown.refused());
    found[0]
}

// What a view says about a part is one value, and what a view showed
// gives it for every named part: what the part was made as, with its
// kind or its range; what was said about its width, with the floor as it
// was written (a measure by its name, or text units); its cap by the
// measure's name; and whether it is centred.
#[test]
fn the_words_a_part_was_given_are_one_value() {
    // A component has its own answer about its width, and no kind.
    assert_eq!(
        words_of(block(50.0, 10.0).into()),
        Words {
            made: Made::Component,
            width: Some(Width::Fixed),
            cap: None,
            centred: false,
            prefers_its_cap: false,
            wide: None,
            inside: Inside::default(),
        }
    );
    let label = words_of(Label::new(LONG).into());
    assert_eq!(
        label.width,
        Some(Width::Shrinks {
            floor: Extent::measure(measure::LABEL),
            grows: true
        })
    );
    // The floor is the measure that was named, and not its length.
    let floor = match label.width {
        Some(Width::Shrinks { floor, .. }) => floor.as_measure(),
        Some(Width::Fixed | Width::FixedAndGrows | Width::Grows) | None => None,
    };
    assert_eq!(floor.map(Measure::name), Some("LABEL"));
    assert_eq!(Extent::<Wide>::characters(7).as_measure(), None);

    // The view's words, each as it was written.
    let said = words_of(
        block(50.0, 10.0)
            .shrinks_to(Extent::characters(7))
            .grows()
            .caps_at(measure::LABEL)
            .centred(),
    );
    assert_eq!(
        said,
        Words {
            made: Made::Component,
            width: Some(Width::Shrinks {
                floor: Extent::characters(7),
                grows: true
            }),
            cap: Some(measure::LABEL),
            centred: true,
            prefers_its_cap: false,
            wide: None,
            inside: Inside::default(),
        }
    );
    assert_eq!(said.cap.map(Measure::name), Some("LABEL"));
    // A later word about squeezing replaces an earlier one, and growing
    // is added to either.
    assert_eq!(
        words_of(block(50.0, 10.0).grows().fixed()).width,
        Some(Width::Fixed)
    );
    assert_eq!(
        words_of(block(50.0, 10.0).fixed().grows()).width,
        Some(Width::FixedAndGrows)
    );

    // A container is made as its word says, in its kind's space.
    let one = || [block(50.0, 10.0).into()];
    let made = |arranged, kind| Made::Container { arranged, kind };
    assert_eq!(
        words_of(row(Kind::Sample, one())).made,
        made(Arranged::Row, Kind::Sample)
    );
    assert_eq!(
        words_of(row_top_aligned(Kind::GroupSeparate, one())).made,
        made(Arranged::RowTopAligned, Kind::GroupSeparate)
    );
    assert_eq!(
        words_of(column(Kind::Page, one())).made,
        made(Arranged::Column, Kind::Page)
    );
    assert_eq!(
        words_of(wrap(Kind::GroupRelated, one())).made,
        made(Arranged::Wrap, Kind::GroupRelated)
    );
    let framed = words_of(frame(Kind::InputCard, block(50.0, 10.0)));
    assert_eq!(framed.made, Made::Frame(Kind::InputCard));
    assert_eq!(
        (framed.made.kind(), framed.made.scrolls()),
        (Some(Kind::InputCard), None)
    );
    assert_eq!(words_of(block(50.0, 10.0).into()).made.kind(), None);

    // A scroller is made with its range: both ends, as they were written.
    let ranging = words_of(scroller(block(50.0, 10.0)).into());
    assert_eq!(
        ranging.made,
        Made::Scroller {
            from: Extent::lines(1),
            up_to: None
        }
    );
    assert_eq!(ranging.made.scrolls(), Some(Way::Down));
    assert_eq!(
        words_of(
            scroller(block(50.0, 10.0))
                .ranges_from(Extent::lines(3))
                .into()
        )
        .made,
        Made::Scroller {
            from: Extent::lines(3),
            up_to: None
        }
    );
    assert_eq!(
        words_of(
            scroller(block(50.0, 10.0))
                .ranges_from(Extent::lines(2))
                .up_to(Extent::lines(12))
                .into()
        )
        .made,
        Made::Scroller {
            from: Extent::lines(2),
            up_to: Some(Extent::lines(12))
        }
    );
    let strip = words_of(sideways(block(50.0, 10.0)).into());
    assert_eq!(
        (strip.made, strip.width),
        (
            Made::Sideways {
                from: Extent::em(2.0)
            },
            Some(Width::Grows)
        )
    );
    assert_eq!(strip.made.scrolls(), Some(Way::Sideways));
    assert_eq!(
        words_of(
            sideways(block(50.0, 10.0))
                .ranges_from(Extent::characters(12))
                .into()
        )
        .made,
        Made::Sideways {
            from: Extent::characters(12)
        }
    );

    // An own root, and a part that no word of the view layer made.
    let fixed = |width: f32| -> Part<'static, ()> { block(width, 10.0).into() };
    assert_eq!(
        words_of(own_root([fixed(50.0)], fixed(20.0))).made,
        Made::OwnRoot
    );
    let old = crate::layout::child(|_| widget::Space::new().width(40).height(10).into());
    assert_eq!(words_of(part::unconverted(old)), Words::default());
    // So has a part of a view that went into the layout module's parts
    // and is brought back: its words say what is said on it from then on.
    let lowered: crate::layout::Child<'static, ()> =
        block(50.0, 10.0).grows().caps_at(measure::LABEL).into();
    assert_eq!(words_of(part::unconverted(lowered)), Words::default());
    assert_eq!(Words::default().made, Made::Unconverted);
}

// What was written on a part and what the part does are told apart. A
// container the view told nothing has no word about its width, and it
// grows where a part in it grows and takes the height it is given where
// a part in it does: the value says what the parts in it do, and what
// follows for the part.
#[test]
fn the_words_say_what_was_written_and_what_the_part_does() {
    let grower = || [block(50.0, 10.0).grows()];
    let fixed = || [block(50.0, 10.0).into()];

    // Told nothing: it follows its parts.
    let follows = words_of(row(Kind::Sample, grower()));
    assert_eq!(follows.width, None);
    assert_eq!((follows.inside.grows, follows.grows()), (true, true));
    let still = words_of(row(Kind::Sample, fixed()));
    assert_eq!(still.width, None);
    assert_eq!((still.inside.grows, still.grows()), (false, false));
    // Told: the word decides, and what its parts do is still said.
    let stopped = words_of(row(Kind::Sample, grower()).fixed());
    assert_eq!(stopped.width, Some(Width::Fixed));
    assert_eq!((stopped.inside.grows, stopped.grows()), (true, false));
    let told = words_of(row(Kind::Sample, fixed()).grows());
    assert_eq!(told.width, Some(Width::Grows));
    assert_eq!((told.inside.grows, told.grows()), (false, true));
    // A floor leaves growing as it was, and writes that down.
    assert_eq!(
        words_of(row(Kind::Sample, grower()).shrinks_to(measure::LABEL)).width,
        Some(Width::Shrinks {
            floor: Extent::measure(measure::LABEL),
            grows: true
        })
    );
    // It goes up through every holder: a frame, a scroller, an own root.
    for holder in [
        frame(Kind::Card, row(Kind::Sample, grower())),
        scroller(row(Kind::Sample, grower())).into(),
        own_root([row(Kind::Sample, grower())], column(Kind::Sample, fixed())),
        column(Kind::Page, [frame(Kind::Card, row(Kind::Sample, grower()))]),
    ] {
        let words = words_of(holder);
        assert_eq!((words.width, words.grows()), (None, true), "{words:?}");
    }

    // In height. A scroller told no upper end takes the height it is
    // given; told one, it is as high as its content between its ends.
    let list = || scroller(column(Kind::Sample, fixed()));
    assert!(words_of(list().into()).takes_height());
    assert!(!words_of(list().up_to(Extent::lines(12)).into()).takes_height());
    // A holder takes height where a part in it does.
    for holder in [
        column(Kind::Page, [list().into()]),
        row(Kind::GroupSeparate, [list().into()]),
        row_top_aligned(Kind::GroupSeparate, [list().into()]),
        frame(Kind::Card, list()),
        own_root([list()], list()),
        column(Kind::Page, [frame(Kind::Card, list())]),
    ] {
        let words = words_of(holder);
        assert_eq!(
            (words.inside.ranges, words.takes_height()),
            (true, true),
            "{words:?}"
        );
    }
    // A wrap has no height to pass on, though a part in it ranges; and
    // nothing above it takes height for that part.
    let wrapped = words_of(wrap(Kind::GroupRelated, [list().into()]));
    assert_eq!(
        (wrapped.inside.ranges, wrapped.takes_height()),
        (true, false)
    );
    let above = words_of(column(
        Kind::Page,
        [wrap(Kind::GroupRelated, [list().into()])],
    ));
    assert_eq!((above.inside.ranges, above.takes_height()), (false, false));
    // Nor does a holder of a scroller that has an upper end, or of none.
    for holder in [
        column(Kind::Page, [list().up_to(Extent::lines(12)).into()]),
        column(Kind::Page, fixed()),
        column(Kind::Page, [sideways(block(50.0, 10.0)).into()]),
    ] {
        let words = words_of(holder);
        assert_eq!(
            (words.inside.ranges, words.takes_height()),
            (false, false),
            "{words:?}"
        );
    }
}

// The parts inside a scroller are given with their words too, by their
// name paths through the scroller.
#[test]
fn the_parts_inside_a_scroller_have_their_words() {
    let renderer = renderer();
    let view = stages(
        Vec::<Part<'static, ()>>::new(),
        scroller(
            column(
                Kind::Sample,
                [
                    block(50.0, 10.0).grows().named("first"),
                    sideways(row(Kind::Toolbar, [block(400.0, 10.0).named("tool")])).named("strip"),
                ],
            )
            .named("rows"),
        )
        .named("list"),
    );
    let shown = view.shown(&renderer, Size::new(300.0, 200.0));
    let found: Vec<(String, Made, Option<Width>)> = shown
        .parts()
        .into_iter()
        .map(|part| (part.path, part.words.made, part.words.width))
        .collect();
    assert_eq!(
        found,
        [
            (
                "list".to_owned(),
                Made::Scroller {
                    from: Extent::lines(1),
                    up_to: None
                },
                None
            ),
            (
                "list/rows".to_owned(),
                Made::Container {
                    arranged: Arranged::Column,
                    kind: Kind::Sample
                },
                None
            ),
            (
                "list/rows/first".to_owned(),
                Made::Component,
                Some(Width::FixedAndGrows)
            ),
            (
                "list/rows/strip".to_owned(),
                Made::Sideways {
                    from: Extent::em(2.0)
                },
                Some(Width::Grows)
            ),
            (
                "list/rows/strip/tool".to_owned(),
                Made::Component,
                Some(Width::Fixed)
            ),
        ]
    );
    // The boxes are the same parts' boxes, in the same order.
    assert_eq!(
        shown.boxes(),
        shown
            .parts()
            .into_iter()
            .map(|part| (part.path, part.bounds))
            .collect::<Vec<_>>()
    );
}

/// An own root of three stages, by the width it is given: a row of the
/// kind ListRow round a part 300 wide, a column of the kind Toolbar round
/// one 200 wide, and last a frame of the kind Card round one 20 wide.
fn reading() -> Part<'static, ()> {
    own_root(
        [
            row(Kind::Sample, [block(300.0, 10.0).named("wide")]),
            column(Kind::Toolbar, [block(200.0, 10.0).named("middle")]),
        ],
        frame(Kind::Card, block(20.0, 10.0).named("narrow")),
    )
}

// A part that is hidden at the level its stage is shown at is not among
// the parts the view showed: it has no box, and nothing in it was planned.
// A view has no word that hides a part; one made with the layout module's
// constructors can be hidden (`Child::hidden_when`). In a container the
// engine does not place it, so the plan has no node for it. As a stage's
// root, or as what a stage's root scrolls, it is the plan's own node,
// hidden, and the view leaves that node out.
#[test]
fn a_hidden_part_is_not_among_the_parts_a_view_showed() {
    let renderer = renderer();
    let gone = || {
        let child: crate::layout::Child<'static, ()> = block(50.0, 20.0).into_part().into();
        part::unconverted(child.hidden_when(|_| true)).named("gone")
    };
    let paths = |stage: Part<'static, ()>| -> Vec<String> {
        let view = stages(Vec::<Part<'static, ()>>::new(), stage);
        let shown = view.shown(&renderer, Size::new(300.0, 200.0));
        assert_eq!(shown.stage(), Some(0));
        shown.parts().into_iter().map(|part| part.path).collect()
    };
    let page = column(
        Kind::GroupSeparate,
        [block(50.0, 20.0).named("seen"), gone()],
    )
    .named("page");
    assert_eq!(paths(page), ["page", "page/seen"]);
    assert_eq!(paths(gone()), Vec::<String>::new());
    assert_eq!(paths(scroller(gone()).named("list")), Vec::<String>::new());
}

// What a view showed says, for every own root among its named parts, the
// stage that own root is in, from 0: the stage the plan records, which is
// the own root's own and not the view's. Any other part has none.
#[test]
fn what_a_view_showed_says_which_stage_each_own_root_is_in() {
    let renderer = renderer();
    let too_wide = || -> Part<'static, ()> { block(5000.0, 10.0).into() };
    // The view shows its second stage in every room here; a second own
    // root beside the first changes its stage at another width, and a
    // third is inside a scroller.
    let stages_in = |width: f32| {
        let other = own_root(
            [block(500.0, 10.0).named("big")],
            block(20.0, 10.0).into_part(),
        )
        .named("other");
        let page = column(
            Kind::GroupSeparate,
            [
                reading().named("reading"),
                other,
                scroller(reading().named("inner")).named("list"),
            ],
        )
        .named("page");
        let shown = stages([too_wide()], page).shown(&renderer, Size::new(width, 400.0));
        assert_eq!(shown.stage(), Some(1));
        shown
            .parts()
            .into_iter()
            .map(|part| (part.path, part.stage))
            .collect::<Vec<_>>()
    };
    let named = |path: &str, stage: Option<usize>| (path.to_owned(), stage);
    assert_eq!(
        stages_in(900.0),
        [
            named("page", None),
            named("page/reading", Some(0)),
            named("page/reading/wide", None),
            named("page/other", Some(0)),
            named("page/other/big", None),
            named("page/list", None),
            named("page/list/inner", Some(0)),
            named("page/list/inner/wide", None),
        ]
    );
    assert_eq!(
        stages_in(280.0),
        [
            named("page", None),
            named("page/reading", Some(1)),
            named("page/reading/middle", None),
            named("page/other", Some(1)),
            named("page/list", None),
            named("page/list/inner", Some(1)),
            named("page/list/inner/middle", None),
        ]
    );
    assert_eq!(
        stages_in(150.0),
        [
            named("page", None),
            named("page/reading", Some(2)),
            named("page/reading/narrow", None),
            named("page/other", Some(1)),
            named("page/list", None),
            named("page/list/inner", Some(2)),
            named("page/list/inner/narrow", None),
        ]
    );
}

// An own root has no space of its own: its box is the box of the stage it
// is in, and what a view showed says what that stage was made as. A part
// with a space of its own, and a component, show themselves.
#[test]
fn an_own_root_shows_the_stage_it_is_in() {
    let renderer = renderer();
    let shows_in = |part: Part<'static, ()>, width: f32| {
        let shown = stages(Vec::<Part<'static, ()>>::new(), part.named("it"))
            .shown(&renderer, Size::new(width, 400.0));
        shown
            .parts()
            .into_iter()
            .map(|part| (part.path, part.words.made, part.shows))
            .collect::<Vec<_>>()
    };
    let (in_a_row, in_a_column, in_a_frame) = (
        Made::Container {
            arranged: Arranged::Row,
            kind: Kind::Sample,
        },
        Made::Container {
            arranged: Arranged::Column,
            kind: Kind::Toolbar,
        },
        Made::Frame(Kind::Card),
    );
    for (width, stage, inner) in [
        (900.0, in_a_row, "it/wide"),
        (280.0, in_a_column, "it/middle"),
        (150.0, in_a_frame, "it/narrow"),
    ] {
        assert_eq!(
            shows_in(reading(), width),
            [
                ("it".to_owned(), Made::OwnRoot, stage),
                (inner.to_owned(), Made::Component, Made::Component),
            ],
            "{width}"
        );
    }
    // A row shows itself.
    assert_eq!(
        shows_in(row(Kind::Sample, [block(20.0, 10.0).into()]), 900.0),
        [("it".to_owned(), in_a_row, in_a_row)]
    );
    // An own root whose stage is an own root shows what that one shows:
    // the last stage of the outer one is the three stages above.
    let nested = || {
        own_root(
            [row(Kind::DenseRow, [block(600.0, 10.0).into()])],
            reading(),
        )
    };
    assert_eq!(
        shows_in(nested(), 900.0)[0].2,
        Made::Container {
            arranged: Arranged::Row,
            kind: Kind::DenseRow,
        }
    );
    assert_eq!(shows_in(nested(), 400.0)[0].2, in_a_row);
    assert_eq!(shows_in(nested(), 150.0)[0].2, in_a_frame);
    // A centred stage is the stage the own root holds, and is shown as any
    // other: nothing of the layout module stands between the two.
    let centred = own_root(
        Vec::<Part<'static, ()>>::new(),
        row(Kind::Sample, [block(20.0, 10.0).into()]).centred(),
    );
    assert_eq!(shows_in(centred, 900.0)[0].2, in_a_row);
}

// A scroller has no space of its own either: in a drawing the frame that
// scrolls and its content are one frame. So a scroller shows what it
// scrolls, and a strip likewise, whatever range it was given; and where
// that is an own root, or the scroller is an own root's stage, the one
// shows what the other does.
#[test]
fn a_scroller_shows_what_it_scrolls() {
    let renderer = renderer();
    let shows_in = |part: Part<'static, ()>, width: f32| {
        let shown = stages(Vec::<Part<'static, ()>>::new(), part.named("it"))
            .shown(&renderer, Size::new(width, 400.0));
        let found: Vec<Made> = shown
            .parts()
            .into_iter()
            .filter(|part| part.path == "it")
            .map(|part| part.shows)
            .collect();
        assert_eq!(found.len(), 1, "{:?}", shown.refused());
        found[0]
    };
    let page = Made::Container {
        arranged: Arranged::Column,
        kind: Kind::Page,
    };
    let toolbar = Made::Container {
        arranged: Arranged::Row,
        kind: Kind::Toolbar,
    };
    let long = || column(Kind::Page, [block(50.0, 900.0).named("long")]);
    assert_eq!(shows_in(scroller(long()).into(), 900.0), page);
    assert_eq!(
        shows_in(
            scroller(long())
                .ranges_from(Extent::lines(2))
                .up_to(Extent::lines(5))
                .into(),
            900.0
        ),
        page
    );
    let tools = || row(Kind::Toolbar, [block(2000.0, 10.0).named("tools")]);
    assert_eq!(shows_in(sideways(tools()).into(), 900.0), toolbar);
    // A scroller of a component shows a component, which has no kind.
    assert_eq!(
        shows_in(scroller(block(50.0, 900.0)).into(), 900.0),
        Made::Component
    );
    // A strip in a scroller: the frame that scrolls both ways and the row
    // in it are one frame.
    assert_eq!(shows_in(scroller(sideways(tools())).into(), 900.0), toolbar);

    // What it scrolls is an own root: the stage that one is in, at the
    // width the scroller gives it.
    for (width, stage) in [
        (
            900.0,
            Made::Container {
                arranged: Arranged::Row,
                kind: Kind::Sample,
            },
        ),
        (
            280.0,
            Made::Container {
                arranged: Arranged::Column,
                kind: Kind::Toolbar,
            },
        ),
        (150.0, Made::Frame(Kind::Card)),
    ] {
        assert_eq!(
            shows_in(scroller(reading()).into(), width),
            stage,
            "{width}"
        );
    }
    // The scroller is an own root's last stage.
    let own = || {
        own_root(
            [row(Kind::DenseRow, [block(600.0, 10.0).into()])],
            scroller(long()),
        )
    };
    assert_eq!(
        shows_in(own(), 900.0),
        Made::Container {
            arranged: Arranged::Row,
            kind: Kind::DenseRow,
        }
    );
    assert_eq!(shows_in(own(), 400.0), page);

    // A named part inside a scroller is given with what it shows, as one
    // outside is: here an own root that the scroller scrolls.
    let shown = stages(
        Vec::<Part<'static, ()>>::new(),
        scroller(column(Kind::Page, [reading().named("inner")])).named("it"),
    )
    .shown(&renderer, Size::new(280.0, 400.0));
    let inner: Vec<(Made, Made)> = shown
        .parts()
        .into_iter()
        .filter(|part| part.path == "it/inner")
        .map(|part| (part.words.made, part.shows))
        .collect();
    assert_eq!(
        inner,
        [(
            Made::OwnRoot,
            Made::Container {
                arranged: Arranged::Column,
                kind: Kind::Toolbar,
            }
        )]
    );
}

// A part is declared to the layout from its words, by one function: what
// the words say a part does is what the layout's part was told, for
// every part a view can write and every word said on it.
#[test]
fn a_part_is_declared_as_its_words_say() {
    type Make = Box<dyn Fn() -> Part<'static, ()>>;
    let fixed = |width: f32| -> Part<'static, ()> { block(width, 10.0).into() };
    let list = || scroller(column(Kind::Sample, [block(50.0, 10.0).grows()]));
    let made: Vec<Make> = vec![
        Box::new(|| block(50.0, 10.0).into()),
        Box::new(|| Label::new(LONG).into()),
        Box::new(|| Label::new(LONG).one_line().into()),
        Box::new(|| row(Kind::Sample, [block(50.0, 10.0).into()])),
        Box::new(|| row(Kind::Sample, [block(50.0, 10.0).grows()])),
        Box::new(|| row_top_aligned(Kind::GroupSeparate, [scroller(block(50.0, 10.0)).into()])),
        Box::new(move || column(Kind::Page, [list().into()])),
        Box::new(move || column(Kind::Page, [list().up_to(Extent::lines(12)).into()])),
        Box::new(move || wrap(Kind::GroupRelated, [list().into()])),
        Box::new(move || frame(Kind::Card, list())),
        Box::new(move || list().into()),
        Box::new(move || list().up_to(Extent::lines(12)).into()),
        Box::new(|| sideways(block(50.0, 10.0)).into()),
        Box::new(move || own_root([list()], list())),
        Box::new(move || own_root([fixed(50.0)], fixed(20.0))),
        Box::new(|| {
            part::unconverted(crate::layout::child(|_| {
                widget::Space::new().width(40).height(10).into()
            }))
        }),
    ];
    type Word = fn(Part<'static, ()>) -> Part<'static, ()>;
    let words: [Word; 10] = [
        |part| part,
        |part| part.fixed(),
        |part| part.grows(),
        |part| part.shrinks_to(measure::LABEL),
        |part| part.shrinks_to(Extent::characters(7)).grows(),
        |part| part.grows().fixed(),
        |part| part.fixed().grows(),
        |part| part.caps_at(measure::LABEL),
        |part| part.centred(),
        |part| part.grows().caps_at(measure::LABEL).centred(),
    ];
    for make in &made {
        for word in words {
            let part = word(make());
            let child: crate::layout::Child<'static, ()> = part.into();
            let (said, told) = (child.words(), child.sharing());
            assert_eq!(told.grow > 0.0, said.grows(), "{said:?} {told:?}");
            assert_eq!(
                told.grow_height > 0.0,
                said.takes_height(),
                "{said:?} {told:?}"
            );
            assert_eq!(
                told.weight == 0.0,
                matches!(said.width, Some(Width::Fixed | Width::FixedAndGrows)),
                "{said:?} {told:?}"
            );
            assert_eq!(
                told.cap,
                said.cap.map_or(f32::INFINITY, Measure::pixels),
                "{said:?} {told:?}"
            );
            assert_eq!(told.centred, said.centred, "{said:?} {told:?}");
        }
    }
}

// A name is its text, however it was made, for whatever finds it by equality
// or by a hash.
#[test]
fn a_name_is_its_text() {
    let written = Name::from("harbour");
    let made = Name::from("harbour".to_owned());
    assert_eq!(written, made);
    assert_ne!(made, Name::from("tides"));
    let names = std::collections::HashSet::from([written]);
    assert!(names.contains(&made));
}

// A part that was told its width has it whatever is in it, a scroller too, and
// whatever room there is beside it.
#[test]
fn a_part_told_how_wide_it_is_has_that_width() {
    let measure = measures::SEARCH;
    for inside in [10.0, measure.pixels()] {
        for room in [300.0, 900.0] {
            let content = || column(Kind::RowList, [block(inside, 20.0).into()]);
            let view: Part<'_, ()> = row(
                Kind::RowList,
                [
                    scroller(content()).wide(measure).named("scroller"),
                    frame(Kind::RowList, content()).wide(measure).named("frame"),
                    block(20.0, 20.0).grows(),
                ],
            );
            let bar = ("scroller", 4.0);
            let found = boxes_with_a_bar(&view, (2.0 * room, 100.0), bar);
            for name in ["scroller", "frame"] {
                assert_eq!(named(&found, name).width, measure.pixels(), "{name}");
            }
        }
    }
}

// A control that shows no words of its own is reported where nothing calls it
// anything, and an icon alone where its name is empty. A name said on the part,
// or on one round it, is a name; an empty one is none.
#[test]
fn a_control_with_no_name_is_a_mistake() {
    use super::choice::numbered;
    let controls = || -> Vec<Part<'static, ()>> {
        vec![
            Switch::new(true, |_| ()).into(),
            Dropdown::new(numbered(["Oak", "Pine"]), &0, |_| ()).into(),
            Segments::new(numbered(["Oak", "Pine"]), &0, |_| ()).into(),
            Slider::new(0..=4, 1, 2, |_| ()).into(),
        ]
    };
    let no_name = |part: Part<'static, ()>| {
        let found = mistakes_in(part);
        found
            .iter()
            .filter(|(_, mistake)| *mistake == Mistake::ControlWithNoName)
            .count()
    };
    for (at, control) in controls().into_iter().enumerate() {
        let inside = |control| column(Kind::GroupRelated, [control]);
        assert_eq!(no_name(control.clone()), 1, "{at}");
        assert_eq!(no_name(control.clone().called(" ")), 1, "{at}");
        assert_eq!(no_name(control.clone().called("Trees")), 0, "{at}");
        assert_eq!(no_name(inside(control.clone()).called("Trees")), 0, "{at}");
        // A name is for the part it was said on, and not for one beside it
        let beside = Switch::new(true, |_| ()).called("Trees");
        assert_eq!(
            no_name(column(Kind::GroupRelated, [beside, control.clone()])),
            1
        );
        let row = crate::settings::SettingRow::new("Trees", control.clone());
        let section = |row| crate::settings::SettingsSection::new("a", "A").rows([("b", row)]);
        assert_eq!(no_name(section(row).into()), 0, "{at}");
        let row = crate::settings::SettingRow::new("", control);
        assert_eq!(no_name(section(row).into()), 1, "{at}");
    }
    let icon = || cosmic::widget::icon::from_name("view-pin-symbolic");
    for (name, count) in [("", 1), ("Pinned", 0)] {
        assert_eq!(no_name(IconButton::new(icon(), name, ()).into()), count);
        assert_eq!(
            no_name(IconToggle::new(icon(), name, true, |_| ()).into()),
            count
        );
        assert_eq!(
            no_name(
                ActionButton::primary(name, ())
                    .icon(Icon::silent(icon()))
                    .into()
            ),
            count
        );
        assert_eq!(no_name(NavigationEntry::new(name, ()).into()), count);
        let more = MenuButton::more(name).menu(Menu::new().item(MenuItem::new("Oak", ())));
        assert_eq!(no_name(more.named("more")), count);
    }
}
