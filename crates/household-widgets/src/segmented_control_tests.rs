// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::runtime::{UserInterface, user_interface::Cache};
use cosmic::iced::{keyboard, window};
use std::time::Instant;

fn renderer() -> Renderer {
    crate::test_fonts::renderer().expect("native renderer")
}

fn choices(middle: Option<usize>) -> Vec<Choice<usize>> {
    [Some(1), middle, Some(3)]
        .into_iter()
        .enumerate()
        .map(|(index, message)| Choice {
            label: format!("Choice {}", index + 1),
            icon: None,
            message,
            tip: (index == 1).then(|| "Second choice explanation".into()),
        })
        .collect()
}

fn lay_out(
    element: &mut Element<'_, usize>,
    tree: &mut Tree,
    renderer: &Renderer,
    width: f32,
) -> layout::Node {
    tree.diff(element.as_widget_mut());
    element.as_widget_mut().layout(
        tree,
        renderer,
        &layout::Limits::new(Size::ZERO, Size::new(width, 100.0)),
    )
}

/// A toggle, not a button: 26 px tall ("Let's go for 26px for everything",
/// Juliet, 22 Nov 2026)
#[test]
fn the_bar_is_a_toggles_height() {
    assert_eq!(TOGGLE_HEIGHT, 26.0);
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut control = view(choices(None), Some(0), None, false, TEXT_SIZE);
    let node = lay_out(&mut control, &mut tree, &renderer, 900.0);
    assert_eq!(node.size().height, 26.0);
    for part in Layout::new(&node).children().skip(1) {
        assert_eq!(part.bounds().height, 26.0);
    }
}

#[test]
fn segment_bounds_fill_the_bar_and_scale_down_with_it() {
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut control = view(choices(None), Some(0), Some(70.0), true, TEXT_SIZE);
    for (available, expected) in [(400.0, 210.0), (111.0, 111.0), (0.0, 0.0)] {
        let node = lay_out(&mut control, &mut tree, &renderer, available);
        assert_eq!(node.size(), Size::new(expected, TOGGLE_HEIGHT));
        // The parts share the room inside the bar's outline equally; their
        // regions (tooltips, hover) tile the whole bar, over the outline
        let part = (expected - 2.0 * OUTLINE).max(0.0) / 3.0;
        let regions: Vec<_> = Layout::new(&node).children().skip(1).collect();
        assert_eq!(regions.len(), 3);
        let mut end = 0.0;
        for (index, region) in regions.iter().enumerate() {
            let bounds = region.bounds();
            assert_eq!(bounds.x, end, "{index}");
            assert_eq!(bounds.y, 0.0);
            assert_eq!(bounds.height, TOGGLE_HEIGHT);
            let inner = if index == 0 || index == 2 {
                bounds.width - OUTLINE
            } else {
                bounds.width
            };
            if expected > 0.0 {
                assert!((inner - part).abs() < 0.01, "{index}: {bounds:?}");
            }
            end = bounds.x + bounds.width;
        }
        assert_eq!(end, expected);
    }
    for count in [0, 1] {
        let mut control = view(
            choices(None).into_iter().take(count).collect(),
            Some(5),
            Some(70.0),
            false,
            TEXT_SIZE,
        );
        let node = lay_out(&mut control, &mut tree, &renderer, 400.0);
        assert_eq!(node.size(), Size::new(count as f32 * 70.0, TOGGLE_HEIGHT));
    }
}

#[test]
fn icon_slots_restore_only_when_the_widest_label_fits_in_full() {
    let renderer = renderer();
    let text_size = 22.0;
    let spacing = theme::spacing();
    let padding = 2.0 * f32::from(spacing.space_s);
    let icon_slot = f32::from(ICON_SIZE) + f32::from(spacing.space_xxs);
    let widest_label = "Longest choice";
    let widest_width = label_width(widest_label, text_size);
    assert!(widest_width > label_width("…", text_size));
    let breakpoint = preferred_part_width(widest_label, true, text_size);
    assert_eq!(breakpoint, padding + icon_slot + widest_width);
    assert_eq!(
        preferred_part_width(widest_label, false, text_size),
        padding + widest_width,
    );
    let mut choices = choices(None);
    choices[0].icon = Some(icon::from_name("folder-symbolic").size(16).icon());
    choices[2].label = widest_label.into();
    let mut control = Control::new(choices, Some(0), Some(breakpoint + 2.0), true, text_size);
    let mut tree = Tree::new(&control as &dyn Widget<usize, Theme, Renderer>);

    for (width, fits) in [
        (breakpoint - 0.5, false),
        (breakpoint + 0.5, true),
        (breakpoint - 0.5, false),
    ] {
        let node = control.layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(width * 3.0, 100.0)),
        );
        for (entity, region) in control
            .model
            .iter()
            .zip(Layout::new(&node).children().skip(1))
        {
            let has_icon = control.model.icon(entity).is_some();
            assert_eq!(has_icon, fits);
            let text_budget =
                region.bounds().width - padding - if has_icon { icon_slot } else { 0.0 };
            let label = control.model.text(entity).expect("choice label");
            assert!(
                text_budget >= label_width(label, text_size),
                "{label} must fit at segment width {width}, with icon slot {has_icon}",
            );
        }
    }
}

