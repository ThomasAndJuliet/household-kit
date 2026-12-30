// SPDX-License-Identifier: GPL-3.0-only
//! A menu row's second line ([`MenuItem::detail`](crate::menu::MenuItem)).
use super::*;
use crate::menu::MenuItem;
use crate::test_renderer::renderer;

fn icon(name: &'static str) -> widget::icon::Handle {
    widget::icon::from_name(name).handle()
}
fn measure(menu: Menu<()>, renderer: &cosmic::Renderer) -> Size {
    MenuSurface::new(menu, icon, Anchors::default(), "detail".into())
        .panels(Id::new("source"), vec![], |_| (), |_| ())
        .remove(0)
        .stages
        .remove(0)
        .content
        .query_at(Level::Preferred, renderer, ROOM)
        .expect("a menu has a plan in a large room")
        .size
}
/// A room larger than any menu of these tests: a menu is measured as it is
/// planned in a room, at the width it is given there. (Asked with no room,
/// a row's filling label is offered no width at all, and a text that breaks
/// inside a word then reports a line for each glyph.)
const ROOM: Size = Size::new(4000.0, 4000.0);
const PATH: &str = "/var/home/someone/Documents/A long project folder name/with a subfolder";

#[test]
fn a_detail_line_is_measured_into_the_menus_height_and_width() {
    let renderer = renderer();
    let plain = measure(
        Menu::new().item(MenuItem::new("Open in Files", ())),
        &renderer,
    );
    let with = measure(
        Menu::new().item(MenuItem::new("Open in Files", ()).detail(PATH)),
        &renderer,
    );
    assert!(
        with.height >= plain.height + crate::menu::DETAIL.line(),
        "a caption line is added: {} vs {}",
        with.height,
        plain.height
    );
    assert!(
        with.width > plain.width,
        "the path's width counts: {} vs {}",
        with.width,
        plain.width
    );
    let menu = Menu::new().item(MenuItem::new("Open", ()).detail(PATH));
    assert!(
        f32::from(menu.width()) >= crate::menu::DETAIL.width_of(PATH),
        "the menu's own width probe covers the detail"
    );
    assert_eq!(
        Menu::new().item(MenuItem::new("Open", ())).width(),
        crate::menu::MENU_MIN_WIDTH
    );
}

#[test]
fn a_detail_line_is_shown_whole_and_the_state_covers_the_row() {
    use cosmic::iced::advanced::widget::{Operation, operation};
    #[derive(Default)]
    struct Texts(Vec<(String, Rectangle)>);
    impl Operation for Texts {
        fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
            self.0.push((text.to_owned(), bounds));
        }
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn focusable(&mut self, _: Option<&Id>, _: Rectangle, _: &mut dyn operation::Focusable) {}
    }
    let mut renderer = renderer();
    let anchors = Anchors::default();
    let mut item = MenuItem::new("Open in Files", ()).detail(PATH);
    item.disabled_reason = Some("No folder".into());
    for item in [MenuItem::new("Open in Files", ()).detail(PATH), item] {
        let trigger = anchors.trigger("source", widget::space().width(40).height(20));
        let base = widget::column(vec![widget::space().height(Length::Fill).into(), trigger])
            .height(Length::Fill);
        let panels = MenuSurface::new(
            Menu::new().item(item),
            icon,
            anchors.clone(),
            "detail".into(),
        )
        .root_candidates(vec![AnchorCandidate::new(
            Side::Above,
            Alignment::StartBounded,
        )])
        .panels(Id::new("source"), vec![], |_| (), |m| m);
        let host = crate::popup::host(base)
            .anchors(anchors.clone())
            .chain(panels);
        let mut ui = cosmic::iced::runtime::UserInterface::build(
            host,
            Size::new(900.0, 600.0),
            Default::default(),
            &mut renderer,
        );
        let mut texts = Texts::default();
        ui.operate(&renderer, &mut texts);
        let label = texts
            .0
            .iter()
            .find(|(t, _)| t == "Open in Files")
            .unwrap()
            .1;
        let detail = texts.0.iter().find(|(t, _)| t == PATH).unwrap().1;
        assert!(detail.y >= label.y + label.height - 1.0, "under the label");
        assert!(
            detail.width + 0.5 >= crate::menu::DETAIL.width_of(PATH)
                || detail.height > crate::menu::DETAIL.line() + 0.5,
            "the detail is laid out whole or wraps onto more lines, never clipped: {detail:?}"
        );
    }
}

