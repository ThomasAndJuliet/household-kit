// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::keyboard;

fn model() -> Model {
    Model::new(
        [
            "Overview of all household machines",
            "Local runners and queued jobs",
            "Services on remote machines",
            "Continuous integration pipelines",
        ]
        .into_iter()
        .map(|label| Tab {
            label: label.into(),
            icon: widget::icon::from_name("computer-symbolic").handle(),
        })
        .collect(),
        0,
    )
}

fn index(index: usize) -> usize {
    index
}

fn laid_out<'a>(
    component: Child<'a, usize>,
    level: Level,
    renderer: &Renderer,
    width: f32,
    mut tree: Tree,
) -> (Element<'a, usize>, Tree, layout::Node) {
    let mut element = component.view(level);
    tree.diff(element.as_widget_mut());
    let node = element.as_widget_mut().layout(
        &mut tree,
        renderer,
        &layout::Limits::new(Size::ZERO, Size::new(width, 100.0)),
    );
    (element, tree, node)
}

/// Where each tab of the bar is, laid out afresh
fn places(model: &Model, level: Level, renderer: &Renderer) -> Vec<Rectangle> {
    let bar = strip(model, Overflow::Dropdown, index);
    let (_, _, node) = laid_out(bar, level, renderer, 2000.0, Tree::empty());
    node.children().iter().map(layout::Node::bounds).collect()
}

/// Every tab's label is in the `InterfaceEmphasised` style, current or not
/// (the library's fixed-section navigation), at every interface size: two
/// tabs differ in width by what their labels differ by in that style. And
/// a tab's icon is letter-sized beside it: a tab of an icon alone is 2
/// wider at each size up.
#[test]
fn a_bar_laid_out_afresh_has_the_modules_labels_and_icons_at_every_interface_size() {
    use crate::text_style::TextStyle;
    let renderer = renderer();
    let model = model();
    let mut icons = Vec::new();
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let full = places(&model, Level::Preferred, &renderer);
        let width = |tab: usize| full[tab].width;
        let label = |tab: usize| TextStyle::InterfaceEmphasised.width_of(&model.items[tab].label);
        // The first is the current tab, the others are not
        for (a, b) in [(0, 1), (1, 2), (2, 3)] {
            assert!(
                ((width(a) - width(b)) - (label(a) - label(b))).abs() < 0.01,
                "{size:?}: tabs {a} and {b} are {} and {} wide, their labels {} and {}",
                width(a),
                width(b),
                label(a),
                label(b)
            );
        }
        icons.push(places(&model, Level::Strong, &renderer)[1].width);
    }
    assert_eq!(
        [icons[1] - icons[0], icons[2] - icons[1]],
        [2.0, 2.0],
        "{icons:?}"
    );
}

/// The icon that is drawn in the compact bar is letter-sized beside the
/// current tab's label, 16, 18 and 20 across: a black square for an icon, of
/// a tab that is not current and so has no words, read from the picture
#[test]
fn the_icon_drawn_in_the_compact_bar_is_letter_sized() {
    use cosmic::iced::Color;
    use cosmic::iced::advanced::renderer::{Headless, Style};
    const BLACK: [u8; 16] = [0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255];
    let page = Size::new(480.0, 60.0);
    for (size, across) in crate::view::InterfaceSize::ALL
        .into_iter()
        .zip([16, 18, 20])
    {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let mut renderer = renderer();
        let tab = |label: &str| Tab {
            label: label.into(),
            icon: widget::icon::from_raster_pixels(2, 2, &BLACK[..]),
        };
        let model = Model::new(vec![tab("Current"), tab("Other")], 0);
        let (element, tree, node) = laid_out(
            strip(&model, Overflow::Dropdown, index),
            Level::Strong,
            &renderer,
            page.width,
            Tree::empty(),
        );
        element.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::light(),
            &Style::default(),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(page),
        );
        let picture = renderer.screenshot(
            Size::new(page.width as u32, page.height as u32),
            1.0,
            Color::WHITE,
        );
        // The second tab's black is its square alone. Read across the
        // middle row of the bar, which the square is centred on
        let other = places(&model, Level::Strong, &renderer)[1];
        let (start, end) = (other.x, other.x + other.width);
        let row = (node.size().height / 2.0) as usize * page.width as usize;
        let black = (start as usize..end as usize)
            .filter(|x| {
                picture[(row + x) * 4..][..3]
                    .iter()
                    .all(|&channel| channel < 96)
            })
            .count();
        assert_eq!(black, across, "{size:?}");
    }
}

