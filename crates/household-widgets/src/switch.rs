// SPDX-License-Identifier: GPL-3.0-only

//! The switch: something is on or off, now, and a press turns it the other
//! way. It is the household's own widget on iced; the look is the design's
//! Switch card's.
//!
//! # What it is made of
//!
//! A **track**, a toggle high ([`toggle_height`]) and twice as wide (52 by 26
//! at an interface size of 14), and on it a square **knob**, [`MARGIN`]
//! inside the track's edge: at the left end when the switch is off, at the
//! right end when it is on. A switch may have a **label** before the track,
//! `SPACE_XS` from it, the two centred on each other. The whole of it, label
//! and gap and track, is the target: a press on the words is a press on the
//! switch.
//!
//! [`Toggler`] is both the builder and the widget. It holds what the
//! application says ("it is on", and the message to publish) and draws that;
//! it does not turn itself. A press publishes `message(!on)`, the
//! application takes it, and the next view says `on` with the other value.
//! Without a message the switch is **disabled**: it shows its value, faded,
//! and nothing acts on it.
//!
//! What a switch remembers between views is in its [`State`], in iced's
//! tree: a press that has begun, the keyboard's focus, where the pointer
//! was, and the knob's slide. iced hands it on from one view to the next by
//! the widget's place; the [`Id`] the switch makes for itself is handed on
//! with it (`id` and `set_id`), and by that the focus, the accessibility
//! node and an accessibility request name this switch and no other.
//!
//! # What it does
//!
//! | What happens | Enabled | Disabled |
//! |---|---|---|
//! | the pointer is over the target | the pointer cursor, the hovered fill | the ordinary cursor, the disabled fill |
//! | the left button or a finger goes down on it | an earlier press by the same pointer is over and a new one has begun, captured; the keyboard's focus is dropped | nothing |
//! | the same, anywhere else | an earlier press by the same pointer is over; the keyboard's focus is dropped | nothing |
//! | the same, on it or elsewhere, while another pointer's press stands | that press is left as it is and none begins; the keyboard's focus is dropped | nothing |
//! | what began the press comes up: the button, or that finger | if the pointer is still over it: the message, captured. The press is over either way | nothing |
//! | that finger is lost, or the pointer leaves the window | the press is over, with no message | nothing |
//! | Space or Enter, with the focus and no modifier | the message, captured; a repeat is captured and does nothing | cannot have the focus |
//! | Tab and the other focus operations | a stop | no stop |
//! | an accessibility Click for its own `Id` | the message | nothing |
//! | the window itself loses the keyboard, or has it back, while the switch has the focus | a frame: the outline does not show while the keyboard is elsewhere | |
//! | any of these, already captured by another widget | no message, and no press begins; an earlier press still ends, and the focus is still dropped | nothing |
//!
//! Why some of these are as they are:
//!
//! - *A release counts only where the press began.* Otherwise a drag that
//!   happens to end over a switch would turn it. A finger that comes down on
//!   a switch and then scrolls the page never comes up as far as the switch
//!   is told: the scrolling region says the finger is lost. If that did not
//!   end the press, the next drag to end here would turn the switch.
//! - *A press is ended by what began it, and by nothing else's press*
//!   ([`Press`]). The mouse is one pointer and each finger is another. A
//!   second finger may come down and be lifted while the first holds the
//!   switch, and the first one's lift still turns it.
//! - *A new press by the same pointer ends the earlier one.* A release can be
//!   kept from the switch altogether, by a widget that lies over it and
//!   captures it. But a pointer that goes down again has come up.
//! - *A repeat is captured.* A key held down is this switch's key until it is
//!   let go. If the repeats were passed on, the application would hear a
//!   Space nobody meant for it.
//! - *A switch that is disabled forgets its focus and its press*, in `diff`,
//!   where it first learns that it has no message. It is no longer a stop, so
//!   no focus operation could take the focus from it, and both would be back
//!   when it is enabled again.
//!
//! # The slide
//!
//! The knob slides whenever the application's `on` is not what the switch
//! last showed, whoever changed it: a press on the switch, a click on the
//! settings row round it, a Reset, an answer that came late. [`Slide`] has
//! the whole of it. The switch never reads the clock: every frame says at
//! what instant it is drawn (`RedrawRequested`), and the slide goes by those
//! instants alone. While the knob is under way each frame asks for the next
//! through the window's frame policy ([`frames`]); where that refuses, the
//! window being behind others or hidden, the knob is put at its end. So it
//! is where the frame that would start the slide is refused, the window
//! being hidden: a knob does not slide, when the window is back, for a
//! change made while nobody could see it.
//!
//! # How it is drawn
//!
//! The track, the knob, and where the switch has the keyboard's focus and
//! its window the keyboard the household's keyboard outline on the track
//! ([`keyboard_target`]), inside its edge: the switch takes the same room
//! with the focus and without. [`Paint`] has the colours of the switch; the
//! outline's is the one every keyboard target has, made in
//! `RowContour::target_border` (`menu_parts.rs`). There is no pressed look:
//! a switch that is pressed is hovered.
//!
//! The outline and the slide go by two different facts about the window.
//! The outline shows where a key will go, so it goes by *the window itself
//! has the keyboard* ([`TargetState`]). The slide is motion for the eye, so
//! it goes by *the window is in front* (the frame policy's
//! [`Presence`](crate::frames::Presence)). They part while a pop-up of the
//! window has the keyboard: the window is in front and a knob slides, and
//! no key goes to the switch, so there is no outline.