/// The padding system's pins: a menu row of one line is
/// a control high (the Interface line and 12: 32, 34, 36), in 4 px of card
/// padding above and below the rows and the popup's 16 px of shadow room; a
/// row with a second line is 6, the Interface line, the Caption line and 6
#[test]
fn pin_menu_geometry() {
    use crate::text_style::TextStyle;
    use crate::view::InterfaceSize;
    let renderer = renderer();
    for (size, row, line, caption) in [
        (InterfaceSize::Fourteen, 32.0, 20.0, 18.0),
        (InterfaceSize::Sixteen, 34.0, 22.0, 20.0),
        (InterfaceSize::Eighteen, 36.0, 24.0, 22.0),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        assert_eq!(TextStyle::Interface.line(), line);
        assert_eq!(TextStyle::Caption.line(), caption);
        let one = measure(Menu::new().item(MenuItem::new("Open", ())), &renderer);
        let two = measure(
            Menu::new()
                .item(MenuItem::new("Open", ()))
                .item(MenuItem::new("Save", ())),
            &renderer,
        );
        let near = |a: f32, b: f32, what: &str| {
            assert!((a - b).abs() < 0.01, "{what} at {size:?}: {a} vs {b}")
        };
        near(one.height, 16.0 + 8.0 + row, "one row");
        near(two.height - one.height, row, "no gap between rows");
        let with = measure(
            Menu::new().item(MenuItem::new("Open", ()).detail("path")),
            &renderer,
        );
        near(
            with.height,
            16.0 + 8.0 + 6.0 + line + caption + 6.0,
            "a row with a second line",
        );
    }
}

