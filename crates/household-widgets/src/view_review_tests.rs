// SPDX-License-Identifier: GPL-3.0-only

//! Views as an application writes them, laid out as a window lays them
//! out, and what must be seen there: what is shown where a stage does not
//! fit, what keeps its state and under which name, what a view reports of
//! itself, and that every event reaches the part it is for.

use super::part_tests::{block, drawn_in, named, part_boxes};
use super::tests::Unsized;
use super::*;
use crate::layout as lay;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::widget::operation::scrollable::AbsoluteOffset;
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, mouse};
use cosmic::widget;

const LONG: &str = "Show the reading column beside the conversation";

/// What a view's problems say in `room`.
fn said(view: &View<'static, ()>, room: Size) -> Vec<String> {
    view.problems(&renderer(), room)
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn none() -> Vec<Part<'static, ()>> {
    Vec::new()
}

/// Whether a box `width` by `height` was laid out.
fn has(drawn: &[Rectangle], width: f32, height: f32) -> bool {
    drawn
        .iter()
        .any(|d| (d.width - width).abs() < 0.01 && (d.height - height).abs() < 0.01)
}

/// The one measure of these tests, 160: as a floor it is below what the
/// parts here need, and as a cap too.
const NARROW: Measure = measure::LABEL;
const CAP: Measure = measure::LABEL;

/// A view to make, with whether it has a heading.
type Made = (&'static str, fn() -> View<'static, ()>, bool);

// A plain column of lines of text in a column is shown in a room far
// larger than it, whatever the kinds and however many lines: a line of
// text is 19.6 high (`line`), and the engine makes every sum of such
// heights in one order (`household_layout`'s `Run`).
#[test]
fn a_column_of_lines_in_a_column_is_shown() {
    let renderer = renderer();
    let kinds = [
        Kind::GroupRelated,
        Kind::GroupSeparate,
        Kind::Card,
        Kind::ListRow,
        Kind::Page,
        Kind::Toolbar,
        Kind::Panel,
    ];
    let mut blank = Vec::new();
    for outer in kinds {
        for inner in kinds {
            for lines in 1..=6_usize {
                for heads in 0..=2_usize {
                    let mut parts: Vec<Part<'static, ()>> = (0..heads).map(line).collect();
                    parts.push(column(inner, (0..lines).map(line)));
                    let shown = stages(none(), column(outer, parts).named("page"))
                        .shown(&renderer, Size::new(1000.0, 2000.0));
                    if shown.stage().is_none() || shown.scrolled() {
                        blank.push((outer, inner, lines, heads));
                    }
                }
            }
        }
    }
    assert_eq!(blank, []);
}

// A container is never narrower than its parts need: `.shrinks_to` on it
// gives the larger of the measure and what its parts need, and a cap below
// that gives way and is reported. So each of these shows its content, 300
// wide, in a large room, and in a small one shows it in a scroller of the
// view's own.
#[test]
fn a_container_is_never_narrower_than_its_parts_need() {
    let renderer = renderer();
    let make: [Made; 4] = [
        (
            "alone",
            || {
                stages(
                    none(),
                    row(Kind::GroupRelated, [block(300.0, 20.0).named("wide")])
                        .shrinks_to(NARROW)
                        .caps_at(CAP)
                        .named("group"),
                )
            },
            false,
        ),
        (
            "under a heading",
            || {
                stages(
                    none(),
                    column(
                        Kind::GroupRelated,
                        [
                            block(100.0, 30.0).named("heading"),
                            row(Kind::GroupRelated, [block(300.0, 20.0).named("wide")])
                                .shrinks_to(NARROW)
                                .caps_at(CAP)
                                .named("group"),
                        ],
                    ),
                )
            },
            true,
        ),
        (
            "with no floor",
            || {
                stages(
                    none(),
                    row(Kind::GroupRelated, [block(300.0, 20.0).named("wide")])
                        .caps_at(CAP)
                        .named("group"),
                )
            },
            false,
        ),
        (
            "as the Settings page writes its columns",
            || {
                stages(
                    none(),
                    scroller(column(
                        Kind::GroupRelated,
                        [
                            block(100.0, 30.0).named("heading"),
                            column(Kind::GroupRelated, [block(300.0, 20.0).named("wide")])
                                .shrinks_to(NARROW)
                                .grows()
                                .caps_at(CAP)
                                .centred()
                                .named("column"),
                        ],
                    ))
                    .named("page"),
                )
            },
            true,
        ),
    ];
    for (what, make, heading) in make {
        // A large room: everything, whole.
        let room = Size::new(1000.0, 800.0);
        let shown = make().shown(&renderer, room);
        assert_eq!(
            (shown.stage(), shown.scrolled()),
            (Some(0), false),
            "{what}"
        );
        let drawn = drawn_in(make(), &renderer, room);
        assert!(has(&drawn, 300.0, 20.0), "{what}: {drawn:?}");
        assert_eq!(has(&drawn, 100.0, 30.0), heading, "{what}: {drawn:?}");
        // The cap below what the parts need is the one mistake.
        let problems = make().problems(&renderer, room);
        assert_eq!(problems.len(), 1, "{what}: {problems:?}");
        assert!(
            matches!(
                problems[0].mistake,
                Mistake::CapBelowTheLeastWidth { cap, least } if cap == 160.0 && least == 300.0
            ),
            "{what}: {problems:?}"
        );
        // A small room: the same, scrolled.
        let room = Size::new(200.0, 100.0);
        assert_eq!(make().shown(&renderer, room).stage(), Some(0), "{what}");
        let drawn = drawn_in(make(), &renderer, room);
        assert!(has(&drawn, 300.0, 20.0), "{what}: {drawn:?}");
        assert_eq!(has(&drawn, 100.0, 30.0), heading, "{what}: {drawn:?}");
    }
}

// The sharing words are about width. `.fixed()` on a scroller that ranges
// in height leaves it ranging: under a heading it is as high in each room
// with the word as without it.
#[test]
fn fixed_changes_nothing_in_height() {
    let renderer = renderer();
    let height_of_text = |fixed: bool, height: f32| {
        let text = scroller(block(100.0, 900.0))
            .ranges_from(Extent::lines(2))
            .up_to(Extent::lines(10))
            .named("text");
        let text: Part<'static, ()> = if fixed { text.fixed() } else { text };
        let view = stages(
            none(),
            column(
                Kind::GroupRelated,
                [block(100.0, 30.0).named("heading"), text],
            )
            .named("page"),
        );
        let room = Size::new(300.0, height);
        let shown = view.shown(&renderer, room);
        let text = named(&shown.boxes(), "page/text").height;
        let drawn = drawn_in(view, &renderer, room);
        (
            shown.stage(),
            shown.scrolled(),
            has(&drawn, 100.0, 30.0),
            text,
        )
    };
    let line = Extent::<High>::lines(1).pixels();
    let gap = Kind::GroupRelated.gap();
    for fixed in [false, true] {
        // Room for all ten lines; room for some; room for less than the
        // floor of two lines, where the stage is shown at its floor, in a
        // scroller of the view's own.
        assert_eq!(
            height_of_text(fixed, 400.0),
            (Some(0), false, true, 10.0 * line),
            "{fixed}"
        );
        assert_eq!(
            height_of_text(fixed, 150.0),
            (Some(0), false, true, 150.0 - 30.0 - gap),
            "{fixed}"
        );
        assert_eq!(
            height_of_text(fixed, 40.0),
            (Some(0), true, true, 2.0 * line),
            "{fixed}"
        );
    }
}

// A component that is a scroller's whole content is laid out as it was
// planned: its cap and its growing are shown. The label capped at 160 is
// 160 wide on three lines, and not its own 326 on one; the block that
// grows is as wide as its scroller. This holds in each of the three
// scrollers, and `part_boxes`, which requires every named box to be laid
// out where it is planned, reads them.
#[test]
fn a_scrollers_one_component_is_laid_out_as_planned() {
    let renderer = renderer();
    let capped = || Label::new(LONG).caps_at(measure::LABEL).named("text");
    let room = Size::new(600.0, 300.0);
    let made: [(&str, Part<'static, ()>); 3] = [
        ("down", scroller(capped()).named("s")),
        (
            "up to",
            scroller(capped()).up_to(Extent::lines(4)).named("s"),
        ),
        ("sideways", sideways(capped()).named("s")),
    ];
    for (what, part) in made {
        let planned = named(
            &part_boxes(&part, Level::Preferred, &renderer, room),
            "s/text",
        );
        assert_eq!(planned.width, 160.0, "{what}");
        let view = stages(none(), part);
        assert!(!view.shown(&renderer, room).scrolled(), "{what}");
        assert_eq!(said(&view, room), Vec::<String>::new(), "{what}");
        let drawn = drawn_in(view, &renderer, room);
        assert!(
            has(&drawn, planned.width, planned.height),
            "{what}: {drawn:?}"
        );
    }
    let room = Size::new(284.0, 87.0);
    let grows: [(&str, Part<'static, ()>, f32); 2] = [
        (
            "a label",
            scroller(Label::new("a few words that wrap").grows().named("in")).named("out"),
            TextStyle::Interface.line(),
        ),
        (
            "a block",
            scroller(block(71.0, 36.0).grows().named("in")).named("out"),
            36.0,
        ),
    ];
    for (what, part, height) in grows {
        let planned = named(
            &part_boxes(&part, Level::Preferred, &renderer, room),
            "out/in",
        );
        assert_eq!((planned.width, planned.height), (284.0, height), "{what}");
        let drawn = drawn_in(stages(none(), part), &renderer, room);
        assert!(has(&drawn, 284.0, height), "{what}: {drawn:?}");
    }
}

/// Reads every scrollable's offset, in order, and sets the first of them
/// to `to`.
pub(super) struct Offsets {
    pub(super) to: Vec<f32>,
    pub(super) found: Vec<f32>,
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
        at: Vector,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        let index = self.found.len();
        self.found.push(at.y);
        if let Some(to) = self.to.get(index) {
            state.scroll_to(AbsoluteOffset {
                x: Some(0.0),
                y: Some(*to),
            });
        }
    }
}

/// The reading positions found each time the view is built again, as an
/// application builds it after every message, over a real
/// `UserInterface`; the first time they are set to `to`.
fn positions(make: &dyn Fn() -> Element<'static, ()>, times: usize, to: &[f32]) -> Vec<Vec<f32>> {
    positions_in(make, &vec![Size::new(900.0, 500.0); times], to)
}

/// The reading positions found as the view is built again in each of
/// `rooms` in turn, in one window: in the first they are set to `to`.
fn positions_in(
    make: &dyn Fn() -> Element<'static, ()>,
    rooms: &[Size],
    to: &[f32],
) -> Vec<Vec<f32>> {
    let builds: Vec<_> = rooms.iter().map(|room| (make, *room)).collect();
    positions_over(&builds, to)
}

/// The reading positions found as each of `builds` is built in turn in
/// one window, in its room, as an application builds what it shows after
/// every message: in the first they are set to `to`.
fn positions_over(
    builds: &[(&dyn Fn() -> Element<'static, ()>, Size)],
    to: &[f32],
) -> Vec<Vec<f32>> {
    let mut renderer = renderer();
    let mut cache = Cache::default();
    let mut out = Vec::new();
    for (pass, (make, room)) in builds.iter().enumerate() {
        let mut ui = UserInterface::build(make(), *room, cache, &mut renderer);
        let mut read = Offsets {
            to: if pass == 0 { to.to_vec() } else { Vec::new() },
            found: Vec::new(),
        };
        ui.operate(&renderer, &mut read);
        out.push(read.found);
        cache = ui.into_cache();
    }
    out
}

/// A scroller named `name` whose content holds a scroller named `inner`.
fn half(name: &'static str, inner: &'static str) -> Part<'static, ()> {
    scroller(column(
        Kind::GroupSeparate,
        [
            scroller(block(100.0, 3000.0))
                .up_to(Extent::lines(5))
                .named(inner),
            block(100.0, 2000.0).into(),
        ],
    ))
    .named(name)
}

// One name path from the view's root, everywhere. Two scrollers that each
// hold a scroller of one name keep four reading positions, because the
// inner ones are `left/text` and `right/text`: the path goes on inside a
// scroller's content.
#[test]
fn inner_scrollers_of_one_name_keep_their_reading_positions() {
    let view = || -> Element<'static, ()> {
        stages(
            none(),
            row(
                Kind::GroupSeparate,
                [half("left", "text"), half("right", "text")],
            ),
        )
        .into()
    };
    let found = positions(&view, 4, &[10.0, 20.0, 30.0, 40.0]);
    assert_eq!(found[0], [0.0; 4]);
    for later in &found[1..] {
        assert_eq!(later, &[10.0, 20.0, 30.0, 40.0]);
    }
}

/// A card whose items are named `names`, each a scroller with no name of
/// its own, made an item (`item`): what an item keeps, it keeps as the
/// item it is, and the scroller stands for any widget with state (a text
/// box being typed in, a dropdown that is open).
fn card_of(names: &'static [&'static str]) -> Element<'static, ()> {
    let made = |name: &'static str| {
        item(
            scroller(block(100.0, 3000.0))
                .up_to(Extent::lines(5))
                .into_part(),
            name,
        )
    };
    stages(
        none(),
        column(Kind::SettingsCard, names.iter().copied().map(made)),
    )
    .into()
}

// A named item of a card keeps its state when its neighbours come and go.
// A card's items are a list that changes: a row is hidden by a filter, a
// provider is added, a session ends. The toolkit keeps a widget's state by
// its place among its siblings, so by place the second item would be given
// the first one's state when the first goes. An item is matched by its
// name among its siblings instead, and what is in it goes with it: each
// item is given its own state back where it stands now, and an item that
// is new starts with none.
#[test]
fn a_named_item_of_a_card_keeps_its_state_as_its_neighbours_come_and_go() {
    let room = Size::new(400.0, 900.0);
    let builds: [&dyn Fn() -> Element<'static, ()>; 7] = [
        &|| card_of(&["a", "b", "c"]),
        &|| card_of(&["a", "b", "c"]),
        // The first goes.
        &|| card_of(&["b", "c"]),
        // Two come, one before each.
        &|| card_of(&["x", "b", "y", "c"]),
        // They change places.
        &|| card_of(&["c", "x", "b"]),
        // One that went comes back: as new.
        &|| card_of(&["a", "c"]),
        &|| card_of(&["c"]),
    ];
    let builds: Vec<_> = builds.iter().map(|make| (*make, room)).collect();
    let found = positions_over(&builds, &[10.0, 20.0, 30.0]);
    assert_eq!(found[0], [0.0, 0.0, 0.0]);
    assert_eq!(found[1], [10.0, 20.0, 30.0]);
    assert_eq!(found[2], [20.0, 30.0], "the first went");
    assert_eq!(found[3], [0.0, 20.0, 0.0, 30.0], "two came");
    assert_eq!(found[4], [30.0, 0.0, 20.0], "they changed places");
    assert_eq!(found[5], [0.0, 30.0], "one came back");
    assert_eq!(found[6], [30.0]);
}

// What is named inside an item is kept under its own name path as it is
// anywhere: a named scroller in an item keeps its reading position as the
// item's neighbours come and go, and so does an unnamed scroller beside
// it, which the item's name keeps. The item here is a column of the two.
#[test]
fn a_named_scroller_in_a_named_item_keeps_its_reading_position() {
    fn card(names: &'static [&'static str]) -> Element<'static, ()> {
        let made = |name: &'static str| {
            item(
                column(
                    Kind::GroupRelated,
                    [
                        scroller(block(100.0, 3000.0))
                            .up_to(Extent::lines(5))
                            .named("text"),
                        scroller(block(100.0, 3000.0))
                            .up_to(Extent::lines(5))
                            .into(),
                    ],
                ),
                name,
            )
        };
        stages(
            none(),
            column(Kind::SettingsCard, names.iter().copied().map(made)),
        )
        .into()
    }
    let room = Size::new(400.0, 900.0);
    let builds: [&dyn Fn() -> Element<'static, ()>; 4] = [
        &|| card(&["a", "b"]),
        &|| card(&["a", "b"]),
        &|| card(&["b"]),
        &|| card(&["x", "b"]),
    ];
    let builds: Vec<_> = builds.iter().map(|make| (*make, room)).collect();
    let found = positions_over(&builds, &[10.0, 20.0, 30.0, 40.0]);
    assert_eq!(found[1], [10.0, 20.0, 30.0, 40.0]);
    assert_eq!(found[2], [30.0, 40.0]);
    assert_eq!(found[3], [0.0, 0.0, 30.0, 40.0]);
}

/// A section whose card holds `items`: `(name, true)` a setting's row and
/// `(name, false)` a part that is not a row. Each holds something with
/// state, which is `stateful`'s to make.
fn section_of(
    items: &'static [(&'static str, bool)],
    stateful: fn() -> Part<'static, ()>,
) -> Element<'static, ()> {
    use crate::settings::{SettingRow, SettingsSection};
    let section = items.iter().fold(
        SettingsSection::new("section", "Section"),
        |section, (name, is_row)| {
            if *is_row {
                section.rows([(*name, SettingRow::new("Setting", stateful()))])
            } else {
                section.part(*name, stateful())
            }
        },
    );
    stages(none(), Part::from(section)).into()
}

/// Something with state and no name of its own: a scroller, whose reading
/// position stands for the state.
fn reads() -> Part<'static, ()> {
    scroller(block(100.0, 3000.0))
        .up_to(Extent::lines(5))
        .into()
}