use std::time::{Duration, Instant};

use cosmic::iced::advanced::widget::operation::Focusable as _;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget};
use cosmic::iced::advanced::{layout, mouse, renderer};
use cosmic::iced::{Border, Color, Event, Length, Point, Rectangle, Size};
use cosmic::iced::{touch, window};
use cosmic::widget::list::{self, ListButton};
use cosmic::widget::settings::item::Item;
use cosmic::{Element, Renderer, Theme};
use household_tones::{Srgb, Srgba, muted_accent, on_muted, over};

use crate::frames::{self, Kind};
use crate::keyboard_target::{self, Activation, TargetState};
use crate::spacing::{SPACE_XS, toggle_height};
use crate::text_style::TextStyle;

/// How far the knob is inside the track's edge
const MARGIN: f32 = 2.0;

/// How long the knob takes from one end to the other
const SLIDE: Duration = Duration::from_millis(200);

/// The muted accent of `theme`'s accent (household rule 6), and the text and
/// icon colour on it. The accent's alpha is kept.
pub fn muted_colours(theme: &Theme) -> (Color, Color) {
    let c = theme.cosmic();
    let accent = c.accent_color();
    let muted = muted_accent(Srgb::new(accent.red, accent.green, accent.blue), c.is_dark);
    let on = on_muted(muted);
    let colour = |c: Srgb| Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a: accent.alpha,
    };
    (colour(muted), colour(on))
}

/// A switch with options: `toggler(on).label(label).on_toggle(message)`.
/// Without `on_toggle` it is disabled.
pub fn toggler<'a, M>(on: bool) -> Toggler<'a, M> {
    Toggler {
        id: Id::unique(),
        on,
        on_toggle: None,
        label: None,
        width: Length::Shrink,
        track: Size::new(2.0 * toggle_height(), toggle_height()),
        gap: SPACE_XS,
    }
}

/// The household switch: its builder, and the widget itself (the module's
/// documentation says how it works)
pub struct Toggler<'a, M> {
    id: Id,
    on: bool,
    /// The message for the value it is given; `None` disables the switch
    on_toggle: Option<Box<dyn Fn(bool) -> M + 'a>>,
    label: Option<Label<'a, M>>,
    width: Length,
    /// The track's size and the gap before it, read when the view is built,
    /// as the label's style is: the parts of one switch are of one interface
    /// size, also where a view is kept while the size changes
    track: Size,
    gap: f32,
}

/// The words before the track
struct Label<'a, M> {
    /// The words as a text of the kit's, the switch's one child
    text: Element<'a, M>,
    /// The words themselves, which name the switch to assistive technology
    #[cfg(feature = "a11y")]
    words: String,
}