/// The words of each kind of row are drawn in the style of the design's
/// table: a label, a destructive row's label and a shortcut in Interface; a
/// chosen row's label, an open branch's title and "Show more" in Interface
/// emphasised; a second line in Caption. What is looked at is the width the
/// real rows are laid out at, at every interface size: a menu whose widest
/// thing is one long text of a kind is that text's width in its style and
/// the room about it, and the room about it does not depend on the size or
/// on the kind of the words.
#[test]
fn each_kind_of_row_is_drawn_in_its_style_at_every_interface_size() {
    use crate::menu::MenuMark;
    use crate::text_style::TextStyle;
    use crate::view::InterfaceSize;
    use cosmic::iced::keyboard::Key;
    use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
    const LONG: &str = "The widest thing in its menu, whatever kind of row it is put in";
    let renderer = renderer();
    // The preferred width of the real rows; `open`, the keys of the
    // branches open inline. The surface has disclosures, without which it
    // would show no "Show more" row
    let wide = |menu: Menu<()>, open: Vec<usize>| {
        MenuSurface::new(menu, icon, Anchors::default(), "kinds".into())
            .disclosures(Default::default(), |_, _| ())
            .choice_rows()
            .panels(Id::new("source"), open, |_| (), |_| ())
            .remove(0)
            .stages
            .remove(0)
            .content
            .query(Level::Preferred, &renderer)
            .preferred
            .width
    };
    let item = |label: &str| MenuItem::new(label, ());
    let branch = || Menu::new().folder(LONG, Menu::new().item(item("Inside")));
    let branch_key = crate::menu_surface::row_key(LONG, true, 0);
    let mut rooms = Vec::new();
    let mut shortcut_rooms = Vec::new();
    for size in [
        InterfaceSize::Fourteen,
        InterfaceSize::Sixteen,
        InterfaceSize::Eighteen,
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let plain = wide(Menu::new().item(item(LONG)), vec![]);
        for (kind, style, width) in [
            ("a label", TextStyle::Interface, plain),
            (
                "a destructive row",
                TextStyle::Interface,
                wide(
                    Menu::new().item(MenuItem {
                        destructive: true,
                        ..item(LONG)
                    }),
                    vec![],
                ),
            ),
            (
                "a chosen row",
                TextStyle::InterfaceEmphasised,
                wide(
                    Menu::new().item(MenuItem {
                        mark: Some(MenuMark::Radio(true)),
                        ..item(LONG)
                    }),
                    vec![],
                ),
            ),
            (
                "Show more",
                TextStyle::InterfaceEmphasised,
                // A card with a row that reveals the rest counts the
                // scrollbar's column in its width
                wide(
                    Menu::new().more(LONG, Menu::new().item(item("Hidden"))),
                    vec![],
                ) - crate::scroll::SCROLLBAR_WIDTH,
            ),
            (
                "a second line",
                TextStyle::Caption,
                wide(Menu::new().item(item("Open").detail(LONG)), vec![]),
            ),
        ] {
            rooms.push((kind, size, width - style.width_of(LONG)));
        }
        // A branch has its arrow after its title, so its room is its own:
        // closed, the title is a label; open, it is emphasised
        let closed = wide(branch(), vec![]);
        let open = wide(branch(), vec![branch_key]);
        assert!(
            ((open - closed)
                - (TextStyle::InterfaceEmphasised.width_of(LONG)
                    - TextStyle::Interface.width_of(LONG)))
            .abs()
                < 1.0,
            "an open branch's title is emphasised at {size:?}: {closed} closed, {open} open"
        );
        let with_shortcut = wide(
            Menu::new().item(MenuItem {
                shortcut: Some(KeyBind {
                    modifiers: vec![Modifier::Ctrl, Modifier::Shift],
                    key: Key::Character("c".into()),
                }),
                ..item(LONG)
            }),
            vec![],
        );
        shortcut_rooms.push((
            size,
            with_shortcut - plain - TextStyle::Interface.width_of("Ctrl + Shift + C"),
        ));
    }
    let (_, _, first) = rooms[0];
    for (kind, size, room) in &rooms {
        assert!(
            (room - first).abs() < 1.0,
            "{kind} at {size:?} is in its style: the room about it is {room}, not {first}"
        );
    }
    let (_, first) = shortcut_rooms[0];
    for (size, room) in &shortcut_rooms {
        assert!(
            (room - first).abs() < 1.0,
            "a shortcut at {size:?} is in the Interface style: {room}, not {first}"
        );
    }
}

/// A text that wraps breaks inside a word that does not fit a line alone,
/// which a text of a style does by itself: a row whose label is one word
/// wider than the menu's room is laid out in that room, on more lines, and
/// its words are no wider than the row.
#[test]
fn a_row_whose_one_word_is_wider_than_the_row_is_no_wider_than_the_row() {
    use cosmic::iced::advanced::widget::Operation;
    #[derive(Default)]
    struct Texts(Vec<(String, Rectangle)>);
    impl Operation for Texts {
        fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
            self.0.push((text.to_owned(), bounds));
        }
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
    }
    // One word with no place a line may be broken at: no space, no hyphen
    const WORD: &str = "Pneumonoultramicroscopicsilicovolcanoconiosisandthensomemoreofitstill";
    const ROOM: f32 = 260.0;
    assert!(crate::menu::LABEL.width_of(WORD) > ROOM);
    let mut renderer = renderer();
    let anchors = Anchors::default();
    let trigger = anchors.trigger("source", widget::space().width(40).height(20));
    let panels = MenuSurface::new(
        Menu::new().item(MenuItem::new(WORD, ())),
        icon,
        anchors.clone(),
        "word".into(),
    )
    .root_candidates(vec![AnchorCandidate::new(
        Side::Below,
        Alignment::StartBounded,
    )])
    .panels(Id::new("source"), vec![], |_| (), |m| m);
    let host = crate::popup::host(widget::column(vec![trigger]).height(Length::Fill))
        .anchors(anchors.clone())
        .chain(panels);
    let mut ui = cosmic::iced::runtime::UserInterface::build(
        host,
        Size::new(ROOM, 600.0),
        Default::default(),
        &mut renderer,
    );
    let mut texts = Texts::default();
    ui.operate(&renderer, &mut texts);
    let (_, label) = texts
        .0
        .iter()
        .find(|(words, _)| words == WORD)
        .expect("the row's label is drawn");
    assert!(
        label.x >= 0.0 && label.x + label.width <= ROOM,
        "the word is inside the room: {label:?}"
    );
    assert!(
        label.height >= 2.0 * crate::menu::LABEL.line(),
        "on more lines than one: {label:?}"
    );
}