/// Tabs that are on screen while the interface size changes are laid out at the
/// new size: the bar is as wide in the tree it was in as in a new one
#[test]
fn tabs_on_screen_follow_a_change_of_the_interface_size() {
    use crate::view::InterfaceSize;
    let renderer = renderer();
    let model = model();
    for level in [Level::Preferred, Level::Strong] {
        let bar = |tree| {
            let bar = strip(&model, Overflow::Dropdown, index);
            let (_, tree, node) = laid_out(bar, level, &renderer, 2000.0, tree);
            (tree, node.size().width)
        };
        let (tree, at_fourteen) = {
            let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
            bar(Tree::empty())
        };
        let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
        let (_, made) = bar(Tree::empty());
        assert!(made > at_fourteen);
        assert_eq!(bar(tree).1, made, "{level:?}");
    }
}

#[test]
fn intrinsic_native_sizes_and_viewport_minima_follow_policy_and_font() {
    let renderer = renderer();
    let mut previous: Option<(f32, f32)> = None;
    for size in [
        crate::view::InterfaceSize::Fourteen,
        crate::view::InterfaceSize::Eighteen,
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let model = model().button_height(48);
        let dropdown = strip(&model, Overflow::Dropdown, index);
        let full = dropdown.query(Level::Preferred, &renderer);
        let mild = dropdown.query(Level::Mild, &renderer);
        let compact = dropdown.query(Level::Strong, &renderer);
        let collapsed = dropdown.query(Level::AllPermitted, &renderer);
        if let Some((full_width, collapsed_width)) = previous {
            assert!(full.preferred.width > full_width);
            assert!(collapsed.preferred.width > collapsed_width);
        }
        previous = Some((full.preferred.width, collapsed.preferred.width));
        assert_eq!(full, mild);
        assert!(full.preferred.width > compact.preferred.width);
        assert_eq!(full.preferred.height, 48.0);
        assert_eq!(full.minimum, full.preferred);
        let scroll = strip(
            &model,
            Overflow::Scroll {
                minimum_viewport: 100.0,
            },
            index,
        );
        let viewport = scroll.query(Level::Mild, &renderer);
        assert_eq!(viewport.minimum.width, 100.0);
        assert!((viewport.preferred.width - full.preferred.width).abs() < 0.5);
        let (_, _, node) = laid_out(
            dropdown,
            Level::Preferred,
            &renderer,
            full.preferred.width,
            Tree::empty(),
        );
        assert!((node.size().width - full.preferred.width).abs() < 0.5);
    }
}

#[test]
fn dropdown_query_honours_the_native_header_height_contract() {
    let renderer = renderer();
    let model = model().button_height(32);
    let component = strip(&model, Overflow::Dropdown, index);
    let measured = component.query(Level::AllPermitted, &renderer);
    assert_eq!(measured.preferred.height, 32.0);
    assert_eq!(measured.minimum.height, 32.0);
    let (_, _, node) = laid_out(
        component,
        Level::AllPermitted,
        &renderer,
        measured.preferred.width,
        Tree::empty(),
    );
    assert_eq!(node.size().height, 32.0);
}

#[test]
fn compact_inactive_hover_keeps_its_full_name_in_the_native_tooltip() {
    let renderer = renderer();
    let model = model().button_height(32);
    let (mut element, mut tree, node) = laid_out(
        strip(&model, Overflow::Dropdown, index),
        Level::Strong,
        &renderer,
        2000.0,
        Tree::empty(),
    );
    let place = places(&model, Level::Strong, &renderer)[2];
    let at = Point::new(place.center_x(), 8.0);
    let event = Event::Mouse(mouse::Event::CursorMoved { position: at });
    element.as_widget_mut().update(
        &mut tree,
        &event,
        Layout::new(&node),
        mouse::Cursor::Available(at),
        &renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut Shell::new(&mut Vec::new()),
        &Rectangle::with_size(Size::new(2000.0, 100.0)),
    );
    let viewport = Rectangle::with_size(Size::new(2000.0, 100.0));
    let mut overlay = element
        .as_widget_mut()
        .overlay(
            &mut tree,
            Layout::new(&node),
            &renderer,
            &viewport,
            Vector::ZERO,
        )
        .expect("hovered compact tab has a native tooltip");
    let group = overlay.as_overlay_mut().layout(&renderer, viewport.size());
    assert_eq!(
        group.children().len(),
        1,
        "only the tooltip overlay is open"
    );
    // One of the bar's tabs, and that tab's one tip
    let mut bubble = &group.children()[0];
    while let [inside] = bubble.children()
        && bubble.size() == viewport.size()
    {
        bubble = inside;
    }
    // Native tooltip overlays implement layout/draw, but no Operation traversal.
    // Compare the actual overlay geometry with the full-name native bubble.
    let expected = crate::layout::measure_element_in::<usize>(
        || crate::tip_bubble(crate::tooltip::tip_words(model.items[2].label.clone())).into(),
        &renderer,
        Size::INFINITE,
        true,
    );
    assert!(
        (bubble.size().width - expected.width).abs() < 0.5,
        "actual={:?}, expected={expected:?}",
        bubble.size()
    );
    assert!((bubble.size().height - expected.height).abs() < 0.5);
}

