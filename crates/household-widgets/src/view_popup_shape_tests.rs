// SPDX-License-Identifier: GPL-3.0-only

//! The shape of a pop-up (`popup_surface::holding`): one thing that has a box of its own
//! fills it and is drawn as it is anywhere, with the pop-up's ground under it and its
//! shadow round it; several things stand on a card. The pictures are drawn by the real
//! widgets and read pixel by pixel.

use super::part::unconverted;
use super::part_tests::named;
use super::surface_tests::{Picture, drawn, same};
use super::*;
use crate::ShortTextBox;
use crate::button::ButtonLook;
use crate::layout::{self, Child};
use crate::popup_surface::{holding, reserve_shadow, shadow_padding};
use crate::spacing::control_height;
use crate::surface::Surface;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::{Background, Border, Color, Length, Point, Rectangle, Size, mouse};
use cosmic::{Element, Theme, widget};

/// A picture of an application's own: its leaf says its corners and draws them
#[derive(Clone, Value)]
struct Harbour(Unmeasured<Corners>);

impl<'a, M: 'a> Leaf<'a, M> for Harbour {
    fn view(&self, _: Level) -> Element<'a, M> {
        let corners = self.0.0;
        let look = move |theme: &Theme| {
            let sky = Color::from_rgb8(0x8f, 0xb9, 0xd6);
            let sea = Color::from_rgb8(0x1f, 0x4e, 0x6b);
            let down = cosmic::iced::gradient::Linear::new(cosmic::iced::Degrees(180.0))
                .add_stop(0.0, sky)
                .add_stop(0.55, sky)
                .add_stop(0.6, sea)
                .add_stop(1.0, sea);
            widget::container::Style {
                background: Some(Background::Gradient(down.into())),
                border: Border {
                    radius: corners.radius(theme).into(),
                    ..Border::default()
                },
                ..widget::container::Style::default()
            }
        };
        widget::container(widget::space().width(140).height(80))
            .width(Length::Fill)
            .class(cosmic::theme::Container::custom(look))
            .into()
    }

    fn corners(&self) -> Option<Corners> {
        Some(self.0.0)
    }
}

fn save() -> Icon {
    Icon::silent(widget::icon::from_name("document-save-symbolic"))
}

/// Each thing that has a box of its own
pub(super) fn things() -> Vec<(&'static str, Part<'static, ()>)> {
    let typed: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::starting_with("elm")));
    let pages = || [Choice::new(1_u8, "Paper"), Choice::new(2, "Text")];
    let label = || Label::new("High water").into_part();
    let words = DisclosureWords {
        show_details: "Show details".into(),
        hide_details: "Hide details".into(),
    };
    let mut things: Vec<(&'static str, Part<'static, ()>)> = [
        ButtonLook::Primary,
        ButtonLook::Secondary,
        ButtonLook::Tertiary,
        ButtonLook::Destructive,
        ButtonLook::TertiaryDestructive,
    ]
    .into_iter()
    .map(|look| ("a button", ActionButton::new(look, "Add a note", ()).into()))
    .collect();
    let others: Vec<(&'static str, Part<'static, ()>)> = vec![
        (
            "an icon button",
            IconButton::showing(save(), "Save", ()).into(),
        ),
        (
            "a toggle",
            IconToggle::new(
                widget::icon::from_name("document-save-symbolic"),
                "Keep",
                true,
                |_| (),
            )
            .into(),
        ),
        (
            "a disclosure",
            Disclosure::new(false, |_| (), &words).into(),
        ),
        (
            "an entry",
            NavigationEntry::new("Tides", ()).current(true).into(),
        ),
        (
            "an information button",
            InformationButton::new(ReadOnly::text("2 of 5"), false, ()).into_part(),
        ),
        (
            "a menu button",
            MenuButton::new(ButtonLook::Secondary, "Sort").into(),
        ),
        ("segments", Segments::new(pages(), &1, |_| ()).into()),
        (
            "a dropdown",
            Dropdown::new(pages(), &1, |_| ())
                .called("View")
                .into_part(),
        ),
        (
            "a search box",
            SearchBox::new(typed, "Search the tides", |_| ()).into(),
        ),
        ("a command", CommandBox::new("echo tide").into()),
        (
            "a notice",
            Notice::new(Meaning::Failure, "The harbour is closed")
                .emphasised()
                .into_part(),
        ),
        (
            "a ground",
            on_ground(Color::from_rgb8(0xee, 0xe0, 0xc0), label()).into(),
        ),
        (
            "a ground with corners",
            on_ground(Color::from_rgb8(0xee, 0xe0, 0xc0), label())
                .corners(14.0)
                .into(),
        ),
        ("a card", frame(Kind::Card, label())),
        (
            "a square picture",
            leaf(Harbour(Unmeasured(Corners::Square))),
        ),
        ("a round picture", leaf(Harbour(Unmeasured(Corners::Round)))),
    ];
    things.extend(others);
    things.extend(things_given_a_width(typed));
    things
}

