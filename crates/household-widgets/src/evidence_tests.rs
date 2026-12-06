// SPDX-License-Identifier: GPL-3.0-only

//! Pictures of the shared controls for a person to look at: the buttons'
//! looks, the switch, the segmented control (chosen and focused), a menu
//! with a detail line and a More row, and the split button. Each is drawn by
//! the real widget with the tiny-skia renderer in Open Sans on the light
//! theme, and written as a PPM file to the directory named by
//! `HOUSEHOLD_EVIDENCE_DIR` (run with `--ignored`). It asserts nothing.

use crate::button::{Button, ButtonLook};
use crate::layout::{Alignment, AnchorCandidate, Side};
use crate::menu::{Menu, MenuItem, MenuStyle};
use crate::menu_surface::MenuSurface;
use crate::popup::Anchors;
use crate::split_button::SplitButton;
use crate::window::{UiEvent, WindowUi};
use cosmic::iced::advanced::renderer::{Headless as _, Style};
use cosmic::iced::advanced::widget::{Id, operation};
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Color, Event, Length, Point, Size, mouse};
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
    let window = WindowUi::<u8>::new();
    let mut build =
        || -> Element<'_, UiEvent<u8, u8>> { window.mount(element(), Vec::new()).into() };
    shoot_built(dir, name, &mut build, size, cursor, focus, events);
}

/// [`shoot`] for an element the test builds itself each frame (a popup
/// host, whose panels are placed over a few frames)
fn shoot_built<'a, M: 'a>(
    dir: &Path,
    name: &str,
    build: &mut dyn FnMut() -> Element<'a, M>,
    size: Size<u32>,
    cursor: Option<Point>,
    focus: bool,
    events: &[Event],
) {
    let mut renderer = crate::test_fonts::renderer().expect("headless renderer");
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
    let pixels = renderer.screenshot(size, 1.0, ground);
    let mut ppm = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
    for pixel in pixels.as_chunks::<4>().0 {
        ppm.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(dir.join(format!("{name}.ppm")), ppm).expect("write the picture");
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
    cell(view(choices, Some(0), None, false, 14.0))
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
    let style = MenuStyle {
        icon,
        body: |text: String| widget::text(text).size(14).into(),
    };
    let panels = MenuSurface::new(menu, style, anchors.clone(), "evidence".into())
        .disclosures(BTreeSet::new(), |_, _| 0u8)
        .root_candidates(vec![AnchorCandidate::new(
            Side::Below,
            Alignment::StartBounded,
        )])
        .panels(Id::new("evidence-menu"), vec![], |_| 0u8, |message| message);
    // The menu opens below a trigger at the top left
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
