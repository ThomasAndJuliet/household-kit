// SPDX-License-Identifier: GPL-3.0-only

//! A kind's surface, as a view draws it (`surface.rs`, the table in
//! `spacing.rs`): what the table says of each kind, the colours in each
//! theme, and what is on the screen where a card of rows and a page are
//! drawn. The pictures are drawn by the real widgets with the tiny-skia
//! renderer and read pixel by pixel.

use super::part_tests::{block, named};
use super::*;
use crate::surface::{Corners, Filled, Paint, Raised, Surface, filled};
use crate::test_renderer::renderer;
use cosmic::iced::advanced::renderer::{Headless as _, Quad, Style};
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::{Layout, Renderer as _, Widget, layout, mouse};
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Background, Color, Length, Rectangle, Shadow, Size};
use household_tones::{Arrangement, Mode};

/// Every kind. The match has no arm for "the rest", so a new kind does not
/// compile until it is in the list.
fn kinds() -> Vec<Kind> {
    let all = vec![
        Kind::Page,
        Kind::Card,
        Kind::InputCard,
        Kind::InformationCard,
        Kind::Popup,
        Kind::Dialog,
        Kind::LowDialog,
        Kind::Toast,
        Kind::Notice,
        Kind::DenseRow,
        Kind::ListRow,
        Kind::MenuRow,
        Kind::GroupRelated,
        Kind::GroupSeparate,
        Kind::Toolbar,
        Kind::Tab,
        Kind::Header,
        Kind::Panel,
        Kind::SettingsSection,
        Kind::SettingsCard,
        Kind::SettingRow,
        Kind::PanelSettingRow,
        Kind::RowList,
        Kind::Field,
        Kind::Indented,
        Kind::SettingUnder,
        Kind::PanelSettingUnder,
        Kind::Sample,
    ];
    for kind in &all {
        match kind {
            Kind::Page
            | Kind::Card
            | Kind::InputCard
            | Kind::InformationCard
            | Kind::Popup
            | Kind::Dialog
            | Kind::LowDialog
            | Kind::Toast
            | Kind::Notice
            | Kind::DenseRow
            | Kind::ListRow
            | Kind::MenuRow
            | Kind::GroupRelated
            | Kind::GroupSeparate
            | Kind::Toolbar
            | Kind::Tab
            | Kind::Header
            | Kind::Panel
            | Kind::SettingsSection
            | Kind::SettingsCard
            | Kind::SettingRow
            | Kind::PanelSettingRow
            | Kind::RowList
            | Kind::Field
            | Kind::Indented
            | Kind::SettingUnder
            | Kind::PanelSettingUnder
            | Kind::Sample => {}
        }
    }
    all
}

/// A colour as the picture has it: four bytes.
pub(crate) fn bytes(colour: Color) -> [u8; 4] {
    colour.into_rgba8()
}

/// Whether two pixels are the same colour, to a step of rounding in each
/// channel.
pub(crate) fn same(one: [u8; 4], other: [u8; 4]) -> bool {
    one.iter()
        .zip(other)
        .all(|(one, other)| one.abs_diff(other) <= 1)
}

/// A picture: what [`drawn`] drew, with its width.
pub(crate) struct Picture {
    pixels: Vec<u8>,
    width: u32,
}

impl Picture {
    /// The pixel whose top left corner is at `x`, `y`.
    pub(crate) fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * self.width + x) * 4) as usize;
        let mut pixel = [0; 4];
        pixel.copy_from_slice(&self.pixels[start..start + 4]);
        pixel
    }
}

/// The picture of `part` as the one stage of a view in a window of `size`
/// under `theme`, on `ground`, with text and icons in `outside` where
/// nothing in the view says another colour.
pub(crate) fn drawn(
    part: &Part<'static, ()>,
    theme: &cosmic::Theme,
    size: Size<u32>,
    ground: Color,
    outside: (Color, Color),
) -> Picture {
    let mut renderer = renderer();
    let bounds = Size::new(size.width as f32, size.height as f32);
    let view = || -> Element<'static, ()> { stages(Vec::<Part<()>>::new(), part.clone()).into() };
    let mut ui = UserInterface::build(view(), bounds, Cache::default(), &mut renderer);
    ui.draw(
        &mut renderer,
        theme,
        &Style {
            text_color: outside.0,
            icon_color: outside.1,
            scale_factor: 1.0,
        },
        mouse::Cursor::Unavailable,
    );
    Picture {
        pixels: renderer.screenshot(size, 1.0, ground),
        width: size.width,
    }
}

