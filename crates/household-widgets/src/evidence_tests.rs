// SPDX-License-Identifier: GPL-3.0-only

//! Pictures of the shared controls for a person to look at: the buttons'
//! looks, the switch, the segmented control (chosen and focused), a menu
//! with a detail line and a More row, and the split button. Each is drawn by
//! the real widget with the tiny-skia renderer in Open Sans on the light
//! theme, and written as a PPM file to the directory named by
//! `HOUSEHOLD_EVIDENCE_DIR` (run with `--ignored`). It asserts nothing.

use crate::button::{Button, ButtonLook};
use crate::layout::{Alignment, AnchorCandidate, Side};
use crate::menu::{Menu, MenuItem, MenuMark};
use crate::menu_surface::MenuSurface;
use crate::popup::Anchors;
use crate::split_button::SplitButton;
use crate::test_renderer::renderer;
use crate::window::{UiEvent, WindowUi};
use cosmic::iced::advanced::renderer::{Headless as _, Style};
use cosmic::iced::advanced::widget::{Id, operation};
use cosmic::iced::keyboard::Key;
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Color, Event, Length, Point, Size, mouse};
use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
use cosmic::{Element, widget};
use std::collections::BTreeSet;
use std::path::Path;

/// Draws `element` in a window of `size` on the light theme, after `events`,
/// with the pointer at `cursor` and, if `focus`, the keyboard's focus given
/// to the first focus target, and writes it as `name`.ppm in `dir`
fn shoot(
    dir: &Path,
    name: &str,
    element: impl Fn() -> Element<'static, u8>,
    size: Size<u32>,
    cursor: Option<Point>,
    focus: bool,
    events: &[Event],
) {
    let window = WindowUi::<u8>::new(crate::window::fixture::icon);
    let mut build =
        || -> Element<'_, UiEvent<u8, u8>> { window.mount(element(), Vec::new()).into() };
    shoot_built(dir, name, &mut build, size, cursor, focus, events);
}

