// SPDX-License-Identifier: GPL-3.0-only

//! The kit's own slider: a rail with a thumb on it, which stands where a value
//! is between two ends. It is the widget; an application writes the part of a
//! view that has it ([`view::Slider`](crate::view::Slider)), which shows the
//! value in words beside it.
//!
//! libcosmic's slider cannot have the keyboard's focus, and changes its value
//! by Up and Down, and by the wheel with Control, wherever the pointer happens
//! to rest on it. This one is drawn as that one is, from the theme's own style.
//!
//! # What it does
//!
//! | What happens | What it does |
//! |---|---|
//! | the left button or a finger goes down on it | it takes hold, and goes there |
//! | what holds it moves, wherever it is | it follows, to an end and no further |
//! | what holds it comes up | it lets go |
//! | that finger is lost, the pointer leaves the window, or Escape, while it is held | it lets go, and puts back the value it began with |
//! | Right or Up, with the focus and no modifier | one step up; Left or Down, one down |
//! | Page Up and Page Down | a tenth of the way, in whole steps and at least one |
//! | Home and End | to the ends |
//! | any other key, and the wheel | they are not its own, and go on |
//! | assistive technology asks for more, for less, or for a value | as a step, or to the step nearest the value |
//!
//! Each key it uses is taken, also where there is no further to go, and a key
//! that is held goes on at every repeat.
//!
//! **It does not move itself.** It sends the message for a value, the
//! application takes it, and the next view gives the slider that value. It sends
//! a value that is not the one it was given, and none twice: within one view it
//! goes by what it sent last, as several events can come before the next one.
//!
//! **Disabled**, it does nothing. If it has the focus as that happens it keeps
//! it, so that nobody who works by the keyboard loses their place; it is a stop
//! until the focus has left it.
//!
//! **What it is held by** ([`Pointer`]) is the rule every control of the kit's
//! is pressed by. `press.rs`, which is to say it once, is on a branch this one
//! does not have; it is here in the one type, to be exchanged for that one.

use crate::frames::{self, Kind};
use crate::keyboard_target::{self, TargetState};
use crate::spacing::{control_height, toggle_height};
use crate::view::measures;
use cosmic::iced::advanced::widget::operation::Focusable as _;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer,
};
use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::widget::slider::{Catalog, HandleShape, Status};
use cosmic::iced::{Background, Border, Event, Length, Point, Rectangle, Size, touch};
use cosmic::{Element, Renderer, Theme};
use std::ops::RangeInclusive;
use std::rc::Rc;

/// The values a slider can have: the first, and each a step on from the one
/// before it, as far as the range goes. They are whole numbers, so that each
/// is exactly one of them however it was reached; an application whose setting
/// is a fraction counts in the smallest part it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Steps {
    first: i32,
    /// At least 1
    step: u32,
    /// How many steps the last value is from the first
    count: u32,
}

impl Steps {
    /// The values of `range` that are whole steps from its start. A step of
    /// nothing is a step of 1, and a range that ends before it starts has its
    /// start alone.
    pub(crate) fn new(range: RangeInclusive<i32>, step: u32) -> Self {
        let (first, end) = range.into_inner();
        let step = step.max(1);
        let long = if end > first { end.abs_diff(first) } else { 0 };
        Self {
            first,
            step,
            count: long / step,
        }
    }

    /// The value `at` steps from the first, or the last
    fn value(self, at: u32) -> i32 {
        let along = i64::from(self.step) * i64::from(at.min(self.count));
        i32::try_from(i64::from(self.first) + along).unwrap_or(i32::MAX)
    }

    fn last(self) -> i32 {
        self.value(self.count)
    }

    /// Every value, in order
    pub(crate) fn all(self) -> impl Iterator<Item = i32> {
        (0..=self.count).map(move |at| self.value(at))
    }

    /// How far `value` is from the first, in steps: no less than none, and no
    /// more than there are
    fn along(self, value: f64) -> f64 {
        let along = (value - f64::from(self.first)) / f64::from(self.step);
        along.clamp(0.0, f64::from(self.count))
    }

