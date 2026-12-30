// SPDX-License-Identifier: GPL-3.0-only

//! A tip on a part (`IntoPart::tooltip`): what a person is shown, under a
//! window's owner (`window::fixture::Mounted`), and what a tip may not
//! change: the view's plan, the questions put to its leaves, and the
//! state of what is inside the part.

use super::part_tests::{block, named};
use super::review_tests::Offsets;
use super::*;
use crate::menu::MenuItem;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Event, Point, Rectangle, Size, mouse};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Instant;

const ABOUT: &str = "What this application is";

fn none<M>() -> Vec<Part<'static, M>> {
    Vec::new()
}

/// A view of a block `above` high and, under it, a row of two blocks: the
/// second is 120 by 30, is called `about` and says `words`. The first
/// keeps it away from the window's left edge, so that a card centred on
/// it is not held back by the edge.
fn about(above: f32, words: Option<&'static str>) -> View<'static, ()> {
    stages(
        none(),
        column(
            Kind::GroupSeparate,
            [
                block(300.0, above).into(),
                row(
                    Kind::GroupSeparate,
                    [
                        block(90.0, 30.0).into(),
                        block(120.0, 30.0).tooltip(words).named("about"),
                    ],
                ),
            ],
        ),
    )
}

/// The box called `name` in `view`, laid out in `room`.
fn box_of(view: &View<'static, ()>, room: Size, name: &str) -> Rectangle {
    named(&view.shown(&renderer(), room).boxes(), name)
}

/// The rectangle of the pixels that differ between two pictures of one
/// window `room` large, or `None` where the pictures are the same.
fn changed(before: &[u8], after: &[u8], room: Size) -> Option<Rectangle> {
    let width = room.width as usize;
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for (at, (was, is)) in before.chunks(4).zip(after.chunks(4)).enumerate() {
        if was != is {
            let (x, y) = (at % width, at / width);
            found = Some(match found {
                Some((left, top, right, bottom)) => {
                    (left.min(x), top.min(y), right.max(x), bottom.max(y))
                }
                None => (x, y, x, y),
            });
        }
    }
    found.map(|(left, top, right, bottom)| Rectangle {
        x: left as f32,
        y: top as f32,
        width: (right + 1 - left) as f32,
        height: (bottom + 1 - top) as f32,
    })
}

// What a person is shown. The pointer rests on a part that has a tip:
// after the window's delay, and not before, the window's one information
// card is shown for that part. It is drawn below the part and centred on
// it, and above it where the room below is too small for it. The card is
// found as the pixels that the delay changed, shadow and all, so its
// place is tested to within the shadow: it lies wholly on its side of the
// part, it begins where the part ends, and its middle is the part's.
#[test]
fn a_tip_is_shown_on_the_windows_card_below_its_part_or_above_it() {
    let room = Size::new(320.0, 240.0);
    let shadow = crate::popup_surface::shadow_padding();
    for (above, below) in [(20.0, true), (170.0, false)] {
        let view = || -> Element<'static, ()> { about(above, Some(ABOUT)).into() };
        let part = box_of(&about(above, Some(ABOUT)), room, "about");
        assert_eq!(part.size(), Size::new(120.0, 30.0));
        let mut window = Mounted::new(room);
        window.frame(&view, Instant::now());
        assert_eq!(window.hovered(), None);
        window.point(&view, part.center());
        assert!(window.hovered().is_some(), "the pointer is on a source");
        assert_eq!(window.informing(), None, "not before the delay");
        let before = window.drawn(&view);
        window.wait(&view);
        // The card is attached to the part's own box: a block draws
        // nothing the card could be attached to instead.
        assert_eq!(window.informing(), Some(part));
        let after = window.drawn(&view);
        let card = changed(&before, &after, room).expect("the card is drawn");
        let middle = card.x + card.width / 2.0;
        assert!(
            (middle - part.center_x()).abs() <= 1.0,
            "centred: {card:?} on {part:?}"
        );
        let (top, bottom) = (card.y, card.y + card.height);
        let (starts, ends) = (part.y, part.y + part.height);
        if below {
            // Flush: the surface starts where the part ends, and only the
            // shadow above the surface's top edge reaches over it.
            assert!(top >= ends - shadow.top - 1.0, "{card:?} under {part:?}");
            assert!(top <= ends + 1.0, "{card:?} under {part:?}");
            assert!(bottom <= room.height, "{card:?}");
        } else {
            assert!(
                bottom <= starts + shadow.bottom + 1.0,
                "{card:?} over {part:?}"
            );
            assert!(bottom >= starts - 1.0, "{card:?} over {part:?}");
            assert!(top >= 0.0, "{card:?}");
        }
        // The pointer leaves: the card goes.
        window.point(&view, Point::new(300.0, 5.0));
        assert_eq!(window.hovered(), None);
        assert_eq!(window.informing(), None);
        assert_eq!(window.drawn(&view), before);
    }
}

// A tip's identity is its place and its words. While the words are the
// same the source is the same, through every rebuild of the view; other
// words at the same place are another source, which waits its own delay
// from the pointer's next move.
#[test]
fn a_tip_that_says_other_words_is_another_source() {
    let room = Size::new(320.0, 240.0);
    let first = || -> Element<'static, ()> { about(20.0, Some(ABOUT)).into() };
    let other = || -> Element<'static, ()> { about(20.0, Some("Other words")).into() };
    let part = box_of(&about(20.0, Some(ABOUT)), room, "about");
    let mut window = Mounted::new(room);
    window.frame(&first, Instant::now());
    window.point(&first, part.center());
    let source = window.hovered().expect("the pointer is on the tip");
    window.wait(&first);
    assert_eq!(window.informing(), Some(part));
    // Built again, and again: the same source, still shown.
    window.frame(&first, Instant::now());
    assert_eq!(window.hovered(), Some(source.clone()));
    assert_eq!(window.informing(), Some(part));
    // Other words: the old source is gone from the view, and the pointer's
    // next move finds the new one, not yet shown.
    window.point(&other, part.center());
    let second = window.hovered().expect("the pointer is on the new tip");
    assert_ne!(second, source);
    assert_eq!(window.informing(), None);
    window.wait(&other);
    assert_eq!(window.informing(), Some(part));
}

/// A scroller with no name, five lines high over a long content, which
/// says `words` where `said` is given, and where it is not is written
/// without the word at all.
fn reader(said: Option<Option<&'static str>>) -> Element<'static, ()> {
    let reader = scroller(block(100.0, 3000.0)).up_to(Extent::lines(5));
    let reader = match said {
        Some(words) => reader.tooltip(words),
        None => reader.into_part(),
    };
    stages(none(), column(Kind::GroupSeparate, [reader])).into()
}

/// The reading positions found as each of `builds` is mounted in turn in
/// one window; in the first they are moved to `to`.
fn positions(builds: &[&dyn Fn() -> Element<'static, ()>], to: f32) -> Vec<Vec<f32>> {
    let mut window = Mounted::new(Size::new(400.0, 400.0));
    let mut found = Vec::new();
    for (pass, view) in builds.iter().enumerate() {
        let mut read = Offsets {
            to: if pass == 0 { vec![to] } else { Vec::new() },
            found: Vec::new(),
        };
        window.operate(*view, &mut read);
        found.push(read.found);
    }
    found
}

// "Nothing now" is a tip. A part whose tip comes and goes (a dot that
// says "changed" only while the setting is changed) is written with the
// word every time, and given nothing while there is nothing to say: it is
// wrapped the same either way, so what is inside it keeps its state. The
// state here is a reading position, of a scroller that has no name and
// is therefore kept by its place in the tree of widgets alone.
//
// The same view written without the word while there is nothing to say
// is another tree, and loses it: that is why the word takes an `Option`.
#[test]
fn what_is_inside_a_part_keeps_its_state_as_its_tip_comes_and_goes() {
    let says: &dyn Fn() -> Element<'static, ()> = &|| reader(Some(Some("Changed")));
    let nothing: &dyn Fn() -> Element<'static, ()> = &|| reader(Some(None));
    let found = positions(
        &[nothing, nothing, says, nothing, says, says, nothing],
        700.0,
    );
    assert_eq!(found[0], [0.0]);
    for (pass, later) in found.iter().enumerate().skip(1) {
        assert_eq!(later, &[700.0], "pass {pass}");
    }
    // Words that change are the same shape too.
    let other: &dyn Fn() -> Element<'static, ()> = &|| reader(Some(Some("Shared")));
    let found = positions(&[says, other, nothing, other], 700.0);
    assert_eq!(found[1..], [[700.0], [700.0], [700.0]]);
    // Without the word, the part is another widget at that place.
    let bare: &dyn Fn() -> Element<'static, ()> = &|| reader(None);
    let found = positions(&[says, says, bare, says], 700.0);
    assert_eq!(found[1], [700.0]);
    assert_eq!(found[2], [0.0], "the word was left out");
    assert_eq!(found[3], [0.0]);
}

/// How a test gives a part its tip, or none: the part and the words.
type Tips = dyn Fn(Part<'static, u8>, &'static str) -> Part<'static, u8>;

/// A view with a part of every structure a view has, each given its tip
/// by `tip`: a label and a switch (leaves), a row (a composition) that is
/// an item of a card, the card (a frame's kind of column), a strip that
/// scrolls sideways, a scroller, and the stage's own root. It has two
/// stages, the three side by side and one over the other.
fn every_structure(tip: &Tips) -> View<'static, u8> {
    let setting = |name: &'static str, title: &'static str| {
        let line = row(
            Kind::GroupSeparate,
            [
                tip(
                    Label::new(title)
                        .description("Shown beside the conversation while it is open")
                        .shrinks_to(measures::LABEL)
                        .grows(),
                    "The label",
                )
                .named("label"),
                tip(Switch::new(false, |_| 1_u8).into(), "The switch").named("control"),
            ],
        );
        item(tip(line.grows(), "The row"), name)
    };
    let page = |beside: bool| {
        let card = column(
            Kind::SettingsCard,
            [
                setting("reading", "Show the reading column"),
                setting("margin", "Notes in the margin"),
            ],
        );
        let strip = sideways(row(
            Kind::GroupRelated,
            [block(300.0, 24.0).into(), block(300.0, 24.0).into()],
        ))
        .into_part();
        let text = scroller(column(
            Kind::GroupSeparate,
            [
                Label::new("A long text that wraps as the room narrows, over several lines").into(),
                block(100.0, 2000.0).into(),
            ],
        ))
        .into_part();
        let parts = [
            tip(card.shrinks_to(measures::LABEL).grows(), "The card").named("card"),
            tip(strip, "The strip").named("strip"),
            tip(text, "The text").named("text"),
        ];
        let made = if beside {
            row(Kind::GroupSeparate, parts)
        } else {
            column(Kind::GroupSeparate, parts)
        };
        tip(made, "The page")
    };
    stages([page(true)], page(false))
}

/// Every box of a plan in order: how deep it is, where it stands in its
/// holder, its size and whether it is hidden.
fn geometry(
    plan: &crate::layout::GeometryPlan,
    depth: usize,
    at: Point,
    into: &mut Vec<(usize, Point, Size, bool)>,
) {
    into.push((depth, at, plan.size, plan.hidden));
    for placed in &plan.children {
        geometry(&placed.geometry, depth + 1, placed.position, into);
    }
}

// A part's size never depends on what hangs from it. A view is laid out
// three times in each room, from nothing kept: with no tip anywhere, with
// a tip on every part of every structure, and with every such tip saying
// nothing now. The stage chosen, every box of the plan, every named box,
// the number of questions put to the leaves' views and the number of
// different ones are the same three times; so is what the view's own
// check says of it. The same holds of the two menus a part can have, with
// rows and with none now, but for what the check says: the page itself has
// no name, and a menu needs one.
#[test]
fn a_views_plan_and_its_questions_are_the_same_with_tips_and_without() {
    let renderer = renderer();
    let bare: &Tips = &|part, _| part;
    let says: &Tips = &|part, words| part.tooltip(words);
    let nothing: &Tips = &|part, _| part.tooltip(None::<&str>);
    for room in [
        Size::new(1600.0, 900.0),
        Size::new(900.0, 500.0),
        Size::new(700.0, 500.0),
        Size::new(360.0, 300.0),
        Size::new(200.0, 200.0),
    ] {
        let laid = |tip: &Tips| {
            crate::layout::drop_kept();
            crate::layout::measurements_taken();
            let view = every_structure(tip);
            let shown = view.shown(&renderer, room);
            let asked = crate::layout::measurements_taken();
            let mut boxes = Vec::new();
            geometry(
                shown.plan().expect("the view is planned"),
                0,
                Point::ORIGIN,
                &mut boxes,
            );
            let problems: Vec<_> = view
                .problems(&renderer, room)
                .iter()
                .map(ToString::to_string)
                .collect();
            (shown.stage(), boxes, shown.boxes(), asked, problems)
        };
        let without = laid(bare);
        assert!(without.3.0 > 0, "{room:?}: the first layout asks");
        assert_eq!(laid(says), without, "{room:?}: every part says something");
        assert_eq!(laid(nothing), without, "{room:?}: every tip says nothing");
        for menu in [Menu::new(), Menu::new().item(MenuItem::new("Copy", 1_u8))] {
            let menus = move |part: Part<'static, u8>, _: &'static str| {
                part.menu(menu.clone()).opens(menu.clone())
            };
            let with = laid(&menus);
            assert_eq!(
                (with.0, with.1, with.2, with.3),
                (without.0, without.1.clone(), without.2.clone(), without.3),
                "{room:?}: every part has two menus"
            );
        }
    }
}

/// A row of a label and a switch that sends 7, each with a tip, in a row
/// that has one of its own.
fn setting() -> View<'static, u8> {
    stages(
        none(),
        row(
            Kind::GroupSeparate,
            [
                Label::new("Reading column")
                    .tooltip("Shown beside the conversation")
                    .named("label"),
                block(60.0, 30.0).named("gap"),
                Switch::new(false, |_| 7_u8)
                    .called("Reading column")
                    .tooltip("Turn the reading column on")
                    .named("switch"),
            ],
        )
        .tooltip("The reading column's row")
        .named("row"),
    )
}

/// The box called `name` in [`setting`], laid out in `room`.
fn in_setting(room: Size, name: &str) -> Rectangle {
    named(&setting().shown(&renderer(), room).boxes(), name)
}

// A view that sends an event is tested under a window's owner. A part
// with a tip sends what it sent without one: the switch is pressed and
// its message comes out, through the tip's two widgets and the row's.
// Where tips are nested, the card is shown for the innermost one under
// the pointer: for the switch on the switch, for the label's words on the
// label (the card is attached to what a source draws, where it draws
// something), and for the row where the pointer is on no part of it that
// says anything.
#[test]
fn a_part_with_a_tip_sends_what_it_sends_under_a_windows_owner() {
    let room = Size::new(400.0, 200.0);
    let view = || -> Element<'static, u8> { setting().into() };
    let (label, gap, switch, whole) = (
        in_setting(room, "row/label"),
        in_setting(room, "row/gap"),
        in_setting(room, "row/switch"),
        in_setting(room, "row"),
    );
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());
    // The switch's own tip, and its message.
    assert_eq!(window.point(&view, switch.center()), Vec::<u8>::new());
    let on_switch = window.hovered().expect("the switch has a tip");
    window.wait(&view);
    assert_eq!(window.informing(), Some(switch));
    assert_eq!(window.click(&view), [7_u8]);
    // The label's, anywhere on its box, which is wider than its words:
    // the card is attached to the words.
    assert!(label.width > 200.0, "{label:?}");
    window.point(
        &view,
        Point::new(label.x + label.width - 4.0, label.center_y()),
    );
    let on_label = window.hovered().expect("the label has a tip");
    assert_ne!(on_label, on_switch);
    window.wait(&view);
    let words = window.informing().expect("the label's tip is shown");
    assert!(words.width > 0.0 && words.width < 150.0, "{words:?}");
    assert!(
        label.x <= words.x && label.y <= words.y + 0.01,
        "{words:?} in {label:?}"
    );
    // The row's, where no part of it says anything.
    window.point(&view, gap.center());
    let on_row = window.hovered().expect("the row has a tip");
    assert!(on_row != on_switch && on_row != on_label);
    window.wait(&view);
    let shown = window.informing().expect("the row's tip is shown");
    assert!(
        whole.x <= shown.x && shown.x + shown.width <= whole.x + whole.width + 0.01,
        "{shown:?} in {whole:?}"
    );
}

