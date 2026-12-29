// SPDX-License-Identifier: GPL-3.0-only

//! The kit's slider: what the pointer, a finger, the keyboard and assistive
//! technology do to it, and what they do not.

use super::*;
use crate::window::fixture::Mounted;
use cosmic::iced::touch;
use cosmic::iced::{Length, mouse::ScrollDelta, window};
use cosmic::widget;
use std::cell::{Cell, RefCell};
use std::time::Instant;

/// An application with one slider, 40 pixels from the left and from the top of
/// its window, 226 wide: with the thumb of 26 its way is 200 long. It takes
/// each value as it is sent.
struct App {
    steps: Steps,
    value: Rc<Cell<i32>>,
    enabled: Rc<Cell<bool>>,
    sent: RefCell<Vec<i32>>,
    window: Mounted,
}

const AT: Point = Point::new(40.0, 40.0);
const WIDE: f32 = 226.0;
const WAY: f32 = 200.0;

impl App {
    fn new(range: RangeInclusive<i32>, step: u32, value: i32) -> Self {
        let mut app = Self {
            steps: Steps::new(range, step),
            value: Rc::new(Cell::new(value)),
            enabled: Rc::new(Cell::new(true)),
            sent: RefCell::default(),
            window: Mounted::new(Size::new(400.0, 200.0)),
        };
        app.with(|window, view| window.frame(view, Instant::now()));
        app
    }

    /// `act` done in the window, and what came of it taken in
    fn with(
        &mut self,
        act: impl FnOnce(&mut Mounted, &dyn Fn() -> Element<'static, i32>) -> Vec<i32>,
    ) -> Vec<i32> {
        let (steps, value, enabled) = (self.steps, self.value.clone(), self.enabled.clone());
        let view = move || {
            let on_value: OnValue<'static, i32> = Rc::new(|value| value);
            let value = value.get();
            let slider = Slider::new(
                steps,
                value,
                value.to_string(),
                enabled.get().then_some(on_value),
            );
            widget::container(widget::container(slider).width(Length::Fixed(WIDE)))
                .padding(AT.x)
                .into()
        };
        let sent = act(&mut self.window, &view);
        if let Some(last) = sent.last() {
            self.value.set(*last);
        }
        self.sent.borrow_mut().extend(&sent);
        sent
    }

    fn send(&mut self, event: Event) -> Vec<i32> {
        self.with(|window, view| window.send(view, &[event]))
    }

    fn point(&mut self, at: Point) -> Vec<i32> {
        self.with(|window, view| window.point(view, at))
    }

    fn down(&mut self) -> Vec<i32> {
        self.send(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )))
    }

    fn up(&mut self) -> Vec<i32> {
        self.send(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )))
    }

    fn key(&mut self, key: Named) -> Vec<i32> {
        self.with(|window, view| window.key(view, key))
    }

    /// The keyboard's focus is given to the slider.
    fn focus(&mut self) {
        let mut focused = None;
        self.with(|window, view| {
            focused = window.tab(view, false);
            Vec::new()
        });
        let bounds = Rectangle::new(AT, Size::new(WIDE, control_height()));
        assert_eq!(focused, Some(bounds));
    }

    fn focused(&mut self) -> bool {
        let mut focused = None;
        self.with(|window, view| {
            focused = window.focused(view);
            Vec::new()
        });
        focused.is_some()
    }
}

/// The point where the middle of the thumb is at a `share` of the way
fn at(share: f32) -> Point {
    Point::new(AT.x + 13.0 + WAY * share, AT.y + control_height() / 2.0)
}

const NOTHING: [i32; 0] = [];

// Every value is a whole number of steps from the first and no further than the
// range, whatever way it is reached; and a range that is none, or a step of
// nothing, is a slider still.
#[test]
fn every_value_is_one_of_the_steps() {
    let steps = Steps::new(-7..=20, 5);
    let all = [-7, -2, 3, 8, 13, 18];
    assert_eq!(steps.all().collect::<Vec<_>>(), all);
    for at in -100..=200 {
        let value = steps.at_share(at as f32 / 100.0);
        assert!(all.contains(&value), "{value}");
    }
    for from in -30..=40 {
        for by in [1, 2, 9, u32::MAX] {
            for value in [steps.up(from, by), steps.down(from, by)] {
                assert!(all.contains(&value), "{from} by {by}: {value}");
            }
        }
        assert!(all.contains(&steps.nearest(f64::from(from))));
    }
    for (steps, all) in [
        (Steps::new(3..=3, 1), vec![3]),
        (Steps::new(3..=5, 0), vec![3, 4, 5]),
        (Steps::new(3..=5, 9), vec![3]),
        #[expect(clippy::reversed_empty_ranges, reason = "a mistake that is met")]
        (Steps::new(5..=3, 1), vec![5]),
    ] {
        assert_eq!(steps.all().collect::<Vec<_>>(), all);
        assert_eq!(steps.up(all[0], 1), *all.get(1).unwrap_or(&all[0]));
        assert!(steps.share(all[0]) == 0.0);
    }
    let whole = Steps::new(i32::MIN..=i32::MAX, 1);
    assert_eq!(
        (whole.at_share(0.0), whole.at_share(1.0)),
        (i32::MIN, i32::MAX)
    );
}