/// Things that the view says a width of, which is more than they ask for
fn things_given_a_width(typed: &'static ShortTextBox) -> [(&'static str, Part<'static, ()>); 7] {
    let button = || ActionButton::secondary("Add a note", ());
    let picture = || leaf(Harbour(Unmeasured(Corners::Small)));
    let search = || SearchBox::new(typed, "Search the tides", |_| ());
    let menu = || MenuButton::new(ButtonLook::Secondary, "Sort");
    [
        ("a button that grows", button().grows()),
        ("a wide button", button().wide(measures::LABEL)),
        ("a menu button that grows", menu().grows()),
        ("a wide search box", search().wide(measures::SEARCH)),
        ("a search box that grows", search().grows()),
        ("a picture that grows", picture().grows()),
        ("a wide picture", picture().wide(measures::LABEL)),
    ]
}

const ROOM: Size<u32> = Size::new(260, 120);

fn picture(child: Child<'static, ()>, theme: &Theme, behind: Color) -> Picture {
    drawn(
        &unconverted(child),
        theme,
        ROOM,
        behind,
        (Color::BLACK, Color::BLACK),
    )
}

/// Whether the middle of the pixel at `x`, `y` is in `bounds` with its corners cut round by
/// `radius`, and further than `margin` from the edge. With a margin below nothing it may be
/// so much outside.
fn is_in(bounds: Rectangle, radius: [f32; 4], margin: f32, x: u32, y: u32) -> bool {
    let at = Point::new(x as f32 + 0.5, y as f32 + 0.5);
    let (left, top) = (at.x - bounds.x, at.y - bounds.y);
    let (right, bottom) = (bounds.width - left, bounds.height - top);
    let (across, [above, below]) = match left < right {
        true => (left, [radius[0], radius[3]]),
        false => (right, [radius[1], radius[2]]),
    };
    let (down, corner) = match top < bottom {
        true => (top, above),
        false => (bottom, below),
    };
    let corner = corner.min(bounds.width / 2.0).min(bounds.height / 2.0);
    let inside = match across < corner && down < corner {
        true => corner - (corner - across).hypot(corner - down),
        false => across.min(down),
    };
    inside > margin
}

// A pop-up that holds one thing is that thing, where it is, on the pop-up's ground, in the
// thing's own shape: whatever is behind, nothing of that is seen in it, and outside the
// corners nothing but the shadow lies on what is behind. So the pop-up has no margin, no
// border and no corners of its own.
#[test]
fn one_thing_is_the_whole_of_its_pop_up() {
    let _window = crate::window::Context::default().enter();
    let behind = [Color::WHITE, Color::from_rgb8(0xc0, 0x20, 0xa0)];
    for theme in [Theme::light(), Theme::dark()] {
        for (what, thing) in things() {
            let thing = thing.named("thing");
            let corners = Child::from(thing.clone()).corners();
            let radius = corners.expect("it says its corners").radius(&theme);
            let pop_up = || holding(thing.clone());
            let view = stages(Vec::<Part<()>>::new(), unconverted(pop_up()));
            let window = Size::new(ROOM.width as f32, ROOM.height as f32);
            let bounds = named(&view.shown(&renderer(), window).boxes(), "thing");
            let room = shadow_padding();
            assert_eq!(bounds.position(), Point::new(room.left, room.top), "{what}");

            // The thing at the same place on nothing but the pop-up's ground
            let ground = Surface {
                corners: Corners::Square,
                raised: None,
                ..Surface::POPUP
            };
            let on_ground = layout::inset_child(thing.clone().into(), 0.0, None, Some(ground));
            let on_ground = layout::inset_child(on_ground, room, None, None);
            let expected = picture(on_ground, &theme, behind[0]);
            let shown = behind.map(|behind| picture(pop_up(), &theme, behind));
            // And by itself, with nothing under it
            let alone = layout::framed_child(thing.clone().into(), 0.0, |thing| thing);
            let alone = layout::inset_child(alone, room, None, None);
            let alone = picture(alone, &theme, behind[1]);
            for (x, y) in (0..ROOM.height).flat_map(|y| (0..ROOM.width).map(move |x| (x, y))) {
                let here = shown.each_ref().map(|picture| picture.at(x, y));
                if is_in(bounds, radius, 1.0, x, y) {
                    for here in here {
                        let expected = expected.at(x, y);
                        assert!(
                            same(here, expected),
                            "{what}, {bounds:?}, at {x}, {y}: {here:?}, not {expected:?}"
                        );
                    }
                } else if !is_in(bounds, radius, -1.0, x, y) {
                    assert!(!same(here[0], here[1]), "{what} is behind {x}, {y}");
                    let behind = behind[1].into_rgba8();
                    assert!(same(alone.at(x, y), behind), "{what} draws at {x}, {y}");
                }
            }
        }
    }
}

