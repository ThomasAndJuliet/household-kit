// SPDX-License-Identifier: GPL-3.0-only

//! What a button does when it is pressed: by the pointer, by a finger, by a
//! key and through assistive technology, in a window of the kit's with other
//! controls beside it. The rules are `press.rs`'s, which the switch's tests
//! hold line by line (`switch_tests.rs`); here is that a button goes by them,
//! and what is a button's own: its message, its looks, and its content.

use std::cell::Cell;
use std::rc::Rc;

use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, keyboard, mouse, touch};
use cosmic::{Element, Renderer, Theme, widget};

use crate::button::{Button, ButtonLook};
use crate::forward::InChild;
use crate::navigation_style::{NavigationButton, Prominence};
use crate::pressable::Pressable;
use crate::switch_tests::{Flip, Heard, Window, alone, enter, key, space};
use crate::toggler;

/// The window is 240 by 48; its buttons stand from the top left
const AWAY: Point = Point::new(236.0, 44.0);
const WIDE: f32 = 64.0;

fn button(name: &'static str, enabled: bool) -> Button<'static, Flip> {
    Button::secondary("Go")
        .width(Length::Fixed(WIDE))
        .on_press_maybe(enabled.then_some((name, true)))
}

/// The middle of the button that stands `n`th in a row of them
fn on(n: usize) -> Point {
    Point::new((n as f32 + 0.5) * WIDE, 16.0)
}

fn row(parts: Vec<Element<'static, Flip>>) -> Element<'static, Flip> {
    widget::row::with_children(parts).into()
}

fn two() -> Element<'static, Flip> {
    row(vec![
        button("pine", true).into(),
        button("elm", true).into(),
    ])
}

fn one(enabled: bool) -> Element<'static, Flip> {
    button("pine", enabled).into()
}

fn release(window: &mut Window) -> Heard {
    window.send(Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    )))
}

fn click(window: &mut Window, at: Point) -> Vec<Flip> {
    window.move_to(at);
    let mut sent = window.press().messages;
    sent.extend(release(window).messages);
    sent
}

fn enter_alone(window: &mut Window) -> Heard {
    window.send(key(enter(), alone(), false))
}

/// Finger `id` at `at`: down, and lifted
fn finger(id: u64, at: Point) -> [Event; 2] {
    let id = touch::Finger(id);
    [
        Event::Touch(touch::Event::FingerPressed { id, position: at }),
        Event::Touch(touch::Event::FingerLifted { id, position: at }),
    ]
}

/// The pointer presses a button where it goes down on it and comes up on it
#[test]
fn a_click_presses_the_button_under_it() {
    let mut window = Window::new(two);
    assert_eq!(click(&mut window, on(0)), [("pine", true)]);
    assert_eq!(click(&mut window, on(1)), [("elm", true)]);
    assert_eq!(click(&mut window, AWAY), []);
    window.move_to(on(0));
    assert!(window.press().captured);
    window.move_to(on(1));
    assert_eq!(release(&mut window).messages, [], "let go on another");
}

/// Enter on one button, then a click on one that comes after it: the click
/// is that one's, and is not lost
#[test]
fn a_click_after_enter_is_not_lost() {
    let mut window = Window::new(two);
    window.tab();
    assert_eq!(enter_alone(&mut window).messages, [("pine", true)]);
    assert_eq!(click(&mut window, on(1)), [("elm", true)]);
}

/// The same with a switch after it
#[test]
fn a_click_on_a_switch_after_enter_is_not_lost() {
    let mut window = Window::new(|| {
        row(vec![
            one(true),
            toggler(false).on_toggle(|on| ("switch", on)).into(),
        ])
    });
    window.tab();
    assert_eq!(enter_alone(&mut window).messages, [("pine", true)]);
    let on_the_switch = Point::new(WIDE + 26.0, 13.0);
    assert_eq!(click(&mut window, on_the_switch), [("switch", true)]);
}

/// A drag that began elsewhere and is let go on a button does nothing, also
/// after the button was pressed by a key
#[test]
fn a_drag_let_go_on_a_button_does_nothing() {
    let mut window = Window::new(two);
    window.tab();
    enter_alone(&mut window);
    window.move_to(AWAY);
    window.press();
    window.move_to(on(0));
    let heard = release(&mut window);
    assert!(heard.messages.is_empty() && !heard.captured);
}