    /// The value nearest to `value`, which assistive technology alone asks for
    #[cfg(any(feature = "a11y", test))]
    fn nearest(self, value: f64) -> i32 {
        self.value(self.along(value).round() as u32)
    }

    /// Where `value` is between the ends, from 0 to 1
    fn share(self, value: i32) -> f32 {
        let along = self.along(f64::from(value)) / f64::from(self.count.max(1));
        along as f32
    }

    /// The value nearest to a `share` of the way: an end for one that is not
    /// between 0 and 1
    fn at_share(self, share: f32) -> i32 {
        let along = f64::from(share) * f64::from(self.count);
        self.value(along.round() as u32)
    }

    /// The value `by` steps up from `value`. One that is between two steps
    /// goes to the next of them first.
    fn up(self, value: i32, by: u32) -> i32 {
        let below = self.along(f64::from(value)).floor() as u32;
        self.value(below.saturating_add(by))
    }

    /// The value `by` steps down from `value`, likewise
    fn down(self, value: i32, by: u32) -> i32 {
        let above = self.along(f64::from(value)).ceil() as u32;
        self.value(above.saturating_sub(by))
    }

    /// A tenth of the way, in steps
    fn page(self) -> u32 {
        (self.count / 10).max(1)
    }

    /// Where `key` takes `value`: none for a key that is no slider's
    fn by_key(self, key: Named, value: i32) -> Option<i32> {
        Some(match key {
            Named::ArrowRight | Named::ArrowUp => self.up(value, 1),
            Named::ArrowLeft | Named::ArrowDown => self.down(value, 1),
            Named::PageUp => self.up(value, self.page()),
            Named::PageDown => self.down(value, self.page()),
            Named::Home => self.first,
            Named::End => self.last(),
            _ => return None,
        })
    }
}

/// What holds a slider: the mouse, or one finger. It is let go by what took
/// hold, and by nothing else that goes down or comes up; the same one going
/// down again has come up (`press.rs`, the module's documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pointer {
    /// The mouse's left button
    Mouse,
    Finger(touch::Finger),
}

impl Pointer {
    /// The pointer that goes down in `event`, wherever it is
    fn down(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerPressed { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// Whether this one comes up in `event`
    fn comes_up(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => self == Self::Mouse,
            Event::Touch(touch::Event::FingerLifted { id, .. }) => self == Self::Finger(*id),
            _ => false,
        }
    }

    /// Whether this one is gone in `event` without coming up
    fn is_lost(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => self == Self::Mouse,
            Event::Touch(touch::Event::FingerLost { id, .. }) => self == Self::Finger(*id),
            _ => false,
        }
    }

    /// Whether this one moves in `event`
    fn moves(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => self == Self::Mouse,
            Event::Touch(touch::Event::FingerMoved { id, .. }) => self == Self::Finger(*id),
            _ => false,
        }
    }
}

/// What makes the message for a value.
pub(crate) type OnValue<'a, Message> = Rc<dyn Fn(i32) -> Message + 'a>;

/// The rail and its thumb (the module's documentation).
pub(crate) struct Slider<'a, Message> {
    id: Id,
    steps: Steps,
    /// The value it was given, and then what it sent last
    value: i32,
    /// The value it was given, in words
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    said: String,
    /// None is a slider that is disabled.
    on_value: Option<OnValue<'a, Message>>,
}

/// What a slider remembers from one view to the next
#[derive(Default)]
struct State {
    held: Option<Held>,
    focus: TargetState,
    /// Whether the pointer was over it as last heard, for the frame that a
    /// change of it needs
    hovered: bool,
}

/// What holds a slider, and the value it had as that took hold
#[derive(Clone, Copy)]
struct Held {
    by: Pointer,
    began: i32,
}

impl<'a, Message> Slider<'a, Message> {
    /// A slider at `value`, which is `said` in words
    pub(crate) fn new(
        steps: Steps,
        value: i32,
        said: String,
        on_value: Option<OnValue<'a, Message>>,
    ) -> Self {
        Self {
            // The toolkit keeps an unnamed widget's identity while it stands
            id: Id::unique(),
            steps,
            value,
            said,
            on_value,
        }
    }