/// Two blocks in a row called `row` that says "The row": the first is
/// called `inner` and says `inner`.
fn nested(inner: Option<&'static str>) -> View<'static, ()> {
    stages(
        none(),
        row(
            Kind::GroupSeparate,
            [
                block(120.0, 30.0).tooltip(inner).named("inner"),
                block(60.0, 30.0).into(),
            ],
        )
        .tooltip("The row")
        .named("row"),
    )
}

// A part that says nothing now does not take the hover: the pointer on it
// is on whatever else is under it, here its row, whose tip is shown. When
// the part says something, its own is.
#[test]
fn a_part_that_says_nothing_now_leaves_the_hover_to_what_holds_it() {
    let room = Size::new(400.0, 200.0);
    let shown_for = |inner: Option<&'static str>| {
        let view = || -> Element<'static, ()> { nested(inner).into() };
        let at = box_of(&nested(inner), room, "row/inner").center();
        let mut window = Mounted::new(room);
        window.frame(&view, Instant::now());
        window.point(&view, at);
        window.wait(&view);
        window.informing()
    };
    let inner = box_of(&nested(None), room, "row/inner");
    let whole = box_of(&nested(None), room, "row");
    assert_ne!(inner, whole);
    assert_eq!(shown_for(Some("The first block")), Some(inner));
    assert_eq!(shown_for(None), Some(whole));
}