/// A part that shows the colours it was handed: its left half is filled
/// in the colour for text and its right half in the colour for icons. It
/// is 40 by 20.
#[derive(Clone, Value)]
struct Handed;

impl<'a, M: 'a> Leaf<'a, M> for Handed {
    fn view(&self, _: Level) -> Element<'a, M> {
        Element::new(ShowsHanded)
    }
}

struct ShowsHanded;

impl<M> Widget<M, cosmic::Theme, Renderer> for ShowsHanded {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(40.0), Length::Fixed(20.0))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(40.0, 20.0))
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &cosmic::Theme,
        style: &Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let half = Size::new(bounds.width / 2.0, bounds.height);
        for (x, colour) in [
            (bounds.x, style.text_color),
            (bounds.x + half.width, style.icon_color),
        ] {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(cosmic::iced::Point::new(x, bounds.y), half),
                    ..Quad::default()
                },
                Background::Color(colour),
            );
        }
    }
}

/// A card of three rows of unequal height: the first with the part that
/// shows what it was handed, the second two lines high.
fn card() -> Part<'static, ()> {
    column(
        Kind::SettingsCard,
        [
            row(
                Kind::SettingRow,
                [
                    block(60.0, 20.0).named("label").grows(),
                    Handed.named("handed"),
                ],
            )
            .named("first"),
            row(Kind::SettingRow, [block(60.0, 60.0).named("label").grows()]).named("second"),
            frame(Kind::SettingRow, block(60.0, 20.0).grows()).named("third"),
        ],
    )
    .named("card")
}

// Condition 1, the table: six kinds have a surface, each the value the
// design gives it. Condition 2: no kind whose paint answers the pointer,
// the keys or the window's focus has one, and neither has any other.
#[test]
fn six_kinds_have_a_surface_and_the_table_says_which() {
    for kind in kinds() {
        let surface = match kind {
            Kind::Page => Some(Surface {
                fill: household_tones::Surface::Page,
                corners: Corners::Square,
                lines: false,
                raised: None,
            }),
            Kind::SettingsCard => Some(Surface {
                fill: household_tones::Surface::Card,
                corners: Corners::Small,
                lines: true,
                raised: None,
            }),
            Kind::Card => Some(Surface {
                fill: household_tones::Surface::Card,
                corners: Corners::Small,
                lines: false,
                raised: None,
            }),
            Kind::Popup | Kind::Dialog | Kind::LowDialog => Some(Surface {
                fill: household_tones::Surface::Popup,
                corners: Corners::Small,
                lines: false,
                raised: Some(Raised::POPUP),
            }),
            _ => None,
        };
        assert_eq!(kind.surface(), surface, "{kind:?}");
    }
    for stateful in [Kind::InformationCard, Kind::InputCard, Kind::Header] {
        assert_eq!(stateful.surface(), None, "{stateful:?}");
    }
}

