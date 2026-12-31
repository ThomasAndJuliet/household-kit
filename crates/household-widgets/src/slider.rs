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
//! | the left button goes down on it | it takes hold, and goes there |
//! | a finger goes down on it | it takes hold, and stays where it is |
//! | that finger moves, more across than down | it goes there, and the finger is the slider's until it comes up |
//! | that finger moves, more down than across | it lets go: the finger scrolls the page, and the value is as it was |
//! | that finger comes up without having moved | it goes to where the finger went down, and lets go |
//! | what holds it moves, wherever it is | it follows, to an end and no further |
//! | what holds it comes up | it lets go |
//! | that finger is lost, the mouse that holds it leaves the window, or Escape, while it is held | it lets go, and puts back the value it began with |
//! | Right or Up, with the focus and no modifier | one step up; Left or Down, one down |
//! | Page Up and Page Down | a tenth of the way, in whole steps and at least one |
//! | Home and End | to the ends |
//! | one of these keys while it is held | nothing |
//! | any other key, and the wheel | they are not its own, and go on |
//! | assistive technology asks for more, for less, or for a value | as a step, or to the step nearest the value |
//!
//! Each key it uses is taken, also where there is no further to go, and a key
//! that is held goes on at every repeat.
//!
//! **A finger is the page's as well.** In a narrow room a slider is as wide as
//! its row, so a finger that scrolls the page often goes down on one. Which it
//! is shows once it is [`DECIDES`] from where it went down. The slider takes
//! the press, as every button does: a press that nobody takes scrolls from its
//! first pixel. A move that lets the finger go it leaves to what scrolls, which
//! goes with the finger from that one on.
//!
//! **A value that is none of its steps** is the application's to give: one
//! between two steps, or past an end (a file of an older version). Its first
//! step goes to the nearest one that way, which past an end is that end.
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
//! **What it is held by** ([`Pointer`]) is the mouse or one finger, by the rule
//! that every control of the kit's is pressed by (`press.rs`).

use crate::frames::{self, Kind};
use crate::keyboard_target::{self, TargetState};
use crate::press::{IsControl, Pointer};
use crate::spacing::{control_height, toggle_height};
use crate::text_style::TextStyle;
use crate::view::{Measure, measures};
use cosmic::iced::advanced::text::{self, Renderer as _};
use cosmic::iced::advanced::widget::operation::Focusable as _;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer,
};
use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::widget::slider::{Catalog, HandleShape, Status};
use cosmic::iced::{Background, Border, Event, Length, Point, Rectangle, Size};
use cosmic::{Element, Renderer, Theme};
use std::ops::RangeInclusive;
use std::rc::Rc;