/// An ordinary menu too long for its window scrolls, and its scrollbar has
/// a column of its own beside the rows, which the card counts in its
/// width: the widest row is whole on one line there too, at every
/// interface size. One row has an icon, so every row has the icon's
/// column, and the widest has none.
///
/// The fault this was written for, a cap on the card at the menu's own
/// estimate of its width, does not show at the kit's scale: the slack in
/// that estimate is 16, more than the scrollbar's column with the card's
/// border, so this test would pass with the cap put back. It showed where
/// the slack was 8. What the test holds is what it asserts: the menu
/// scrolls, and its widest row is on one line and whole.
#[test]
fn the_widest_row_fits_a_menu_that_scrolls() {
    use cosmic::iced::advanced::widget::Operation;
    #[derive(Default)]
    struct Texts(Vec<(String, Rectangle)>);
    impl Operation for Texts {
        fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
            self.0.push((text.to_owned(), bounds));
        }
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
    }
    const WIDEST: &str = "The widest row of them all, which has no icon and no shortcut";
    const WINDOW: Size = Size::new(1200.0, 300.0);
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let mut menu = Menu::new()
            .item(MenuItem {
                icon: Some(icon("view-list-symbolic")),
                ..MenuItem::new("With an icon", ())
            })
            .item(MenuItem::new(WIDEST, ()));
        for row in 0..18 {
            menu = menu.item(MenuItem::new(format!("Row {row}"), ()));
        }
        let mut renderer = renderer();
        let anchors = Anchors::default();
        let trigger = anchors.trigger("source", widget::space().width(40).height(20));
        let panels = MenuSurface::new(menu, icon, anchors.clone(), "scrolls".into())
            .root_candidates(vec![AnchorCandidate::new(
                Side::Below,
                Alignment::StartBounded,
            )])
            .panels(Id::new("source"), vec![], |_| (), |m| m);
        let host = crate::popup::host(widget::column(vec![trigger]).height(Length::Fill))
            .anchors(anchors.clone())
            .chain(panels);
        let mut ui = cosmic::iced::runtime::UserInterface::build(
            host,
            WINDOW,
            Default::default(),
            &mut renderer,
        );
        let mut texts = Texts::default();
        ui.operate(&renderer, &mut texts);
        let find = |words: &str| {
            texts
                .0
                .iter()
                .find(|(drawn, _)| drawn == words)
                .map(|(_, bounds)| *bounds)
                .unwrap_or_else(|| panic!("{words} is drawn at {size:?}"))
        };
        assert!(
            find("Row 17").y > WINDOW.height,
            "the menu scrolls at {size:?}"
        );
        let widest = find(WIDEST);
        assert_eq!(
            widest.height,
            crate::menu::LABEL.line(),
            "the widest row is on one line at {size:?}: {widest:?}"
        );
        assert!(
            widest.width + 0.5 >= crate::menu::LABEL.width_of(WIDEST),
            "and whole at {size:?}: {widest:?}"
        );
    }
}