// Condition 6: a kind with no inset draws no border. A surface has one only
// where it is raised, and then its inset covers it; and the kind that draws
// lines has no inset and no least height, so every gap it draws a line in
// is a gap of its own parts, from side to side of its box. A kind with an
// inset or a least height is a frame round its parts, and the frame's box
// is the one that paints: it holds one part, has no gap, and would draw
// the fill and no line.
#[test]
fn a_border_is_within_the_inset_and_a_kind_that_draws_lines_has_none() {
    for kind in kinds() {
        let Some(surface) = kind.surface() else {
            continue;
        };
        let border = surface.paint(&cosmic::Theme::light()).border;
        let width = border.map_or(0.0, |(_, width)| width);
        let inset = kind.inset();
        let least = (inset.top.min(inset.bottom)).min(inset.left.min(inset.right));
        assert!(width <= least, "{kind:?}");
        if surface.lines {
            assert_eq!(kind.inset(), cosmic::iced::Padding::ZERO, "{kind:?}");
            assert_eq!(kind.least_height(), None, "{kind:?}");
            // So a container of the kind is its parts' own box, with no
            // frame round it.
            let child: crate::layout::Child<'static, ()> =
                column(kind, [block(50.0, 20.0).into_part()]).into();
            assert_eq!(child.frames(Level::Preferred), [0, 0], "{kind:?}");
            // The gap is the line's width: a pixel.
            assert_eq!(kind.gap(), 1.0, "{kind:?}");
        }
    }
    assert_eq!(Kind::SettingsCard.inset(), cosmic::iced::Padding::ZERO);
}

// Condition 1, the colours: a surface's paint is read from the theme and
// from the household's tones, light and dark, and from nothing else.
#[test]
fn a_surfaces_colours_are_the_themes_and_the_households_tones() {
    let (Some(card), Some(page)) = (Kind::SettingsCard.surface(), Kind::Page.surface()) else {
        panic!("a card and a page have a surface");
    };
    for (theme, mode) in [
        (cosmic::Theme::light(), Mode::Light),
        (cosmic::Theme::dark(), Mode::Dark),
    ] {
        let cosmic = theme.cosmic();
        let tone = |surface| {
            let tone = Arrangement::A.tone(surface, mode);
            Color::from_rgb(tone.r, tone.g, tone.b)
        };
        let on: Color = cosmic.background(false).on.into();
        // The library's `grey/wash/light`
        let grey: Color = cosmic.palette.neutral_5.into();
        let wash = Color { a: 0.16, ..grey };
        assert_eq!(
            card.paint(&theme),
            Paint {
                fill: tone(household_tones::Surface::Card),
                radius: cosmic.radius_s(),
                line: Some(cosmic.background(false).divider.into()),
                border: None,
                shadow: Shadow::default(),
                highlight: wash,
                text: on,
                icon: on,
            },
            "{mode:?}"
        );
        assert_eq!(
            page.paint(&theme),
            Paint {
                fill: tone(household_tones::Surface::Page),
                radius: [0.0; 4],
                line: None,
                border: None,
                shadow: Shadow::default(),
                highlight: wash,
                text: on,
                icon: on,
            },
            "{mode:?}"
        );
        // A card is not the page's tone: the two are told apart.
        assert_ne!(card.paint(&theme).fill, page.paint(&theme).fill);
        // Under a translucent theme a page keeps the theme's own
        // translucent background, and a card is its tone still.
        let mut translucent = theme.clone();
        translucent.transparent = true;
        assert_eq!(
            page.paint(&translucent).fill,
            Color::from(cosmic.background(true).base)
        );
        assert_eq!(
            card.paint(&translucent).fill,
            tone(household_tones::Surface::Card)
        );
    }
}

// The fill of a household surface under a theme, and what stands on it,
// is said by one function (`surface::filled`), and a kind's surface has it
// from there. Light and dark, opaque and translucent.
#[test]
fn a_household_surfaces_fill_is_said_once() {
    let (Some(card), Some(page)) = (Kind::SettingsCard.surface(), Kind::Page.surface()) else {
        panic!("a card and a page have a surface");
    };
    for (theme, mode) in [
        (cosmic::Theme::light(), Mode::Light),
        (cosmic::Theme::dark(), Mode::Dark),
    ] {
        let mut translucent = theme.clone();
        translucent.transparent = true;
        for theme in [theme, translucent] {
            let what = format!("{mode:?}, translucent {}", theme.transparent);
            let tone = |surface| {
                let tone = Arrangement::A.tone(surface, mode);
                Color::from_rgb(tone.r, tone.g, tone.b)
            };
            let ground = theme.cosmic().background(theme.transparent);
            // What the function says: the tone, but for a page under a
            // translucent theme, and what stands on the theme's background.
            let of_a_card = filled(household_tones::Surface::Card, &theme);
            let of_a_page = filled(household_tones::Surface::Page, &theme);
            assert_eq!(
                of_a_card,
                Filled {
                    fill: tone(household_tones::Surface::Card),
                    on: ground.on.into(),
                },
                "{what}"
            );
            assert_eq!(
                of_a_page,
                Filled {
                    fill: if theme.transparent {
                        ground.base.into()
                    } else {
                        tone(household_tones::Surface::Page)
                    },
                    on: ground.on.into(),
                },
                "{what}"
            );
            // A kind's surface has it from there.
            for (surface, said) in [(card, of_a_card), (page, of_a_page)] {
                let paint = surface.paint(&theme);
                assert_eq!(
                    (paint.fill, paint.text, paint.icon),
                    (said.fill, said.on, said.on)
                );
            }
        }
    }
}