/// Space presses the button that has the focus, as Enter does
#[test]
fn space_presses_it_as_enter_does() {
    for named in [space(), enter()] {
        let mut window = Window::new(two);
        let unfocused = window.send(key(named.clone(), alone(), false));
        assert!(unfocused.messages.is_empty() && !unfocused.captured);
        window.tab();
        let heard = window.send(key(named.clone(), alone(), false));
        assert_eq!(heard.messages, [("pine", true)], "{named:?}");
        assert!(heard.captured);
    }
}

/// A key that is held presses it once; its repeats are taken all the same
#[test]
fn a_held_key_presses_it_once() {
    let mut window = Window::new(two);
    window.tab();
    assert_eq!(enter_alone(&mut window).messages, [("pine", true)]);
    let held = window.send(key(enter(), alone(), true));
    assert!(held.messages.is_empty() && held.captured);
}

/// Enter with a modifier is another key, an application's shortcut perhaps,
/// and is passed on
#[test]
fn enter_with_a_modifier_is_passed_on() {
    for modifier in [
        keyboard::Modifiers::CTRL,
        keyboard::Modifiers::SHIFT,
        keyboard::Modifiers::ALT,
        keyboard::Modifiers::LOGO,
    ] {
        let mut window = Window::new(two);
        window.tab();
        let heard = window.send(key(enter(), modifier, false));
        assert!(heard.messages.is_empty(), "{modifier:?}");
        assert!(!heard.captured, "{modifier:?}");
    }
}

/// The pressed look is the pointer's: a button the pointer is over looks the
/// same before and after Enter, and another way while the pointer presses it
#[test]
fn a_key_has_no_pressed_look() {
    let mut window = Window::new(two);
    window.move_to(on(0));
    window.tab();
    let before = window.draw();
    enter_alone(&mut window);
    assert!(window.draw().rgba == before.rgba);
    let hovered = {
        let mut window = Window::new(two);
        window.move_to(on(0));
        window.draw()
    };
    assert!(window.press().frame, "a frame for the pressed look");
    let pressed = window.draw();
    assert!(pressed.rgba != hovered.rgba);
    assert!(release(&mut window).frame, "and one without it");
    assert!(window.draw().rgba == hovered.rgba);
}

/// A second finger that comes and goes leaves the first one's press
#[test]
fn a_second_finger_leaves_the_first_ones_press() {
    let mut window = Window::new(two);
    let [down, up] = finger(1, on(0));
    let [other_down, other_up] = finger(2, AWAY);
    window.send(down);
    assert!(window.send(other_down).messages.is_empty());
    assert!(window.send(other_up).messages.is_empty());
    assert_eq!(window.send(up).messages, [("pine", true)]);
}

/// A press that another control takes takes the focus from a button too
#[test]
fn a_press_on_another_control_drops_the_focus() {
    let mut window = Window::new(two);
    window.tab();
    window.tab();
    assert_eq!(window.focused(), [false, true]);
    window.move_to(on(0));
    assert!(window.press().captured, "the first button's");
    assert_eq!(window.focused(), [false, false]);
}

/// Tab goes from a button to a switch to a button, past one that is disabled
#[test]
fn tab_stops_at_every_control_that_can_be_pressed() {
    let mut window = Window::new(|| {
        row(vec![
            one(true),
            button("willow", false).into(),
            toggler(false).on_toggle(|on| ("switch", on)).into(),
            button("elm", true).width(Length::Fixed(40.0)).into(),
        ])
    });
    for (at, name) in ["pine", "switch", "elm"].into_iter().enumerate() {
        window.tab();
        let focused: Vec<_> = (0..3).map(|n| n == at).collect();
        assert_eq!(window.focused(), focused);
        let sent = window.send(key(space(), alone(), false)).messages;
        assert_eq!(sent, [(name, true)]);
    }
}

/// A button that is disabled by its own act keeps the keyboard's place: it
/// has the outline still, on its disabled paint; the key does nothing and
/// goes no further; and Tab goes on from it. Then it is no stop
#[test]
fn a_button_disabled_while_focused_keeps_the_place() {
    let view = |enabled| move || row(vec![one(enabled), button("elm", true).into()]);
    let mut window = Window::new(view(true));
    window.move_to(AWAY);
    window.tab();
    assert_eq!(enter_alone(&mut window).messages, [("pine", true)]);
    window.show(view(false));
    window.move_to(AWAY);
    assert_eq!(window.focused(), [true, false]);
    for repeat in [true, false] {
        let heard = window.send(key(enter(), alone(), repeat));
        assert!(heard.messages.is_empty() && heard.captured);
    }
    let focused = window.draw();
    let unfocused = Window::new(view(false)).draw();
    assert!(focused.rgba != unfocused.rgba, "the outline");
    window.tab();
    assert_eq!(window.focused(), [true], "the other alone is a stop");
    assert_eq!(enter_alone(&mut window).messages, [("elm", true)]);
}