// Outside a window's owner there is no card, and a tip does nothing: the
// view alone in a user interface, as a test of a view builds it and as
// libcosmic's own pop-ups and the file chooser hold one. Nothing is shown
// after the delay, nothing panics, the part under the tip still sends
// what it sends, and the view's own check, which lays it out in a tree of
// its own, finds nothing to say about it.
#[test]
fn a_tip_outside_a_windows_owner_shows_nothing_and_its_part_still_works() {
    let room = Size::new(400.0, 200.0);
    let switch = in_setting(room, "row/switch");
    let mut renderer = renderer();
    let root: Element<'static, u8> = setting().into();
    let mut ui = UserInterface::build(root, room, Cache::default(), &mut renderer);
    let cursor = mouse::Cursor::Available(switch.center());
    let mut sent = Vec::new();
    let theme = cosmic::Theme::light();
    let colour = theme.cosmic().on_bg_color().into();
    let style = cosmic::iced::advanced::renderer::Style {
        icon_color: colour,
        text_color: colour,
        scale_factor: 1.0,
    };
    let now = Instant::now();
    let mut drawn_after = |events: &[Event], sent: &mut Vec<u8>| {
        for event in events {
            let _ = ui.update(
                std::slice::from_ref(event),
                cursor,
                &mut renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                sent,
            );
        }
        ui.draw(&mut renderer, &theme, &style, cursor);
        renderer.screenshot(
            Size::new(room.width as u32, room.height as u32),
            1.0,
            theme.cosmic().bg_color().into(),
        )
    };
    let frame = |at| Event::Window(cosmic::iced::window::Event::RedrawRequested(at));
    let before = drawn_after(
        &[
            frame(now),
            Event::Mouse(mouse::Event::CursorMoved {
                position: switch.center(),
            }),
            frame(now),
        ],
        &mut sent,
    );
    let after = drawn_after(&[frame(now + crate::popup::INFORMATION_DELAY)], &mut sent);
    assert_eq!(changed(&before, &after, room), None, "nothing is shown");
    assert_eq!(sent, Vec::<u8>::new());
    drop(drawn_after(
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        &mut sent,
    ));
    assert_eq!(sent, [7_u8]);
    let problems: Vec<_> = setting()
        .problems(&crate::test_renderer::renderer(), room)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(problems, Vec::<String>::new());
}