// An item of a card keeps its state by its name, whatever it holds: a
// part that is not a setting's row as a row does. The card's items are
// two parts, each holding something with state. When the first goes, the
// second keeps its own; by place it would be given the first one's. And
// a part after two rows keeps its state when a row before it goes; by
// place it would stand where a row stood and start as new.
#[test]
fn an_item_that_is_not_a_row_keeps_its_state_by_its_name() {
    let room = Size::new(700.0, 900.0);
    let over = |builds: &[&dyn Fn() -> Element<'static, ()>], to: &[f32]| {
        let builds: Vec<_> = builds.iter().map(|make| (*make, room)).collect();
        positions_over(&builds, to)
    };
    let found = over(
        &[
            &|| section_of(&[("a", false), ("b", false)], reads),
            &|| section_of(&[("a", false), ("b", false)], reads),
            &|| section_of(&[("b", false)], reads),
            &|| section_of(&[("x", false), ("b", false)], reads),
        ],
        &[10.0, 20.0],
    );
    assert_eq!(found[1], [10.0, 20.0]);
    assert_eq!(found[2], [20.0], "the first part went");
    assert_eq!(found[3], [0.0, 20.0], "a part came before it");
    let found = over(
        &[
            &|| section_of(&[("r", true), ("s", true), ("p", false)], reads),
            &|| section_of(&[("r", true), ("s", true), ("p", false)], reads),
            &|| section_of(&[("s", true), ("p", false)], reads),
            &|| section_of(&[("p", false), ("s", true)], reads),
        ],
        &[10.0, 20.0, 30.0],
    );
    assert_eq!(found[1], [10.0, 20.0, 30.0]);
    assert_eq!(found[2], [20.0, 30.0], "the first row went");
    assert_eq!(
        found[3],
        [30.0, 20.0],
        "the part and the row changed places"
    );
}

/// Reads which of the things that can be focused has the keyboard's
/// focus, in order, and first gives it to the one numbered `focus`.
struct Focused {
    focus: Option<usize>,
    found: Vec<bool>,
}

impl cosmic::iced::advanced::widget::Operation for Focused {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation),
    ) {
        operate(self);
    }
    fn focusable(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        _: Rectangle,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
    ) {
        if self.focus == Some(self.found.len()) {
            state.focus();
        }
        self.found.push(state.is_focused());
    }
}

// The same with a text box in each part: the text box of `a` is being
// typed in when `a` goes, and `b`'s text box is not given its focus.
#[test]
fn a_text_box_in_an_item_is_not_given_the_focus_of_the_item_that_went() {
    fn text_box() -> Part<'static, ()> {
        part::unconverted(lay::child(|_| {
            cosmic::iced::widget::text_input("", "").into()
        }))
        .grows()
    }
    let room = Size::new(700.0, 900.0);
    let builds: [&dyn Fn() -> Element<'static, ()>; 3] = [
        &|| section_of(&[("a", false), ("b", false)], text_box),
        &|| section_of(&[("a", false), ("b", false)], text_box),
        &|| section_of(&[("b", false)], text_box),
    ];
    let mut renderer = renderer();
    let mut cache = Cache::default();
    let mut found = Vec::new();
    for (pass, make) in builds.iter().enumerate() {
        let mut ui = UserInterface::build(make(), room, cache, &mut renderer);
        let mut read = Focused {
            focus: (pass == 0).then_some(0),
            found: Vec::new(),
        };
        ui.operate(&renderer, &mut read);
        found.push(read.found);
        cache = ui.into_cache();
    }
    assert_eq!(found[0], [true, false]);
    assert_eq!(found[1], [true, false]);
    assert_eq!(found[2], [false], "a went, with its focus");
}

// One view shown twice in one window, as two panes each with a
// conversation: each keeps its own reading positions, with no word said.
// Which view a view is, it knows from the state the toolkit keeps for its
// root at its place in the tree of widgets, so the two scrollers named
// `cards` are kept under two keys.
//
// A view told which it is (`.instance`) is known by that value and not by
// its place: two told different values keep two positions, and two told
// the same value are one view to the kept state, of which the first to be
// built takes the position and the second starts at the top.
#[test]
fn two_instances_of_a_view_keep_their_own_reading_positions() {
    let panes = |told: Option<[u8; 2]>| {
        move || -> Element<'static, ()> {
            let pane = |which: usize| -> Element<'static, ()> {
                let view = stages(none(), scroller(block(100.0, 3000.0)).named("cards"));
                match told.and_then(|told| told.get(which).copied()) {
                    Some(told) => view.instance(told).into(),
                    None => view.into(),
                }
            };
            cosmic::iced::widget::row![
                widget::container(pane(0)).width(300),
                widget::container(pane(1)).width(300)
            ]
            .into()
        }
    };
    for told in [None, Some([1, 2])] {
        let found = positions(&panes(told), 4, &[10.0, 20.0]);
        assert_eq!(found[0], [0.0, 0.0], "{told:?}");
        for later in &found[1..] {
            assert_eq!(later, &[10.0, 20.0], "{told:?}");
        }
    }
    let found = positions(&panes(Some([7, 7])), 3, &[10.0, 20.0]);
    assert_eq!(found[1..], [[10.0, 0.0], [10.0, 0.0]]);
}

/// A pane 300 wide showing a conversation: a view with a scroller named
/// `cards`, told which it is where `told` is a value.
fn pane(told: Option<&'static str>) -> Element<'static, ()> {
    let view = stages(none(), scroller(block(100.0, 3000.0)).named("cards"));
    let view: Element<'static, ()> = match told {
        Some(told) => view.instance(told).into(),
        None => view.into(),
    };
    widget::container(view).width(300).into()
}

// With no word a view is known by its place in the window's tree of
// widgets, so a view built where another stood takes that view's reading
// positions. Told which it is, each view keeps its own, whatever stands
// where.
//
// Two panes, `a` at 500 and `b` at 20. Then pane `a` is closed, and `b`
// is built where `a` stood.
#[test]
fn a_view_built_where_another_stood_takes_its_positions_unless_told_which_it_is() {
    let room = Size::new(900.0, 500.0);
    let closing = |a: Option<&'static str>, b: Option<&'static str>| {
        let both =
            move || -> Element<'static, ()> { cosmic::iced::widget::row![pane(a), pane(b)].into() };
        let only_b = move || -> Element<'static, ()> { cosmic::iced::widget::row![pane(b)].into() };
        positions_over(
            &[
                (&both, room),
                (&both, room),
                (&only_b, room),
                (&only_b, room),
            ],
            &[500.0, 20.0],
        )
    };
    assert_eq!(
        closing(None, None)[1..],
        [vec![500.0, 20.0], vec![500.0], vec![500.0]]
    );
    assert_eq!(
        closing(Some("a"), Some("b"))[1..],
        [vec![500.0, 20.0], vec![20.0], vec![20.0]]
    );

    // The two panes change order: with no word each place keeps what it
    // had, so each view has the other's position.
    let reordering = |a: Option<&'static str>, b: Option<&'static str>| {
        let first =
            move || -> Element<'static, ()> { cosmic::iced::widget::row![pane(a), pane(b)].into() };
        let second =
            move || -> Element<'static, ()> { cosmic::iced::widget::row![pane(b), pane(a)].into() };
        positions_over(
            &[
                (&first, room),
                (&first, room),
                (&second, room),
                (&second, room),
            ],
            &[500.0, 20.0],
        )
    };
    assert_eq!(
        reordering(None, None)[1..],
        [[500.0, 20.0], [500.0, 20.0], [500.0, 20.0]]
    );
    assert_eq!(
        reordering(Some("a"), Some("b"))[1..],
        [[500.0, 20.0], [20.0, 500.0], [20.0, 500.0]]
    );

    // One pane shows conversation `x`, at 500, and then conversation `y`:
    // with no word `y` opens where `x` stood. Told which each is, `y`
    // opens at the top. The word does not keep the place of a view that
    // is not built: shown again, `x` starts at the top too.
    let another = |x: Option<&'static str>, y: Option<&'static str>| {
        let shows_x = move || pane(x);
        let shows_y = move || pane(y);
        positions_over(
            &[
                (&shows_x, room),
                (&shows_x, room),
                (&shows_y, room),
                (&shows_x, room),
            ],
            &[500.0],
        )
    };
    assert_eq!(another(None, None)[1..], [[500.0], [500.0], [500.0]]);
    assert_eq!(another(Some("x"), Some("y"))[1..], [[500.0], [0.0], [0.0]]);
}

// A value a view is told is not read within the view that holds it. Two
// inner views told one value are one view to the kept state even inside
// two outer views told different values: the first built takes the
// position and the second starts at the top. With no word the two inner
// views are at two places and keep two.
#[test]
fn two_inner_views_told_one_value_are_one_view_in_two_outer_views_too() {
    let outer = |told: &'static str, inner: Option<u8>| -> Element<'static, ()> {
        let view: Element<'static, ()> = stages(none(), view_in_a_leaf(inner).named("pane"))
            .instance(told)
            .into();
        widget::container(view).width(300).into()
    };
    let window = |inner: Option<u8>| {
        move || -> Element<'static, ()> {
            cosmic::iced::widget::row![outer("left", inner), outer("right", inner)].into()
        }
    };
    let found = positions(&window(Some(0)), 3, &[10.0, 20.0]);
    assert_eq!(found[1..], [[10.0, 0.0], [10.0, 0.0]]);
    let found = positions(&window(None), 3, &[10.0, 20.0]);
    assert_eq!(found[1..], [[10.0, 20.0], [10.0, 20.0]]);
}

/// A view inside a leaf: a scroller named `cards`, in a box 200 by 100.
/// The view is told which it is where `told` is a value.
fn view_in_a_leaf(told: Option<u8>) -> Part<'static, ()> {
    part::unconverted(lay::child(move |_| {
        let view = stages(none(), scroller(block(100.0, 3000.0)).named("cards"));
        let view: Element<'static, ()> = match told {
            Some(told) => view.instance(told).into(),
            None => view.into(),
        };
        widget::container(view).width(200).height(100).into()
    }))
}

// Two leaves of one view, each holding a view with a scroller named
// `cards`: a view inside a leaf is a view of its own, with its own state
// at its own place, so the two keep two reading positions with no word
// said. The same where each leaf is in a named scroller of the outer view,
// whose kept state holds the inner view's.
#[test]
fn two_views_inside_leaves_keep_their_own_reading_positions() {
    let beside = || -> Element<'static, ()> {
        stages(
            none(),
            row(
                Kind::GroupSeparate,
                [
                    view_in_a_leaf(None).named("left"),
                    view_in_a_leaf(None).named("right"),
                ],
            ),
        )
        .into()
    };
    let found = positions(&beside, 4, &[10.0, 20.0]);
    for later in &found[1..] {
        assert_eq!(later, &[10.0, 20.0]);
    }
    // Each leaf in a scroller of the outer view: the inner scroller comes
    // before the one that holds it.
    let in_scrollers = || -> Element<'static, ()> {
        let held = |name: &'static str| {
            scroller(view_in_a_leaf(None))
                .up_to(Extent::lines(9))
                .named(name)
        };
        stages(
            none(),
            row(Kind::GroupSeparate, [held("left"), held("right")]),
        )
        .into()
    };
    let found = positions(&in_scrollers, 4, &[10.0, 0.0, 20.0, 0.0]);
    for later in &found[1..] {
        assert_eq!(later, &[10.0, 0.0, 20.0, 0.0]);
    }
}

// What the toolkit keeps by place is lost when the place changes. A view
// inside a leaf of another view is at another place whenever the outer
// view shows a stage that builds the leaf elsewhere: it is then a new
// view, and its scroller starts at the top, with nothing said. Told which
// it is (`.instance`), it is the same view wherever it is built, and keeps
// its place.
//
// Wide, the leaf is beside a block; narrow, the same leaf is in a
// scroller of the outer view, which comes after it in the order read.
#[test]
fn a_view_inside_a_leaf_keeps_its_place_across_the_outer_stages_only_where_it_is_told_which_it_is()
{
    let view = |told: Option<u8>| {
        move || -> Element<'static, ()> {
            stages(
                [row(
                    Kind::GroupSeparate,
                    [
                        block(300.0, 20.0).into(),
                        view_in_a_leaf(told).named("pane"),
                    ],
                )],
                scroller(column(
                    Kind::GroupSeparate,
                    [view_in_a_leaf(told).named("pane")],
                ))
                .named("page"),
            )
            .into()
        }
    };
    let rooms = [900.0, 900.0, 300.0, 300.0, 900.0].map(|width| Size::new(width, 500.0));
    assert_eq!(
        positions_in(&view(Some(1)), &rooms, &[50.0]),
        [
            vec![0.0],
            vec![50.0],
            vec![50.0, 0.0],
            vec![50.0, 0.0],
            vec![50.0]
        ]
    );
    assert_eq!(
        positions_in(&view(None), &rooms, &[50.0]),
        [
            vec![0.0],
            vec![50.0],
            vec![0.0, 0.0],
            vec![0.0, 0.0],
            vec![0.0]
        ]
    );
}

// Two parts with one whole name path in one stage are a mistake, because a
// name path is how the specification's test and the kept state find a
// part. Under different holders the same name is two paths, and no
// mistake.
#[test]
fn one_name_path_used_twice_in_a_stage_is_reported() {
    let room = Size::new(900.0, 500.0);
    let twice = stages(
        none(),
        row(
            Kind::GroupSeparate,
            [half("side", "text"), half("side", "text")],
        )
        .named("page"),
    );
    assert_eq!(
        said(&twice, room),
        [
            "stage 0: the name path `page/side` is used by 2 parts",
            "stage 0: the name path `page/side/text` is used by 2 parts",
        ]
    );
    let apart = stages(
        none(),
        row(
            Kind::GroupSeparate,
            [half("left", "text"), half("right", "text")],
        )
        .named("page"),
    );
    assert_eq!(said(&apart, room), Vec::<String>::new());
}

/// A group that is fixed, of a label that could shrink and a block: it
/// keeps what it prefers, which is wider than the rooms below.
fn fixed_group() -> Part<'static, ()> {
    row(
        Kind::GroupRelated,
        [
            Label::new(LONG).shrinks_to(measure::LABEL),
            block(50.0, 20.0).into(),
        ],
    )
    .fixed()
}

// A page that scrolls holds a heading and a scroller whose content, a
// group that is fixed, is wider than the room. What a scroller scrolls is
// a part of the stage, so the page can be no narrower than the group, and
// it is the page that does not fit: the stage has no plan in the room, is
// laid out in the room it needs and scrolled by the view, with the heading
// and the group both laid out, and the one problem names the page.
#[test]
fn a_page_whose_scrollers_content_is_too_wide_is_laid_out_whole_and_said_not_to_fit() {
    let renderer = renderer();
    let room = Size::new(260.0, 400.0);
    let inner: [(&str, Part<'static, ()>); 2] = [
        (
            "up to",
            scroller(fixed_group().named("group"))
                .ranges_from(Extent::lines(2))
                .up_to(Extent::lines(5))
                .named("inner"),
        ),
        (
            "plain",
            scroller(fixed_group().named("group")).named("inner"),
        ),
    ];
    for (what, inner) in inner {
        let group: lay::Child<'static, ()> = fixed_group().into();
        let wide = group.query(Level::Preferred, &renderer).preferred;
        assert!(wide.width > room.width, "{wide:?}");
        let view = stages(
            none(),
            scroller(column(
                Kind::GroupSeparate,
                [block(100.0, 30.0).named("heading"), inner],
            ))
            .named("page"),
        );
        let shown = view.shown(&renderer, room);
        assert_eq!((shown.stage(), shown.scrolled()), (Some(0), true), "{what}");
        // One problem, of the stage: what a scroller scrolls is a part
        // of the stage, so the page is as narrow as its content can be
        // and no narrower, and it is the page that does not fit the
        // room, as a stage with no scroller in it is said not to.
        let problems: Vec<_> = view
            .problems(&renderer, room)
            .into_iter()
            .filter(|problem| problem.mistake != Mistake::ScrollerAtItsFloor)
            .map(|problem| (problem.part, problem.holder, problem.mistake))
            .collect();
        assert_eq!(
            problems,
            [(
                "page".to_owned(),
                String::new(),
                Mistake::DoesNotFit {
                    shown: ShownInstead::Scrolled
                }
            )],
            "{what}"
        );
        let drawn = drawn_in(view, &renderer, room);
        assert!(has(&drawn, 100.0, 30.0), "{what}: {drawn:?}");
        assert!(has(&drawn, wide.width, wide.height), "{what}: {drawn:?}");
    }
}

/// A component planned 40 by 20 whose decoration makes it larger: what
/// decorates it adds 4 all round, which its plan does not know.
fn comes_out_larger<M: 'static>() -> lay::Child<'static, M> {
    lay::child(|_| widget::Space::new().width(40).height(20).into())
        .map_view(|content| widget::container(content).padding(4).into())
}

// A component that recovers by its own list of stages does not change the
// view's stage. The component is a list of the layout module, which
// refuses a stage whose widgets do not come out as planned: its first
// stage is refused so when it is laid out, and its second is shown whole.
// The view keeps its first stage, not scrolled, and has no problem: what a
// component's own list does is the component's.
#[test]
fn a_component_that_recovers_by_its_own_stages_does_not_refuse_the_views() {
    let renderer = renderer();
    let component = || {
        part::unconverted(
            lay::child(|_| {
                Element::from(
                    lay::stages(vec![
                        lay::Stage::new(
                            Level::Preferred,
                            lay::column_child(vec![comes_out_larger()], 0.0),
                        ),
                        lay::Stage::new(Level::Preferred, Part::from(block(100.0, 20.0)).into()),
                    ])
                    .width(Length::Shrink)
                    .height(Length::Fixed(60.0)),
                )
            })
            .preferred_width(100.0),
        )
        .named("component")
    };
    let view = stages(
        [column(Kind::GroupSeparate, [component()]).named("first")],
        block(30.0, 10.0).named("last"),
    );
    let room = Size::new(100.0, 300.0);
    let shown = view.shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(0), false));
    assert_eq!(shown.faults(), []);
    assert_eq!(said(&view, room), Vec::<String>::new());
    let drawn = drawn_in(view, &renderer, room);
    assert!(has(&drawn, 100.0, 20.0), "{drawn:?}");
}