#[derive(Default, Debug)]
struct ScrollPosition {
    offset: f32,
    viewport: f32,
    content: f32,
    viewport_height: f32,
    content_height: f32,
}
impl Operation for ScrollPosition {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        _: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        self.offset = translation.x;
        self.viewport = bounds.width;
        self.content = content.width;
        self.viewport_height = bounds.height;
        self.content_height = content.height;
    }
}

#[test]
fn scrolling_tabs_reserve_a_separate_scrollbar_lane() {
    let renderer = renderer();
    for (height, size) in [
        (32, crate::view::InterfaceSize::Fourteen),
        (48, crate::view::InterfaceSize::Eighteen),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let model = model().button_height(height);
        let component = strip(
            &model,
            Overflow::Scroll {
                minimum_viewport: 100.0,
            },
            index,
        );
        let measured = component.query(Level::Mild, &renderer);
        let (mut element, mut tree, node) =
            laid_out(component, Level::Mild, &renderer, 160.0, Tree::empty());
        let mut position = ScrollPosition::default();
        element
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut position);
        assert!(position.content > position.viewport);
        assert_eq!(
            position.content_height,
            f32::from(height),
            "tabs keep their full height"
        );
        assert!(
            position.viewport_height - position.content_height >= 10.0,
            "scrollbar needs an 8px lane plus 2px gap outside tabs: {position:?}"
        );
        assert_eq!(measured.minimum.height, node.size().height);
    }
}

#[test]
fn selecting_the_last_tab_reveals_it_without_equating_viewport_and_content() {
    let renderer = renderer();
    let mut model = model().button_height(48);
    let policy = Overflow::Scroll {
        minimum_viewport: 100.0,
    };
    let (_, tree, _) = laid_out(
        strip(&model, policy, index),
        Level::Mild,
        &renderer,
        160.0,
        Tree::empty(),
    );
    model.select(3);
    let compact = places(&model, Level::Strong, &renderer);
    assert_eq!(compact[0].width, compact[1].width, "icons alone");
    assert!(
        compact[3].width > compact[0].width,
        "the current one is named"
    );
    let (mut element, mut tree, node) = laid_out(
        strip(&model, policy, index),
        Level::Mild,
        &renderer,
        160.0,
        tree,
    );
    let mut position = ScrollPosition::default();
    element
        .as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut position);
    let last = places(&model, Level::Preferred, &renderer)[3];
    let (start, end) = (last.x, last.x + last.width);
    assert!(position.content > position.viewport);
    assert!(position.offset > 0.0);
    assert!(start + 0.5 >= position.offset);
    assert!(end <= position.offset + position.viewport + 0.5 || end - start > position.viewport);
}

/// The tabs in a window. Each publishes its place's name
fn window(level: Level) -> crate::switch_tests::Window {
    let model: &'static Model = Box::leak(Box::new(Model::new(
        ["Quay", "Mast", "Keel"]
            .map(|label| Tab {
                label: label.into(),
                icon: widget::icon::from_name("computer-symbolic").handle(),
            })
            .to_vec(),
        1,
    )));
    crate::switch_tests::Window::new(move || {
        let named = |index: usize| (["Quay", "Mast", "Keel"][index], true);
        strip(model, Overflow::Dropdown, named).view(level)
    })
}

/// A tab is gone to as the pointer goes down on it, and the release does
/// nothing more
#[test]
fn a_tab_is_gone_to_as_the_pointer_goes_down() {
    for level in [Level::Preferred, Level::Strong] {
        let mut window = window(level);
        window.move_to(Point::new(8.0, 20.0));
        let pressed = window.press();
        assert_eq!(pressed.messages, [("Quay", true)], "{level:?}");
        let released = window.send(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )));
        assert!(released.messages.is_empty() && released.captured);
    }
}