    fn is_enabled(&self) -> bool {
        self.on_value.is_some()
    }

    /// Asks for `value`, unless it has it already
    fn ask(&mut self, value: i32, shell: &mut Shell<'_, Message>) {
        if value == self.value {
            return;
        }
        if let Some(on_value) = &self.on_value {
            shell.publish(on_value(value));
            self.value = value;
            frames::redraw(shell, Kind::Change);
        }
    }

    /// The value where a pointer at `at` takes the thumb, in a box of `bounds`
    fn value_at(&self, at: Point, bounds: Rectangle) -> i32 {
        let thumb = thumb_side(bounds);
        let way = bounds.width - thumb;
        if way <= 0.0 {
            return self.value;
        }
        self.steps.at_share((at.x - bounds.x - thumb / 2.0) / way)
    }

    /// The box of the thumb. It is in the slider's box at both ends.
    fn thumb(&self, bounds: Rectangle) -> Rectangle {
        let side = thumb_side(bounds);
        Rectangle {
            x: bounds.x + (bounds.width - side) * self.steps.share(self.value),
            y: bounds.center_y() - side / 2.0,
            width: side,
            height: side,
        }
    }

    /// What assistive technology asks of this slider in `event`
    #[cfg(feature = "a11y")]
    fn asked_for(&self, event: &Event) -> Option<i32> {
        use iced_accessibility::accesskit::{Action, ActionData};
        let Event::A11y(id, request) = event else {
            return None;
        };
        if *id != self.id {
            return None;
        }
        match (request.action, &request.data) {
            (Action::Increment, _) => Some(self.steps.up(self.value, 1)),
            (Action::Decrement, _) => Some(self.steps.down(self.value, 1)),
            (Action::SetValue, Some(ActionData::NumericValue(value))) => {
                Some(self.steps.nearest(*value))
            }
            _ => None,
        }
    }

    /// Without the feature the toolkit sends no such event
    #[cfg(not(feature = "a11y"))]
    fn asked_for(&self, _: &Event) -> Option<i32> {
        None
    }
}

/// The side of the thumb: a toggle high, as COSMIC's is at its size of text
fn thumb_side(bounds: Rectangle) -> f32 {
    toggle_height().min(bounds.width).min(bounds.height)
}