// A thing that says its corners draws its box over all the width that it is given: the
// ground of a pop-up would be seen beside it.
#[test]
fn one_thing_is_drawn_over_the_width_it_is_given() {
    let _window = crate::window::Context::default().enter();
    let typed: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::new()));
    let most = ROOM.width as f32;
    for (what, thing) in things_given_a_width(typed) {
        let wide = Child::from(thing.clone()).words().wide;
        let width = wide.map_or(most, |wide| wide.pixels());
        let alone = Child::from(column(Kind::RowList, [thing]).grows());
        let alone = picture(alone, &Theme::light(), Color::WHITE);
        let y = (control_height() / 2.0) as u32;
        let drawn = |x: f32| !same(alone.at(x as u32, y), [255; 4]);
        let edges = [0.0, width - 1.0];
        assert!(edges.into_iter().all(drawn), "{what}: {edges:?}");
        assert!(width == most || !drawn(width), "{what}");
    }
}

// What has no box of its own, or stands in a container, is a composition: it has the
// pop-up's inset, and the same card as is drawn with the toolkit's container for the menus
// and the information card.
//
// A text box is one, as a line can come under it and nothing may move then; and so is what
// stands in the middle of the width, with room at its sides.
#[test]
fn what_is_not_one_thing_stands_on_the_card() {
    let button = || ActionButton::secondary("Add a note", ()).into_part();
    let typed: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::new()));
    let entry = || TextEntry::new(typed, |_| ());
    let compositions = [
        Label::new("High water at noon").into_part(),
        row(Kind::RowList, [button()]),
        frame(Kind::DenseRow, button()),
        entry().called("Depth"),
        entry().helper("As on the chart").called("Depth"),
        button().centred(),
        SearchBox::new(typed, "Search", |_| ())
            .into_part()
            .caps_at(measures::LABEL)
            .centred(),
        leaf(Harbour(Unmeasured(Corners::Round))).centred(),
    ];
    for theme in [Theme::light(), Theme::dark()] {
        for part in compositions.clone() {
            let shown = picture(holding(part.clone()), &theme, Color::WHITE);
            let inset = Kind::Popup.inset();
            let card = layout::framed_child(part.into(), inset, move |content| {
                let card = widget::container(content).padding(inset);
                card.class(crate::popup_surface::style()).into()
            });
            let as_a_menu = reserve_shadow(card);
            let as_a_menu = picture(as_a_menu, &theme, Color::WHITE);
            for (x, y) in (0..ROOM.height).flat_map(|y| (0..ROOM.width).map(move |x| (x, y))) {
                assert!(same(shown.at(x, y), as_a_menu.at(x, y)), "at {x}, {y}");
            }
        }
    }
}

// What is raised by itself has a ground and a shadow already, and is given room for that
// shadow and no more. The shadow is not in a test's picture, so the boxes are counted.
#[test]
fn what_is_raised_by_itself_has_one_shadow() {
    for kind in [Kind::Popup, Kind::Dialog] {
        let raised = || Child::from(frame(kind, Label::new("High water")));
        let bare = reserve_shadow(raised());
        let frames = |child: Child<'static, ()>| child.frames(Level::Preferred);
        assert_eq!(frames(holding(raised())), frames(bare), "{kind:?}");
    }
}

// ---------------------------------------------------------------------------
// The text box without a border at rest
// ---------------------------------------------------------------------------