/// A disabled button hears no pointer and no key, and a press begun on it
/// before it was disabled is over
#[test]
fn a_disabled_button_does_nothing() {
    let mut window = Window::new(|| one(false));
    assert!(window.focused().is_empty(), "no stop");
    assert!(!window.move_to(on(0)).frame, "no hovered look");
    assert!(!window.press().captured);
    assert!(release(&mut window).messages.is_empty());

    window.show(|| one(true));
    window.press();
    window.show(|| one(false));
    window.move_to(on(0));
    window.show(|| one(true));
    assert!(release(&mut window).messages.is_empty());
}

/// A content of the test's own: `size` large, red all over, and an overlay
/// of its own that takes every release while `covered` says so
struct Content {
    size: Size,
    covered: Rc<Cell<bool>>,
}

/// The overlay of [`Content`]: nothing to see, and it hears every event
struct Cover;

fn fill(renderer: &mut Renderer, bounds: Rectangle, [r, g, b]: [f32; 3]) {
    use cosmic::iced::advanced::Renderer as _;
    let quad = renderer::Quad {
        bounds,
        ..renderer::Quad::default()
    };
    renderer.fill_quad(quad, cosmic::iced::Color::from_rgb(r, g, b));
}

impl Widget<Flip, Theme, Renderer> for Content {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(self.size)
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        // As a widget that is drawn piece by piece does: only what shows
        if let Some(shown) = viewport.intersection(&layout.bounds()) {
            fill(renderer, shown, [1.0, 0.0, 0.0]);
        }
    }
    fn overlay<'b>(
        &'b mut self,
        _: &'b mut Tree,
        _: Layout<'b>,
        _: &Renderer,
        _: &Rectangle,
        _: Vector,
    ) -> Option<overlay::Element<'b, Flip, Theme, Renderer>> {
        (self.covered.get()).then(|| overlay::Element::new(Box::new(Cover)))
    }
}

impl overlay::Overlay<Flip, Theme, Renderer> for Cover {
    fn layout(&mut self, _: &Renderer, _: Size) -> layout::Node {
        layout::Node::new(Size::new(20.0, 10.0))
    }
    fn draw(
        &self,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
    ) {
    }
    fn update(
        &mut self,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Flip>,
    ) {
        if matches!(event, Event::Mouse(mouse::Event::ButtonReleased(_))) {
            shell.capture_event();
        }
    }
}

fn holding(size: Size, covered: &Rc<Cell<bool>>) -> impl Fn() -> Element<'static, Flip> + use<> {
    let covered = covered.clone();
    move || {
        let covered = covered.clone();
        let content = Element::new(Content { size, covered });
        Button::new(ButtonLook::Secondary, "Go")
            .leading(content)
            .width(Length::Fixed(WIDE))
            .on_press(("pine", true))
            .into()
    }
}

fn pixel(rgba: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = (y * 240 + x) * 4;
    [rgba[at], rgba[at + 1], rgba[at + 2]]
}

const RED: [u8; 3] = [255, 0, 0];

/// The content's own overlay is over the window, and takes the release: the press stands, with its
/// look while the pointer is over the button, and does nothing by itself.
/// The pointer goes down again somewhere, and it is over
#[test]
fn a_release_kept_by_an_overlay_leaves_a_press_that_does_nothing() {
    let covered = Rc::new(Cell::new(false));
    let mut window = Window::new(holding(Size::new(10.0, 10.0), &covered));
    window.move_to(on(0));
    let hovered = window.draw();
    window.press();
    let pressed = window.draw();
    covered.set(true);
    let kept = release(&mut window);
    assert!(kept.captured, "the overlay hears the window's events");
    assert!(kept.messages.is_empty());
    covered.set(false);
    assert!(window.draw().rgba == pressed.rgba, "it was not heard");
    window.move_to(AWAY);
    window.press();
    window.move_to(on(0));
    assert!(window.draw().rgba == hovered.rgba, "that press is over");
    assert!(release(&mut window).messages.is_empty());
}