/// The key that goes down in `event` with no modifier
fn key_of(event: &Event) -> Option<Named> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key),
            modifiers,
            ..
        }) if modifiers.is_empty() => Some(*key),
        _ => None,
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Slider<'_, Message> {
    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut Tree) {
        if !self.is_enabled() {
            tree.state.downcast_mut::<State>().held = None;
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    /// As wide as it is given, and as a label's floor where nothing says
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let own = Size::new(measures::LABEL.pixels(), control_height());
        layout::Node::new(limits.resolve(Length::Fill, Length::Shrink, own))
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let focus = &mut tree.state.downcast_mut::<State>().focus;
        if self.is_enabled() || focus.is_focused() {
            operation.focusable(Some(&self.id), layout.bounds(), focus);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);
        // Another widget may have taken the event. Then it is not the slider's
        // to act on; what it says of the pointer and the window is as true as
        // ever
        let free = !shell.is_event_captured();
        state.focus.hear(event);

        if let Some(pointer) = Pointer::down(event) {
            state.focus.unfocus();
            if self.is_enabled() && state.held.is_none_or(|held| held.by == pointer) {
                state.held = (over && free).then_some(Held {
                    by: pointer,
                    began: self.value,
                });
                if state.held.is_some() {
                    if let Some(at) = cursor.position() {
                        self.ask(self.value_at(at, bounds), shell);
                    }
                    shell.capture_event();
                }
            }
        } else if let Some(held) = state.held {
            let gives_up = free && key_of(event) == Some(Named::Escape);
            if held.by.comes_up(event) {
                state.held = None;
                shell.capture_event();
            } else if gives_up || held.by.is_lost(event) {
                state.held = None;
                self.ask(held.began, shell);
                if gives_up {
                    shell.capture_event();
                }
            } else if held.by.moves(event) {
                // Outside what scrolls it the pointer is said to be over
                // something else; it is followed there too
                if let Some(at) = cursor.land().position() {
                    self.ask(self.value_at(at, bounds), shell);
                }
                shell.capture_event();
            }
        } else if self.is_enabled() && free {
            let by_key = (key_of(event).filter(|_| state.focus.is_focused()))
                .and_then(|key| self.steps.by_key(key, self.value));
            if let Some(value) = by_key.or_else(|| self.asked_for(event)) {
                self.ask(value, shell);
                shell.capture_event();
            }
        }

        let new_hover = self.is_enabled() && over != state.hovered;
        state.hovered = over;
        let new_outline = state.focus.take_redraw();
        if new_hover || new_outline {
            frames::redraw(shell, Kind::Change);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().held.is_some() {
            mouse::Interaction::Grabbing
        } else if self.is_enabled() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }

    /// The rail, the part of it up to the thumb in the accent, and the thumb,
    /// all by the theme's style for a slider. Disabled they are at half their
    /// strength, as a switch is
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let status = if state.held.is_some() {
            Status::Dragged
        } else if self.is_enabled() && cursor.is_over(bounds) {
            Status::Hovered
        } else {
            Status::Active
        };
        let look = Catalog::style(theme, &<Theme as Catalog>::default(), status);
        let strength = if self.is_enabled() { 1.0 } else { 0.5 };
        let mut fill = |bounds: Rectangle, border: Border, colour: Background| {
            let border = Border {
                color: border.color.scale_alpha(strength),
                ..border
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border,
                    snap: true,
                    ..renderer::Quad::default()
                },
                colour.scale_alpha(strength),
            );
        };
        // The rail reaches from the middle of the thumb at one end to its
        // middle at the other
        let thumb = self.thumb(bounds);
        let ends = thumb.width / 2.0;
        let high = look.rail.width.min(bounds.height);
        let rail = |from: f32, to: f32| Rectangle {
            x: from,
            y: bounds.center_y() - high / 2.0,
            width: to - from,
            height: high,
        };
        let (from, to) = (bounds.x + ends, bounds.x + bounds.width - ends);
        let (before, after) = look.rail.backgrounds;
        fill(rail(from, thumb.center_x()), look.rail.border, before);
        fill(rail(thumb.center_x(), to), look.rail.border, after);
        let radius = match look.handle.shape {
            HandleShape::Rectangle { border_radius, .. } => border_radius,
            HandleShape::Circle { .. } => ends.into(),
        };
        let border = Border {
            radius,
            width: look.handle.border_width,
            color: look.handle.border_color,
        };
        fill(thumb, border, look.handle.background);
        if state.focus.shows() {
            let solid = match look.handle.background {
                Background::Color(colour) if self.is_enabled() => Some(colour),
                _ => None,
            };
            keyboard_target::draw_outline(renderer, thumb, radius, solid, theme);
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Action, Node, Rect, Role};
        let bounds = layout.bounds();
        let mut node = Node::new(Role::Slider);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_min_numeric_value(f64::from(self.steps.first));
        node.set_max_numeric_value(f64::from(self.steps.last()));
        node.set_numeric_value_step(f64::from(self.steps.step));
        node.set_numeric_value(f64::from(self.value));
        node.set_value(self.said.clone());
        if self.is_enabled() {
            for action in [Action::Increment, Action::Decrement, Action::SetValue] {
                node.add_action(action);
            }
        } else {
            node.set_disabled();
        }
        iced_accessibility::A11yTree::leaf(node, self.id.clone())
    }
}

impl<'a, Message: 'a> From<Slider<'a, Message>> for Element<'a, Message> {
    fn from(slider: Slider<'a, Message>) -> Self {
        Element::new(slider)
    }
}

#[cfg(test)]
#[path = "slider_tests.rs"]
mod tests;