/// The bar is one stop, at the current tab. The arrows move the focus among the
/// tabs and stay at the ends; Enter and Space go to the tab that has it
#[test]
fn the_bar_is_one_stop_and_the_arrows_move_among_the_tabs() {
    use crate::switch_tests::{alone, enter, key, space};
    use keyboard::key::Named;
    for level in [Level::Preferred, Level::Strong] {
        let mut window = window(level);
        assert_eq!(window.focused(), [false]);
        let arrow = |named| key(keyboard::Key::Named(named), alone(), false);
        let unfocused = window.send(arrow(Named::ArrowLeft));
        assert!(
            !unfocused.captured,
            "the arrows are the bar's with the focus"
        );
        window.tab();
        assert_eq!(window.focused(), [true]);
        let mut goes = |named, activation: &keyboard::Key| {
            assert!(window.send(arrow(named)).captured);
            assert_eq!(window.focused(), [true]);
            let heard = window.send(key(activation.clone(), alone(), false));
            heard.messages
        };
        assert_eq!(goes(Named::ArrowRight, &enter()), [("Keel", true)]);
        assert_eq!(goes(Named::ArrowRight, &space()), [("Keel", true)]);
        assert_eq!(goes(Named::ArrowLeft, &enter()), [("Mast", true)]);
        assert_eq!(goes(Named::ArrowLeft, &enter()), [("Quay", true)]);
        assert_eq!(goes(Named::ArrowLeft, &enter()), [("Quay", true)]);
    }
}

/// A menu that closes gives the focus back to the tab that had it, though that is
/// not the current one
#[test]
fn a_menu_gives_the_focus_back_to_the_tab_that_had_it() {
    use crate::menu::{Menu, MenuItem};
    use crate::window::fixture::Mounted;
    use keyboard::key::Named;
    let model: &'static Model = Box::leak(Box::new(model()));
    let view = move || -> Element<'static, usize> {
        let menu = Menu::new().item(MenuItem::new("Water", 9));
        let bar = strip(model, Overflow::Dropdown, index).view(Level::Strong);
        let garden = widget::container(bar).width(900.0).height(300.0);
        crate::window::context_menu("garden", menu, garden)
    };
    let mut window = Mounted::new(Size::new(900.0, 300.0));
    window.tab(&view, false);
    window.key(&view, Named::ArrowRight);
    let second = window.focused(&view);
    window.press(&view, Point::new(300.0, 200.0), mouse::Button::Right);
    assert_ne!(window.focused(&view), second, "the menu has the keyboard");
    window.key(&view, Named::Escape);
    assert!(window.open_menu().is_none());
    assert_eq!(window.focused(&view), second);
    assert_eq!(window.key(&view, Named::Enter), [1]);
}

/// The tab that has the focus is scrolled out of view, and a menu is opened and
/// closed. The bar stays where it is, whatever closes the menu, and the focus is where
/// it was
#[test]
fn a_menu_does_not_move_a_bar_that_was_scrolled() {
    use crate::menu::{Menu, MenuItem};
    use crate::window::fixture::Mounted;
    use keyboard::key::Named;
    const ROOM: Size = Size::new(260.0, 300.0);
    let tab = |label: &str| Tab {
        label: label.into(),
        icon: widget::icon::from_name("computer-symbolic").handle(),
    };
    let names = ["Quayside", "Mastheads", "Keelsons", "Bowsprits", "Halyards"];
    let model: &'static Model = Box::leak(Box::new(Model::new(names.map(tab).to_vec(), 0)));
    let view = move || -> Element<'static, usize> {
        let menu = Menu::new().item(MenuItem::new("Water", 9));
        let policy = Overflow::Scroll {
            minimum_viewport: 100.0,
        };
        let bar = strip(model, policy, |index| index).view(Level::Mild);
        let garden = widget::container(bar).width(ROOM.width).height(ROOM.height);
        crate::window::context_menu("garden", menu, garden)
    };
    for by_key in [true, false] {
        let mut window = Mounted::new(ROOM);
        let offset = |window: &mut Mounted| {
            let mut position = ScrollPosition::default();
            window.operate(&view, &mut position);
            position.offset
        };
        window.tab(&view, false);
        window.key(&view, Named::End);
        let last = window.focused(&view);
        assert!(
            offset(&mut window) > 50.0,
            "the last tab is brought into view"
        );
        window.point(&view, Point::new(100.0, 10.0));
        let delta = mouse::ScrollDelta::Pixels { x: 5000.0, y: 0.0 };
        let wheel = Event::Mouse(mouse::Event::WheelScrolled { delta });
        window.send(&view, &[wheel]);
        assert_eq!(offset(&mut window), 0.0, "it is scrolled away from");
        window.press(&view, Point::new(100.0, 150.0), mouse::Button::Right);
        assert!(window.open_menu().is_some());
        assert_eq!(offset(&mut window), 0.0, "{by_key}: it is open");
        if by_key {
            window.key(&view, Named::Escape);
        } else {
            window.press(&view, Point::new(5.0, 290.0), mouse::Button::Left);
        }
        assert!(window.open_menu().is_none());
        assert_eq!(window.focused(&view), last, "{by_key}");
        assert_eq!(offset(&mut window), 0.0, "{by_key}: it is closed");
    }
}