/// The viewport a content is given is the part of the button's box that shows.
/// One that is larger and draws what its viewport shows is cut there, and
/// leaves the button the size it is
#[test]
fn a_content_is_given_the_buttons_box_as_its_viewport() {
    let covered = Rc::new(Cell::new(false));
    let mut window = Window::new(holding(Size::new(200.0, 40.0), &covered));
    let shot = window.draw();
    let red = |x, y| pixel(&shot.rgba, x, y) == RED;
    assert!(red(32, 16));
    for (x, y) in (0..240).flat_map(|x| (0..48).map(move |y| (x, y))) {
        assert!(!red(x, y) || (x < 64 && y < 32), "red at {x}, {y}");
    }
    window.move_to(Point::new(70.0, 16.0));
    assert!(!window.press().captured, "beside it");
}

/// An entry that is taken hold of and dragged
fn held() -> NavigationButton<'static, Flip> {
    let content = widget::Space::new().width(40.0).height(20.0);
    NavigationButton::new(content, Prominence::Prominent, false).on_press_down(("held", true))
}

/// An entry that is only taken hold of sends its message as the pointer goes
/// down on it. The release is the entry's too, so that two of them are no
/// double click on what lies under it. A key has nothing to do there, first
/// press or repeat, and goes on to the application, though the entry is a stop
#[test]
fn an_entry_that_is_only_taken_hold_of_takes_the_pointer_and_no_key() {
    let mut window = Window::new(|| held().into());
    window.move_to(Point::new(10.0, 10.0));
    let down = window.press();
    assert!(down.captured);
    assert_eq!(down.messages, [("held", true)]);
    let up = release(&mut window);
    assert!(up.messages.is_empty() && up.captured);
    window.tab();
    assert_eq!(window.focused(), [true]);
    for (named, repeat) in [(enter(), false), (enter(), true), (space(), false)] {
        let heard = window.send(key(named.clone(), alone(), repeat));
        assert!(heard.messages.is_empty(), "{named:?}, repeat {repeat}");
        assert!(!heard.captured, "{named:?}, repeat {repeat}");
    }
}

/// Told a press as well, it sends each message in its turn, and a key sends
/// the press's
#[test]
fn an_entry_can_be_taken_hold_of_and_pressed() {
    let mut window = Window::new(|| held().on_press(("pressed", true)).into());
    let sent = click(&mut window, Point::new(10.0, 10.0));
    assert_eq!(sent, [("held", true), ("pressed", true)]);
    window.tab();
    assert_eq!(enter_alone(&mut window).messages, [("pressed", true)]);
}