// A value the application has that is between two steps goes to the next of
// them, up or down.
#[test]
fn a_value_between_two_steps_goes_to_the_next_one() {
    let steps = Steps::new(0..=20, 5);
    for value in [6, 9] {
        assert_eq!((steps.up(value, 1), steps.down(value, 1)), (10, 5));
    }
    assert_eq!((steps.up(5, 1), steps.down(5, 1)), (10, 0));
}

// Every key, at both ends and in the middle. A key that has no further to go
// sends nothing.
#[test]
fn each_key_goes_where_it_says() {
    use Named::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, End, Home, PageDown, PageUp};
    // Fifty steps of 2, so a page is five of them
    let cases = [
        (ArrowRight, 2, 52, 100),
        (ArrowUp, 2, 52, 100),
        (ArrowLeft, 0, 48, 98),
        (ArrowDown, 0, 48, 98),
        (PageUp, 10, 60, 100),
        (PageDown, 0, 40, 90),
        (Home, 0, 0, 0),
        (End, 100, 100, 100),
    ];
    for (key, first, middle, last) in cases {
        for (from, to) in [(0, first), (50, middle), (100, last)] {
            let mut app = App::new(0..=100, 2, from);
            app.focus();
            let sent = app.key(key);
            let moves = (from != to).then_some(to);
            assert_eq!(
                sent,
                moves.into_iter().collect::<Vec<_>>(),
                "{key:?} at {from}"
            );
        }
    }
    // Fewer than ten steps: a page is one
    let mut app = App::new(0..=4, 1, 0);
    app.focus();
    assert_eq!(app.key(PageUp), [1]);
}

// Without the focus no key is its own, and with it only those of a slider with
// no modifier are: every other goes on, for what is round it.
#[test]
fn a_key_that_is_not_its_own_goes_on() {
    let mut app = App::new(0..=10, 1, 5);
    assert_eq!(app.key(Named::ArrowRight), NOTHING);
    app.focus();
    assert_eq!(app.key(Named::Escape), NOTHING);
    assert_eq!(app.key(Named::Enter), NOTHING);
    let with_control = Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: keyboard::Key::Named(Named::ArrowRight),
        key: keyboard::Key::Named(Named::ArrowRight),
        modifiers: keyboard::Modifiers::CTRL,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        text: None,
        repeat: false,
    });
    assert_eq!(app.send(with_control), NOTHING);
    assert_eq!(app.key(Named::ArrowRight), [6]);
}

// The wheel over it is the page's: it changes nothing, with the focus and
// without, and scrolls what the slider is in.
#[test]
fn the_wheel_scrolls_the_page_and_changes_nothing() {
    let view = || -> Element<'static, i32> {
        let on_value: OnValue<'static, i32> = Rc::new(|value| value);
        let slider = Slider::new(Steps::new(0..=10, 1), 5, "5".to_owned(), Some(on_value));
        let page = widget::column::with_children(vec![
            slider.into(),
            widget::space().height(1000.0).into(),
        ]);
        widget::scrollable(page).into()
    };
    let mut window = Mounted::new(Size::new(300.0, 200.0));
    window.frame(&view, Instant::now());
    let bounds = window.tab(&view, false).expect("the slider has the focus");
    window.point(&view, bounds.center());
    let wheel = Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Lines { x: 0.0, y: -1.0 },
    });
    assert_eq!(window.send(&view, &[wheel]), NOTHING);
    assert_eq!(window.frame(&view, Instant::now()), NOTHING);
    let mut probe = Scrolled(0.0);
    window.operate(&view, &mut probe);
    assert!(probe.0 > 0.0, "the page has scrolled: {}", probe.0);
}

/// How far the first thing that scrolls is scrolled down
struct Scrolled(f32);

impl Operation for Scrolled {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        translation: cosmic::iced::Vector,
        _: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        self.0 = translation.y;
    }
}