/// A bar that scrolls brings the tab that gets the focus into view, and the
/// current tab when that changes, also while another tab has the focus and is the
/// bar's one stop
#[test]
fn a_scrolling_bar_reveals_the_tab_with_the_focus_and_the_current_one() {
    use crate::switch_tests::{alone, key};
    use keyboard::key::Named;
    let names = ["Quayside", "Mastheads", "Keelsons", "Bowsprits", "Halyards"];
    let model = |current| -> &'static Model {
        let tab = |label: &str| Tab {
            label: label.into(),
            icon: widget::icon::from_name("computer-symbolic").handle(),
        };
        Box::leak(Box::new(Model {
            ids: (0..5).map(|n| Id::from(format!("section {n}"))).collect(),
            ..Model::new(names.map(tab).to_vec(), current)
        }))
    };
    let view = move |model: &'static Model| {
        let policy = Overflow::Scroll {
            minimum_viewport: 100.0,
        };
        strip(model, policy, |index| {
            (["0", "1", "2", "3", "4"][index], true)
        })
        .view(Level::Mild)
    };
    let (first, third) = (model(0), model(2));
    let places = places(first, Level::Preferred, &renderer());
    let in_view = |window: &mut crate::switch_tests::Window, tab: usize| {
        let mut position = ScrollPosition::default();
        window.operate(&mut position);
        let (start, end) = (places[tab].x, places[tab].x + places[tab].width);
        position.offset <= start + 0.5 && end <= position.offset + position.viewport + 0.5
    };
    let mut window = crate::switch_tests::Window::new(move || view(first));
    window.tab();
    for (named, to) in [
        (Named::ArrowRight, 1),
        (Named::ArrowRight, 2),
        (Named::End, 4),
        (Named::Home, 0),
        (Named::End, 4),
    ] {
        window.send(key(keyboard::Key::Named(named), alone(), false));
        assert!(in_view(&mut window, to), "{named:?} to {to}");
    }
    assert!(!in_view(&mut window, 2));
    window.show(move || view(third));
    assert_eq!(window.focused(), [true], "the last tab has the focus still");
    assert!(in_view(&mut window, 2));
}

/// Each tab is told to assistive technology by its name, also where the compact
/// bar shows its icon alone, and whether it is the current one; and a click of
/// assistive technology goes to it
#[cfg(feature = "a11y")]
#[test]
fn tabs_answer_assistive_technology() {
    use iced_accessibility::accesskit::{Action, ActionRequest, AriaCurrent, NodeId, TreeId};
    let renderer = renderer();
    let model = model();
    for level in [Level::Preferred, Level::Strong] {
        let bar = strip(&model, Overflow::Dropdown, index);
        let (mut element, mut tree, node) = laid_out(bar, level, &renderer, 2000.0, Tree::empty());
        let away = mouse::Cursor::Unavailable;
        let nodes = element
            .as_widget()
            .a11y_nodes(Layout::new(&node), &tree, away);
        let nodes: Vec<_> = nodes.root().iter().chain(nodes.children()).collect();
        let names: Vec<_> = nodes
            .iter()
            .filter_map(|node| node.node().label())
            .collect();
        assert_eq!(names, model.names, "{level:?}");
        let current = nodes.iter().map(|node| node.node().aria_current());
        let current: Vec<_> = current
            .map(|current| current == Some(AriaCurrent::True))
            .collect();
        assert_eq!(current, [true, false, false, false]);
        let request = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId::from(nodes[2].id().clone()),
            data: None,
        };
        let mut messages = Vec::new();
        element.as_widget_mut().update(
            &mut tree,
            &Event::A11y(model.ids[2].clone(), request),
            Layout::new(&node),
            away,
            &renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(2000.0, 100.0)),
        );
        assert_eq!(messages, [2]);
    }
}

/// The space between a tab's icon and its label is the tab kind's
#[test]
fn the_icon_text_gap_is_the_tab_kinds() {
    assert_eq!(Kind::Tab.gap(), 8.0);
}