// A view that is right has nothing reported. More width can cost a stage
// height: an own root chooses by width alone, and can be higher where it
// is wider. Here the first stage is 60 high from 300 wide, so in 400 by 25
// the last stage is the one shown, whole, and nothing is reported of it.
#[test]
fn a_stage_that_is_chosen_is_not_reported() {
    let renderer = renderer();
    let view = stages(
        [own_root(
            [Part::from(block(300.0, 60.0))],
            Part::from(block(100.0, 20.0)),
        )
        .named("first")],
        block(120.0, 20.0).named("last"),
    );
    let room = Size::new(400.0, 25.0);
    let shown = view.shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(1), false));
    assert_eq!(said(&view, room), Vec::<String>::new());
}

// A scroller at its floor is a mistake only where content is hidden there.
// Notes 5 high in a scroller whose floor is two lines show whole, and
// nothing is reported; notes of 900 in the same scroller are hidden but
// for two lines, and that is reported.
#[test]
fn a_scroller_at_its_floor_that_hides_nothing_is_not_reported() {
    let renderer = renderer();
    let view = |content: f32| -> View<'static, ()> {
        stages(
            none(),
            column(
                Kind::GroupRelated,
                [scroller(block(50.0, content))
                    .ranges_from(Extent::lines(2))
                    .named("notes")],
            )
            .named("page"),
        )
    };
    let floor = Extent::<High>::lines(2).pixels();
    let room = Size::new(300.0, floor);
    assert_eq!(said(&view(5.0), room), Vec::<String>::new());
    assert_eq!(said(&view(floor), room), Vec::<String>::new());
    let hidden: Vec<Mistake> = view(900.0)
        .problems(&renderer, room)
        .into_iter()
        .map(|problem| problem.mistake)
        .collect();
    assert_eq!(hidden, [Mistake::ScrollerAtItsFloor]);
}

// The problems say what happened. A stage that is too wide for the room as
// a whole gives way to the next, and that is what a list of stages is for:
// here the first stage's list is too wide, which the stage's own least
// width says, so the stage has no plan there, the last stage is shown
// whole, and nothing is said, with a scroller in the stage as without one.
#[test]
fn a_stage_too_wide_for_the_room_gives_way_and_is_not_reported() {
    let renderer = renderer();
    let view = stages(
        [column(
            Kind::GroupSeparate,
            [scroller(fixed_group().named("group")).named("list")],
        )
        .named("first")],
        column(
            Kind::GroupSeparate,
            [scroller(block(230.0, 900.0)).named("other")],
        )
        .named("last"),
    );
    let room = Size::new(260.0, 300.0);
    let shown = view.shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(1), false));
    let [Refused { stage: 0, why }] = shown.refused() else {
        panic!("the first stage gave way: {:?}", shown.refused());
    };
    // It is the stage's root that is too wide, and for width.
    assert_eq!(
        (why.dimension(), why.path()),
        (Some(Dimension::Width), &[][..])
    );
    assert_eq!(said(&view, room), Vec::<String>::new());
}

/// A line of text 19.6 high, a height that is not a whole number: a text
/// that names no size, at the renderer's 14 (`Unsized`). A label's line is
/// a whole number of pixels at every interface size, and these tests are
/// of sums of heights that are not. It shares width as a label does: it
/// shrinks to the label floor and grows, so that a column of them holds
/// parts that share its width.
fn line(n: usize) -> Part<'static, ()> {
    Unsized(format!("Line {n}"))
        .shrinks_to(measure::LABEL)
        .grows()
}

#[test]
fn a_line_of_these_tests_is_not_a_whole_number_high() {
    let shown = stages(none(), line(0).named("line")).shown(&renderer(), Size::new(360.0, 180.0));
    let high = named(&shown.boxes(), "line").height;
    assert!((high - 19.6).abs() < 0.001, "{high}");
}

// A view's last stage is shown whatever the room: a page far higher than
// its window is shown scrolled, never nothing. To show it, the page is
// planned in the height it says it needs, which is a sum of heights that
// are not whole and comes to several thousand for a long page. The engine
// compares that same sum with the room (`household_layout::allocation`,
// "How a fit is decided"), so the page fits it however many lines it has.
#[test]
fn a_long_last_stage_in_a_low_window_is_never_blank() {
    let renderer = renderer();
    let mut blank = Vec::new();
    for kind in [
        Kind::GroupRelated,
        Kind::GroupSeparate,
        Kind::Toolbar,
        Kind::ListRow,
        Kind::Card,
    ] {
        for lines in 1..=200_usize {
            let view = stages(none(), column(kind, (0..lines).map(line)).named("page"));
            if view.shown(&renderer, Size::new(360.0, 180.0)).stage() != Some(0) {
                blank.push((kind, lines));
            }
        }
    }
    assert_eq!(blank, [], "{} blank", blank.len());
}

// The same for a page of cards, each a frame round a column of lines, and
// for one page in every height of window.
#[test]
fn a_page_of_cards_in_a_low_window_is_never_blank() {
    let renderer = renderer();
    let mut blank = Vec::new();
    for cards in 1..=20_usize {
        for rows in 1..=12_usize {
            let card = |_| -> Part<'static, ()> {
                frame(Kind::Card, column(Kind::ListRow, (0..rows).map(line)))
            };
            let view = stages(
                none(),
                column(Kind::GroupSeparate, (0..cards).map(card)).named("page"),
            );
            if view.shown(&renderer, Size::new(360.0, 180.0)).stage() != Some(0) {
                blank.push((cards, rows));
            }
        }
    }
    assert_eq!(blank, [], "{} blank", blank.len());
}

#[test]
fn a_page_is_never_blank_in_any_height_of_window() {
    let renderer = renderer();
    let mut blank = Vec::new();
    for lines in (20..=140_usize).step_by(4) {
        for height in (180..=1400_u16).step_by(61) {
            let view = stages(
                none(),
                column(Kind::GroupRelated, (0..lines).map(line)).named("page"),
            );
            let room = Size::new(360.0, f32::from(height));
            if view.shown(&renderer, room).stage() != Some(0) {
                blank.push((lines, height));
            }
        }
    }
    assert_eq!(blank, [], "{} blank", blank.len());
}

// A view that shows nothing says so, once, of the part its last stage's
// failure names, and nothing in it is said to be scrolled. Here the first
// stage is too wide for the room and the last has no plan in any room: it
// holds a scroller whose range ends below its floor, which no room cures.
#[test]
fn a_view_that_shows_nothing_says_so() {
    let renderer = renderer();
    let view = stages(
        [block(400.0, 20.0).named("wide")],
        column(
            Kind::GroupRelated,
            [scroller(block(50.0, 900.0))
                .ranges_from(Extent::lines(5))
                .up_to(Extent::lines(2))
                .named("notes")],
        )
        .named("page"),
    );
    let room = Size::new(300.0, 400.0);
    let shown = view.shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (None, false));
    assert_eq!(
        shown
            .refused()
            .iter()
            .map(|refused| refused.stage)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    let found: Vec<_> = view
        .problems(&renderer, room)
        .into_iter()
        .map(|problem| (problem.stage, problem.part, problem.mistake))
        .collect();
    assert!(
        matches!(
            found.as_slice(),
            [
                (1, range, Mistake::RangeEndsBelowItsFloor { .. }),
                (
                    1,
                    nothing,
                    Mistake::DoesNotFit {
                        shown: ShownInstead::Nothing
                    }
                )
            ] if range == "page/notes" && nothing == "page"
        ),
        "{found:#?}"
    );
    assert_eq!(
        said(&view, room).get(1).map(String::as_str),
        Some("stage 1: `page` in the stage does not fit: nothing is shown")
    );
}

/// A button 100 by 30 that sends its number.
#[derive(Clone, Value)]
struct Press(On<u8>);

impl<'a> Leaf<'a, u8> for Press {
    fn view(&self, _: Level) -> Element<'a, u8> {
        cosmic::iced::widget::button(widget::Space::new().width(100).height(30))
            .padding(0)
            .on_press_maybe(self.0.get())
            .into()
    }
}

/// A text field 100 wide, found by its number (`field-3`), whose typing
/// sends that number.
#[derive(Clone, Value)]
struct Field(u8);

impl<'a> Leaf<'a, u8> for Field {
    fn view(&self, _: Level) -> Element<'a, u8> {
        let me = self.0;
        cosmic::iced::widget::text_input("", "abc")
            .id(widget::Id::new(format!("field-{me}")))
            .on_input(move |_| me)
            .width(100)
            .into()
    }
}

/// The id of the field of that number.
fn field(n: u8) -> widget::Id {
    widget::Id::new(format!("field-{n}"))
}

/// A slider 180 wide from 0 to 100, at 50, that sends where it is put.
#[derive(Clone, Value)]
struct Slide;

impl<'a> Leaf<'a, u8> for Slide {
    fn view(&self, _: Level) -> Element<'a, u8> {
        cosmic::iced::widget::slider(0..=100_u8, 50, |value| value)
            .width(180)
            .into()
    }
}

type Ui<'a> = UserInterface<'a, u8, cosmic::Theme, Renderer>;

/// Carry `operation` out on `ui`, and what it chains to.
fn operate(
    ui: &mut Ui<'_>,
    renderer: &Renderer,
    operation: impl cosmic::iced::advanced::widget::Operation + 'static,
) {
    use cosmic::iced::advanced::widget::operation::Outcome;
    let mut operation: Box<dyn cosmic::iced::advanced::widget::Operation> = Box::new(operation);
    loop {
        ui.operate(renderer, operation.as_mut());
        match operation.finish() {
            Outcome::Chain(next) => operation = next,
            Outcome::None | Outcome::Some(()) => break,
        }
    }
}

/// How many parts of `ui` can take the focus, and which has it.
fn focusable(ui: &mut Ui<'_>, renderer: &Renderer) -> (usize, Option<usize>) {
    use cosmic::iced::advanced::widget::operation::{Operation as _, Outcome, focusable};
    let mut count = focusable::count();
    ui.operate(
        renderer,
        &mut cosmic::iced::advanced::widget::operation::black_box(&mut count),
    );
    match count.finish() {
        Outcome::Some(count) => (count.total, count.focused),
        Outcome::None | Outcome::Chain(_) => (0, None),
    }
}

/// What `events` send, with the pointer at `cursor`.
fn send(
    ui: &mut Ui<'_>,
    renderer: &mut Renderer,
    events: &[Event],
    cursor: mouse::Cursor,
) -> Vec<u8> {
    let mut messages = Vec::new();
    let _ = ui.update(
        events,
        cursor,
        renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut messages,
    );
    messages
}

/// What one press of the key `x` sends: the number of each field that
/// takes it.
fn typed(ui: &mut Ui<'_>, renderer: &mut Renderer) -> Vec<u8> {
    use cosmic::iced::keyboard;
    let key = keyboard::Key::Character("x".into());
    let pressed = Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyX),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: Some("x".into()),
        repeat: false,
    });
    send(ui, renderer, &[pressed], mouse::Cursor::Unavailable)
}

/// Every scrollable's offset down, in the order an operation meets them:
/// a scrollable offers what it holds before itself, so innermost first.
fn offsets_down(ui: &mut Ui<'_>, renderer: &Renderer) -> Vec<f32> {
    let mut read = Offsets {
        to: Vec::new(),
        found: Vec::new(),
    };
    ui.operate(renderer, &mut read);
    read.found
}

/// What a click at `at` sends, and the pointer's shape there, over a real
/// `UserInterface`.
pub(super) fn click(
    root: Element<'static, u8>,
    room: Size,
    at: Point,
) -> (Vec<u8>, mouse::Interaction) {
    let mut renderer = renderer();
    let mut ui = UserInterface::build(root, room, Cache::default(), &mut renderer);
    let mut messages = Vec::new();
    let (state, _) = ui.update(
        &[
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        mouse::Cursor::Available(at),
        &mut renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut messages,
    );
    let interaction = match state {
        cosmic::iced::runtime::user_interface::State::Updated {
            mouse_interaction, ..
        } => mouse_interaction,
        cosmic::iced::runtime::user_interface::State::Outdated => mouse::Interaction::None,
    };
    (messages, interaction)
}

// What is not drawn takes no click. A view 100 wide stands beside a
// neighbour; its last stage is 100 and a button, so the stage is scrolled
// by the view and the button lies at 124 to 224 in what scrolls, beyond
// the view's edge and over the neighbour. A click at 150 is the
// neighbour's alone, and the pointer has the neighbour's shape, not the
// hidden button's: the edge is a scrollable's, which tells its content
// that a pointer outside its box is nowhere. Inside the edge the view's
// own button still takes its click.
#[test]
fn a_click_beyond_a_scrolled_views_edge_is_not_the_hidden_parts() {
    let press = |n| -> Part<'static, u8> { Press(On::message(n)).into() };
    let neighbour = || -> Element<'static, u8> {
        cosmic::iced::widget::button(widget::Space::new().width(300).height(30))
            .padding(0)
            .on_press(2)
            .into()
    };
    let beside = |view: Element<'static, u8>| -> Element<'static, u8> {
        cosmic::iced::widget::row![widget::container(view).width(100), neighbour()].into()
    };
    let room = Size::new(400.0, 200.0);
    let hidden = || row(Kind::GroupSeparate, [block(100.0, 30.0).into(), press(1)]);
    let at = Point::new(150.0, 15.0);
    // The neighbour alone, for the pointer's shape over it.
    let (alone, shape) = click(beside(widget::Space::new().width(100).into()), room, at);
    assert_eq!(alone, [2]);
    let view: View<'static, u8> = stages(Vec::<Part<'static, u8>>::new(), hidden());
    assert!(
        view.shown(&renderer(), Size::new(100.0, 200.0)).scrolled(),
        "the stage is wider than the view"
    );
    assert_eq!(click(beside(view.into()), room, at), (vec![2], shape));
    // Beside nothing, the pointer over the hidden button has no shape of
    // the button's, and the click is nobody's.
    let beside_nothing = |view: Element<'static, u8>| -> Element<'static, u8> {
        cosmic::iced::widget::row![
            widget::container(view).width(100),
            widget::Space::new().width(300).height(30)
        ]
        .into()
    };
    let view: View<'static, u8> = stages(Vec::<Part<'static, u8>>::new(), hidden());
    assert_eq!(
        click(beside_nothing(view.into()), room, at),
        (vec![], mouse::Interaction::default())
    );
    // Inside the edge a view's own button is pressed as before.
    let seen: View<'static, u8> = stages(
        Vec::<Part<'static, u8>>::new(),
        row(Kind::GroupSeparate, [press(1), block(100.0, 30.0).into()]),
    );
    assert_eq!(
        click(beside(seen.into()), room, Point::new(50.0, 15.0)).0,
        [1]
    );
}

// Nothing of the kit stands between the pointer and a part: a view's own
// edge, where its last stage is scrolled, is a scrollable's, and a drag
// there does what it does in any scrollable. The view is 200 wide beside
// empty space; the heading makes its one stage fit (100) or 10 too wide
// (210).
//
// A scroller's bar that is held follows the pointer out of the view, in a
// scrolled view as in one that fits. A slider follows the pointer inside
// the view and lets go when the pointer leaves it: iced's slider ends its
// drag where the pointer leaves the viewport it is given
// (`iced_widget::slider`, "outside"), which under a scrollable is the
// scrollable's box and otherwise the window. So in a view that fits it
// lets go at the window's edge, and in a scrolled view at the view's.
#[test]
fn a_drag_that_began_in_a_scrolled_view_goes_on_outside_it() {
    let beside = |view: View<'static, u8>| -> Element<'static, u8> {
        cosmic::iced::widget::row![
            widget::container(Element::from(view)).width(200),
            widget::Space::new().width(200).height(30)
        ]
        .into()
    };
    let room = Size::new(400.0, 400.0);
    let moved = |to: Point| Event::Mouse(mouse::Event::CursorMoved { position: to });
    let pressed = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let scrolled =
        |view: View<'static, u8>| view.shown(&renderer(), Size::new(200.0, 400.0)).scrolled();

    // A slider, held at its middle and taken to 120, then out of the view
    // to 230, then back into it to 60: what each move sends.
    let slider = |wide: f32| {
        column(
            Kind::GroupRelated,
            [block(wide, 20.0).into(), Part::from(Slide)],
        )
    };
    let slid = |wide: f32| -> Vec<Vec<u8>> {
        let mut renderer = renderer();
        let view: View<'static, u8> = stages(Vec::<Part<'static, u8>>::new(), slider(wide));
        let mut ui = UserInterface::build(beside(view), room, Cache::default(), &mut renderer);
        [(90.0, true), (120.0, false), (230.0, false), (60.0, false)]
            .into_iter()
            .map(|(x, down)| {
                let at = Point::new(x, 36.0);
                let mut events = vec![moved(at)];
                if down {
                    events.push(pressed.clone());
                }
                send(
                    &mut ui,
                    &mut renderer,
                    &events,
                    mouse::Cursor::Available(at),
                )
            })
            .collect()
    };
    assert!(!scrolled(stages(
        Vec::<Part<'static, u8>>::new(),
        slider(100.0)
    )));
    assert!(scrolled(stages(
        Vec::<Part<'static, u8>>::new(),
        slider(210.0)
    )));
    let (fits, scrolled_by_the_view) = (slid(100.0), slid(210.0));
    let [pressed_at_50, to_120, out, back] = fits.as_slice() else {
        panic!("four moves: {fits:?}");
    };
    assert!(pressed_at_50.is_empty() && !to_120.is_empty(), "{fits:?}");
    assert!(*out == [100] && !back.is_empty(), "{fits:?}");
    assert_eq!(
        scrolled_by_the_view,
        [vec![], to_120.clone(), vec![], vec![]]
    );

    // The bar of a scroller in the view, held and taken down inside the
    // view, and then further down with the pointer 30 beside the view:
    // where the scroller is after each move.
    let list = |wide: f32| {
        column(
            Kind::GroupRelated,
            [
                block(wide, 20.0).into(),
                scroller(block(150.0, 3000.0)).fixed().named("list"),
            ],
        )
    };
    let dragged = |wide: f32| -> [Option<f32>; 2] {
        let mut renderer = renderer();
        let view: View<'static, u8> = stages(Vec::<Part<'static, u8>>::new(), list(wide));
        let mut ui = UserInterface::build(beside(view), room, Cache::default(), &mut renderer);
        let start = Point::new(146.0, 40.0);
        send(
            &mut ui,
            &mut renderer,
            &[moved(start), pressed.clone()],
            mouse::Cursor::Available(start),
        );
        [Point::new(146.0, 140.0), Point::new(230.0, 240.0)].map(|to| {
            send(
                &mut ui,
                &mut renderer,
                &[moved(to)],
                mouse::Cursor::Available(to),
            );
            // The list is the innermost scrollable, and so the first.
            offsets_down(&mut ui, &renderer).first().copied()
        })
    };
    assert!(!scrolled(stages(
        Vec::<Part<'static, u8>>::new(),
        list(100.0)
    )));
    assert!(scrolled(stages(
        Vec::<Part<'static, u8>>::new(),
        list(210.0)
    )));
    let fits = dragged(100.0);
    let [Some(inside), Some(outside)] = fits else {
        panic!("the list is a scrollable: {fits:?}");
    };
    assert!(0.0 < inside && inside < outside, "{fits:?}");
    assert_eq!(dragged(210.0), fits);
}