// A tip goes round the whole of what is held for a part, and inside what
// keeps the part by its name. So a named scroller with a tip keeps its
// reading position where another stage builds it at another place, as
// one without a tip does: at 900 wide it is moved to 1250, and it is
// still there at 300 wide, which is the next stage, and back at 900.
#[test]
fn a_named_scroller_with_a_tip_keeps_its_place_across_stages() {
    let page = || -> Element<'static, ()> {
        let body = || {
            scroller(block(200.0, 3000.0))
                .tooltip("The text")
                .named("body")
        };
        stages(
            [row(
                Kind::GroupSeparate,
                [block(400.0, 30.0).into(), body()],
            )],
            column(
                Kind::GroupSeparate,
                [block(100.0, 30.0).into(), block(100.0, 30.0).into(), body()],
            ),
        )
        .into()
    };
    let mut window = Mounted::new(Size::new(900.0, 500.0));
    let mut found = Vec::new();
    for (pass, width) in [900.0, 900.0, 300.0, 900.0].into_iter().enumerate() {
        window.resize(Size::new(width, 500.0));
        let mut read = Offsets {
            to: if pass == 0 { vec![1250.0] } else { Vec::new() },
            found: Vec::new(),
        };
        window.operate(&page, &mut read);
        found.push(read.found);
    }
    assert_eq!(found, [[0.0], [1250.0], [1250.0], [1250.0]]);
}