/// A box of one line and a box of several, in the look that is asked for
fn boxes(borderless: bool) -> [Box<dyn Fn() -> Element<'static, ()>>; 2] {
    use crate::text_box::{self, Caret, Look, TextBox};
    const WORDS: &str = "The tide turns at noon";
    let typed: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::starting_with(WORDS)));
    let held: TextBox = TextBox::starting_with(WORDS, Caret::End);
    let held: &'static TextBox = Box::leak(Box::new(held));
    let line = move || {
        let entry = TextEntry::new(typed, |_| ());
        let entry = match borderless {
            true => entry.borderless_at_rest(),
            false => entry,
        };
        stages(Vec::<Part<()>>::new(), entry.called("Comment")).into()
    };
    let lines = move || {
        let look = match borderless {
            true => Look::borderless_at_rest(),
            false => Look::normal(),
        };
        let editor = text_box::editor(held, look, |_| ()).height(Length::Fixed(80.0));
        let words = crate::text_menu::TextMenuWords::default();
        let menu = crate::text_menu::text_menu(editor, &words, crate::window::fixture::icon);
        text_box::wrap(menu, held, |_| ())
    };
    [Box::new(line), Box::new(lines)]
}

const BOX_ROOM: Size = Size::new(260.0, 80.0);
const IN_BOX: Point = Point::new(200.0, 16.0);

/// What a person does to the box before it is drawn
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    Points,
    Presses,
    OpensItsMenu,
    GivesItsMenuTheKeyboard,
}

fn box_drawn(view: &dyn Fn() -> Element<'static, ()>, does: Does, theme: &Theme) -> Vec<u8> {
    let mut window = Mounted::new(BOX_ROOM).under(theme.clone());
    window.frame(&view, std::time::Instant::now());
    match does {
        Does::Nothing => {}
        Does::Points => drop(window.point(&view, IN_BOX)),
        Does::Presses => drop(window.press(&view, IN_BOX, mouse::Button::Left)),
        Does::OpensItsMenu => drop(window.press(&view, IN_BOX, mouse::Button::Right)),
        Does::GivesItsMenuTheKeyboard => {
            window.press(&view, IN_BOX, mouse::Button::Right);
            window.point(&view, Point::new(255.0, 75.0));
            let unfocused = cosmic::iced::window::Event::Unfocused;
            window.send(&view, &[cosmic::iced::Event::Window(unfocused)]);
        }
    }
    window.drawn(&view)
}

// Pointed at or typed into, the box is the ordinary one to the last pixel. At rest its
// letters are where the ordinary one has them, and round them is what is behind the box.
#[test]
fn a_box_without_a_border_at_rest_differs_there_alone() {
    // The fonts are there before anything is made with them
    let _ = renderer();
    for theme in [Theme::light(), Theme::dark()] {
        let page = crate::look::page(&theme).into_rgba8();
        let behind = Color::from(theme.cosmic().bg_color()).into_rgba8();
        for (ordinary, borderless) in boxes(false).iter().zip(&boxes(true)) {
            for does in [Does::Points, Does::Presses] {
                let was = box_drawn(ordinary, does, &theme);
                assert!(was == box_drawn(borderless, does, &theme), "{does:?}");
            }
            let was = box_drawn(ordinary, Does::Nothing, &theme);
            let is = box_drawn(borderless, Does::Nothing, &theme);
            assert!(was != is);
            let width = BOX_ROOM.width as usize;
            let mut letters = 0;
            for (at, (was, is)) in was.chunks(4).zip(is.chunks(4)).enumerate() {
                let (x, y) = (at % width, at / width);
                let is_edge = x < 4 || y < 4 || x >= width - 4 || y >= 28;
                let colour = |pixel: &[u8]| [pixel[0], pixel[1], pixel[2], 255];
                if is_edge {
                    assert!(same(colour(is), behind), "at {x}, {y}: {is:?}");
                    continue;
                }
                let (was, is) = (!same(colour(was), page), !same(colour(is), behind));
                assert_eq!(was, is, "a letter at {x}, {y}");
                letters += usize::from(is);
            }
            assert!(letters > 100, "{letters}");
        }
    }
}

// Its own menu leaves it the focus, also where the menu is a window that takes the keyboard:
// what the menu is about is seen all the while, as in the ordinary box.
#[test]
fn a_box_without_a_border_at_rest_is_seen_under_its_menu() {
    let _ = renderer();
    for theme in [Theme::light(), Theme::dark()] {
        for (ordinary, borderless) in boxes(false).iter().zip(&boxes(true)) {
            for does in [Does::OpensItsMenu, Does::GivesItsMenuTheKeyboard] {
                let [was, is] = [ordinary, borderless].map(|view| {
                    let menu = box_drawn(view, does, &theme);
                    assert!(menu != box_drawn(view, Does::Presses, &theme));
                    menu
                });
                assert!(was == is, "{does:?}");
            }
        }
    }
}