// Every field of a view can take the focus, in a view whose stage is
// scrolled as in one whose stage fits: no operation is filtered on its way
// to a part. The page is a heading over a scroller of twenty fields, in
// 300 by 300; a heading 310 wide makes the stage 10 too wide, so the view
// scrolls it. All twenty are offered to Tab, a field far down the scroller
// takes the focus by its id and is the one typed into, and Tab then moves
// the focus from that field, which had it, to the next and to no other.
#[test]
fn every_field_of_a_scrolled_view_can_take_the_focus() {
    use cosmic::iced::advanced::widget::operation::focusable::{focus, focus_next};
    let room = Size::new(300.0, 300.0);
    let fields = || (0..20_u8).map(|n| Part::from(Field(n)));
    let under_a_heading = |wide: f32| -> Part<'static, u8> {
        column(
            Kind::GroupRelated,
            [
                block(wide, 20.0).into(),
                scroller(column(Kind::GroupRelated, fields())).named("list"),
            ],
        )
    };
    // The third page fits its room but for one small scroller at the end
    // of its list, whose content is 10 too wide.
    let with_a_wide_part_deep_in_it = || -> Part<'static, u8> {
        let wide: Part<'static, u8> = row(Kind::GroupRelated, [block(310.0, 20.0).into()]);
        let mut parts: Vec<Part<'static, u8>> = fields().collect();
        parts.push(scroller(wide).up_to(Extent::lines(3)).named("wide"));
        column(
            Kind::GroupRelated,
            [scroller(column(Kind::GroupRelated, parts)).named("list")],
        )
    };
    let pages: [(&str, Part<'static, u8>, bool); 3] = [
        ("fits", under_a_heading(100.0), false),
        ("a heading 10 too wide", under_a_heading(310.0), true),
        (
            "a part 10 too wide deep in the list",
            with_a_wide_part_deep_in_it(),
            true,
        ),
    ];
    for (what, page, scrolled) in pages {
        let mut renderer = renderer();
        let view =
            || -> View<'static, u8> { stages(Vec::<Part<'static, u8>>::new(), page.clone()) };
        assert_eq!(view().shown(&renderer, room).scrolled(), scrolled, "{what}");
        let mut ui =
            UserInterface::build(Element::from(view()), room, Cache::default(), &mut renderer);
        assert_eq!(focusable(&mut ui, &renderer), (20, None), "{what}");
        operate(&mut ui, &renderer, focus::<()>(field(15)));
        assert_eq!(focusable(&mut ui, &renderer), (20, Some(15)), "{what}");
        assert_eq!(typed(&mut ui, &mut renderer), [15], "{what}");
        operate(&mut ui, &renderer, focus_next::<()>());
        assert_eq!(focusable(&mut ui, &renderer), (20, Some(16)), "{what}");
        assert_eq!(typed(&mut ui, &mut renderer), [16], "{what}");
    }
}

// One key press reaches one field. Two fields stand side by side; in a
// narrow window the view scrolls its stage and the second field is out of
// sight, where it can be scrolled to. It takes the focus there by its id
// and it alone is typed into; focus given to the first field is taken from
// the second; and taking the focus away leaves no field typed into.
//
// Where the window crosses the stage's least width, the stage goes into
// the view's scrollable or comes out of it, which is another place in the
// tree of widgets: what its widgets keep for themselves, the focus among
// it, starts again there. So a field focused in the wide window is not
// typed into in the narrow one, nor the other way.
#[test]
fn one_key_press_reaches_one_field() {
    use cosmic::iced::advanced::widget::operation::focusable::{focus, unfocus};
    let mut renderer = renderer();
    let view = || -> View<'static, u8> {
        stages(
            Vec::<Part<'static, u8>>::new(),
            row(Kind::GroupSeparate, [Field(1).into(), Field(2).into()]),
        )
    };
    let (wide, narrow) = (Size::new(400.0, 100.0), Size::new(110.0, 100.0));
    assert!(!view().shown(&renderer, wide).scrolled());
    assert!(view().shown(&renderer, narrow).scrolled());
    let build = |room: Size, cache: Cache, renderer: &mut Renderer| {
        UserInterface::build(Element::from(view()), room, cache, renderer)
    };
    // In the narrow window, and in it again after a rebuild.
    let mut ui = build(narrow, Cache::default(), &mut renderer);
    operate(&mut ui, &renderer, focus::<()>(field(2)));
    assert_eq!(focusable(&mut ui, &renderer), (2, Some(1)));
    assert_eq!(typed(&mut ui, &mut renderer), [2]);
    let mut ui = build(narrow, ui.into_cache(), &mut renderer);
    assert_eq!(typed(&mut ui, &mut renderer), [2]);
    operate(&mut ui, &renderer, focus::<()>(field(1)));
    assert_eq!(focusable(&mut ui, &renderer), (2, Some(0)));
    assert_eq!(typed(&mut ui, &mut renderer), [1]);
    operate(&mut ui, &renderer, unfocus::<()>());
    assert_eq!(focusable(&mut ui, &renderer), (2, None));
    assert_eq!(typed(&mut ui, &mut renderer), Vec::<u8>::new());
    // Across the stage's least width, either way.
    operate(&mut ui, &renderer, focus::<()>(field(2)));
    let mut ui = build(wide, ui.into_cache(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (2, None));
    assert_eq!(typed(&mut ui, &mut renderer), Vec::<u8>::new());
    operate(&mut ui, &renderer, focus::<()>(field(2)));
    assert_eq!(typed(&mut ui, &mut renderer), [2]);
    let mut ui = build(narrow, ui.into_cache(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (2, None));
    assert_eq!(typed(&mut ui, &mut renderer), Vec::<u8>::new());
}

// A named scroller keeps its place where its view's last stage goes into
// the view's own scrollable and comes out of it, as it does across two
// stages: it is kept by its name. One with no name is kept by its place
// in the tree, which is another inside the view's scrollable, and starts
// again. The page is a heading over a list; 300 wide it fits, and 200
// wide the heading does not.
#[test]
fn a_named_scroller_keeps_its_place_where_its_stage_is_scrolled_by_the_view() {
    let page = |name: Option<&'static str>| {
        move || -> Element<'static, ()> {
            let list = scroller(block(100.0, 3000.0));
            let list: Part<'static, ()> = match name {
                Some(name) => list.named(name),
                None => list.into(),
            };
            stages(
                none(),
                column(Kind::GroupRelated, [block(250.0, 20.0).into(), list]),
            )
            .into()
        }
    };
    let rooms = [300.0, 300.0, 200.0, 300.0].map(|width| Size::new(width, 400.0));
    // The list is the innermost scrollable each time, and so the first an
    // operation meets.
    let places = |make: &dyn Fn() -> Element<'static, ()>| -> Vec<Option<f32>> {
        let mut renderer = renderer();
        let mut cache = Cache::default();
        let mut found = Vec::new();
        for (pass, room) in rooms.into_iter().enumerate() {
            let mut ui = UserInterface::build(make(), room, cache, &mut renderer);
            let mut read = Offsets {
                to: if pass == 0 { vec![700.0] } else { Vec::new() },
                found: Vec::new(),
            };
            ui.operate(&renderer, &mut read);
            found.push(read.found.first().copied());
            cache = ui.into_cache();
        }
        found
    };
    assert_eq!(
        places(&page(Some("list"))),
        [Some(0.0), Some(700.0), Some(700.0), Some(700.0)]
    );
    assert_eq!(
        places(&page(None)),
        [Some(0.0), Some(700.0), Some(0.0), Some(0.0)]
    );
}

// A stage of a view that ranges in height is given the view's height: a
// scroller that is a stage by itself is as high as the room, and is not
// left at its floor or at its content's height. The root of a stage is
// given the room's height by the engine, with nothing put round it.
#[test]
fn a_stage_that_ranges_has_the_views_height() {
    let renderer = renderer();
    let room = Size::new(300.0, 200.0);
    let view = stages(none(), scroller(block(100.0, 900.0)).named("list"));
    let shown = view.shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(0), false));
    assert_eq!(named(&shown.boxes(), "list").height, 200.0);
    assert_eq!(said(&view, room), Vec::<String>::new());
    let drawn = drawn_in(view, &renderer, room);
    assert!(has(&drawn, 100.0, 900.0), "{drawn:?}");
}

/// A black box of the size given.
#[derive(Clone, Value)]
struct Paint(LogicalPixels, LogicalPixels);

impl<'a, M: 'a> Leaf<'a, M> for Paint {
    fn view(&self, _: Level) -> Element<'a, M> {
        cosmic::iced::widget::container(
            widget::Space::new()
                .width(self.0.get())
                .height(self.1.get()),
        )
        .style(|_| cosmic::iced::widget::container::Style {
            background: Some(cosmic::iced::Color::BLACK.into()),
            ..Default::default()
        })
        .into()
    }
}

/// Where `root` is not white, drawn by the software renderer on white in
/// a window 400 by 100: each pixel that is not white, as (x, y).
fn painted(root: Element<'static, ()>) -> Vec<(usize, usize)> {
    use cosmic::iced::advanced::renderer::Headless;
    const WIDTH: usize = 400;
    let mut renderer = renderer();
    let mut ui = UserInterface::build(
        root,
        Size::new(400.0, 100.0),
        Cache::default(),
        &mut renderer,
    );
    ui.draw(
        &mut renderer,
        &cosmic::Theme::light(),
        &cosmic::iced::advanced::renderer::Style {
            icon_color: cosmic::iced::Color::BLACK,
            text_color: cosmic::iced::Color::BLACK,
            scale_factor: 1.0,
        },
        mouse::Cursor::Unavailable,
    );
    renderer
        .screenshot(Size::new(400, 100), 1.0, cosmic::iced::Color::WHITE)
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel[0] < 250)
        .map(|(at, _)| (at % WIDTH, at / WIDTH))
        .collect()
}

// What is beyond a view's edge is not drawn. The view is 100 wide and 50
// high, and what it holds is painted black 300 wide: something is painted,
// and nothing at 100 or beyond. The edge is a scrollable's each time: the
// view's own, round a last stage that does not fit, or a scroller's of the
// stage. Drawn with the software renderer.
#[test]
fn nothing_is_drawn_beyond_a_views_edge() {
    let paint = || -> Part<'static, ()> { Paint(300.0.into(), 30.0.into()).into() };
    let views: [(&str, Element<'static, ()>); 3] = [
        ("the last stage", stages(none(), paint()).into()),
        ("sideways", stages(none(), sideways(paint())).into()),
        (
            "a scroller up to four lines",
            stages(none(), scroller(paint()).up_to(Extent::lines(4))).into(),
        ),
    ];
    for (what, view) in views {
        let drawn = painted(widget::container(view).width(100).height(50).into());
        assert!(!drawn.is_empty(), "{what}: nothing was painted");
        let beyond: Vec<_> = drawn.iter().filter(|(x, _)| *x >= 100).take(3).collect();
        assert!(beyond.is_empty(), "{what}: painted at {beyond:?}");
    }
}

// A view's edge is also the edge of what holds the view. The view stands
// 30 down in a scroller 40 high, so 10 of it are seen; its last stage is
// painted black 300 by 30: something is painted above 40, and nothing at
// 40 or below. The renderer cuts a layer by the layer round it
// (`iced_graphics::layer::Stack::push_clip`), so the view's own scrollable
// draws nothing outside the scroller that holds it.
#[test]
fn nothing_is_drawn_beyond_what_holds_a_scrolled_view() {
    let view: Element<'static, ()> =
        stages(none(), Part::from(Paint(300.0.into(), 30.0.into()))).into();
    let content = widget::column::with_children(vec![
        widget::Space::new().width(100).height(30).into(),
        widget::container(view).width(100).height(50).into(),
    ]);
    let drawn = painted(
        widget::container(cosmic::iced::widget::scrollable(content))
            .width(100)
            .height(40)
            .into(),
    );
    let inside = drawn.iter().filter(|(x, y)| *x < 90 && *y < 40).count();
    assert!(inside > 0, "nothing was painted in the scroller");
    let below: Vec<_> = drawn.iter().filter(|(_, y)| *y >= 40).take(3).collect();
    assert!(below.is_empty(), "painted below the scroller at {below:?}");
}

// A part that comes out, when its stage is laid out, as its plan does not
// say is shown as it came out, and reported by its name path with both
// sizes. Its stage is the stage shown all the same, before the last as
// when it is the last: which stage a view shows is decided by the plans
// alone. A part with no name is reported by the nearest name round it,
// and by the stage alone where there is none.
//
// The component is planned 40 by 20 and what decorates it adds 4 all
// round. Each check that fails says what it found, so one such part is
// two faults: its decoration leaves it 32 of the 40 planned, and with its
// decoration it comes out 28 high. The part itself is its plan's size
// whatever room it is left (`layout::placing::Placing`), so nothing says
// that it came out narrower.
#[test]
fn a_part_that_comes_out_another_size_is_shown_and_reported() {
    let renderer = renderer();
    let room = Size::new(200.0, 100.0);
    let page = |name: Option<&'static str>| -> Part<'static, ()> {
        let odd = part::unconverted(comes_out_larger());
        let odd = match name {
            Some(name) => odd.named(name),
            None => odd,
        };
        column(Kind::GroupSeparate, [block(30.0, 10.0).named("even"), odd])
    };
    let planned = Size::new(40.0, 20.0);
    for (what, view) in [
        (
            "before the last",
            &(|| {
                stages(
                    [page(Some("odd")).named("page")],
                    block(30.0, 10.0).named("last"),
                )
            }) as &dyn Fn() -> View<'static, ()>,
        ),
        ("the last", &|| {
            stages(none(), page(Some("odd")).named("page"))
        }),
    ] {
        let shown = view().shown(&renderer, room);
        assert_eq!(
            (shown.stage(), shown.scrolled()),
            (Some(0), false),
            "{what}"
        );
        assert_eq!(shown.refused(), [], "{what}");
        let high = Size::new(40.0, 28.0);
        let differs: Vec<Differs> = shown.faults().iter().map(|fault| fault.differs).collect();
        assert_eq!(
            differs,
            [
                Differs::InRoom {
                    planned,
                    least: Size::ZERO,
                    most: Size::new(32.0, f32::INFINITY)
                },
                Differs::InSize {
                    least: planned,
                    most: planned,
                    shown: high
                }
            ],
            "{what}"
        );
        // Shown as it came out, with the part beside it.
        let drawn = drawn_in(view(), &renderer, room);
        assert!(has(&drawn, 40.0, 28.0), "{what}: {drawn:?}");
        assert!(has(&drawn, 30.0, 10.0), "{what}: {drawn:?}");
        let problems: Vec<_> = view()
            .problems(&renderer, room)
            .into_iter()
            .map(|problem| (problem.stage, problem.part, problem.holder, problem.mistake))
            .collect();
        assert_eq!(
            problems,
            differs
                .iter()
                .map(|differs| (
                    0,
                    "page/odd".to_owned(),
                    "page".to_owned(),
                    Mistake::NotAsPlanned(*differs)
                ))
                .collect::<Vec<_>>(),
            "{what}"
        );
        assert_eq!(
            said(&view(), room),
            [
                "stage 0: `page/odd` in `page` is planned 40 by 20 and what decorates it gives \
                 it 32 of width",
                "stage 0: `page/odd` in `page` came out 40 by 28 and its plan allows 40 by 20",
            ],
            "{what}"
        );
    }
    // No name of its own: it is said by what holds it, and is not given
    // that part's name. Nothing named round it: it is in the stage.
    let names = |view: View<'static, ()>| -> Vec<(String, String, bool)> {
        view.problems(&renderer, room)
            .into_iter()
            .map(|problem| (problem.part, problem.holder, problem.root))
            .collect()
    };
    assert_eq!(
        names(stages(none(), page(None).named("page"))),
        vec![(String::new(), "page".to_owned(), false); 2]
    );
    assert_eq!(
        said(&stages(none(), page(None).named("page")), room)[1],
        "stage 0: a part with no name in `page` came out 40 by 28 and its plan allows 40 by 20"
    );
    assert_eq!(
        names(stages(none(), page(None))),
        vec![(String::new(), String::new(), false); 2]
    );
    assert_eq!(
        said(&stages(none(), page(None)), room)[1],
        "stage 0: a part with no name in the stage came out 40 by 28 and its plan allows 40 by 20"
    );
}