/// [`shoot`] for an element the test builds itself each frame (a popup
/// host, whose panels are placed over a few frames). The view layer's
/// example draws its pictures with it too (`view_example_tests.rs`)
pub(crate) fn shoot_built<'a, M: 'a>(
    dir: &Path,
    name: &str,
    build: &mut dyn FnMut() -> Element<'a, M>,
    size: Size<u32>,
    cursor: Option<Point>,
    focus: bool,
    events: &[Event],
) {
    let pixels = drawn_built(build, size, cursor, focus, events);
    let mut ppm = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for pixel in pixels.as_chunks::<4>().0 {
        ppm.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(dir.join(format!("{name}.ppm")), ppm).expect("write the picture");
}

/// What [`shoot_built`] draws, as the pixels of the picture, four bytes a
/// pixel (red, green, blue, alpha), row by row: for a test that reads what
/// was drawn
pub(crate) fn drawn_built<'a, M: 'a>(
    build: &mut dyn FnMut() -> Element<'a, M>,
    size: Size<u32>,
    cursor: Option<Point>,
    focus: bool,
    events: &[Event],
) -> Vec<u8> {
    let mut renderer = renderer();
    let theme = cosmic::Theme::light();
    let bounds = Size::new(size.width as f32, size.height as f32);
    let mut cache = Cache::default();
    for _ in 0..3 {
        let mut ui = UserInterface::build(build(), bounds, cache, &mut renderer);
        let _ = ui.update(
            &[Event::Window(cosmic::iced::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Vec::new(),
        );
        cache = ui.into_cache();
    }
    let mut ui = UserInterface::build(build(), bounds, cache, &mut renderer);
    if focus {
        let mut probe = crate::popup::FocusProbe::default();
        ui.operate(&renderer, &mut probe);
        let id = probe.ids.first().expect("a focus target").clone();
        ui.operate(&renderer, &mut operation::focusable::focus::<()>(id));
        // A second pass, in which a native control settles which of its
        // parts the focus is on
        ui.operate(&renderer, &mut crate::popup::FocusProbe::default());
    }
    let cursor = cursor.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
    let mut moved = Vec::new();
    if let mouse::Cursor::Available(position) = cursor {
        moved.push(Event::Mouse(mouse::Event::CursorMoved { position }));
    }
    moved.extend_from_slice(events);
    // A frame's update lays out the overlays (a host's panels) as well
    moved.push(Event::Window(cosmic::iced::window::Event::RedrawRequested(
        std::time::Instant::now(),
    )));
    {
        let _ = ui.update(
            &moved,
            cursor,
            &mut renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Vec::new(),
        );
    }
    let colour = theme.cosmic().on_bg_color().into();
    ui.draw(
        &mut renderer,
        &theme,
        &Style {
            icon_color: colour,
            text_color: colour,
            scale_factor: 1.0,
        },
        cursor,
    );
    let ground: Color = theme.cosmic().bg_color().into();
    renderer.screenshot(size, 1.0, ground)
}

/// The cell every component is drawn in, its content at the top left
fn cell(content: Element<'static, u8>) -> Element<'static, u8> {
    widget::container(content)
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn row(children: Vec<Element<'static, u8>>) -> Element<'static, u8> {
    cell(
        widget::row::with_children(children)
            .spacing(12)
            .align_y(cosmic::iced::Alignment::Center)
            .into(),
    )
}

fn icon(name: &'static str) -> widget::icon::Handle {
    widget::icon::from_name(name).handle()
}

fn segmented() -> Element<'static, u8> {
    use crate::segmented_control::{Choice, view};
    let choices = ["Paper", "Text", "Terminal"]
        .into_iter()
        .enumerate()
        .map(|(n, label)| Choice {
            label: label.into(),
            icon: None,
            message: Some(n as u8),
            tip: None,
        })
        .collect();
    cell(view(choices, Some(0), None, false))
}

fn menu(anchors: &Anchors) -> crate::popup::Host<'static, u8> {
    let menu = Menu::new()
        .item(MenuItem::new("Open in Files", 1u8).detail("~/Documents/Household"))
        .item(MenuItem::new("Open in Terminal", 2u8))
        .divider()
        .item(MenuItem::new("Opus 5.5", 3u8))
        .item(MenuItem::new("Sonnet 5.5", 4u8))
        .more(
            "Show older models",
            Menu::new().item(MenuItem::new("Opus 5.1", 5u8)),
        );
    opened(
        anchors,
        MenuSurface::new(menu, icon, anchors.clone(), "evidence".into())
            .disclosures(BTreeSet::new(), |_, _| 0u8),
    )
}

/// `surface`'s menu, open below a trigger at the top left of the picture
pub(crate) fn opened(
    anchors: &Anchors,
    surface: MenuSurface<u8>,
) -> crate::popup::Host<'static, u8> {
    let panels = surface
        .root_candidates(vec![AnchorCandidate::new(
            Side::Below,
            Alignment::StartBounded,
        )])
        .panels(Id::new("evidence-menu"), vec![], |_| 0u8, |message| message);
    let trigger = anchors.trigger("evidence-menu", widget::space().width(1).height(1));
    let base = widget::container(trigger)
        .padding([4, 12])
        .width(Length::Fill)
        .height(Length::Fill);
    crate::popup::host(base)
        .anchors(anchors.clone())
        .chain(panels)
}

fn buttons() -> Element<'static, u8> {
    row(vec![
        Button::new(ButtonLook::Primary, "Save").on_press(1).into(),
        Button::new(ButtonLook::Secondary, "Cancel")
            .on_press(1)
            .into(),
        Button::new(ButtonLook::Tertiary, "Learn more")
            .on_press(1)
            .into(),
        Button::new(ButtonLook::Destructive, "Delete")
            .on_press(1)
            .into(),
        Button::new(ButtonLook::Icon, "Settings")
            .leading_icon(icon("emblem-system-symbolic"))
            .tooltip(
                crate::Tip::new("settings", || widget::text("Settings").into()),
                widget::tooltip::Position::Bottom,
            )
            .on_press(1)
            .into(),
    ])
}

fn disabled_buttons() -> Element<'static, u8> {
    row(vec![
        Button::new(ButtonLook::Primary, "Save").into(),
        Button::new(ButtonLook::Secondary, "Cancel").into(),
        Button::new(ButtonLook::Tertiary, "Learn more").into(),
        Button::new(ButtonLook::Destructive, "Delete").into(),
    ])
}

fn switches() -> Element<'static, u8> {
    row(vec![
        crate::switch(true, |_| 1u8),
        crate::switch(false, |_| 1u8),
    ])
}