impl<'a, M> Toggler<'a, M> {
    /// The words before the track, in the `Interface` style of the type
    /// scale ([`TextStyle`](crate::view::TextStyle)). They wrap in the room
    /// the track and the gap leave.
    pub fn label(mut self, label: impl Into<Option<String>>) -> Self {
        self.label = label.into().map(|words| Label {
            #[cfg(feature = "a11y")]
            words: words.clone(),
            text: TextStyle::Interface.text(words).into(),
        });
        self
    }

    /// The message a press publishes, given the value the switch is to have
    pub fn on_toggle(mut self, on_toggle: impl Fn(bool) -> M + 'a) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    /// [`on_toggle`](Self::on_toggle), or disabled with `None`
    pub fn on_toggle_maybe(mut self, on_toggle: Option<impl Fn(bool) -> M + 'a>) -> Self {
        self.on_toggle = on_toggle.map(|on_toggle| Box::new(on_toggle) as _);
        self
    }

    /// The width of a switch with a label: its own by default; any other
    /// puts the track at the end of that width and gives the words the rest,
    /// as `Length::Fill` does in a form. A switch without a label is its
    /// track, whatever the width.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    fn is_enabled(&self) -> bool {
        self.on_toggle.is_some()
    }

    /// Where the track is in the switch's `layout`: beside the label, or the
    /// whole of it
    fn track_in(&self, layout: Layout<'_>) -> Rectangle {
        layout
            .children()
            .nth(1)
            .map_or_else(|| layout.bounds(), |track| track.bounds())
    }
}

impl<'a, M: 'static> From<Toggler<'a, M>> for Element<'a, M> {
    fn from(toggler: Toggler<'a, M>) -> Self {
        Element::new(toggler)
    }
}

/// What a switch remembers from one view to the next
struct State {
    /// The press that began on it and is not over
    press: Option<Press>,
    /// The keyboard's focus, and whether it shows
    focus: TargetState,
    /// The pointer was over it at the last event: only to know when that
    /// changes, and a frame is due. What is drawn goes by the pointer itself
    hovered: bool,
    slide: Slide,
}

/// The pointer that is pressing the switch: the mouse, or one finger.
///
/// A press is ended by what began it, and by nothing else's press. A new
/// press by the same pointer ends the earlier one and may begin a new one; a
/// press by another pointer, wherever it is, leaves the earlier press as it
/// is and begins none of its own while that one stands
#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    /// The mouse's left button
    Mouse,
    Finger(touch::Finger),
}

impl Press {
    /// The press `event` begins, wherever it is
    fn begun_by(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerPressed { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// The press `event` is the release of
    fn released_by(event: &Event) -> Option<Self> {
        match event {
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Self::Mouse),
            Event::Touch(touch::Event::FingerLifted { id, .. }) => Some(Self::Finger(*id)),
            _ => None,
        }
    }

    /// Whether `event` ends this press with no release
    fn is_lost_by(self, event: &Event) -> bool {
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => true,
            Event::Touch(touch::Event::FingerLost { id, .. }) => self == Self::Finger(*id),
            _ => false,
        }
    }
}

/// Where the knob is, and how it gets there.
///
/// At rest the progress is 1, and the knob is at the end of the value it
/// shows. When the value changes the knob is where it was, with the whole
/// way to go: the progress is 0. The way takes [`SLIDE`], slow at both ends
/// ([`ease`]).
///
/// *Example.* A switch that is off is turned on: `shown` is on, the progress
/// 0, the knob at the left end. The first frame says it is drawn at noon, so
/// the slide began at noon; the frame at noon and 80 ms makes the progress
/// 0.4, and the knob is about a third of the way. Now it is turned off. The
/// way back is the part already gone, so the progress towards off is
/// 1 − 0.4 = 0.6; and as the easing is the same from both ends, 0.6 of the
/// time towards off is the very place the knob is at. It turns round there,
/// and is at the left end 80 ms after the next frame.
struct Slide {
    /// The value the knob shows, or is on its way to
    shown: bool,
    /// When the slide began, by the frames' own instants; `None` at rest,
    /// and from a change of value until the first frame after it
    since: Option<Instant>,
    /// How much of the slide's time has gone, from 0 to 1
    progress: f32,
}