/// A card's width is whole pixels, whatever the font: what the rows are
/// measured to need is rounded up, in the card that fits and in the card
/// that scrolls, for a menu given no width and for a dropdown's list. So
/// taking the card's insets off again offers no row a fraction less than
/// its text.
#[test]
fn a_cards_width_is_whole_pixels() {
    const LABEL: &str = "A label whose width is not a whole number";
    let renderer = renderer();
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        assert_ne!(crate::menu::LABEL.width_of(LABEL).fract(), 0.0);
        // The menu's source, wider than its rows and not a whole number
        let anchors = Anchors::default();
        let source = Rectangle::with_size(Size::new(640.5, 32.0));
        anchors.record(Id::new("source"), source, source, true);
        let surface = || {
            MenuSurface::new(
                Menu::new().item(MenuItem::new(LABEL, ())),
                icon,
                anchors.clone(),
                "whole".into(),
            )
        };
        for (kind, surface) in [
            ("a menu", surface()),
            ("a dropdown's list", surface().dropdown_rows()),
        ] {
            let mut stages = surface
                .panels(Id::new("source"), vec![], |_| (), |_| ())
                .remove(0)
                .stages;
            let scrolls = stages.remove(1).content.query(Level::Mild, &renderer);
            let fits = stages.remove(0).content.query(Level::Preferred, &renderer);
            for (form, width) in [
                ("fits", fits.preferred.width),
                ("scrolls", scrolls.preferred.width),
            ] {
                assert_eq!(
                    width.fract(),
                    0.0,
                    "{kind} that {form} at {size:?}: {width}"
                );
            }
        }
    }
}

/// The reason a greyed row gives is a plain tip's words, in the Interface
/// style: its box is one line of that style high at every interface size
#[test]
fn a_greyed_rows_reason_is_in_the_interface_style() {
    use crate::text_style::TextStyle;
    use crate::view::InterfaceSize;
    let renderer = renderer();
    for size in InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let reason = reason_box::<()>("No folder".into())
            .expect("a plain text box")
            .query_at(Level::Preferred, &renderer, ROOM)
            .expect("a reason has a plan in a large room")
            .size;
        assert_eq!(reason.height, TextStyle::Interface.line(), "{size:?}");
        assert_eq!(
            reason.width,
            TextStyle::Interface.width_of("No folder"),
            "{size:?}"
        );
    }
}

/// A filled square as a symbolic icon: it is drawn whole in the colour its
/// place gives an icon, whatever icons the machine has
fn square(_: &'static str) -> widget::icon::Handle {
    const SQUARE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16"/></svg>"#;
    let mut handle = widget::icon::from_svg_bytes(SQUARE);
    handle.symbolic = true;
    handle
}

/// How many of `pixels` (four bytes each) are within 24 of `colour` in
/// every channel
fn pixels_near(pixels: &[u8], colour: cosmic::iced::Color) -> usize {
    let [r, g, b, _] = colour.into_rgba8();
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0].abs_diff(r) <= 24 && p[1].abs_diff(g) <= 24 && p[2].abs_diff(b) <= 24)
        .count()
}

/// A choice (a radio row, not the chosen one) with an icon and a label,
/// destructive, which can be chosen or not
fn stop(enabled: bool) -> MenuItem<u8> {
    MenuItem {
        mark: Some(crate::menu::MenuMark::Radio(false)),
        icon: Some(square("")),
        destructive: true,
        disabled_reason: (!enabled).then(|| "Nothing to stop".to_string()),
        ..MenuItem::new("Stop", 1u8)
    }
}