fn split_buttons() -> Element<'static, u8> {
    let split = |look, id: &'static str| -> Element<'static, u8> {
        SplitButton::new(
            look,
            "New session",
            "Choose a machine",
            0u8,
            widget::Id::new(id),
        )
        .on_press(1)
        .into()
    };
    row(vec![
        split(ButtonLook::Primary, "split-primary"),
        split(ButtonLook::Secondary, "split-secondary"),
        split(ButtonLook::Tertiary, "split-tertiary"),
    ])
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_shared_controls() {
    let Some(dir) = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the pictures' directory");
    let wide = Size::new(560, 56);
    shoot(dir, "buttons", buttons, wide, None, false, &[]);
    shoot(
        dir,
        "buttons-disabled",
        disabled_buttons,
        wide,
        None,
        false,
        &[],
    );
    shoot(dir, "switch", switches, wide, None, false, &[]);
    shoot(dir, "segmented", segmented, wide, None, false, &[]);
    // The bar with the keyboard's focus, on its first (chosen) part
    shoot(dir, "segmented-focused", segmented, wide, None, true, &[]);
    shoot(dir, "split", split_buttons, wide, None, false, &[]);
    let anchors = Anchors::default();
    shoot_built(
        dir,
        "menu",
        &mut || menu(&anchors).into(),
        Size::new(560, 260),
        None,
        false,
        &[],
    );
}

/// The three kinds of button at rest, for their label's type
fn type_buttons() -> Element<'static, u8> {
    row(vec![
        Button::new(ButtonLook::Primary, "Save").on_press(1).into(),
        Button::new(ButtonLook::Secondary, "Cancel")
            .on_press(1)
            .into(),
        Button::new(ButtonLook::Tertiary, "Learn more")
            .on_press(1)
            .into(),
    ])
}

/// A switch with its label, on and off
fn type_switches() -> Element<'static, u8> {
    row(vec![
        crate::toggler(true)
            .label("Wrap long lines".to_string())
            .on_toggle(|_| 1u8)
            .into(),
        crate::toggler(false)
            .label("Show hidden files".to_string())
            .on_toggle(|_| 1u8)
            .into(),
    ])
}

/// The root of the window a closed dropdown is drawn in: its list is never
/// opened, so what it declares is never read
#[derive(Clone, Debug, PartialEq)]
struct DropdownRoot;

impl From<crate::window::Declared> for DropdownRoot {
    fn from(_: crate::window::Declared) -> Self {
        Self
    }
}

struct DropdownList;

impl From<crate::dropdown::DropdownMenu<u8>> for DropdownList {
    fn from(_: crate::dropdown::DropdownMenu<u8>) -> Self {
        Self
    }
}

impl crate::window::Declaration for DropdownList {
    fn target(&self) -> u64 {
        0
    }
    fn revision(&self) -> u64 {
        0
    }
}

/// Two closed dropdowns, the second with a longer value
fn type_dropdowns() -> Element<'static, u8> {
    let closed = |labels: [&'static str; 3], name: &'static str| -> Element<'static, u8> {
        crate::dropdown::dropdown::<u8, DropdownRoot, DropdownList>(labels, Some(1), |_| 1u8)
            .id(name)
            .into()
    };
    row(vec![
        closed(["Small", "Medium", "Large"], "evidence-sizes"),
        closed(
            ["Never", "After five minutes", "After an hour"],
            "evidence-times",
        ),
    ])
}

/// The plain icons the controls draw beside their text: an icon button, an
/// action's icon before a label and after one, the icons of a segmented
/// control's parts, and a dropdown whose value has an icon, with its caret
fn type_icons() -> Element<'static, u8> {
    use crate::segmented_control::{Choice, view};
    let choices = [
        ("Paper", "text-x-generic-symbolic"),
        ("Terminal", "utilities-terminal-symbolic"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (label, name))| Choice {
        label: label.to_string(),
        icon: Some(widget::icon::icon(icon(name))),
        message: Some(index as u8),
        tip: None,
    })
    .collect();
    row(vec![
        Button::icon(
            widget::icon::icon(icon("edit-copy-symbolic")),
            "Copy",
            crate::Tip::text("Copy"),
        )
        .on_press(1)
        .into(),
        Button::new(ButtonLook::Secondary, "Copy")
            .leading_icon(icon("edit-copy-symbolic"))
            .on_press(1)
            .into(),
        Button::new(ButtonLook::Secondary, "More")
            .trailing_icon(icon("pan-down-symbolic"))
            .on_press(1)
            .into(),
        view(choices, Some(0), None, false),
        crate::dropdown::dropdown::<u8, DropdownRoot, DropdownList>(
            ["Files", "Terminal"],
            Some(0),
            |_| 1u8,
        )
        .option_icon(0, icon("folder-symbolic"))
        .option_icon(1, icon("utilities-terminal-symbolic"))
        .id("evidence-icons")
        .into(),
    ])
}