/// A card whose items are named `names`, each a scroller with no name of
/// its own and with a tip.
fn card_of(names: &'static [&'static str]) -> Element<'static, ()> {
    let made = |name: &'static str| {
        item(
            scroller(block(100.0, 3000.0))
                .up_to(Extent::lines(5))
                .tooltip(name),
            name,
        )
    };
    stages(
        none(),
        column(Kind::SettingsCard, names.iter().copied().map(made)),
    )
    .into()
}

// And an item with a tip is still matched by its name among its
// siblings: each is given its own state back as its neighbours come and
// go, and one that is new starts with none.
#[test]
fn an_item_with_a_tip_keeps_its_state_as_its_neighbours_come_and_go() {
    let mut window = Mounted::new(Size::new(400.0, 900.0));
    let builds: [&dyn Fn() -> Element<'static, ()>; 5] = [
        &|| card_of(&["a", "b", "c"]),
        &|| card_of(&["a", "b", "c"]),
        &|| card_of(&["b", "c"]),
        &|| card_of(&["x", "b", "y", "c"]),
        &|| card_of(&["c", "x", "b"]),
    ];
    let mut found = Vec::new();
    for (pass, view) in builds.iter().enumerate() {
        let mut read = Offsets {
            to: if pass == 0 {
                vec![10.0, 20.0, 30.0]
            } else {
                Vec::new()
            },
            found: Vec::new(),
        };
        window.operate(*view, &mut read);
        found.push(read.found);
    }
    assert_eq!(found[0], [0.0, 0.0, 0.0]);
    assert_eq!(found[1], [10.0, 20.0, 30.0]);
    assert_eq!(found[2], [20.0, 30.0], "the first went");
    assert_eq!(found[3], [0.0, 20.0, 0.0, 30.0], "two came");
    assert_eq!(found[4], [30.0, 0.0, 20.0], "they changed places");
}

const LONG: &str = "Show the reading column beside the conversation";