/// A tab of the test's own: a [`Pressable`] that acts at once, [`WIDE`] by 32
fn at_once(name: &'static str) -> Element<'static, Flip> {
    let words = widget::text("Reeds").into();
    let look = |state, theme: &Theme| crate::button::paint(LOOK, false, None, state, theme);
    Pressable::new(words, look)
        .width(Length::Fixed(WIDE))
        .height(Length::Fixed(32.0))
        .on_press_maybe(Some((name, true)))
        .at_once()
        .into()
}

const LOOK: ButtonLook = ButtonLook::Secondary;

/// What acts at once acts as the mouse goes down on it, and not once more as it
/// comes up, there or elsewhere. The release over it is its own. A finger acts
/// as it is lifted over it, as on any button, and not where it was lost to a
/// scroll or lifted elsewhere
#[test]
fn what_acts_at_once_acts_as_the_mouse_goes_down() {
    let view = || row(vec![at_once("reed"), button("elm", true).into()]);
    let mut window = Window::new(view);
    for let_go_on in [on(0), on(1), AWAY] {
        window.move_to(on(0));
        let down = window.press();
        assert_eq!(down.messages, [("reed", true)]);
        assert!(down.captured && down.frame, "taken, and the pressed look");
        window.move_to(let_go_on);
        let up = release(&mut window);
        assert_eq!(up.messages, [], "let go at {let_go_on:?}");
        assert_eq!(up.captured, let_go_on == on(0));
    }
    let [down, up] = finger(1, on(0));
    let [other_down, _] = finger(2, on(0));
    window.move_to(on(0));
    let heard = window.send(down.clone());
    assert_eq!(heard.messages, [], "a finger may be about to scroll");
    assert!(heard.captured && heard.frame, "taken, and the pressed look");
    assert_eq!(window.send(other_down).messages, [], "a second finger");
    assert_eq!(window.send(up.clone()).messages, [("reed", true)]);
    window.send(down.clone());
    let (id, position) = (touch::Finger(1), on(0));
    window.send(Event::Touch(touch::Event::FingerLost { id, position }));
    assert_eq!(window.send(up.clone()).messages, [], "it scrolled");
    window.send(down);
    let [_, away] = finger(1, AWAY);
    assert_eq!(window.send(away).messages, [], "lifted elsewhere");
}

/// By a key it is a button like any other: it is a stop, Space and Enter do
/// what the pointer does, once however long they are held, and a press drops
/// the focus
#[test]
fn what_acts_at_once_is_pressed_by_a_key_as_a_button_is() {
    let mut window = Window::new(|| at_once("reed"));
    for named in [space(), enter()] {
        window.tab();
        let heard = window.send(key(named.clone(), alone(), false));
        assert_eq!(heard.messages, [("reed", true)], "{named:?}");
        assert!(heard.captured);
        let held = window.send(key(named, alone(), true));
        assert!(held.messages.is_empty() && held.captured);
        window.move_to(on(0));
        window.press();
        release(&mut window);
        assert_eq!(window.focused(), [false]);
    }
}

/// What holds a button is told by the button's tree whether the mouse holds it,
/// also while the pointer is away from it. A finger on it does not hold it
#[test]
fn a_buttons_holder_is_told_while_the_mouse_holds_it() {
    let renderer = crate::test_renderer::renderer();
    let mut tab = at_once("reed");
    let mut tree = Tree::new(tab.as_widget());
    tree.diff(tab.as_widget_mut());
    let room = Rectangle::with_size(Size::new(240.0, 48.0));
    let limits = layout::Limits::new(Size::ZERO, room.size());
    let node = tab.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let mut held_after = |event: Event, at: Point| {
        tab.as_widget_mut().update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(at),
            &renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Shell::new(&mut Vec::new()),
            &room,
        );
        crate::pressable::is_held(&tree)
    };
    let mut mouse_after = |event, at| held_after(Event::Mouse(event), at);
    let left = mouse::Button::Left;
    assert!(!mouse_after(mouse::Event::ButtonPressed(left), AWAY));
    assert!(mouse_after(mouse::Event::ButtonPressed(left), on(0)));
    let moved = mouse::Event::CursorMoved { position: AWAY };
    assert!(mouse_after(moved, AWAY));
    assert!(!mouse_after(mouse::Event::ButtonReleased(left), AWAY));
    let [down, _] = finger(1, on(0));
    assert!(!held_after(down, on(0)), "a finger scrolls");
}

/// A row of the test's own that is a stop always, [`WIDE`] by 32
fn choice(name: &'static str, enabled: bool) -> Element<'static, Flip> {
    let words = widget::text("Reeds").into();
    let look = |state, theme: &Theme| crate::button::paint(LOOK, false, None, state, theme);
    Pressable::new(words, look)
        .width(Length::Fixed(WIDE))
        .height(Length::Fixed(32.0))
        .on_press_maybe(enabled.then_some((name, true)))
        .always_a_stop()
        .into()
}

/// What is a stop always is one though it is disabled: it has the focus and
/// the outline, takes Space and Enter and does nothing, and a press on it does
/// nothing and drops the focus. Tab goes on from it as from any other
#[test]
fn what_is_a_stop_always_is_one_though_disabled() {
    let mut window = Window::new(|| row(vec![choice("reed", false), choice("sedge", true)]));
    window.move_to(AWAY);
    let rest = window.draw();
    window.tab();
    assert_eq!(window.focused(), [true, false]);
    window.move_to(AWAY);
    assert!(window.draw().rgba != rest.rgba, "the outline");
    for named in [space(), enter()] {
        for repeat in [false, true] {
            let heard = window.send(key(named.clone(), alone(), repeat));
            assert!(heard.messages.is_empty() && heard.captured);
        }
    }
    window.tab();
    assert_eq!(window.focused(), [false, true]);
    assert_eq!(enter_alone(&mut window).messages, [("sedge", true)]);
    assert_eq!(click(&mut window, on(0)), []);
    assert_eq!(window.focused(), [false, false]);
}

/// A button whose content is a button: what the content takes does not press
/// the one round it, and Tab goes to the outer one and then to its content
#[test]
fn what_is_in_a_button_hears_first_and_is_a_stop_after_it() {
    let mut window = Window::new(|| {
        NavigationButton::new(button("inner", true), Prominence::Prominent, false)
            .on_press(("outer", true))
            .into()
    });
    assert_eq!(click(&mut window, on(0)), [("inner", true)]);
    let beside_the_content = Point::new(2.0, 2.0);
    assert_eq!(click(&mut window, beside_the_content), [("outer", true)]);
    for (focused, name) in [([true, false], "outer"), ([false, true], "inner")] {
        window.tab();
        assert_eq!(window.focused(), focused);
        assert_eq!(enter_alone(&mut window).messages, [(name, true)]);
    }
}

/// A frame is asked for what changed and for nothing else
#[test]
fn a_button_that_looks_as_it_did_asks_for_no_frame() {
    let mut window = Window::new(two);
    assert!(window.move_to(on(0)).frame, "the hovered look");
    let inside = on(0) + Vector::new(5.0, 3.0);
    assert!(!window.move_to(inside).frame, "a move inside it");
    assert!(!enter_alone(&mut window).frame, "a key without the focus");
}

/// Holds a button and knows by its layout whether there is a use for it
struct Holder {
    content: Element<'static, Flip>,
    useful: bool,
    offers: Rc<Cell<bool>>,
}

impl Widget<Flip, Theme, Renderer> for Holder {
    forward_widget!(Flip, Theme, Renderer; children, diff, size, draw, update, operate);
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.offers.set(self.useful);
        let content = self.content.as_widget_mut();
        content.layout_in(&mut tree.children, renderer, limits)
    }
}