/// How long a rail prefers to be: a label's floor.
pub(crate) const PREFERRED_RAIL: Measure = measures::LABEL;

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

    /// Whether they are more than a rail of the length it prefers can be set to
    /// by pointing: then two fall on one place of it
    pub(crate) fn outnumber_the_rail(self) -> bool {
        self.count as f32 > PREFERRED_RAIL.pixels()
    }

    /// The first and the last
    pub(crate) fn ends(self) -> [i32; 2] {
        [self.first, self.last()]
    }

    /// How many steps there are from the first to the last
    pub(crate) fn count(self) -> u32 {
        self.count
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

    /// The value nearest to `value`, which assistive technology alone asks for;
    /// none for what is no number
    #[cfg(any(feature = "a11y", test))]
    fn nearest(self, value: f64) -> Option<i32> {
        (value.is_finite()).then(|| self.value(self.along(value).round() as u32))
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

    /// The value `by` steps up from `value`. One that is between two steps, or
    /// under the first, goes to the next of them first.
    fn up(self, value: i32, by: u32) -> i32 {
        let below = self.away(value).div_euclid(i64::from(self.step));
        self.value_at_step(below.max(-1) + i64::from(by))
    }

    /// The value `by` steps down from `value`, likewise
    fn down(self, value: i32, by: u32) -> i32 {
        let above = -(-self.away(value)).div_euclid(i64::from(self.step));
        self.value_at_step(above.min(i64::from(self.count) + 1) - i64::from(by))
    }

    /// How far `value` is from the first, which it may be under
    fn away(self, value: i32) -> i64 {
        i64::from(value) - i64::from(self.first)
    }

    /// The value `at` steps from the first, or the end it is past
    fn value_at_step(self, at: i64) -> i32 {
        self.value(u32::try_from(at.max(0)).unwrap_or(self.count))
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

/// How far a finger goes before it is the slider's or the page's. It is the
/// distance at which the toolkit's scrollable takes a finger whose press was
/// taken by what it is on (`DRAG_DEADBAND_DISTANCE`, which it does not give
/// out), so that both decide at one move.
const DECIDES: f32 = 10.0;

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
    /// What it is called, where the view says it (`view::Leaf::view_beside`)
    called: Option<Rc<str>>,
    /// Why it is disabled, or what stands under it in a form
    description: Option<String>,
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
    /// Where a finger went down, until its first move says whether it is the
    /// slider's or the page's (the module's documentation)
    undecided: Option<Point>,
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
            called: None,
            description: None,
            on_value,
        }
    }

    /// Called `name`, or nothing
    pub(crate) fn called(mut self, name: Option<Rc<str>>) -> Self {
        self.called = name;
        self
    }

    /// What assistive technology says of it after its name: why it is disabled, or what
    /// stands under it in a form
    pub(crate) fn described(mut self, description: Option<String>) -> Self {
        self.description = description;
        self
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
            (Action::SetValue, Some(ActionData::NumericValue(value))) => self.steps.nearest(*value),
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

    /// As wide as it is given, and as it prefers where nothing says ([`PREFERRED_RAIL`])
    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let own = Size::new(PREFERRED_RAIL.pixels(), control_height());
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
        let mut is = IsControl::that(self.is_enabled());
        operation.custom(Some(&self.id), layout.bounds(), &mut is);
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
                state.held = None;
                if over
                    && free
                    && let Some(at) = cursor.position()
                {
                    let is_finger = matches!(pointer, Pointer::Finger(_));
                    state.held = Some(Held {
                        by: pointer,
                        began: self.value,
                        undecided: is_finger.then_some(at),
                    });
                    if !is_finger {
                        self.ask(self.value_at(at, bounds), shell);
                    }
                    shell.capture_event();
                }
            }
        } else if let Some(held) = &mut state.held {
            let key = key_of(event).filter(|_| free);
            let gives_up = key == Some(Named::Escape);
            if Pointer::up(event) == Some(held.by) {
                if let Some(at) = held.undecided {
                    self.ask(self.value_at(at, bounds), shell);
                }
                state.held = None;
                shell.capture_event();
            } else if gives_up || held.by.is_lost(event) {
                self.ask(held.began, shell);
                state.held = None;
                if gives_up {
                    shell.capture_event();
                }
            } else if held.by.moves(event) {
                // Outside what scrolls it the pointer is said to be over
                // something else; it is followed there too
                let at = cursor.land().position();
                match (held.undecided, at) {
                    (Some(from), Some(at)) if from.distance(at) < DECIDES => {}
                    (Some(from), Some(at)) if (at.x - from.x).abs() <= (at.y - from.y).abs() => {
                        state.held = None;
                    }
                    (_, at) => {
                        held.undecided = None;
                        if let Some(at) = at {
                            self.ask(self.value_at(at, bounds), shell);
                        }
                        shell.capture_event();
                    }
                }
            } else if key.is_some_and(|key| self.steps.by_key(key, self.value).is_some()) {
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
        // The rail is as wide as the slider, so that it stands in line with
        // what is above and below it. The thumb stays inside: at an end its edge
        // is the rail's edge.
        let thumb = self.thumb(bounds);
        let high = look.rail.width.min(bounds.height);
        let rail = |from: f32, to: f32| Rectangle {
            x: from,
            y: bounds.center_y() - high / 2.0,
            width: to - from,
            height: high,
        };
        let (from, to) = (bounds.x, bounds.x + bounds.width);
        let (before, after) = look.rail.backgrounds;
        fill(rail(from, thumb.center_x()), look.rail.border, before);
        fill(rail(thumb.center_x(), to), look.rail.border, after);
        let radius = match look.handle.shape {
            HandleShape::Rectangle { border_radius, .. } => border_radius,
            HandleShape::Circle { .. } => (thumb.width / 2.0).into(),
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
        // The number is within the ends it is told with; the words say what the
        // value is
        let value = self.value.clamp(self.steps.first, self.steps.last());
        node.set_numeric_value(f64::from(value));
        node.set_value(self.said.clone());
        if let Some(name) = &self.called {
            node.set_label(&**name);
        }
        if self.is_enabled() {
            for action in [Action::Increment, Action::Decrement, Action::SetValue] {
                node.add_action(action);
            }
        } else {
            node.set_disabled();
        }
        if let Some(description) = &self.description {
            node.set_description(description.clone());
        }
        iced_accessibility::A11yTree::leaf(node, self.id.clone())
    }
}

impl<'a, Message: 'a> From<Slider<'a, Message>> for Element<'a, Message> {
    fn from(slider: Slider<'a, Message>) -> Self {
        Element::new(slider)
    }
}

/// The value in words, as the slider shows it beside its rail: at the right of
/// a room as wide as it is told, so that nothing moves as the value changes.
///
/// Assistive technology is told nothing of it: the words are the value of the
/// slider's own node, and would be read twice.
pub(crate) struct Words {
    pub(crate) said: String,
    pub(crate) room: f32,
    pub(crate) is_enabled: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for Words {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.room), Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let own = Size::new(self.room, TextStyle::Interface.line());
        layout::Node::new(limits.resolve(self.room, Length::Shrink, own))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let words = text::Text {
            bounds: bounds.size(),
            align_x: text::Alignment::Right,
            ..TextStyle::Interface.plain(self.said.clone())
        };
        let right = Point::new(bounds.x + bounds.width, bounds.y);
        let colour = if self.is_enabled {
            style.text_color
        } else {
            crate::look::disabled_text(theme)
        };
        renderer.fill_text(words, right, colour, *viewport);
    }
}

#[cfg(test)]
#[path = "slider_tests.rs"]
mod tests;