impl Slide {
    fn at_rest(shown: bool) -> Self {
        Self {
            shown,
            since: None,
            progress: 1.0,
        }
    }

    /// The application says the value is `on`: whether that is news
    fn turn(&mut self, on: bool) -> bool {
        if self.shown == on {
            return false;
        }
        self.shown = on;
        self.since = None;
        self.progress = 1.0 - self.progress;
        true
    }

    /// A frame is drawn at `now`: whether the knob is still under way
    fn step(&mut self, now: Instant) -> bool {
        if self.progress >= 1.0 {
            return false;
        }
        let progress = self.progress;
        // A slide that turned round began as long ago as it has come
        let since = *self
            .since
            .get_or_insert_with(|| now.checked_sub(SLIDE.mul_f32(progress)).unwrap_or(now));
        let gone = now.saturating_duration_since(since);
        if gone >= SLIDE {
            self.end();
            return false;
        }
        self.progress = gone.as_secs_f32() / SLIDE.as_secs_f32();
        true
    }

    /// Puts the knob at its end
    fn end(&mut self) {
        *self = Self::at_rest(self.shown);
    }

    /// Where the knob is, from 0 at the off end to 1 at the on end
    fn place(&self) -> f32 {
        let gone = ease(self.progress);
        if self.shown { gone } else { 1.0 - gone }
    }
}

/// The "smoother step": from 0 to 1, starting and ending at a standstill, and
/// the same from both ends (`ease(1 - t) == 1 - ease(t)`)
fn ease(t: f32) -> f32 {
    (6.0 * t.powi(5) - 15.0 * t.powi(4) + 10.0 * t.powi(3)).clamp(0.0, 1.0)
}

/// The colours of a switch
struct Paint {
    track: Color,
    knob: Color,
}