/// A row's icon and mark are drawn whole in its label's colour (the
/// library's Menu row), in the menu a window draws: a destructive row's are
/// the destructive text colour, with a mark as without one, and nothing of
/// it is in the colour of plain words; a greyed row's are greyed with its
/// label, and nothing of it is the destructive colour or the plain one.
#[test]
fn a_rows_icon_and_mark_are_drawn_in_its_labels_colour() {
    let theme = cosmic::Theme::light();
    let plain: cosmic::iced::Color = theme.cosmic().on_bg_color().into();
    let destructive: cosmic::iced::Color = theme.cosmic().destructive_text_color().into();
    let drawn = |enabled: bool| {
        let anchors = Anchors::default();
        crate::evidence_tests::drawn_built(
            &mut || {
                crate::evidence_tests::opened(
                    &anchors,
                    MenuSurface::new(
                        Menu::new().item(stop(enabled)),
                        square,
                        anchors.clone(),
                        "colour".into(),
                    ),
                )
                .into()
            },
            Size::new(300, 80),
            None,
            false,
            &[],
        )
    };
    let can = drawn(true);
    // Two squares of 16 by 16 and the label
    assert!(
        pixels_near(&can, destructive) > 2 * 14 * 14,
        "the mark and the icon are destructive: {}",
        pixels_near(&can, destructive)
    );
    assert_eq!(pixels_near(&can, plain), 0, "nothing in the plain colour");
    let cannot = drawn(false);
    assert_eq!(pixels_near(&cannot, destructive), 0, "a greyed row is grey");
    assert_eq!(pixels_near(&cannot, plain), 0, "and all of it is greyed");
}

/// The same in the menu the toolkit's pop-up draws (a text box's own)
#[test]
fn a_rows_icon_and_mark_are_drawn_in_its_labels_colour_in_a_text_boxs_menu() {
    let theme = cosmic::Theme::light();
    let plain: cosmic::iced::Color = theme.cosmic().on_bg_color().into();
    let destructive: cosmic::iced::Color = theme.cosmic().destructive_text_color().into();
    let drawn = |enabled: bool| {
        let window = crate::window::WindowUi::<u8>::new(crate::window::fixture::icon);
        crate::evidence_tests::drawn_built(
            &mut || {
                window
                    .mount(
                        crate::menu::item_element(stop(enabled), true, square),
                        Vec::new(),
                        |message| message,
                    )
                    .into()
            },
            Size::new(300, 40),
            None,
            false,
            &[],
        )
    };
    let can = drawn(true);
    assert!(
        pixels_near(&can, destructive) > 2 * 14 * 14,
        "the mark and the icon are destructive: {}",
        pixels_near(&can, destructive)
    );
    assert_eq!(pixels_near(&can, plain), 0, "nothing in the plain colour");
    let cannot = drawn(false);
    assert_eq!(pixels_near(&cannot, destructive), 0, "a greyed row is grey");
    assert_eq!(pixels_near(&cannot, plain), 0, "and all of it is greyed");
}

/// The label's colour is for a symbolic icon, which is a shape with no
/// colour of its own. An icon with colours of its own (an application's)
/// keeps them in a destructive row, in both menus: a green square stays
/// green beside the destructive label.
#[test]
fn a_destructive_row_leaves_a_full_colour_icon_its_colours() {
    const GREEN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#00c000"/></svg>"##;
    let green = cosmic::iced::Color::from_rgb8(0, 0xc0, 0);
    let remove = || MenuItem {
        icon: Some(widget::icon::from_svg_bytes(GREEN)),
        destructive: true,
        ..MenuItem::new("Remove", 1u8)
    };
    let in_a_windows_menu = {
        let anchors = Anchors::default();
        crate::evidence_tests::drawn_built(
            &mut || {
                crate::evidence_tests::opened(
                    &anchors,
                    MenuSurface::new(
                        Menu::new().item(remove()),
                        square,
                        anchors.clone(),
                        "full-colour".into(),
                    ),
                )
                .into()
            },
            Size::new(300, 80),
            None,
            false,
            &[],
        )
    };
    let in_a_text_boxs_menu = {
        let window = crate::window::WindowUi::<u8>::new(crate::window::fixture::icon);
        crate::evidence_tests::drawn_built(
            &mut || {
                window
                    .mount(
                        crate::menu::item_element(remove(), false, square),
                        Vec::new(),
                        |message| message,
                    )
                    .into()
            },
            Size::new(300, 40),
            None,
            false,
            &[],
        )
    };
    for (menu, pixels) in [
        ("a window's menu", in_a_windows_menu),
        ("a text box's menu", in_a_text_boxs_menu),
    ] {
        assert!(
            pixels_near(&pixels, green) >= 14 * 14,
            "the icon keeps its green in {menu}: {} pixels",
            pixels_near(&pixels, green)
        );
    }
}