/// A button that its holder offers only at times is disabled in between, and
/// forgets a press then. As the view is built again the holder has not laid it
/// out yet, and what it says then ends no press
#[test]
fn a_button_is_pressed_only_while_its_holder_offers_it() {
    let useful = Rc::new(Cell::new(true));
    let view = {
        let useful = useful.clone();
        move || {
            let offers = Rc::new(Cell::new(false));
            let offered = offers.clone();
            Element::new(Holder {
                content: button("pine", true)
                    .offered_while(move || offered.get())
                    .into(),
                useful: useful.get(),
                offers,
            })
        }
    };
    let mut window = Window::new(view);
    let at = Point::new(20.0, 16.0);
    assert_eq!(click(&mut window, at), [("pine", true)]);

    window.press();
    useful.set(false);
    window.move_to(at);
    useful.set(true);
    assert!(release(&mut window).messages.is_empty(), "forgotten");

    useful.set(false);
    assert!(click(&mut window, at).is_empty(), "disabled");
}

// ---------------------------------------------------------------------------
// Assistive technology

#[cfg(feature = "a11y")]
mod accessibility {
    use super::*;
    use crate::pressable::{Said, Standing};
    use crate::test_renderer::renderer;
    use iced_accessibility::A11yNode;
    use iced_accessibility::accesskit::{
        Action, ActionRequest, AriaCurrent, HasPopup, NodeId, Role, Toggled, TreeId,
    };

    /// `element` and its tree, laid out by hand, as the toolkit gives its
    /// nodes only in a build with a feature the kit does not turn on
    struct View {
        element: Element<'static, Flip>,
        tree: Tree,
        node: layout::Node,
    }

    impl View {
        fn new(element: impl Into<Element<'static, Flip>>) -> Self {
            let mut element = element.into();
            let mut tree = Tree::new(element.as_widget());
            tree.diff(element.as_widget_mut());
            let limits = layout::Limits::new(Size::ZERO, Size::new(240.0, 48.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            Self {
                element,
                tree,
                node,
            }
        }

        fn nodes(&self) -> Vec<A11yNode> {
            let nodes = self.element.as_widget().a11y_nodes(
                Layout::new(&self.node),
                &self.tree,
                mouse::Cursor::Unavailable,
            );
            (nodes.root().iter().chain(nodes.children()))
                .cloned()
                .collect()
        }

        /// The messages that come of `action` asked of the node `id`, and
        /// whether the request was taken
        fn ask(&mut self, action: Action, id: NodeId) -> (Vec<Flip>, bool) {
            let request = ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: id,
                data: None,
            };
            let mut messages = Vec::new();
            let mut shell = Shell::new(&mut messages);
            self.element.as_widget_mut().update(
                &mut self.tree,
                // As the toolkit names the widget of a node
                &Event::A11y(widget::Id::from(id.0), request),
                Layout::new(&self.node),
                mouse::Cursor::Unavailable,
                &renderer(),
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut shell,
                &Rectangle::with_size(Size::new(240.0, 48.0)),
            );
            let taken = shell.is_event_captured();
            (messages, taken)
        }
    }