/// The controls whose text the type scale sets, each alone: the three kinds
/// of button at rest, a switch with its label, a segmented control, a
/// closed dropdown, and the icons they draw beside their text, at each
/// interface size
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_type_of_the_controls() {
    let Some(dir) = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the pictures' directory");
    let wide = Size::new(560, 56);
    // At each interface size; the names end in `-16` and `-18` at those
    for (size, ending) in [
        (crate::view::InterfaceSize::Fourteen, ""),
        (crate::view::InterfaceSize::Sixteen, "-16"),
        (crate::view::InterfaceSize::Eighteen, "-18"),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let name = |control: &str| format!("type-{control}{ending}");
        shoot(dir, &name("button"), type_buttons, wide, None, false, &[]);
        shoot(dir, &name("switch"), type_switches, wide, None, false, &[]);
        shoot(dir, &name("segmented"), segmented, wide, None, false, &[]);
        let window = WindowUi::<DropdownRoot>::new(crate::window::fixture::icon);
        shoot_built(
            dir,
            &name("dropdown"),
            &mut || -> Element<'_, UiEvent<DropdownRoot, u8>> {
                window.mount(type_dropdowns(), Vec::new()).into()
            },
            wide,
            None,
            false,
            &[],
        );
        let window = WindowUi::<DropdownRoot>::new(crate::window::fixture::icon);
        shoot_built(
            dir,
            &name("icons"),
            &mut || -> Element<'_, UiEvent<DropdownRoot, u8>> {
                window.mount(type_icons(), Vec::new()).into()
            },
            Size::new(760, 56),
            None,
            false,
            &[],
        );
    }
}

/// A menu with a row of each kind of text: an icon and a shortcut, a second
/// line, a chosen row among choices, "Show more", and a destructive row
fn type_menu(anchors: &Anchors) -> crate::popup::Host<'static, u8> {
    let choice = |label: &str, chosen: bool, message: u8| MenuItem {
        mark: Some(MenuMark::Radio(chosen)),
        ..MenuItem::new(label, message)
    };
    let menu = Menu::new()
        .item(MenuItem {
            icon: Some(icon("edit-copy-symbolic")),
            shortcut: Some(KeyBind {
                modifiers: vec![Modifier::Ctrl],
                key: Key::Character("c".into()),
            }),
            ..MenuItem::new("Copy", 1u8)
        })
        .item(MenuItem::new("Open in Files", 2u8).detail("~/Documents/Household"))
        .divider()
        .item(choice("Sonnet 5.5", true, 3))
        .item(choice("Opus 5.5", false, 4))
        .more(
            "Show older models",
            Menu::new().item(choice("Opus 5.1", false, 5)),
        )
        .divider()
        .item(MenuItem {
            icon: Some(icon("user-trash-symbolic")),
            destructive: true,
            ..MenuItem::new("Delete conversation", 6u8)
        });
    opened(
        anchors,
        MenuSurface::new(menu, icon, anchors.clone(), "type".into())
            .choice_rows()
            .disclosures(BTreeSet::new(), |_, _| 0u8),
    )
}

/// A dropdown's open list, as a window's adapter draws it: the options as
/// whole rows, the chosen one marked by its row, as wide as the trigger
fn type_list(anchors: &Anchors) -> crate::popup::Host<'static, u8> {
    let options: Vec<_> = ["Never", "After five minutes", "After an hour"]
        .into_iter()
        .map(|label| crate::dropdown::DropdownOption {
            label: label.into(),
            disabled_reason: None,
        })
        .collect();
    let list = crate::dropdown::dropdown_menu(&options, Some(1), |option| option as u8);
    let width = list.width();
    opened(
        anchors,
        MenuSurface::new(list.menu, icon, anchors.clone(), "type".into())
            .dropdown_rows(width)
            .initial_target(list.selected),
    )
}