// Conditions 1, 4 and 5, drawn. A card of rows is one box in the card's
// tone with small corners. Between each two rows is a line, where the
// plan has the gap, from side to side of the card. A row draws nothing on
// its own box. And what is inside the card is handed the card's colours
// for text and icons, whatever colours the card itself was handed.
#[test]
fn a_card_is_drawn_as_its_surface_says_with_a_line_in_each_gap() {
    let theme = cosmic::Theme::light();
    let Some(surface) = Kind::SettingsCard.surface() else {
        panic!("a card has a surface");
    };
    let paint = surface.paint(&theme);
    let (ground, red, blue) = (
        Color::from_rgb(0.0, 0.5, 0.0),
        Color::from_rgb(1.0, 0.0, 0.0),
        Color::from_rgb(0.0, 0.0, 1.0),
    );
    let size = Size::new(240, 220);
    let picture = drawn(&card(), &theme, size, ground, (red, blue));
    let found = super::part_tests::boxes_in(&card(), 240.0, 220.0);
    let whole = named(&found, "card");
    let rows = ["card/first", "card/second", "card/third"].map(|name| named(&found, name));
    // The plan: the card is the window's width, its rows run to its sides,
    // and a pixel is left between each two.
    assert_eq!((whole.x, whole.y, whole.width), (0.0, 0.0, 240.0));
    for row in rows {
        assert_eq!((row.x, row.width), (0.0, 240.0));
    }
    assert_eq!(rows[1].y, rows[0].y + rows[0].height + 1.0);
    assert_eq!(rows[2].y, rows[1].y + rows[1].height + 1.0);
    assert_eq!(whole.height, rows[2].y + rows[2].height);
    let fill = bytes(paint.fill);
    // Each row is the card's tone, at its sides as in its middle: nothing
    // is drawn on a row's box, and nothing stops at the row's inset.
    for row in rows {
        let middle = (row.y + row.height / 2.0) as u32;
        for x in [0, 3, 23, 120, 216, 239] {
            assert!(
                same(picture.at(x, middle), fill),
                "{x},{middle}: {:?} and not {fill:?}",
                picture.at(x, middle)
            );
        }
    }
    // The line in each gap: one row of pixels, from side to side, of one
    // colour that is not the card's tone, with the card's tone above and
    // below it.
    let line = picture.at(120, (rows[0].y + rows[0].height) as u32);
    assert!(!same(line, fill), "the line is the card's tone, {fill:?}");
    for (above, below) in [(rows[0], rows[1]), (rows[1], rows[2])] {
        let y = (above.y + above.height) as u32;
        assert_eq!(y + 1, below.y as u32);
        for x in 0..240 {
            assert!(
                same(picture.at(x, y), line),
                "{x},{y}: {:?} and not the line's {line:?}",
                picture.at(x, y)
            );
        }
        assert!(same(picture.at(120, y - 1), fill));
        assert!(same(picture.at(120, y + 1), fill));
    }
    // The line is the theme's divider over the card's tone.
    let Some(divider) = paint.line else {
        panic!("a card draws lines");
    };
    let over = |top: f32, under: f32| top * divider.a + under * (1.0 - divider.a);
    let expected = bytes(Color::from_rgb(
        over(divider.r, paint.fill.r),
        over(divider.g, paint.fill.g),
        over(divider.b, paint.fill.b),
    ));
    assert!(
        line.iter()
            .zip(expected)
            .all(|(drawn, expected)| drawn.abs_diff(expected) <= 2),
        "{line:?} and not {expected:?}"
    );
    // The corners are round: the ground shows at each corner of the box,
    // and the card's tone a radius in from it.
    let radius = paint.radius[0] as u32;
    assert!(radius >= 2, "a small radius, {radius}");
    let (right, bottom) = (239, whole.height as u32 - 1);
    for (x, y) in [(0, 0), (right, 0), (0, bottom), (right, bottom)] {
        assert!(
            same(picture.at(x, y), bytes(ground)),
            "{x},{y}: {:?}",
            picture.at(x, y)
        );
    }
    for (x, y) in [(radius, 0), (0, radius), (right - radius, bottom)] {
        assert!(
            same(picture.at(x, y), fill),
            "{x},{y}: {:?}",
            picture.at(x, y)
        );
    }
    // Under the card is the ground.
    assert!(same(picture.at(120, bottom + 2), bytes(ground)));
    // What the card hands on: its own colours for text and icons, and not
    // the red and the blue it was handed.
    let handed = named(&found, "card/first/handed");
    let y = (handed.y + handed.height / 2.0) as u32;
    assert_eq!(
        picture.at(handed.x as u32 + 10, y),
        bytes(paint.text),
        "the colour of text"
    );
    assert_eq!(
        picture.at(handed.x as u32 + 30, y),
        bytes(paint.icon),
        "the colour of icons"
    );
    assert_ne!(bytes(paint.text), bytes(red));
}