// A press anywhere on it takes hold and goes there, and what holds it is
// followed outside the box, to an end and no further. It is let go where it is.
#[test]
fn a_press_takes_hold_and_a_drag_is_followed_outside_the_box() {
    let mut app = App::new(0..=10, 1, 5);
    app.point(at(0.2));
    assert_eq!(app.down(), [2]);
    assert_eq!(app.point(at(0.21)), NOTHING, "the same step");
    assert_eq!(app.point(at(0.4)), [4]);
    assert_eq!(
        app.point(at(0.7) + cosmic::iced::Vector::new(0.0, 150.0)),
        [7]
    );
    assert_eq!(app.point(Point::new(399.0, 199.0)), [10]);
    assert_eq!(app.point(Point::new(0.0, 0.0)), [0]);
    assert_eq!(app.point(at(0.3)), [3]);
    assert_eq!(app.up(), NOTHING);
    assert_eq!(app.point(at(0.9)), NOTHING, "it is let go");
    assert_eq!(app.value.get(), 3);
}

// A press beside it is not its own, and another button is none.
#[test]
fn a_press_that_is_not_on_it_does_nothing() {
    let mut app = App::new(0..=10, 1, 5);
    app.point(Point::new(20.0, 20.0));
    assert_eq!(app.down(), NOTHING);
    assert_eq!(app.point(at(0.2)), NOTHING);
    app.up();
    let right = mouse::Event::ButtonPressed(mouse::Button::Right);
    assert_eq!(app.send(Event::Mouse(right)), NOTHING);
    assert_eq!(app.point(at(0.9)), NOTHING);
}

// The first value is given back where what holds it is lost: the pointer leaves
// the window, a finger turns out to scroll the page, or Escape is pressed. What
// it does after that is nothing to the slider.
#[test]
fn a_press_that_is_lost_gives_the_first_value_back() {
    let mut app = App::new(0..=10, 1, 5);
    app.point(at(0.2));
    app.down();
    app.point(at(0.9));
    assert_eq!(app.key(Named::Escape), [5]);
    assert_eq!(app.point(at(0.3)), NOTHING);
    app.up();

    app.down();
    assert_eq!(app.value.get(), 3);
    assert_eq!(app.send(Event::Mouse(mouse::Event::CursorLeft)), [5]);
    app.up();

    let id = touch::Finger(1);
    let finger = |at| Event::Touch(touch::Event::FingerPressed { id, position: at });
    app.with(|window, view| window.point(view, at(0.8)));
    assert_eq!(app.send(finger(at(0.8))), [8]);
    let other = touch::Event::FingerLost {
        id: touch::Finger(2),
        position: at(0.8),
    };
    assert_eq!(app.send(Event::Touch(other)), NOTHING);
    let lost = touch::Event::FingerLost {
        id,
        position: at(0.8),
    };
    assert_eq!(app.send(Event::Touch(lost)), [5]);

    // The mouse that leaves the window ends a finger's hold too, as it ends a
    // finger's press of any control
    assert_eq!(app.send(finger(at(0.8))), [8]);
    assert_eq!(app.send(Event::Mouse(mouse::Event::CursorLeft)), [5]);
}

// Several events can come before the application's next view. The slider goes on
// from what it sent last, and sends nothing twice.
#[test]
fn several_events_in_one_view_go_on_from_one_another() {
    let mut app = App::new(0..=10, 1, 5);
    app.focus();
    let right = || {
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: keyboard::Key::Named(Named::ArrowRight),
            key: keyboard::Key::Named(Named::ArrowRight),
            modifiers: keyboard::Modifiers::default(),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            text: None,
            repeat: true,
        })
    };
    let sent = app.with(|window, view| window.send(view, &[right(), right(), right()]));
    assert_eq!(sent, [6, 7, 8]);
}

// Disabled, it does nothing and is no stop of the keyboard's. One that is
// disabled while it has the focus keeps it until it goes, and does nothing with
// a key; and what holds it lets go.
#[test]
fn a_disabled_slider_does_nothing() {
    let mut app = App::new(0..=10, 1, 5);
    app.focus();
    app.enabled.set(false);
    assert_eq!(app.key(Named::ArrowRight), NOTHING);
    assert!(app.focused());
    app.point(at(0.2));
    assert_eq!(app.down(), NOTHING);
    assert!(!app.focused(), "a press takes the focus");
    app.with(|window, view| {
        assert_eq!(window.tab(view, false), None);
        Vec::new()
    });
    app.up();
    app.enabled.set(true);
    app.down();
    app.enabled.set(false);
    app.send(Event::Window(
        window::Event::RedrawRequested(Instant::now()),
    ));
    app.enabled.set(true);
    assert_eq!(app.point(at(0.9)), NOTHING);
}