/// A row's shortcut is muted: the household's dark grey, in the menu a
/// window draws and in a text box's own. The same row with and without a
/// shortcut: nothing more is drawn in the colour of the label, and more is
/// drawn in the grey.
#[test]
fn a_rows_shortcut_is_drawn_muted_in_both_menus() {
    use cosmic::iced::keyboard::Key;
    use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
    let theme = cosmic::Theme::light();
    let plain: cosmic::iced::Color = theme.cosmic().on_bg_color().into();
    let muted = crate::look::dark_grey(&theme);
    let row = |shortcut: bool| MenuItem {
        shortcut: shortcut.then(|| KeyBind {
            modifiers: vec![Modifier::Ctrl, Modifier::Shift],
            key: Key::Character("m".into()),
        }),
        ..MenuItem::new("Go", 1u8)
    };
    let in_a_window = |shortcut: bool| {
        let anchors = Anchors::default();
        crate::evidence_tests::drawn_built(
            &mut || {
                crate::evidence_tests::opened(
                    &anchors,
                    MenuSurface::new(
                        Menu::new().item(row(shortcut)),
                        square,
                        anchors.clone(),
                        "shortcut".into(),
                    ),
                )
                .into()
            },
            Size::new(300, 80),
            None,
            false,
            &[],
        )
    };
    let in_a_text_box = |shortcut: bool| {
        let window = crate::window::WindowUi::<u8>::new(crate::window::fixture::icon);
        crate::evidence_tests::drawn_built(
            &mut || {
                window
                    .mount(
                        crate::menu::item_element(row(shortcut), false, square),
                        Vec::new(),
                        |message| message,
                    )
                    .into()
            },
            Size::new(300, 40),
            None,
            false,
            &[],
        )
    };
    for (menu, with, without) in [
        ("a window's menu", in_a_window(true), in_a_window(false)),
        (
            "a text box's menu",
            in_a_text_box(true),
            in_a_text_box(false),
        ),
    ] {
        assert_eq!(
            pixels_near(&with, plain),
            pixels_near(&without, plain),
            "{menu}: nothing of the shortcut is in the label's colour"
        );
        assert!(
            pixels_near(&with, muted) > pixels_near(&without, muted) + 40,
            "{menu}: the shortcut is in the dark grey: {} with it, {} without",
            pixels_near(&with, muted),
            pixels_near(&without, muted)
        );
    }
}