// A row of parts in a kind that draws lines has its lines between the
// parts, from the top of the box to its bottom; a wrap has none.
#[test]
fn a_row_draws_its_lines_between_its_parts() {
    let theme = cosmic::Theme::light();
    let Some(surface) = Kind::SettingsCard.surface() else {
        panic!("a card has a surface");
    };
    let fill = bytes(surface.paint(&theme).fill);
    let ground = Color::from_rgb(0.0, 0.5, 0.0);
    let parts = || [block(50.0, 30.0).named("a"), block(40.0, 20.0).named("b")];
    let none = (Color::BLACK, Color::BLACK);
    let beside = row(Kind::SettingsCard, parts()).named("holder");
    let picture = drawn(&beside, &theme, Size::new(200, 60), ground, none);
    // 50, a pixel, 40: the line is the pixel column at 50, the height of
    // the box, which is 30.
    for y in 0..30 {
        assert!(!same(picture.at(50, y), fill), "50,{y}");
    }
    assert!(same(picture.at(49, 15), fill));
    assert!(same(picture.at(51, 15), fill));
    assert!(same(picture.at(50, 31), bytes(ground)));
    let wrapped = wrap(Kind::SettingsCard, parts()).named("holder");
    let picture = drawn(&wrapped, &theme, Size::new(200, 60), ground, none);
    for x in 45..55 {
        assert!(same(picture.at(x, 15), fill), "{x},15");
    }
}

// A page is drawn in the page's tone from side to side of its box, with
// square corners and no line, whatever it holds.
#[test]
fn a_page_is_drawn_in_the_pages_tone() {
    let theme = cosmic::Theme::light();
    let Some(surface) = Kind::Page.surface() else {
        panic!("a page has a surface");
    };
    let fill = bytes(surface.paint(&theme).fill);
    let ground = Color::from_rgb(0.0, 0.5, 0.0);
    let page = column(
        Kind::Page,
        [
            block(50.0, 20.0).named("a").grows(),
            block(50.0, 20.0).named("b"),
        ],
    )
    .named("page");
    let found = super::part_tests::boxes_in(&page, 200.0, 200.0);
    let whole = named(&found, "page");
    assert_eq!((whole.x, whole.y, whole.width), (0.0, 0.0, 200.0));
    let picture = drawn(
        &page,
        &theme,
        Size::new(200, 200),
        ground,
        (Color::BLACK, Color::BLACK),
    );
    let bottom = whole.height as u32 - 1;
    for (x, y) in [
        (0, 0),
        (199, 0),
        (0, bottom),
        (199, bottom),
        (100, bottom / 2),
    ] {
        assert!(
            same(picture.at(x, y), fill),
            "{x},{y}: {:?}",
            picture.at(x, y)
        );
    }
    // In the gap between its parts: no line.
    let gap = (named(&found, "page/a").y + 20.0) as u32;
    assert!(same(picture.at(100, gap + 1), fill));
    assert!(same(picture.at(100, bottom + 2), bytes(ground)));
}