impl Paint {
    /// Off, the track is the theme's middle grey; on, the muted accent (rule
    /// 6: "yes use the muted accent for them all", Juliet, 30 Oct). Hovered,
    /// the theme's furthest neutral lies over either at a tenth. Disabled,
    /// track and knob are at half their strength. These are the rules of
    /// libcosmic's own switch, and `switch_tests.rs` holds the two equal.
    fn of(on: bool, enabled: bool, hovered: bool, theme: &Theme) -> Self {
        let cosmic = theme.cosmic();
        let palette = &cosmic.palette;
        let track: Color = match (on, cosmic.is_dark) {
            (true, _) => muted_colours(theme).0,
            (false, true) => palette.neutral_6.into(),
            (false, false) => palette.neutral_5.into(),
        };
        let knob: Color = palette.neutral_2.into();
        if !enabled {
            return Self {
                track: track.scale_alpha(0.5),
                knob: knob.scale_alpha(0.5),
            };
        }
        if !hovered {
            return Self { track, knob };
        }
        let wash: Color = palette.neutral_10.into();
        let washed = over(
            Srgba::new(wash.r, wash.g, wash.b, 0.1),
            Srgba::new(track.r, track.g, track.b, track.a),
        );
        Self {
            track: Color::from_rgba(washed.r, washed.g, washed.b, washed.a),
            knob,
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Toggler<'_, M> {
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
        tree::State::new(State {
            press: None,
            focus: TargetState::default(),
            hovered: false,
            slide: Slide::at_rest(self.on),
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.label
            .iter()
            .map(|label| Tree::new(&label.text))
            .collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        match &mut self.label {
            Some(label) => tree.diff_children(std::slice::from_mut(&mut label.text)),
            None => tree.children.clear(),
        }
        if !self.is_enabled() {
            let state = tree.state.downcast_mut::<State>();
            state.press = None;
            state.focus.unfocus();
        }
    }

    fn size(&self) -> Size<Length> {
        let width = match self.label {
            Some(_) => self.width,
            None => Length::Shrink,
        };
        Size::new(width, Length::Shrink)
    }

    /// The label, then the track; the track alone where there is no label.
    ///
    /// The switch keeps to the room it is given down to the width of its
    /// track and no further: the track is always whole and inside it. The
    /// label has what is left, which may be nothing; how narrow a room a
    /// label is to be put in is for whoever holds the switch to say
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let (Some(label), Some(tree)) = (&mut self.label, tree.children.first_mut()) else {
            return layout::Node::new(self.track);
        };
        let limits = limits.width(self.width);
        let beside = self.gap + self.track.width;
        let room = limits.shrink(Size::new(beside, 0.0)).loose();
        let label = label.text.as_widget_mut().layout(tree, renderer, &room);
        let height = label.size().height.max(self.track.height);
        let own = Size::new(label.size().width + beside, height);
        let width = limits
            .resolve(self.width, Length::Shrink, own)
            .width
            .max(self.track.width);
        let centred = |part: Size| (height - part.height) / 2.0;
        let label_at = Point::new(0.0, centred(label.size()));
        let track_at = Point::new(width - self.track.width, centred(self.track));
        layout::Node::with_children(
            Size::new(width, height),
            vec![
                label.move_to(label_at),
                layout::Node::new(self.track).move_to(track_at),
            ],
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.is_enabled() {
            let focus = &mut tree.state.downcast_mut::<State>().focus;
            operation.focusable(Some(&self.id), layout.bounds(), focus);
        }
        if let (Some(label), Some(tree), Some(layout)) = (
            &mut self.label,
            tree.children.first_mut(),
            layout.children().next(),
        ) {
            operation.traverse(&mut |operation| {
                let label = label.text.as_widget_mut();
                label.operate(tree, layout, renderer, operation);
            });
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
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());

        // Another widget may have captured the event. Then it is not the
        // switch's to act on; what it says of the pointer, the window and
        // the time is as true as ever
        let free = !shell.is_event_captured();

        // What the application has changed since the last event
        let new_value = state.slide.turn(self.on);

        state.focus.hear(event);

        if let Some(message) = &self.on_toggle {
            if let Some(press) = Press::begun_by(event) {
                state.focus.unfocus();
                if state.press.is_none_or(|earlier| earlier == press) {
                    state.press = (over && free).then_some(press);
                    if state.press.is_some() {
                        shell.capture_event();
                    }
                }
            }
            if let Some(press) = Press::released_by(event)
                && state.press == Some(press)
            {
                state.press = None;
                if over && free {
                    shell.publish(message(!self.on));
                    shell.capture_event();
                }
            }
            if state.press.is_some_and(|press| press.is_lost_by(event)) {
                state.press = None;
            }
            if let Some(key) = keyboard_target::activation(event)
                && state.focus.is_focused()
                && free
            {
                if key == Activation::Pressed {
                    shell.publish(message(!self.on));
                }
                shell.capture_event();
            }
            #[cfg(feature = "a11y")]
            if let Event::A11y(id, request) = event
                && *id == self.id
                && request.action == iced_accessibility::accesskit::Action::Click
                && free
            {
                shell.publish(message(!self.on));
                shell.capture_event();
            }
        }
        // A disabled switch has no hovered look
        let new_hover = self.is_enabled() && over != state.hovered;
        state.hovered = over;
        let new_outline = state.focus.take_redraw();

        // The frames it asks for. In a frame, the slide's next one, and what
        // changed is drawn in this one; otherwise one for what changed. A
        // slide that is refused its frame, its first or its next, is over
        let refused = if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.slide.step(*now) && !frames::redraw(shell, Kind::Motion)
        } else {
            (new_value || new_hover || new_outline) && !frames::redraw(shell, Kind::Change)
        };
        if refused {
            state.slide.end();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.is_enabled() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let enabled = self.is_enabled();

        if let (Some(label), Some(tree), Some(layout)) =
            (&self.label, tree.children.first(), layout.children().next())
        {
            // The label has no colour of its own: it is drawn in the text
            // colour it is given, which is where a disabled switch greys it
            let style = renderer::Style {
                text_color: if enabled {
                    style.text_color
                } else {
                    crate::look::disabled_text(theme)
                },
                ..*style
            };
            let label = label.text.as_widget();
            label.draw(tree, renderer, theme, &style, layout, cursor, viewport);
        }

        let hovered = cursor.is_over(layout.bounds());
        let paint = Paint::of(state.slide.shown, enabled, hovered, theme);
        let corners = theme.cosmic().radius_xl();
        let track = self.track_in(layout);
        renderer.fill_quad(
            renderer::Quad {
                bounds: track,
                border: Border {
                    radius: corners.into(),
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            paint.track,
        );
        let side = track.height - 2.0 * MARGIN;
        let way = track.width - 2.0 * MARGIN - side;
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: track.x + MARGIN + way * state.slide.place(),
                    y: track.y + MARGIN,
                    width: side,
                    height: side,
                },
                border: Border {
                    radius: corners.map(|corner| (corner - MARGIN).max(0.0)).into(),
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            paint.knob,
        );
        if state.focus.shows() {
            // A fill that shows what is under it is no fill to choose the
            // strokes by
            let solid = (paint.track.a >= 1.0).then_some(paint.track);
            keyboard_target::draw_outline(renderer, track, corners.into(), solid, theme);
        }
    }

    /// One node for the whole switch, named by the label's words; the label
    /// adds none of its own, or its words would be read twice
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Action, Node, Rect, Role};
        let bounds = layout.bounds();
        let mut node = Node::new(Role::Switch);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_toggled(self.on.into());
        if self.is_enabled() {
            node.add_action(Action::Click);
        } else {
            node.set_disabled();
        }
        if let Some(label) = &self.label {
            node.set_label(label.words.clone());
        }
        iced_accessibility::A11yTree::leaf(node, self.id.clone())
    }
}

/// A switch in the muted accent. A click publishes `message` with the new
/// state.
pub fn switch<'a, M: 'static>(on: bool, message: impl Fn(bool) -> M + 'a) -> Element<'a, M> {
    toggler(on).on_toggle(message).into()
}

/// A switch in the muted accent, disabled without a message.
pub fn switch_maybe<'a, M: 'static>(
    on: bool,
    message: Option<impl Fn(bool) -> M + 'a>,
) -> Element<'a, M> {
    toggler(on).on_toggle_maybe(message).into()
}

/// A settings row with a switch in the muted accent: libcosmic's
/// `settings::item::builder(title).toggler(on, message)` and
/// `.toggler_maybe(on, message)`, with the same row that a click anywhere
/// flips. Import this and write `.switch` and `.switch_maybe` instead.
///
/// The row's title and description are libcosmic's settings item's, in its
/// own type and not in a style of the type scale: they do not follow the
/// interface size (`text_style.rs`, "Where the rule is not kept yet").
pub trait SwitchItem<'a, M> {
    /// libcosmic's `.toggler`, in the muted accent
    fn switch(self, on: bool, message: impl Fn(bool) -> M + 'static) -> ListButton<'a, M>;

    /// libcosmic's `.toggler_maybe`, in the muted accent: disabled without a
    /// message
    fn switch_maybe(
        self,
        on: bool,
        message: Option<impl Fn(bool) -> M + 'static>,
    ) -> ListButton<'a, M>;
}

impl<'a, M: Clone + 'static> SwitchItem<'a, M> for Item<'a, M> {
    fn switch(self, on: bool, message: impl Fn(bool) -> M + 'static) -> ListButton<'a, M> {
        let press = message(!on);
        list::button(self.control(switch(on, message))).on_press(press)
    }

    fn switch_maybe(
        self,
        on: bool,
        message: Option<impl Fn(bool) -> M + 'static>,
    ) -> ListButton<'a, M> {
        let press = message.as_ref().map(|message| message(!on));
        list::button(self.control(switch_maybe(on, message))).on_press_maybe(press)
    }
}