    /// Every button of the window hears a click, and the one it names answers
    #[test]
    fn a_click_presses_the_button_it_names_alone() {
        let mut view = View::new(row(vec![
            one(true),
            button("willow", false).into(),
            button("elm", true).into(),
        ]));
        let ids: Vec<NodeId> = (view.nodes().iter())
            .filter(|node| node.node().role() == Role::Button)
            .map(|node| NodeId::from(node.id().clone()))
            .collect();
        assert_eq!(ids.len(), 3);
        for (id, wanted) in ids
            .into_iter()
            .zip([vec![("pine", true)], vec![], vec![("elm", true)]])
        {
            let taken = !wanted.is_empty();
            assert_eq!(view.ask(Action::Click, id), (wanted, taken));
            assert_eq!(view.ask(Action::Focus, id), (vec![], false));
        }
    }

    /// An entry that is only taken hold of offers no click, and passes one on
    #[test]
    fn a_click_is_not_for_an_entry_that_is_only_taken_hold_of() {
        let mut view = View::new(held());
        let node = view.nodes().remove(0);
        assert!(!node.node().supports_action(Action::Click));
        assert!(!node.node().is_disabled());
        let id = NodeId::from(node.id().clone());
        assert_eq!(view.ask(Action::Click, id), (vec![], false));
    }

    /// What acts at once offers a click, and does by it what the pointer does
    #[test]
    fn a_click_presses_what_acts_at_once() {
        let mut view = View::new(at_once("reed"));
        let node = view.nodes().remove(0);
        assert!(node.node().supports_action(Action::Click));
        let id = NodeId::from(node.id().clone());
        assert_eq!(view.ask(Action::Click, id), (vec![("reed", true)], true));
    }

    /// One that opens a list to choose from is a box with what is chosen for
    /// its value, and a click asks for the list
    #[test]
    fn what_shows_a_choice_is_a_box_with_a_value() {
        let look = |state, theme: &Theme| crate::button::paint(LOOK, false, None, state, theme);
        let shows = Pressable::new(widget::text("Reeds").into(), look)
            .on_press_maybe(Some(("reed", true)))
            .said(Said {
                standing: Standing::Shows("Reeds".into()),
                ..Said::default()
            });
        let view = View::new(shows);
        let node = view.nodes().remove(0);
        assert_eq!(node.node().role(), Role::ComboBox);
        assert_eq!(node.node().value(), Some("Reeds"));
        assert_eq!(node.node().has_popup(), Some(HasPopup::Listbox));
        assert!(node.node().supports_action(Action::Click));
    }

    /// The entry of a view hands on its words and its reason
    #[test]
    fn a_views_navigation_entry_says_its_name_and_why_it_is_disabled() {
        use crate::layout::Level;
        use crate::view::{Leaf, NavigationEntry};
        let entry = NavigationEntry::new("Tides", ("tides", true));
        let node = only(Leaf::view(&entry, Level::Preferred));
        assert_eq!(node.node().label(), Some("Tides"));
        assert_eq!(node.node().description(), None);
        let entry =
            NavigationEntry::new("Willow", ("willow", true)).disabled("Nothing here is changed");
        let node = only(Leaf::view(&entry, Level::Preferred));
        assert_eq!(node.node().label(), Some("Willow"));
        assert_eq!(node.node().description(), Some("Nothing here is changed"));
    }

    fn only(view: impl Into<Element<'static, Flip>>) -> A11yNode {
        let nodes = View::new(view).nodes();
        let [node] = &nodes[..] else {
            panic!("one node, not {nodes:?}")
        };
        node.clone()
    }

    /// One node: a button, its name, its box; its label adds none of its own
    #[test]
    fn a_button_is_one_node_with_its_name() {
        for enabled in [true, false] {
            let node = only(button("pine", enabled));
            let node = node.node();
            assert_eq!(node.role(), Role::Button);
            assert_eq!(node.label(), Some("Go"));
            assert_eq!(node.is_disabled(), !enabled);
            assert_eq!(node.supports_action(Action::Click), enabled);
            assert_eq!(node.toggled(), None, "it is neither on nor off");
            let bounds = node.bounds().expect("a box");
            assert_eq!((bounds.x1, bounds.y1), (f64::from(WIDE), 32.0));
        }
    }

    /// A button that is told whether it is chosen says so, either way
    #[test]
    fn a_button_that_can_be_chosen_says_whether_it_is() {
        for chosen in [false, true] {
            let node = only(button("pine", true).selected(chosen));
            assert_eq!(node.node().toggled(), Some(Toggled::from(chosen)));
        }
    }