// A kind's least height does not make a size of a part that has none. A
// leaf capped below what its view can be is no size, and so is the part
// that holds it; a part of a kind with an inset round that one is no size
// either, whether or not the kind says a least height, and an own root
// whose last stage it is is refused: nothing is shown, as for a list row.
// (A least height that gave the part a height of its own would show the
// own root's first stage and pass the mistake over.)
#[test]
fn a_kind_with_a_least_height_is_no_size_round_a_part_that_is_none() {
    let renderer = renderer();
    let leaf = || -> lay::Child<'static, ()> { lay::child(|_| Element::new(Rigid)) };
    let wide = || -> Part<'static, ()> { part::unconverted(leaf()).caps_at(CAP).named("wide") };
    let small = || block(40.0, 20.0).named("small");
    type Round = fn(Kind, Part<'static, ()>) -> Part<'static, ()>;
    let rounds: [(&str, Round); 3] = [
        ("a column of the kind", |kind, bad| column(kind, [bad])),
        ("a row of the kind", |kind, bad| row(kind, [bad])),
        ("a frame of the kind round a column", |kind, bad| {
            frame(kind, column(Kind::GroupRelated, [bad]))
        }),
    ];
    for kind in [Kind::ListRow, Kind::SettingRow, Kind::PanelSettingRow] {
        for (what, round) in rounds {
            let view = || {
                stages(
                    none(),
                    own_root([small()], round(kind, wide())).named("own"),
                )
            };
            let shown = view().shown(&renderer, Size::new(1000.0, 600.0));
            assert_eq!(
                (shown.stage(), shown.boxes(), shown.refused().len()),
                (None, Vec::new(), 1),
                "{what}, {kind:?}"
            );
        }
    }
}

/// A widget that is 300 by 20 whatever limits it is given.
struct Rigid;

impl cosmic::iced::advanced::Widget<(), cosmic::Theme, Renderer> for Rigid {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(
        &mut self,
        _: &mut cosmic::iced::advanced::widget::Tree,
        _: &Renderer,
        _: &cosmic::iced::advanced::layout::Limits,
    ) -> cosmic::iced::advanced::layout::Node {
        cosmic::iced::advanced::layout::Node::new(Size::new(300.0, 20.0))
    }
    fn draw(
        &self,
        _: &cosmic::iced::advanced::widget::Tree,
        _: &mut Renderer,
        _: &cosmic::Theme,
        _: &cosmic::iced::advanced::renderer::Style,
        _: cosmic::iced::advanced::Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}

// A stage before the last that lacks width although its own least width
// fits the room has a part that needs more than is said for it, and that
// is reported wherever the part is: at the stage's own root too, where the
// failure's path is empty. Here the first stage is one component that is
// 300 wide whatever it is given and says it can be 100. In a room 200 wide
// the stage is admitted, is given the 200, and fails with 300 in 200.
#[test]
fn an_understated_least_width_at_a_stages_own_root_is_reported() {
    let renderer = renderer();
    let wide = || -> Part<'static, ()> {
        let leaf: lay::Child<'static, ()> = lay::child(|_| Element::new(Rigid));
        part::unconverted(leaf.minimum_width(|_, _| 100.0)).named("wide")
    };
    let view = || stages([wide()], block(40.0, 20.0).named("small"));
    let found = |room: Size| -> Vec<(usize, String, bool, Mistake)> {
        view()
            .problems(&renderer, room)
            .into_iter()
            .map(|problem| (problem.stage, problem.part, problem.root, problem.mistake))
            .collect()
    };
    let understated = |given: f32| {
        vec![(
            0,
            "wide".to_owned(),
            true,
            Mistake::LeastWidthUnderstated {
                needs: 300.0,
                given,
            },
        )]
    };
    // Wide enough: the first stage is shown and nothing is wrong.
    assert_eq!(found(Size::new(300.0, 100.0)), []);
    // From its least width up to what it needs it gives way, and each
    // time that is the mistake.
    for width in [100.0, 200.0, 299.0] {
        let room = Size::new(width, 100.0);
        let shown = view().shown(&renderer, room);
        assert_eq!(shown.stage(), Some(1), "{width}");
        let [refused] = shown.refused() else {
            panic!("one stage gave way: {:?}", shown.refused());
        };
        assert!(refused.why.path().is_empty(), "{:?}", refused.why);
        assert_eq!(found(room), understated(width), "{width}");
    }
    // Below its least width the stage as a whole is too wide for the
    // room: what a list of stages is for, and nothing is said.
    assert_eq!(found(Size::new(99.0, 100.0)), []);
    // The same component inside a column is reported as before, by the
    // path to it.
    let inside = stages(
        [column(Kind::GroupSeparate, [wide()]).named("page")],
        block(40.0, 20.0).named("small"),
    );
    let said = said(&inside, Size::new(200.0, 100.0));
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("stage 0: `page/wide` in `page` needs 300 of width"),
        "{said:?}"
    );
}

/// A component that is 300 by 20 whatever it is given, with the forms
/// named: a component with more than one form is still one leaf to the
/// engine.
#[derive(Clone, Hash)]
struct Stiff(&'static [Level]);

impl<'a> Leaf<'a, ()> for Stiff {
    fn view(&self, _: Level) -> Element<'a, ()> {
        Element::new(Rigid)
    }
    fn forms(&self) -> &'static [Level] {
        self.0
    }
}

// A leaf that answers wider than its cap, whatever it is offered, is ill
// made: the engine measures it as invalid, since it has no height at the
// width declared for it (`household_layout::Child::query`), and a stage
// that holds it has no plan in any room. Here the component is 300 wide
// whatever it is given and is capped at 160.
//
// **What `View::problems` says** is the mistake itself, a cap below the
// least width the part can have, of the leaf by its name, with the cap and
// the width the leaf answers. No room is the cause, so it is found by
// walking the parts of every stage, and it is the same wherever the leaf
// stands and whatever the room: in the view's last stage and in a stage
// before the last; alone, in a column, in either kind of row, in a wrap,
// in a frame, in either kind of scroller, in a column inside a column, in
// the first and in the last stage of an own root; and written as a
// component, with one form or with two, as it is written as a closure.
//
// **What a person sees** differs by the stage, as before. In the view's
// last stage nothing is shown: the view is an empty space as large as its
// room, with no scroller, since the stage has no least room to be laid
// out in. `problems` says that too, after the mistake, as a stage that
// does not fit, of the part where planning refused. That part is the leaf
// where it is the stage. Anywhere else it is the stage's root, which
// holds the leaf and is itself no size, and is refused before its parts
// are looked at: a row adds its parts' widths, a column their heights and
// a wrap the widths they prefer, a frame and a scroller measure their one
// part, and an own root is no size where its first or its last stage is
// none. In a stage before the last the stage gives way in every room and
// the last is shown as if the stage were not written, and the mistake is
// the one thing said.
//
// **A leaf that keeps the width it prefers** (`fixed`) shares no room, and
// what holds it reads the width it prefers in place of its least width. It
// is no size in that number as in the others, so it is refused in the same
// places in the same words, also in a frame in a room far wider than it.
#[test]
fn a_leaf_wider_than_its_cap_is_told_of_the_same_in_every_stage_place_and_room() {
    let renderer = renderer();
    let leaf = || -> lay::Child<'static, ()> { lay::child(|_| Element::new(Rigid)) };
    let wide = || -> Part<'static, ()> { part::unconverted(leaf()).caps_at(CAP).named("wide") };
    let small = || block(40.0, 20.0).named("small");
    let rooms = [
        Size::new(1000.0, 600.0),
        Size::new(200.0, 100.0),
        Size::new(100.0, 100.0),
    ];
    // What was shown: the stage, whether it is scrolled, each stage that
    // was refused with why and where, and the named boxes.
    type Seen = (
        Option<usize>,
        bool,
        Vec<(usize, lay::AllocationError, Vec<usize>)>,
        Vec<(String, Rectangle)>,
    );
    let seen = |view: View<'static, ()>, room: Size| -> Seen {
        let shown = view.shown(&renderer, room);
        assert_eq!(shown.faults(), []);
        (
            shown.stage(),
            shown.scrolled(),
            shown
                .refused()
                .iter()
                .map(|refused| {
                    (
                        refused.stage,
                        refused.why.error(),
                        refused.why.path().to_vec(),
                    )
                })
                .collect(),
            shown.boxes(),
        )
    };
    let invalid = |path: &[usize]| vec![(0, lay::AllocationError::InvalidInput, path.to_vec())];
    // What is found: the stage, the part, what holds it, whether the part
    // is the stage's root, and the mistake.
    type Found = (usize, String, String, bool, Mistake);
    let found = |view: &View<'static, ()>, room: Size| -> Vec<Found> {
        view.problems(&renderer, room)
            .into_iter()
            .map(|problem| {
                (
                    problem.stage,
                    problem.part,
                    problem.holder,
                    problem.root,
                    problem.mistake,
                )
            })
            .collect()
    };
    // A part and what holds it, from the names as a sentence gives them.
    let of = |part: &str, holder: &str, mistake: Mistake| -> Found {
        (
            0,
            part.to_owned(),
            holder.to_owned(),
            holder.is_empty(),
            mistake,
        )
    };
    let capped = Mistake::CapBelowTheLeastWidth {
        cap: 160.0,
        least: 300.0,
    };
    let nothing = Mistake::DoesNotFit {
        shown: ShownInstead::Nothing,
    };
    let capped_says = |named: &str| {
        format!(
            "stage 0: {named} is capped at 160 and can be no narrower than 300: a part that holds \
             others is then as wide as that, and a component is refused, so that the stage it is \
             in is never shown"
        )
    };

    // A place the leaf stands in: the part to make; the leaf and what
    // holds it, by name; the part planning refuses and what holds that, by
    // name; and the path to the part planning refuses.
    type Place<'a> = (
        &'a dyn Fn() -> Part<'static, ()>,
        (&'a str, &'a str),
        (&'a str, &'a str),
        &'a [usize],
    );
    let places: [Place<'_>; 13] = [
        (&wide, ("wide", ""), ("wide", ""), &[]),
        (
            &|| column(Kind::GroupSeparate, [small(), wide()]).named("page"),
            ("page/wide", "page"),
            ("page", ""),
            &[],
        ),
        (
            &|| row(Kind::GroupSeparate, [small(), wide()]).named("page"),
            ("page/wide", "page"),
            ("page", ""),
            &[],
        ),
        (
            &|| row_top_aligned(Kind::GroupSeparate, [small(), wide()]).named("page"),
            ("page/wide", "page"),
            ("page", ""),
            &[],
        ),
        (
            &|| wrap(Kind::GroupSeparate, [small(), wide()]).named("page"),
            ("page/wide", "page"),
            ("page", ""),
            &[],
        ),
        (
            &|| frame(Kind::GroupSeparate, wide()).named("card"),
            ("card/wide", "card"),
            ("card", ""),
            &[],
        ),
        (
            &|| scroller(wide()).named("list"),
            ("list/wide", "list"),
            ("list", ""),
            &[],
        ),
        (
            &|| sideways(wide()).named("strip"),
            ("strip/wide", "strip"),
            ("strip", ""),
            &[],
        ),
        (
            &|| {
                let inner = column(Kind::GroupSeparate, [wide()]).named("inner");
                column(Kind::GroupSeparate, [small(), inner]).named("page")
            },
            ("page/inner/wide", "page/inner"),
            ("page", ""),
            &[],
        ),
        (
            &|| own_root([wide()], small()).named("own"),
            ("own/wide", "own"),
            ("own", ""),
            &[],
        ),
        (
            &|| own_root([small()], wide()).named("own"),
            ("own/wide", "own"),
            ("own", ""),
            &[],
        ),
        (
            &|| Stiff(&[Level::Preferred]).caps_at(CAP).named("wide"),
            ("wide", ""),
            ("wide", ""),
            &[],
        ),
        (
            &|| {
                Stiff(&[Level::Preferred, Level::Mild])
                    .caps_at(CAP)
                    .named("wide")
            },
            ("wide", ""),
            ("wide", ""),
            &[],
        ),
    ];
    for (index, (place, leaf, refused, path)) in places.into_iter().enumerate() {
        let told = of(leaf.0, leaf.1, capped);
        for room in rooms {
            let at = format!("place {index} in {room:?}");
            // The view's last stage: nothing is shown, and the mistake is
            // said first, then that nothing is shown.
            let last = || stages(none(), place());
            assert_eq!(
                seen(last(), room),
                (None, false, invalid(path), Vec::new()),
                "{at}"
            );
            // What is laid out is the view's own box and an empty space.
            assert_eq!(
                drawn_in(last(), &renderer, room),
                [Rectangle::with_size(room), Rectangle::with_size(Size::ZERO)],
                "{at}"
            );
            assert_eq!(
                found(&last(), room),
                [told.clone(), of(refused.0, refused.1, nothing)],
                "{at}"
            );
            // A stage before the last: the last is shown, and the mistake
            // is the one thing said.
            let earlier = || stages([place()], small());
            assert_eq!(
                seen(earlier(), room),
                (
                    Some(1),
                    false,
                    invalid(path),
                    vec![(
                        "small".to_owned(),
                        Rectangle::new(Point::ORIGIN, Size::new(40.0, 20.0))
                    )]
                ),
                "{at}"
            );
            assert_eq!(found(&earlier(), room), std::slice::from_ref(&told), "{at}");
        }
    }

    // The same of a leaf that keeps its width: in a frame, where it grows
    // and where the frame does; in a row; and as the first stage of an own
    // root.
    let kept = |grows: bool| -> Part<'static, ()> {
        let part = part::unconverted(leaf()).fixed();
        let part = if grows { part.grows() } else { part };
        part.caps_at(CAP).named("wide")
    };
    type Kept<'a> = (&'a dyn Fn() -> Part<'static, ()>, &'a str, &'a str);
    let kept_places: [Kept<'_>; 4] = [
        (
            &|| frame(Kind::GroupSeparate, kept(true)).named("card"),
            "card/wide",
            "card",
        ),
        (
            &|| {
                frame(Kind::GroupSeparate, kept(false))
                    .grows()
                    .named("card")
            },
            "card/wide",
            "card",
        ),
        (
            &|| row(Kind::GroupSeparate, [small(), kept(false)]).named("page"),
            "page/wide",
            "page",
        ),
        (
            &|| own_root([kept(false)], small()).named("own"),
            "own/wide",
            "own",
        ),
    ];
    for (index, (place, leaf, holder)) in kept_places.into_iter().enumerate() {
        for room in rooms {
            let at = format!("kept, place {index} in {room:?}");
            let last = || stages(none(), place());
            assert_eq!(
                seen(last(), room),
                (None, false, invalid(&[]), Vec::new()),
                "{at}"
            );
            assert_eq!(
                found(&last(), room),
                [of(leaf, holder, capped), of(holder, "", nothing)],
                "{at}"
            );
        }
    }

    // The sentences, as a person reads them: the cause, and in the last
    // stage what follows from it.
    let room = rooms[1];
    let in_a_column = || column(Kind::GroupSeparate, [small(), wide()]).named("page");
    let in_a_row = || row(Kind::GroupSeparate, [small(), wide()]).named("page");
    assert_eq!(
        said(&stages(none(), wide()), room),
        [
            capped_says("`wide` in the stage"),
            "stage 0: `wide` in the stage does not fit: nothing is shown".to_owned(),
        ]
    );
    assert_eq!(
        said(&stages(none(), in_a_column()), room),
        [
            capped_says("`page/wide` in `page`"),
            "stage 0: `page` in the stage does not fit: nothing is shown".to_owned(),
        ]
    );
    assert_eq!(
        said(&stages(none(), in_a_row()), room),
        [
            capped_says("`page/wide` in `page`"),
            "stage 0: `page` in the stage does not fit: nothing is shown".to_owned(),
        ]
    );
    assert_eq!(
        said(&stages([in_a_row()], small()), room),
        [capped_says("`page/wide` in `page`")]
    );

    // Four places say something else, each for a reason of its own.
    //
    // A stage of an own root that is neither its first nor its last: the
    // own root passes it over and is itself a size, so the view shows its
    // stage as if the own root's were not written. The mistake is still
    // said, and it is the one sign of a stage that is never shown.
    let middle = || stages(none(), own_root([small(), wide()], small()).named("own"));
    for room in rooms {
        let (stage, _, refused, boxes) = seen(middle(), room);
        assert_eq!((stage, refused), (Some(0), Vec::new()), "{room:?}");
        assert_eq!(
            boxes.iter().map(|(name, _)| &**name).collect::<Vec<_>>(),
            ["own", "own/small"],
            "{room:?}"
        );
        assert_eq!(
            found(&middle(), room),
            [of("own/wide", "own", capped)],
            "{room:?}"
        );
    }
    // A part at each level (`levels`) is an own root with the part in each
    // of its four stages, and the mistake is said once for each, in the
    // same words: a problem of an own root's stage does not say which of
    // its stages it is in. A container capped below its parts is said four
    // times there in the same way.
    for room in rooms {
        assert_eq!(
            found(&stages(none(), levels(wide()).named("own")), room),
            [
                of("own/wide", "own", capped),
                of("own/wide", "own", capped),
                of("own/wide", "own", capped),
                of("own/wide", "own", capped),
                of("own", "", nothing),
            ],
            "{room:?}"
        );
        assert_eq!(
            found(&stages([levels(wide()).named("own")], small()), room),
            [
                of("own/wide", "own", capped),
                of("own/wide", "own", capped),
                of("own/wide", "own", capped),
                of("own/wide", "own", capped),
            ],
            "{room:?}"
        );
    }
    // One of the kit's own widgets that is a family of forms
    // (`layout::forms`). With the cap on the form, the form is the leaf
    // and all is as above, said of the family: a form has no place of its
    // own in the path, so its own name is not said.
    let family = || {
        let form = leaf().cap_width(160.0).named("form".into());
        part::unconverted(lay::forms(vec![(Level::Preferred, form)])).named("family")
    };
    for room in rooms {
        assert_eq!(
            seen(stages(none(), family()), room),
            (None, false, invalid(&[]), Vec::new()),
            "{room:?}"
        );
        assert_eq!(
            found(&stages(none(), family()), room),
            [of("family", "", capped), of("family", "", nothing)],
            "{room:?}"
        );
        assert_eq!(
            found(&stages([family()], small()), room),
            [of("family", "", capped)],
            "{room:?}"
        );
    }
    // A form that is not the one drawn at the stage's level is not looked
    // at: here the capped form is drawn from `Mild`, the stage is at
    // `Preferred`, and nothing is said.
    let unseen = || {
        let first: lay::Child<'static, ()> =
            lay::child(|_| widget::Space::new().width(40).height(20).into());
        let second = leaf().cap_width(160.0);
        part::unconverted(lay::forms(vec![
            (Level::Preferred, first),
            (Level::Mild, second),
        ]))
        .named("family")
    };
    for room in rooms {
        assert_eq!(found(&stages(none(), unseen()), room), [], "{room:?}");
    }
    // With the cap on the family as a whole, the family is a part that
    // holds others: the cap does not hold round it, it is shown 300 wide
    // where there is room, and the same mistake is said of it with the
    // same two numbers. This is the other kind the sentence names.
    let whole = || part::unconverted(lay::forms(vec![(Level::Preferred, leaf())])).caps_at(CAP);
    let view = || stages(none(), whole().named("wide"));
    assert_eq!(
        seen(view(), rooms[0]),
        (
            Some(0),
            false,
            Vec::new(),
            vec![(
                "wide".to_owned(),
                Rectangle::new(Point::ORIGIN, Size::new(300.0, 20.0))
            )]
        )
    );
    assert_eq!(found(&view(), rooms[0]), [of("wide", "", capped)]);
    assert_eq!(
        said(&view(), rooms[0]),
        [capped_says("`wide` in the stage")]
    );
}