/// A one-line label that reads [`LONG`] over `description`, called
/// `name`, beside a block 100 wide: in a room narrower than the two it is
/// cut, down to twelve characters.
fn file(description: Option<&'static str>) -> View<'static, ()> {
    let label = match description {
        Some(description) => Label::new(LONG).description(description),
        None => Label::new(LONG),
    };
    stages(
        none(),
        row(
            Kind::GroupSeparate,
            [
                label
                    .one_line()
                    .shrinks_to(Extent::characters(12))
                    .named("name"),
                block(100.0, 20.0).into(),
            ],
        ),
    )
}

// A text that is cut says the whole of itself (rule 14: the ellipsis, and
// the whole text in a tip, only while it is cut). A one-line label that
// has less room than its words is a source of the window's card while it
// is cut, by the same entry a part's tip has, and is no source at all
// while it is whole: the pointer on it is then on whatever else is under
// it. The card is attached to the words the label draws.
// What the view says of it is said after that, and by itself while it is whole
// (`what_a_view_says_of_a_cut_text_follows_its_words`).
// A description is one line with the title, and either being cut is the
// label being cut.
#[test]
fn a_one_line_label_that_is_cut_says_its_whole_text_and_one_that_is_whole_says_nothing() {
    let wide = Size::new(900.0, 200.0);
    let narrow = Size::new(260.0, 200.0);
    for description in [
        None,
        Some("A second line that is longer than the first one is, by some words"),
    ] {
        let view = || -> Element<'static, ()> { file(description).into() };
        let whole = box_of(&file(description), wide, "name");
        let cut = box_of(&file(description), narrow, "name");
        assert!(cut.width < whole.width - 50.0, "{cut:?} of {whole:?}");
        // Whole: no source, and nothing shown.
        let mut window = Mounted::new(wide);
        window.frame(&view, Instant::now());
        window.point(&view, whole.center());
        assert_eq!(window.hovered(), None, "whole: {description:?}");
        // Cut: the label's box is the source, and after the delay the
        // card is drawn.
        let mut window = Mounted::new(narrow);
        window.frame(&view, Instant::now());
        window.point(&view, cut.center());
        assert!(window.hovered().is_some(), "cut: {description:?}");
        let before = window.drawn(&view);
        window.wait(&view);
        // The card is attached to the words as they are drawn, cut: they
        // start where the box starts and end within an ellipsis of it.
        let words = window.informing().expect("the whole text is shown");
        assert_eq!((words.x, words.y), (cut.x, cut.y), "{description:?}");
        assert!(
            words.width <= cut.width + 0.01 && words.width > cut.width - 16.0,
            "{words:?} in {cut:?}"
        );
        let after = window.drawn(&view);
        let card = changed(&before, &after, narrow).expect("the card is drawn");
        assert!(card.y >= cut.y + cut.height - 8.0, "{card:?} under {cut:?}");
        // The same window made wide: the label is whole again and lets
        // the hover go.
        window.resize(wide);
        window.point(&view, whole.center());
        assert_eq!(window.hovered(), None, "whole again: {description:?}");
    }
    // A label that wraps is never cut, and never a source.
    let wraps = || -> Element<'static, ()> {
        stages(
            none(),
            row(
                Kind::GroupSeparate,
                [Label::new(LONG).named("name"), block(100.0, 20.0).into()],
            ),
        )
        .into()
    };
    let mut window = Mounted::new(narrow);
    window.frame(&wraps, Instant::now());
    window.point(&wraps, Point::new(20.0, 10.0));
    assert_eq!(window.hovered(), None);
}

// A cut label's size is what it was: the tip is inside the leaf and takes
// no room. Its box, whole and cut, is the box of the same words drawn by
// the text widget alone on one line.
#[test]
fn a_one_line_labels_tip_takes_no_room() {
    for (room, expected) in [(900.0, None), (260.0, Some(260.0 - 100.0))] {
        let shown = box_of(&file(None), Size::new(room, 200.0), "name");
        let own = crate::text_style::TextStyle::Interface.width_of(LONG);
        match expected {
            None => assert!((shown.width - own).abs() < 0.01, "{shown:?} for {own}"),
            Some(most) => assert!(shown.width <= most, "{shown:?}"),
        }
    }
}