/// A row that is chosen and cannot be chosen is drawn chosen, in the menu
/// a window draws and in a text box's own: its label is emphasised. A
/// window's menu is as wide with it as with the same row that can be
/// chosen, and wider than with the row not chosen; a text box's row, which
/// fills its menu, marks as many more pixels with its label as the
/// emphasised style does than the plain one.
#[test]
fn a_chosen_row_that_cannot_be_chosen_is_drawn_chosen_in_both_menus() {
    use crate::menu::MenuMark;
    const LONG: &str = "The widest thing in its menu, whatever kind of row it is put in";
    let renderer = renderer();
    let row = |label: &str, chosen: bool, enabled: bool| MenuItem {
        mark: Some(MenuMark::Radio(chosen)),
        disabled_reason: (!enabled).then(|| "Not now".to_string()),
        ..MenuItem::new(label, 1u8)
    };
    let wide = |chosen: bool, enabled: bool| {
        MenuSurface::new(
            Menu::new().item(row(LONG, chosen, enabled)),
            icon,
            Anchors::default(),
            "chosen".into(),
        )
        .choice_rows()
        .panels(Id::new("source"), vec![], |_| 0u8, |_| 0u8)
        .remove(0)
        .stages
        .remove(0)
        .content
        .query(Level::Preferred, &renderer)
        .preferred
        .width
    };
    let wider = crate::menu::CHOSEN.width_of(LONG) - crate::menu::LABEL.width_of(LONG);
    assert!(wider >= 1.0, "the two styles differ in width: {wider}");
    assert_eq!(wide(true, false), wide(true, true));
    assert!(
        (wide(true, false) - wide(false, false) - wider).abs() < 1.0,
        "a window's menu: {} chosen, {} not",
        wide(true, false),
        wide(false, false)
    );

    // How many pixels the label marks on its row, right of the mark's
    // column: those that are not the colour most of the row has
    const PICTURE: Size<u32> = Size::new(300, 40);
    let marked = |chosen: bool| {
        let window = crate::window::WindowUi::<u8>::new(crate::window::fixture::icon);
        let pixels = crate::evidence_tests::drawn_built(
            &mut || {
                window
                    .mount(
                        crate::menu::item_element(
                            row("Wrap long lines", chosen, false),
                            true,
                            square,
                        ),
                        Vec::new(),
                        |message| message,
                    )
                    .into()
            },
            PICTURE,
            None,
            false,
            &[],
        );
        let label: Vec<[u8; 3]> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(at, _)| at % PICTURE.width as usize >= 48)
            .map(|(_, p)| [p[0], p[1], p[2]])
            .collect();
        let mut counts = std::collections::HashMap::<[u8; 3], usize>::new();
        for pixel in &label {
            *counts.entry(*pixel).or_default() += 1;
        }
        let ground = counts
            .into_iter()
            .max_by_key(|&(_, count)| count)
            .map_or([0; 3], |(colour, _)| colour);
        label
            .iter()
            .filter(|pixel| (0..3).any(|i| pixel[i].abs_diff(ground[i]) > 48))
            .count()
    };
    let (chosen, not) = (marked(true), marked(false));
    assert!(
        chosen * 10 > not * 11,
        "a text box's menu: the label marks {chosen} pixels chosen, {not} not"
    );
}

/// In the menu a window draws, a row's icon is letter-sized beside its
/// label and its column as wide: a menu with an icon is wider than the same
/// menu without one by the icon and a gap, 16, 18 and 20 and the gap at
/// the three interface sizes; and a mark's column is the same again
#[test]
fn a_rows_icon_column_is_letter_sized_at_every_interface_size() {
    let renderer = renderer();
    let gap = crate::spacing::SPACE_XXS;
    for (size, letter) in [
        (crate::view::InterfaceSize::Fourteen, 16.0),
        (crate::view::InterfaceSize::Sixteen, 18.0),
        (crate::view::InterfaceSize::Eighteen, 20.0),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let item = || MenuItem::new("A label that is wider than the least a menu is", ());
        let plain = measure(Menu::new().item(item()), &renderer).width;
        let with_icon = measure(
            Menu::new().item(MenuItem {
                icon: Some(square("")),
                ..item()
            }),
            &renderer,
        )
        .width;
        assert_eq!(with_icon - plain, letter + gap, "an icon at {size:?}");
        let with_mark = measure(
            Menu::new().item(MenuItem {
                mark: Some(crate::menu::MenuMark::Check(true)),
                ..item()
            }),
            &renderer,
        )
        .width;
        assert_eq!(with_mark - plain, letter + gap, "a mark at {size:?}");
    }
}