    /// One of a few to choose from is a radio button, chosen or not, and is
    /// clicked as a button is
    #[test]
    fn one_of_a_few_to_choose_from_is_a_radio_button() {
        use crate::pressable::{Pressable, Said, Standing};
        for chosen in [false, true] {
            let look = move |state, theme: &Theme| {
                crate::button::paint(ButtonLook::Plain, chosen, None, state, theme)
            };
            let one = Pressable::new(widget::Space::new().into(), look)
                .on_press_maybe(Some(("pine", true)))
                .said(Said {
                    name: Some("Pine".into()),
                    standing: Standing::OneOf(chosen),
                    ..Said::default()
                });
            let mut view = View::new(one);
            let node = view.nodes().remove(0);
            assert_eq!(node.node().role(), Role::RadioButton);
            assert_eq!(node.node().toggled(), Some(Toggled::from(chosen)));
            let id = NodeId::from(node.id().clone());
            assert_eq!(view.ask(Action::Click, id), (vec![("pine", true)], true));
        }
    }

    /// A tickbox is off, on, or on for some of what it stands for
    #[test]
    fn a_tickbox_says_off_on_or_some() {
        use crate::pressable::Ticks;
        for (ticks, wanted) in [
            (Ticks::Off, Toggled::False),
            (Ticks::On, Toggled::True),
            (Ticks::Some, Toggled::Mixed),
        ] {
            let look = |state, theme: &Theme| crate::button::paint(LOOK, false, None, state, theme);
            let node = only(
                Pressable::new(widget::Space::new().into(), look).said(Said {
                    standing: Standing::Ticked(ticks),
                    ..Said::default()
                }),
            );
            assert_eq!(node.node().role(), Role::CheckBox);
            assert_eq!(node.node().toggled(), Some(wanted));
        }
    }

    /// A button with a name says its words no more, and a control in it is under it,
    /// where it can be come to
    #[test]
    fn a_control_in_a_named_button_is_told() {
        let content = row(vec![
            widget::text("Tides").into(),
            button("inner", true).into(),
        ]);
        let outer = NavigationButton::new(content, Prominence::NonProminent, false)
            .name("Tides")
            .on_press(("outer", true));
        let nodes = View::new(outer).nodes();
        let names: Vec<_> = nodes.iter().map(|node| node.node().label()).collect();
        assert_eq!(names, [Some("Tides"), Some("Go")]);
        let inner = NodeId::from(nodes[1].id().clone());
        assert_eq!(nodes[0].node().children(), [inner]);
    }

    /// A button that opens a menu says whether the menu is open, and any other
    /// says nothing of one
    #[test]
    fn a_button_that_opens_a_menu_says_whether_it_is_open() {
        use crate::pressable::MenuOpen;
        struct Tell(bool);
        impl Operation for Tell {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn custom(
                &mut self,
                _: Option<&widget::Id>,
                _: Rectangle,
                state: &mut dyn std::any::Any,
            ) {
                if let Some(menu) = state.downcast_mut::<MenuOpen>() {
                    menu.0 = Some(self.0);
                }
            }
        }
        let mut view = View::new(button("pine", true));
        assert_eq!(view.nodes()[0].node().is_expanded(), None);
        for open in [true, false] {
            view.element.as_widget_mut().operate(
                &mut view.tree,
                Layout::new(&view.node),
                &renderer(),
                &mut Tell(open),
            );
            assert_eq!(view.nodes()[0].node().is_expanded(), Some(open));
        }
    }

    /// A navigation entry says whether it is the current one, and why it
    /// cannot be pressed; one that is given no name is named by its words,
    /// which are under it
    #[test]
    fn a_navigation_entry_says_whether_it_is_current_and_why_it_is_disabled() {
        let entry = |current| {
            NavigationButton::new(widget::text("Tides"), Prominence::NonProminent, current)
        };
        for current in [false, true] {
            let node = only(entry(current).name("Tides").on_press(("tides", true)));
            assert_eq!(node.node().label(), Some("Tides"));
            let said = node.node().aria_current();
            let wanted = if current {
                AriaCurrent::True
            } else {
                AriaCurrent::False
            };
            assert_eq!(said, Some(wanted));
        }
        let node = only(entry(false).name("Tides").reason("Nothing here is changed"));
        assert!(node.node().is_disabled());
        assert_eq!(node.node().description(), Some("Nothing here is changed"));

        let nodes = View::new(entry(false).on_press(("tides", true))).nodes();
        assert_eq!(nodes.len(), 2, "the entry, and its words");
        assert_eq!(nodes[0].node().role(), Role::Button);
        assert_eq!(nodes[0].node().label(), None);
    }
}