// What a text on one line says of itself while it is cut and what the view says
// of it are one tip, each on its line, the text first, and the reason it cannot
// be pressed last. While it is whole it says what the view says.
#[test]
fn what_a_view_says_of_a_cut_text_follows_its_words() {
    const SAID: &str = "Read this morning";
    fn words<'a>(leaf: &impl Leaf<'a, ()>, width: f32) -> Option<String> {
        let tip = leaf.tip(Level::Preferred, width, Some(TipText::from(SAID)));
        tip.and_then(|tip| tip.words().map(str::to_owned))
    }
    let label = Label::new(LONG).description("Second line").one_line();
    let entry = NavigationEntry::new(LONG, ());
    let greyed = NavigationEntry::new(LONG, ()).disabled("Not now");
    let wraps = Label::new(LONG);
    for (width, whole) in [(900.0, ""), (160.0, LONG)] {
        let lines = |lines: &[&str]| -> Option<String> {
            let there = lines.iter().filter(|line| !line.is_empty());
            Some(there.copied().collect::<Vec<_>>().join("\n"))
        };
        let second = if whole.is_empty() { "" } else { "Second line" };
        assert_eq!(words(&label, width), lines(&[whole, second, SAID]));
        assert_eq!(words(&entry, width), lines(&[whole, SAID]));
        assert_eq!(words(&greyed, width), lines(&[whole, SAID, "Not now"]));
        assert_eq!(words(&wraps, width), lines(&[SAID]));
    }
}

// What is read beside a control is left out of the end of its tip, where a
// reason is, and nowhere else.
#[test]
fn a_tip_leaves_out_what_is_read_beside_it() {
    for (tip, left) in [
        ("Not now", None),
        ("Thicker letters\nNot now", Some("Thicker letters")),
        ("Not now\nThicker letters", Some("Not now\nThicker letters")),
        ("It is Not now", Some("It is Not now")),
    ] {
        assert_eq!(TipText::from(tip).without("Not now").words(), left);
    }
}

/// A view whose drawing is counted: how often the window laid the view
/// out is how often its leaves were drawn.
#[derive(Clone)]
struct Drawn(Rc<std::cell::Cell<usize>>);

impl Hash for Drawn {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl<'a> Leaf<'a, ()> for Drawn {
    fn view(&self, _: Level) -> Element<'a, ()> {
        self.0.set(self.0.get() + 1);
        cosmic::widget::Space::new().width(60).height(30).into()
    }
}

/// A button as a part of a view, with a tip of its own by the route a
/// button's tip has ([`crate::Tip`], `tooltip_with`).
#[derive(Clone, Value)]
struct Told(&'static str);

impl<'a> Leaf<'a, ()> for Told {
    fn view(&self, _: Level) -> Element<'a, ()> {
        let name = self.0;
        crate::button::Button::secondary("Open")
            .on_press(())
            .tooltip(
                crate::Tip::text(name),
                cosmic::widget::tooltip::Position::Bottom,
            )
            .into()
    }
}

/// `inner`, called `inner`, beside `beside`, in a row called `row` that
/// has a tip of its own.
fn within(inner: Part<'static, ()>, beside: Part<'static, ()>) -> View<'static, ()> {
    stages(
        none(),
        row(Kind::GroupSeparate, [inner.named("inner"), beside])
            .tooltip("The row")
            .named("row"),
    )
}

/// The Escape key, pressed.
fn escape() -> Event {
    use cosmic::iced::keyboard::{Event as Key, Location, Modifiers, key};
    let named = cosmic::iced::keyboard::Key::Named(key::Named::Escape);
    Event::Keyboard(Key::KeyPressed {
        key: named.clone(),
        modified_key: named,
        physical_key: key::Physical::Code(key::Code::Escape),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    })
}

// Tips nest: a part with a tip is in a row with one. The pointer is on
// both, and the hover is the innermost one's for as long as it is there.
// So the card of the inner part stays open while the pointer moves inside
// it, for the same source, and a movement that changes nothing lays
// nothing out again. The inner source is each kind there is: a part's
// tip, a button's own, and a one-line label that is cut.
#[test]
fn the_card_of_a_tip_in_a_part_with_a_tip_stays_as_the_pointer_moves_inside_it() {
    let room = Size::new(260.0, 200.0);
    type Inner = fn() -> Part<'static, ()>;
    let inner: [(&str, Inner); 3] = [
        ("a part's tip", || {
            block(120.0, 30.0).tooltip("The first block")
        }),
        ("a button's own tip", || Told("Opens the file").into_part()),
        ("a label that is cut", || {
            Label::new(LONG)
                .one_line()
                .shrinks_to(Extent::characters(12))
        }),
    ];
    for (what, inner) in inner {
        let laid = Rc::new(std::cell::Cell::new(0));
        let built = {
            let laid = laid.clone();
            move || within(inner(), Drawn(laid.clone()).into_part())
        };
        let part = box_of(&built(), room, "row/inner");
        let view = move || -> Element<'static, ()> { built().into() };
        let mut window = Mounted::new(room);
        window.frame(&view, Instant::now());
        window.point(&view, part.center());
        let source = window.hovered().expect(what);
        window.wait(&view);
        let shown = window.informing().expect(what);
        for by in [1.0, 2.0] {
            window.point(&view, part.center() + cosmic::iced::Vector::new(by, 0.0));
            assert_eq!(window.hovered(), Some(source.clone()), "{what}: {by}");
            assert_eq!(window.informing(), Some(shown), "{what}: {by}");
        }
        // What the window lays out with no event is what it lays out with
        // two movements.
        let moved = Event::Mouse(mouse::Event::CursorMoved {
            position: part.center(),
        });
        let laid_out = |window: &mut Mounted, events: &[Event]| {
            laid.set(0);
            window.send(&view, events);
            laid.get()
        };
        let still = laid_out(&mut window, &[]);
        assert!(still > 0, "{what}: the view is laid out once built");
        assert_eq!(
            laid_out(&mut window, &[moved.clone(), moved]),
            still,
            "{what}: a movement inside the source lays nothing out"
        );
    }
}