// A problem of a stage as a whole is said of the stage's root: by its name
// where it has one, and as the stage where it has none. It is not given
// the first name inside it. Here the last stage is a column 300 wide in a
// room 200 wide, so the stage's own least width does not fit and the
// failure is the root's.
#[test]
fn a_stage_whose_root_has_no_name_is_reported_as_the_stage() {
    let renderer = renderer();
    let room = Size::new(200.0, 100.0);
    let page = || column(Kind::GroupSeparate, [block(300.0, 20.0).named("card")]);
    let about = |view: View<'static, ()>| -> Vec<(String, String, bool)> {
        view.problems(&renderer, room)
            .into_iter()
            .map(|problem| (problem.part, problem.holder, problem.root))
            .collect()
    };
    assert_eq!(
        about(stages(none(), page())),
        [(String::new(), String::new(), true)]
    );
    assert_eq!(
        said(&stages(none(), page()), room),
        ["stage 0: the stage does not fit: the stage is shown in a scroller"]
    );
    assert_eq!(
        about(stages(none(), page().named("page"))),
        [("page".to_owned(), String::new(), true)]
    );
    assert_eq!(
        said(&stages(none(), page().named("page")), room),
        ["stage 0: `page` in the stage does not fit: the stage is shown in a scroller"]
    );
    // A part said with what it is. A scroller with no name in a scroller
    // with no name, left at its floor, is in the stage; and the sentence
    // for one that is itself the stage's root.
    assert_eq!(
        said(
            &stages(none(), scroller(scroller(block(100.0, 3000.0)))),
            Size::new(400.0, 600.0)
        ),
        ["stage 0: a scroller with no name in the stage is left at its floor"]
    );
    let at_the_root = Problem {
        stage: 0,
        part: String::new(),
        holder: String::new(),
        root: true,
        mistake: Mistake::ScrollerAtItsFloor,
    };
    assert_eq!(
        at_the_root.to_string(),
        "stage 0: the scroller at the stage's root is left at its floor"
    );
}

// What a decoration that does not let its part be its plan's size is
// said to do (`Differs::InRoom`), for each end of the limits it gave and
// each way: the room where that is too little, the least size where that
// is too much, and only the way that fails. The first is a decoration
// that pads; the second is chrome of fixed lengths that pads less than
// its frame declares (the layout's `renderings_tests` have the case).
#[test]
fn a_decoration_that_does_not_admit_its_parts_size_is_said_by_each_end_that_fails() {
    let planned = Size::new(100.0, 20.0);
    let endless = f32::INFINITY;
    let said = |least: Size, most: Size| {
        Problem {
            stage: 0,
            part: "page/card".to_owned(),
            holder: "page".to_owned(),
            root: false,
            mistake: Mistake::NotAsPlanned(Differs::InRoom {
                planned,
                least,
                most,
            }),
        }
        .to_string()
    };
    let begins = "stage 0: `page/card` in `page` is planned 100 by 20 and what decorates it";
    for (least, most, ends) in [
        (Size::ZERO, Size::new(92.0, endless), "gives it 92 of width"),
        (Size::ZERO, Size::new(100.0, 12.0), "gives it 12 of height"),
        (Size::ZERO, Size::new(92.0, 12.0), "gives it 92 by 12"),
        (
            Size::new(110.0, 30.0),
            Size::new(110.0, 30.0),
            "makes it at least 110 by 30",
        ),
        (
            Size::new(110.0, 0.0),
            Size::new(110.0, endless),
            "makes it at least 110 wide",
        ),
        (
            Size::new(0.0, 30.0),
            Size::new(endless, 30.0),
            "makes it at least 30 high",
        ),
        (
            Size::new(0.0, 30.0),
            Size::new(92.0, 30.0),
            "gives it 92 of width and makes it at least 30 high",
        ),
        // Limits that admit the size, which no rendering records.
        (Size::ZERO, planned, "does not let it be that size"),
    ] {
        assert_eq!(said(least, most), format!("{begins} {ends}"));
    }
    // The same of what a frame's padding leaves inside it, said of the
    // frame (`Differs::InPadding`).
    let of_the_inside = Problem {
        stage: 0,
        part: "page/card".to_owned(),
        holder: "page".to_owned(),
        root: false,
        mistake: Mistake::NotAsPlanned(Differs::InPadding {
            inside: Size::new(292.0, 20.0),
            least: Size::ZERO,
            most: Size::new(284.0, endless),
        }),
    };
    assert_eq!(
        of_the_inside.to_string(),
        "stage 0: `page/card` in `page` has a box 292 by 20 inside its padding by its plan, \
         and its chrome gives it 284 of width"
    );
}

// The problems of a plan are those of the stage shown, under that
// stage's number, whatever became of the stages before it. Here the
// first stage holds a cap that does not hold and is too wide for the
// room, the second is the stage shown and leaves a scroller at its floor
// with content out of sight, and the third is not come to. The cap is a
// problem of the first stage in every room, and the scroller of the
// second in this one.
#[test]
fn the_problems_are_of_the_stage_shown_under_its_number() {
    let renderer = renderer();
    let floor = Extent::<High>::lines(2).pixels();
    let view = || -> View<'static, ()> {
        stages(
            [
                row(Kind::GroupRelated, [block(300.0, 20.0).into()])
                    .caps_at(CAP)
                    .named("first"),
                column(
                    Kind::GroupRelated,
                    [scroller(block(50.0, 900.0))
                        .ranges_from(Extent::lines(2))
                        .named("notes")],
                )
                .named("second"),
            ],
            block(30.0, 10.0).named("third"),
        )
    };
    let room = Size::new(200.0, floor);
    let shown = view().shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(1), false));
    let found: Vec<_> = view()
        .problems(&renderer, room)
        .into_iter()
        .map(|problem| (problem.stage, problem.part, problem.mistake))
        .collect();
    assert_eq!(
        found,
        [
            (
                0,
                "first".to_owned(),
                Mistake::CapBelowTheLeastWidth {
                    cap: 160.0,
                    least: 300.0
                }
            ),
            (1, "second/notes".to_owned(), Mistake::ScrollerAtItsFloor)
        ]
    );
    // The last stage shown where it does not fit, after a stage that gave
    // way: the problem is the last stage's, by its number and its part.
    let view: View<'static, ()> = stages(
        [block(500.0, 20.0).named("first")],
        column(Kind::GroupSeparate, [block(400.0, 20.0).named("wide")]).named("last"),
    );
    let room = Size::new(100.0, 300.0);
    assert_eq!(
        said(&view, room),
        ["stage 1: `last` in the stage does not fit: the stage is shown in a scroller"]
    );
}

// A scroller in a scroller is reported, at every depth and whatever else
// its holder holds: the inner one is left at its floor with content out of
// sight, since what holds it scrolls and so never lacks room to give it.
// The inner scroller is one part of one tree with a path of its own, so no
// report of it is dropped for another's; and two scrollers at their floor
// in one stage are two reports.
#[test]
fn a_scroller_in_a_scroller_is_reported() {
    let long = || block(100.0, 3000.0);
    let room = Size::new(400.0, 600.0);
    let heading = || -> Part<'static, ()> { block(100.0, 20.0).into() };
    let inner = || -> Part<'static, ()> { scroller(long()).named("inner") };
    let cases: [(&str, Part<'static, ()>); 5] = [
        ("a scroller of a scroller", scroller(inner()).named("outer")),
        (
            "under a heading, with a heading inside",
            column(
                Kind::GroupRelated,
                [
                    heading(),
                    scroller(column(Kind::GroupRelated, [heading(), inner()])).named("outer"),
                ],
            ),
        ),
        (
            "under a heading",
            column(
                Kind::GroupRelated,
                [
                    heading(),
                    scroller(column(Kind::GroupRelated, [inner()])).named("outer"),
                ],
            ),
        ),
        (
            "the outer's content longer than the room",
            scroller(column(Kind::GroupRelated, [inner(), long().into()])).named("outer"),
        ),
        (
            "under a heading, the outer's content longer than the room",
            column(
                Kind::GroupRelated,
                [
                    heading(),
                    scroller(column(
                        Kind::GroupRelated,
                        [heading(), inner(), long().into()],
                    ))
                    .named("outer"),
                ],
            ),
        ),
    ];
    for (what, page) in cases {
        assert_eq!(
            said(&stages(none(), page), room),
            ["stage 0: the scroller `outer/inner` in `outer` is left at its floor"],
            "{what}"
        );
    }
    // Two of them in one outer scroller: each is reported.
    let two = stages(
        none(),
        scroller(column(
            Kind::GroupRelated,
            [scroller(long()).named("one"), scroller(long()).named("two")],
        ))
        .named("outer"),
    );
    let found: Vec<_> = two
        .problems(&renderer(), room)
        .into_iter()
        .map(|problem| (problem.part, problem.mistake))
        .collect();
    assert_eq!(
        found,
        [
            ("outer/one".to_owned(), Mistake::ScrollerAtItsFloor),
            ("outer/two".to_owned(), Mistake::ScrollerAtItsFloor)
        ]
    );
}

// A centred stage stands in the middle of its view's width, and is drawn
// there: the view's root places it (`household_layout::choose_shown`),
// with no column round it. Where the stage is too low for its room and is
// scrolled, it is centred in what scrolls as it would be in the room.
#[test]
fn a_centred_stage_is_drawn_in_the_middle_of_its_view() {
    let renderer = renderer();
    let view = || stages(none(), block(100.0, 50.0).centred().named("it"));
    let at = |room: Size| {
        let shown = view().shown(&renderer, room);
        let planned = named(&shown.boxes(), "it");
        let drawn = drawn_in(view(), &renderer, room);
        assert!(
            drawn.contains(&planned),
            "{room:?}: planned at {planned:?}, drawn {drawn:?}"
        );
        (shown.scrolled(), planned)
    };
    let it = |x: f32| Rectangle::new(Point::new(x, 0.0), Size::new(100.0, 50.0));
    assert_eq!(at(Size::new(400.0, 300.0)), (false, it(150.0)));
    assert_eq!(at(Size::new(100.0, 300.0)), (false, it(0.0)));
    // Too low: scrolled down, and still in the middle.
    assert_eq!(at(Size::new(400.0, 30.0)), (true, it(150.0)));
    // Too narrow: scrolled across, from the start.
    assert_eq!(at(Size::new(60.0, 300.0)), (true, it(0.0)));
}

// Two parts with one name path are found in the stage shown also where
// that stage does not fit its room and is scrolled: the names are read
// from the plan shown.
#[test]
fn one_name_path_used_twice_is_reported_in_a_stage_that_is_scrolled() {
    let twice = stages(
        none(),
        row(
            Kind::GroupSeparate,
            [
                block(100.0, 20.0).named("same"),
                block(100.0, 20.0).named("same"),
            ],
        )
        .named("page"),
    );
    let room = Size::new(60.0, 10.0);
    assert!(twice.shown(&renderer(), room).scrolled());
    assert_eq!(
        said(&twice, room),
        [
            "stage 0: `page` in the stage does not fit: the stage is shown in a scroller",
            "stage 0: the name path `page/same` is used by 2 parts",
        ]
    );
}

// A stage shown with a fault is operated on like any other: the keyboard
// reaches its fields. Each part's box withholds operations from a refused
// surface with a fault in its list, which is how the layout module's list
// keeps a refused stage quiet; a view shows its stage all the same, and
// says so when it renders it (`Faults::showing`).
#[test]
fn a_stage_shown_with_a_fault_is_operated_on() {
    use cosmic::iced::advanced::widget::operation::focusable::focus;
    let mut renderer = renderer();
    let view = || -> View<'static, u8> {
        stages(
            Vec::<Part<'static, u8>>::new(),
            column(
                Kind::GroupSeparate,
                [
                    part::unconverted(comes_out_larger()).named("odd"),
                    Field(7).into(),
                ],
            )
            .named("page"),
        )
    };
    let room = Size::new(300.0, 200.0);
    assert!(!view().shown(&renderer, room).faults().is_empty());
    let mut ui = UserInterface::build(Element::from(view()), room, Cache::default(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (1, None));
    operate(&mut ui, &renderer, focus::<()>(field(7)));
    assert_eq!(typed(&mut ui, &mut renderer), [7]);
    // And after the view is built again, as after every message.
    let mut ui = UserInterface::build(Element::from(view()), room, ui.into_cache(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (1, Some(0)));
    assert_eq!(typed(&mut ui, &mut renderer), [7]);
}

/// A decoration that lays what it decorates out a second time, 10 narrower
/// than it was given, whenever it is operated on: a widget that lays its
/// content out outside its holder's layout, as one that shows its content
/// in an overlay does.
struct LaysOutAgain<'a>(Element<'a, u8>);

impl cosmic::iced::advanced::Widget<u8, cosmic::Theme, Renderer> for LaysOutAgain<'_> {
    fn children(&self) -> Vec<cosmic::iced::advanced::widget::Tree> {
        vec![cosmic::iced::advanced::widget::Tree::new(&self.0)]
    }
    fn diff(&mut self, tree: &mut cosmic::iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.0));
    }
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut cosmic::iced::advanced::widget::Tree,
        renderer: &Renderer,
        limits: &cosmic::iced::advanced::layout::Limits,
    ) -> cosmic::iced::advanced::layout::Node {
        self.0
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut cosmic::iced::advanced::widget::Tree,
        layout: cosmic::iced::advanced::Layout<'_>,
        renderer: &Renderer,
        _: &mut dyn cosmic::iced::advanced::widget::Operation,
    ) {
        let narrower = Size::new(layout.bounds().width - 10.0, layout.bounds().height);
        let _ = self.0.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, narrower),
        );
    }
    fn draw(
        &self,
        _: &cosmic::iced::advanced::widget::Tree,
        _: &mut Renderer,
        _: &cosmic::Theme,
        _: &cosmic::iced::advanced::renderer::Style,
        _: cosmic::iced::advanced::Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}

// Whether a surface with a fault is operated on is the rendering's rule,
// said when it is rendered: a view shows its stage as it came out, so its
// parts are operated on whatever is found, and whenever. Here the fault is
// found after the view's layout has returned, by a decoration that lays
// its part out again when it is operated on: the field after it is still
// reached, in that pass and in the next.
#[test]
fn a_fault_found_after_the_layout_does_not_silence_a_view() {
    use cosmic::iced::advanced::widget::operation::focusable::focus;
    let mut renderer = renderer();
    let again = || -> lay::Child<'static, u8> {
        lay::child(|_| widget::Space::new().width(40).height(20).into())
            .map_view(|content| Element::new(LaysOutAgain(content)))
    };
    let view = || -> View<'static, u8> {
        stages(
            Vec::<Part<'static, u8>>::new(),
            column(
                Kind::GroupSeparate,
                [part::unconverted(again()).named("odd"), Field(7).into()],
            )
            .named("page"),
        )
    };
    let room = Size::new(300.0, 200.0);
    // Laid out, nothing differs.
    assert!(view().shown(&renderer, room).faults().is_empty());
    let mut ui = UserInterface::build(Element::from(view()), room, Cache::default(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (1, None));
    assert_eq!(focusable(&mut ui, &renderer), (1, None));
    operate(&mut ui, &renderer, focus::<()>(field(7)));
    assert_eq!(typed(&mut ui, &mut renderer), [7]);
}