// The thumb is in the box at both ends, and its middle goes evenly between them.
#[test]
fn the_thumb_stays_in_the_box() {
    let bounds = Rectangle::new(AT, Size::new(WIDE, control_height()));
    for value in 0..=10 {
        let slider = Slider::<()>::new(Steps::new(0..=10, 1), value, String::new(), None);
        let thumb = slider.thumb(bounds);
        assert_eq!(thumb.center(), at(value as f32 / 10.0));
        assert!(thumb.x >= bounds.x && thumb.y >= bounds.y);
        assert!(thumb.x + thumb.width <= bounds.x + bounds.width + 0.01);
    }
}

// The rail is drawn from the one edge of the box to the other, whatever the
// value is, and nothing of it is outside.
#[test]
fn the_rail_reaches_from_edge_to_edge() {
    for value in [0, 5, 10] {
        let mut app = App::new(0..=10, 1, value);
        let mut drawn = Vec::new();
        app.with(|window, view| {
            drawn = window.drawn(view);
            Vec::new()
        });
        let along = (AT.y + control_height() / 2.0) as usize * 400;
        let line: Vec<_> = drawn.chunks(4).skip(along).take(400).collect();
        let ground = line[0];
        let is_drawn: Vec<usize> = (0..400).filter(|x| line[*x] != ground).collect();
        let ends = (is_drawn.first().copied(), is_drawn.last().copied());
        let last = (AT.x + WIDE) as usize - 1;
        assert_eq!(ends, (Some(AT.x as usize), Some(last)), "{value}");
    }
}

#[cfg(feature = "a11y")]
mod accessibility {
    use super::*;
    use cosmic::iced::advanced::Layout;
    use iced_accessibility::accesskit::{
        Action, ActionData, ActionRequest, Node, NodeId, Role, TreeId,
    };

    fn slider(value: i32, is_enabled: bool) -> Slider<'static, i32> {
        let on_value: OnValue<'static, i32> = Rc::new(|value| value);
        let steps = Steps::new(10..=30, 5);
        let said = format!("{value} percent");
        Slider::new(steps, value, said, is_enabled.then_some(on_value))
    }

    fn told(slider: &Slider<'static, i32>) -> Node {
        let node = layout::Node::new(Size::new(WIDE, 32.0));
        let tree = Tree::new(slider as &dyn Widget<i32, Theme, Renderer>);
        let nodes = slider.a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        nodes.root()[0].node().clone()
    }

    // Assistive technology is told a slider, its value in its words and as a
    // number, its ends and its step, and what it hears.
    #[test]
    fn it_says_its_value_and_its_ends() {
        let node = told(&slider(20, true));
        assert_eq!(node.role(), Role::Slider);
        assert_eq!(node.value(), Some("20 percent"));
        assert_eq!(node.numeric_value(), Some(20.0));
        assert_eq!(node.min_numeric_value(), Some(10.0));
        assert_eq!(node.max_numeric_value(), Some(30.0));
        assert_eq!(node.numeric_value_step(), Some(5.0));
        let actions = [Action::Increment, Action::Decrement, Action::SetValue];
        for action in actions {
            assert!(node.supports_action(action), "{action:?}");
        }
        let node = told(&slider(20, false));
        assert!(node.is_disabled());
        for action in actions {
            assert!(!node.supports_action(action), "{action:?}");
        }
    }

    // It hears "more", "less" and "set to", and takes the nearest value it has.
    #[test]
    fn it_does_what_it_is_asked() {
        let asks = |is_enabled, action, data| {
            let mut slider = slider(20, is_enabled);
            let mut tree = Tree::new(&slider as &dyn Widget<i32, Theme, Renderer>);
            let node = layout::Node::new(Size::new(WIDE, 32.0));
            let request = ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: NodeId(0),
                data,
            };
            let mut sent = Vec::new();
            slider.update(
                &mut tree,
                &Event::A11y(slider.id.clone(), request),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &crate::test_renderer::renderer(),
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Shell::new(&mut sent),
                &Rectangle::INFINITE,
            );
            sent
        };
        assert_eq!(asks(true, Action::Increment, None), [25]);
        assert_eq!(asks(true, Action::Decrement, None), [15]);
        let set_to = |value| Some(ActionData::NumericValue(value));
        assert_eq!(asks(true, Action::SetValue, set_to(28.0)), [30]);
        assert_eq!(asks(true, Action::SetValue, set_to(-4.0)), [10]);
        assert_eq!(asks(true, Action::SetValue, set_to(20.4)), NOTHING);
        assert_eq!(asks(true, Action::Click, None), NOTHING);
        assert_eq!(asks(false, Action::Increment, None), NOTHING);
    }
}