// Condition 3: a frame the view layer makes for a kind's inset has no
// chrome, so it is rendered as a placing widget of the frame's box and no
// widget of the toolkit goes round its content. Every container and
// every frame of every kind that has an inset or a least height is one
// such frame, and a kind with neither makes none for a container. A frame
// with native chrome, which the layout module still makes for chrome that
// must hold its content, is counted apart, so the count can tell the two.
#[test]
fn the_view_layers_frames_have_no_chrome() {
    let frames = |part: Part<'static, ()>| {
        let child: crate::layout::Child<'static, ()> = part.into();
        child.frames(Level::Preferred)
    };
    for kind in kinds() {
        let pair = || [block(50.0, 20.0).named("a"), block(30.0, 10.0).named("b")];
        let inset = kind.inset();
        let framed = usize::from(
            [inset.top, inset.right, inset.bottom, inset.left] != [0.0; 4]
                || kind.least_height().is_some(),
        );
        assert_eq!(frames(row(kind, pair())), [0, framed], "{kind:?}");
        assert_eq!(frames(column(kind, pair())), [0, framed], "{kind:?}");
        assert_eq!(frames(wrap(kind, pair())), [0, framed], "{kind:?}");
        assert_eq!(frames(frame(kind, block(50.0, 20.0))), [0, 1], "{kind:?}");
        assert_eq!(
            frames(frame(
                kind,
                own_root([row(kind, pair())], column(kind, pair()))
            )),
            [0, 1 + 2 * framed],
            "{kind:?}"
        );
    }
    // A frame with native chrome.
    let native = part::unconverted(crate::layout::framed_child(
        block(50.0, 20.0).into_part().into(),
        cosmic::iced::Padding::new(4.0),
        |content| cosmic::widget::container(content).padding(4).into(),
    ));
    assert_eq!(frames(native), [1, 0]);
}

// Condition 3, the boxes: a setting's row in a card is as wide as the
// card, so what the card draws across a row reaches the card's sides, and
// the row's parts stand in from them by the row's inset.
#[test]
fn a_row_of_a_card_reaches_the_cards_sides() {
    let found = super::part_tests::boxes_in(&card(), 240.0, 220.0);
    let whole = named(&found, "card");
    let first = named(&found, "card/first");
    assert_eq!((first.x, first.width), (whole.x, whole.width));
    let inset = Kind::SettingRow.inset();
    assert_eq!(named(&found, "card/first/label").x, inset.left);
    let handed = named(&found, "card/first/handed");
    assert_eq!(handed.x + handed.width, whole.width - inset.right);
}

// A meaning's surface (`surface::of_meaning`) derives fill, contour, text and
// icon colour from one call of `meaning::tones(meaning, ground, theme)`.
#[test]
fn a_meaning_surface_comes_from_the_meanings_tones_on_its_ground() {
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        let ground = crate::surface::filled(household_tones::Surface::Card, &theme).fill;
        for meaning in household_tones::Meaning::ALL {
            let tones = crate::meaning::tones(meaning, ground, &theme);
            let paint = crate::surface::of_meaning(meaning, ground, &theme);
            assert_eq!(paint.fill, tones.fill);
            assert_eq!(paint.border, Some((tones.contour, Raised::POPUP.border)));
            assert_eq!(paint.radius, theme.cosmic().radius_s());
            assert_eq!(paint.text, tones.text);
            assert_eq!(paint.icon, tones.icon);
            assert_eq!(paint.line, None);
            assert_eq!(paint.shadow, Shadow::default());
        }
    }
}