#[test]
fn natural_width_tracks_the_requested_interface_text_size() {
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut small = view(choices(None), Some(0), None, false, 14.0);
    let mut large = view(choices(None), Some(0), None, false, 22.0);
    let small = lay_out(&mut small, &mut tree, &renderer, 400.0);
    let large = lay_out(&mut large, &mut tree, &renderer, 400.0);
    assert!(large.size().width > small.size().width);
    assert_eq!(large.size().height, small.size().height);
}

#[test]
fn disabled_choice_keeps_its_own_hover_region_at_narrow_width() {
    let mut renderer = renderer();
    let owner = crate::window::WindowUi::<()>::new();
    let control = view(choices(None), Some(0), Some(70.0), true, TEXT_SIZE);
    let root: Element<'_, _> = owner.mount(control, Vec::new()).into();
    let mut ui = UserInterface::build(
        root,
        Size::new(111.0, 300.0),
        Cache::default(),
        &mut renderer,
    );
    let position = Point::new(55.0, TOGGLE_HEIGHT / 2.0);
    let cursor = mouse::Cursor::Available(position);
    let mut messages = Vec::new();
    let start = Instant::now();
    for event in [
        Event::Mouse(mouse::Event::CursorMoved { position }),
        Event::Window(window::Event::RedrawRequested(
            start + crate::popup::INFORMATION_DELAY * 2,
        )),
    ] {
        ui.update(
            &[event],
            cursor,
            &mut renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut messages,
        );
    }
    let anchors = owner.anchors();
    let source = anchors.hovered().expect("disabled segment hover source");
    assert!(anchors.information_visible(&source));
    assert_eq!(
        anchors.visible(&source),
        // The second of three parts sharing 111 px inside the outline
        Some(Rectangle::new(
            Point::new(OUTLINE + (111.0 - 2.0 * OUTLINE) / 3.0, 0.0),
            Size::new((111.0 - 2.0 * OUTLINE) / 3.0, TOGGLE_HEIGHT)
        ))
    );
}

#[test]
fn alt_h_on_the_bar_opens_disabled_reasons_without_an_extra_focus_stop() {
    let mut renderer = renderer();
    let owner = crate::window::WindowUi::<()>::new();
    let control = view(choices(None), Some(0), Some(70.0), false, TEXT_SIZE);
    let root: Element<'_, _> = owner.mount(control, Vec::new()).into();
    let mut ui = UserInterface::build(
        root,
        Size::new(250.0, 300.0),
        Cache::default(),
        &mut renderer,
    );
    let mut probe = crate::popup::FocusProbe::default();
    ui.operate(&renderer, &mut probe);
    let [id] = probe.ids.as_slice() else {
        panic!("the bar should have one native focus target");
    };
    ui.operate(
        &renderer,
        &mut operation::focusable::focus::<()>(id.clone()),
    );

    let key = keyboard::Key::Character("h".into());
    let alt_h = Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyH),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::ALT,
        text: None,
        repeat: false,
    });
    let mut published = Vec::new();
    let (_, statuses) = ui.update(
        &[alt_h],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut published,
    );
    assert_eq!(statuses, [cosmic::iced::event::Status::Captured]);
    assert!(owner.anchors().information_visible(id));
    assert!(published.is_empty());
}

#[test]
fn native_pointer_and_keyboard_use_current_availability() {
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut control = view(choices(Some(2)), Some(0), Some(70.0), false, TEXT_SIZE);
    let mut node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    let at = |x| mouse::Cursor::Available(Point::new(x, TOGGLE_HEIGHT / 2.0));
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let key = keyboard::Key::Named(keyboard::key::Named::Enter);
    let enter = Event::Keyboard(keyboard::Event::KeyReleased {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
    });
    let mut messages = Vec::new();
    let mut send = |control: &mut Element<'_, usize>,
                    tree: &mut Tree,
                    node: &layout::Node,
                    event: &Event,
                    cursor: mouse::Cursor| {
        control.as_widget_mut().update(
            tree,
            event,
            Layout::new(node),
            cursor,
            &renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(400.0, 100.0)),
        );
    };
    send(&mut control, &mut tree, &node, &press, at(105.0));
    send(&mut control, &mut tree, &node, &release, at(105.0));

    // Selection changes rebuild the view while native keyboard focus stays.
    control = view(choices(Some(20)), Some(1), Some(70.0), false, TEXT_SIZE);
    node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    send(
        &mut control,
        &mut tree,
        &node,
        &enter,
        mouse::Cursor::Unavailable,
    );

    // That same focused entity can be disabled in a later view.
    control = view(choices(None), Some(1), Some(70.0), false, TEXT_SIZE);
    node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    send(
        &mut control,
        &mut tree,
        &node,
        &enter,
        mouse::Cursor::Unavailable,
    );
    send(&mut control, &mut tree, &node, &press, at(105.0));
    send(&mut control, &mut tree, &node, &release, at(105.0));
    assert_eq!(messages, [2, 20]);
}