/// The root of the window a menu bar is drawn in: one for each of its menus
#[derive(Clone, Copy, Debug, PartialEq)]
enum BarRoot {
    File,
    Edit,
    View,
}

/// A menu bar's titles, none open
fn type_bar() -> Element<'static, u8> {
    let bar = crate::menu_bar::MenuBar::new(
        "evidence-bar",
        vec![
            ("File".to_string(), BarRoot::File),
            ("Edit".to_string(), BarRoot::Edit),
            ("View".to_string(), BarRoot::View),
        ],
    );
    // The bar never has to give way to its other form in a picture this wide
    cell(bar.view(crate::layout::child(|_| widget::space().into())))
}

/// The menus whose text the type scale sets: a menu with a row of each kind
/// of text, a dropdown's open list and a menu bar's titles, at each
/// interface size
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_type_of_the_menus() {
    let Some(dir) = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the pictures' directory");
    for (size, ending) in [
        (crate::view::InterfaceSize::Fourteen, ""),
        (crate::view::InterfaceSize::Sixteen, "-16"),
        (crate::view::InterfaceSize::Eighteen, "-18"),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let name = |menu: &str| format!("type-{menu}{ending}");
        let anchors = Anchors::default();
        shoot_built(
            dir,
            &name("menu"),
            &mut || type_menu(&anchors).into(),
            Size::new(400, 330),
            None,
            false,
            &[],
        );
        let anchors = Anchors::default();
        shoot_built(
            dir,
            &name("list"),
            &mut || type_list(&anchors).into(),
            Size::new(400, 140),
            None,
            false,
            &[],
        );
        let window = WindowUi::<BarRoot>::new(crate::window::fixture::icon);
        shoot_built(
            dir,
            &name("bar"),
            &mut || -> Element<'_, UiEvent<BarRoot, u8>> {
                window.mount(type_bar(), Vec::new()).into()
            },
            // Room for the bar at the largest interface size (a control,
            // 36 high, in the cell's 12 above and below): a bar given
            // less height than it needs draws nothing
            Size::new(400, 60),
            None,
            false,
            &[],
        );
    }
}

/// A reading text of several lines in the content boxes: a paragraph with
/// emphasis, code and a formula in it, and a caption under it, each
/// wrapped in a column 420 wide, at each interface size
#[cfg(feature = "content")]
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_type_of_a_reading_text() {
    use crate::content::{InlineContent, Lines, inline_text_shared};
    use crate::text_style::TextStyle;
    const PARAGRAPH: &str = "The diameter of $\\mathrm{SL}_n(F)$ is **bounded** by a \
        polynomial in the rank, which `diameter_bound` checks for every $n \\le 12$; the \
        proof goes by *stabilising* a chain of subgroups, and each step costs a bounded \
        number of products, so the whole costs no more than the chain is long.";
    const CAPTION: &str = "A caption under it runs on for more than one line too, so that \
        the line of the smaller text can be seen beside the line of the reading text above.";
    let Some(dir) = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the pictures' directory");
    for (size, ending) in [
        (crate::view::InterfaceSize::Fourteen, ""),
        (crate::view::InterfaceSize::Sixteen, "-16"),
        (crate::view::InterfaceSize::Eighteen, "-18"),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        shoot_built(
            dir,
            &format!("type-reading{ending}"),
            &mut || -> Element<'_, u8> {
                let set = |words: &str, style| -> Element<'_, u8> {
                    inline_text_shared(std::rc::Rc::new(InlineContent::parse(words)), style)
                        .lines(Lines::Unlimited)
                        .width(Length::Fill)
                        .into()
                };
                widget::container(
                    widget::column::with_children(vec![
                        set(PARAGRAPH, TextStyle::Interface),
                        set(CAPTION, TextStyle::Caption),
                    ])
                    .spacing(8)
                    .width(420),
                )
                .padding(16)
                .into()
            },
            Size::new(452, 260),
            None,
            false,
            &[],
        );
    }
}
