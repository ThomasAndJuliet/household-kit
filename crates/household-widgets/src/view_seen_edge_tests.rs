// SPDX-License-Identifier: GPL-3.0-only

//! Controls that are a word or a picture alone stand by it
//! ([`Leaf::seen_within`]): the box round it, which takes the press and is
//! lit under the pointer, hangs over the room beside it. How the engine places
//! them is tested there (`household-layout/tests/overhang.rs`); here, that each
//! control says what it draws, that the kit's surfaces and scrollers have the
//! room that they say, and that what hangs over is the control as much as the
//! rest is.

use super::part_tests::{block, named, round_the_picture};
use super::*;
use crate::button::{ButtonLook, action_icon};
use crate::spacing::{SPACE_S, SPACE_XS, SPACE_XXS, SPACE_XXXS, control_height, toggle_height};
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::{Event, Point, Rectangle, Size, mouse};
use cosmic::widget::icon;

const ROOM: Size = Size::new(400.0, 300.0);

fn pin() -> icon::Handle {
    icon::from_name("view-pin-symbolic").handle()
}

fn alone<M: Clone + 'static>(part: Part<'static, M>) -> View<'static, M> {
    stages(Vec::<Part<'static, M>>::new(), part)
}

/// A surface of `kind` as wide as the room, with `parts` one under the other
fn on<const N: usize>(kind: Kind, parts: [Part<'static, u8>; N]) -> Part<'static, u8> {
    frame(kind, column(Kind::GroupRelated, parts))
}

fn boxes(part: Part<'static, u8>) -> Vec<(String, Rectangle)> {
    alone(part).shown(&renderer(), ROOM).boxes()
}

fn tertiary(name: &'static str) -> Part<'static, u8> {
    ActionButton::tertiary("Fell the elm", 1).named(name)
}

fn dropdown(name: &'static str) -> Part<'static, u8> {
    let trees = [Choice::new(1_u8, "Pine"), Choice::new(2, "Elm")];
    Dropdown::new(trees, &1, |tree| tree)
        .called("Tree")
        .named(name)
}

/// Text that takes the width that is left
fn text(name: &'static str) -> Part<'static, u8> {
    Text::new(TextStyle::Interface, "The harbour".to_string())
        .grows()
        .named(name)
}

// In a card, whose room is as wide as the widest inset, what is seen of every
// control begins where the text begins, and at the end of a row ends where the
// text would. A button with a box stands by its box.
#[test]
fn what_is_seen_is_in_line_with_the_text() {
    let icon = |name: &'static str| IconButton::new(pin(), "Pin", 1_u8).named(name);
    let toggle = |name| IconToggle::new(pin(), "Pin", true, |_| 1_u8).named(name);
    let danger = ActionButton::tertiary_destructive("Fell the elm", 1_u8).named("danger");
    let boxed = |name| ActionButton::secondary("Look", 1_u8).named(name);
    let controls = [
        ("tertiary", tertiary("tertiary"), SPACE_S, SPACE_S),
        ("danger", danger, SPACE_S, SPACE_S),
        (
            "icon",
            icon("icon"),
            round_the_picture(control_height()),
            round_the_picture(control_height()),
        ),
        (
            "toggle",
            toggle("toggle"),
            round_the_picture(toggle_height()),
            round_the_picture(toggle_height()),
        ),
        ("dropdown", dropdown("dropdown"), SPACE_XXS, SPACE_XXXS),
        ("boxed", boxed("boxed"), 0.0, 0.0),
    ];
    for (name, control, start, end) in controls {
        let at_its_end = row(Kind::GroupRelated, [text("before"), control.clone()]);
        let shown = boxes(on(Kind::Card, [text("text"), control]));
        assert_eq!(named(&shown, "text").x, SPACE_S);
        assert_eq!(named(&shown, name).x + start, SPACE_S, "{name}: {shown:?}");
        let shown = boxes(on(Kind::Card, [at_its_end]));
        let at = named(&shown, name);
        assert_eq!(
            at.x + at.width - end,
            ROOM.width - SPACE_S,
            "{name}: {shown:?}"
        );
    }
}

// A side bar paints at the left of its text and nowhere else: at the end of a
// row in the text a button stands as it does without the bar.
#[test]
fn a_side_bar_leaves_the_far_edge_of_its_text_as_it_was() {
    let said = || row(Kind::GroupRelated, [text("said"), tertiary("end")]);
    let barred = SideBar::beside_text(SideBarColour::Accent, said()).into();
    let end = |part| named(&boxes(on(Kind::Card, [part])), "end").x;
    assert_eq!(end(barred), end(said()));
}

// A button with an icon is the icon alone at a lower level, and stands by that.
#[test]
fn a_button_that_becomes_its_icon_stands_by_the_icon() {
    let copy = |level| {
        let copy = ActionButton::tertiary("Copy the sheet", 1_u8).icon(Icon::silent(pin()));
        let view = on(Kind::Card, [copy.named("copy")]).at(level);
        named(
            &stages(Vec::<Part<u8>>::new(), view)
                .shown(&renderer(), ROOM)
                .boxes(),
            "copy",
        )
    };
    assert_eq!(copy(Level::Preferred).x, 0.0);
    let small = copy(Level::Strong);
    assert_eq!(small.width, control_height());
    let icon = f32::from(action_icon(ButtonLook::Tertiary));
    assert_eq!(small.x, SPACE_S - (control_height() - icon) / 2.0);
}

// A low dialog has 8 round its content and a page's row of tools none at all: a
// box goes as far as there is room, and never past the surface's edge.
#[test]
fn a_box_hangs_over_as_far_as_there_is_room() {
    for (kind, room) in [(Kind::Card, SPACE_S), (Kind::LowDialog, SPACE_XXS)] {
        assert_eq!(kind.inset().left, room);
        let at_the_end = row(Kind::GroupRelated, [text("before"), tertiary("end")]);
        let shown = boxes(on(kind, [tertiary("start"), at_the_end]));
        assert_eq!(named(&shown, "start").x, 0.0, "{kind:?}");
        let end = named(&shown, "end");
        assert_eq!(end.x + end.width, ROOM.width, "{kind:?}");
    }
    let shown = boxes(column(Kind::GroupRelated, [tertiary("start")]));
    assert_eq!(named(&shown, "start").x, 0.0, "there is nothing beside it");
}

// Between two such buttons their boxes touch, so that their words are twice the
// inset apart; where there is one, the gap is its inset or the row's, whichever
// is the larger; and the lines of a wrap are as a row is.
#[test]
fn between_two_words_the_boxes_touch() {
    let boxed = |name: &'static str| ActionButton::secondary("Look", 1_u8).named(name);
    let icon = |name: &'static str| IconButton::new(pin(), "Pin", 1_u8).named(name);
    let square = round_the_picture(control_height());
    for (what, parts, apart) in [
        ("two words", [tertiary("a"), tertiary("b")], 0.0),
        ("a word and a box", [tertiary("a"), boxed("b")], 0.0),
        ("a box and a word", [boxed("a"), tertiary("b")], 0.0),
        ("two boxes", [boxed("a"), boxed("b")], SPACE_XS),
        (
            "two pictures",
            [icon("a"), icon("b")],
            (SPACE_XS - 2.0 * square).max(0.0),
        ),
    ] {
        for held in [
            row(Kind::GroupRelated, parts.clone()),
            wrap(Kind::GroupRelated, parts),
        ] {
            let shown = boxes(on(Kind::Card, [held]));
            let (a, b) = (named(&shown, "a"), named(&shown, "b"));
            assert_eq!(b.x - (a.x + a.width), apart, "{what}: {shown:?}");
        }
    }
}

/// A card with a text button over a scroller that has one too, and more than it
/// has room for
fn scrolled() -> Part<'static, u8> {
    let long = [tertiary("within"), block(100.0, 900.0).named("long")];
    let list = scroller(column(Kind::GroupRelated, long)).named("list");
    on(Kind::Card, [tertiary("over"), list])
}

// What hangs over is the control: a press there is a press of it, the pointer's
// shape is a control's, and the room past it is the card's. So it is in a
// scroller too, which cuts off what it scrolls at the room of its surface.
#[test]
fn what_hangs_over_takes_the_press() {
    let view = || -> cosmic::Element<'static, u8> { alone(scrolled()).into() };
    let shown = boxes(scrolled());
    for name in ["over", "list/within"] {
        let at = named(&shown, name);
        assert_eq!(at.x, 0.0, "{name}: {shown:?}");
        let edge = Point::new(at.x + 2.0, at.center_y());
        let mut window = Mounted::new(ROOM);
        assert_eq!(
            window.press(&view, edge, mouse::Button::Left),
            [1],
            "{name}"
        );
        let shape = window.shape_at(&view, edge);
        assert_eq!(shape, mouse::Interaction::Pointer, "{name}");
        let beside = Point::new(at.x + at.width + 2.0, at.center_y());
        assert_eq!(window.press(&view, beside, mouse::Button::Left), [0_u8; 0]);
    }
}

// The wash under the pointer and the keyboard's outline are drawn on the whole
// box, in the part that hangs over as in the rest, and are not cut off at the
// edge of the text, on the card or in the scroller.
#[test]
fn what_hangs_over_is_drawn_whole() {
    let view = || -> cosmic::Element<'static, u8> { alone(scrolled()).into() };
    let shown = boxes(scrolled());
    let pixel = |drawn: &[u8], x: f32, y: f32| {
        let at = (y as usize * ROOM.width as usize + x as usize) * 4;
        <[u8; 4]>::try_from(&drawn[at..at + 4]).expect("four bytes")
    };
    for name in ["over", "list/within"] {
        let at = named(&shown, name);
        let middle = at.center_y();
        let (first, last) = (at.x, at.x + at.width - 1.0);
        let mut window = Mounted::new(ROOM);
        let at_rest = window.drawn(&view);
        window.point(&view, at.center());
        let washed = window.drawn(&view);
        for x in [first + 3.0, SPACE_S - 2.0, last - 3.0] {
            let (rest, wash) = (pixel(&at_rest, x, middle), pixel(&washed, x, middle));
            assert_ne!(rest, wash, "{name}: no wash at {x}");
            assert_eq!(wash, pixel(&washed, first + 5.0, middle), "{name} at {x}");
        }
        let mut window = Mounted::new(ROOM);
        assert_eq!(window.focus_at(&view, at), Some(at), "{name}");
        let outlined = window.drawn(&view);
        for x in [first, last] {
            let (rest, line) = (pixel(&at_rest, x, middle), pixel(&outlined, x, middle));
            assert_ne!(rest, line, "{name}: no outline at {x}");
        }
    }
}

// A button keeps the width of the widest of its words. Where no box is seen, a
// shorter one begins where the widest does, in line with the text above it; in a box
// it is in the middle, and so is the mark of what is under way, which is no word.
#[test]
fn a_shorter_word_without_a_box_begins_where_the_widest_does() {
    /// How far what is drawn in the button is from its box at each side
    fn beside(button: &ActionButton<u8>) -> (f32, f32) {
        let part = || Part::from(button.clone()).named("button");
        let (_, at) = boxes(part()).pop().expect("the button");
        let mut window = Mounted::new(ROOM);
        // In a window in front the mark of what is under way turns, and is not there yet
        let behind = Event::Window(cosmic::iced::window::Event::Unfocused);
        window.send(&|| alone(part()).into(), &[behind]);
        let drawn = window.drawn(&|| alone(part()).into());
        let row = |y: usize| &drawn[y * ROOM.width as usize * 4..];
        // Inside the border that the box may have, clear of its corners
        let (from, to) = ((at.x + 4.0) as usize, (at.x + at.width - 4.0) as usize);
        let inked = |x: &usize| {
            let middle = at.center_y() as usize;
            let mut rows = middle - 5..middle + 5;
            rows.any(|y| row(y)[x * 4..x * 4 + 4] != row(y)[from * 4..from * 4 + 4])
        };
        let first = (from..to).find(inked).expect("a word");
        let last = (from..to).rfind(inked).expect("a word");
        (first as f32 - at.x, at.x + at.width - 1.0 - last as f32)
    }
    const WIDEST: &str = "Hide all of the details";
    let words = |button: ActionButton<u8>| button.other_labels([WIDEST]);
    for make in [ActionButton::tertiary, ActionButton::tertiary_destructive] {
        let (alone, _) = beside(&make("Hide", 1));
        let (start, end) = beside(&words(make("Hide", 1)));
        assert_eq!(start, alone);
        assert!(end > start + 50.0, "{start} and {end}");
    }
    let under_way = words(ActionButton::tertiary("Hide", 1)).under_way(true);
    for button in [words(ActionButton::secondary("Hide", 1)), under_way] {
        let (start, end) = beside(&button);
        assert!((start - end).abs() <= 3.0, "{start} and {end}");
        assert!(start > 50.0, "{start}");
    }
}

// A surface that paints its own box and has no room in it, a card of settings,
// holds a word as its edge has it: the box is not drawn over the edge.
#[test]
fn a_box_is_never_over_the_edge_of_what_is_painted() {
    let within = column(Kind::SettingsCard, [tertiary("word")]).grows();
    let shown = boxes(on(Kind::Card, [within.named("within")]));
    let (within, word) = (named(&shown, "within"), named(&shown, "within/word"));
    assert_eq!((within.x, word.x), (SPACE_S, SPACE_S));
}

// Beside what scrolls down stands its bar, with its gap, in the room of the card:
// what is at the end of a line there hangs over what they leave of it.
#[test]
fn a_box_is_never_under_a_bar() {
    let end = row(Kind::GroupRelated, [text("before"), tertiary("end")]);
    let long = [end, block(100.0, 900.0).named("long")];
    let list = scroller(column(Kind::GroupRelated, long).grows()).grows();
    let shown = boxes(on(Kind::Card, [list.named("list")]));
    let end = named(&shown, "list/end");
    let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    assert!(bar < SPACE_S);
    assert_eq!(end.x + end.width, ROOM.width - bar);
}

// A page that scrolls whole has its room inside the scroller, where the bar lies over
// it: what hangs over that room ends where the bar begins.
#[test]
fn a_box_is_never_under_a_bar_in_the_room_of_its_page() {
    let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    for (kind, width) in [(Kind::Card, 400.0), (Kind::Panel, 400.0)] {
        let end = row(Kind::GroupRelated, [text("before"), tertiary("end")]);
        let long = [end, block(100.0, 900.0).named("long")];
        let page = frame(kind, column(Kind::GroupRelated, long)).grows();
        let list = scroller(page).grows().named("list");
        let shown = boxes(list);
        let (list, end) = (named(&shown, "list"), named(&shown, "list/end"));
        assert_eq!(list.width, width);
        assert_eq!(end.x + end.width, width - bar, "{kind:?}");
    }
}

// Every item of a list is told to grow, and so is a control that is to have the room
// there is: its word begins in line with the text all the same.
#[test]
fn a_control_that_grows_is_in_line() {
    let icon = |name: &'static str| Part::from(IconButton::new(pin(), "Pin", 1_u8)).named(name);
    let controls = [
        (tertiary("a"), SPACE_S),
        (icon("a"), round_the_picture(control_height())),
        (dropdown("a"), SPACE_XXS),
    ];
    for (control, inset) in controls {
        let shown = boxes(on(Kind::Card, [text("text"), control.grows()]));
        let (text, control) = (named(&shown, "text"), named(&shown, "a"));
        assert_eq!(control.x + inset, text.x);
    }
}

// What only sets its part in has no edge that is seen: what is at the end of a
// row in it ends in line with what is under it, also where it has no room itself.
#[test]
fn what_is_set_in_ends_in_line_with_the_rest() {
    let bin = |name: &'static str| IconButton::new(pin(), "Fell", 1_u8).named(name);
    let line = |name, held| row(Kind::GroupRelated, [text(name), held]);
    let set_in = frame(Kind::Indented, line("a", bin("in")));
    assert_eq!(Kind::Indented.inset().right, 0.0);
    let shown = boxes(on(Kind::Card, [set_in, line("b", bin("under"))]));
    let end = |name| named(&shown, name).x + named(&shown, name).width;
    assert_eq!(end("in"), end("under"));
    assert_eq!(
        end("in") - round_the_picture(control_height()),
        ROOM.width - SPACE_S
    );
}