// The other half of that rule. The layout module's list and a part's own
// view refuse a rendering in which something differs, and say so when they
// render it (`Faults::refusing`): from the moment a fault is in the list,
// nothing of that rendering is operated on, whenever the fault was found.
// Here it is found after the layout, by the same decoration, which stands
// before a field: the field is not reached in the pass that finds the
// fault, where in a view it is.
#[test]
fn a_fault_found_after_the_layout_silences_what_refuses() {
    let mut renderer = renderer();
    let parts = || -> lay::Child<'static, u8> {
        let again = lay::child(|_| widget::Space::new().width(40).height(20).into())
            .map_view(|content| Element::new(LaysOutAgain(content)));
        let field = lay::child(|_| Leaf::view(&Field(7), Level::Preferred));
        lay::column_child(vec![again, field], 0.0)
    };
    let room = Size::new(300.0, 200.0);
    // The layout module's list, with one stage.
    let list = || -> Element<'static, u8> {
        lay::stages(vec![lay::Stage::new(Level::Preferred, parts())]).into()
    };
    let mut ui = UserInterface::build(list(), room, Cache::default(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (0, None));
    // A part's own view, put straight into an application's widgets.
    let mut ui = UserInterface::build(
        parts().view(Level::Preferred),
        room,
        Cache::default(),
        &mut renderer,
    );
    assert_eq!(focusable(&mut ui, &renderer), (0, None));
    // The same parts with no decoration that lays out again: the field is
    // reached in both, so what silenced it above is the fault.
    let plain = || -> lay::Child<'static, u8> {
        lay::column_child(
            vec![
                lay::child(|_| widget::Space::new().width(40).height(20).into()),
                lay::child(|_| Leaf::view(&Field(7), Level::Preferred)),
            ],
            0.0,
        )
    };
    let list: Element<'static, u8> =
        lay::stages(vec![lay::Stage::new(Level::Preferred, plain())]).into();
    let mut ui = UserInterface::build(list, room, Cache::default(), &mut renderer);
    assert_eq!(focusable(&mut ui, &renderer), (1, None));
    let mut ui = UserInterface::build(
        plain().view(Level::Preferred),
        room,
        Cache::default(),
        &mut renderer,
    );
    assert_eq!(focusable(&mut ui, &renderer), (1, None));
}

// A stage before the last that gives way for height is not reported, at
// its root or at a part inside it: only a failure of width, in a stage
// whose least width fits the room, says that a least width understates.
// Here a label that wraps is
// held one line high by the layout module's fixed height, which no word
// of a view writes; in a room 200 wide it needs more lines, so the stage
// fails for height at the label, gives way, and nothing is said.
#[test]
fn a_stage_that_gives_way_for_height_at_a_part_inside_is_not_reported() {
    let renderer = renderer();
    let line = Extent::<High>::lines(1).pixels();
    let held = || -> Part<'static, ()> {
        let label: lay::Child<'static, ()> = Label::new(LONG).shrinks_to(measure::LABEL).into();
        part::unconverted(label.fixed_dimensions(None, Some(line))).named("held")
    };
    let view = || -> View<'static, ()> {
        stages(
            [column(Kind::GroupSeparate, [held()]).named("first")],
            block(30.0, 10.0).named("last"),
        )
    };
    // With room for the label on one line the first stage is shown.
    assert_eq!(
        view().shown(&renderer, Size::new(900.0, 300.0)).stage(),
        Some(0)
    );
    let room = Size::new(200.0, 300.0);
    let shown = view().shown(&renderer, room);
    assert_eq!(shown.stage(), Some(1));
    let [Refused { stage: 0, why }] = shown.refused() else {
        panic!("the first stage gave way: {:?}", shown.refused());
    };
    assert_eq!(why.dimension(), Some(Dimension::Height), "{why:?}");
    assert!(!why.path().is_empty(), "{why:?}");
    assert_eq!(said(&view(), room), Vec::<String>::new());
}

// A view's own box is its room, along a way its limits bound and do not
// shrink it. Along a way they shrink it (a view measured by what holds
// it), the box reaches as far as its stage does: a centred stage stands
// in the middle of the room it was planned in, and the box ends where the
// stage ends.
#[test]
fn a_views_own_box_is_its_room_or_reaches_as_far_as_its_stage() {
    use cosmic::iced::advanced::layout::Limits;
    let renderer = renderer();
    let laid_out = |limits: Limits| {
        let mut view: Element<'static, ()> =
            stages(none(), block(100.0, 50.0).centred().named("it")).into();
        let mut tree = cosmic::iced::advanced::widget::Tree::new(view.as_widget());
        let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
        // The view's one child is the box that holds the stage, which
        // reaches from the view's corner as far as the stage does, and
        // the stage is that box's one child, at its place in it.
        let holds = node.children().first();
        (
            node.size(),
            holds.map(|holds| holds.bounds()),
            holds
                .and_then(|holds| holds.children().first())
                .map(|stage| stage.bounds()),
        )
    };
    let room = Size::new(400.0, 300.0);
    let reaches = Rectangle::with_size(Size::new(250.0, 50.0));
    let stage = Rectangle::new(Point::new(150.0, 0.0), Size::new(100.0, 50.0));
    assert_eq!(
        laid_out(Limits::new(Size::ZERO, room)),
        (room, Some(reaches), Some(stage))
    );
    assert_eq!(
        laid_out(Limits::with_compression(
            Size::ZERO,
            room,
            Size::new(true, true)
        )),
        (reaches.size(), Some(reaches), Some(stage))
    );
}

// A stage far from the view's corner. A centred stage in a room of
// 20,000 stands 9,950 across, and the box that holds it reaches from the
// view's corner as far as the stage does, so it is 10,050 wide. The root
// gives that box room for all of it (the limits it lays out with are of
// its own making: no least size, and that size as the most), so nothing
// differs: a box given only the stage's own width as the most would be
// told it has no room for its size.
#[test]
fn a_stage_centred_in_a_very_large_room_has_no_fault() {
    let renderer = renderer();
    let room = Size::new(20_000.0, 20_000.0);
    let view = || stages(none(), block(100.0, 50.0).centred().named("it"));
    let shown = view().shown(&renderer, room);
    assert_eq!((shown.stage(), shown.scrolled()), (Some(0), false));
    assert_eq!(shown.faults(), []);
    let stage = Rectangle::new(Point::new(9950.0, 0.0), Size::new(100.0, 50.0));
    assert_eq!(named(&shown.boxes(), "it"), stage);
    let drawn = drawn_in(view(), &renderer, room);
    assert_eq!(
        drawn,
        [
            Rectangle::with_size(room),
            Rectangle::with_size(Size::new(10_050.0, 50.0)),
            stage
        ]
    );
    assert_eq!(view().problems(&renderer, room), []);
}

// A view whose limits are unbounded one way (it is measured by what holds
// it) and whose last stage does not fit the other way: the stage is
// scrolled along the way that is bounded, and along the unbounded way
// nothing scrolls, since the engine never gives a stage more room there.
// The scrollable and what scrolls are both as long that way as the stage
// is.
#[test]
fn a_view_unbounded_one_way_scrolls_its_stage_the_other_way_only() {
    use cosmic::iced::advanced::layout::Limits;
    let renderer = renderer();
    // The view's own size, the scrollable's, and that of what scrolls:
    // the view's one child is the scrollable, and what scrolls is the
    // scrollable's one child.
    let laid_out = |limits: Limits| {
        let mut view: Element<'static, ()> = stages(none(), block(100.0, 300.0).named("it")).into();
        let mut tree = cosmic::iced::advanced::widget::Tree::new(view.as_widget());
        let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let scrollable = node.children().first();
        (
            node.size(),
            scrollable.map(|scrollable| scrollable.size()),
            scrollable
                .and_then(|scrollable| scrollable.children().first())
                .map(|scrolls| scrolls.size()),
        )
    };
    let stage = Size::new(100.0, 300.0);
    // Unbounded across, 100 high: scrolled down, in a box as wide as the
    // stage.
    let low = Size::new(100.0, 100.0);
    assert_eq!(
        laid_out(Limits::with_compression(
            Size::ZERO,
            Size::new(f32::INFINITY, 100.0),
            Size::new(true, false)
        )),
        (low, Some(low), Some(stage))
    );
    // Unbounded down, 60 wide: scrolled across, in a box as high as the
    // stage.
    let narrow = Size::new(60.0, 300.0);
    assert_eq!(
        laid_out(Limits::with_compression(
            Size::ZERO,
            Size::new(60.0, f32::INFINITY),
            Size::new(false, true)
        )),
        (narrow, Some(narrow), Some(stage))
    );
    // Unbounded both ways: the stage fits, and the view is as large as
    // it.
    assert_eq!(
        laid_out(Limits::with_compression(
            Size::ZERO,
            Size::INFINITE,
            Size::new(true, true)
        ))
        .0,
        stage
    );
}

// Where no stage has a plan the view shows an empty space, in a node of
// its own size: its room where its limits bound it, and nothing where they
// compress it. In a tree with no place for the space, the node has no
// child.
#[test]
fn a_view_with_no_plan_is_an_empty_node_of_its_own_size() {
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    let renderer = renderer();
    let view = || -> Element<'static, ()> {
        stages(
            none(),
            scroller(block(50.0, 900.0))
                .ranges_from(Extent::lines(5))
                .up_to(Extent::lines(2))
                .named("notes"),
        )
        .into()
    };
    let room = Size::new(300.0, 400.0);
    let laid_out = |limits: Limits, own_tree: bool| {
        let mut view = view();
        let mut tree = if own_tree {
            Tree::new(view.as_widget())
        } else {
            Tree::empty()
        };
        let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let children: Vec<Rectangle> = node.children().iter().map(|child| child.bounds()).collect();
        (node.size(), children)
    };
    let nothing = Rectangle::new(Point::ORIGIN, Size::ZERO);
    assert_eq!(
        laid_out(Limits::new(Size::ZERO, room), true),
        (room, vec![nothing])
    );
    assert_eq!(
        laid_out(
            Limits::with_compression(Size::ZERO, room, Size::new(true, true)),
            true
        ),
        (Size::ZERO, vec![nothing])
    );
    assert_eq!(
        laid_out(Limits::new(Size::ZERO, room), false),
        (room, vec![nothing])
    );
}

/// A native widget 50 by 30 with an overlay that stands at its own corner
/// and a drag destination over its own box.
struct Hooked;

/// The overlay of `Hooked`: a box 10 by 10 at a point.
struct At(Point);

impl cosmic::iced::advanced::Overlay<(), cosmic::Theme, Renderer> for At {
    fn layout(&mut self, _: &Renderer, _: Size) -> cosmic::iced::advanced::layout::Node {
        cosmic::iced::advanced::layout::Node::new(Size::new(10.0, 10.0)).move_to(self.0)
    }
    fn draw(
        &self,
        _: &mut Renderer,
        _: &cosmic::Theme,
        _: &cosmic::iced::advanced::renderer::Style,
        _: cosmic::iced::advanced::Layout<'_>,
        _: mouse::Cursor,
    ) {
    }
}

impl cosmic::iced::advanced::Widget<(), cosmic::Theme, Renderer> for Hooked {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(
        &mut self,
        _: &mut cosmic::iced::advanced::widget::Tree,
        _: &Renderer,
        _: &cosmic::iced::advanced::layout::Limits,
    ) -> cosmic::iced::advanced::layout::Node {
        cosmic::iced::advanced::layout::Node::new(Size::new(50.0, 30.0))
    }
    fn draw(
        &self,
        _: &cosmic::iced::advanced::widget::Tree,
        _: &mut Renderer,
        _: &cosmic::Theme,
        _: &cosmic::iced::advanced::renderer::Style,
        _: cosmic::iced::advanced::Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
    fn overlay<'b>(
        &'b mut self,
        _: &'b mut cosmic::iced::advanced::widget::Tree,
        layout: cosmic::iced::advanced::Layout<'b>,
        _: &Renderer,
        _: &Rectangle,
        translation: Vector,
    ) -> Option<cosmic::iced::advanced::overlay::Element<'b, (), cosmic::Theme, Renderer>> {
        Some(cosmic::iced::advanced::overlay::Element::new(Box::new(At(
            layout.position() + translation,
        ))))
    }
    fn drag_destinations(
        &self,
        _: &cosmic::iced::advanced::widget::Tree,
        layout: cosmic::iced::advanced::Layout<'_>,
        _: &Renderer,
        destinations: &mut cosmic::iced::core::clipboard::DndDestinationRectangles,
    ) {
        use cosmic::iced::clipboard::dnd;
        let bounds = layout.bounds();
        destinations.push(dnd::DndDestinationRectangle {
            id: 7,
            rectangle: dnd::Rectangle {
                x: f64::from(bounds.x),
                y: f64::from(bounds.y),
                width: f64::from(bounds.width),
                height: f64::from(bounds.height),
            },
            mime_types: Vec::new(),
            actions: dnd::DndAction::Copy,
            preferred: dnd::DndAction::Copy,
        });
    }
}

// What a part of a view shows over the window (a menu, a tooltip) and
// where it takes a drop are passed through the view's root, and stand
// where the part is drawn: at its box in the plan where the stage fits the
// room, and, where the stage is scrolled by the view, at that box less how
// far the stage is scrolled. The second case is an open menu over a
// scrolled stage.
#[test]
fn an_overlay_and_a_drop_in_a_view_stand_where_their_part_is_drawn() {
    use cosmic::iced::advanced::Layout;
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    let renderer = renderer();
    let view = || -> View<'static, ()> {
        stages(
            none(),
            column(
                Kind::GroupSeparate,
                [
                    block(100.0, 400.0).into(),
                    part::unconverted(lay::child(|_| Element::new(Hooked))).named("hooked"),
                ],
            )
            .named("page"),
        )
    };
    for (room, scrolled_to) in [
        (Size::new(300.0, 600.0), None),
        (Size::new(300.0, 200.0), Some(100.0)),
    ] {
        let shown = view().shown(&renderer, room);
        assert_eq!(shown.scrolled(), scrolled_to.is_some());
        let planned = named(&shown.boxes(), "page/hooked");
        let on_screen = Point::new(planned.x, planned.y - scrolled_to.unwrap_or(0.0));

        let mut view: Element<'static, ()> = view().into();
        let mut tree = Tree::new(view.as_widget());
        let node =
            view.as_widget_mut()
                .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, room));
        if let Some(to) = scrolled_to {
            let mut scroll = Offsets {
                to: vec![to],
                found: Vec::new(),
            };
            view.as_widget_mut()
                .operate(&mut tree, Layout::new(&node), &renderer, &mut scroll);
            assert_eq!(scroll.found, [0.0], "the view's own scrollable");
        }
        {
            let mut overlay = view
                .as_widget_mut()
                .overlay(
                    &mut tree,
                    Layout::new(&node),
                    &renderer,
                    &Rectangle::with_size(room),
                    Vector::ZERO,
                )
                .expect("the part's overlay, through the root");
            // A holder of parts gathers their overlays into one, whose
            // node holds theirs: the part's own is the innermost.
            let node = overlay.as_overlay_mut().layout(&renderer, room);
            let mut innermost = &node;
            while let Some(held) = innermost.children().first() {
                innermost = held;
            }
            assert_eq!(innermost.size(), Size::new(10.0, 10.0));
            assert_eq!(innermost.bounds().position(), on_screen, "{room:?}");
        }
        let mut destinations = cosmic::iced::core::clipboard::DndDestinationRectangles::new();
        view.as_widget()
            .drag_destinations(&tree, Layout::new(&node), &renderer, &mut destinations);
        let dropped: Vec<_> = destinations
            .into_rectangles()
            .into_iter()
            .map(|destination| {
                let at = destination.rectangle;
                (destination.id, at.x, at.y, at.width, at.height)
            })
            .collect();
        assert_eq!(
            dropped,
            [(
                7,
                f64::from(on_screen.x),
                f64::from(on_screen.y),
                50.0,
                30.0
            )],
            "{room:?}"
        );
    }
}

// What a part of a view says to a screen reader is passed through the
// view's root: a button in a view has the nodes it has by itself, and
// where the stage is scrolled by the view they are under the nodes of the
// view's scrollable.
#[cfg(feature = "a11y")]
#[test]
fn accessibility_reaches_a_views_parts_through_its_root() {
    use cosmic::iced::advanced::Layout;
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    let renderer = renderer();
    let button = || -> Element<'static, u8> { widget::button::text("Send").on_press(1).into() };
    let count = |mut element: Element<'static, u8>, room: Size| {
        let mut tree = Tree::new(element.as_widget());
        let node =
            element
                .as_widget_mut()
                .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, room));
        let nodes =
            element
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        nodes.root().len() + nodes.children().len()
    };
    let view = || -> Element<'static, u8> {
        stages(
            Vec::<Part<'static, u8>>::new(),
            column(
                Kind::GroupSeparate,
                [
                    block(100.0, 400.0).into(),
                    part::unconverted(lay::child(move |_| button())).named("send"),
                ],
            )
            .named("page"),
        )
        .into()
    };
    let alone = count(button(), Size::new(300.0, 600.0));
    assert!(alone >= 1);
    assert_eq!(count(view(), Size::new(300.0, 600.0)), alone);
    assert!(count(view(), Size::new(300.0, 200.0)) > alone);
}

// What a named scroller keeps under its name is everything inside it, and
// a view in a leaf inside it is inside it. So a view in a leaf that is
// held by a named scroller of the outer view in every stage is the same
// view in each, with no word said: it moves with the scroller, which is
// kept by its name and not by its place. (The inner scroller is read
// before the one that holds it, which has nothing to scroll here.)
#[test]
fn a_view_inside_a_named_scroller_of_another_view_keeps_its_place_with_the_scroller() {
    let view = |name: Option<&'static str>| {
        move || -> Element<'static, ()> {
            let held = || -> Part<'static, ()> {
                let held = scroller(view_in_a_leaf(None)).up_to(Extent::lines(9));
                match name {
                    Some(name) => held.named(name),
                    None => held.into(),
                }
            };
            stages(
                [row(
                    Kind::GroupSeparate,
                    [block(300.0, 20.0).into(), held()],
                )],
                column(
                    Kind::GroupSeparate,
                    [block(100.0, 20.0).into(), block(100.0, 20.0).into(), held()],
                ),
            )
            .into()
        }
    };
    let rooms = [900.0, 900.0, 300.0, 900.0].map(|width| Size::new(width, 500.0));
    assert_eq!(
        positions_in(&view(Some("page")), &rooms, &[50.0]),
        [[0.0, 0.0], [50.0, 0.0], [50.0, 0.0], [50.0, 0.0]]
    );
    // Held by a scroller with no name, which is kept by its place, the
    // inner view is a new view in the other stage.
    assert_eq!(
        positions_in(&view(None), &rooms, &[50.0]),
        [[0.0, 0.0], [50.0, 0.0], [0.0, 0.0], [0.0, 0.0]]
    );
}