// What is wrong with what is typed is seen without the pointer
#[test]
fn a_box_without_a_border_at_rest_shows_its_status() {
    let typed: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::starting_with("elm")));
    let view = |borderless: bool| {
        move || -> Element<'static, ()> {
            let entry = TextEntry::new(typed, |_| ()).status(Status::failure("No such tree"));
            let entry = match borderless {
                true => entry.borderless_at_rest(),
                false => entry,
            };
            stages(Vec::<Part<()>>::new(), entry.called("Tree")).into()
        }
    };
    let drawn = |borderless| box_drawn(&view(borderless), Does::Nothing, &Theme::light());
    assert!(drawn(true) == drawn(false));
}

// ---------------------------------------------------------------------------
// For a person to look at
// ---------------------------------------------------------------------------

/// Draws pop-ups over a text, and the text box in its states, light and dark, as
/// `popup-shape-{light,dark}.ppm` in `HOUSEHOLD_EVIDENCE_DIR`.
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_shape_of_a_pop_up() {
    const WIDE: f32 = 520.0;
    const TEXT: &str = "The harbour lies open to the west, and a boat that comes in after dark \
        keeps the two lights in one line until the mole is behind it. The pilot's notes say \
        that the sand moves each winter, so the depths on the older chart are not to be \
        trusted within a cable of the bar. At low water the channel is narrow and turns twice.";
    let dir = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR");
    let over_text = |part: Part<'static, ()>| {
        move || -> Element<'static, ()> {
            let text = TextStyle::Interface.text(TEXT);
            let text = widget::container(text).padding(16).width(Length::Fill);
            let pop_up = stages(Vec::<Part<()>>::new(), unconverted(holding(part.clone())));
            let pop_up = widget::container(Element::from(pop_up)).padding([26, 0, 0, 160]);
            cosmic::iced::widget::stack![text, pop_up].into()
        }
    };
    let button = || ActionButton::secondary("Add a note", ()).into_part();
    let at_button = Point::new(210.0, 48.0);
    let picture = || leaf(Harbour(Unmeasured(Corners::Small)));
    let menu = || -> Element<'static, ()> {
        let menu = Menu::new()
            .item(MenuItem::new("Copy the passage", ()))
            .item(MenuItem::new("Add a note", ()))
            .item(MenuItem::new("Show on the chart", ()));
        let text = frame(Kind::Page, Label::new(TEXT)).named("text").menu(menu);
        stages(Vec::<Part<()>>::new(), text).into()
    };
    let comment: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::starting_with(
        "Is the older chart still sold?",
    )));
    let entry = move || -> Element<'static, ()> {
        let entry = TextEntry::new(comment, |_| ()).borderless_at_rest();
        let card = frame(Kind::Card, entry.called("Comment"));
        stages(Vec::<Part<()>>::new(), frame(Kind::Page, card)).into()
    };
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let mut pixels = Vec::new();
        let mut shoot = |view: &dyn Fn() -> Element<'static, ()>, high, does, at| {
            let mut window = Mounted::new(Size::new(WIDE, high)).under(theme.clone());
            window.frame(view, std::time::Instant::now());
            match does {
                Does::Nothing => {}
                Does::Points => drop(window.point(view, at)),
                Does::Presses => drop(window.press(view, at, mouse::Button::Left)),
                Does::OpensItsMenu | Does::GivesItsMenuTheKeyboard => {}
            }
            pixels.extend(window.drawn(view));
        };
        shoot(&over_text(button()), 110.0, Does::Nothing, at_button);
        shoot(&over_text(button()), 110.0, Does::Points, at_button);
        shoot(&over_text(picture()), 130.0, Does::Nothing, at_button);
        let in_entry = Point::new(300.0, 40.0);
        for does in [Does::Nothing, Does::Points, Does::Presses] {
            shoot(&entry, 64.0, does, in_entry);
        }
        let mut window = Mounted::new(Size::new(WIDE, 160.0)).under(theme.clone());
        window.frame(&menu, std::time::Instant::now());
        window.press(&menu, Point::new(160.0, 34.0), mouse::Button::Right);
        pixels.extend(window.drawn(&menu));
        let high = pixels.len() / 4 / WIDE as usize;
        let mut ppm = format!("P6\n{WIDE} {high}\n255\n").into_bytes();
        for pixel in pixels.as_chunks::<4>().0 {
            ppm.extend_from_slice(&pixel[..3]);
        }
        let file = std::path::Path::new(&dir).join(format!("popup-shape-{name}.ppm"));
        std::fs::write(file, ppm).expect("write the picture");
    }
}