// Escape sends the card away until the pointer goes to another source: a
// movement inside the same part, nested or not, does not bring it back.
#[test]
fn a_nested_tip_sent_away_with_escape_stays_away_while_the_pointer_is_inside() {
    let room = Size::new(400.0, 200.0);
    let view = || -> Element<'static, ()> { nested(Some("The first block")).into() };
    let inner = box_of(&nested(None), room, "row/inner");
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());
    window.point(&view, inner.center());
    window.wait(&view);
    assert_eq!(window.informing(), Some(inner));
    window.send(&view, &[escape()]);
    assert_eq!(window.informing(), None);
    for by in [1.0, 2.0] {
        window.point(&view, inner.center() + cosmic::iced::Vector::new(by, 0.0));
        window.wait(&view);
        assert_eq!(window.informing(), None, "{by}");
    }
}

// From the inner part to the row round it and back: each time the pointer
// comes to a source its tip waits the delay, and the other's card goes.
#[test]
fn the_hover_goes_from_a_nested_tip_to_its_holders_and_back() {
    let room = Size::new(400.0, 200.0);
    let view = || -> Element<'static, ()> { nested(Some("The first block")).into() };
    let inner = box_of(&nested(None), room, "row/inner");
    let whole = box_of(&nested(None), room, "row");
    let beside = Point::new(inner.x + inner.width + 40.0, inner.center_y());
    assert!(whole.contains(beside) && !inner.contains(beside));
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());
    for (at, shown) in [
        (inner.center(), inner),
        (beside, whole),
        (inner.center(), inner),
    ] {
        window.point(&view, at);
        assert_eq!(window.informing(), None, "{at:?}: not before the delay");
        window.wait(&view);
        assert_eq!(window.informing(), Some(shown), "{at:?}");
    }
}

// A label that is cut and then is not leaves the hover to its holder: the
// window is made wide, and the pointer's next movement on the label is on
// the row.
#[test]
fn a_nested_label_that_is_whole_again_leaves_the_hover_to_its_holder() {
    let (narrow, wide) = (Size::new(260.0, 200.0), Size::new(900.0, 200.0));
    let built = || {
        within(
            Label::new(LONG)
                .one_line()
                .shrinks_to(Extent::characters(12)),
            block(100.0, 20.0).into(),
        )
    };
    let view = || -> Element<'static, ()> { built().into() };
    let at = box_of(&built(), narrow, "row/inner").center();
    let mut window = Mounted::new(narrow);
    window.frame(&view, Instant::now());
    window.point(&view, at);
    let label = window.hovered().expect("the label is cut");
    window.resize(wide);
    window.point(&view, at);
    let holder = window.hovered().expect("the row has a tip");
    assert_ne!(holder, label);
    // Cut again, it takes it back. It says other words than it did a moment
    // ago, when it said none, so it is another source.
    window.resize(narrow);
    window.frame(&view, Instant::now());
    window.point(&view, at);
    let again = window.hovered().expect("the label is cut");
    assert_ne!(again, holder);
}

// A tip the keyboard asked for is not taken by a pointer that rests on
// another source: only a movement takes it.
#[test]
fn a_pointer_at_rest_on_nested_tips_does_not_take_the_keyboards_target() {
    let room = Size::new(400.0, 200.0);
    let view = || -> Element<'static, u8> { setting().into() };
    let (label, switch) = (
        in_setting(room, "row/label"),
        in_setting(room, "row/switch"),
    );
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());
    window.point(&view, switch.center());
    let on_switch = window.hovered().expect("the switch has a tip");
    window.point(&view, label.center());
    let on_label = window.hovered().expect("the label has a tip");
    assert_ne!(on_label, on_switch);
    window.target(&on_switch);
    for _ in 0..2 {
        window.wait(&view);
        assert_eq!(window.hovered(), Some(on_switch.clone()));
        assert_eq!(window.informing(), Some(switch));
    }
    window.point(&view, label.center());
    assert_eq!(window.hovered(), Some(on_label));
}