// A view reads which view it is from its own tree (`layout_root.rs`), and
// a named scroller is then kept under that and its name path. A tree that
// was not made for the view has no such state: the view is laid out all
// the same, and its named scroller is kept by its place, under no name,
// as an unnamed one is.
#[test]
fn a_view_laid_out_in_a_tree_that_is_not_its_own_keeps_its_scrollers_by_place() {
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    /// The names state is kept under in `tree`. The toolkit writes an id
    /// that is a name as the name, and any other in a word of its own.
    fn names(tree: &Tree) -> Vec<String> {
        let own = tree.id.as_ref().map(ToString::to_string);
        own.into_iter()
            .filter(|name| name.contains('/'))
            .chain(tree.children.iter().flat_map(names))
            .collect()
    }
    let renderer = renderer();
    let room = Size::new(400.0, 300.0);
    let laid_out = |own: bool| {
        let mut view: Element<'static, ()> =
            stages(none(), scroller(block(100.0, 3000.0)).named("cards")).into();
        let mut tree = if own {
            Tree::new(view.as_widget())
        } else {
            Tree::empty()
        };
        let node =
            view.as_widget_mut()
                .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, room));
        (node.size(), node.children().len(), names(&tree))
    };
    let (size, stages_laid_out, kept) = laid_out(true);
    assert_eq!((size, stages_laid_out), (room, 1));
    let [key] = kept.as_slice() else {
        panic!("one scroller is kept by name: {kept:?}");
    };
    // The view is known by its place, and the key says so.
    let (view, path) = key.split_once('/').unwrap_or_default();
    assert_eq!(path, "cards");
    let number = view.strip_prefix("place-").unwrap_or_default();
    assert!(
        number.len() == 16 && number.chars().all(|digit| digit.is_ascii_hexdigit()),
        "{key}"
    );
    // Told which it is, the key says that instead.
    let told = {
        let mut view: Element<'static, ()> =
            stages(none(), scroller(block(100.0, 3000.0)).named("cards"))
                .instance(7_u8)
                .into();
        let mut tree = Tree::new(view.as_widget());
        view.as_widget_mut()
            .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, room));
        names(&tree)
    };
    let [told] = told.as_slice() else {
        panic!("one scroller is kept by name: {told:?}");
    };
    assert!(
        told.starts_with("told-") && told.ends_with("/cards"),
        "{told}"
    );
    // Two views are two keys.
    assert_ne!(laid_out(true).2, kept);
    assert_eq!(laid_out(false), (room, 1, Vec::new()));
}

// A view's state in the tree of widgets is of a kind of its own, so a
// view built at a place that held another widget does not take what that
// widget left there for its own state: it is a new view at that place,
// with an identity, and its named scroller keeps its place when the stage
// changes. Here the place first holds a space, which has no state.
#[test]
fn a_view_built_where_another_widget_was_is_a_view_of_its_own() {
    let page = || -> Element<'static, ()> {
        let body = || scroller(block(200.0, 3000.0)).named("body");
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
    let (wide, narrow) = (Size::new(900.0, 500.0), Size::new(300.0, 500.0));
    let mut renderer = renderer();
    let mut built = |element: Element<'static, ()>, room: Size, cache: Cache, to: &[f32]| {
        let mut ui = UserInterface::build(element, room, cache, &mut renderer);
        let mut read = Offsets {
            to: to.to_vec(),
            found: Vec::new(),
        };
        ui.operate(&renderer, &mut read);
        (read.found, ui.into_cache())
    };
    let space: Element<'static, ()> = widget::space().width(10).height(10).into();
    let (none_yet, cache) = built(space, wide, Cache::default(), &[]);
    let (first, cache) = built(page(), wide, cache, &[1250.0]);
    let (again, cache) = built(page(), wide, cache, &[]);
    let (next_stage, _) = built(page(), narrow, cache, &[]);
    assert_eq!(
        (none_yet, first, again, next_stage),
        (vec![], vec![0.0], vec![1250.0], vec![1250.0])
    );
}

// A scroller with no name keeps its reading position by its place in the
// tree of widgets. Where it is a view's last stage and the room crosses
// that stage's least size, the view begins to scroll the stage itself, and
// the view's own scrollable stands where the stage stood. The two do not
// change places: what the root holds is another kind of widget in each
// shape, so the toolkit makes everything under it anew, and the scroller
// starts at the top, both when the view begins to scroll and when it
// stops. (A scroller with a name keeps its position through both:
// `a_named_scroller_keeps_its_place_where_its_stage_is_scrolled_by_the_view`.)
//
// The positions are read innermost first: the stage's scroller, then the
// view's scrollable where there is one.
#[test]
fn an_unnamed_scroller_that_is_a_views_last_stage_starts_at_the_top_when_the_view_scrolls_it() {
    let view = || -> Element<'static, ()> { stages(none(), scroller(block(200.0, 3000.0))).into() };
    let (fits, narrow) = (Size::new(900.0, 500.0), Size::new(100.0, 500.0));
    let renderer = renderer();
    let scrolled = |room| {
        stages(none(), scroller(block(200.0, 3000.0)))
            .shown(&renderer, room)
            .scrolled()
    };
    assert!(!scrolled(fits) && scrolled(narrow));
    assert_eq!(
        positions_in(&view, &[fits, fits, narrow, narrow, fits, fits], &[50.0]),
        [
            vec![0.0],
            vec![50.0],
            vec![0.0, 0.0],
            vec![0.0, 0.0],
            vec![0.0],
            vec![0.0]
        ]
    );
    // Scrolled part of the way while the view scrolls it, and back.
    assert_eq!(
        positions_in(&view, &[narrow, narrow, fits, narrow], &[50.0, 0.0]),
        [vec![0.0, 0.0], vec![50.0, 0.0], vec![0.0], vec![0.0, 0.0]]
    );
}

// A row long enough that the toolkit's own row would give its last part
// less than its plan
// (`layout::placed_tests::a_long_row_is_its_plans_size_and_so_is_each_of_its_parts`)
// is, as a view's stage, laid out by the kit's placing widget: each part
// stands at its plan's place and the row is its plan's size, so nothing
// differs and nothing is reported.
#[test]
fn a_long_row_as_a_views_stage_is_as_planned() {
    let renderer = renderer();
    let view = |count: usize| {
        let leaf = || {
            lay::child(|_| {
                widget::Space::new()
                    .width(Length::Fixed(23.7))
                    .height(Length::Fixed(10.0))
                    .into()
            })
        };
        let row = lay::row_child((0..count).map(|_| leaf()).collect(), 3.3);
        stages(none(), part::unconverted(row))
    };
    let room = Size::new(20_000.0, 100.0);
    for count in [30, 700] {
        let shown = view(count).shown(&renderer, room);
        assert_eq!((shown.stage(), shown.scrolled()), (Some(0), false));
        assert_eq!(shown.faults(), [], "{count}");
        assert_eq!(view(count).problems(&renderer, room), [], "{count}");
    }
    let drawn = drawn_in(view(700), &renderer, room);
    assert!(
        drawn
            .iter()
            .any(|drawn| drawn.size() == Size::new(18896.7, 10.0)),
        "{:?}",
        drawn.iter().take(3).collect::<Vec<_>>()
    );
}

/// What stands before the item of `page_with_an_item`.
#[derive(Clone, Copy)]
enum Before {
    /// Nothing: the item is the page's first part.
    Nothing,
    /// A plain block.
    Block,
    /// Another item of the same shape, named `first`.
    Item,
}

/// A page that is a column of what stands `before`, an item named `row`,
/// and a last part. An item here is what a setting's row is, an own root,
/// and its one stage holds a leaf that keeps state by its place in the
/// tree of widgets: a scrollable of the toolkit with no name, 60 high
/// over content 300 high.
fn page_with_an_item(before: Before) -> Element<'static, ()> {
    let keeps = || {
        part::unconverted(lay::child(|_| {
            cosmic::iced::widget::scrollable(widget::Space::new().width(100).height(300))
                .width(100)
                .height(60)
                .into()
        }))
    };
    let mut parts: Vec<Part<'static, ()>> = Vec::new();
    match before {
        Before::Nothing => {}
        Before::Block => parts.push(block(100.0, 20.0).into()),
        Before::Item => parts.push(item(own_root(none(), keeps()), "first")),
    }
    parts.push(item(own_root(none(), keeps()), "row"));
    parts.push(block(100.0, 20.0).into());
    stages(none(), column(Kind::GroupSeparate, parts).named("page")).into()
}

// A setting row is an item of its card, and an item keeps its state when
// its neighbours come and go (`view_part.rs`, "Names"). The item is
// matched by its name among what its holder shows, and what is in it is
// kept under its name path (`layout_kept.rs`), so its place among its
// neighbours does not matter.
//
// Built again as it was, the scrollable inside the item keeps its
// reading position. With a plain block before the item taken away, or
// one put before it, the item is at another position, where a widget of
// another kind stood, and the scrollable keeps its reading position all
// the same.
#[test]
fn an_item_keeps_its_parts_state_when_a_part_before_it_comes_or_goes() {
    let room = Size::new(400.0, 300.0);
    let with: &dyn Fn() -> Element<'static, ()> = &|| page_with_an_item(Before::Block);
    let without: &dyn Fn() -> Element<'static, ()> = &|| page_with_an_item(Before::Nothing);
    // Scrolled to 30 in the first build, and kept in every build after
    // it: the same page, the page without its first part, and the page
    // with that part back.
    assert_eq!(
        positions_over(
            &[(with, room), (with, room), (without, room), (with, room)],
            &[30.0]
        ),
        [[0.0], [30.0], [30.0], [30.0]]
    );
    // The same the other way: kept when a part is put before it.
    assert_eq!(
        positions_over(&[(without, room), (without, room), (with, room)], &[30.0]),
        [[0.0], [30.0], [30.0]]
    );
}

// The stronger case of the test above, which is the one a card of setting
// rows meets: the part before the item is another item of the same
// shape. Everything under each has the same kinds in the same order,
// so by place the one that moves up would be matched with the tree the
// first left, all the way down, and would be given the first one's state:
// in a card of settings the focus, a cursor, a selection or the text
// being typed, landing in another setting.
//
// Each is matched by its name. Built without the first, `row` has its own
// 30 and not the first's 10. With the first put back, the first starts at
// the top, since what it had went with it, and `row` has its 30 still.
#[test]
fn an_item_is_not_given_the_state_of_an_equal_item_that_went_before_it() {
    let room = Size::new(400.0, 300.0);
    let both: &dyn Fn() -> Element<'static, ()> = &|| page_with_an_item(Before::Item);
    let alone: &dyn Fn() -> Element<'static, ()> = &|| page_with_an_item(Before::Nothing);
    assert_eq!(
        positions_over(
            &[(both, room), (both, room), (alone, room), (both, room)],
            &[10.0, 30.0]
        ),
        [
            vec![0.0, 0.0],
            vec![10.0, 30.0],
            vec![30.0],
            vec![0.0, 30.0]
        ]
    );
}

/// A menu of the kit's own, opened by a button that is a part of a view,
/// in a window (`crate::window::WindowUi`): the window's one chain, with a
/// menu surface anchored at the button.
mod kit_menu {
    use super::*;
    use crate::menu::{Menu, MenuItem};
    use crate::popup::Panel;
    use crate::window::{Toggle, UiEvent, WindowUi};
    use cosmic::iced::widget as native;
    use cosmic::iced::window as native_window;
    use std::time::Instant;

    /// The one menu there is.
    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Opened;

    type Ev = UiEvent<Opened, ()>;

    /// The name of the button, as a widget and as a part.
    pub(super) const BUTTON: &str = "opens";

    fn icon(name: &'static str) -> cosmic::widget::icon::Handle {
        cosmic::widget::icon::from_name(name).handle()
    }

    fn panels(window: &WindowUi<Opened>) -> Vec<Panel<'_, Ev>> {
        let Some(request) = window.chain() else {
            return Vec::new();
        };
        let menu = Menu::new().item(MenuItem {
            message: UiEvent::Application(()),
            label: "Copy".into(),
            icon: None,
            shortcut: None,
            mark: None,
            disabled_reason: None,
            destructive: false,
            detail: None,
        });
        crate::window::menu_surface(menu, icon, "menu".into()).panels(
            widget::Id::new(BUTTON),
            request.path().to_vec(),
            request.on_path(),
            |message| message,
        )
    }

    /// The page: 200 of something, the button, 300 of something more.
    pub(super) fn page() -> View<'static, ()> {
        let button = part::unconverted(lay::child(|_| {
            crate::window::trigger(
                BUTTON,
                Opened,
                crate::popup::focus_target(
                    BUTTON,
                    native::button(native::space().width(60).height(30))
                        .padding(0)
                        .on_press(Toggle),
                )
                .on_activate(Toggle),
            )
        }))
        .named(BUTTON);
        stages(
            none(),
            column(
                Kind::GroupSeparate,
                [
                    block(100.0, 200.0).into(),
                    button,
                    block(100.0, 300.0).into(),
                ],
            )
            .named("page"),
        )
    }

    /// The page in a window of `room`, as an application runs it.
    pub(super) struct App {
        pub(super) window: WindowUi<Opened>,
        room: Size,
        renderer: Renderer,
        cache: Option<Cache>,
        cursor: mouse::Cursor,
    }

    impl App {
        pub(super) fn new(room: Size) -> Self {
            let mut app = Self {
                window: WindowUi::new(crate::window::fixture::icon),
                room,
                renderer: renderer(),
                cache: None,
                cursor: mouse::Cursor::Unavailable,
            };
            app.frame();
            app
        }

        /// The page built in the window as it is now, over what the
        /// last build kept, for `run` to use.
        fn with_ui<T>(
            &mut self,
            run: impl FnOnce(&mut UserInterface<'_, Ev, cosmic::Theme, Renderer>, &mut Renderer) -> T,
        ) -> T {
            let root: Element<'_, Ev> = self
                .window
                .mount(Element::from(page()), panels(&self.window), |message| {
                    message
                })
                .into();
            let cache = self.cache.take().unwrap_or_default();
            let mut ui = UserInterface::build(root, self.room, cache, &mut self.renderer);
            let out = run(&mut ui, &mut self.renderer);
            self.cache = Some(ui.into_cache());
            out
        }

        fn send(&mut self, events: &[Event]) {
            let cursor = self.cursor;
            let published = self.with_ui(|ui, renderer| {
                let mut published = Vec::new();
                for event in events {
                    let _ = ui.update(
                        std::slice::from_ref(event),
                        cursor,
                        renderer,
                        &mut cosmic::iced::advanced::clipboard::Null,
                        &mut published,
                    );
                }
                published
            });
            for event in published {
                if let UiEvent::Internal(action) = event {
                    self.window.apply(action);
                }
            }
        }

        fn frame(&mut self) {
            for _ in 0..2 {
                self.send(&[Event::Window(native_window::Event::RedrawRequested(
                    Instant::now(),
                ))]);
            }
        }

        /// Scroll the view's own scrollable down by `to`, and say how many
        /// scrollables there are.
        pub(super) fn scroll(&mut self, to: f32) -> usize {
            let mut scroll = Offsets {
                to: vec![to],
                found: Vec::new(),
            };
            self.with_ui(|ui, renderer| ui.operate(renderer, &mut scroll));
            self.frame();
            scroll.found.len()
        }

        pub(super) fn press(&mut self, at: Point) {
            self.cursor = mouse::Cursor::Available(at);
            self.send(&[Event::Mouse(mouse::Event::CursorMoved { position: at })]);
            self.frame();
            self.send(&[Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            ))]);
            self.send(&[Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            ))]);
            self.frame();
        }

        /// Where the window has the button, as it is seen.
        pub(super) fn button(&self) -> Rectangle {
            self.window
                .anchors()
                .visible(&widget::Id::new(BUTTON))
                .expect("the button is shown")
        }

        /// The surfaces open over the window.
        pub(super) fn surfaces(&self) -> Vec<Rectangle> {
            self.window.anchors().surfaces()
        }
    }
}

// A menu of the kit's own, opened by a button in a stage that the view
// scrolls, stands at its button as the button is seen. The stage is 530
// and more high and the window 300, so the view shows it in its own
// scrollable; scrolled down by 100, the button is seen 100 above its
// plan's box, the window knows it there, and the menu opens as far from
// the button as it does in a window high enough for the whole stage,
// where nothing is scrolled.
#[test]
fn a_kit_menu_opened_over_a_scrolled_stage_stands_at_its_button() {
    let renderer = renderer();
    let path = format!("page/{}", kit_menu::BUTTON);
    let opened = |room: Size, scrolled: Option<f32>| {
        let shown = kit_menu::page().shown(&renderer, room);
        assert_eq!(shown.scrolled(), scrolled.is_some(), "{room:?}");
        let planned = named(&shown.boxes(), &path);
        let mut app = kit_menu::App::new(room);
        if let Some(by) = scrolled {
            assert_eq!(app.scroll(by), 1, "the view's own scrollable");
        }
        let seen = Rectangle {
            y: planned.y - scrolled.unwrap_or(0.0),
            ..planned
        };
        assert_eq!(app.button(), seen, "{room:?}");
        assert_eq!(app.surfaces(), []);
        app.press(seen.center());
        assert!(app.window.chain().is_some(), "the press opens the menu");
        let surfaces = app.surfaces();
        let [surface] = surfaces.as_slice() else {
            panic!("one menu: {surfaces:?}");
        };
        // The menu, from the corner of the button as it is seen.
        (
            Vector::new(surface.x - seen.x, surface.y - seen.y),
            surface.size(),
        )
    };
    let whole = opened(Size::new(300.0, 800.0), None);
    let scrolled = opened(Size::new(300.0, 300.0), Some(100.0));
    assert_eq!(scrolled, whole);
    // Below the button, and not at the place the button has in the plan.
    assert!(whole.0.y > 0.0 && whole.0.y < 60.0, "{whole:?}");
}
